//! Cross-platform desktop OS notification dispatch without extra Rust crate dependencies.

use crate::ffi::SDL_Window;

pub(crate) fn send(window: *mut SDL_Window, title: &str, message: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = window;
        let _ = std::process::Command::new("notify-send")
            .args(["--app-name=ReNet", title, message])
            .spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let _ = window;
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            esc(message),
            esc(title)
        );
        let _ = std::process::Command::new("osascript")
            .args(["-e", &script])
            .spawn();
    }

    #[cfg(target_os = "windows")]
    {
        use std::ffi::CString;
        if window.is_null() {
            return;
        }
        let c_title = CString::new(title.replace('\0', "")).unwrap_or_default();
        let c_msg = CString::new(message.replace('\0', "")).unwrap_or_default();
        // SAFETY: `window` is a live SDL_Window pointer and strings are valid CStrs.
        unsafe {
            renet_win_notify(window, c_title.as_ptr(), c_msg.as_ptr());
        }
    }

    #[cfg(target_os = "android")]
    {
        let _ = window;
        crate::android::show_notification(title, message);
    }

    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows",
        target_os = "android"
    )))]
    {
        let _ = (window, title, message);
    }
}

pub(crate) fn shutdown() {
    #[cfg(target_os = "windows")]
    // SAFETY: releases the Win32 tray icon if created earlier.
    unsafe {
        renet_win_notify_shutdown();
    }
}

#[cfg(target_os = "windows")]
unsafe extern "C" {
    fn renet_win_notify(
        window: *mut SDL_Window,
        title_utf8: *const std::os::raw::c_char,
        msg_utf8: *const std::os::raw::c_char,
    );
    fn renet_win_notify_shutdown();
}
