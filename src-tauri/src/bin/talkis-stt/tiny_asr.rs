use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use flate2::read::GzDecoder;
use serde_json::json;
use sha2::{Digest, Sha256};
use tinyasr::{Event, Files, Models, Session, Transcription, Word, DEFAULT_BEAM};

use super::{
    is_low_signal_audio, read_wav_mono_16k, stream_live_pcm, transcription_response,
    write_ndjson_headers, write_streaming_event, write_streaming_partial_if_changed, MultipartData,
    RuntimeConfig,
};
use crate::stt_packages::{SttPackage, TINYASR_ASR, TINYASR_PAR, TINYASR_VAD};

type HttpResult<T> = Result<T, (u16, String)>;

// One fixed package per process. Each recording owns its decoder and timestamps.
static ENGINE: Mutex<Option<Arc<Models>>> = Mutex::new(None);

fn unpack(root: &Path, package: &SttPackage, name: &str) -> Result<Vec<u8>, String> {
    let asset = package
        .assets
        .iter()
        .find(|asset| asset.suffix == name)
        .ok_or("Неполный комплект TinyASR.")?;
    let bytes = std::fs::read(package.path(root, name))
        .map_err(|err| format!("Не удалось прочитать {name}: {err}"))?;
    if hex::encode(Sha256::digest(&bytes)) != asset.sha256 {
        return Err(format!(
            "Файл TinyASR {name} повреждён. Скачайте модель заново."
        ));
    }

    let mut data = Vec::new();
    GzDecoder::new(bytes.as_slice())
        .read_to_end(&mut data)
        .map_err(|err| format!("Не удалось распаковать {name}: {err}"))?;
    Ok(data)
}

fn engine(root: &Path, package: &SttPackage) -> Result<Arc<Models>, String> {
    if !package.files_available(root) {
        return Err("Загрузите все файлы TinyASR.".into());
    }
    let mut cached = ENGINE
        .lock()
        .map_err(|_| "Перезапустите локальный движок TinyASR.")?;
    if let Some(models) = cached.as_ref() {
        return Ok(Arc::clone(models));
    }

    let start = Instant::now();
    let mut models = Models::load(Files {
        asr: &unpack(root, package, TINYASR_ASR)?,
        vad: &unpack(root, package, TINYASR_VAD)?,
    })?;
    models.set_para(Some(&unpack(root, package, TINYASR_PAR)?))?;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    models.set_threads(threads);
    let models = Arc::new(models);
    *cached = Some(Arc::clone(&models));
    eprintln!(
        "[STT] TinyASR loaded: model={}, threads={threads}, elapsed_ms={}",
        package.id,
        start.elapsed().as_millis()
    );
    Ok(models)
}

pub(super) fn verify(root: &Path, package: &SttPackage) -> Result<(), String> {
    let models = engine(root, package)?;
    let mut session = Session::new(&models, &["ru"], Default::default());
    session.push(&[0.0; 8_000]);
    session.finish();
    Ok(())
}

fn installed(config: &RuntimeConfig, package: &SttPackage) -> HttpResult<Arc<Models>> {
    if !package.installed(&config.models_dir) {
        return Err((404, "Сначала скачайте модель TinyASR.".into()));
    }
    engine(&config.models_dir, package).map_err(|message| (500, message))
}

fn languages(language: &str) -> HttpResult<&'static [&'static str]> {
    let value = language.trim().to_ascii_lowercase();
    match value.split(['-', '_']).next().unwrap_or_default() {
        "auto" | "" => Ok(&[]),
        "en" => Ok(&["en"]),
        "ru" => Ok(&["ru"]),
        "uk" => Ok(&["uk"]),
        _ => Err((
            400,
            "tinyasr_language_not_supported: Для TinyASR выберите русский, английский, украинский или автоопределение языка."
                .into(),
        )),
    }
}

