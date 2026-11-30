use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use sentencepiece_rs::SentencePieceProcessor;

use crate::gigaam_models::{self, GigaamModel, MULTILINGUAL_ID};

pub(super) const WINDOW: usize = 320;
pub(super) const HOP: usize = 160;
pub(super) const MEL_BINS: usize = 64;
const MAX_SEGMENT_SAMPLES: usize = 30 * 16_000;
const LANGUAGES: &[&str] = &[
    "auto", "ru", "en", "kk", "ky", "uz", "be", "fr", "es", "ba", "ka", "hy", "ro", "tk", "az",
    "tg", "de", "it", "nl", "pl", "pt", "tt",
];

pub(super) fn language_vector(language: &str) -> Result<Tensor<f32>, String> {
    let hint = language
        .split(['-', '_'])
        .next()
        .unwrap_or("auto")
        .to_ascii_lowercase();
    let hint = if hint == "kz" { "kk" } else { &hint };
    let slot = LANGUAGES.iter().position(|code| *code == hint).unwrap_or(0);
    let mut vector = vec![0.0_f32; 32];
    vector[slot] = 1.0;
    Tensor::from_array(([1, 32], vector)).map_err(error)
}

struct Recognizer {
    model: &'static GigaamModel,
    mel: MelFrontend,
    encoder: Session,
    decoder: Session,
    tokenizer: SentencePieceProcessor,
}

pub(super) struct MelFrontend {
    window: Vec<f32>,
    filterbank: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
}

static RUNTIME: Mutex<bool> = Mutex::new(false);
static RECOGNIZER: Mutex<Option<Recognizer>> = Mutex::new(None);

fn error(err: impl std::fmt::Display) -> String {
    err.to_string()
}

pub(super) fn init_runtime(models: &Path) -> Result<(), String> {
    let mut initialized = RUNTIME.lock().map_err(error)?;
    if !*initialized {
        let runtime =
            gigaam_models::runtime_directory(models).join(gigaam_models::runtime_library_name());
        ort::init_from(runtime).map_err(error)?.commit();
        *initialized = true;
    }
    Ok(())
}

pub(super) fn load_session(path: &Path) -> Result<Session, String> {
    Session::builder()
        .map_err(error)?
        .with_log_level(ort::logging::LogLevel::Error)
        .map_err(error)?
        .with_intra_threads(3)
        .map_err(error)?
        .with_inter_threads(1)
        .map_err(error)?
        .with_config_entry("session.intra_op.allow_spinning", "0")
        .map_err(error)?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(error)?
        .commit_from_file(path)
        .map_err(error)
}

fn read_frontend_array(
    archive: &mut zip::ZipArchive<File>,
    name: &str,
    shape: &str,
    count: usize,
) -> Result<Vec<f32>, String> {
    let mut entry = archive.by_name(name).map_err(error)?;
    let mut prefix = [0u8; 10];
    entry.read_exact(&mut prefix).map_err(error)?;
    if &prefix[..8] != b"\x93NUMPY\x01\x00" {
        return Err("GigaAM: unsupported NumPy array version".into());
    }
    let header_size = u16::from_le_bytes([prefix[8], prefix[9]]) as usize;
    if header_size > 1024 || entry.size() != (10 + header_size + count * 4) as u64 {
        return Err("GigaAM: invalid frontend array size".into());
    }

    let mut header = vec![0; header_size];
    entry.read_exact(&mut header).map_err(error)?;
    let header = std::str::from_utf8(&header).map_err(error)?;
    if !header.contains("'descr': '<f4'")
        || !header.contains("'fortran_order': False")
        || !header.contains(shape)
    {
        return Err("GigaAM: unexpected frontend array format".into());
    }

    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let mut value = [0; 4];
        entry.read_exact(&mut value).map_err(error)?;
        values.push(f32::from_le_bytes(value));
    }

    Ok(values)
}

impl MelFrontend {
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        let mut frontend = zip::ZipArchive::new(File::open(path).map_err(error)?).map_err(error)?;
        let window = read_frontend_array(&mut frontend, "window.npy", "'shape': (320,)", WINDOW)?;
        let filterbank = read_frontend_array(
            &mut frontend,
            "filterbank.npy",
            "'shape': (161, 64)",
            (WINDOW / 2 + 1) * MEL_BINS,
        )?;

