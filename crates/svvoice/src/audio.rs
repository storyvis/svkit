//! Audio-domain descriptors.
//!
//! This file is the public facade for the `audio` module. Submodules are kept
//! private so callers have one stable path for each type.

mod format;
mod frame_ref;
mod range;
mod shape;
mod source;

pub use format::{AudioFormat, SampleFormat};
pub use frame_ref::AudioFrameRef;
pub use range::SampleRange;
pub use shape::AudioFrameShape;
pub use source::{AudioDirection, AudioSource};

const fn assert_copy<T: Copy>() {}
const _: () = assert_copy::<AudioFrameRef>();
