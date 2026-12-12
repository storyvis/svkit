use serde::{Deserialize, Serialize};

use crate::audio::AudioFormat;
use crate::time::VoiceDuration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionConfig {
    pub audio: AudioConfig,
    pub vad: VadConfig,
    pub endpointing: EndpointingConfig,
    pub capacities: ChannelCapacityConfig,
    pub provider_topology: ProviderTopology,
    pub require_shared_array_buffer: bool,
    pub max_session_duration: VoiceDuration,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            audio: AudioConfig::default(),
            vad: VadConfig::default(),
            endpointing: EndpointingConfig::default(),
            capacities: ChannelCapacityConfig::default(),
            provider_topology: ProviderTopology::Mock,
            require_shared_array_buffer: true,
            max_session_duration: VoiceDuration::from_millis(10 * 60 * 1_000),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioConfig {
    pub input_format: AudioFormat,
    pub output_format: AudioFormat,
    pub render_quantum_frames: u32,
    pub echo_cancellation: bool,
    pub noise_suppression: bool,
    pub auto_gain_control: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            input_format: AudioFormat::F32Mono48k,
            output_format: AudioFormat::F32Mono48k,
            render_quantum_frames: 128,
            echo_cancellation: true,
            noise_suppression: true,
            auto_gain_control: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VadConfig {
    pub enabled: bool,
    pub speech_threshold: f32,
    pub silence_threshold: f32,
    pub min_speech: VoiceDuration,
    pub min_silence: VoiceDuration,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            speech_threshold: 0.55,
            silence_threshold: 0.35,
            min_speech: VoiceDuration::from_millis(80),
            min_silence: VoiceDuration::from_millis(450),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointingConfig {
    pub commit_after_silence: VoiceDuration,
    pub max_turn_duration: VoiceDuration,
    pub allow_barge_in: bool,
}

impl Default for EndpointingConfig {
    fn default() -> Self {
        Self {
            commit_after_silence: VoiceDuration::from_millis(700),
            max_turn_duration: VoiceDuration::from_millis(30_000),
            allow_barge_in: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelCapacityConfig {
    pub control: usize,
    pub audio_input: usize,
    pub transcript: usize,
    pub llm_text: usize,
    pub tts_input: usize,
    pub audio_output: usize,
    pub events: usize,
}

impl Default for ChannelCapacityConfig {
    fn default() -> Self {
        Self {
            control: 64,
            audio_input: 32,
            transcript: 32,
            llm_text: 16,
            tts_input: 16,
            audio_output: 8,
            events: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderTopology {
    Mock,
    Realtime {
        model_ref: String,
    },
    Cascaded {
        stt_model_ref: String,
        llm_model_ref: String,
        tts_model_ref: String,
    },
    Relay {
        relay_url: String,
        model_ref: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VoiceSessionRecipe {
    Cascaded {
        turn_strategy: TurnStrategy,
        stt: ProviderRef,
        llm: ProviderRef,
        tts: ProviderRef,
    },
    Realtime {
        provider: ProviderRef,
    },
}

/// Provider-neutral ownership of speech activity and semantic turn
/// boundaries. Cascaded recipes use this contract so switching detector or
/// conversational STT adapters does not change the frontend protocol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TurnStrategy {
    Local {
        vad: ProviderRef,
        stt: ProviderRef,
    },
    ProviderManaged {
        conversational_stt: ProviderRef,
    },
    Hybrid {
        speech_activity: ProviderRef,
        semantic_turns: ProviderRef,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProviderRef {
    pub provider: String,
    pub model: String,
}

impl ProviderRef {
    pub fn new(provider: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
        }
    }
}

/// Public, provider-neutral description of a selectable voice recipe.
///
/// Recipe discovery is intentionally separate from the full executable
/// `VoiceSessionRecipe`: clients need enough information to present a choice,
/// but provider construction and credentials remain backend-owned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceRecipeDescriptor {
    pub id: String,
    pub display_name: String,
    pub stt: ProviderRef,
    pub turn_strategy: VoiceTurnStrategyKind,
    pub advanced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceRecipeCatalog {
    pub default_recipe_id: String,
    pub recipes: Vec<VoiceRecipeDescriptor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceTurnStrategyKind {
    Local,
    ProviderManaged,
    Hybrid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub speech_activity: bool,
    pub streaming_stt: bool,
    pub stt_endpointing: bool,
    pub provider_managed_turns: bool,
    pub streaming_llm: bool,
    pub streaming_tts: bool,
    pub realtime_duplex: bool,
    pub clear_or_cancel: bool,
    pub supported_input_formats: Vec<AudioFormat>,
    pub supported_output_formats: Vec<AudioFormat>,
    pub hot_swap_safe: bool,
}

impl ProviderCapabilities {
    pub fn none() -> Self {
        Self {
            speech_activity: false,
            streaming_stt: false,
            stt_endpointing: false,
            provider_managed_turns: false,
            streaming_llm: false,
            streaming_tts: false,
            realtime_duplex: false,
            clear_or_cancel: false,
            supported_input_formats: Vec::new(),
            supported_output_formats: Vec::new(),
            hot_swap_safe: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvancedVoiceConfig {
    #[serde(default)]
    pub stt: AdvancedSttConfig,
    #[serde(default)]
    pub tts: AdvancedTtsConfig,
    #[serde(default)]
    pub llm: AdvancedLlmConfig,
    #[serde(default)]
    pub vad: AdvancedVadConfig,
}

impl Default for AdvancedVoiceConfig {
    fn default() -> Self {
        Self {
            stt: AdvancedSttConfig::default(),
            tts: AdvancedTtsConfig::default(),
            llm: AdvancedLlmConfig::default(),
            vad: AdvancedVadConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvancedSttConfig {
    pub flux_eot_threshold: f32,
    pub flux_eot_timeout_ms: u32,
    pub flux_eager_eot_threshold: Option<f32>,
}

impl Default for AdvancedSttConfig {
    fn default() -> Self {
        Self {
            flux_eot_threshold: 0.7,
            flux_eot_timeout_ms: 5000,
            flux_eager_eot_threshold: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvancedTtsConfig {
    pub first_chunk_min_chars: usize,
}

impl Default for AdvancedTtsConfig {
    fn default() -> Self {
        Self {
            first_chunk_min_chars: 48, // Fallback to current min clause behavior
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvancedLlmConfig {
    pub use_context_caching: bool,
    pub use_vertex_ai: bool,
}

impl Default for AdvancedLlmConfig {
    fn default() -> Self {
        Self {
            use_context_caching: false,
            use_vertex_ai: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvancedVadConfig {
    pub confidence_threshold: f32,
    pub start_secs: f32,
    pub stop_secs: f32,
    pub min_energy: f32,
}

impl Default for AdvancedVadConfig {
    fn default() -> Self {
        Self {
            confidence_threshold: 0.7,
            start_secs: 0.2,
            stop_secs: 0.2,
            min_energy: 0.01,
        }
    }
}
