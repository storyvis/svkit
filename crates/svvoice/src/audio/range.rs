use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SampleRange {
    /// Start offset in per-channel sample frames.
    pub start: u32,
    /// Length in per-channel sample frames.
    pub len: u32,
}

impl SampleRange {
    pub const EMPTY: Self = Self { start: 0, len: 0 };

    pub fn new(start: u32, len: u32) -> Self {
        Self { start, len }
    }

    pub fn full(len: u32) -> Self {
        Self { start: 0, len }
    }

    pub fn end_exclusive(self) -> Option<u32> {
        self.start.checked_add(self.len)
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Converts a per-channel sample-frame range to raw element offset/len for
    /// an interleaved buffer with `channels` channels.
    pub fn to_interleaved_elements(self, channels: u16) -> Option<(usize, usize)> {
        let channels = usize::from(channels);
        if channels == 0 {
            return None;
        }
        let start = usize::try_from(self.start).ok()?.checked_mul(channels)?;
        let len = usize::try_from(self.len).ok()?.checked_mul(channels)?;
        Some((start, len))
    }
}

#[cfg(test)]
mod tests {
    use super::SampleRange;

    #[test]
    fn interleaved_elements_are_channel_scaled() {
        let range = SampleRange::new(3, 5);
        assert_eq!(range.to_interleaved_elements(2), Some((6, 10)));
    }

    #[test]
    fn interleaved_elements_reject_zero_channels() {
        assert_eq!(SampleRange::new(3, 5).to_interleaved_elements(0), None);
    }
}
