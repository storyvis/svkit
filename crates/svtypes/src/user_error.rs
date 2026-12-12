//! What a person is told when something fails.
//!
//! One message table shared by svapi and every frontend, so a failure reads
//! the same in the chat, on a canvas frame, in a toast and in an API response.
//!
//! Raw error text (provider responses, transport errors, router replies) is
//! for backend logs and the admin console only. It names provider URLs,
//! project ids and internal addresses, and for providers that take their key
//! in the query string, `reqwest`'s error Display prints the key itself.
//! [`classify`] maps raw text to an [`ErrorKind`]; [`ErrorKind::message`] is
//! the only failure text a user should ever see.

/// The kinds of failure a user can tell apart and act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// The AI service can't take requests at all: credentials, billing or
    /// configuration on our side. Retrying soon won't help.
    Unavailable,
    /// Rate limited or out of capacity; the same request should work shortly.
    Busy,
    /// A passing failure (5xx, dropped connection, restart); retry now.
    Temporary,
    /// Nothing came back in time.
    Timeout,
    /// The requested model is retired, unknown or not enabled.
    ModelUnavailable,
    /// The provider's safety filters refused the request.
    Blocked,
    /// The provider refused the request itself (too long, unsupported input).
    Rejected,
    /// The call finished but produced nothing usable.
    NoOutput,
    /// Stopped before it finished.
    Cancelled,
    /// The browser couldn't reach the server.
    Offline,
    /// The session expired.
    SignedOut,
    /// Anything else.
    Unknown,
}

const ALL: [ErrorKind; 12] = [
    ErrorKind::Unavailable,
    ErrorKind::Busy,
    ErrorKind::Temporary,
    ErrorKind::Timeout,
    ErrorKind::ModelUnavailable,
    ErrorKind::Blocked,
    ErrorKind::Rejected,
    ErrorKind::NoOutput,
    ErrorKind::Cancelled,
    ErrorKind::Offline,
    ErrorKind::SignedOut,
    ErrorKind::Unknown,
];

impl ErrorKind {
    /// The sentence shown to the user: what happened and what to do next.
    pub const fn message(self) -> &'static str {
        match self {
            ErrorKind::Unavailable => {
                "The AI service isn't available right now. This is a problem on our side, \
                 not with your work. Please try again later."
            }
            ErrorKind::Busy => {
                "The AI service is busy right now. Please wait a moment and try again."
            }
            ErrorKind::Temporary => {
                "The AI service ran into a temporary problem. Please try again."
            }
            ErrorKind::Timeout => "The AI took too long to respond. Please try again.",
            ErrorKind::ModelUnavailable => {
                "This AI model isn't available right now. Try a different model, or try again later."
            }
            ErrorKind::Blocked => {
                "The AI declined this request because of its content guidelines. Try rewording it."
            }
            ErrorKind::Rejected => {
                "The AI couldn't process this request. Try a shorter prompt or different inputs."
            }
            ErrorKind::NoOutput => "The AI didn't return a usable result. Please try again.",
            ErrorKind::Cancelled => "This was cancelled before it finished. Please try again.",
            ErrorKind::Offline => {
                "Can't reach the server. Check your internet connection and try again."
            }
            ErrorKind::SignedOut => "Your session has expired. Please sign in again.",
            ErrorKind::Unknown => {
                "Something went wrong. Please try again, and contact support if it keeps happening."
            }
        }
    }

    /// Whether pressing Retry straight away can reasonably succeed.
    pub fn retryable(self) -> bool {
        !matches!(
            self,
            ErrorKind::Unavailable
                | ErrorKind::ModelUnavailable
                | ErrorKind::Blocked
                | ErrorKind::Rejected
                | ErrorKind::SignedOut
        )
    }
}

/// The user-facing sentence for a raw error. Shorthand for
/// `classify(raw).message()`.
pub fn public_message(raw: &str) -> &'static str {
    classify(raw).message()
}

