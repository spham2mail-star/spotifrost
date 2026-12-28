//! What the Dock and the login session need from Spotifrost while it runs
//! without a window: an application delegate for a start that never opened
//! one, and staying out of macOS's own relaunch at login.

use std::cell::{Cell, OnceCell};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol};

define_class!(
    /// Stands in for winit's delegate until the first window makes that one.
    /// It answers nothing itself: `fastframe_tray::Dock` adds the reopen
    /// handler to its class, as it does to winit's.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SpotifrostHiddenStartDelegate"]
    struct HiddenStartDelegate;

    unsafe impl NSObjectProtocol for HiddenStartDelegate {}

    unsafe impl NSApplicationDelegate for HiddenStartDelegate {}
);

thread_local! {
    /// Held here because the application does not retain its delegate.
    static DELEGATE: OnceCell<Retained<HiddenStartDelegate>> = const { OnceCell::new() };
    /// Whether macOS was last told not to relaunch the app at login.
    static RELAUNCH_OFF: Cell<bool> = const { Cell::new(false) };
}

/// Gives the application a delegate if it has none, so a Dock click can be
/// heard after a start without a window. winit replaces it with its own when
/// the first window opens.
pub fn ensure_delegate() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    if app.delegate().is_some() {
        return;
    }
    DELEGATE.with(|slot| {
        let delegate =
            slot.get_or_init(|| unsafe { msg_send![mtm.alloc::<HiddenStartDelegate>(), init] });
        app.setDelegate(Some(ProtocolObject::from_ref(&**delegate)));
    });
}

/// Keeps macOS from relaunching Spotifrost at login ("Reopen windows when
/// logging back in") while `off`. That relaunch passes no arguments, so it
/// would open the window next to a start in the notch.
pub fn set_relaunch_off(off: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // AppKit counts these calls, so each one is made once per change.
    if RELAUNCH_OFF.replace(off) == off {
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    unsafe {
        if off {
            let () = msg_send![&*app, disableRelaunchOnLogin];
        } else {
            let () = msg_send![&*app, enableRelaunchOnLogin];
        }
    }
}
