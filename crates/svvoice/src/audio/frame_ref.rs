use serde::{Deserialize, Serialize};

use super::{AudioFormat, AudioSource, SampleRange};
use crate::ids::{BufferId, Epoch};
use crate::time::VoiceInstant;

/// Descriptor for audio samples owned by a buffer store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioFrameRef {
    pub buffer: BufferId,
    pub range: SampleRange,
    pub format: AudioFormat,
    pub epoch: Epoch,
    pub timestamp: VoiceInstant,
    pub source: AudioSource,
}

impl AudioFrameRef {
    pub fn new(
        buffer: BufferId,
        range: SampleRange,
        format: AudioFormat,
        epoch: Epoch,
        timestamp: VoiceInstant,
        source: AudioSource,
    ) -> Self {
        Self {
            buffer,
            range,
            format,
            epoch,
            timestamp,
            source,
        }
    }
}
