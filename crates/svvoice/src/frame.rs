use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::audio::AudioFrameRef;
use crate::error::VoiceError;
use crate::event::{SpeechStopReason, TurnDiscardReason};
use crate::ids::{
    Epoch, FrameSeq, NodeId, ProviderSessionId, ProviderTurnId, SessionId, SpeechSegmentId,
    ToolCallId, TurnId,
};
use crate::time::{VoiceDuration, VoiceInstant};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VoiceFrame {
    System(SystemFrame),
    Control(ControlFrame),
    Data(DataFrame),
}

impl VoiceFrame {
    pub fn route(&self) -> FrameRoute {
        match self {
            Self::System(_) => FrameRoute::System,
            Self::Control(_) => FrameRoute::Control,
            Self::Data(_) => FrameRoute::Data,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrameRoute {
    System,
    Control,
    Data,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameSource {
    pub node_id: Option<NodeId>,
    pub sequence: FrameSeq,
    pub emitted_at: VoiceInstant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SystemFrame {
    SessionStarting {
        session_id: SessionId,
        at: VoiceInstant,
    },
    SessionStarted {
        session_id: SessionId,
        at: VoiceInstant,
    },
    SessionStopping {
        session_id: SessionId,
        at: VoiceInstant,
        reason: String,
    },
    SessionStopped {
        session_id: SessionId,
        at: VoiceInstant,
        reason: String,
    },
    NodeStarted {
        node_id: NodeId,
        at: VoiceInstant,
    },
    NodeStopped {
        node_id: NodeId,
        at: VoiceInstant,
        reason: String,
    },
    ProviderConnected {
        provider_session_id: ProviderSessionId,
        at: VoiceInstant,
    },
    ProviderDisconnected {
        provider_session_id: ProviderSessionId,
        at: VoiceInstant,
        reason: String,
    },
    Error {
        error: VoiceError,
        at: VoiceInstant,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ControlFrame {
    BeginTurn {
        turn_id: TurnId,
        epoch: Epoch,
        at: VoiceInstant,
    },
    EndTurn {
        turn_id: TurnId,
        epoch: Epoch,
        at: VoiceInstant,
    },
    /// Detector/provider signal awaiting canonical turn mapping by the
    /// session actor. This frame is consumed by the actor and is never
    /// broadcast to ordinary processors.
    TurnSignal {
        signal: TurnSignal,
        at: VoiceInstant,
    },
    UserSpeechStarted {
        turn_id: TurnId,
        segment_id: SpeechSegmentId,
        at: VoiceInstant,
    },
    UserSpeechStopped {
        turn_id: TurnId,
        segment_id: SpeechSegmentId,
        at: VoiceInstant,
    },
    AssistantOutputStarted {
        turn_id: TurnId,
        epoch: Epoch,
        at: VoiceInstant,
    },
    AssistantOutputEnded {
        turn_id: TurnId,
        epoch: Epoch,
        at: VoiceInstant,
        reason: AssistantOutputEndReason,
    },
    Interrupt {
        turn_id: Option<TurnId>,
        new_epoch: Epoch,
        at: VoiceInstant,
        reason: String,
    },
    Flush {
        epoch: Epoch,
        at: VoiceInstant,
        reason: String,
    },
    FlushStt {
        turn_id: TurnId,
        at: VoiceInstant,
    },
    CancelTurn {
        turn_id: TurnId,
        new_epoch: Epoch,
        at: VoiceInstant,
        reason: String,
    },
    Drain {
        at: VoiceInstant,
    },
    Shutdown {
        at: VoiceInstant,
        reason: String,
    },
    SubmitToolResult {
        result: ToolResult,
        at: VoiceInstant,
    },
}

/// Provider-neutral evidence used by the session actor to coordinate one
/// canonical semantic turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TurnSignal {
    SpeechStarted {
        segment_id: SpeechSegmentId,
        provider_turn: Option<ProviderTurnId>,
        confirmation_delay: VoiceDuration,
    },
    SpeechStopped {
        segment_id: SpeechSegmentId,
        reason: SpeechStopReason,
        duration: VoiceDuration,
        confirmation_delay: VoiceDuration,
    },
    ProvisionalEnd {
        provider_turn: ProviderTurnId,
        transcript: String,
        confidence: Option<f32>,
    },
    Resumed {
        provider_turn: ProviderTurnId,
    },
    Committed {
        provider_turn: ProviderTurnId,
        transcript: String,
    },
    Discarded {
        provider_turn: Option<ProviderTurnId>,
        reason: TurnDiscardReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantOutputEndReason {
    Complete,
    Interrupted,
    Cancelled,
    ProviderClosed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DataFrame {
    UserAudio {
        audio: AudioFrameRef,
        source: FrameSource,
    },
    AssistantAudio {
        audio: AudioFrameRef,
        source: FrameSource,
    },
    /// Ordered terminal marker for an assistant audio stream. This travels on
    /// the data edge so it cannot overtake audio already queued for output.
    AssistantAudioEnd {
        turn_id: TurnId,
        epoch: Epoch,
        source: FrameSource,
    },
    TextDelta {
        role: TextRole,
        turn_id: TurnId,
        epoch: Epoch,
        text: String,
        is_final: bool,
        source: FrameSource,
    },
    ToolCall {
        call: ToolCall,
        source: FrameSource,
    },
    ToolResult {
        result: ToolResult,
        source: FrameSource,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextRole {
    User,
    Assistant,
    System,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: ToolCallId,
    pub turn_id: TurnId,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub id: ToolCallId,
    pub turn_id: TurnId,
    pub name: String,
    pub result: Value,
    pub is_error: bool,
}
