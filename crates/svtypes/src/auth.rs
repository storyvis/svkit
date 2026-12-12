//! Auth API contract types — shared between FE (WASM) and BE (native).
//!
//! Mirrors the route directory the platform API.
//! Both sides import from here to prevent drift.

use serde::{Deserialize, Serialize};

use crate::{AccountId, SessionId, UserId};

// ---- Route constants ----
// Used by both FE and BE to avoid hardcoded URL strings.
pub mod routes {
    pub const LOCAL_INIT: &str = "/api/v1/auth/local";
    pub const LOCAL_CALLBACK: &str = "/api/v1/auth/local/callback";
    pub const GOOGLE_INIT: &str = "/api/v1/auth/google";
    pub const GOOGLE_CALLBACK: &str = "/api/v1/auth/google/callback";
    pub const MICROSOFT_INIT: &str = "/api/v1/auth/microsoft";
    pub const MICROSOFT_CALLBACK: &str = "/api/v1/auth/microsoft/callback";
    pub const PASSKEY_INIT: &str = "/api/v1/auth/passkey";
    pub const PASSKEY_CALLBACK: &str = "/api/v1/auth/passkey/callback";
    pub const ME: &str = "/api/v1/auth/me";
    pub const LOGOUT: &str = "/api/v1/auth/logout";
    /// GET: the caller's login sessions. DELETE `{SESSIONS}/{id}`: sign one out.
    pub const SESSIONS: &str = "/api/v1/auth/sessions";
    pub const HANDOFF_AUTHORIZE: &str = "/api/v1/auth/handoff/authorize";
    pub const HANDOFF_EXCHANGE: &str = "/api/v1/auth/handoff/exchange";
    /// GET: the credential's active account and the accounts it may act in.
    /// POST ([`super::SelectAccountRequest`]): change a login session's choice.
    pub const ACCOUNT: &str = "/api/v1/auth/account";
    pub const HEALTH: &str = "/api/v1/health";
    pub const PING: &str = "/api/v1/ping";
    pub const VERSION: &str = "/api/v1/version";
}

/// Authenticated user — returned in all auth responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuthUser {
    /// svid user id (serialized as UUID in JSON).
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: UserId,
    pub email: String,
    pub name: String,
    pub username: String,
    pub email_verified: bool,
}

/// Unified success response from local/passkey callbacks.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuthResponse {
    pub user: AuthUser,
}

/// Central login to an explicitly trusted frontend. Only S256 PKCE is supported.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionHandoffRequest {
    pub redirect_uri: String,
    pub state: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionHandoffExchange {
    pub redirect_uri: String,
    pub code: String,
    pub code_verifier: String,
}

/// Server-to-server response: the frontend edge sets a host-only HttpOnly cookie.
/// Never put this token in a URL or browser storage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionHandoffResponse {
    pub session_token: String,
    pub expires_in: i64,
}

/// GET /api/auth/me response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MeResponse {
    pub authenticated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<AuthUser>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Feature slugs the user holds (`superadmin`, `nodes`, `jobs`, …), for
    /// showing only what they may use. The server checks again on every call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    /// The subset of `features` held at write level (USER_WRITE). A
    /// superadmin writes everything without being listed here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
    /// Where API clients call this server directly; see `Health::api_url`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_url: Option<String>,
}

// ---- Account selection ----

/// An account the caller may act in (active, READ on the account folder).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccountSummary {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: AccountId,
    pub name: String,
    pub is_personal: bool,
    /// WRITE on the account folder (and, for an API key, a write-level key).
    pub can_write: bool,
    /// Administers the workspace's settings: its owner, or a member the
    /// owner named an administrator.
    #[serde(default)]
    pub can_admin: bool,
    /// Owns the workspace: in a team they own, a request for more access goes
    /// to the platform, not to the team.
    #[serde(default)]
    pub is_owner: bool,
}

/// GET /api/v1/auth/account response. A login session reports its stored
/// choice (or the sole eligible account); an account-bound API key reports
/// only its bound account; a platform key reports none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccountSelectionResponse {
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub selected: Option<AccountId>,
    pub accounts: Vec<AccountSummary>,
    /// Teams the user belongs to that cannot be used: their owner no longer
    /// holds `team_create`. Not in `accounts`, and cannot be selected.
    #[serde(default)]
    pub locked: Vec<AccountSummary>,
}

