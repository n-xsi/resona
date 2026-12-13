//! Hands Resona's memory back to Windows while the window is minimized.
//!
//! A minimized music player only needs its audio, which Soloist plays. So once the window has
//! been minimized for a few seconds, the pages Resona was holding for drawing are released to
//! Windows (the way Firefox does on minimize). Nothing is lost: Windows keeps them on its
//! standby list and they come back the moment the window is drawn again.

use std::time::Duration;
use windows_sys::Win32::{
    Foundation::HWND,
    System::{ProcessStatus::K32EmptyWorkingSet, Threading::GetCurrentProcess},
    UI::WindowsAndMessaging::IsIconic,
};

/// How long the window stays minimized before memory is released.
const AFTER: Duration = Duration::from_secs(5);

/// Watch `window` and release memory each time it has stayed minimized for `AFTER`.
pub fn watch(window: &impl raw_window_handle::HasWindowHandle) {
    let Ok(handle) = window.window_handle() else { return };
    let raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = h.hwnd.get();
    let _ = std::thread::Builder::new().name("resona-trim".into()).spawn(move || {
        let mut minimized_for = Duration::ZERO;
        let mut released = false;
        let step = Duration::from_secs(1);
        loop {
            std::thread::sleep(step);
            // Safety: IsIconic only reads window state, and is false once the window is gone.
            if unsafe { IsIconic(hwnd as HWND) } != 0 {
                minimized_for += step;
                if minimized_for >= AFTER && !released {
                    released = true;
                    // Safety: the pseudo handle of this process needs no cleanup.
                    unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
                    log::debug!("released memory while minimized");
                }
            } else {
                minimized_for = Duration::ZERO;
                released = false;
            }
        }
    });
}
