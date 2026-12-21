use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::{
    Foundation::INVALID_HANDLE_VALUE,
    System::{
        Diagnostics::{
            Debug::{
                CloseThreadWaitChainSession, GetThreadWaitChain, OpenThreadWaitChainSession,
                WctThreadType, WAITCHAIN_NODE_INFO, WCT_MAX_NODE_COUNT, WCT_OUT_OF_PROC_FLAG,
            },
            ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
        },
        Threading::{OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE},
    },
};

/// Pin the exact process returned by the widget's WebView2 controller.
/// A shared browser launched by another application is never ours to stop.
pub(super) fn owned_browser(pid: u32) -> io::Result<OwnedHandle> {
    let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let browser = unsafe { OwnedHandle::from_raw_handle(raw) };

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    while found != 0 {
        if entry.th32ProcessID == pid && entry.th32ParentProcessID == std::process::id() {
            let name = entry
                .szExeFile
                .split(|&ch| ch == 0)
                .next()
                .unwrap_or_default();
            if String::from_utf16_lossy(name).eq_ignore_ascii_case("msedgewebview2.exe") {
                return Ok(browser);
            }
            break;
        }
        found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    Err(io::Error::other("WebView2 is not a direct Talkis child"))
}

pub(super) fn waiting_for_browser(ui_thread: u32, browser_pid: u32) -> bool {
    let session = unsafe { OpenThreadWaitChainSession(0, None) };
    if session.is_null() {
        return false;
    }
    let mut nodes = [WAITCHAIN_NODE_INFO::default(); WCT_MAX_NODE_COUNT as usize];
    let mut count = WCT_MAX_NODE_COUNT;
    let mut cycle = 0;
    let success = unsafe {
        let result = GetThreadWaitChain(
            session,
            0,
            WCT_OUT_OF_PROC_FLAG,
            ui_thread,
            &mut count,
            nodes.as_mut_ptr(),
            &mut cycle,
        );
        CloseThreadWaitChainSession(session);
        result
    };
    if success == 0 {
        return false;
    }

    // Only the first external dependency counts. Ignore unrelated waits,
    // including other WebView2 instances and incomplete chains.
    nodes
        .iter()
        .take(count as usize)
        .filter(|node| node.ObjectType == WctThreadType)
        .map(|node| unsafe { node.Anonymous.ThreadObject.ProcessId })
        .find(|&pid| pid != std::process::id())
        == Some(browser_pid)
}
