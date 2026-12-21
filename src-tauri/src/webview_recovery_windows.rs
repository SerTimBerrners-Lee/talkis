use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2ProcessFailedEventArgs2, COREWEBVIEW2_PROCESS_FAILED_KIND,
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    COREWEBVIEW2_PROCESS_FAILED_REASON,
};
use webview2_com::ProcessFailedEventHandler;
use windows_core::Interface;

use crate::logger;

static RECREATING_WIDGET: AtomicBool = AtomicBool::new(false);

pub(crate) fn recreating_widget() -> bool {
    RECREATING_WIDGET.load(Ordering::Acquire)
}

pub(crate) fn observe_failures(window: &WebviewWindow) {
    if window.label() == "widget" {
        RECREATING_WIDGET.store(false, Ordering::Release);
    } else {
        crate::windows_idle::track_auxiliary_window(window);
    }

    let is_widget = window.label() == "widget";
    let failed_window = window.clone();
    let registered = window.with_webview(move |webview| {
        let last_hang_report = Cell::new(None::<Instant>);
        let handler = ProcessFailedEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            unsafe { args.ProcessFailedKind(&mut kind)? };

            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                // WebView2 repeats this event while busy. Reloading could lose
                // a WebView microphone recording or an in-flight transcription.
                if last_hang_report
                    .get()
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
                {
                    return Ok(());
                }
                last_hang_report.set(Some(Instant::now()));
            }

            let details = args
                .cast::<ICoreWebView2ProcessFailedEventArgs2>()
                .ok()
                .and_then(|args| {
                    let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
                    let mut exit_code = 0;
                    unsafe {
                        args.Reason(&mut reason).ok()?;
                        args.ExitCode(&mut exit_code).ok()?;
                    }
                    Some((reason.0, exit_code))
                });
            logger::log_error(
                "WIDGET_WEBVIEW",
                &format!(
                    "WebView2 ProcessFailed: window={} kind={} reason_and_exit={details:?}",
                    failed_window.label(),
                    kind.0
                ),
            );

            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                if let Some(view) = sender {
                    if let Err(error) = unsafe { view.Reload() } {
                        logger::log_error(
                            "WIDGET_WEBVIEW",
                            &format!("Renderer reload failed: {error}"),
                        );
                    }
                }
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                // All controllers using this browser are closed. The watchdog
                // recreates the widget. Overlays and settings reopen on demand.
                let window = failed_window.clone();
                if window.label() == "widget" {
                    RECREATING_WIDGET.store(true, Ordering::Release);
                }
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = window.destroy() {
                        logger::log_error(
                            "WIDGET_WEBVIEW",
                            &format!(
                                "Could not discard the closed window {}: {error}",
                                window.label()
                            ),
                        );
                    }
                });
            }
            Ok(())
        }));
        let result = unsafe { webview.controller().CoreWebView2() }.and_then(|view| {
            unsafe { view.add_ProcessFailed(&handler, &mut 0)? };
            if is_widget {
                let mut browser_pid = 0;
                unsafe { view.BrowserProcessId(&mut browser_pid)? };
                crate::windows_idle::monitor_browser(browser_pid);
            }
            Ok(())
        });
        if let Err(error) = result {
            logger::log_error(
                "WIDGET_WEBVIEW",
                &format!("Could not observe WebView2 failures: {error}"),
            );
        }
    });
    if let Err(error) = registered {
        logger::log_error(
            "WIDGET_WEBVIEW",
            &format!("Could not access widget WebView2: {error}"),
        );
    }
}
