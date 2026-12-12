//! Bulk-audio ownership and zero-copy descriptor resolution.

mod lease;
mod memory;
mod stats;
mod store;

pub use lease::{AudioReadLease, AudioReadSamples, AudioWriteLease, AudioWriteSamples};
pub use memory::MemoryAudioBufferStore;
pub use stats::AudioBufferStats;
pub use store::AudioBufferStore;
