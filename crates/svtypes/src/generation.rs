//! Generation API types — shared across FE (WASM) and BE (native).
//!
//! Mirrors the `generations`, `models`, `model_providers`, and `generation_log`
//! tables, plus the request/response envelopes for the `/v1` generation routes.
//! The `Part` enum is the uniform multimodal content shape (text + media may
//! interleave in one response); it mirrors `kalpa_core::generation::Part` but is
//! redeclared here so WASM frontends don't pull in the native provider crate.

use serde::{Deserialize, Serialize};

use crate::{FileId, ModelId, UserId};

// ---------------------------------------------------------------------------
// status + content parts
// ---------------------------------------------------------------------------

/// The `generation_status` enum — variation-aware job lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum GenerationStatus {
    Created,
    Queued,
    Running,
    Partial,
    Completed,
    Failed,
    Cancelled,
    /// A value a newer server sent that this release doesn't know
    /// (feature `forward-compat`; README, "Compatibility").
    #[cfg(feature = "forward-compat")]
    #[serde(other)]
    Unknown,
}

/// One piece of multimodal content. Requests and responses are both `Vec<Part>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Part {
    Text {
        text: String,
    },
    Image {
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        b64_data: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        mime: Option<String>,
        /// Output-only: the materialized file SVID (UUID). Present in responses
        /// instead of `b64_data` after server-side materialization.
        #[serde(skip_serializing_if = "Option::is_none")]
        file_id: Option<String>,
    },
    Video {
        url: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        mime: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        file_id: Option<String>,
    },
    Audio {
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        b64_data: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        mime: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        file_id: Option<String>,
    },
    Embedding {
        vector: Vec<f32>,
    },
    /// Reference to an existing Drive file by SVID. Resolved server-side into
    /// the appropriate media part (Image/Audio) before dispatch to the provider.
    /// Clients use this to avoid re-sending large files on every request.
    #[serde(rename = "file_ref")]
    FileRef {
        /// UUID SVID of the file.
        file_id: String,
        /// Optional mime override (uses the file's stored mime_type if absent).
        #[serde(skip_serializing_if = "Option::is_none")]
        mime: Option<String>,
    },
}

// ---------------------------------------------------------------------------
// row DTOs
// ---------------------------------------------------------------------------

/// A row from the `generations` table. `id` is polymorphic across the gen-tag
/// block (256-511, `svtypes::is_generation_tag`), so it carries no single newtype.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Generation {
    /// Polymorphic gen-tag id (256-511). UUID string on the wire.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: crate::RawId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub user_id: UserId,
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<String>))]
    pub model_ids: Vec<ModelId>,
    pub variations_count: i32,
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<String>))]
    pub input_ids: Vec<FileId>,
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<String>))]
    pub output_ids: Vec<FileId>,
    pub status: GenerationStatus,
    pub request_meta: Option<serde_json::Value>,
    pub response_meta: Option<serde_json::Value>,
    pub error_messages: Vec<String>,
    /// Durable conversation/session id, resolved once in the platform's generation executor
    /// from either the request body or `params.conversation_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

/// A row from the `models` table (logical capability).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Model {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: ModelId,
    pub slug: String,
    pub display_name: Option<String>,
    pub supported_gen_types: Vec<i16>,
    pub input_modalities: Vec<String>,
    pub output_modalities: Vec<String>,
    pub params_schema: Option<serde_json::Value>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

/// A row from the `generation_log` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GenerationLog {
    /// `generation_log` sequence, encoded as a decimal string.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    #[serde(with = "crate::decimal_i64")]
    pub id: i64,
    /// Polymorphic gen-tag id (256-511). UUID string on the wire.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub generation_id: crate::RawId,
    pub variation_index: Option<i32>,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub model_id: Option<ModelId>,
    pub event: String,
    pub status: Option<GenerationStatus>,
    pub level: String,
    pub message: Option<String>,
    pub data: Option<serde_json::Value>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// request / response envelopes
// ---------------------------------------------------------------------------

/// Request body for the `/v1` generation routes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateGenerationRequest {
    /// Model reference: logical slug (`"flux-dev"`) or pinned (`"fal:fal-ai/flux/dev"`).
    /// Ignored when `models` is set (multi-model fan-out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Multiple model refs for fan-out; produces one result group per model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    /// Convenience text prompt (becomes a single text input part).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// Explicit input parts (overrides `prompt` when present).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Part>>,
    /// Folder the generation (and its outputs) resides in (UUID svid).
    pub folder_id: String,
    /// Optional client-minted generation id (UUID svid with a gen-tag),
    /// minted within a day of now (else 400): generations are partitioned by
    /// their time-ordered id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Number of variations to generate (1-16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variations_count: Option<i32>,
    /// Provider-neutral, model-specific parameters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<serde_json::Value>,
    /// Optional hint constraining output modalities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_modalities: Option<Vec<String>>,
    /// Durable conversation/session id. Falls back to `params.conversation_id`
    /// when unset (see the platform's generation executor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

#[cfg(test)]
mod id_wire_tests {
    use super::*;

    // Above JS's 2^53 safe-integer limit; a real gen svid carries a gen-tag
    // (256-511) in its high bits, so it is always well beyond 2^53.
    const BIG: i64 = (1i64 << 53) + 4242;

    #[test]
    fn generation_id_is_string_and_survives_big() {
        // `id` is the polymorphic UUIDv8 string field under test;
        // `user_id` must carry a valid user tag to deserialize.
        let g = Generation {
            id: crate::RawId::from_parts(1048576, false, 0, 0).expect("valid UUIDv8 fixture"),
            user_id: crate::mint::<crate::UserIdMarker>(),
            model_ids: vec![],
            variations_count: 1,
            input_ids: vec![],
            output_ids: vec![],
            status: GenerationStatus::Created,
            request_meta: None,
            response_meta: None,
            error_messages: vec![],
            session_id: None,
            created_at: "t".into(),
            updated_at: "t".into(),
            deleted_at: None,
        };
        let j = serde_json::to_value(&g).unwrap();
        assert!(j["id"].is_string(), "id must be a JSON string: {}", j["id"]);
        let back: Generation = serde_json::from_value(j).unwrap();
        assert_eq!(
            back.id,
            crate::RawId::from_parts(1048576, false, 0, 0).expect("valid UUIDv8 fixture")
        );
    }

    #[test]
    fn generation_log_ids_are_strings_and_survive_big() {
        let l = GenerationLog {
            id: BIG,
            generation_id: crate::RawId::from_parts(1048576, false, 3, 0)
                .expect("valid UUIDv8 fixture"),
            variation_index: None,
            model_id: None,
            event: "e".into(),
            status: None,
            level: "info".into(),
            message: None,
            data: None,
            created_at: "t".into(),
        };
        let j = serde_json::to_value(&l).unwrap();
        assert!(j["id"].is_string());
        assert!(j["generation_id"].is_string());
        let back: GenerationLog = serde_json::from_value(j).unwrap();
        assert_eq!(
            (back.id, back.generation_id),
            (
                BIG,
                crate::RawId::from_parts(1048576, false, 3, 0).expect("valid UUIDv8 fixture")
            )
        );
    }
}
