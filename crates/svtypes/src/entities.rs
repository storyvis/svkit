//! Database entity types — shared across FE (WASM) and BE (native).
//!
//! These structs are the single source of truth for the shape of data
//! flowing between Postgres (via pgvis), the REST API, and Leptos frontends.
//! They derive Serde and map 1:1 to the migration schema.
//!
//! ## Usage
//!
//! **Backend (deserialize from pgvis or tokio-postgres):**
//! ```rust,ignore
//! let json: serde_json::Value = backend.execute(&ctx, &sql, &[]).await?.body;
//! let users: Vec<User> = serde_json::from_value(json)?;
//! ```
//!
//! **Frontend (deserialize from REST JSON):**
//! ```rust,ignore
//! let users: Vec<User> = fetch("/db/api/public/users").json().await?;
//! ```

use serde::{Deserialize, Serialize};

use crate::{
    AccountId, FileId, FolderId, GroupId, ProjectId, RootFolderId, SvIdTag, TrashFolderId, UserId,
};

// ---------------------------------------------------------------------------
// ContainerId — polymorphic container (covers all valid `folders` table id tags)
// ---------------------------------------------------------------------------

/// Polymorphic container ID — covers all valid `folders` table id tags.
///
/// The `folders` table stores multiple entity types distinguished by their svid
/// tag bits: group (tag=2), account (tag=3), folder (tag=8), root_folder (tag=9),
/// trash_folder (tag=10), project (tag=11). This enum provides type-safe
/// discrimination.
///
/// Generated impls (via `SvidDomain`): `tag()`, `to_raw()`, `to_uuid()`,
/// `from_raw()`, `from_uuid()`, `Display`, `FromStr`, `Serialize`,
/// `Deserialize`, `From<Inner>`, `TryFrom<RawId>`, `Into<RawId>`.
#[derive(svid::SvidDomain, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[svid(error_label = "container", tag = SvIdTag, bits = 128)]
pub enum ContainerId {
    /// Group container (svid tag=2)
    Group(GroupId),
    /// Account container (svid tag=3)
    Account(AccountId),
    /// Regular folder (svid tag=8)
    Folder(FolderId),
    /// User's root folder (svid tag=9)
    Root(RootFolderId),
    /// User's trash folder (svid tag=10)
    Trash(TrashFolderId),
    /// Project container (svid tag=11) — folder holding files/images or CRDT documents.
    Project(ProjectId),
}

impl ContainerId {
    /// Whether this is a system folder (root or trash) that cannot be user-modified.
    pub fn is_system(self) -> bool {
        matches!(self, Self::Root(_) | Self::Trash(_))
    }

    /// Whether this is a project container.
    pub fn is_project(self) -> bool {
        matches!(self, Self::Project(_))
    }

    /// Check if a raw SVID128 has a tag that corresponds to a container (folder-table) entity.
    /// Uses the SvidDomain derive's `from_raw` to stay in sync with enum variants.
    pub fn is_container_tag(raw: crate::RawId) -> bool {
        Self::from_raw(raw).is_ok()
    }
}

// ---------------------------------------------------------------------------
// users
// ---------------------------------------------------------------------------

/// A row from the `users` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct User {
    /// svid user id (serialized as UUID in JSON).
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: UserId,
    pub name: String,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    pub username: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub google_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linkedin_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    pub email_verified: bool,
    pub eula_accepted: bool,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

// ---------------------------------------------------------------------------
// folders (accounts / groups are also folders, distinguished by svid tag)
// ---------------------------------------------------------------------------

/// A row from the `folders` table.
///
/// The `folders` table is a universal container: regular folders, accounts,
/// groups, root folders, and trash folders are all stored here, distinguished
/// by the svid tag in their `id`. Use pattern matching on `ContainerId`
/// variants to determine the container type.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Folder {
    /// Polymorphic container id — tag bits encode the type (folder/root/trash/group/account).
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: ContainerId,
    pub name: String,
    /// Polymorphic owner: user, account, or group (svid tag in the SVID128 self-describes).
    /// UUID string on the wire (JS-number precision safety).
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub owner_id: crate::RawId,
    /// Parent container in the folder hierarchy.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub parent_folder_id: Option<ContainerId>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

impl Folder {
    /// Whether this is the user's root folder.
    pub fn is_root(&self) -> bool {
        matches!(self.id, ContainerId::Root(_))
    }