/// POST /api/v1/auth/account — request body. `null` clears the choice: a
/// superadmin's session returns to operator scope, and a user with exactly
/// one account still gets it automatically.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SelectAccountRequest {
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub account_id: Option<AccountId>,
}

/// GET /api/v1/auth/sessions — one of the caller's login sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LoginSession {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: SessionId,
    /// `true` if this is the session making the request.
    pub current: bool,
    /// How it signed in: `local` (email code), `google` or `passkey`.
    pub auth_provider: String,
    pub client_ip: Option<String>,
    pub forwarded_for: Option<String>,
    pub user_agent: Option<String>,
    pub origin: Option<String>,
    pub created_at: String,
    pub expires_at: String,
}

// ---- Local provider ----

/// POST /api/auth/local — request body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LocalInitRequest {
    pub email: String,
}

/// POST /api/auth/local — response body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LocalInitResponse {
    pub verification_token: String,
    pub email: String,
}

/// POST /api/auth/local/callback — request body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LocalCallbackRequest {
    pub email: String,
    pub verification_token: String,
    pub code: String,
}

// ---- Passkey provider ----

/// POST /api/auth/passkey — request body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PasskeyInitRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// POST /api/auth/passkey — response body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PasskeyInitResponse {
    pub challenge_token: String,
    pub options: PasskeyOptions,
}

/// WebAuthn options (subset used by the login flow).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PasskeyOptions {
    pub challenge: String,
    pub rp_id: String,
    pub timeout: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_credentials: Vec<AllowedCredential>,
}

/// A credential allowed for authentication.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AllowedCredential {
    pub id: String,
    #[serde(rename = "type")]
    pub cred_type: String,
}

/// POST /api/auth/passkey/callback — request body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PasskeyCallbackRequest {
    pub challenge_token: String,
    pub credential_id: String,
    pub authenticator_data: String,
    pub client_data_json: String,
    pub signature: String,
}

/// Session cookie name constant.
pub const SESSION_COOKIE_NAME: &str = "sv_session";

/// A superadmin's session acts in its selected account like any member. This
/// header (any value) asks for platform scope instead: every account's
/// resources, as the admin console and the CLI's admin commands use. Refused
/// for anyone else; ignored beside `X-Account-Id`.
pub const PLATFORM_SCOPE_HEADER: &str = "x-platform-scope";
/// Access-token (JWT) lifetime in seconds (1 day). Drives the JWT `exp`, the
/// session row's expiry, and the cookie Max-Age in v1 (no refresh yet, so all
/// three align — the cookie must not outlive the token it carries).
pub const ACCESS_TOKEN_MAX_AGE_SECS: i64 = 24 * 60 * 60;
/// Maximum concurrent active login sessions per user. Enforced at login by
/// evicting the oldest active session(s) (see `auth_create_session`).
pub const MAX_SESSIONS_PER_USER: i64 = 3;

/// Whether a post-login `redirect` target is a path on this origin. Shared by
/// the login frontend and the OAuth callback so both apply the same rule.
///
/// Browsers (WHATWG URL parsing) strip tab/newline anywhere and leading
/// control/space characters, and read `\` as `/` in special schemes, so
/// `/\evil.com` or `/<TAB>/evil.com` become the protocol-relative
/// `//evil.com`. Only a single leading `/` followed by no backslash, control
/// or whitespace character is accepted.
pub fn is_same_origin_path(path: &str) -> bool {
    let mut chars = path.chars();
    chars.next() == Some('/')
        && chars.next() != Some('/')
        && !path
            .chars()
            .any(|c| c == '\\' || c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod redirect_tests {
    use super::is_same_origin_path;

    #[test]
    fn accepts_plain_paths() {
        for ok in [
            "/",
            "/infra",
            "/infra/deployments?tab=logs#x",
            "/a/%2F%2Fb",
            "/%5Cevil.com",
        ] {
            assert!(is_same_origin_path(ok), "{ok}");
        }
    }

    #[test]
    fn rejects_paths_a_browser_reads_as_another_origin() {
        for bad in [
            "",
            "evil.com",
            "https://evil.com",
            "//evil.com",
            "/\\evil.com",
            "\\/evil.com",
            "/\t/evil.com",
            "/\n/evil.com",
            "/\r/evil.com",
            " //evil.com",
            "/ /evil.com",
            "/x\u{0}y",
            "/\u{a0}/evil.com",
            "javascript:alert(1)",
        ] {
            assert!(!is_same_origin_path(bad), "{bad:?}");
        }
    }
}
