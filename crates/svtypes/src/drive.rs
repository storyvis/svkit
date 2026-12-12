//! Drive API contract types — shared between backend and frontend.
//!
//! These types define the HTTP request/response shapes for the drive API.
//! Frontend (Leptos/WASM) imports these to build typed HTTP requests and
//! deserialize responses without duplicating type definitions.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{File, Folder, RootFolderId, TrashFolderId};

// ---------------------------------------------------------------------------
// Shared pagination
// ---------------------------------------------------------------------------

/// Pagination query params used by multiple drive endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PaginationQuery {
    /// Maximum number of items to return.
    pub limit: Option<i64>,
    /// Cursor for the next page (UUID/human-readable encoded ID).
    pub cursor: Option<String>,
}

/// Folder listing supports independent file/container cursors and an exact
/// child-name lookup, so callers need not download a whole directory to find it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ListFolderQuery {
    pub limit: Option<i64>,
    /// A file ID continues files; a container ID continues subfolders.
    pub cursor: Option<String>,
    #[serde(default)]
    pub subfolder_name: Option<String>,
}

// ---------------------------------------------------------------------------
// GET /v1/drive
// ---------------------------------------------------------------------------

/// Response for GET /v1/drive — the user's root and trash folder IDs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DriveRootResponse {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub root_folder_id: RootFolderId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub trash_folder_id: TrashFolderId,
}

// ---------------------------------------------------------------------------
// POST /v1/drive/folders
// ---------------------------------------------------------------------------

/// Kind of container to create via POST /v1/drive/folders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum ContainerKind {
    /// Regular folder (svid tag=8).
    #[default]
    Folder,
    /// Project container (svid tag=11) — holds files/images or CRDT documents
    /// (image editor / storyboard canvas).
    Project,
    /// A value a newer server sent that this release doesn't know
    /// (feature `forward-compat`; README, "Compatibility").
    #[cfg(feature = "forward-compat")]
    #[serde(other)]
    Unknown,
}

/// Request to create a new folder (or project container).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateFolderRequest {
    /// Parent folder ID (UUID/human-readable encoded).
    pub parent_folder_id: String,
    /// The name for the new folder.
    pub name: String,
    /// Which kind of container to create. Defaults to a regular folder.
    #[serde(default)]
    pub kind: ContainerKind,
}

/// Response after folder creation — echoes the created folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateFolderResponse {
    pub folder_id: String,
    pub folder: Folder,
}

// ---------------------------------------------------------------------------
// PATCH /v1/drive/folders/{folder_id}
// ---------------------------------------------------------------------------

/// Request to rename a folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RenameFolderRequest {
    pub name: String,
}

// ---------------------------------------------------------------------------
// GET /v1/drive/folders/{folder_id}
// ---------------------------------------------------------------------------

/// Response for listing folder contents.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ListFolderResponse {
    /// The folder ID being listed.
    pub folder_id: String,
    /// The current folder's information.
    pub folder: Folder,
    /// Child subfolders on the first page or a container-cursor page, by id DESC.
    pub subfolders: Vec<Folder>,
    /// Pass this container ID as `cursor` to fetch the next subfolder page.
    pub subfolder_next_cursor: Option<String>,
    /// Files on the first page or a file-cursor page, ordered by id DESC.
    pub files: Vec<File>,
    /// Cursor for the next page of files.
    pub next_cursor: Option<String>,
}

// ---------------------------------------------------------------------------
// POST /v1/drive/folders/{folder_id}/move
// ---------------------------------------------------------------------------

/// Request to move a folder to a different parent.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MoveFolderRequest {
    /// Destination parent folder ID (UUID/human-readable encoded).
    pub destination_folder_id: String,
}

/// Response after moving a folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MoveFolderResponse {
    pub folder_id: String,
    pub parent_folder_id: String,
}

// ---------------------------------------------------------------------------
// POST /v1/drive/folders/{folder_id}/trash
// POST /v1/drive/files/{file_id}/trash
// ---------------------------------------------------------------------------

