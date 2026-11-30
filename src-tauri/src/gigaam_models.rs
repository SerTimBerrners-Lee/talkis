use std::path::{Path, PathBuf};

pub const V4_ID: &str = "ai-sage/GigaAM-v4";
pub const MULTILINGUAL_ID: &str = "ai-sage/GigaAM-Multilingual-v2";

pub struct Asset {
    pub suffix: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

pub struct GigaamModel {
    pub id: &'static str,
    pub prefix: &'static str,
    pub source: &'static str,
    pub assets: [Asset; 4],
}

const MEL: Asset = Asset {
    suffix: "_mel.npz",
    bytes: 43_014,
    sha256: "8c6fe983296b38324dc41bff809d65dd9199d064f7873936d0b9e71f2e53784d",
};

pub const MODELS: &[GigaamModel] = &[
    GigaamModel {
        id: V4_ID,
        prefix: "v4_rnnt",
        source: "https://huggingface.co/ai-babai/gigaam-v4-onnx/resolve/b383b237364db47ff2e0682cde51be5396c97b7b/rnnt/",
        assets: [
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
    GigaamModel {
        id: MULTILINGUAL_ID,
        prefix: "multilingual_v2_rnnt",
        source: "https://huggingface.co/ai-babai/gigaam-multilingual-v2-onnx/resolve/a9885c32af82df8fc72f0659c9bab5599e566290/",
        assets: [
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
            Asset {
                suffix: "_e2e_tokenizer.model",
                bytes: 54_214,
                sha256: "3b049685e51a893350452f31613b47f4bd7640857f53facdf32266de82df3c0a",
            },
            MEL,
        ],
    },
];

pub fn find(id: &str) -> Option<&'static GigaamModel> {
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

impl GigaamModel {
    pub fn path(&self, models: &Path, suffix: &str) -> PathBuf {
        models
            .join(self.prefix)
            .join(format!("{}{suffix}", self.prefix))
    }

    pub fn ready_marker(&self, models: &Path) -> PathBuf {
        models.join(self.prefix).join("ready-v1")
    }

    pub fn files_available(&self, models: &Path) -> bool {
        runtime_directory(models)
            .join(runtime_library_name())
            .is_file()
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
    fn downloaded_files_only_become_selectable_after_the_exact_model_is_verified() {
        let root = tempfile::tempdir().unwrap();
        let models = root.path();
        let model = GigaamModel {
            id: V4_ID,
            prefix: "v4_rnnt",
            source: "",
            assets: ["_encoder", "_decoder", "_tokenizer", "_frontend"].map(|suffix| Asset {
                suffix,
                bytes: 1,
                sha256: "",
            }),
        };
        fs::create_dir(models.join(model.prefix)).unwrap();
        fs::create_dir(runtime_directory(models)).unwrap();
        fs::write(runtime_directory(models).join(runtime_library_name()), b"1").unwrap();
        for asset in &model.assets {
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
