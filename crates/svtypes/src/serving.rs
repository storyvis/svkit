//! Publisher-declared serving capabilities. Empty declarations are unknown.
//! Wire DTOs embed this type leniently (an older UI ignores a newer field);
//! a publisher's own file is held to it strictly by [`ServingCapabilities::parse_declared`].
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum ServingTask {
    Unknown,
    Text,
    Speech,
    Transcription,
    Audio,
}

impl ServingTask {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Capabilities unknown",
            Self::Text => "Text",
            Self::Speech => "Text to speech",
            Self::Transcription => "Speech to text",
            Self::Audio => "Audio",
        }
    }
    pub fn audio(self) -> bool {
        matches!(self, Self::Speech | Self::Transcription | Self::Audio)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ServingCapabilities {
    pub endpoints: Vec<String>,
    /// The template entrypoint, not a guess based on the model's modality.
    pub runtime_mode: Option<String>,
    pub voices: Vec<String>,
    pub default_voice: Option<String>,
    pub formats: Vec<String>,
    pub languages: Vec<String>,
    pub sample_rate: Option<u32>,
    pub streaming: Option<bool>,
    pub sse: Option<bool>,
    pub max_upload_bytes: Option<u64>,
    pub max_audio_seconds: Option<u32>,
}

impl ServingCapabilities {
    pub fn serves(&self, endpoint: &str) -> bool {
        self.endpoints.iter().any(|e| e == endpoint)
    }
    pub fn task(&self) -> ServingTask {
        match (
            self.serves("audio/speech"),
            self.serves("audio/transcriptions"),
        ) {
            (true, true) => ServingTask::Audio,
            (true, false) => ServingTask::Speech,
            (false, true) => ServingTask::Transcription,
            _ if self.serves("chat/completions") => ServingTask::Text,
            _ => ServingTask::Unknown,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        for values in [
            &self.endpoints,
            &self.voices,
            &self.formats,
            &self.languages,
        ] {
            if values.len() > 256
                || values
                    .iter()
                    .any(|s| s.is_empty() || s.len() > 256 || s.chars().any(char::is_control))
            {
                return Err("Serving lists must have at most 256 nonempty, printable entries of at most 256 bytes".into());
            }
        }
        if self
            .runtime_mode
            .as_deref()
            .is_some_and(|m| !matches!(m, "serve" | "asr"))
        {
            return Err("runtime_mode must be serve or asr".into());
        }
        if self
            .formats
            .iter()
            .any(|f| f.len() > 12 || !f.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return Err(
                "formats must be plain format names such as wav or pcm, not MIME types or paths"
                    .into(),
            );
        }
        if self.runtime_mode.as_deref() == Some("asr") && !self.serves("audio/transcriptions") {
            return Err("Packet ASR must declare audio/transcriptions".into());
        }
        if let Some(voice) = &self.default_voice {
            if voice.is_empty()
                || voice.len() > 256
                || voice.chars().any(char::is_control)
                || (!self.voices.is_empty() && !self.voices.contains(voice))
            {
                return Err("default_voice must be a supported voice".into());
            }
        }
        if self
            .sample_rate
            .is_some_and(|s| !(8000..=192000).contains(&s))
            || self.max_upload_bytes == Some(0)
            || self.max_audio_seconds == Some(0)
        {
            return Err("Invalid audio geometry or limits".into());
        }
        Ok(())
    }
    /// A publisher's serving.json: every key known, every value valid.
    pub fn parse_declared(bytes: &[u8]) -> Result<Self, String> {
        let raw: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let declared: Self = serde_json::from_value(serde_json::Value::Object(raw.clone()))
            .map_err(|e| e.to_string())?;
        let known = serde_json::to_value(&declared).map_err(|e| e.to_string())?;
        if let Some(key) = raw.keys().find(|k| known.get(k.as_str()).is_none()) {
            return Err(format!("unknown field `{key}`"));
        }
        declared.validate()?;
        Ok(declared)
    }
    pub fn packet_asr() -> Self {
        Self {
            endpoints: vec![
                "audio/transcriptions".into(),
                "audio/transcriptions/stream".into(),
            ],
            runtime_mode: Some("asr".into()),
            ..Self::default()
        }
    }
}

pub mod routes {
    /// GET `?model=`: a speech model's voices and optional controls, as
    /// [`super::SpeechVoices`], read through the gateway like the speech call.
    pub const AUDIO_VOICES: &str = "/api/v1/audio/voices";
}

/// What a speech model takes besides `input`: its voices, and which optional
/// controls a `POST /audio/speech` may carry. Read from the model's engine
/// (or the provider's published list), so a UI offers only what works.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SpeechVoices {
    pub model: String,
    /// Named voices, sorted; empty when the model has none to choose.
    pub voices: Vec<String>,
    pub default_voice: Option<String>,
    /// ISO 639-1 codes the `language` field takes; empty: no choice.
    pub languages: Vec<String>,
    /// Takes `instructions`: a free-text description of the voice or delivery.
    pub instructions: bool,
    /// Takes `ref_audio` (base64 audio): speaks in the reference's voice.
    pub voice_cloning: bool,
    /// Cloning also needs `ref_text`, the reference's exact transcript.
    pub clone_transcript: bool,
    /// The reply's native sample rate in Hz, when known.
    pub sample_rate: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn task_is_declared_not_guessed() {
        assert_eq!(ServingCapabilities::default().task(), ServingTask::Unknown);
        assert_eq!(
            ServingCapabilities::packet_asr().task(),
            ServingTask::Transcription
        );
        let mut c = ServingCapabilities {
            endpoints: vec!["audio/speech".into()],
            voices: vec!["kavya".into()],
            default_voice: Some("wrong".into()),
            ..Default::default()
        };
        assert!(c.validate().is_err());
        c.default_voice = Some("kavya".into());
        assert!(c.validate().is_ok());
        assert_eq!(c.task(), ServingTask::Speech);
    }

    #[test]
    fn rejects_unsafe_formats_and_invalid_audio_limits() {
        for format in ["audio/wav", "../wav", "", "wav,pcm"] {
            let c = ServingCapabilities {
                formats: vec![format.into()],
                ..Default::default()
            };
            assert!(c.validate().is_err());
        }
        let mut c = ServingCapabilities {
            formats: vec!["wav".into(), "pcm".into()],
            sample_rate: Some(24000),
            ..Default::default()
        };
        assert!(c.validate().is_ok());
        c.max_upload_bytes = Some(0);
        assert!(c.validate().is_err());
        c.max_upload_bytes = None;
        c.sample_rate = Some(1);
        assert!(c.validate().is_err());
        assert!(ServingCapabilities::parse_declared(br#"{"unknown":true}"#).is_err());
        assert!(ServingCapabilities::parse_declared(br#"{"formats":["wav"]}"#).is_ok());
        // The DTO itself is lenient across UI/API versions.
        assert!(serde_json::from_str::<ServingCapabilities>(r#"{"unknown":true}"#).is_ok());
    }
}
