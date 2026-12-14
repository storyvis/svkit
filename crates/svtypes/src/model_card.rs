//! `GET /api/v1/models`: one entry of `data[]`, written by the gateway and
//! read by the console's pickers and the CLI. OpenRouter's model shape, plus
//! the `sv_` extensions.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ServingCapabilities, pricing::ModelPricing};

pub const MODELS: &str = "/api/v1/models";
/// The models that answer in text: chat models and the candidates for a judge.
pub const TEXT_MODELS: &str = "/api/v1/models?output_modalities=text";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelCard {
    pub id: String,
    #[serde(default)]
    pub object: String,
    pub name: String,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub owned_by: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub context_length: Option<u32>,
    #[serde(default)]
    pub architecture: Architecture,
    #[serde(default)]
    pub pricing: ModelPricing,
    #[serde(default)]
    pub top_provider: TopProvider,
    /// Request fields the catalog says the model takes (`tools`, …); often empty.
    #[serde(default)]
    pub supported_parameters: Vec<String>,
    #[serde(default)]
    pub per_request_limits: Option<Value>,
    #[serde(default)]
    pub default_target: Option<String>,
    /// The providers (of the caller's visible bindings) that serve the model.
    #[serde(default)]
    pub sv_providers: Vec<String>,
    /// Those of them the caller's own provider key serves: the provider bills
    /// those calls and Inferos charges nothing.
    #[serde(default)]
    pub sv_own_key: Vec<String>,
    #[serde(default)]
    pub sv_serving: ServingCapabilities,
    #[serde(default)]
    pub sv_chat: bool,
    #[serde(default)]
    pub sv_endpoints: Vec<ModelEndpoint>,
    /// The workspace's alias for the model this names (`id` is the alias).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sv_alias_of: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Architecture {
    /// `text+image->text`.
    #[serde(default)]
    pub modality: String,
    #[serde(default)]
    pub input_modalities: Vec<String>,
    #[serde(default)]
    pub output_modalities: Vec<String>,
    #[serde(default)]
    pub tokenizer: Option<String>,
    /// Who said what the model takes and produces: `described` (an admin),
    /// `detected` (its provider model's name) or `unknown` (nobody: the
    /// modalities are the text to text every model starts with, and say
    /// nothing about what it can take or produce).
    #[serde(default)]
    pub modalities_source: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TopProvider {
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub context_length: Option<u32>,
    #[serde(default)]
    pub max_completion_tokens: Option<u32>,
    #[serde(default)]
    pub is_moderated: bool,
}

/// A self-hosted endpoint the caller may pin a request to. No physical
/// address or credential.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelEndpoint {
    pub id: String,
    /// `custom`, `dedicated` or `shared`.
    #[serde(default)]
    pub access: String,
    /// Why the caller sees it: `deployment` (its dedicated deployment),
    /// `configured` (an endpoint it connected), `share` (a platform server
    /// shared with it) or `platform` (open to everyone).
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub name: Option<String>,
    /// The model the endpoint actually serves (its Hugging Face name), when
    /// the pool is named after something else.
    #[serde(default)]
    pub served_model: Option<String>,
    #[serde(default)]
    pub deployment_id: Option<String>,
    #[serde(default)]
    pub reserved_concurrency: Option<u32>,
    #[serde(default)]
    pub reserved_tpm: Option<u32>,
}

impl ModelCard {
    /// Served on Inferos GPUs (a deployment, a connected server, a shared or
    /// platform pool) rather than through a provider's API.
    pub fn is_self_hosted(&self) -> bool {
        !self.sv_endpoints.is_empty() || self.sv_providers.iter().any(|p| p == "self_hosted")
    }

    /// Takes `input` and produces `output` (`text`, `image`, `audio`, `video`).
    pub fn handles(&self, input: &str, output: &str) -> bool {
        self.architecture
            .input_modalities
            .iter()
            .any(|m| m == input)
            && self
                .architecture
                .output_modalities
                .iter()
                .any(|m| m == output)
    }

    /// Speech (text in, audio out) or transcription (audio in, text out).
    pub fn supports_direction(&self, speech: bool) -> bool {
        if speech {
            self.handles("text", "audio")
        } else {
            self.handles("audio", "text")
        }
    }

    /// The model name behind a pool or deployment name, when it differs.
    pub fn served_model(&self) -> Option<&str> {
        self.sv_endpoints
            .iter()
            .filter_map(|e| e.served_model.as_deref())
            .find(|m| !m.is_empty() && *m != self.name && *m != self.id)
    }

    /// Where the model runs, in a phrase: "Your deployment qwen3-vllm",
    /// "Inferos platform", "Provider API".
    pub fn where_runs(&self) -> String {
        if !self.is_self_hosted() {
            return "Provider API".into();
        }
        let mut places: Vec<String> = self
            .sv_endpoints
            .iter()
            .map(ModelEndpoint::where_label)
            .collect();
        places.dedup();
        places.join("; ")
    }
}

impl ModelEndpoint {
    /// Where the endpoint lives, in a phrase.
    pub fn where_label(&self) -> String {
        match self.source.as_str() {
            "deployment" => format!("Your deployment {}", self.name.as_deref().unwrap_or(""))
                .trim_end()
                .to_string(),
            "configured" => format!("Your endpoint {}", self.name.as_deref().unwrap_or(""))
                .trim_end()
                .to_string(),
            "share" => self.share_label(),
            "platform" => "Inferos platform".into(),
            // An older API: fall back to its access level.
            _ => match self.access.as_str() {
                "dedicated" => "Dedicated managed endpoint".into(),
                "shared" => "Shared managed endpoint".into(),
                _ => "Your connected endpoint".into(),
            },
        }
    }

