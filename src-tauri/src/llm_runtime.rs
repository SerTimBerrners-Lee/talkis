use crate::logger;
use serde::Serialize;
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::process::{CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;

/// Name of the bundled `llama-server` sidecar (prepared by prepare-llm-sidecar.mjs).
const LLM_RUNTIME_NAME: &str = "talkis-llm";
const LLM_DEFAULT_PORT: u16 = 8011;
// Keep the managed runtime usable alongside local STT on 8–16 GB Windows
// machines. An 8192-token context can exhaust memory while llama.cpp creates
// its first context: the process exits before the selected model is persisted,
// so chat continues to report that no text model is configured.
const LLM_CONTEXT_SIZE: u32 = 4096;
pub const LLM_DOWNLOAD_PROGRESS_EVENT: &str = "local-llm-model-download-progress";

#[derive(Clone, Copy)]
struct LlmModelInfo {
    id: &'static str,
    file_name: &'static str,
    url: &'static str,
    label: &'static str,
    description: &'static str,
    size_label: &'static str,
    min_ram_gb: u32,
    profile_label: &'static str,
    languages_label: &'static str,
    speed: &'static str,
    accuracy: &'static str,
    language_label: &'static str,
    avatar_family: &'static str,
    recommended: bool,
}

/// Retired packages remain addressable by saved ID and file name.
static LLM_CATALOG: &[LlmModelInfo] = &[
    LlmModelInfo {
        id: "qvikhr-3-1.7b-noreasoning-q4",
        file_name: "QVikhr-3-1.7B-Instruction-noreasoning-Q4_K_M.gguf",
        url: "https://huggingface.co/Vikhrmodels/QVikhr-3-1.7B-Instruction-noreasoning-GGUF/resolve/f110f16bba76d25148374ca017e659343defe583/QVikhr-3-1.7B-Instruction-noreasoning-Q4_K_M.gguf",
        label: "QVikhr 3 1.7B NoReasoning",
        description: "Для русскоязычных саммари и редактирования текста без вывода рассуждений.",
        size_label: "1.1 ГБ",
        min_ram_gb: 8,
        profile_label: "Саммари",
        languages_label: "RU / EN",
        speed: "очень быстро",
        accuracy: "средняя+",
        language_label: "RU / EN",
        avatar_family: "qwen",
        recommended: true,
    },
    LlmModelInfo {
        id: "qwen3.5-0.8b-q4",
        file_name: "Qwen3.5-0.8B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/6ab461498e2023f6e3c1baea90a8f0fe38ab64d0/Qwen3.5-0.8B-Q4_K_M.gguf",
        label: "Qwen3.5 0.8B",
        description: "Компактная модель для коротких инструкций и правки текста.",
        size_label: "533 МБ",
        min_ram_gb: 8,
        profile_label: "Компактная",
        languages_label: "RU / EN / multi",
        speed: "очень быстро",
        accuracy: "средняя",
        language_label: "RU / EN / multi",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "lfm2.5-2.6b-q4",
        file_name: "LFM2.5-2.6B-Q4_K_M.gguf",
        url: "https://huggingface.co/LiquidAI/LFM2.5-2.6B-GGUF/resolve/e7caca5d835a3901a8e0d63e94009429bafafdfc/LFM2.5-2.6B-Q4_K_M.gguf",
        label: "LFM2.5 2.6B",
        description: "Модель Liquid AI для выполнения инструкций и форматирования текста.",
        size_label: "1.7 ГБ",
        min_ram_gb: 8,
        profile_label: "Инструкции",
        languages_label: "multi",
        speed: "быстро",
        accuracy: "средняя+",
        language_label: "multi",
        avatar_family: "liquid",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen3-4b-instruct-2507-q4",
        file_name: "Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/a06e946bb6b655725eafa393f4a9745d460374c9/Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
        label: "Qwen3 4B Instruct 2507",
        description: "Саммари и обработка текста по инструкции без режима рассуждений.",
        size_label: "2.5 ГБ",
        min_ram_gb: 8,
        profile_label: "Инструкции",
        languages_label: "RU / EN / multi",
        speed: "быстро",
        accuracy: "высокая",
        language_label: "RU / EN / multi",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen3.5-4b-q4",
        file_name: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        label: "Qwen3.5 4B",
        description: "Многоязычная модель для сводок, выделения решений и задач.",
        size_label: "2.7 ГБ",
        min_ram_gb: 8,
        profile_label: "Саммари",
        languages_label: "RU / EN / multi",
        speed: "средне",
        accuracy: "высокая",
        language_label: "RU / EN / multi",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen3-1.7b-instruct-q4",
        file_name: "Qwen3-1.7B-Q4_K_M.gguf",
        url: "https://huggingface.co/lm-kit/qwen-3-1.7b-instruct-gguf/resolve/main/Qwen3-1.7B-Q4_K_M.gguf",
        label: "Qwen3 1.7B Instruct",
        description: "Быстрая модель для коротких саммари и правки текста.",
        size_label: "1.2 ГБ",
        min_ram_gb: 8,
        profile_label: "Быстрая",
        languages_label: "RU / EN / multi",
        speed: "очень быстро",
        accuracy: "средняя+",
        language_label: "119+",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "granite-3.3-2b-instruct-q4",
        file_name: "granite-3.3-2b-instruct-Q4_K_M.gguf",
        url: "https://huggingface.co/ibm-granite/granite-3.3-2b-instruct-GGUF/resolve/main/granite-3.3-2b-instruct-Q4_K_M.gguf",
        label: "Granite 3.3 2B Instruct",
        description: "Компактная Apache 2.0 модель IBM для быстрых локальных задач и аккуратных деловых саммари.",
        size_label: "1.5 ГБ",
        min_ram_gb: 8,
        profile_label: "Open / быстрая",
        languages_label: "EN / code / multi",
        speed: "очень быстро",
        accuracy: "средняя",
        language_label: "12",
        avatar_family: "granite",
        recommended: false,
    },
    LlmModelInfo {
        id: "smollm3-3b-q4",
        file_name: "HuggingFaceTB_SmolLM3-3B-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/HuggingFaceTB_SmolLM3-3B-GGUF/resolve/main/HuggingFaceTB_SmolLM3-3B-Q4_K_M.gguf",
        label: "SmolLM3 3B",
        description: "Современная компактная Apache 2.0 модель Hugging Face: длинный контекст, reasoning, быстрый on-device режим.",
        size_label: "1.8 ГБ",
        min_ram_gb: 8,
        profile_label: "Open / reasoning",
        languages_label: "6 языков",
        speed: "быстро",
        accuracy: "средняя+",
        language_label: "6",
        avatar_family: "smollm",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen3-4b-instruct-q4",
        file_name: "Qwen3-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/lm-kit/qwen-3-4b-instruct-gguf/resolve/main/Qwen3-4B-Q4_K_M.gguf",
        label: "Qwen3 4B Instruct",
        description: "Баланс скорости и качества для более аккуратных саммари на машинах с запасом памяти.",
        size_label: "2.5 ГБ",
        min_ram_gb: 12,
        profile_label: "Баланс качества",
        languages_label: "RU / EN / multi",
        speed: "быстро",
        accuracy: "высокая",
        language_label: "119+",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "phi-4-mini-instruct-q4",
        file_name: "microsoft_Phi-4-mini-instruct-Q4_K_M.gguf",
        url: "https://huggingface.co/llmware/phi-4-mini-gguf/resolve/main/microsoft_Phi-4-mini-instruct-Q4_K_M.gguf",
        label: "Phi-4 Mini Instruct",
        description: "Лёгкая reasoning-модель Microsoft: хороша для структурирования, инструкций и плотных коротких ответов.",
        size_label: "2.3 ГБ",
        min_ram_gb: 12,
        profile_label: "Reasoning",
        languages_label: "EN / multi",
        speed: "быстро",
        accuracy: "высокая",
        language_label: "EN / multi",
        avatar_family: "microsoft",
        recommended: false,
    },
    LlmModelInfo {
        id: "gemma-3-4b-it-q4",
        file_name: "google_gemma-3-4b-it-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/google_gemma-3-4b-it-GGUF/resolve/main/google_gemma-3-4b-it-Q4_K_M.gguf",
        label: "Gemma 3 4B IT",
        description: "Современная instruction-модель Google с сильной мультиязычностью и хорошим качеством саммари.",
        size_label: "2.3 ГБ",
        min_ram_gb: 12,
        profile_label: "Качество",
        languages_label: "RU / EN / multi",
        speed: "быстро",
        accuracy: "высокая",
        language_label: "140+",
        avatar_family: "gemma",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen3-8b-instruct-q4",
        file_name: "Qwen3-8B-Q4_K_M.gguf",
        url: "https://huggingface.co/lm-kit/qwen-3-8b-instruct-gguf/resolve/main/Qwen3-8B-Q4_K_M.gguf",
        label: "Qwen3 8B Instruct",
        description: "Качественная модель для сложных и длинных текстов. Тяжелее по загрузке и памяти.",
        size_label: "4.7 ГБ",
        min_ram_gb: 16,
        profile_label: "Качество",
        languages_label: "RU / EN / multi",
        speed: "средне",
        accuracy: "максимальная",
        language_label: "119+",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen2.5-3b-instruct-q4",
        file_name: "Qwen2.5-3B-Instruct-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/Qwen2.5-3B-Instruct-GGUF/resolve/main/Qwen2.5-3B-Instruct-Q4_K_M.gguf",
        label: "Qwen2.5 3B Instruct",
        description: "Совместимая модель прошлого каталога. Оставлена для уже скачанных установок.",
        size_label: "2.0 ГБ",
        min_ram_gb: 8,
        profile_label: "Legacy",
        languages_label: "RU / EN / multi",
        speed: "быстро",
        accuracy: "средняя+",
        language_label: "119+",
        avatar_family: "qwen",
        recommended: false,
    },
    LlmModelInfo {
        id: "qwen2.5-7b-instruct-q4",
        file_name: "Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/Qwen2.5-7B-Instruct-GGUF/resolve/main/Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        label: "Qwen2.5 7B Instruct",
        description: "Совместимая качественная модель прошлого каталога. Новым установкам лучше выбрать Qwen3.",
        size_label: "4.7 ГБ",
        min_ram_gb: 16,
        profile_label: "Legacy",
        languages_label: "RU / EN / multi",
        speed: "средне",
        accuracy: "высокая",
        language_label: "119+",
        avatar_family: "qwen",
        recommended: false,
    },
];

fn model_info(id: &str) -> Option<&'static LlmModelInfo> {
    let normalized = id.trim();
    LLM_CATALOG.iter().find(|model| model.id == normalized)
}

