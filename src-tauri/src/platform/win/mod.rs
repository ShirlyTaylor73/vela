//! Windows implementation: UI Automation, low-level hooks, SendInput, Win32
//! clipboard, GDI, Windows.Media.Ocr, DPAPI and SAPI voices.

pub mod bar_window;
pub mod clipboard;
pub mod context;
pub mod copykey;
mod dpapi;
pub mod geometry;
pub mod input;
pub mod locale;
pub mod ocr;
pub mod paths;
pub mod picker;
pub mod screenshot;
pub mod secrets;
pub mod speech;
pub mod target;
pub mod typing;
pub mod uia;
