use std::path::{Path, PathBuf};

pub const V4_ID: &str = "ai-sage/GigaAM-v4";
pub const V4_STREAMING_ID: &str = "ai-sage/GigaAM-v4-streaming";
pub const MULTILINGUAL_ID: &str = "ai-sage/GigaAM-Multilingual-v2";
pub const MULTILINGUAL_STREAMING_ID: &str = "ai-sage/GigaAM-Multilingual-v2-streaming";
pub const TINYASR_ID: &str = "TelegramMessenger/TinyASR-en-ru-uk";

pub const TINYASR_ASR: &str = "en-ru-uk.tzf.gz";
pub const TINYASR_VAD: &str = "silero_vad.onnx.gz";
pub const TINYASR_PAR: &str = "tinypar.tpar.gz";

pub struct Asset {
    pub suffix: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

pub struct SttPackage {
    pub id: &'static str,
    pub prefix: &'static str,
    pub source: &'static str,
    pub assets: &'static [Asset],
    pub archive: Option<Archive>,
}

pub struct Archive {
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    // (Name in the archive, suffix of the local file.)
    pub members: &'static [(&'static str, &'static str)],
}

const V4_SOURCE: &str =
    "https://huggingface.co/ai-babai/gigaam-v4-onnx/resolve/b383b237364db47ff2e0682cde51be5396c97b7b/rnnt/";
const MULTILINGUAL_SOURCE: &str =
    "https://huggingface.co/ai-babai/gigaam-multilingual-v2-onnx/resolve/a9885c32af82df8fc72f0659c9bab5599e566290/";

const MEL: Asset = Asset {
    suffix: "_mel.npz",
    bytes: 43_014,
    sha256: "8c6fe983296b38324dc41bff809d65dd9199d064f7873936d0b9e71f2e53784d",
};
const MULTILINGUAL_TOKENIZER: Asset = Asset {
    suffix: "_e2e_tokenizer.model",
    bytes: 54_214,
    sha256: "3b049685e51a893350452f31613b47f4bd7640857f53facdf32266de82df3c0a",
};

pub const MODELS: &[SttPackage] = &[
    SttPackage {
        id: V4_ID,
        prefix: "v4_rnnt",
        source: V4_SOURCE,
        archive: None,
        assets: &[
            Asset {
                suffix: "_encoder.int8.onnx",
                bytes: 242_532_777,
                sha256: "4cc7dd3e2a5f1503239df920976d419287f67df87f1849fff0c34ce4b3d58e20",
            },
            Asset {
                suffix: "_advance.onnx",
                bytes: 12_753_376,
                sha256: "d992302d83f03367202d4200cbdf2f74e65cb36d1e553f5ce330e73f26949b45",
            },
            Asset {
                suffix: "_e2e_tokenizer.model",
                bytes: 14_686,
                sha256: "f547bcb38e071694ef1ddb25d9d40c86b4ab88cd0b16ab9fd52f27dd52c48e39",
            },
            MEL,
        ],
    },
    SttPackage {
        id: V4_STREAMING_ID,
        prefix: "v4_rnnt_640ms",
        source: "https://huggingface.co/ai-babai/gigaam-v4-onnx/resolve/868283a297ad4a85b73ad06a080950d0e0aec07e/rnnt-streaming-640ms/",
        archive: None,
        assets: &[
            Asset {
                suffix: "_stream_step.int8.onnx",
                bytes: 241_144_602,
                sha256: "c0eb2185b884ceaef5f0ab79d01f6032591577f1aabbf04b85e7e157436ed69c",
            },
            Asset {
                suffix: "_stream_frontend.onnx",
                bytes: 3_228_803,
                sha256: "ace0f495c4f57cf8c09e1c961e7b811693b26066627bd7e2dddb46548fe2a570",
            },
            Asset {
                suffix: "_e2e_decoder.onnx",
                bytes: 4_599_971,
                sha256: "9d670e5d65660991c9b4bc634ebbbb1833b7ae2e591bcdf02b64087742fc9012",
            },
            Asset {
                suffix: "_e2e_joint.onnx",
                bytes: 2_712_939,
                sha256: "2562c6928dddd340910e8fec75094417d7cbadea7dcea7d4df99892397a19cff",
            },
            Asset {
                suffix: "_e2e_tokenizer.model",
                bytes: 14_686,
                sha256: "f547bcb38e071694ef1ddb25d9d40c86b4ab88cd0b16ab9fd52f27dd52c48e39",
            },
            MEL,
        ],
    },
    SttPackage {
        id: MULTILINGUAL_ID,
        prefix: "multilingual_v2_rnnt",
        source: MULTILINGUAL_SOURCE,
        archive: None,
        assets: &[
            Asset {
                suffix: "_encoder.int8.onnx",
                bytes: 787_823_851,
                sha256: "0c460231ed0d57e2f6251601d5459dd05cf55ab6a50b55ae2de9333f5bf58d3d",
            },
            Asset {
                suffix: "_advance.onnx",
                bytes: 23_009_508,
                sha256: "7cba5f1245f9c14d2b9ec70c33d49b83babd864bb6753e8b6031dd4d7f1e80cc",
            },
            MULTILINGUAL_TOKENIZER,
            MEL,
        ],
    },
    SttPackage {
        id: MULTILINGUAL_STREAMING_ID,
        prefix: "multilingual_v2_rnnt_streaming",
        source: MULTILINGUAL_SOURCE,
        archive: Some(Archive {
            url: "https://huggingface.co/Tdhdcd/gigaam-multilingual-v2-rnnt-stream-int8-onnx/resolve/286bde65b08e42a7219a9c46b0dc4f7636703fa1/gigaam-multilingual-v2-rnnt-stream-int8.tar",
            bytes: 801_853_440,
            sha256: "006c5ea1cc30d14e89745f9395b5ee6fcd4b0bf0296dad5d4f2750b95ee55e96",
            members: &[
                ("frontend.onnx", "_stream_frontend.onnx"),
                ("step.onnx", "_stream_step.int8.onnx"),
                ("decoder.onnx", "_e2e_decoder.onnx"),
                ("joint.onnx", "_e2e_joint.onnx"),
            ],
        }),
        assets: &[
            Asset {
                suffix: "_stream_frontend.onnx",
                bytes: 8_688_958,
                sha256: "c4e85b42315dce85fd0edb2284783d2842e6ba6dc510cabd5b8b167399e108bd",
            },
            Asset {
                suffix: "_stream_step.int8.onnx",
                bytes: 777_795_412,
                sha256: "4dc80613ab8e6a1591c05de63450fd991b8388be4a2decc958136741f7788ef9",
            },
            Asset {
                suffix: "_e2e_decoder.onnx",
                bytes: 8_442_532,
                sha256: "700cb6ba63077e27810a5f686c610063109684f24f72cba880beacac771a338d",
            },
            Asset {
                suffix: "_e2e_joint.onnx",
                bytes: 6_895_188,
                sha256: "da60fae34213c6da2c747c7baeef693747994c2b0c71bc575925261fbdc90085",
            },
            MULTILINGUAL_TOKENIZER,
            MEL,
        ],
    },
    SttPackage {
        id: TINYASR_ID,
        prefix: "tinyasr-en-ru-uk",
        source: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/7a22af6ecb5b28aab96afb92be6b528b079a4d7d/models/",
        archive: None,
        assets: &[
            Asset {
                suffix: TINYASR_ASR,
                bytes: 33_400_935,
                sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
            },
            Asset {
                suffix: TINYASR_VAD,
                bytes: 1_936_861,
                sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
            },
            Asset {
                suffix: TINYASR_PAR,
                bytes: 714_826,
                sha256: "cc84c450dd4e4fd84932e09f1e4154cced22ce2026a2e949d26ceeca072a4d50",
            },
        ],
    },
];

pub fn find(id: &str) -> Option<&'static SttPackage> {
    MODELS
        .iter()
        .find(|model| model.id.eq_ignore_ascii_case(id.trim()))
}