/// Sort raw error text into an [`ErrorKind`].
///
/// Reads the shapes our stack produces: kalpa's `KalpaError` Display
/// (`Provider error (404): …`, `Rate limited: …`, `HTTP error: …`), svapi's
/// router client (`router answered 404 Not Found: …`), provider JSON bodies
/// (`PERMISSION_DENIED`, `RESOURCE_EXHAUSTED`) and browser fetch failures.
/// Order matters: the first matching rule wins, most specific first.
///
/// Text that already went through this module (an API that sent a
/// [`public_message`]) maps back to its own kind, so classifying twice is
/// harmless.
pub fn classify(raw: &str) -> ErrorKind {
    if let Some(kind) = ALL.into_iter().find(|k| raw.contains(k.message())) {
        return kind;
    }
    let t = raw.to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| t.contains(n));

    // Actionable by the user, and a safety refusal can come back as any
    // status, so it is checked first.
    if has(&[
        "safety",
        "content policy",
        "content_policy",
        "prohibited",
        "moderation",
        "responsible ai",
        "blocked by",
    ]) {
        return ErrorKind::Blocked;
    }
    // Errors stored while the router was a separate process svapi called
    // over HTTP (before the svapi unification). Kept so generations from
    // that era still classify; nothing produces these messages any more.
    if let Some(rest) = t.split("router answered ").nth(1) {
        return match rest.get(..3).and_then(|s| s.parse::<u16>().ok()) {
            Some(429) => ErrorKind::Busy,
            Some(504) => ErrorKind::Timeout,
            Some(500..=599) => ErrorKind::Temporary,
            _ => ErrorKind::Unavailable,
        };
    }
    if has(&[
        "no router reachable",
        "router call failed",
        "malformed router response",
    ]) {
        return ErrorKind::Unavailable;
    }
    // Credentials, billing and configuration. Before the rate-limit rule:
    // OpenAI's "exceeded your current quota … billing details" is billing.
    // Vertex has reported a 401 wrapped in a 500 (`status: 401` inside a
    // `Provider error (500)`), so this also runs before the 5xx rule.
    if has(&[
        "billing",
        "dunning",
        "denied access",
        "api key",
        "api_key",
        "credential",
        "unauthenticated",
        "unauthorized",
        "permission_denied",
        "permission denied",
        "authentication error",
        "configuration error",
        "status: 401",
        "status: 403",
        "(401)",
        "(403)",
    ]) {
        return ErrorKind::Unavailable;
    }
    if has(&[
        "rate limit",
        "too many requests",
        "resource_exhausted",
        "quota",
        "overloaded",
        "(429)",
    ]) {
        return ErrorKind::Busy;
    }
    if has(&[
        "no longer available",
        "model not found",
        "unknown model",
        "not found for api version",
        "not enabled",
        "(404)",
    ]) {
        return ErrorKind::ModelUnavailable;
    }
    if has(&[
        "timed out",
        "timeout",
        "deadline exceeded",
        "deadline_exceeded",
        "(408)",
        "(504)",
    ]) {
        return ErrorKind::Timeout;
    }
    if has(&[
        "invalid_argument",
        "invalid argument",
        "too large",
        "too long",
        "exceeds the maximum",
        "(400)",
        "(413)",
        "(422)",
    ]) {
        return ErrorKind::Rejected;
    }
    if has(&["cancelled", "canceled"]) {
        return ErrorKind::Cancelled;
    }
    if has(&["no output", "empty response", "invalid model output"]) {
        return ErrorKind::NoOutput;
    }
    // Browser fetch rejections: Chrome, Firefox, Safari.
    if has(&[
        "failed to fetch",
        "networkerror",
        "load failed",
        "err_internet_disconnected",
    ]) {
        return ErrorKind::Offline;
    }
    if has(&[
        "error sending request",
        "http error",
        "connection",
        "unavailable",
        "internal error",
        "worker task aborted",
        "semaphore closed",
        "store failed",
        "(500)",
        "(502)",
        "(503)",
    ]) {
        return ErrorKind::Temporary;
    }
    ErrorKind::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real errors, copied from beta and local runs on 2026-09-25.

    #[test]
    fn vertex_401_wrapped_in_a_500_is_our_problem() {
        let raw = r#"step `extract_characters` failed: backend error: chat job 1vQyzoBiQTZ failed: Provider error (500): Vertex AI error: Unexpected Response: Response { url: "https://aiplatform.googleapis.com/v1/projects//locations/global/publishers/google/models/gemini-2.5-flash:generateContent", status: 401, headers: {"www-authenticate": "Bearer realm=\"https://accounts.google.com/\"", "vary": "X-Origin"} }"#;
        assert_eq!(classify(raw), ErrorKind::Unavailable);
    }

    #[test]
    fn router_refusing_svapi_is_our_problem() {
        let raw = r#"chat job 1vR3HtKirTR failed: router answered 404 Not Found: {"error":{"message":"Not Found","code":404}}"#;
        assert_eq!(classify(raw), ErrorKind::Unavailable);
        assert_eq!(
            classify("router answered 429 Too Many Requests: slow down"),
            ErrorKind::Busy
        );
        assert_eq!(
            classify("router answered 503 Service Unavailable: "),
            ErrorKind::Temporary
        );
        assert_eq!(
            classify("no router reachable (http://127.0.0.1:8080: refused)"),
            ErrorKind::Unavailable
        );
    }

    #[test]
    fn billing_and_blocked_projects_are_our_problem() {
        let dunning = r#"Provider error (403): {"error": {"code": 403, "message": "Lightning dunning decision is deny for project: projects/1094585514386", "status": "PERMISSION_DENIED"}}"#;
        assert_eq!(classify(dunning), ErrorKind::Unavailable);
        let denied = r#"Provider error (403): {"error": {"code": 403, "message": "Your project has been denied access. Please contact support.", "status": "PERMISSION_DENIED"}}"#;
        assert_eq!(classify(denied), ErrorKind::Unavailable);
        let quota = "Rate limited: You exceeded your current quota, please check your plan and billing details.";
        assert_eq!(classify(quota), ErrorKind::Unavailable);
    }

    #[test]
    fn retired_model_says_so() {
        let raw = r#"Provider error (404): {"error": {"code": 404, "message": "This model models/gemini-2.5-flash is no longer available to new users.", "status": "NOT_FOUND"}}"#;
        assert_eq!(classify(raw), ErrorKind::ModelUnavailable);
    }

    #[test]
    fn transient_failures_are_retryable() {
        let busy = r#"Rate limited: {"error": {"code": 429, "status": "RESOURCE_EXHAUSTED"}}"#;
        assert_eq!(classify(busy), ErrorKind::Busy);
        let timeout = "HTTP error: error sending request for url (https://generativelanguage.googleapis.com/v1beta/models/x:generateContent): operation timed out";
        assert_eq!(classify(timeout), ErrorKind::Timeout);
        let connect = "HTTP error: error sending request for url (http://192.0.2.1:20000/v1/chat): client error (Connect)";
        assert_eq!(classify(connect), ErrorKind::Temporary);
        assert_eq!(
            classify("worker task aborted (panic or shutdown)"),
            ErrorKind::Temporary
        );
        for kind in [ErrorKind::Busy, ErrorKind::Timeout, ErrorKind::Temporary] {
            assert!(kind.retryable(), "{kind:?}");
        }
        assert!(!ErrorKind::Unavailable.retryable());
    }

    #[test]
    fn safety_refusals_ask_for_a_rewrite() {
        assert_eq!(classify("content policy: violence"), ErrorKind::Blocked);
        assert_eq!(
            classify(r#"Provider error (400): {"finishReason": "SAFETY"}"#),
            ErrorKind::Blocked
        );
    }

    #[test]
    fn browser_failures() {
        assert_eq!(
            classify("JsValue(TypeError: Failed to fetch)"),
            ErrorKind::Offline
        );
        assert_eq!(
            classify("NetworkError when attempting to fetch resource."),
            ErrorKind::Offline
        );
        assert_eq!(classify("request timed out after 120s"), ErrorKind::Timeout);
    }

    #[test]
    fn classifying_a_public_message_is_idempotent() {
        for kind in ALL {
            assert_eq!(classify(kind.message()), kind, "{kind:?}");
            // Still found when something wrapped it, e.g. "chat job X failed: …".
            let wrapped = format!("chat job 1vQ failed: {}", kind.message());
            assert_eq!(classify(&wrapped), kind, "{kind:?}");
        }
    }

    #[test]
    fn nothing_recognisable_is_unknown() {
        assert_eq!(classify("unknown error"), ErrorKind::Unknown);
        assert_eq!(classify(""), ErrorKind::Unknown);
    }

    #[test]
    fn messages_never_echo_the_raw_text() {
        let raw = "HTTP error: error sending request for url (https://x.test/v1?key=SECRET)";
        assert!(!public_message(raw).contains("SECRET"));
    }
}
