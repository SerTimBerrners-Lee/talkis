use std::path::Path;
use std::sync::Mutex;

use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use sentencepiece_rs::SentencePieceProcessor;

use super::gigaam::{
    init_runtime, language_vector, load_session, MelFrontend, HOP, MEL_BINS, WINDOW,
};
use crate::gigaam_models::{GigaamModel, MULTILINGUAL_STREAMING_ID};

// The published 640 ms export consumes 64 overlapping 10 ms mel frames.
const MEL_FRAMES_PER_STEP: usize = 64;
const STEP_SAMPLES: usize = MEL_FRAMES_PER_STEP * HOP + WINDOW - HOP;
const CONTEXT_FRAMES: i64 = (MEL_FRAMES_PER_STEP / 4) as i64;
const MAX_SYMBOLS_PER_FRAME: usize = 10;

pub(super) struct StreamEngine {
    model: &'static GigaamModel,
    mel: MelFrontend,
    frontend: Session,
    encoder: Session,
    predictor: Session,
    joint: Session,
    tokenizer: SentencePieceProcessor,
}

struct Prediction {
    vector: DynValue,
    hidden_after_token: Vec<DynValue>,
}

pub(super) struct StreamState {
    audio: Vec<f32>,
    frontend_cache: Vec<DynValue>,
    encoder_position: Vec<DynValue>,
    encoder_cache: Vec<DynValue>,
    language: Option<Tensor<f32>>,
    prediction: Option<Prediction>,
    tokens: Vec<usize>,
    has_signal: bool,
}

static V4_ENGINE: Mutex<Option<StreamEngine>> = Mutex::new(None);
static MULTILINGUAL_ENGINE: Mutex<Option<StreamEngine>> = Mutex::new(None);

fn error(err: impl std::fmt::Display) -> String {
    err.to_string()
}

fn zero_inputs(session: &Session, start: usize) -> Result<Vec<DynValue>, String> {
    session.inputs()[start..]
        .iter()
        .map(|input| {
            let shape = input
                .dtype()
                .tensor_shape()
                .ok_or("GigaAM cache input is not a tensor")?;
            // The only symbolic dimension in these cache inputs is the batch size.
            let shape = shape
                .iter()
                .map(|dim| (*dim).max(1) as usize)
                .collect::<Vec<_>>();
            let count = shape.iter().product();
            Tensor::from_array((shape, vec![0_f32; count]))
                .map(|tensor| tensor.into_dyn())
                .map_err(error)
        })
        .collect()
}

fn run_cached(
    session: &mut Session,
    values: Vec<SessionInputValue<'_>>,
    cache: &[DynValue],
) -> Result<Vec<DynValue>, String> {
    let mut inputs = values;
    inputs.extend(cache.iter().map(SessionInputValue::from));
    let outputs = session.run(inputs.as_slice()).map_err(error)?;
    Ok(outputs.into_iter().map(|(_, value)| value).collect())
}

impl StreamEngine {
    fn load(models: &Path, model: &'static GigaamModel) -> Result<Self, String> {
        init_runtime(models)?;
        let mel = MelFrontend::load(&model.path(models, "_mel.npz"))?;
        let frontend = load_session(&model.path(models, "_stream_frontend.onnx"))?;
        let encoder = load_session(&model.path(models, "_stream_step.int8.onnx"))?;
        let predictor = load_session(&model.path(models, "_e2e_decoder.onnx"))?;
        let joint = load_session(&model.path(models, "_e2e_joint.onnx"))?;
        let tokenizer = SentencePieceProcessor::open(model.path(models, "_e2e_tokenizer.model"))
            .map_err(error)?;

        Ok(Self {
            model,
            mel,
            frontend,
            encoder,
            predictor,
            joint,
            tokenizer,
        })
    }

    pub(super) fn new_state(&self, language: &str) -> Result<StreamState, String> {
        let encoder_position = vec![
            Tensor::from_array(([1], vec![0_i64]))
                .map_err(error)?
                .into_dyn(),
            Tensor::from_array(([1], vec![0_i64]))
                .map_err(error)?
                .into_dyn(),
        ];
        let language = (self.model.id == MULTILINGUAL_STREAMING_ID)
            .then(|| language_vector(language))
            .transpose()?;
        let cache_start = if language.is_some() { 6 } else { 4 };

        Ok(StreamState {
            audio: Vec::with_capacity(STEP_SAMPLES),
            frontend_cache: zero_inputs(&self.frontend, 2)?,
            encoder_position,
            encoder_cache: zero_inputs(&self.encoder, cache_start)?,
            language,
            prediction: None,
            tokens: Vec::new(),
            has_signal: false,
        })
    }

    fn predict(&mut self, token: usize, hidden: &[DynValue]) -> Result<Prediction, String> {
        let input = Tensor::from_array(([1, 1], vec![token as i64])).map_err(error)?;
        let mut outputs = run_cached(&mut self.predictor, vec![input.into()], hidden)?.into_iter();
        let vector = outputs.next().ok_or("GigaAM predictor output missing")?;
        let (_, values) = vector.try_extract_tensor::<f32>().map_err(error)?;
        // The prediction has one time step. Reshaping it makes it channels-first.
        let vector = Tensor::from_array(([1, values.len(), 1], values.to_vec()))
            .map_err(error)?
            .into_dyn();

        Ok(Prediction {
            vector,
            hidden_after_token: outputs.collect(),
        })
    }

