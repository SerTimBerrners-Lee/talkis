//! A stalled WebView2 browser can block the very thread that delivers
//! ProcessFailed. Never call Tauri or COM from the independent observer.
mod wait_chain;

use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tauri::{WebviewWindow, WindowEvent};
use windows_sys::Win32::{
    Foundation::{HWND, WAIT_TIMEOUT},
    System::Threading::{GetCurrentThreadId, TerminateProcess, WaitForSingleObject},
    UI::WindowsAndMessaging::IsWindowVisible,
};

use crate::{call_capture, live_translation, logger, native_voice_recorder};

const SAMPLE: Duration = Duration::from_secs(5);
const REQUIRED_WAITS: u8 = 3;
static UI_PROGRESS: AtomicUsize = AtomicUsize::new(0);
static WIDGET_IDLE: AtomicBool = AtomicBool::new(false);
static SETTINGS: AtomicUsize = AtomicUsize::new(0);
static TEXT_OVERLAY: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn ui_progress() {
    UI_PROGRESS.fetch_add(1, Ordering::Relaxed);
}

#[tauri::command]
pub(crate) fn report_widget_idle(window: WebviewWindow, idle: bool) {
    if window.label() == "widget" {
        WIDGET_IDLE.store(idle, Ordering::Release);
    }
}

pub(crate) fn track_auxiliary_window(window: &WebviewWindow) {
    let slot = match window.label() {
        "settings" => &SETTINGS,
        "widget-text" => &TEXT_OVERLAY,
        _ => return,
    };
    let handle = window.hwnd().map_or(usize::MAX, |hwnd| hwnd.0 as usize);
    slot.store(handle, Ordering::Release);
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = slot.compare_exchange(handle, 0, Ordering::AcqRel, Ordering::Acquire);
        }
    });
}

fn hidden_or_closed(slot: &AtomicUsize) -> bool {
    match slot.load(Ordering::Acquire) {
        0 => true,
        usize::MAX => false,
        hwnd => unsafe { IsWindowVisible(hwnd as HWND) == 0 },
    }
}

fn can_recover() -> bool {
    // The browser is shared by the widget, overlays and settings. Protect
    // unsaved edits, WebView microphone fallback and in-flight work.
    WIDGET_IDLE.load(Ordering::Acquire)
        && hidden_or_closed(&SETTINGS)
        && hidden_or_closed(&TEXT_OVERLAY)
        && !native_voice_recorder::is_active()
        && !call_capture::has_active_sessions()
        && !live_translation::is_active()
}

pub(crate) fn watch_widget(window: &WebviewWindow) {
    WIDGET_IDLE.store(false, Ordering::Release);
    let result = window.with_webview(|webview| {
        let mut pid = 0;
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|view| view.BrowserProcessId(&mut pid))
        };
        match result {
            Ok(()) => monitor_browser(pid),
            Err(error) => {
                logger::log_error("WEBVIEW_WATCH", &format!("Browser ID unavailable: {error}"))
            }
        }
    });
    if let Err(error) = result {
        logger::log_error("WEBVIEW_WATCH", &format!("Widget unavailable: {error}"));
    }
}

fn monitor_browser(browser_pid: u32) {
    let ui_thread = unsafe { GetCurrentThreadId() };
    let result = std::thread::Builder::new()
        .name("webview-watch".into())
        .spawn(move || {
            if let Err(error) = observe(ui_thread, browser_pid) {
                logger::log_error("WEBVIEW_WATCH", &format!("Observer stopped: {error}"));
            }
        });

    if let Err(error) = result {
        logger::log_error(
            "WEBVIEW_WATCH",
            &format!("Could not start observer: {error}"),
        );
    }
}

