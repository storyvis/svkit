use crate::audio::{AudioFrameRef, AudioFrameShape};
use crate::buffer::{AudioBufferStats, AudioReadLease, AudioWriteLease};
use crate::error::VoiceError;
use crate::ids::BufferId;

pub trait AudioBufferStore {
    fn acquire(&mut self, shape: AudioFrameShape) -> Result<BufferId, VoiceError>;
    fn release(&mut self, id: BufferId) -> Result<(), VoiceError>;

    /// Resolves a full-buffer read lease for boundary and ingestion code.
    fn read(&self, id: BufferId) -> Result<AudioReadLease<'_>, VoiceError>;

    /// Resolves a full-buffer write lease for boundary and ingestion code.
    ///
    /// Write leases are intended to be short synchronous borrows and must not
    /// be held across `.await` points.
    fn write(&mut self, id: BufferId) -> Result<AudioWriteLease<'_>, VoiceError>;

    /// Resolves a subrange read lease for downstream processors.
    ///
    /// Implementations validate the frame's buffer generation, range, and
    /// format. They must not validate `frame.epoch`; conversational epoch
    /// validity belongs to the scheduler and output sinks.
    fn read_frame(&self, frame: AudioFrameRef) -> Result<AudioReadLease<'_>, VoiceError>;

    /// Resolves a subrange write lease for downstream processors.
    ///
    /// Implementations validate the frame's buffer generation, range, and
    /// format. They must not validate `frame.epoch`; conversational epoch
    /// validity belongs to the scheduler and output sinks.
    fn write_frame(&mut self, frame: AudioFrameRef) -> Result<AudioWriteLease<'_>, VoiceError>;

    fn shape(&self, id: BufferId) -> Result<AudioFrameShape, VoiceError>;
    fn stats(&self) -> AudioBufferStats;
}