/// Response after moving a resource to trash.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MoveToTrashResponse {
    pub resource_id: String,
    pub trash_folder_id: String,
}

// ---------------------------------------------------------------------------
// GET /v1/drive/trash
// ---------------------------------------------------------------------------

/// Whose trash a [`TrashContainer`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum TrashScope {
    /// The user's own trash (My Drive items).
    Personal,
    /// An account's trash (items trashed from inside that account).
    Account,
}

/// A trash folder the caller can open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrashContainer {
    pub folder_id: String,
    pub scope: TrashScope,
    /// The account, for an account trash.
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    /// Where its items live when not trashed: My Drive's root for the
    /// personal trash, the account folder for an account trash.
    pub home_folder_id: String,
}

/// Response for GET /v1/drive/trash — personal trash first, then accounts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ListTrashResponse {
    pub containers: Vec<TrashContainer>,
}

// ---------------------------------------------------------------------------
// POST /v1/drive/folders/{folder_id}/restore
// POST /v1/drive/files/{file_id}/restore
// ---------------------------------------------------------------------------

/// Response after restoring a resource from trash to the folder it was
/// trashed from.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RestoreResponse {
    pub resource_id: String,
    pub folder_id: String,
}

// ---------------------------------------------------------------------------
// GET /v1/drive/{resource_id} — breadcrumb path
// ---------------------------------------------------------------------------

/// Response containing the resource's location path to root.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResourceLocationResponse {
    pub resource_id: String,
    /// Folders from the immediate parent to root. Ordered parent → root.
    pub folders: Vec<Folder>,
}

// ---------------------------------------------------------------------------
// GET /v1/drive/shared
// ---------------------------------------------------------------------------

/// A single shared resource entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SharedResourceItem {
    /// The shared resource's ID (human-readable).
    pub resource_id: String,
    /// The ACL flags granted to the user on this resource.
    pub acl_flags: i64,
}

/// Response for listing shared resources.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ListSharedResponse {
    pub items: Vec<SharedResourceItem>,
    /// Folders referenced by the shared items (keyed by human-readable ID).
    pub folder_items: HashMap<String, Folder>,
    /// Files referenced by the shared items (keyed by human-readable ID).
    pub file_items: HashMap<String, File>,
    /// Cursor for the next page.
    pub next_cursor: Option<String>,
}

// ---------------------------------------------------------------------------
// File API types
// ---------------------------------------------------------------------------

/// Request to rename a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RenameFileRequest {
    /// The new name for the file.
    pub name: String,
}

/// Request to move a file to a different folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MoveFileRequest {
    /// The destination folder ID (UUID/human-readable encoded).
    pub destination_folder_id: String,
}

/// Response after moving a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MoveFileResponse {
    /// The file ID that was moved (human-readable).
    pub file_id: String,
    /// The new folder ID where the file is located (human-readable).
    pub folder_id: String,
}

/// Request to update file metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdateMetadataRequest {
    /// JSON metadata for the file (e.g., dimensions, duration, custom properties).
    pub metadata: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// ACL Management types
// ---------------------------------------------------------------------------

/// Response for GET /v1/drive/{resource_id}/acl — effective ACL for current user.
///
/// Reports the user's effective capabilities on this resource (resolved from the
/// per-user ACL row). Public flags are managed separately via the /acl/public
/// endpoint and are NOT included here — they apply to anonymous/unauthenticated access.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResourceAclResponse {
    pub resource_id: String,
    pub acl_flags: i64,
    pub can_read: bool,
    pub can_write: bool,
    pub can_share: bool,
    pub can_delete: bool,
    pub can_comment: bool,
    pub can_lock: bool,
    pub is_owner: bool,
    pub inherited: bool,
}

