//! The machine it runs on: window, pads, fingers, speaker, Android.
#[cfg(target_os = "android")]
pub mod android;
pub mod audio;
pub mod binds;
mod display;
pub mod layout;
pub mod platform;
pub mod touch;
mod tunes;
