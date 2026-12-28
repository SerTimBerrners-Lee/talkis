use super::{model_dir, split_translation_units, HY_MT};
use crate::{llm_runtime, logger};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::AppHandle;

pub(super) const FILE: &str = "Hy-MT3-1.8B-Q4_K_M.gguf";

// Hy-MT3 expects the full target name in the language of the instruction.
fn target_name(language: &str) -> Option<&'static str> {
    let tag = language.trim().to_ascii_lowercase().replace('_', "-");
    let code = match tag.as_str() {
        "zh-tw" | "zh-hant" | "zh-hk" | "zh-tr" => "zh-tr",
        "mn" | "mn-cyrl" => "mn-cyrl",
        "mn-mong" => "mn",
        "kk" | "kk-cyrl" => "kk-cyrl",
        "kk-arab" => "kk",
        "no" => "nb",
        "fil" => "tl",
        _ => tag.split('-').next()?,
    };

    Some(match code {
        "af" => "Afrikaans",
        "am" => "Amharic",
        "ar" => "Arabic",
        "as" => "Assamese",
        "az" => "Azerbaijani",
        "ba" => "Bashkir",
        "be" => "Belarusian",
        "bg" => "Bulgarian",
        "bn" => "Bengali",
        "bo" => "Tibetan",
        "ca" => "Catalan",
        "ceb" => "Cebuano",
        "ckb" => "Central Kurdish",
        "cs" => "Czech",
        "cy" => "Welsh",
        "da" => "Danish",
        "de" => "German",
        "el" => "Greek",
        "en" => "English",
        "eo" => "Esperanto",
        "es" => "Spanish",
        "et" => "Estonian",
        "eu" => "Basque",
        "fa" => "Persian",
        "fi" => "Finnish",
        "fr" => "French",
        "ga" => "Irish",
        "gd" => "Scottish Gaelic",
        "gl" => "Galician",
        "gu" => "Gujarati",
        "he" => "Hebrew",
        "hi" => "Hindi",
        "hr" => "Croatian",
        "ht" => "Haitian Creole",
        "hu" => "Hungarian",
        "hy" => "Armenian",
        "id" => "Indonesian",
        "is" => "Icelandic",
        "it" => "Italian",
        "ja" => "Japanese",
        "jv" => "Javanese",
        "ka" => "Georgian",
        "kk" => "Arabic Kazakh",
        "kk-cyrl" => "Cyrillic Kazakh",
        "km" => "Khmer",
        "kn" => "Kannada",
        "ko" => "Korean",
        "ku" => "Kurdish",
        "ky" => "Kyrgyz",
        "lb" => "Luxembourgish",
        "lo" => "Lao",
        "lt" => "Lithuanian",
        "lv" => "Latvian",
        "mg" => "Malagasy",
        "mk" => "Macedonian",
        "ml" => "Malayalam",
        "mn" => "Traditional Mongolian",
        "mn-cyrl" => "Cyrillic Mongolian",
        "mr" => "Marathi",
        "ms" => "Malay",
        "mt" => "Maltese",
        "my" => "Burmese",
        "nb" => "Norwegian",
        "ne" => "Nepali",
        "nl" => "Dutch",
        "nn" => "Norwegian Nynorsk",
        "or" => "Odia",
        "pa" => "Punjabi",
        "pl" => "Polish",
        "ps" => "Pashto",
        "pt" => "Portuguese",
        "ro" => "Romanian",
        "ru" => "Russian",
        "sa" => "Sanskrit",
        "sd" => "Sindhi",
        "si" => "Sinhala",
        "sk" => "Slovak",
        "sl" => "Slovenian",
        "so" => "Somali",
        "sq" => "Albanian",
        "sr" => "Serbian",
        "su" => "Sundanese",
        "sv" => "Swedish",
        "sw" => "Swahili",
        "ta" => "Tamil",
        "te" => "Telugu",
        "tg" => "Tajik",
        "th" => "Thai",
        "tk" => "Turkmen",
        "tl" => "Filipino",
        "tr" => "Turkish",
        "tt" => "Tatar",
        "ug" => "Uyghur",
        "uk" => "Ukrainian",
        "ur" => "Urdu",
        "uz" => "Uzbek",
        "vi" => "Vietnamese",
        "war" => "Waray",
        "yi" => "Yiddish",
        "yue" => "Cantonese",
        "zh" => "Chinese",
        "zh-tr" => "Traditional Chinese",
        _ => return None,
    })
}

fn payload(text: &str, target: &str) -> Value {
    let instruction = format!(
        "Translate the following text into {target}. Note that you should only output the translated result without any additional explanation:\n\n{text}"
    );
    json!({
        "model": HY_MT.provider,
        "messages": [{ "role": "user", "content": instruction }],
        "temperature": 0.0,
        "max_tokens": 2048,
        "stream": false
    })
}