    /// Whether this is the user's trash folder.
    pub fn is_trash(&self) -> bool {
        matches!(self.id, ContainerId::Trash(_))
    }

    /// Whether this is a system folder (root or trash).
    pub fn is_system(&self) -> bool {
        self.id.is_system()
    }
}

// ---------------------------------------------------------------------------
// files
// ---------------------------------------------------------------------------

/// A row from the `files` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct File {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: FileId,
    pub name: String,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub creator_id: UserId,
    pub sha256: String,
    pub mime_type: String,
    pub size: i64,
    pub r2_url: Option<String>,
    pub s3_url: Option<String>,
    pub gcs_url: Option<String>,
    pub local_path: Option<String>,
    pub external_url: Option<String>,
    /// Arbitrary metadata (dimensions, duration, etc.).
    pub metadata: Option<serde_json::Value>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

// ---------------------------------------------------------------------------
// acl
// ---------------------------------------------------------------------------

/// A row from the `acl` table (Linux-style permission bits).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Acl {
    /// Polymorphic resource being protected. UUID string on the wire.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub resource_id: crate::RawId,
    /// Polymorphic accessor (user or group). UUID string on the wire.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub accessor_id: crate::RawId,
    /// Permission bits (see `svacl` crate for interpretation).
    pub acl_flags: i64,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

// ---------------------------------------------------------------------------
// location (universal polymorphic edge)
// ---------------------------------------------------------------------------

/// A row from the `location` table — resource → container edge.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Location {
    /// Polymorphic resource (user, file, folder, etc.). UUID string on the wire.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub resource_id: crate::RawId,
    /// Polymorphic container (folder, account, group). UUID string on the wire.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub folder_id: crate::RawId,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

#[cfg(test)]
mod id_wire_tests {
    use super::*;

    // An svid above JS's 2^53 safe-integer limit — the value that would corrupt
    // if its raw integer representation reached JSON as a number.
    const BIG: crate::RawId =
        crate::RawId::from_parts(1048576, false, 461, 12).expect("valid UUIDv8 fixture");

    #[test]
    fn folder_owner_id_is_string_and_survives_big() {
        // `id` must be a valid container tag; `owner_id` is the polymorphic
        // string field under test, so it may hold any valid SVID128 tag.
        let f = Folder {
            id: ContainerId::Folder(crate::mint::<crate::FolderIdMarker>()),
            name: "n".into(),
            owner_id: BIG,
            parent_folder_id: None,
            created_at: "t".into(),
            updated_at: "t".into(),
            deleted_at: None,
        };
        let j = serde_json::to_value(&f).unwrap();
        assert!(
            j["owner_id"].is_string(),
            "owner_id must be a JSON string: {}",
            j["owner_id"]
        );
        assert!(j["id"].is_string(), "id must be a JSON string: {}", j["id"]);
        let back: Folder = serde_json::from_value(j).unwrap();
        assert_eq!(back.owner_id, BIG);
    }

    #[test]
    fn acl_ids_are_strings_and_survive_big() {
        let a = Acl {
            resource_id: BIG,
            accessor_id: crate::RawId::from_u128(BIG.as_u128() + 1).expect("valid UUIDv8 fixture"),
            acl_flags: 7,
            created_at: "t".into(),
            deleted_at: None,
        };
        let j = serde_json::to_value(&a).unwrap();
        assert!(j["resource_id"].is_string());
        assert!(j["accessor_id"].is_string());
        let back: Acl = serde_json::from_value(j).unwrap();
        assert_eq!(
            (back.resource_id, back.accessor_id),
            (
                BIG,
                crate::RawId::from_u128(BIG.as_u128() + 1).expect("valid UUIDv8 fixture")
            )
        );
    }

    #[test]
    fn location_ids_are_strings_and_survive_big() {
        let l = Location {
            resource_id: BIG,
            folder_id: crate::RawId::from_u128(BIG.as_u128() + 2).expect("valid UUIDv8 fixture"),
            created_at: "t".into(),
            deleted_at: None,
        };
        let j = serde_json::to_value(&l).unwrap();
        assert!(j["resource_id"].is_string());
        assert!(j["folder_id"].is_string());
        let back: Location = serde_json::from_value(j).unwrap();
        assert_eq!(
            (back.resource_id, back.folder_id),
            (
                BIG,
                crate::RawId::from_u128(BIG.as_u128() + 2).expect("valid UUIDv8 fixture")
            )
        );
    }
}
