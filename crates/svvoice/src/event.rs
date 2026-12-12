use serde::{Deserialize, Serialize};

use crate::audio::AudioFrameRef;
use crate::error::VoiceError;
use crate::frame::{TextRole, ToolCall, ToolResult};
use crate::ids::{Epoch, ProviderTurnId, SessionId, SpeechSegmentId, TurnId};
use crate::time::{VoiceDuration, VoiceInstant};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VoiceEvent {
    SessionStateChanged {
        session_id: SessionId,
        state: SessionLifecycleState,
        at: VoiceInstant,
    },
    EnvironmentIssue {
        issue: EnvironmentIssue,
        at: VoiceInstant,
    },
    UserSpeechStarted {
        turn_id: TurnId,
        segment_id: SpeechSegmentId,
        confirmation_delay: VoiceDuration,
        at: VoiceInstant,
    },
    UserSpeechStopped {
        turn_id: TurnId,
        segment_id: SpeechSegmentId,
        reason: SpeechStopReason,
        duration: VoiceDuration,
        confirmation_delay: VoiceDuration,
        at: VoiceInstant,
    },
    UserInterrupted {
        turn_id: Option<TurnId>,
        previous_epoch: Epoch,
        new_epoch: Epoch,
        at: VoiceInstant,
    },
    TurnStateChanged {
        turn_id: TurnId,
        provider_turn: Option<ProviderTurnId>,
        state: TurnLifecycleState,
        at: VoiceInstant,
    },
    EndpointDetected {
        turn_id: TurnId,
        at: VoiceInstant,
    },
    TranscriptDelta {
        role: TextRole,
        turn_id: TurnId,
        text: String,
        is_final: bool,
        at: VoiceInstant,
    },
    TranscriptCommitted {
        commit: TranscriptCommit,
        at: VoiceInstant,
    },
    AssistantStateChanged {
        state: AssistantState,
        epoch: Epoch,
        at: VoiceInstant,
    },
    AssistantAudioQueued {
        audio: AudioFrameRef,
        at: VoiceInstant,
    },
    ToolCall {
        call: ToolCall,
        at: VoiceInstant,
    },
    ToolResult {
        result: ToolResult,
        at: VoiceInstant,
    },
    Error {
        error: VoiceError,
        at: VoiceInstant,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionLifecycleState {
    Idle,
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpeechStopReason {
    Silence,
    Manual,
    Interrupted,
    InputClosed,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TurnLifecycleState {
    Active,
    ProvisionalEnding,
    Committed,
    Discarded { reason: TurnDiscardReason },
    Interrupted,
    Failed,
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TurnDiscardReason {
    NoTranscript,
    ProviderRejected,
    InputClosed,
    TimedOut,
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantState {
    Idle,
    Thinking,
    Speaking,
    Interrupted,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptCommit {
    pub turn_id: TurnId,
    pub role: TextRole,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnvironmentIssue {
    SharedArrayBufferUnavailable,
    CrossOriginIsolationMissing,
    AudioWorkletUnavailable,
    MicrophonePermissionDenied,
    UnsupportedSampleRate { requested: u32, actual: u32 },
    WorkerUnavailable,
    Other(String),
}