struct RunningLlm {
    child: CommandChild,
    pid: u32,
    port: u16,
    model_id: String,
}

// The translation engine must never evict the user's active text model.
pub(crate) struct ManagedRuntime {
    running: Mutex<Option<RunningLlm>>,
    startup: tokio::sync::Mutex<()>,
    preferred_port: Option<u16>,
    ports: std::ops::Range<u16>,
}

impl ManagedRuntime {
    const fn new(preferred_port: Option<u16>, ports: std::ops::Range<u16>) -> Self {
        Self {
            running: Mutex::new(None),
            startup: tokio::sync::Mutex::const_new(()),
            preferred_port,
            ports,
        }
    }

    fn clear_if_pid(&self, pid: u32) {
        let mut guard = self.running.lock().unwrap_or_else(|err| err.into_inner());
        if guard.as_ref().map(|running| running.pid) == Some(pid) {
            *guard = None;
        }
    }

    pub(crate) fn stop(&self) {
        let mut guard = self.running.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(running) = guard.take() {
            let _ = running.child.kill();
        }
    }
}

static TEXT_RUNTIME: ManagedRuntime = ManagedRuntime::new(Some(LLM_DEFAULT_PORT), 18200..18250);
pub(crate) static TRANSLATION_RUNTIME: ManagedRuntime = ManagedRuntime::new(None, 18250..18300);

