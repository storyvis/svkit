use serde::{Deserialize, Serialize};

use super::{AudioFormat, SampleFormat, SampleRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioFrameShape {
    pub format: AudioFormat,
    pub samples_per_channel: u32,
}

impl AudioFrameShape {
    pub fn new(format: AudioFormat, samples_per_channel: u32) -> Self {
        Self {
            format,
            samples_per_channel,
        }
    }

    pub fn full_range(self) -> SampleRange {
        SampleRange::full(self.samples_per_channel)
    }

    pub fn sample_format(self) -> SampleFormat {
        self.format.sample_format()
    }

    pub fn channels(self) -> u16 {
        self.format.channels()
    }

    pub fn is_interleaved(self) -> bool {
        self.format.is_interleaved()
    }

    pub fn total_elements(self) -> Option<usize> {
        let channels = usize::from(self.channels());
        if channels == 0 {
            return None;
        }
        usize::try_from(self.samples_per_channel)
            .ok()?
            .checked_mul(channels)
    }
}
