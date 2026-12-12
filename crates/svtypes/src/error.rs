//! The one error body every svapi route returns (except the OpenAI-compatible
//! `/v1` surface, which keeps OpenAI's own shape by contract).

use serde::{Deserialize, Serialize};

/// `{"error_code": "NOT_FOUND", "message": "...", "detail": "..."}`.
///
/// `error_code` is machine-readable (SCREAMING_SNAKE_CASE); `message` is for
/// people; `detail` is an optional actionable hint (e.g. what to do next).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ApiErrorBody {
    pub error_code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}
