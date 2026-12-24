//! Everything that talks to the operating system. Each platform directory
//! exports modules with the same names and signatures; shared code only uses
//! `crate::platform::…` and never names an OS API itself.

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

// Shared pieces that more than one platform re-exports.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod keyring_secrets;
#[cfg(not(target_os = "macos"))]
pub mod plain_window;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod unsupported;

/// What this build can do. The frontend hides entry points that are `false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// Reading the selection of another app, including the floating icon.
    pub selection: bool,
    /// Pasting a result back into the source app, and undoing it.
    pub writeback: bool,
    pub screenshot: bool,
    pub speech: bool,
    pub global_shortcut: bool,
}

#[cfg(test)]
mod tests {
    #[test]
    fn capabilities_match_the_supported_feature_set() {
        let caps = super::capabilities();
        if cfg!(windows) {
            assert!(caps.selection && caps.writeback && caps.screenshot && caps.speech);
            assert!(caps.global_shortcut);
        } else if cfg!(target_os = "macos") {
            assert!(caps.selection && caps.writeback && caps.global_shortcut);
            assert!(!caps.screenshot && !caps.speech);
        } else {
            assert!(!caps.selection && !caps.writeback && !caps.screenshot && !caps.speech);
        }
    }
}
