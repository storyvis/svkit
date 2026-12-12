//! Teams as their owners and members see them: members, invitations and
//! the requests that change them (`/api/v1/tenancy/accounts/*`,
//! `/api/v1/auth/invites`).
//!
//! Ids serialize as UUID strings. Timestamps are RFC 3339 strings.

use serde::{Deserialize, Serialize};

use crate::{AccountId, TeamInviteId, UserId};

/// An account (personal or team) with its counts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AdminAccountRow {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: AccountId,
    pub name: String,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub owner_user_id: UserId,
    #[serde(default)]
    pub owner_email: Option<String>,
    pub plan: String,
    /// `active` | `suspended` | `closed`.
    pub status: String,
    pub is_personal: bool,
    /// Direct grants (users and groups) on the account folder.
    pub member_count: i64,
    pub controller_count: i64,
    pub queued: i64,
    pub running: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// An effective account member (owner, direct grant or group grant).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccountMember {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub user_id: UserId,
    pub email: String,
    pub name: String,
    /// Resolved USER_* AclFlags on the account folder.
    pub acl_flags: i64,
    pub can_read: bool,
    pub can_write: bool,
    pub is_owner: bool,
    /// `owner` | `direct` | `group`.
    pub via: String,
    #[serde(default)]
    pub granted_at: Option<String>,
    /// Named a workspace administrator by the owner or another one: may change the
    /// workspace's settings, not its members.
    #[serde(default)]
    pub is_admin: bool,
}

/// Direct and inherited permissions are separate: editing a direct grant does
/// not revoke access granted through a group.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamMember {
    #[serde(flatten)]
    pub member: AccountMember,
    pub direct_can_write: Option<bool>,
    pub group_can_read: bool,
    pub group_can_write: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamAccountDetail {
    pub account: AdminAccountRow,
    pub settings: ExecutionSettings,
    pub members: Vec<TeamMember>,
    pub deployment_count: i64,
    pub api_key_count: i64,
}

/// An open invitation to a team, as its owner sees it
/// (`GET /api/v1/tenancy/accounts/{id}/invites`). An expired one stays
/// listed until it is sent again or cancelled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamInvite {
    pub id: TeamInviteId,
    /// Lowercased.
    pub email: String,
    pub can_write: bool,
    pub invited_by: UserId,
    pub invited_by_name: String,
    pub created_at: String,
    pub expires_at: String,
    pub expired: bool,
}

/// An invitation to the signed-in person (`GET /api/v1/auth/invites`): open,
/// unexpired, to their verified email.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MyInvite {
    pub id: TeamInviteId,
    pub account_id: AccountId,
    pub account_name: String,
    pub can_write: bool,
    pub invited_by_name: String,
    pub created_at: String,
    pub expires_at: String,
}

/// `POST /api/v1/auth/invites/{id}/accept|decline`: the team it was for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InviteDecision {
    pub account_id: AccountId,
    pub account_name: String,
    pub accepted: bool,
}

/// Effective execution limits: the account's override, else the global row.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ExecutionSettings {
    /// `None` for the global settings.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    #[serde(default)]
    pub account_id: Option<AccountId>,
    /// Outstanding (created/queued/running) Studio jobs per account scope.
    pub queue_limit: i32,
    /// Concurrently leased jobs per account scope across all workers.
    pub account_concurrency: i32,
    /// Whether an account override is in effect.
    pub overridden: bool,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    #[serde(default)]
    pub updated_by: Option<UserId>,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// The account's plan (`None` for the global settings).
    #[serde(default)]
    pub plan: Option<String>,
    /// Where `queue_limit` comes from: `override` | `plan` | `global`.
    #[serde(default = "global_source")]
    pub queue_limit_source: String,
    /// Where `account_concurrency` comes from: `override` | `plan` | `global`.
    #[serde(default = "global_source")]
    pub account_concurrency_source: String,
}

fn global_source() -> String {
    "global".into()
}

/// POST /api/v1/tenancy/accounts — a team the caller owns, on plan `free`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateTeamRequest {
    pub name: String,
}

/// POST /api/v1/tenancy/accounts/{id}/invites — READ, plus WRITE when `write`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateInviteRequest {
    pub email: String,
    pub write: bool,
}

/// PUT /accounts/{id}/members/{user_id} — READ, plus WRITE when `write`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetMemberRequest {
    pub write: bool,
    /// Make the member a workspace administrator (needs `write`), or take
    /// it back. Absent: unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin: Option<bool>,
}