fn llama_stderr_is_error(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("error")
        || lower.contains("failed")
        || lower.contains("panic")
        || lower.contains("exception")
        || lower.contains("terminated")
}

fn drain_runtime_events(
    runtime: &'static ManagedRuntime,
    mut events: tauri::async_runtime::Receiver<CommandEvent>,
    pid: u32,
    model_id: String,
) {
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            match event {
                CommandEvent::Stderr(bytes) => {
                    let line = String::from_utf8_lossy(&bytes);
                    let line = line.trim();
                    if !line.is_empty() {
                        let message = format!("{} stderr: {}", model_id, line);
                        if llama_stderr_is_error(line) {
                            logger::log_error("LOCAL_LLM", &message);
                        } else {
                            logger::log_info("LOCAL_LLM", &message);
                        }
                    }
                }
                CommandEvent::Stdout(bytes) => {
                    let line = String::from_utf8_lossy(&bytes);
                    let line = line.trim();
                    if !line.is_empty() {
                        logger::log_info("LOCAL_LLM", &format!("{} stdout: {}", model_id, line));
                    }
                }
                CommandEvent::Error(err) => {
                    logger::log_error("LOCAL_LLM", &format!("{} event error: {}", model_id, err));
                }
                CommandEvent::Terminated(payload) => {
                    logger::log_error(
                        "LOCAL_LLM",
                        &format!(
                            "{} terminated: pid={} code={:?} signal={:?}",
                            model_id, pid, payload.code, payload.signal
                        ),
                    );
                    runtime.clear_if_pid(pid);
                    break;
                }
                _ => {}
            }
        }
    });
}