fn append(text: &mut String, words: &[Word]) {
    for word in words {
        if !word.join
            && !text.is_empty()
            && !text.ends_with(char::is_whitespace)
            && !word.text.starts_with(char::is_whitespace)
        {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

pub(super) fn transcribe(
    config: &RuntimeConfig,
    package: &SttPackage,
    multipart: MultipartData,
) -> HttpResult<String> {
    let models = installed(config, package)?;
    let langs = languages(
        multipart
            .fields
            .get("language")
            .map_or("auto", String::as_str),
    )?;
    let audio = read_wav_mono_16k(&multipart.file)?;
    let verbose = multipart
        .fields
        .get("response_format")
        .is_some_and(|s| s == "verbose_json");
    let mut text = String::new();
    let mut segments = Vec::new();

    if !is_low_signal_audio(&audio) {
        for words in Transcription::new(&models, &audio, langs, DEFAULT_BEAM) {
            append(&mut text, &words);
            if verbose {
                for word in words {
                    segments.push(json!({"start": word.start, "end": word.end, "text": word.text}));
                }
            }
        }
    }
    transcription_response(text, segments, &multipart.fields)
}

#[derive(Default)]
struct Transcript {
    committed: String,
    draft: String,
}

impl Transcript {
    fn update(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    append(&mut self.committed, &words);
                    self.draft.clear();
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    append(&mut self.committed, &words);
                    self.draft.clear();
                }
                Event::Partial { open, tail } => {
                    self.draft.clone_from(&self.committed);
                    append(&mut self.draft, &open);
                    append(&mut self.draft, &tail);
                }
                Event::Language(_) | Event::Eou { .. } => {}
            }
        }
    }

    fn display(&self) -> &str {
        if self.draft.is_empty() {
            &self.committed
        } else {
            &self.draft
        }
    }
}

pub(super) fn live(
    config: &RuntimeConfig,
    package: &SttPackage,
    language: &str,
    initial_pcm: &[u8],
    connection: &mut TcpStream,
) -> HttpResult<()> {
    let models = installed(config, package)?;
    let mut session = Session::new(&models, languages(language)?, Default::default());
    let mut transcript = Transcript::default();
    stream_live_pcm(initial_pcm, connection, |audio, finish| {
        if finish {
            transcript.update(session.finish());
            Ok(transcript.committed.clone())
        } else {
            transcript.update(session.push(audio));
            Ok(transcript.display().to_string())
        }
    })
}

pub(super) fn stream(
    config: &RuntimeConfig,
    package: &SttPackage,
    multipart: MultipartData,
    writer: &mut impl Write,
) -> HttpResult<()> {
    let models = installed(config, package)?;
    let langs = languages(
        multipart
            .fields
            .get("language")
            .map_or("auto", String::as_str),
    )?;
    let audio = read_wav_mono_16k(&multipart.file)?;
    write_ndjson_headers(writer)?;
    write_streaming_event(writer, "started", "", None)?;

    let mut text = String::new();
    let mut last = String::new();
    if !is_low_signal_audio(&audio) {
        // The complete recording is already available. Use the full-context pass.
        for words in Transcription::new(&models, &audio, langs, DEFAULT_BEAM) {
            append(&mut text, &words);
            write_streaming_partial_if_changed(writer, &mut last, &text)?;
        }
    }
    write_streaming_event(writer, "final", &text, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Word {
        Word {
            text: text.into(),
            start: 0.0,
            end: 1.0,
            join: false,
        }
    }

    #[test]
    fn only_allowed_languages_enter_the_decoder() {
        assert!(languages("auto").unwrap().is_empty());
        assert!(languages("").unwrap().is_empty());
        assert_eq!(languages("RU-ru").unwrap(), ["ru"]);
        assert_eq!(languages("uk").unwrap(), ["uk"]);
        assert_eq!(languages("en_US").unwrap(), ["en"]);
        assert_eq!(languages("fr").unwrap_err().0, 400);
    }

    #[test]
    fn partial_words_are_replaced_and_finish_can_reformat_all_commits() {
        let mut text = Transcript::default();
        text.update(vec![
            Event::Commit(vec![word("Раз.")]),
            Event::Partial {
                open: vec![word("Два")],
                tail: vec![word("три")],
            },
        ]);
        assert_eq!(text.display(), "Раз. Два три");
        text.update(vec![Event::Partial {
            open: vec![],
            tail: vec![word("Два.")],
        }]);
        assert_eq!(text.display(), "Раз. Два.");
        text.update(vec![Event::Commit(vec![word("Два.")])]);
        assert_eq!(text.committed, "Раз. Два.");
        text.update(vec![Event::Replace(vec![word("Раз.\n"), word("Два.")])]);
        assert_eq!(text.display(), "Раз.\nДва.");
    }
}