    fn share_label(&self) -> String {
        let mut held = Vec::new();
        if let Some(c) = self.reserved_concurrency {
            held.push(format!("{c} concurrent"));
        }
        if let Some(t) = self.reserved_tpm {
            held.push(format!("{t} tokens/min"));
        }
        if held.is_empty() {
            "Shared with your workspace".into()
        } else {
            format!("Shared with your workspace, {} reserved", held.join(", "))
        }
    }
}

/// A gateway model id as people read it. A workspace's own model is
/// `<workspace id>/<name>`, so that it never takes a name in the shared
/// catalog; read, it is `<name>`, the display name the gateway gives it
/// (`router_model_display_name`). Any other id reads as itself. Where a page
/// has the catalog, the model's `name` comes first: someone may have set it.
pub fn display_name(id: &str) -> &str {
    match id.split_once('/') {
        Some((workspace, name))
            if workspace.len() == 36
                && !name.is_empty()
                && workspace.parse::<crate::RawId>().is_ok() =>
        {
            name
        }
        _ => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_the_openrouter_shape_with_the_sv_extensions() {
        let card = ModelCard {
            id: "m".into(),
            name: "M".into(),
            object: "model".into(),
            ..Default::default()
        };
        let v = serde_json::to_value(&card).unwrap();
        // Sorted: the order written depends on how serde_json is built.
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "architecture",
                "context_length",
                "created",
                "default_target",
                "description",
                "id",
                "name",
                "object",
                "owned_by",
                "per_request_limits",
                "pricing",
                "supported_parameters",
                "sv_chat",
                "sv_endpoints",
                "sv_own_key",
                "sv_providers",
                "sv_serving",
                "top_provider",
            ]
        );
        // Nulls are written, as before: a client may test for the key.
        assert!(
            v["description"].is_null()
                && v["per_request_limits"].is_null()
                && v["architecture"]["tokenizer"].is_null()
        );
        assert_eq!(v["top_provider"]["is_moderated"], false);
        // A reader needs only the id and the name.
        let read: ModelCard =
            serde_json::from_value(serde_json::json!({"id": "a", "name": "A"})).unwrap();
        assert!(!read.sv_chat && read.sv_endpoints.is_empty());
    }

    #[test]
    fn audio_choices_follow_advertised_modalities_not_model_names() {
        let mut model = ModelCard {
            id: "tts-whisper-asr".into(),
            name: "Speech".into(),
            ..Default::default()
        };
        assert!(!model.supports_direction(true) && !model.supports_direction(false));
        model.architecture.input_modalities = vec!["audio".into()];
        model.architecture.output_modalities = vec!["text".into()];
        assert!(model.supports_direction(false) && !model.supports_direction(true));
        model.architecture.input_modalities = vec!["text".into()];
        model.architecture.output_modalities = vec!["audio".into()];
        assert!(model.supports_direction(true) && !model.supports_direction(false));
    }

    #[test]
    fn a_workspace_model_reads_without_the_workspace_id() {
        // A workspace id as the gateway prints it (canonical UUIDv8 text).
        let workspace = "01a241bc-5cb9-805e-9835-99c5d76c2040";
        assert_eq!(
            display_name(&format!("{workspace}/Qwen/Qwen3-8B")),
            "Qwen/Qwen3-8B"
        );
        assert_eq!(display_name(&format!("{workspace}/chat")), "chat");
        // Anything else reads as itself.
        for id in [
            "gemma-e2b",
            "Qwen/Qwen3-8B",
            "openai/gpt-5",
            workspace,
            &format!("{workspace}/"),
            // Not an id: the wrong length, or not a UUIDv8.
            "01a241bc5cb9805e983599c5d76c2040/model",
            "01a241bc-5cb9-405e-9835-99c5d76c2040/model",
            "/mnt/models/qwen3",
        ] {
            assert_eq!(display_name(id), id);
        }
    }

    #[test]
    fn where_a_model_runs() {
        let endpoint = |source: &str, name: Option<&str>| ModelEndpoint {
            source: source.into(),
            name: name.map(str::to_string),
            ..Default::default()
        };
        let own = ModelCard {
            sv_endpoints: vec![endpoint("deployment", Some("qwen3-vllm"))],
            ..Default::default()
        };
        assert_eq!(own.where_runs(), "Your deployment qwen3-vllm");
        // Two deployments of one model: both, in order.
        let two = ModelCard {
            sv_endpoints: vec![
                endpoint("deployment", Some("a")),
                endpoint("deployment", Some("b")),
            ],
            ..Default::default()
        };
        assert_eq!(two.where_runs(), "Your deployment a; Your deployment b");
        let platform = ModelCard {
            sv_endpoints: vec![endpoint("platform", None), endpoint("platform", None)],
            ..Default::default()
        };
        assert_eq!(platform.where_runs(), "Inferos platform");
        let shared = ModelEndpoint {
            reserved_concurrency: Some(4),
            ..endpoint("share", None)
        };
        assert_eq!(
            shared.where_label(),
            "Shared with your workspace, 4 concurrent reserved"
        );
        let cloud = ModelCard {
            sv_providers: vec!["openai".into()],
            ..Default::default()
        };
        assert_eq!(cloud.where_runs(), "Provider API");
    }
}
