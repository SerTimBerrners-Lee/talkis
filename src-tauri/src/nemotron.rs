//! Pinned GGUF packages shared by the desktop installer and the speech sidecar.

pub struct Package {
    pub id: &'static str,
    pub aliases: &'static [&'static str],
    pub file: &'static str,
    pub url: &'static str,
}

pub const UNIFIED: Package = Package {
    id: "nvidia/nemotron-labs-unified-asr-0.6b-q4",
    aliases: &[
        "nemotron-labs-unified-asr-06b-q4",
        "nemotron-labs-unified-asr-0.6b-q4",
        "nvidia/nemotron-labs-unified-asr-0.6b",
    ],
    file: "nemotron-labs-unified-asr-0.6b-Q4_K_M.gguf",
    url: "https://huggingface.co/handy-computer/nemotron-labs-unified-asr-0.6b-gguf/resolve/b4e9896606dea32ab54d35ad8751e54864fb1af2/nemotron-labs-unified-asr-0.6b-Q4_K_M.gguf",
};

// The original unqualified 3.5 ID belongs to Q8. Never reuse its marker or file.
pub const STREAMING_Q4: Package = Package {
    id: "nvidia/nemotron-3.5-asr-streaming-0.6b-q4",
    aliases: &[
        "nemotron-35-asr-streaming-06b-q4",
        "nemotron-3.5-asr-streaming-0.6b-q4",
    ],
    file: "nemotron-3.5-asr-streaming-0.6b-Q4_K_M.gguf",
    url: "https://huggingface.co/handy-computer/nemotron-3.5-asr-streaming-0.6b-gguf/resolve/53ce288f69326b415aeef030cfcb02a08a8096dd/nemotron-3.5-asr-streaming-0.6b-Q4_K_M.gguf",
};
