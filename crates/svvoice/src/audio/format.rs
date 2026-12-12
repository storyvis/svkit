use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SampleFormat {
    F32,
    I16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioFormat {
    F32Mono48k,
    F32Mono24k,
    F32Mono16k,
    F32Mono8k,
    Pcm16Mono48k,
    Pcm16Mono24k,
    Pcm16Mono16k,
    Pcm16Mono8k,
    Custom {
        sample_format: SampleFormat,
        sample_rate_hz: u32,
        channels: u16,
        interleaved: bool,
    },
}

impl AudioFormat {
    pub fn sample_format(self) -> SampleFormat {
        match self {
            Self::F32Mono48k | Self::F32Mono24k | Self::F32Mono16k | Self::F32Mono8k => {
                SampleFormat::F32
            }
            Self::Pcm16Mono48k | Self::Pcm16Mono24k | Self::Pcm16Mono16k | Self::Pcm16Mono8k => {
                SampleFormat::I16
            }
            Self::Custom { sample_format, .. } => sample_format,
        }
    }

    pub fn sample_rate_hz(self) -> u32 {
        match self {
            Self::F32Mono48k | Self::Pcm16Mono48k => 48_000,
            Self::F32Mono24k | Self::Pcm16Mono24k => 24_000,
            Self::F32Mono16k | Self::Pcm16Mono16k => 16_000,
            Self::F32Mono8k | Self::Pcm16Mono8k => 8_000,
            Self::Custom { sample_rate_hz, .. } => sample_rate_hz,
        }
    }

    pub fn channels(self) -> u16 {
        match self {
            Self::F32Mono48k
            | Self::F32Mono24k
            | Self::F32Mono16k
            | Self::F32Mono8k
            | Self::Pcm16Mono48k
            | Self::Pcm16Mono24k
            | Self::Pcm16Mono16k
            | Self::Pcm16Mono8k => 1,
            Self::Custom { channels, .. } => channels,
        }
    }

    pub fn is_interleaved(self) -> bool {
        match self {
            Self::F32Mono48k
            | Self::F32Mono24k
            | Self::F32Mono16k
            | Self::F32Mono8k
            | Self::Pcm16Mono48k
            | Self::Pcm16Mono24k
            | Self::Pcm16Mono16k
            | Self::Pcm16Mono8k => true,
            Self::Custom { interleaved, .. } => interleaved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_formats_report_shape_metadata() {
        let cases = [
            (AudioFormat::F32Mono48k, SampleFormat::F32, 48_000),
            (AudioFormat::F32Mono24k, SampleFormat::F32, 24_000),
            (AudioFormat::F32Mono16k, SampleFormat::F32, 16_000),
            (AudioFormat::F32Mono8k, SampleFormat::F32, 8_000),
            (AudioFormat::Pcm16Mono48k, SampleFormat::I16, 48_000),
            (AudioFormat::Pcm16Mono24k, SampleFormat::I16, 24_000),
            (AudioFormat::Pcm16Mono16k, SampleFormat::I16, 16_000),
            (AudioFormat::Pcm16Mono8k, SampleFormat::I16, 8_000),
        ];

        for (format, sample_format, sample_rate_hz) in cases {
            assert_eq!(format.sample_format(), sample_format);
            assert_eq!(format.sample_rate_hz(), sample_rate_hz);
            assert_eq!(format.channels(), 1);
            assert!(format.is_interleaved());
        }
    }
}
