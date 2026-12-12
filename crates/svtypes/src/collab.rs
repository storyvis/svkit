//! Collab API contract types — shared between backend and frontend.
//!
//! These types define the HTTP request/response shapes for the realtime
//! collaboration relay. Frontend (Leptos/WASM) imports these to build typed
//! HTTP requests and deserialize responses without duplicating type definitions.

use serde::{Deserialize, Serialize};

use crate::{CollabSessionId, UserId};

// ---------------------------------------------------------------------------
// POST /v1/collab/{folder_id}/join
// ---------------------------------------------------------------------------

/// Request body for POST /v1/collab/{folder_id}/join
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollabJoinRequest {
    /// svid CollabSessionId, minted client-side per browser tab.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub session_id: CollabSessionId,
    pub user_name: Option<String>,
    pub user_picture: Option<String>,
}

/// Response for POST /v1/collab/{folder_id}/join
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollabJoinResponse {
    pub access_level: String,
    pub current_presence: Vec<PresenceEntry>,
    pub last_sync_id: i64,
}

// ---------------------------------------------------------------------------
// POST /v1/collab/{folder_id}/heartbeat and /poll
// ---------------------------------------------------------------------------

/// Request body for POST /v1/collab/{folder_id}/heartbeat and /poll
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HeartbeatRequest {
    /// svid CollabSessionId.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub session_id: CollabSessionId,
    pub cursor_x: Option<f64>,
    pub cursor_y: Option<f64>,
    pub last_sync_id: i64,
    pub presence_hash: Option<i64>,
}

/// Response for heartbeat/poll endpoints
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HeartbeatResponse {
    pub is_snapshot_leader: bool,
    pub presence_changed: bool,
    pub presence_hash: i64,
    pub presence: Vec<PresenceEntry>,
    /// One page of diffs since `last_sync_id`: at most 256, about 8 MiB.
    pub sync: Vec<SyncDiff>,
    /// More diffs follow `sync`: heartbeat again right away with
    /// `last_sync_id` set to the last diff's id.
    #[serde(default)]
    pub sync_has_more: bool,
}

// ---------------------------------------------------------------------------
// POST /v1/collab/{folder_id}/sync
// ---------------------------------------------------------------------------

/// Request body for POST /v1/collab/{folder_id}/sync
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PushSyncRequest {
    /// svid CollabSessionId.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub session_id: CollabSessionId,
    /// Client-side idempotency token (random i64).
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub client_msg_id: crate::RawId,
    /// Target document type: "index", "frame:{frame_id}", "chat"
    pub doc_type: String,
    /// Base64-encoded Automerge binary diff.
    pub sync_data: String,
}

/// Response for push sync (returns the assigned log offset)
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PushSyncResponse {
    pub id: i64,
}

// ---------------------------------------------------------------------------
// POST /v1/collab/{folder_id}/compact
// ---------------------------------------------------------------------------

/// Request body for POST /v1/collab/{folder_id}/compact
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CompactRequest {
    /// Delete all mailbox entries with id <= max_id.
    pub max_id: i64,
}

/// Response for compact
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CompactResponse {
    pub deleted: i64,
}

// ---------------------------------------------------------------------------
// DELETE /v1/collab/{folder_id}/leave
// ---------------------------------------------------------------------------

/// Request body for DELETE /v1/collab/{folder_id}/leave
#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LeaveRequest {
    /// svid CollabSessionId.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub session_id: CollabSessionId,
}

// ---------------------------------------------------------------------------
// Presence & sync entries (used in responses)
// ---------------------------------------------------------------------------

/// A presence entry describing one session in the room.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PresenceEntry {
    /// svid CollabSessionId.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub session_id: CollabSessionId,
    /// svid UserId.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub user_id: UserId,
    pub access_level: String,
    pub user_metadata: serde_json::Value,
    pub cursor_x: Option<f64>,
    pub cursor_y: Option<f64>,
}

/// A CRDT sync diff from the mailbox.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SyncDiff {
    pub id: i64,
    /// svid CollabSessionId of the sender.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub sender_session: CollabSessionId,
    pub doc_type: String,
    /// Base64-encoded Automerge binary diff.
    pub sync_data: String,
    pub created_at: Option<String>,
}