fn translated_text(response: &Value) -> Result<&str, String> {
    if response
        .pointer("/choices/0/finish_reason")
        .and_then(Value::as_str)
        == Some("length")
    {
        return Err("Hy-MT3 не смог перевести весь фрагмент. Сократите текст.".into());
    }
    response
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| HY_MT.empty_result_error.to_string())
}

// Keep adjacent sentences together when they fit, including their original line breaks.
fn chunks(text: &str) -> Vec<(String, String)> {
    const MAX_CHARS: usize = 1000;
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut separator = String::new();
    for unit in split_translation_units(text) {
        if !current.is_empty()
            && current.chars().count() + separator.len() + unit.text.chars().count() > MAX_CHARS
        {
            chunks.push((std::mem::take(&mut current), std::mem::take(&mut separator)));
        }
        current.push_str(&separator);
        current.push_str(&unit.text);
        separator = unit.separator;
        while let Some((end, _)) = current.char_indices().nth(MAX_CHARS) {
            let cut = current[..end].rfind(char::is_whitespace).filter(|i| *i > 0);
            let boundary = cut.unwrap_or(end);
            let rest = current.split_off(boundary);
            let next = rest.trim_start();
            let gap = &rest[..rest.len() - next.len()];
            chunks.push((std::mem::take(&mut current), gap.to_string()));
            current.push_str(next);
        }
    }
    if !current.is_empty() {
        chunks.push((current, separator));
    }
    chunks
}

pub(super) async fn translate(
    app: &AppHandle,
    text: &str,
    language: &str,
) -> Result<String, String> {
    let target = target_name(language).ok_or("Hy-MT3 не поддерживает выбранный язык перевода.")?;
    // The local sidecar serves one request at a time. Queue selections so a
    // long translation cannot be mistaken for an unresponsive process.
    static REQUEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = REQUEST.lock().await;
    let path = model_dir(app, &HY_MT)?.join(FILE);
    if !path.is_file() {
        return Err(HY_MT.not_installed_error.into());
    }
    let base = llm_runtime::ensure_model_runtime(
        &llm_runtime::TRANSLATION_RUNTIME,
        app,
        HY_MT.provider,
        path,
    )
    .await?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|err| err.to_string())?;
    let parts = chunks(text);
    logger::log_info(
        "LOCAL_TRANSLATOR",
        &format!("Hy-MT3 target={target}, parts={}", parts.len()),
    );
    let mut result = String::new();
    for (part, separator) in parts {
        let response = client
            .post(format!("{base}/chat/completions"))
            .json(&payload(&part, target))
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|err| format!("Ошибка перевода Hy-MT3: {err}"))?
            .json::<Value>()
            .await
            .map_err(|err| format!("Ошибка ответа Hy-MT3: {err}"))?;
        result.push_str(translated_text(&response)?);
        result.push_str(&separator);
    }
    if result.trim().is_empty() {
        return Err(HY_MT.empty_result_error.into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_full_language_names_and_only_one_user_message() {
        assert_eq!(target_name("ru-RU"), Some("Russian"));
        assert_eq!(target_name("uk"), Some("Ukrainian"));
        assert_eq!(target_name("zh-Hant"), Some("Traditional Chinese"));
        assert_eq!(target_name("auto"), None);
        let request = payload("Hello", "Russian");
        let messages = request["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"], "user");
        let prompt = messages[0]["content"].as_str().unwrap();
        assert!(prompt.contains("into Russian."));
        assert!(prompt.ends_with("\n\nHello"));
    }

    #[test]
    fn preserves_unicode_and_whitespace_at_chunk_boundaries() {
        let text = format!(
            "{}\n\n{}.\nТретья часть.",
            "Длинное слово. ".repeat(150).trim(),
            "字".repeat(2025)
        );
        let parts = chunks(&text);
        assert!(parts
            .iter()
            .all(|(part, _)| (1..=1000).contains(&part.chars().count())));
        assert_eq!(
            parts
                .into_iter()
                .map(|(part, gap)| part + &gap)
                .collect::<String>(),
            text
        );
    }

    #[test]
    fn rejects_incomplete_translations() {
        assert!(translated_text(&json!({"choices": []})).is_err());
        assert!(translated_text(
            &json!({"choices": [{"finish_reason":"length","message":{"content":"a"}}]})
        )
        .is_err());
        assert_eq!(
            translated_text(&json!({"choices": [{"message":{"content":" Привет "}}]})).unwrap(),
            "Привет"
        );
    }
}
