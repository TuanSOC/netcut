pub mod error;
pub mod logging;
pub mod mac;
pub mod oui;
pub mod secret;
pub mod subnet;

/// Current time as Unix milliseconds, the timestamp format used everywhere.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