pub fn runtime_library_name() -> &'static str {
    if cfg!(windows) {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.1.23.2.dylib"
    } else {
        "libonnxruntime.so.1.23.2"
    }
}

pub fn runtime_directory(models: &Path) -> PathBuf {
    models.join("onnxruntime-1.23.2")
}

impl SttPackage {
    pub fn needs_onnx_runtime(&self) -> bool {
        self.id != TINYASR_ID
    }

    pub fn supports_streaming(&self) -> bool {
        matches!(
            self.id,
            V4_STREAMING_ID | MULTILINGUAL_STREAMING_ID | TINYASR_ID
        )
    }

    fn file_name(&self, suffix: &str) -> String {
        if self.id == TINYASR_ID {
            suffix.to_string()
        } else {
            format!("{}{suffix}", self.prefix)
        }
    }

    pub fn asset_url(&self, asset: &Asset) -> String {
        if self.id == MULTILINGUAL_STREAMING_ID {
            return format!("{MULTILINGUAL_SOURCE}multilingual_v2_rnnt{}", asset.suffix);
        }
        if self.id == V4_STREAMING_ID && asset.suffix == MEL.suffix {
            return format!("{V4_SOURCE}v4_rnnt{}", MEL.suffix);
        }
        format!("{}{}", self.source, self.file_name(asset.suffix))
    }

