//! The text on the clipboard. It is read only when somebody pastes.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSString, ns_string};

/// More than this is no link, and is not looked at.
const MOST: usize = 4000;

/// The text on the clipboard, if there is any.
pub fn text() -> Option<String> {
    // SAFETY: `generalPasteboard` and `stringForType:` are as AppKit declares
    // them, and this is called on the main thread, by the frame loop.
    let text: Option<Retained<NSString>> = unsafe {
        let pasteboard: Option<Retained<AnyObject>> = msg_send![class!(NSPasteboard), generalPasteboard];
        msg_send![&*pasteboard?, stringForType: ns_string!("public.utf8-plain-text")]
    };
    Some(text?.to_string().chars().take(MOST).collect())
}
