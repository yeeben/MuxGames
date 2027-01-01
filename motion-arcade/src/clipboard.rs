//! The text on the clipboard. It is read only when somebody pastes.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;

/// More than this is no link, and is not looked at.
const MOST: usize = 4000;

/// The text on the clipboard, if there is any.
pub fn text() -> Option<String> {
    Some(read()?.to_string().chars().take(MOST).collect())
}

#[cfg(target_os = "macos")]
fn read() -> Option<Retained<NSString>> {
    // SAFETY: `generalPasteboard` and `stringForType:` are as AppKit declares
    // them, and this is called on the main thread, by the frame loop.
    unsafe {
        let pasteboard: Option<Retained<AnyObject>> = msg_send![class!(NSPasteboard), generalPasteboard];
        msg_send![&*pasteboard?, stringForType: objc2_foundation::ns_string!("public.utf8-plain-text")]
    }
}

#[cfg(target_os = "ios")]
fn read() -> Option<Retained<NSString>> {
    // SAFETY: as above, for UIKit's `generalPasteboard` and `string`.
    unsafe {
        let pasteboard: Option<Retained<AnyObject>> = msg_send![class!(UIPasteboard), generalPasteboard];
        msg_send![&*pasteboard?, string]
    }
}
