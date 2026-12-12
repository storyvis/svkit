//! Prompt row type, mirroring the `prompts` table columns so a pgvis / HTTP JSON
//! row deserializes directly into it.

use serde::{Deserialize, Serialize};
use svtypes::{ModelId, PromptId, UserId};

fn default_kind() -> String {
    "general".to_string()
}
fn default_version() -> i32 {
    1
}
fn default_status() -> String {
    "active".to_string()
}
fn text_modalities() -> Vec<String> {
    vec!["text".to_string()]
}

/// One prompt from the registry. The domain type — ids are typed svids
/// (serialized as UUID strings at API / frontend boundaries). The backend's
/// pgvis read path deserializes a numeric `PromptRow` and maps into this (mirrors
/// `drive::db::FileRow → File`), so this type never has to match pgvis's numeric
/// `bigint` shape directly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prompt {
    /// PromptId svid (tag = 100).
    pub id: PromptId,
    pub system_key: String,

    #[serde(default)]
    pub title: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_version")]
    pub version: i32,

    // ── The three bodies (any may be empty by `kind`) ──────────────────────
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub user_prompt: String,
    #[serde(default)]
    pub negative_prompt: String,

    // ── Model compatibility / routing ──────────────────────────────────────
    #[serde(default)]
    pub model_hint: Option<String>,
    #[serde(default)]
    pub compatible_models: Vec<String>,
    /// Resolved model ids this prompt targets (ModelId svids, tag = 64).
    #[serde(default)]
    pub model_ids: Vec<ModelId>,

    // ── Defaults & metadata ────────────────────────────────────────────────
    #[serde(default)]
    pub params: serde_json::Value,
    #[serde(default = "text_modalities")]
    pub input_modalities: Vec<String>,
    #[serde(default = "text_modalities")]
    pub output_modalities: Vec<String>,

    /// Owner for user-created prompts (UserId svid); `None` = platform prompt.
    #[serde(default)]
    pub creator_id: Option<UserId>,
    #[serde(default = "default_status")]
    pub status: String,
}

impl Prompt {
    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    /// `params.template_vars` (the `{{VARS}}` this prompt expects), or empty.
    pub fn template_vars(&self) -> Vec<String> {
        self.params
            .get("template_vars")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// A prompt rendered with concrete variable values, ready to issue to a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    /// Static cacheable system message (no `{{vars}}`).
    pub system: String,
    /// User message with `{{vars}}` substituted.
    pub user: String,
    /// Image/video "avoid" prompt (usually static).
    pub negative: String,
    /// Preferred model slug, if any.
    pub model_hint: Option<String>,
    /// Generation/template params (aspect, steps, response format, …).
    pub params: serde_json::Value,
}
