use std::sync::OnceLock;
use tinyasr::{Files, Models, Transcription, DEFAULT_BEAM};

const MAX_SAMPLES: usize = 16_000 * 15;
static MODEL: OnceLock<Result<Models, String>> = OnceLock::new();

fn model() -> Result<&'static Models, &'static str> {
    MODEL
        .get_or_init(|| {
            let mut engine = Models::load(Files {
                asr: include_bytes!(concat!(env!("OUT_DIR"), "/en-ru-uk.tzf")),
                vad: include_bytes!(concat!(env!("OUT_DIR"), "/silero_vad.onnx")),
            })?;
            engine.set_threads(1);
            Ok(engine)
        })
        .as_ref()
        .map_err(|_| "model")
}

pub fn recognize(samples: &[i16]) -> Result<String, &'static str> {
    if samples.is_empty() || samples.len() > MAX_SAMPLES {
        return Err("length");
    }
    let audio: Vec<f32> = samples.iter().map(|&n| n as f32 / 32768.0).collect();
    let peak = audio.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
    let power = audio.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / audio.len() as f64;
    if peak < 0.001 && power < 1e-8 {
        return Ok(String::new());
    }

    let mut text = String::new();
    for part in Transcription::new(model()?, &audio, &["ru"], DEFAULT_BEAM) {
        for word in part {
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
    Ok(text.trim().to_owned())
}

/// # Safety
/// The caller owns non-overlapping PCM16 and UTF-8 buffers of the given lengths
/// and keeps them valid for the duration of this call. Returns a byte count.
#[no_mangle]
pub unsafe extern "C" fn talkis_watch_recognize(
    pcm: *const i16,
    count: usize,
    output: *mut u8,
    capacity: usize,
) -> i32 {
    if pcm.is_null() || output.is_null() || !(1..=MAX_SAMPLES).contains(&count) {
        return -1;
    }
    let samples = unsafe { std::slice::from_raw_parts(pcm, count) };
    match std::panic::catch_unwind(|| recognize(samples)) {
        Ok(Ok(value)) if value.len() <= capacity => {
            unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), output, value.len()) };
            value.len() as i32
        }
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_or_oversized_audio() {
        assert!(recognize(&[]).is_err());
        assert!(recognize(&vec![1; MAX_SAMPLES + 1]).is_err());
    }

    #[test]
    fn low_signal_has_no_text() {
        assert_eq!(recognize(&[2; 16_000]).unwrap(), "");
    }

    #[test]
    fn ffi_refuses_missing_buffers() {
        let result =
            unsafe { talkis_watch_recognize(std::ptr::null(), 1, std::ptr::null_mut(), 0) };
        assert_eq!(result, -1);
    }

    #[test]
    fn russian_pack_loads() {
        assert!(model().unwrap().langs().iter().any(|lang| *lang == "ru"));
    }
}
