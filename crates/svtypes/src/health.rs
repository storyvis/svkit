//! Health-check and version types — shared between FE and BE.
//!
//! Mirrors the route file the platform API.

use serde::{Deserialize, Serialize};

/// GET /health response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Health {
    pub status: String,
    pub version: String,
    /// Where API clients call this server directly (`https://api.example.com`),
    /// when it is not the address the consoles are served from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_url: Option<String>,
}

/// GET /version response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VersionResponse {
    pub version: String,
    pub tag: String,
    /// The build's commit and time: only for a signed-in caller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_time: Option<String>,
}