    fn decode_frames(
        &mut self,
        state: &mut StreamState,
        encoded: &DynValue,
        frames: usize,
    ) -> Result<(), String> {
        let (shape, data) = encoded.try_extract_tensor::<f32>().map_err(error)?;
        if shape.len() != 3 || shape[0] != 1 || frames > shape[2] as usize {
            return Err("GigaAM: unexpected streaming encoder output".into());
        }
        if frames == 0 {
            return Ok(());
        }

        let channels = shape[1] as usize;
        let stride = shape[2] as usize;
        let blank = self.tokenizer.model().vocab_size();
        let mut prediction = match state.prediction.take() {
            Some(prediction) => prediction,
            None => self.predict(blank, &zero_inputs(&self.predictor, 1)?)?,
        };

        for frame in 0..frames {
            let values = (0..channels)
                .map(|channel| data[channel * stride + frame])
                .collect::<Vec<_>>();
            let frame = Tensor::from_array(([1, channels, 1], values)).map_err(error)?;
            for _ in 0..MAX_SYMBOLS_PER_FRAME {
                let outputs = self
                    .joint
                    .run(ort::inputs![&frame, &prediction.vector])
                    .map_err(error)?;
                let (_, scores) = outputs[0].try_extract_tensor::<f32>().map_err(error)?;
                let token = scores
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| a.total_cmp(b))
                    .map(|(index, _)| index)
                    .ok_or("GigaAM joint output is empty")?;
                drop(outputs);
                if token == blank {
                    break;
                }
                state.tokens.push(token);
                prediction = self.predict(token, &prediction.hidden_after_token)?;
            }
        }
        state.prediction = Some(prediction);
        Ok(())
    }

    fn process_packet(
        &mut self,
        state: &mut StreamState,
        frames: usize,
        mel: Vec<f32>,
    ) -> Result<(), String> {
        let mut padded = vec![0.0; MEL_BINS * MEL_FRAMES_PER_STEP];
        for (source, target) in mel
            .chunks_exact(frames)
            .zip(padded.chunks_exact_mut(MEL_FRAMES_PER_STEP))
        {
            target[..frames].copy_from_slice(source);
        }
        let features =
            Tensor::from_array(([1, MEL_BINS, MEL_FRAMES_PER_STEP], padded)).map_err(error)?;
        let lengths = Tensor::from_array(([1], vec![frames as i64])).map_err(error)?;
        let mut frontend = run_cached(
            &mut self.frontend,
            vec![features.into(), lengths.into()],
            &state.frontend_cache,
        )?;
        let next_frontend = frontend.split_off(2);
        let mut inputs: Vec<_> = frontend.into_iter().map(SessionInputValue::from).collect();
        if state.language.is_some() {
            let context = Tensor::from_array(([1], vec![CONTEXT_FRAMES])).map_err(error)?;
            inputs.push(context.into());
        }
        inputs.extend(state.encoder_position.iter().map(SessionInputValue::from));
        if let Some(language) = &state.language {
            inputs.push(language.into());
        }
        let mut encoded = run_cached(&mut self.encoder, inputs, &state.encoder_cache)?;
        state.frontend_cache = next_frontend;
        state.encoder_cache = encoded.split_off(4);
        state.encoder_position = encoded.split_off(2);
        let (_, valid) = encoded[1].try_extract_tensor::<i64>().map_err(error)?;
        let frames = usize::try_from(valid[0]).map_err(error)?;

        self.decode_frames(state, &encoded[0], frames)
    }

    pub(super) fn accept(
        &mut self,
        state: &mut StreamState,
        samples: &[f32],
        finish: bool,
    ) -> Result<(), String> {
        state.audio.extend_from_slice(samples);
        let mut consumed = 0;
        while state.audio.len() - consumed >= STEP_SAMPLES {
            let audio = &state.audio[consumed..consumed + STEP_SAMPLES];
            state.has_signal |= !super::is_low_signal_audio(audio);
            let (frames, mel) = self.mel.features(audio);
            self.process_packet(state, frames, mel)?;
            consumed += MEL_FRAMES_PER_STEP * HOP;
        }
        state.audio.drain(..consumed);

        if finish && state.audio.len() >= WINDOW {
            state.has_signal |= !super::is_low_signal_audio(&state.audio);
            let (frames, mel) = self.mel.features(&state.audio);
            self.process_packet(state, frames, mel)?;
            state.audio.clear();
        }
        Ok(())
    }

    pub(super) fn text(&self, state: &StreamState) -> Result<String, String> {
        if !state.has_signal {
            return Ok(String::new());
        }
        self.tokenizer.decode_ids(&state.tokens).map_err(error)
    }
}

pub(super) fn with_engine<T>(
    models: &Path,
    model: &'static GigaamModel,
    handle: impl FnOnce(&mut StreamEngine) -> Result<T, String>,
) -> Result<T, String> {
    let store = if model.id == MULTILINGUAL_STREAMING_ID {
        &MULTILINGUAL_ENGINE
    } else {
        &V4_ENGINE
    };
    let mut loaded = store.lock().map_err(error)?;
    if loaded.is_none() {
        *loaded = Some(StreamEngine::load(models, model)?);
    }
    handle(
        loaded
            .as_mut()
            .ok_or("GigaAM streaming engine did not load")?,
    )
}

pub(super) fn verify(models: &Path, model: &'static GigaamModel) -> Result<(), String> {
    if !model.files_available(models) {
        return Err("Файлы потоковой модели GigaAM отсутствуют.".into());
    }
    with_engine(models, model, |engine| {
        let mut state = engine.new_state("auto")?;
        engine.accept(&mut state, &[0.0; STEP_SAMPLES], true)
    })
}
