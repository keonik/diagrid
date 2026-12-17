//! `Instant` and the wall clock, with a stand-in for wasm32-unknown-unknown where
//! `std::time::Instant::now()` and `SystemTime::now()` panic. There the timings in the
//! summary lines read zero and "today" comes from the JS `Date`.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug)]
pub struct Instant;

#[cfg(target_arch = "wasm32")]
impl Instant {
    pub fn now() -> Instant {
        Instant
    }
    pub fn elapsed(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
    pub fn duration_since(&self, _earlier: Instant) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}

#[cfg(target_arch = "wasm32")]
impl std::ops::Sub for Instant {
    type Output = std::time::Duration;
    fn sub(self, _rhs: Instant) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}

/// milliseconds since the Unix epoch
#[cfg(not(target_arch = "wasm32"))]
pub fn unix_millis() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[cfg(target_arch = "wasm32")]
pub fn unix_millis() -> i64 {
    js_sys::Date::now() as i64
}