fn llm_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось найти папку данных Talkis: {}", err))
        .map(|dir| dir.join("models").join("llm"))
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    llm_dir(app)
}

fn model_path(app: &AppHandle, info: &LlmModelInfo) -> Result<PathBuf, String> {
    Ok(models_dir(app)?.join(info.file_name))
}

fn is_downloaded(app: &AppHandle, info: &LlmModelInfo) -> bool {
    model_path(app, info)
        .map(|path| path.is_file())
        .unwrap_or(false)
}

fn port_is_available(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

fn find_port(runtime: &ManagedRuntime) -> Result<u16, String> {
    runtime
        .preferred_port
        .into_iter()
        .chain(runtime.ports.clone())
        .find(|port| port_is_available(*port))
        .ok_or_else(|| "Нет свободного порта для локальной модели.".to_string())
}

/// OpenAI-compatible base URL llama-server exposes (so `/chat/completions` is appended).
fn base_url(port: u16) -> String {
    format!("http://127.0.0.1:{}/v1", port)
}

#[derive(Serialize, Clone)]
pub struct LlmDownloadProgress {
    model_id: String,
    status: String,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    percent: Option<u8>,
}

fn progress_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    total
        .filter(|value| *value > 0)
        .map(|value| ((downloaded.min(value) as f64 / value as f64) * 100.0).round() as u8)
}

/// In-flight download progress kept on the backend so the UI can restore it after
/// remounting (tab switch, window close), not just from live events.
fn download_registry() -> &'static Mutex<HashMap<String, LlmDownloadProgress>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, LlmDownloadProgress>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn emit_progress(app: &AppHandle, payload: LlmDownloadProgress) {
    {
        let mut registry = download_registry()
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if matches!(
            payload.status.as_str(),
            "downloaded" | "cancelled" | "error"
        ) {
            registry.remove(&payload.model_id);
        } else {
            registry.insert(payload.model_id.clone(), payload.clone());
        }
    }
    let _ = app.emit(LLM_DOWNLOAD_PROGRESS_EVENT, payload);
}

/// Removes the registry entry on any exit from `download_model`, so an errored
/// download never leaves a stuck "downloading" entry behind.
struct DownloadGuard(String);

impl Drop for DownloadGuard {
    fn drop(&mut self) {
        download_registry()
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .remove(&self.0);
    }
}

#[tauri::command]
pub fn get_llm_download_progress() -> Vec<LlmDownloadProgress> {
    download_registry()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .values()
        .cloned()
        .collect()
}

