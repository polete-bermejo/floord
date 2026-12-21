pub mod core;

pub const SOON_DELETED: &str = "SoonDeleted";
pub const SECURE: &str = "Secure";
pub const UNKNOWN: &str = "Unknown";

/// AUMID to save the app id in Windows
#[cfg(target_os = "windows")]
pub const AUMID: &str = "Floord.app";