/// Request to set public access on a resource.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetPublicAccessRequest {
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub write: bool,
    #[serde(default)]
    pub share: bool,
    #[serde(default)]
    pub delete: bool,
    #[serde(default)]
    pub comment: bool,
    #[serde(default)]
    pub lock: bool,
}

/// Request to share with a specific user.
/// Provide **either** `email` or `user_id`, not both.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareWithUserRequest {
    pub email: Option<String>,
    pub user_id: Option<String>,
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub write: bool,
    #[serde(default)]
    pub share: bool,
    #[serde(default)]
    pub delete: bool,
    #[serde(default)]
    pub comment: bool,
    #[serde(default)]
    pub lock: bool,
}

/// Request to share with a group.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareWithGroupRequest {
    pub group_id: String,
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub write: bool,
    #[serde(default)]
    pub share: bool,
    #[serde(default)]
    pub delete: bool,
    #[serde(default)]
    pub comment: bool,
    #[serde(default)]
    pub lock: bool,
}

/// Query params for revoking user access.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RevokeUserQuery {
    pub user_id: String,
}

/// Query params for revoking group access.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RevokeGroupQuery {
    pub group_id: String,
}

/// Response after share/revoke mutations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareResponse {
    pub resource_id: String,
    pub accessor_id: String,
    pub acl_flags: i64,
}

/// Response after revoking access.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RevokeResponse {
    pub resource_id: String,
    pub accessor_id: String,
    pub revoked: bool,
}

/// A single accessor entry in the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccessorEntry {
    /// The accessor's ID (human-readable).
    pub accessor_id: String,
    /// Raw ACL flags on this entry.
    pub acl_flags: i64,
    /// Type of accessor: "user" or "group" (from svid tag bits).
    pub accessor_type: String,
    /// User email (populated when accessor_type == "user").
    pub email: Option<String>,
    /// User name (populated when accessor_type == "user").
    pub name: Option<String>,
    /// User avatar URL (populated when accessor_type == "user").
    pub avatar_url: Option<String>,
}

/// Response for listing all accessors on a resource.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ListAccessorsResponse {
    pub resource_id: String,
    pub accessors: Vec<AccessorEntry>,
}

// ---------------------------------------------------------------------------
// Upload limits — one definition for the server's checks and the client's.
// ---------------------------------------------------------------------------

/// Largest body of a single-request upload (100 MiB).
pub const MAX_UPLOAD_BYTES: u64 = 100 * 1024 * 1024;
/// Largest body of one part of a chunked upload (64 MiB).
pub const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;
/// Most parts one chunked upload may have: at the largest part size, exactly
/// the file cap, so staged data is bounded by it.
pub const MAX_UPLOAD_PARTS: u32 = 512;
/// Largest file a chunked upload may assemble (32 GiB).
pub const MAX_CHUNKED_FILE_BYTES: u64 = MAX_PART_BYTES * MAX_UPLOAD_PARTS as u64;

/// The part size a client sends a `size`-byte file in: 32 MiB, or the
/// largest part when that would need more than [`MAX_UPLOAD_PARTS`].
pub fn upload_part_bytes(size: u64) -> u64 {
    let small = MAX_PART_BYTES / 2;
    if size <= small * MAX_UPLOAD_PARTS as u64 {
        small
    } else {
        MAX_PART_BYTES
    }
}

#[cfg(test)]
mod upload_limit_tests {
    use super::*;

    #[test]
    fn every_allowed_size_fits_the_part_count() {
        for size in [
            1,
            MAX_UPLOAD_BYTES,
            16 << 30,
            (16 << 30) + 1,
            MAX_CHUNKED_FILE_BYTES,
        ] {
            let part = upload_part_bytes(size);
            assert!(part <= MAX_PART_BYTES);
            assert!(size.div_ceil(part) <= u64::from(MAX_UPLOAD_PARTS), "{size}");
        }
    }
}

// ---------------------------------------------------------------------------
// Route constants — used by both FE and BE to avoid hardcoded URL strings.
// ---------------------------------------------------------------------------