fn observe(ui_thread: u32, browser_pid: u32) -> std::io::Result<()> {
    let browser = wait_chain::owned_browser(browser_pid)?;
    let mut detector = StallDetector::default();
    let mut last_sample = Instant::now();
    logger::log_info(
        "WEBVIEW_WATCH",
        &format!("Watching ui={ui_thread} browser={browser_pid}"),
    );

    // The existing visibility check wakes the UI every five seconds. Do not
    // queue any more work on it while the previous check is still pending.
    while unsafe { WaitForSingleObject(browser.as_raw_handle(), SAMPLE.as_millis() as u32) }
        == WAIT_TIMEOUT
    {
        let current = UI_PROGRESS.load(Ordering::Relaxed);
        let elapsed = last_sample.elapsed();
        last_sample = Instant::now();
        let previous = detector.last_observation;
        let recover = detector.sample(current, elapsed, || {
            (
                wait_chain::waiting_for_browser(ui_thread, browser_pid),
                can_recover(),
            )
        });
        if detector.last_observation != previous {
            match detector.last_observation {
                Some((blocked, idle)) => logger::log_error(
                    "WEBVIEW_WATCH",
                    &format!("No UI progress: waiting_on_browser={blocked} safe_to_recover={idle}"),
                ),
                None => logger::log_info("WEBVIEW_WATCH", "UI resumed or observer was suspended"),
            }
        }

        if recover
            && can_recover()
            && wait_chain::waiting_for_browser(ui_thread, browser_pid)
            && UI_PROGRESS.load(Ordering::Relaxed) == current
        {
            // End only this pinned child. ProcessFailed discards its closed
            // controllers and the visibility check recreates the widget.
            if unsafe { TerminateProcess(browser.as_raw_handle(), 1) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
            logger::log_error(
                "WEBVIEW_WATCH",
                &format!("Recovering stalled browser={browser_pid}"),
            );
            break;
        }
    }
    Ok(())
}

#[derive(Default)]
struct StallDetector {
    progress: usize,
    missed_tick: bool,
    last_observation: Option<(bool, bool)>,
    consecutive_waits: u8,
}

impl StallDetector {
    fn sample(
        &mut self,
        current: usize,
        elapsed: Duration,
        inspect: impl FnOnce() -> (bool, bool),
    ) -> bool {
        if self.progress != current || elapsed > SAMPLE * 2 {
            *self = Self {
                progress: current,
                ..Default::default()
            };
            return false;
        }

        // A single missed tick can be normal timer jitter. Inspect Windows'
        // wait chain only after two full intervals without UI progress.
        if !self.missed_tick {
            self.missed_tick = true;
            return false;
        }
        let (blocked, idle) = inspect();
        self.last_observation = Some((blocked, idle));

        if blocked && idle {
            self.consecutive_waits = self.consecutive_waits.saturating_add(1);
        } else {
            self.consecutive_waits = 0;
        }
        self.consecutive_waits >= REQUIRED_WAITS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sustained_idle_browser_waits_trigger_recovery() {
        let mut detector = StallDetector::default();
        assert!(!detector.sample(1, SAMPLE, || unreachable!()));
        assert!(!detector.sample(1, SAMPLE, || unreachable!()));
        for _ in 1..REQUIRED_WAITS {
            assert!(!detector.sample(1, SAMPLE, || (true, true)));
        }
        assert!(detector.sample(1, SAMPLE, || (true, true)));
    }

    #[test]
    fn busy_widget_or_unrelated_wait_breaks_confirmation() {
        for observation in [(true, false), (false, true), (false, false)] {
            let mut detector = StallDetector::default();
            for _ in 0..REQUIRED_WAITS {
                assert!(!detector.sample(0, SAMPLE, || (true, true)));
            }
            assert!(!detector.sample(0, SAMPLE, || observation));
            assert!(!detector.sample(0, SAMPLE, || (true, true)));
        }
    }

    #[test]
    fn ui_progress_and_sleep_reset_even_a_nearly_confirmed_wait() {
        for (next, elapsed) in [(1, SAMPLE), (0, Duration::from_secs(7200))] {
            let mut detector = StallDetector::default();
            for _ in 0..REQUIRED_WAITS {
                assert!(!detector.sample(0, SAMPLE, || (true, true)));
            }
            assert!(!detector.sample(next, elapsed, || unreachable!()));
            assert!(!detector.sample(next, SAMPLE, || unreachable!()));
        }
    }

    #[test]
    fn never_targets_the_host_or_an_unrelated_pid() {
        assert!(wait_chain::owned_browser(std::process::id()).is_err());
        assert!(wait_chain::owned_browser(0).is_err());
    }
}