pub async fn download_model(app: &AppHandle, model_id: &str) -> Result<(), String> {
    let info = model_info(model_id)
        .ok_or_else(|| format!("Неизвестная локальная модель «{}»", model_id))?;
    crate::download_cancel::clear(info.id);
    let _guard = DownloadGuard(info.id.to_string());
    let dir = models_dir(app)?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|err| format!("Не удалось подготовить папку моделей: {}", err))?;

    let target = dir.join(info.file_name);
    if target.is_file() {
        emit_progress(
            app,
            LlmDownloadProgress {
                model_id: info.id.to_string(),
                status: "downloaded".to_string(),
                downloaded_bytes: 0,
                total_bytes: None,
                percent: Some(100),
            },
        );
        return Ok(());
    }

    crate::disk_space::ensure(&dir, 0)?;
    emit_progress(
        app,
        LlmDownloadProgress {
            model_id: info.id.to_string(),
            status: "starting".to_string(),
            downloaded_bytes: 0,
            total_bytes: None,
            percent: None,
        },
    );

    let client = reqwest::Client::builder()
        .pool_max_idle_per_host(0)
        .connect_timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let response = client
        .get(info.url)
        .send()
        .await
        .map_err(|err| format!("Не удалось скачать «{}»: {}", info.id, err))?
        .error_for_status()
        .map_err(|err| format!("Скачивание «{}» вернуло ошибку: {}", info.id, err))?;
    let total = response.content_length();
    let mut last_percent = None;
    let mut last_emitted = 0u64;
    let downloaded = crate::model_download::save(response, &target, |downloaded| {
        if crate::download_cancel::is_cancel_requested(info.id) {
            crate::download_cancel::clear(info.id);
            emit_progress(
                app,
                LlmDownloadProgress {
                    model_id: info.id.to_string(),
                    status: "cancelled".into(),
                    downloaded_bytes: downloaded,
                    total_bytes: total,
                    percent: None,
                },
            );
            return Err(crate::download_cancel::CANCELLED_MESSAGE.into());
        }
        let percent = progress_percent(downloaded, total);
        if percent != last_percent || downloaded.saturating_sub(last_emitted) >= 8 * 1024 * 1024 {
            emit_progress(
                app,
                LlmDownloadProgress {
                    model_id: info.id.to_string(),
                    status: "downloading".into(),
                    downloaded_bytes: downloaded,
                    total_bytes: total,
                    percent,
                },
            );
            last_percent = percent;
            last_emitted = downloaded;
        }
        Ok(())
    })
    .await?;
    emit_progress(
        app,
        LlmDownloadProgress {
            model_id: info.id.to_string(),
            status: "downloaded".to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total,
            percent: Some(100),
        },
    );

    Ok(())
}

async fn health_ok(client: &reqwest::Client, port: u16) -> bool {
    let url = format!("http://127.0.0.1:{}/health", port);
    matches!(
        client.get(&url).timeout(Duration::from_secs(2)).send().await,
        Ok(response) if response.status().is_success()
    )
}

async fn chat_completions_ready_with_timeout(
    client: &reqwest::Client,
    port: u16,
    timeout: Duration,
) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{}/v1/chat/completions", port);
    let payload = serde_json::json!({
        "model": "talkis-llm",
        "messages": [
            { "role": "system", "content": "Ответь одним словом." },
            { "role": "user", "content": "ping" }
        ],
        "temperature": 0.0,
        "max_tokens": 1,
        "stream": false
    });

    let response = client
        .post(&url)
        .json(&payload)
        .timeout(timeout)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if status.is_success() {
        Ok(())
    } else {
        let snippet: String = body.chars().take(500).collect();
        Err(format!("{}: {}", status, snippet))
    }
}

async fn chat_completions_ready(client: &reqwest::Client, port: u16) -> Result<(), String> {
    chat_completions_ready_with_timeout(client, port, Duration::from_secs(120)).await
}

/// Ensure the bundled llama-server is running with the requested model and return
/// its OpenAI-compatible base URL (`http://127.0.0.1:<port>/v1`).
pub async fn ensure_runtime(app: &AppHandle, model_id: &str) -> Result<String, String> {
    let info = model_info(model_id)
        .ok_or_else(|| format!("Неизвестная локальная модель «{}»", model_id))?;
    let path = model_path(app, info)?;
    if !path.is_file() {
        return Err(format!("Модель «{}» ещё не скачана", info.label));
    }

    ensure_model_runtime(&TEXT_RUNTIME, app, info.id, path).await
}

