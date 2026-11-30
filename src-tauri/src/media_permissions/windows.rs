use std::cell::{Cell, RefCell};
use std::time::Duration;

use tauri::{AppHandle, Emitter, EventTarget, Manager, WebviewWindow, WindowEvent};
use url::{Origin, Url};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Deferral, ICoreWebView2PermissionRequestedEventArgs,
    ICoreWebView2PermissionRequestedEventArgs3, COREWEBVIEW2_PERMISSION_KIND,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
    COREWEBVIEW2_PERMISSION_STATE_DENY,
};
use webview2_com::{CoTaskMemPWSTR, PermissionRequestedEventHandler};
use windows_core::{Interface, PWSTR};

const SETTINGS: &str = "settings";
const REQUEST_EVENT: &str = "microphone-permission-request";

struct MicrophoneRequest {
    id: u32,
    args: ICoreWebView2PermissionRequestedEventArgs3,
    deferral: ICoreWebView2Deferral,
}

// WebView2 objects stay on the window's UI thread.
thread_local! {
    static NEXT_REQUEST: Cell<u32> = const { Cell::new(1) };
    static PENDING: RefCell<Option<MicrophoneRequest>> = const { RefCell::new(None) };
}

fn app_origin(app: &AppHandle) -> Option<Origin> {
    if tauri::is_dev() {
        return app.config().build.dev_url.as_ref().map(Url::origin);
    }

    Url::parse("http://tauri.localhost")
        .ok()
        .map(|url| url.origin())
}

fn emit_request(app: &AppHandle, id: Option<u32>) -> tauri::Result<()> {
    app.emit_to(EventTarget::webview_window(SETTINGS), REQUEST_EVENT, id)
}

fn resolve(app: &AppHandle, id: Option<u32>, allow: bool) -> Result<(), String> {
    let request = PENDING.with_borrow_mut(|pending| {
        if id.is_none() || pending.as_ref().map(|request| request.id) == id {
            pending.take()
        } else {
            None
        }
    });
    let Some(request) = request else {
        return Ok(());
    };

    let state = unsafe {
        if allow {
            request.args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)
        } else {
            // Dismiss this request without saving a block in the browser profile.
            request
                .args
                .SetSavesInProfile(false)
                .and_then(|_| request.args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY))
        }
    };
    let completed = unsafe { request.deferral.Complete() };
    let _ = emit_request(app, None);
    state.and(completed).map_err(|error| error.to_string())
}

fn on_permission_requested(
    app: &AppHandle,
    origin: &Origin,
    args: ICoreWebView2PermissionRequestedEventArgs,
) -> windows_core::Result<()> {
    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
    unsafe { args.PermissionKind(&mut kind)? };
    if kind != COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
        return Ok(());
    }

    let mut uri = PWSTR::null();
    unsafe { args.Uri(&mut uri)? };
    let uri = CoTaskMemPWSTR::from(uri).to_string();
    if !Url::parse(&uri).is_ok_and(|url| url.origin() == *origin) {
        return Ok(());
    }

    let Ok(args) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() else {
        return Ok(());
    };
    if PENDING.with_borrow(|pending| pending.is_some()) {
        unsafe {
            args.SetSavesInProfile(false)?;
            args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
        }
        return Ok(());
    }

    let id = NEXT_REQUEST.with(|next| next.replace(next.get().wrapping_add(1)));
    let deferral = unsafe { args.GetDeferral()? };
    PENDING.with_borrow_mut(|pending| *pending = Some(MicrophoneRequest { id, args, deferral }));
    if emit_request(app, Some(id)).is_err() {
        let _ = resolve(app, Some(id), false);
        return Ok(());
    }

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        let main = app.clone();
        let _ = app.run_on_main_thread(move || {
            let _ = resolve(&main, Some(id), false);
        });
    });
    Ok(())
}

pub fn allow_microphone_requests(window: &WebviewWindow) {
    if window.label() != SETTINGS {
        return;
    }
    let app = window.app_handle().clone();
    let Some(origin) = app_origin(&app) else {
        return;
    };

    let closed_app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = resolve(&closed_app, None, false);
        }
    });

    let registered = window.with_webview(move |webview| {
        let handler =
            PermissionRequestedEventHandler::create(Box::new(move |_, args| match args {
                Some(args) => on_permission_requested(&app, &origin, args),
                None => Ok(()),
            }));
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|view| view.add_PermissionRequested(&handler, &mut 0))
        };
        if let Err(error) = result {
            crate::logger::log_error("PERMISSIONS", &error.to_string());
        }
    });
    if let Err(error) = registered {
        crate::logger::log_error("PERMISSIONS", &error.to_string());
    }
}

pub async fn decide(window: WebviewWindow, id: u32, allow: bool) -> Result<(), String> {
    let app = window.app_handle().clone();
    let origin = app_origin(&app);
    if window.label() != SETTINGS || !window.url().is_ok_and(|url| Some(url.origin()) == origin) {
        return Err("Microphone decisions are only accepted from Talkis Settings".into());
    }

    let (result, ready) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = result.send(resolve(&app, Some(id), allow));
        })
        .map_err(|error| error.to_string())?;
    ready.await.map_err(|error| error.to_string())?
}
