//! The native half of the Android app. `app` holds everything the Kotlin side
//! can ask for, as JSON in and out, and builds anywhere; `jni` is the thin
//! layer that Android calls.

pub mod app;
#[cfg(target_os = "android")]
mod jni;