pub(crate) async fn ensure_model_runtime(
    runtime: &'static ManagedRuntime,
    app: &AppHandle,
    model_id: &str,
    path: PathBuf,
) -> Result<String, String> {
    let _startup = runtime.startup.lock().await;
    let client = reqwest::Client::builder()
        .no_proxy()
        .pool_max_idle_per_host(0)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let existing_port = {
        let guard = runtime
            .running
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if let Some(running) = guard.as_ref() {
            if running.model_id == model_id {
                Some(running.port)
            } else {
                None
            }
        } else {
            None
        }
    };

    if let Some(port) = existing_port {
        if health_ok(&client, port).await {
            // Translation requests are serialized and immediately run inference.
            // Avoid creating another context for a synthetic prompt per chunk.
            if std::ptr::eq(runtime, &TRANSLATION_RUNTIME) {
                return Ok(base_url(port));
            }
            match chat_completions_ready_with_timeout(&client, port, Duration::from_secs(8)).await {
                Ok(()) => return Ok(base_url(port)),
                Err(message) => logger::log_error(
                    "LOCAL_LLM",
                    &format!(
                        "Detected stale local LLM runtime on port {} ({}): {}",
                        port, model_id, message
                    ),
                ),
            }
        } else {
            logger::log_error(
                "LOCAL_LLM",
                &format!(
                    "Detected stopped local LLM runtime on port {} ({})",
                    port, model_id
                ),
            );
        }
    }

    runtime.stop();

    let port = find_port(runtime)?;
    let (events, child) = app
        .shell()
        .sidecar(LLM_RUNTIME_NAME)
        .map_err(|err| format!("Встроенный LLM-рантайм недоступен: {}", err))?
        .args([
            "-m",
            &path.to_string_lossy(),
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "-c",
            &LLM_CONTEXT_SIZE.to_string(),
            "--jinja",
        ])
        .spawn()
        .map_err(|err| format!("Не удалось запустить LLM-рантайм: {}", err))?;
    let pid = child.pid();

    {
        let mut guard = runtime
            .running
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        *guard = Some(RunningLlm {
            child,
            pid,
            port,
            model_id: model_id.to_string(),
        });
    }

    drain_runtime_events(runtime, events, pid, model_id.to_string());

    for _ in 0..180 {
        if runtime
            .running
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .as_ref()
            .map(|r| r.pid)
            != Some(pid)
        {
            return Err("Процесс локальной модели остановился при запуске.".to_string());
        }
        if health_ok(&client, port).await {
            if let Err(message) = chat_completions_ready(&client, port).await {
                logger::log_error(
                    "LOCAL_LLM",
                    &format!(
                        "llama-server chat/completions warmup failed on port {} ({}): {}",
                        port, model_id, message
                    ),
                );
                runtime.stop();
                return Err(format!(
                    "Локальный LLM-рантайм запустился, но не смог выполнить тестовый запрос к /v1/chat/completions: {}",
                    message
                ));
            }
            logger::log_info(
                "LOCAL_LLM",
                &format!("llama-server ready on port {} ({})", port, model_id),
            );
            return Ok(base_url(port));
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
    }

    runtime.stop();
    Err("Локальный LLM-рантайм не запустился (timeout)".to_string())
}

pub fn stop_runtime() {
    TEXT_RUNTIME.stop();
}

#[derive(Serialize)]
pub struct LocalLlmModel {
    id: String,
    label: String,
    description: String,
    file_name: String,
    size_label: String,
    min_ram_gb: u32,
    profile_label: String,
    languages_label: String,
    speed: String,
    accuracy: String,
    language_label: String,
    avatar_family: String,
    recommended: bool,
    downloaded: bool,
}

#[tauri::command]
pub fn list_local_llm_models(app: AppHandle) -> Vec<LocalLlmModel> {
    LLM_CATALOG
        .iter()
        .map(|model| LocalLlmModel {
            id: model.id.to_string(),
            label: model.label.to_string(),
            description: model.description.to_string(),
            file_name: model.file_name.to_string(),
            size_label: model.size_label.to_string(),
            min_ram_gb: model.min_ram_gb,
            profile_label: model.profile_label.to_string(),
            languages_label: model.languages_label.to_string(),
            speed: model.speed.to_string(),
            accuracy: model.accuracy.to_string(),
            language_label: model.language_label.to_string(),
            avatar_family: model.avatar_family.to_string(),
            recommended: model.recommended,
            downloaded: is_downloaded(&app, model),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_text_models_are_pinned_and_only_qvikhr_is_recommended() {
        assert_eq!(LLM_CATALOG[0].id, "qvikhr-3-1.7b-noreasoning-q4");
        assert!(LLM_CATALOG[0].recommended);
        assert_eq!(
            LLM_CATALOG.iter().filter(|model| model.recommended).count(),
            1
        );
        for id in [
            "qvikhr-3-1.7b-noreasoning-q4",
            "qwen3.5-0.8b-q4",
            "lfm2.5-2.6b-q4",
            "qwen3-4b-instruct-2507-q4",
            "qwen3.5-4b-q4",
        ] {
            let model = model_info(id).unwrap();
            assert!(model.url.ends_with(model.file_name));
            assert!(!model.url.contains("/main/"));
            assert_eq!(
                LLM_CATALOG
                    .iter()
                    .filter(|m| m.file_name == model.file_name)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn translation_has_a_separate_runtime_and_port_range() {
        assert!(TRANSLATION_RUNTIME.ports.start >= TEXT_RUNTIME.ports.end);
        assert!(!TRANSLATION_RUNTIME.ports.contains(&LLM_DEFAULT_PORT));
    }

    #[test]
    fn managed_runtime_uses_memory_safe_context_size() {
        assert_eq!(LLM_CONTEXT_SIZE, 4096);
    }

    #[test]
    fn catalog_keeps_legacy_qwen25_ids_for_existing_downloads() {
        assert!(model_info("qwen2.5-3b-instruct-q4").is_some());
        assert!(model_info("qwen2.5-7b-instruct-q4").is_some());
    }

    #[test]
    fn catalog_includes_modern_non_qwen_families() {
        assert!(model_info("granite-3.3-2b-instruct-q4").is_some());
        assert!(model_info("smollm3-3b-q4").is_some());
        assert!(model_info("phi-4-mini-instruct-q4").is_some());
        assert!(model_info("gemma-3-4b-it-q4").is_some());
    }

    #[test]
    fn llama_cpp_kernel_stderr_is_logged_as_info() {
        assert!(!llama_stderr_is_error(
            "ggml_metal_library_compile_pipeline: loaded kernel_mul_mv_q4_K_f32"
        ));
        assert!(llama_stderr_is_error("server failed to load model"));
    }
}

#[tauri::command]
pub async fn download_local_llm_model(app: AppHandle, model_id: String) -> Result<(), String> {
    download_model(&app, &model_id).await
}

#[tauri::command]
pub fn delete_local_llm_model(app: AppHandle, model_id: String) -> Result<(), String> {
    let info = model_info(&model_id)
        .ok_or_else(|| format!("Неизвестная локальная модель «{}»", model_id))?;

    let running_same = {
        let guard = TEXT_RUNTIME
            .running
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        guard
            .as_ref()
            .map(|running| running.model_id == info.id)
            .unwrap_or(false)
    };
    if running_same {
        stop_runtime();
    }

    let path = model_path(&app, info)?;
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|err| format!("Не удалось удалить модель: {}", err))?;
    }

    Ok(())
}

#[tauri::command]
pub async fn start_local_llm(app: AppHandle, model_id: String) -> Result<String, String> {
    ensure_runtime(&app, &model_id).await
}

#[tauri::command]
pub fn stop_local_llm() {
    stop_runtime();
}

#[derive(Serialize)]
pub struct LocalLlmStatus {
    running: bool,
    model_id: Option<String>,
    base_url: Option<String>,
}

#[tauri::command]
pub fn get_local_llm_status() -> LocalLlmStatus {
    let guard = TEXT_RUNTIME
        .running
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    match guard.as_ref() {
        Some(running) => LocalLlmStatus {
            running: true,
            model_id: Some(running.model_id.clone()),
            base_url: Some(base_url(running.port)),
        },
        None => LocalLlmStatus {
            running: false,
            model_id: None,
            base_url: None,
        },
    }
}
