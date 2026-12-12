use crate::audio::{AudioFormat, SampleRange};

#[derive(Debug)]
pub struct AudioReadLease<'a> {
    pub format: AudioFormat,
    pub range: SampleRange,
    pub samples: AudioReadSamples<'a>,
}

#[derive(Debug)]
pub enum AudioReadSamples<'a> {
    F32(&'a [f32]),
    I16(&'a [i16]),
}

#[derive(Debug)]
pub struct AudioWriteLease<'a> {
    pub format: AudioFormat,
    pub range: SampleRange,
    pub samples: AudioWriteSamples<'a>,
}

#[derive(Debug)]
pub enum AudioWriteSamples<'a> {
    F32(&'a mut [f32]),
    I16(&'a mut [i16]),
}

impl AudioReadSamples<'_> {
    pub fn len(&self) -> usize {
        match self {
            Self::F32(samples) => samples.len(),
            Self::I16(samples) => samples.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl AudioWriteSamples<'_> {
    pub fn len(&self) -> usize {
        match self {
            Self::F32(samples) => samples.len(),
            Self::I16(samples) => samples.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
