use serde::{Deserialize, Serialize};

/// Monotonic runtime timestamp in microseconds.
///
/// The core crate does not read clocks directly; runtimes provide timestamps so
/// native, wasm, and deterministic tests can share the same contracts.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct VoiceInstant {
    micros: u64,
}

impl VoiceInstant {
    pub const ZERO: Self = Self { micros: 0 };

    pub fn from_micros(micros: u64) -> Self {
        Self { micros }
    }

    pub fn as_micros(self) -> u64 {
        self.micros
    }

    pub fn saturating_duration_since(self, earlier: Self) -> VoiceDuration {
        VoiceDuration::from_micros(self.micros.saturating_sub(earlier.micros))
    }
}

/// Runtime duration in microseconds.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct VoiceDuration {
    micros: u64,
}

impl VoiceDuration {
    pub const ZERO: Self = Self { micros: 0 };

    pub fn from_micros(micros: u64) -> Self {
        Self { micros }
    }

    pub fn from_millis(millis: u64) -> Self {
        Self {
            micros: millis.saturating_mul(1_000),
        }
    }

    pub fn from_secs_f32(secs: f32) -> Self {
        assert!(
            secs.is_finite() && secs >= 0.0,
            "VoiceDuration::from_secs_f32 requires a finite non-negative duration"
        );
        Self::from_micros((secs * 1_000_000.0).round() as u64)
    }

    pub fn as_micros(self) -> u64 {
        self.micros
    }

    pub fn as_millis(self) -> u64 {
        self.micros / 1_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_from_secs_f32_uses_microsecond_precision() {
        assert_eq!(VoiceDuration::from_secs_f32(0.2).as_micros(), 200_000);
        assert_eq!(VoiceDuration::from_secs_f32(0.032).as_micros(), 32_000);
        assert_eq!(VoiceDuration::from_secs_f32(1.5).as_micros(), 1_500_000);
    }
}
