//! Accessibility permission. Reading selections, listening for gestures and
//! sending keystrokes all depend on it.

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use objc2_application_services::{
    kAXTrustedCheckOptionPrompt, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_foundation::{NSString, NSURL};

const SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

pub fn granted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Add Vela to the Accessibility list and open that page in System Settings.
pub fn request() {
    autoreleasepool(|_| {
        // Asking with a prompt is what makes Vela appear in the list at all.
        let options = CFDictionary::<CFString, CFBoolean>::from_slices(
            &[unsafe { kAXTrustedCheckOptionPrompt }],
            &[CFBoolean::new(true)],
        );
        unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(SETTINGS_URL)) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
    })
}
