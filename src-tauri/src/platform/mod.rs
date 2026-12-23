//! Everything that talks to the operating system. Each platform directory
//! exports modules with the same names and signatures; shared code only uses
//! `crate::platform::…` and never names an OS API itself.

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;
