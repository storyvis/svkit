use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{
    AudioFrameRef, ClientOutputObservation, ControlFrame, Epoch, InputMuteState, NodeId,
    OutputMuteState, TextRole, TurnId, VoiceDuration, VoiceError, VoiceEvent,
    VoiceObservabilityEvent,
};

/// Provider- and transport-neutral assistant media handed to an output adapter.
///
/// Audio remains a descriptor until the adapter resolves it at the final I/O
/// boundary. Reset shares the same ordered output path as audio, which makes
/// an epoch transition observable before any audio from the new epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaOutputFrame {
    Audio {
        turn_id: TurnId,
        epoch: Epoch,
        sequence: u64,
        pts: VoiceDuration,
        duration: VoiceDuration,
        audio: AudioFrameRef,
    },
    Reset {
        previous_epoch: Epoch,
        new_epoch: Epoch,
        reason: OutputResetReason,
    },
    End {
        turn_id: TurnId,
        epoch: Epoch,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputResetReason {
    Interrupted,
    Cancelled,
    Muted,
    Disconnected,
    SessionReplaced,
    FatalError,
    Flush,
    EpochAdvanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaOutputCapabilities {
    pub supports_reset: bool,
    pub max_buffer_ms: u32,
}

impl MediaOutputCapabilities {
    pub const fn new(supports_reset: bool, max_buffer_ms: u32) -> Self {
        Self {
            supports_reset,
            max_buffer_ms,
        }
    }
}

#[async_trait]
pub trait MediaOutput: Send {
    fn capabilities(&self) -> MediaOutputCapabilities;

    async fn send(&mut self, frame: MediaOutputFrame) -> Result<(), VoiceError>;

    async fn drain(&mut self, epoch: Epoch) -> Result<(), VoiceError>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VoiceClientMessage {
    InputFinished,
    Interrupt {
        reason: Option<String>,
    },
    SetInputMuted {
        muted: InputMuteState,
    },
    SetOutputMuted {
        muted: OutputMuteState,
    },
    SetBargeIn {
        enabled: bool,
    },
    SetCaptureConfig {
        config: VoiceCaptureConfig,
    },
    Ping {
        id: String,
        at_ms: f64,
    },
    OutputObservation {
        observation: ClientOutputObservation,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceCaptureConfig {
    pub echo_cancellation: bool,
    pub noise_suppression: bool,
    pub auto_gain_control: bool,
}

impl Default for VoiceCaptureConfig {
    fn default() -> Self {
        Self {
            echo_cancellation: true,
            noise_suppression: true,
            auto_gain_control: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VoiceServerMessage {
    MediaOutputCapabilities {
        capabilities: MediaOutputCapabilities,
    },
    Event {
        event: VoiceEvent,
    },
    Control {
        control: ControlFrame,
    },
    SttInterim {
        turn_id: TurnId,
        text: String,
    },
    SttFinal {
        turn_id: TurnId,
        text: String,
    },
    LlmDeltaRaw {
        turn_id: TurnId,
        role: TextRole,
        text: String,
        is_final: bool,
    },
    TtsInputNormalized {
        turn_id: TurnId,
        raw_text: String,
        normalized_text: String,
    },
    VadConfig {
        node_id: NodeId,
        sample_rate_hz: u32,
        confidence_threshold: f32,
        start_ms: u64,
        stop_ms: u64,
        min_energy: f32,
    },
    VadDiagnostic {
        node_id: NodeId,
        probability_max: f32,
        energy_max: f32,
        endpointing_state: String,
        windows: u32,
    },
    Observability {
        event: VoiceObservabilityEvent,
    },
    Error {
        error: VoiceError,
    },
    Pong {
        id: String,
        at_ms: f64,
    },
}

impl VoiceServerMessage {
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::MediaOutputCapabilities { .. } => "media_output_capabilities",
            Self::Event { .. } => "event",
            Self::Control { .. } => "control",
            Self::SttInterim { .. } => "stt_interim",
            Self::SttFinal { .. } => "stt_final",
            Self::LlmDeltaRaw { .. } => "llm_delta_raw",
            Self::TtsInputNormalized { .. } => "tts_input_normalized",
            Self::VadConfig { .. } => "vad_config",
            Self::VadDiagnostic { .. } => "vad_diagnostic",
            Self::Observability { .. } => "observability",
            Self::Error { .. } => "error",
            Self::Pong { .. } => "pong",
        }
    }
}