pub mod routes {
    /// GET — user's root and trash folder IDs.
    pub const ROOT: &str = "/api/v1/drive";
    /// GET — list folder contents.
    pub const FOLDERS: &str = "/api/v1/drive/folders";
    /// GET — list files shared with the user.
    pub const SHARED: &str = "/api/v1/drive/shared";
    /// GET — the trash containers the caller can open.
    pub const TRASH: &str = "/api/v1/drive/trash";

    /// Build folder detail URL: GET /api/v1/drive/folders/{id}
    pub fn folder(id: &str) -> String {
        format!("/api/v1/drive/folders/{id}")
    }
    /// Build folder move URL: POST /api/v1/drive/folders/{id}/move
    pub fn folder_move(id: &str) -> String {
        format!("/api/v1/drive/folders/{id}/move")
    }
    /// Build folder trash URL: POST /api/v1/drive/folders/{id}/trash
    pub fn folder_trash(id: &str) -> String {
        format!("/api/v1/drive/folders/{id}/trash")
    }
    /// Build folder restore URL: POST /api/v1/drive/folders/{id}/restore
    pub fn folder_restore(id: &str) -> String {
        format!("/api/v1/drive/folders/{id}/restore")
    }
    /// Build file detail URL: PATCH /api/v1/drive/files/{id}
    pub fn file(id: &str) -> String {
        format!("/api/v1/drive/files/{id}")
    }
    /// Build file move URL: POST /api/v1/drive/files/{id}/move
    pub fn file_move(id: &str) -> String {
        format!("/api/v1/drive/files/{id}/move")
    }
    /// Build file trash URL: POST /api/v1/drive/files/{id}/trash
    pub fn file_trash(id: &str) -> String {
        format!("/api/v1/drive/files/{id}/trash")
    }
    /// Build file restore URL: POST /api/v1/drive/files/{id}/restore
    pub fn file_restore(id: &str) -> String {
        format!("/api/v1/drive/files/{id}/restore")
    }
    /// Build file download URL: GET /api/v1/drive/files/{id}/download
    pub fn file_download(id: &str) -> String {
        format!("/api/v1/drive/files/{id}/download")
    }
    /// Build upload URL base: POST /api/v1/drive/folders/{id}/upload
    /// Caller must append `?filename=<url-encoded-name>`.
    pub fn folder_upload(folder_id: &str) -> String {
        format!("/api/v1/drive/folders/{folder_id}/upload")
    }
    /// Build chunked-upload part URL:
    /// PUT /api/v1/drive/folders/{id}/uploads/{upload_id}/parts/{n}
    pub fn upload_part(folder_id: &str, upload_id: &str, part: u32) -> String {
        format!("/api/v1/drive/folders/{folder_id}/uploads/{upload_id}/parts/{part}")
    }
    /// Build chunked-upload completion URL base:
    /// POST /api/v1/drive/folders/{id}/uploads/{upload_id}/complete
    /// Caller must append `?filename=<url-encoded-name>&parts=<count>`.
    pub fn upload_complete(folder_id: &str, upload_id: &str) -> String {
        format!("/api/v1/drive/folders/{folder_id}/uploads/{upload_id}/complete")
    }
    /// Build breadcrumb URL: GET /api/v1/drive/{resource_id}
    pub fn resource(id: &str) -> String {
        format!("/api/v1/drive/{id}")
    }
    /// Build ACL URL: GET /api/v1/drive/{id}/acl
    pub fn acl(id: &str) -> String {
        format!("/api/v1/drive/{id}/acl")
    }
    /// Build ACL accessors URL: GET /api/v1/drive/{id}/acl/accessors
    pub fn acl_accessors(id: &str) -> String {
        format!("/api/v1/drive/{id}/acl/accessors")
    }
    /// Build ACL user URL: PUT/DELETE /api/v1/drive/{id}/acl/user
    pub fn acl_user(id: &str) -> String {
        format!("/api/v1/drive/{id}/acl/user")
    }
}