        Ok(Self {
            window,
            filterbank,
            fft: FftPlanner::new().plan_fft_forward(WINDOW),
        })
    }

    pub(super) fn features(&self, audio: &[f32]) -> (usize, Vec<f32>) {
        let frames = 1 + audio.len().saturating_sub(WINDOW) / HOP;
        let mut features = vec![0.0; MEL_BINS * frames];
        let mut spectrum = [Complex32::default(); WINDOW];
        let mut scratch = vec![Complex32::default(); self.fft.get_inplace_scratch_len()];

        for frame in 0..frames {
            for (index, item) in spectrum.iter_mut().enumerate() {
                let sample = audio.get(frame * HOP + index).copied().unwrap_or(0.0);
                *item = Complex32::new(sample * self.window[index], 0.0);
            }
            self.fft.process_with_scratch(&mut spectrum, &mut scratch);

            let mut mel = [0.0_f32; MEL_BINS];
            for (bin, value) in spectrum.iter().enumerate().take(WINDOW / 2 + 1) {
                let power = value.norm_sqr();
                for (filter, sum) in mel.iter_mut().enumerate() {
                    *sum += power * self.filterbank[bin * MEL_BINS + filter];
                }
            }
            for (filter, value) in mel.into_iter().enumerate() {
                features[filter * frames + frame] = value.clamp(1e-9, 1e9).ln();
            }
        }

        (frames, features)
    }
}

impl Recognizer {
    fn load(models: &Path, model: &'static GigaamModel) -> Result<Self, String> {
        init_runtime(models)?;
        let mel = MelFrontend::load(&model.path(models, "_mel.npz"))?;
        let encoder = load_session(&model.path(models, "_encoder.int8.onnx"))?;
        let decoder = load_session(&model.path(models, "_advance.onnx"))?;
        let tokenizer = SentencePieceProcessor::open(model.path(models, "_e2e_tokenizer.model"))
            .map_err(error)?;

        Ok(Self {
            model,
            mel,
            encoder,
            decoder,
            tokenizer,
        })
    }

    fn recognize_segment(&mut self, audio: &[f32], language: &str) -> Result<String, String> {
        let (frames, features) = self.mel.features(audio);
        let features = Tensor::from_array(([1, MEL_BINS, frames], features)).map_err(error)?;
        let lengths = Tensor::from_array(([1], vec![frames as i64])).map_err(error)?;
        let encoded = if self.model.id == MULTILINGUAL_ID {
            let vector = language_vector(language)?;
            self.encoder.run(ort::inputs![features, lengths, vector])
        } else {
            self.encoder.run(ort::inputs![features, lengths])
        }
        .map_err(error)?;

        let projected = encoded
            .get("head_outputs")
            .ok_or("GigaAM: projected output missing")?;
        let lengths = encoded
            .get("encoded_len")
            .ok_or("GigaAM: lengths output missing")?;
        let decoded = self
            .decoder
            .run(ort::inputs!["projected" => projected, "lengths" => lengths])
            .map_err(error)?;
        let (shape, tokens) = decoded
            .get("tokens")
            .ok_or("GigaAM: tokens output missing")?
            .try_extract_tensor::<i64>()
            .map_err(error)?;
        if shape.len() != 3 || shape[1] != 2 || shape[2] != 1 {
            return Err("GigaAM: unexpected token shape".into());
        }
        // The first output row is the formatted head. The other row contains raw text.
        let ids = tokens
            .iter()
            .step_by(2)
            .filter(|token| **token >= 0)
            .map(|token| *token as usize)
            .collect::<Vec<_>>();
        self.tokenizer.decode_ids(&ids).map_err(error)
    }
}

fn with_recognizer<T>(
    models: &Path,
    model: &'static GigaamModel,
    use_model: impl FnOnce(&mut Recognizer) -> Result<T, String>,
) -> Result<T, String> {
    let mut current = RECOGNIZER.lock().map_err(error)?;
    if !model.files_available(models) {
        return Err("Файлы модели GigaAM или ONNX Runtime отсутствуют.".into());
    }
    if current
        .as_ref()
        .is_none_or(|loaded| loaded.model.id != model.id)
    {
        let start = Instant::now();
        *current = None;
        *current = Some(Recognizer::load(models, model)?);
        eprintln!(
            "[STT] GigaAM loaded: model={}, elapsed_ms={}",
            model.id,
            start.elapsed().as_millis()
        );
    }
    use_model(current.as_mut().ok_or("GigaAM did not load")?)
}

pub fn verify(models: &Path, model: &'static GigaamModel) -> Result<(), String> {
    // Run both ONNX graphs, including the decoder. Merely opening the files cannot
    // detect unsupported operators or mismatched encoder/decoder packages.
    with_recognizer(models, model, |engine| {
        engine.recognize_segment(&[0.0; 16_000], "auto").map(|_| ())
    })
}

pub fn transcribe(
    models: &Path,
    model: &'static GigaamModel,
    audio: &[f32],
    language: &str,
) -> Result<Vec<String>, String> {
    let start = Instant::now();
    let result = with_recognizer(models, model, |engine| {
        audio
            .chunks(MAX_SEGMENT_SAMPLES)
            .filter(|chunk| !super::is_low_signal_audio(chunk))
            .map(|chunk| engine.recognize_segment(chunk, language))
            .collect()
    });
    eprintln!(
        "[STT] GigaAM transcription: model={}, samples={}, elapsed_ms={}, success={}",
        model.id,
        audio.len(),
        start.elapsed().as_millis(),
        result.is_ok()
    );
    result
}
