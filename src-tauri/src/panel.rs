//! Turns a window into a macOS panel that takes the keyboard without bringing Jot
//! forward, the way Spotlight does. Tauri has no option for this, so it goes through the
//! Objective-C runtime that's part of macOS.

use std::{
    ffi::{CStr, c_char, c_void},
    mem::transmute,
    ptr::null_mut,
};

type Object = *mut c_void;

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Object;
    fn objc_allocateClassPair(parent: Object, name: *const c_char, extra: usize) -> Object;
    fn objc_registerClassPair(class: Object);
    fn class_addMethod(
        class: Object,
        name: Object,
        code: *const c_void,
        types: *const c_char,
    ) -> i8;
    fn object_setClass(object: Object, class: Object) -> Object;
    fn sel_registerName(name: *const c_char) -> Object;
    fn objc_msgSend();
}

/// `NSWindowStyleMaskNonactivatingPanel`. Only panels can have it.
const NONACTIVATING: usize = 1 << 7;

const PANEL: &CStr = c"JotPanel";

extern "C" fn yes(_: Object, _: Object) -> i8 {
    1
}

extern "C" fn no(_: Object, _: Object) -> i8 {
    0
}

/// A kind of `NSPanel` that gets the keyboard even though it has no title bar. It never
/// counts as the app's main window, so that stays what it was.
unsafe fn panel_class() -> Object {
    unsafe {
        let class = objc_getClass(PANEL.as_ptr());
        if !class.is_null() {
            return class;
        }
        let class = objc_allocateClassPair(objc_getClass(c"NSPanel".as_ptr()), PANEL.as_ptr(), 0);
        if class.is_null() {
            return null_mut();
        }
        for (name, answer) in [
            (c"canBecomeKeyWindow", yes as *const c_void),
            (c"canBecomeMainWindow", no as *const c_void),
        ] {
            // "Returns a BOOL, and takes nothing."
            class_addMethod(
                class,
                sel_registerName(name.as_ptr()),
                answer,
                c"c@:".as_ptr(),
            );
        }
        objc_registerClassPair(class);
        class
    }
}

/// Call this on the main thread, before the window is first shown.
///
/// # Safety
/// `window` has to be a live `NSWindow`.
pub unsafe fn convert(window: Object) {
    unsafe {
        let class = panel_class();
        if class.is_null() {
            return eprintln!("couldn't make quick capture a panel");
        }
        object_setClass(window, class);

        let send = objc_msgSend as *const c_void;
        let get: extern "C" fn(Object, Object) -> usize = transmute(send);
        let set: extern "C" fn(Object, Object, usize) = transmute(send);
        let set_flag: extern "C" fn(Object, Object, i8) = transmute(send);
        let name = |name: &CStr| sel_registerName(name.as_ptr());

        let style = get(window, name(c"styleMask"));
        set(window, name(c"setStyleMask:"), style | NONACTIVATING);
        // Panels usually go away when another app is in front, which is when this one is needed.
        set_flag(window, name(c"setHidesOnDeactivate:"), 0);
        // macOS only reads the style above when a window is made, so without this a click in
        // the box would still bring Jot forward. It isn't a public method, so it may go away.
        let prevents = name(c"_setPreventsActivation:");
        let responds: extern "C" fn(Object, Object, Object) -> i8 = transmute(send);
        if responds(window, name(c"respondsToSelector:"), prevents) != 0 {
            set_flag(window, prevents, 1);
        }
        // It also opens while the rest of Jot is hidden with Cmd+H.
        set_flag(window, name(c"setCanHide:"), 0);
    }
}
