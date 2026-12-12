use serde::{Deserialize, Serialize};

use crate::config::SessionConfig;
use crate::frame::ToolResult;
use crate::ids::{SessionId, TurnId};
use crate::time::VoiceInstant;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VoiceCommand {
    StartSession {
        session_id: SessionId,
        config: SessionConfig,
        at: VoiceInstant,
    },
    StopSession {
        session_id: SessionId,
        reason: String,
        at: VoiceInstant,
    },
    SetInputMuted {
        muted: InputMuteState,
        at: VoiceInstant,
    },
    SetOutputMuted {
        muted: OutputMuteState,
        at: VoiceInstant,
    },
    Interrupt {
        turn_id: Option<TurnId>,
        reason: String,
        at: VoiceInstant,
    },
    FlushStt {
        reason: String,
        at: VoiceInstant,
    },
    SubmitToolResult {
        result: ToolResult,
        at: VoiceInstant,
    },
    ResetMetrics {
        at: VoiceInstant,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InputMuteState {
    Muted,
    Unmuted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OutputMuteState {
    Muted,
    Unmuted,
}
