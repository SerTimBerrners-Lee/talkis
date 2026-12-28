use super::{build_chatml, message_content};
use llama_cpp_2::model::AddBos;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Profile {
    Native,
    HyMt,
    Qwen35,
    Liquid,
}

impl Profile {
    pub(super) fn for_model(path: &Path) -> Self {
        match path.file_name().and_then(|name| name.to_str()) {
            Some("Hy-MT3-1.8B-Q4_K_M.gguf") => Self::HyMt,
            Some("Qwen3.5-0.8B-Q4_K_M.gguf" | "Qwen3.5-4B-Q4_K_M.gguf") => Self::Qwen35,
            Some("LFM2.5-2.6B-Q4_K_M.gguf") => Self::Liquid,
            _ => Self::Native,
        }
    }

    // llama.cpp's template detector otherwise selects Hunyuan-VL for Hy-MT3
    // and drops the generation suffixes of the ChatML variants.
    pub(super) fn prompt(self, messages: &[Value]) -> Option<String> {
        match self {
            Self::Native => None,
            Self::HyMt => {
                let mut prompt = String::from("<｜hy_begin▁of▁sentence｜>");
                for message in messages {
                    let content = message_content(message);
                    match message["role"].as_str() {
                        Some("system") => {
                            prompt.push_str(&format!("{content}<｜hy_place▁holder▁no▁3｜>"))
                        }
                        Some("assistant") => prompt.push_str(&format!(
                            "<｜hy_Assistant｜>{content}<｜hy_place▁holder▁no▁2｜>"
                        )),
                        _ => prompt.push_str(&format!("<｜hy_User｜>{content}")),
                    }
                }
                prompt.push_str("<｜hy_Assistant｜>");
                Some(prompt)
            }
            Self::Qwen35 => Some(build_chatml(messages) + "<think>\n\n</think>\n\n"),
            Self::Liquid => Some(format!("<|startoftext|>{}<think>", build_chatml(messages))),
        }
    }

    pub(super) fn add_bos(self) -> AddBos {
        match self {
            Self::HyMt | Self::Liquid => AddBos::Never,
            _ => AddBos::Always,
        }
    }

    pub(super) fn answer(self, content: &str) -> &str {
        match self {
            Self::Liquid => content
                .split_once("</think>")
                .map_or("", |(_, answer)| answer.trim()),
            _ => content.trim(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hy_mt_places_role_tokens_before_content() {
        let profile = Profile::for_model(Path::new("Hy-MT3-1.8B-Q4_K_M.gguf"));
        let messages = [json!({"role":"user", "content":"Hello"})];
        assert_eq!(
            profile.prompt(&messages).unwrap(),
            "<｜hy_begin▁of▁sentence｜><｜hy_User｜>Hello<｜hy_Assistant｜>"
        );
        assert_eq!(profile.add_bos(), AddBos::Never);
    }

    #[test]
    fn short_answers_do_not_contain_reasoning() {
        let messages = [json!({"role":"user", "content":"Привет"})];
        assert!(Profile::Qwen35
            .prompt(&messages)
            .unwrap()
            .ends_with("<think>\n\n</think>\n\n"));
        assert!(Profile::Liquid
            .prompt(&messages)
            .unwrap()
            .ends_with("assistant\n<think>"));
        assert_eq!(
            Profile::Liquid.answer("draft</think>\n\nПривет!"),
            "Привет!"
        );
        assert_eq!(Profile::Liquid.answer("incomplete"), "");
        assert!(Profile::for_model(Path::new("Qwen3-1.7B-Q4_K_M.gguf"))
            .prompt(&messages)
            .is_none());
    }
}
