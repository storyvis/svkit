use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VoiceErrorKind {
    Config,
    Environment,
    Buffer,
    StaleBuffer,
    ChannelClosed,
    Cancelled,
    Provider,
    Protocol,
    Internal,
}

impl VoiceErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Environment => "environment",
            Self::Buffer => "buffer",
            Self::StaleBuffer => "stale_buffer",
            Self::ChannelClosed => "channel_closed",
            Self::Cancelled => "cancelled",
            Self::Provider => "provider",
            Self::Protocol => "protocol",
            Self::Internal => "internal",
        }
    }
}

impl std::fmt::Display for VoiceErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[error("{kind}: {message}")]
pub struct VoiceError {
    pub kind: VoiceErrorKind,
    pub message: String,
    pub retryable: bool,
    pub session_recoverable: bool,
}

impl VoiceError {
    pub fn new(kind: VoiceErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            retryable: false,
            session_recoverable: false,
        }
    }

    pub fn retryable(mut self, value: bool) -> Self {
        self.retryable = value;
        self
    }

    pub fn session_recoverable(mut self, value: bool) -> Self {
        self.session_recoverable = value;
        self
    }
}
