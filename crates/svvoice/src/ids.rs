use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }

            pub fn into_inner(self) -> String {
                self.0
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

string_id!(SessionId);
string_id!(TurnId);
string_id!(
    /// One detector-observed span of user speech.
    ///
    /// A semantic [`TurnId`] may contain multiple speech segments when the user
    /// pauses and resumes before the turn boundary source commits the turn.
    SpeechSegmentId
);
string_id!(
    /// Provider-owned identifier for one conversational/STT turn.
    ///
    /// Provider identifiers are mapped to canonical [`TurnId`] values by the
    /// session runtime and must never replace them in product-facing frames.
    ProviderTurnId
);
string_id!(NodeId);
string_id!(ToolCallId);
string_id!(ProviderSessionId);
string_id!(
    /// Application-owned conversation identity.
    ///
    /// A conversation may span one or more voice sessions. Within the initial
    /// release each WebSocket creates one `ConversationId` automatically.
    /// Future releases will allow an application to resume a conversation
    /// across reconnects.
    ConversationId
);

/// Conversational generation epoch.
///
/// Output frames from older epochs must be dropped after interruption. This is
/// separate from [`BufferId::generation`], which protects memory-slot reuse.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct Epoch(pub u64);

impl Epoch {
    pub const ZERO: Self = Self(0);

    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    pub fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

impl fmt::Display for Epoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Monotonic frame sequence assigned by a scheduler or boundary adapter.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct FrameSeq(pub u64);

impl FrameSeq {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

/// Generational handle for reusable bulk-data storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BufferId {
    pub slot: u32,
    pub generation: u32,
}

impl BufferId {
    pub fn new(slot: u32, generation: u32) -> Self {
        Self { slot, generation }
    }
}