    pub fn path(&self, models: &Path, suffix: &str) -> PathBuf {
        models.join(self.prefix).join(self.file_name(suffix))
    }

    pub fn ready_marker(&self, models: &Path) -> PathBuf {
        models.join(self.prefix).join("ready-v1")
    }

    pub fn files_available(&self, models: &Path) -> bool {
        (!self.needs_onnx_runtime()
            || runtime_directory(models)
                .join(runtime_library_name())
                .is_file())
            && self.assets.iter().all(|asset| {
                self.path(models, asset.suffix)
                    .metadata()
                    .is_ok_and(|file| file.is_file() && file.len() == asset.bytes)
            })
    }

    pub fn installed(&self, models: &Path) -> bool {
        self.files_available(models)
            && std::fs::read_to_string(self.ready_marker(models))
                .is_ok_and(|value| value == self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn tinyasr_uses_three_pinned_files_and_no_external_runtime() {
        let package = find(TINYASR_ID).unwrap();
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        assert!(package.supports_streaming());
        assert!(!package.needs_onnx_runtime());
        assert_eq!(
            package.assets.iter().map(|a| a.bytes).sum::<u64>(),
            36_052_622
        );
        fs::create_dir(dir.join(package.prefix)).unwrap();
        for asset in package.assets {
            let path = package.path(dir, asset.suffix);
            assert!(package
                .asset_url(asset)
                .ends_with(&format!("/models/{}", asset.suffix)));
            assert_eq!(path.file_name().unwrap(), asset.suffix);
            fs::File::create(path)
                .unwrap()
                .set_len(asset.bytes)
                .unwrap();
        }
        assert!(!package.installed(dir));
        fs::write(package.ready_marker(dir), TINYASR_ID).unwrap();
        assert!(package.installed(dir));
        fs::write(package.path(dir, TINYASR_VAD), b"truncated").unwrap();
        assert!(!package.installed(dir));
    }

    #[test]
    fn downloaded_files_only_become_selectable_after_the_exact_model_is_verified() {
        let root = tempfile::tempdir().unwrap();
        let models = root.path();
        const TEST_ASSETS: &[Asset] = &[
            Asset {
                suffix: "_encoder",
                bytes: 1,
                sha256: "",
            },
            Asset {
                suffix: "_decoder",
                bytes: 1,
                sha256: "",
            },
            Asset {
                suffix: "_tokenizer",
                bytes: 1,
                sha256: "",
            },
            Asset {
                suffix: "_frontend",
                bytes: 1,
                sha256: "",
            },
        ];
        let model = SttPackage {
            id: V4_ID,
            prefix: "v4_rnnt",
            source: "",
            archive: None,
            assets: TEST_ASSETS,
        };
        fs::create_dir(models.join(model.prefix)).unwrap();
        fs::create_dir(runtime_directory(models)).unwrap();
        fs::write(runtime_directory(models).join(runtime_library_name()), b"1").unwrap();
        for asset in model.assets {
            fs::write(model.path(models, asset.suffix), b"1").unwrap();
        }
        assert!(model.files_available(models));
        assert!(!model.installed(models));

        fs::write(model.ready_marker(models), MULTILINGUAL_ID).unwrap();
        assert!(!model.installed(models));
        fs::write(model.ready_marker(models), V4_ID).unwrap();
        assert!(model.installed(models));

        fs::remove_file(model.path(models, "_decoder")).unwrap();
        assert!(!model.installed(models));
    }
}
