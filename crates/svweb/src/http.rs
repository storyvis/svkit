//! Unified HTTP fetch client for all Leptos WASM SPAs.
//!
//! - [`ApiError`] is available on **all targets** (native tests can use it).
//! - Fetch functions (`get_json`, `post_json`, etc.) are **wasm32-only**.
//!
//! Wraps `web_sys::fetch` with typed helpers. Same-origin cookies flow
//! automatically. Uses `serde_json` text-based deserialization for debuggability.
//!
//! # Usage
//!
//! ```rust,ignore
//! use svweb::http::{get_json, post_json, ApiError};
//!
//! let resp: MyType = get_json("/api/v1/something").await?;
//! post_json::<Req, Res>("/api/v1/create", &body).await?;
//! ```

// ── Error type (all targets) ────────────────────────────────────────────────

/// Unified API error — carries HTTP status + message.
/// `status == 0` means a network/parse failure (fetch rejected, body unreadable, etc.).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
    /// Our error body's `error_code` (`svtypes::ApiErrorBody`), when the
    /// answer was ours.
    pub code: Option<String>,
    /// The response's `x-request-id`: svapi echoes it on every answer and
    /// logs it with the request, so a failure someone reports can be found.
    pub request_id: Option<String>,
    /// The response's `cf-ray`: Cloudflare's id for the request, the only
    /// one when Cloudflare answered itself (an origin out of reach).
    pub ray_id: Option<String>,
    /// The router's generation id for the failed request
    /// (`error.metadata.generation_id`, else the `x-generation-id` header).
    pub generation_id: Option<String>,
}

impl ApiError {
    /// Create a non-HTTP error (network failure, parse error, etc.).
    pub fn net(msg: impl Into<String>) -> Self {
        Self {
            status: 0,
            message: msg.into(),
            ..Self::default()
        }
    }

    /// An answer whose body could not be read as the expected type. It did
    /// arrive, so it is told apart from a network failure by its code.
    pub fn unreadable(e: impl std::fmt::Display) -> Self {
        Self {
            code: Some(UNREADABLE.to_string()),
            ..Self::net(format!("parse: {e}"))
        }
    }

    /// An HTTP error with no code: a status and its message.
    pub fn http(status: u16, msg: impl Into<String>) -> Self {
        Self {
            status,
            message: msg.into(),
            ..Self::default()
        }
    }

    /// Whether the request may have reached the server without its answer
    /// reaching us: a network failure or our own timeout. Not a body that
    /// failed to parse (`parse:`) or a request never sent (`serialize:`):
    /// those are settled.
    pub fn is_unanswered(&self) -> bool {
        self.status == 0
            && !self.message.starts_with("parse:")
            && !self.message.starts_with("serialize:")
    }

    /// Whether the server returned 401 Unauthorized.
    pub fn is_unauthorized(&self) -> bool {
        self.status == 401
    }

    /// Whether the server returned 403 Forbidden.
    pub fn is_forbidden(&self) -> bool {
        self.status == 403
    }

    /// Whether the server returned 404 Not Found.
    pub fn is_not_found(&self) -> bool {
        self.status == 404
    }

    /// What to tell a person about this error.
    ///
    /// A 4xx body's `message` is written for people (`svtypes::ApiErrorBody`)
    /// and says what was wrong with the request, so it is kept. Everything else
    /// (5xx bodies, network and parse failures) can carry internals and
    /// becomes a plain sentence. Busy, timeout and unavailable get wording of
    /// their own: `svtypes::user_error`'s speak of the AI service, and this
    /// is any request to our API. 520–530 are Cloudflare's own codes for an
    /// origin it could not get an answer from.
    pub fn user_message(&self) -> String {
        use svtypes::user_error::{ErrorKind, classify};
        if self.code.as_deref() == Some(UNREADABLE) {
            return UNREADABLE_ANSWER.to_string();
        }
        // The gateway says the model, not the server, is the problem.
        if matches!(
            self.code.as_deref(),
            Some("provider_unavailable" | "model_unavailable")
        ) {
            return ErrorKind::ModelUnavailable.message().to_string();
        }
        let text = match (self.status, classify(&self.message)) {
            (0, ErrorKind::Offline) => ErrorKind::Offline.message(),
            (0, ErrorKind::Timeout) | (408 | 504 | 524, _) => SERVER_TIMEOUT,
            (502 | 503 | 520..=523 | 525..=527 | 530, _) => SERVER_UNAVAILABLE,
            (401, _) => ErrorKind::SignedOut.message(),
            (429, _) => SERVER_BUSY,
            (500..=599, _) => {
                "The server could not complete this request. Retry once; if it keeps failing, contact your administrator."
            }
            (403, _) if self.message.is_empty() || self.message.starts_with("HTTP ") => {
                "You do not have permission for this action. Ask your account owner or platform administrator for access."
            }
            (404, _) if self.message.is_empty() || self.message.starts_with("HTTP ") => {
                "This resource is unavailable. It may have been removed, or you may no longer have access. Return to the list and refresh."
            }
            (400..=499, _) if !self.message.is_empty() && !self.message.starts_with("HTTP ") => {
                return self.message.clone();
            }
            _ => ErrorKind::Unknown.message(),
        };
        text.to_string()
    }
}

/// [`ApiError::code`] of an answer that could not be read.
pub const UNREADABLE: &str = "UNREADABLE_RESPONSE";
/// [`ApiError::user_message`] for an answer that could not be read.
pub const UNREADABLE_ANSWER: &str = "The server answered, but this page could not read the answer. Reload the page; if it keeps happening, report it with the details below.";
/// [`ApiError::user_message`] for a request that ran out of time.
pub const SERVER_TIMEOUT: &str = "The server took too long to respond. Please try again.";
/// [`ApiError::user_message`] for a rate-limited request.
pub const SERVER_BUSY: &str = "Too many requests right now. Please wait a moment and try again.";
/// [`ApiError::user_message`] for a server that is down or out of reach.
pub const SERVER_UNAVAILABLE: &str =
    "The server isn't available right now. Please try again in a moment.";

/// What an error response's body says, for [`ApiError::message`].
///
/// The backend returns [`svtypes::ApiErrorBody`] (`{"error_code",
/// "message", "detail"?}`): its message, plus the detail hint when present,
/// instead of raw JSON. Markup never comes from our API: it is an error page
/// from something in between, such as Cloudflare's "502 Bad gateway" or a
/// bucket's XML error, and is dropped. Other bodies are kept as they came;
/// a dropped or empty one leaves `HTTP {status}`.
#[cfg(any(target_arch = "wasm32", test))]
fn message_from_body(status: u16, body: &str) -> String {
    let msg = match serde_json::from_str::<svtypes::ApiErrorBody>(body) {
        Ok(e) => match e.detail {
            Some(detail) => format!("{} — {detail}", e.message),
            None => e.message,
        },
        Err(_) if body.trim_start().starts_with('<') => String::new(),
        Err(_) => body.to_string(),
    };
    if msg.is_empty() {
        format!("HTTP {status}")
    } else {
        msg
    }
}

/// The [`ApiError`] for an error response: [`error_from_body`] plus the ids
/// to quote when reporting it.
#[cfg(any(target_arch = "wasm32", test))]
fn error_from_response(
    status: u16,
    body: &str,
    generation_id: Option<String>,
    request_id: Option<String>,
    ray_id: Option<String>,
) -> ApiError {
    ApiError {
        request_id,
        ray_id,
        ..error_from_body(status, body, generation_id)
    }
}

/// Whether an answer came from our API, for [`on_reach`]: anything but a
/// gateway status, or a gateway status with our error body (`code`). The
/// edge (Cloudflare) answers 502, 503 or 504, or its own 520–527 or 530,
/// when it can't get an answer from us; our API answers 503 only with its
/// error body.
#[cfg(any(target_arch = "wasm32", test))]
fn from_our_api(status: u16, code: Option<&str>) -> bool {
    !matches!(status, 502..=504 | 520..=527 | 530) || code.is_some()
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.status == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "HTTP {}: {}", self.status, self.message)
        }
    }
}

impl std::error::Error for ApiError {}

/// The message of an OpenAI-shaped error body (`{"error": {"message"}}`),
/// which the router API (`/api/v1/chat/completions`, `/models`, `/videos`, …)
/// answers with instead of [`svtypes::ApiErrorBody`].
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn openai_error_message(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    v.get("error")?
        .get("message")?
        .as_str()
        .filter(|m| !m.is_empty())
        .map(str::to_string)
}

/// The [`ApiError`] for a non-2xx response: its `status`, body and
/// `x-generation-id` header. An [`svtypes::ApiErrorBody`] gives its message
/// (plus the detail hint) and `error_code`; the router's OpenAI body
/// (`{"error": {"code", "message", "metadata": {"reason", "generation_id"}}}`)
/// its message, `metadata.reason` (or a string `code`) and generation id;
/// any other body is the message as is, unless it is markup
/// ([`message_from_body`]).
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn error_from_body(
    status: u16,
    body: &str,
    generation_header: Option<String>,
) -> ApiError {
    let (message, code, generation_id) = match serde_json::from_str::<svtypes::ApiErrorBody>(body) {
        Ok(e) => {
            let message = match e.detail {
                Some(detail) => format!("{} — {detail}", e.message),
                None => e.message,
            };
            (message, Some(e.error_code), None)
        }
        Err(_) => {
            let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let text = |p: &str| {
                v.pointer(p)
                    .and_then(serde_json::Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            let code = text("/error/metadata/reason").or_else(|| text("/error/code"));
            let generation_id = text("/error/metadata/generation_id");
            // `{"error": "<sentence>", …}`: the placement check's 409 (its
            // `placements` alongside), whose sentence is the message.
            let message = openai_error_message(body)
                .or_else(|| text("/error"))
                .unwrap_or_else(|| message_from_body(status, body));
            (message, code, generation_id)
        }
    };
    ApiError {
        status,
        message: if message.is_empty() {
            format!("HTTP {status}")
        } else {
            message
        },
        code: code.filter(|c| !c.is_empty()),
        generation_id: generation_id.or(generation_header),
        ..ApiError::default()
    }
}

// ── Fetch functions (wasm32-only) ───────────────────────────────────────────

#[cfg(target_arch = "wasm32")]
mod fetch_impl {
    use super::ApiError;
    use serde::Serialize;
    use serde::de::DeserializeOwned;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{AbortController, AbortSignal, Request, RequestInit, Response};

    /// A caller-owned signal spans fetch and stream consumption. Used by the
    /// shared Rust audio transport for explicit cancellation and time limits.
    pub async fn audio_response(
        url: &str,
        body: JsValue,
        content_type: Option<&str>,
        folder: &str,
        signal: &AbortSignal,
    ) -> Result<Response, ApiError> {
        if !url.starts_with("/api/v1/audio/") {
            return Err(ApiError::net("Invalid same-origin audio endpoint."));
        }
        let init = RequestInit::new();
        init.set_method("POST");
        init.set_body(&body);
        init.set_credentials(web_sys::RequestCredentials::SameOrigin);
        init.set_redirect(web_sys::RequestRedirect::Error);
        init.set_signal(Some(signal));
        let request = Request::new_with_str_and_init(url, &init).map_err(js_err)?;
        if let Some(kind) = content_type {
            request
                .headers()
                .set("Content-Type", kind)
                .map_err(js_err)?;
        }
        if !folder.is_empty() {
            request
                .headers()
                .set("X-SV-Folder-Id", folder)
                .map_err(js_err)?;
        }
        request
            .headers()
            .set("X-OpenRouter-Title", "SVStudio Router")
            .map_err(js_err)?;
        until_shown().await;
        JsFuture::from(
            web_sys::window()
                .ok_or_else(|| ApiError::net("No browser window."))?
                .fetch_with_request(&request),
        )
        .await
        .map_err(js_err)?
        .dyn_into::<Response>()
        .map_err(js_err)
    }

    /// The [`ApiError`] for a non-ok [`audio_response`] whose (bounded) body
    /// the caller read: a 401 signs out and request/ray ids are kept, as
    /// for every other request.
    pub fn audio_error(resp: &Response, body: &str) -> ApiError {
        let status = resp.status();
        if status == 401 {
            crate::auth::redirect_to_login();
        }
        let header = |name: &str| {
            resp.headers()
                .get(name)
                .ok()
                .flatten()
                .filter(|v| !v.is_empty())
        };
        super::error_from_response(
            status,
            body,
            header("x-generation-id"),
            header("x-request-id"),
            header("cf-ray"),
        )
    }

    /// A chat completion on the login session whose body the caller streams
    /// (the platform's chat client); `signal` stops it.
    pub async fn chat_response(body: String, signal: &AbortSignal) -> Result<Response, ApiError> {
        let init = RequestInit::new();
        init.set_method("POST");
        init.set_body(&JsValue::from_str(&body));
        init.set_credentials(web_sys::RequestCredentials::SameOrigin);
        init.set_redirect(web_sys::RequestRedirect::Error);
        init.set_signal(Some(signal));
        let request =
            Request::new_with_str_and_init("/api/v1/chat/completions", &init).map_err(js_err)?;
        request
            .headers()
            .set("Content-Type", "application/json")
            .map_err(js_err)?;
        request
            .headers()
            .set("X-OpenRouter-Title", "Inferos Playground")
            .map_err(js_err)?;
        until_shown().await;
        JsFuture::from(
            web_sys::window()
                .ok_or_else(|| ApiError::net("No browser window."))?
                .fetch_with_request(&request),
        )
        .await
        .map_err(js_err)?
        .dyn_into::<Response>()
        .map_err(js_err)
    }

    /// The [`ApiError`] for any non-ok streamed answer whose (bounded) body
    /// the caller read, as [`audio_error`].
    pub fn stream_error(resp: &Response, body: &str) -> ApiError {
        audio_error(resp, body)
    }

    /// How long a single JSON request may take before it is aborted.
    ///
    /// Matches `svflow::PollConfig`'s budget (120 × 1000 ms), so one request
    /// can never outlive the loop polling it.
    const REQUEST_TIMEOUT_MS: i32 = 120_000;

    /// Budget for the raw-binary helpers (Drive uploads, file downloads), which
    /// move payloads far larger than a JSON body.
    const BINARY_TIMEOUT_MS: i32 = 600_000;

    /// Budget for [`post_json_with_headers`]: a router media request (an image
    /// on `/chat/completions`, a video create) answers only once the
    /// generation is done, and a slow image model outlives
    /// [`REQUEST_TIMEOUT_MS`].
    const MEDIA_TIMEOUT_MS: i32 = BINARY_TIMEOUT_MS;

    fn js_err(e: JsValue) -> ApiError {
        ApiError::net(format!("{e:?}"))
    }

    /// Told whether each request to our API reached it ([`on_reach`]).
    type ReachListener = Rc<dyn Fn(bool)>;

    thread_local! {
        static ON_REACH: RefCell<Option<ReachListener>> = RefCell::new(None);
        /// Every call to our API asks for platform scope (the admin console).
        static PLATFORM_SCOPE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// A page the browser loads ahead (a console the pointer rests on, see
    /// infra-ui's `page_change`) makes no change before it is shown: a write
    /// waits until then, and is never sent if the page is not shown.
    async fn until_shown() {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let ahead = js_sys::Reflect::get(&document, &JsValue::from_str("prerendering"))
            .ok()
            .and_then(|v| v.as_bool());
        if ahead != Some(true) {
            return;
        }
        let shown = js_sys::Promise::new(&mut |resolve, _| {
            let _ = document.add_event_listener_with_callback("prerenderingchange", &resolve);
        });
        let _ = JsFuture::from(shown).await;
    }

    /// Tell `f`, after each request to our API, whether it reached it: `true`
    /// for any answer of ours, `false` for a request that failed in the
    /// network or that the edge answered in our place
    /// ([`super::from_our_api`]). Only same-origin requests count (an upload
    /// to a bucket is not our API), and our own timeout tells nothing. One
    /// listener per app: a later call replaces it.
    /// The admin console: a superadmin's calls act on every account rather
    /// than the session's selected one (`X-Platform-Scope`).
    pub fn set_platform_scope(on: bool) {
        PLATFORM_SCOPE.with(|p| p.set(on));
    }

    /// Whether this console's calls ask for platform scope ([`set_platform_scope`]).
    pub fn platform_scope() -> bool {
        PLATFORM_SCOPE.with(|p| p.get())
    }

    pub fn on_reach(f: impl Fn(bool) + 'static) {
        ON_REACH.with(|r| *r.borrow_mut() = Some(Rc::new(f)));
    }

    fn report_reach(guard: &AbortGuard, reached: bool) {
        if !guard.ours {
            return;
        }
        // Cloned out first: the listener may start a request of its own.
        let listener = ON_REACH.with(|r| r.borrow().clone());
        if let Some(f) = listener {
            f(reached);
        }
    }

    /// Aborts on timeout or when the calling future is cancelled. The guard
    /// stays alive across the body read, so normal completion only aborts
    /// after the body has been consumed.
    struct AbortGuard {
        controller: AbortController,
        timer_id: i32,
        timeout_ms: i32,
        /// Set by the timer callback so a rejected fetch can be attributed to
        /// our own abort rather than reported as an opaque network error.
        fired: Rc<Cell<bool>>,
        /// The request went to our own origin, so it tells [`on_reach`]
        /// whether our API can be reached.
        ours: bool,
        /// Kept alive for as long as the timer can still fire.
        _on_timeout: Closure<dyn FnMut()>,
    }

    impl AbortGuard {
        /// Map a rejected fetch or body read: our abort becomes a timeout
        /// message, anything else keeps the underlying JS error.
        fn err(&self, e: JsValue) -> ApiError {
            if self.fired.get() {
                ApiError::net(format!(
                    "request timed out after {}s",
                    self.timeout_ms / 1000
                ))
            } else {
                js_err(e)
            }
        }
    }

    impl Drop for AbortGuard {
        fn drop(&mut self) {
            if let Some(w) = web_sys::window() {
                w.clear_timeout_with_handle(self.timer_id);
            }
            self.controller.abort();
        }
    }

    /// Arm a one-shot abort timer, returning the signal to attach to the
    /// request and the guard that must outlive the whole exchange.
    fn arm_timeout(
        window: &web_sys::Window,
        timeout_ms: i32,
        ours: bool,
    ) -> Result<(AbortSignal, AbortGuard), ApiError> {
        let ctrl = AbortController::new().map_err(js_err)?;
        let signal = ctrl.signal();
        let fired = Rc::new(Cell::new(false));
        let on_timeout = {
            let fired = fired.clone();
            let ctrl = ctrl.clone();
            Closure::<dyn FnMut()>::new(move || {
                fired.set(true);
                ctrl.abort();
            })
        };
        let timer_id = window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                on_timeout.as_ref().unchecked_ref(),
                timeout_ms,
            )
            .map_err(js_err)?;
        Ok((
            signal,
            AbortGuard {
                controller: ctrl,
                timer_id,
                timeout_ms,
                fired,
                ours,
                _on_timeout: on_timeout,
            },
        ))
    }

    /// Core fetch. All public methods delegate here.
    ///
    /// Returns the guard alongside the response: the caller has to hold it
    /// until the body is read, because the abort scope covers both.
    async fn fetch_core(
        method: &str,
        url: &str,
        body: Option<JsValue>,
        content_type: Option<&str>,
        timeout_ms: i32,
    ) -> Result<(Response, AbortGuard), ApiError> {
        fetch_with_headers(method, url, body, content_type, &[], timeout_ms).await
    }

    /// [`fetch_core`] with extra request headers.
    async fn fetch_with_headers(
        method: &str,
        url: &str,
        body: Option<JsValue>,
        content_type: Option<&str>,
        headers: &[(&str, &str)],
        timeout_ms: i32,
    ) -> Result<(Response, AbortGuard), ApiError> {
        if method != "GET" && method != "HEAD" {
            until_shown().await;
        }
        let window = web_sys::window().ok_or_else(|| ApiError::net("no window"))?;
        let ours = url.starts_with('/') && !url.starts_with("//");
        let (signal, guard) = arm_timeout(&window, timeout_ms, ours)?;

        let opts = RequestInit::new();
        opts.set_method(method);
        if method == "HEAD" {
            // Download preflight checks the API's access decision without
            // following external storage redirects that may not allow CORS.
            opts.set_redirect(web_sys::RequestRedirect::Manual);
        }
        opts.set_signal(Some(&signal));
        if let Some(b) = &body {
            opts.set_body(b);
        }
        let req = Request::new_with_str_and_init(url, &opts).map_err(js_err)?;
        if let Some(ct) = content_type {
            req.headers().set("Content-Type", ct).map_err(js_err)?;
        }
        for (name, value) in headers {
            req.headers().set(name, value).map_err(js_err)?;
        }
        if ours && PLATFORM_SCOPE.with(|p| p.get()) {
            req.headers()
                .set(svtypes::auth::PLATFORM_SCOPE_HEADER, "1")
                .map_err(js_err)?;
        }
        let resp_val = match JsFuture::from(window.fetch_with_request(&req)).await {
            Ok(resp) => resp,
            Err(e) => {
                if !guard.fired.get() {
                    report_reach(&guard, false);
                }
                return Err(guard.err(e));
            }
        };
        let resp = resp_val
            .dyn_into::<Response>()
            .map_err(|_| ApiError::net("response is not a Response object"))?;
        // An error answer is reported once its body says whose it is.
        if resp.ok() {
            report_reach(&guard, true);
        }
        Ok((resp, guard))
    }

    /// Read the response body as text, inside the request's abort scope.
    ///
    /// A body stream that stalls *after* the headers arrive is the failure this
    /// timeout exists for, so the guard has to still be alive here — which is
    /// why every call site holds it across this await.
    async fn body_text(resp: &Response, guard: &AbortGuard) -> Result<String, ApiError> {
        let promise = resp.text().map_err(js_err)?;
        let val = JsFuture::from(promise).await.map_err(|e| guard.err(e))?;
        Ok(val.as_string().unwrap_or_default())
    }

    /// Build an `ApiError` from a non-ok response by
    /// [`super::error_from_response`].
    /// The body read is best-effort: an unreadable one leaves `HTTP {status}`,
    /// which is already more informative than a timeout notice would be here.
    async fn err_from_response(resp: &Response, guard: &AbortGuard) -> ApiError {
        let status = resp.status();
        if status == 401 {
            crate::auth::redirect_to_login();
        }
        let header = |name: &str| {
            resp.headers()
                .get(name)
                .ok()
                .flatten()
                .filter(|v| !v.is_empty())
        };
        let generation = header("x-generation-id");
        let (request_id, ray_id) = (header("x-request-id"), header("cf-ray"));
        let body = body_text(resp, guard).await.unwrap_or_default();
        let error = super::error_from_response(status, &body, generation, request_id, ray_id);
        report_reach(guard, super::from_our_api(status, error.code.as_deref()));
        error
    }

    fn serialize_body<T: Serialize>(body: &T) -> Result<String, ApiError> {
        serde_json::to_string(body).map_err(|e| ApiError::net(format!("serialize: {e}")))
    }

    // ── Public API ──────────────────────────────────────────────────────────

    /// Check a browser-managed download without consuming its payload.
    pub async fn check_download(url: &str) -> Result<(), ApiError> {
        let (resp, guard) = fetch_core("HEAD", url, None, None, REQUEST_TIMEOUT_MS).await?;
        if resp.ok() || resp.type_() == web_sys::ResponseType::Opaqueredirect {
            Ok(())
        } else {
            Err(err_from_response(&resp, &guard).await)
        }
    }

    /// GET a JSON endpoint, deserialize the response body into `T`.
    pub async fn get_json<T: DeserializeOwned>(url: &str) -> Result<T, ApiError> {
        let (resp, guard) = fetch_core("GET", url, None, None, REQUEST_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// [`get_json`] plus the value of response header `header` (e.g. a paged
    /// listing's total), when present and numeric.
    pub async fn get_json_counted<T: DeserializeOwned>(
        url: &str,
        header: &str,
    ) -> Result<(T, Option<usize>), ApiError> {
        let (resp, guard) = fetch_core("GET", url, None, None, REQUEST_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let count = resp
            .headers()
            .get(header)
            .ok()
            .flatten()
            .and_then(|v| v.parse().ok());
        let text = body_text(&resp, &guard).await?;
        let body = serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))?;
        Ok((body, count))
    }

    /// Every row of a paged JSON-array listing (`?limit=&offset=`), `page`
    /// rows per request, stopping at `cap` rows. Returns the rows and the
    /// total the server reports in header `total_header` (at least the rows
    /// fetched; without the header, the rows fetched).
    pub async fn get_all_paged<T: DeserializeOwned>(
        path: &str,
        page: usize,
        cap: usize,
        total_header: &str,
    ) -> Result<(Vec<T>, usize), ApiError> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let mut rows: Vec<T> = Vec::new();
        let mut total = None;
        loop {
            let url = format!("{path}{sep}limit={page}&offset={}", rows.len());
            let (batch, count): (Vec<T>, _) = get_json_counted(&url, total_header).await?;
            let short = batch.len() < page;
            rows.extend(batch);
            total = count.or(total);
            if short || rows.len() >= cap || total.is_some_and(|t| rows.len() >= t) {
                break;
            }
        }
        rows.truncate(cap);
        let total = total.unwrap_or(0).max(rows.len());
        Ok((rows, total))
    }

    /// POST a JSON body, deserialize the response into `Res`.
    pub async fn post_json<Req: Serialize, Res: DeserializeOwned>(
        url: &str,
        body: &Req,
    ) -> Result<Res, ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_core(
            "POST",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// [`post_json`] with extra request headers (e.g. `Idempotency-Key`,
    /// `X-SV-Folder-Id` on the router API), under [`MEDIA_TIMEOUT_MS`]: it is
    /// the call for synchronous media requests.
    pub async fn post_json_with_headers<Req: Serialize, Res: DeserializeOwned>(
        url: &str,
        body: &Req,
        headers: &[(&str, &str)],
    ) -> Result<Res, ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_with_headers(
            "POST",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            headers,
            MEDIA_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// Scoped read with extra headers (e.g. `X-Account-Id`).
    pub async fn get_json_with_headers<T: DeserializeOwned>(
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<T, ApiError> {
        let (resp, guard) =
            fetch_with_headers("GET", url, None, None, headers, REQUEST_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// Scoped mutation without a response body.
    pub async fn post_json_no_content_with_headers<Req: Serialize>(
        url: &str,
        body: &Req,
        headers: &[(&str, &str)],
    ) -> Result<(), ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_with_headers(
            "POST",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            headers,
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// POST a JSON body; ignore the response body (returns `()` on success).
    pub async fn post_json_no_content<Req: Serialize>(
        url: &str,
        body: &Req,
    ) -> Result<(), ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_core(
            "POST",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// POST with no body; ignore the response body.
    pub async fn post_empty(url: &str) -> Result<(), ApiError> {
        let (resp, guard) = fetch_core("POST", url, None, None, REQUEST_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// POST a raw body (e.g. a `web_sys::File` for upload). `content_type` is optional.
    pub async fn post_raw(
        url: &str,
        body: JsValue,
        content_type: Option<&str>,
    ) -> Result<(), ApiError> {
        let (resp, guard) =
            fetch_core("POST", url, Some(body), content_type, BINARY_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// PUT a raw body (e.g. a `web_sys::File`), to this API or to another
    /// origin such as a presigned bucket URL. `content_type` is optional.
    pub async fn put_raw(
        url: &str,
        body: JsValue,
        content_type: Option<&str>,
    ) -> Result<(), ApiError> {
        let (resp, guard) =
            fetch_core("PUT", url, Some(body), content_type, BINARY_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// PUT a JSON body; ignore the response body.
    pub async fn put_json<Req: Serialize>(url: &str, body: &Req) -> Result<(), ApiError> {
        put_json_with_headers(url, body, &[]).await
    }

    /// PUT JSON with a precondition such as If-Match; ignore the response body.
    pub async fn put_json_with_headers<Req: Serialize>(
        url: &str,
        body: &Req,
        headers: &[(&str, &str)],
    ) -> Result<(), ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_with_headers(
            "PUT",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            headers,
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// PUT a JSON body and deserialize the JSON response.
    pub async fn put_json_response<Req: Serialize, Res: DeserializeOwned>(
        url: &str,
        body: &Req,
    ) -> Result<Res, ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_core(
            "PUT",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::net(format!("parse: {e}")))
    }

    /// PATCH a JSON body; ignore the response body.
    pub async fn patch_json<Req: Serialize>(url: &str, body: &Req) -> Result<(), ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_core(
            "PATCH",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// PATCH a JSON body and deserialize the JSON response.
    pub async fn patch_json_response<Req: Serialize, Res: DeserializeOwned>(
        url: &str,
        body: &Req,
    ) -> Result<Res, ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_core(
            "PATCH",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// DELETE with a JSON body; ignore the response body.
    pub async fn delete_json<Req: Serialize>(url: &str, body: &Req) -> Result<(), ApiError> {
        let json = serialize_body(body)?;
        let (resp, guard) = fetch_core(
            "DELETE",
            url,
            Some(JsValue::from_str(&json)),
            Some("application/json"),
            REQUEST_TIMEOUT_MS,
        )
        .await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// DELETE; ignore the response body.
    pub async fn delete(url: &str) -> Result<(), ApiError> {
        let (resp, guard) = fetch_core("DELETE", url, None, None, REQUEST_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        Ok(())
    }

    /// DELETE and deserialize the JSON response. (`delete` ignores the
    /// response; `delete_json` sends a JSON body.)
    pub async fn delete_returning<T: DeserializeOwned>(url: &str) -> Result<T, ApiError> {
        let (resp, guard) = fetch_core("DELETE", url, None, None, REQUEST_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// POST a raw body (e.g. a `web_sys::File` or `Uint8Array` for upload); deserialize the response into `T`.
    pub async fn post_raw_json<T: DeserializeOwned>(
        url: &str,
        body: JsValue,
        content_type: Option<&str>,
    ) -> Result<T, ApiError> {
        let (resp, guard) =
            fetch_core("POST", url, Some(body), content_type, BINARY_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let text = body_text(&resp, &guard).await?;
        serde_json::from_str(&text).map_err(|e| ApiError::unreadable(e))
    }

    /// GET raw bytes.
    pub async fn get_bytes(url: &str) -> Result<Vec<u8>, ApiError> {
        let (resp, guard) = fetch_core("GET", url, None, None, BINARY_TIMEOUT_MS).await?;
        if !resp.ok() {
            return Err(err_from_response(&resp, &guard).await);
        }
        let promise = resp.array_buffer().map_err(js_err)?;
        let array_buffer = JsFuture::from(promise).await.map_err(|e| guard.err(e))?;
        let uint8_array = js_sys::Uint8Array::new(&array_buffer);
        Ok(uint8_array.to_vec())
    }
}

// Re-export fetch functions at module level (wasm32-only).
#[cfg(target_arch = "wasm32")]
pub use fetch_impl::*;

#[cfg(test)]
mod tests {
    use super::{
        ApiError, SERVER_BUSY, SERVER_TIMEOUT, SERVER_UNAVAILABLE, error_from_response,
        from_our_api, message_from_body,
    };
    use svtypes::user_error::ErrorKind;

    fn err(status: u16, message: &str) -> ApiError {
        ApiError::http(status, message)
    }

    #[test]
    fn a_router_error_keeps_its_code_and_generation() {
        let body = r#"{"error":{"code":409,"message":"A request with this Idempotency-Key is still in progress (generation g1).","type":"invalid_request_error","metadata":{"reason":"idempotent_request_in_flight"}}}"#;
        let e = super::error_from_body(409, body, Some("g1".into()));
        assert_eq!(e.code.as_deref(), Some("idempotent_request_in_flight"));
        assert_eq!(
            e.generation_id.as_deref(),
            Some("g1"),
            "the header when the body has none"
        );
        assert!(e.message.starts_with("A request with this Idempotency-Key"));

        let body = r#"{"error":{"code":400,"message":"refused","metadata":{"reason":"bad_request","generation_id":"g2"}}}"#;
        let e = super::error_from_body(400, body, Some("other".into()));
        assert_eq!(
            (e.code.as_deref(), e.generation_id.as_deref()),
            (Some("bad_request"), Some("g2"))
        );

        // OpenAI's own shape: `code` is the slug.
        let e = super::error_from_body(
            400,
            r#"{"error":{"code":"invalid_model","message":"m"}}"#,
            None,
        );
        assert_eq!(e.code.as_deref(), Some("invalid_model"));

        // The gateway is up and the model's provider is not: say the model,
        // not "the server", and do not suggest trying again in a moment.
        let body = r#"{"error":{"code":502,"message":"The model's provider is not accepting requests right now; try a different model.","type":"server_error","metadata":{"reason":"provider_unavailable"}}}"#;
        let shown = super::error_from_body(502, body, None).user_message();
        assert!(
            shown.contains("model isn't available") && shown.contains("different model"),
            "{shown}"
        );
        assert_eq!(
            super::error_from_body(
                502,
                r#"{"error":{"code":502,"message":"x","metadata":{"reason":"generation_failed"}}}"#,
                None
            )
            .user_message(),
            super::SERVER_UNAVAILABLE
        );
    }

    #[test]
    fn an_api_error_body_keeps_its_error_code() {
        let body = r#"{"error_code":"folder_not_found","message":"No such folder","detail":"check the id"}"#;
        let e = super::error_from_body(404, body, None);
        assert_eq!(e.code.as_deref(), Some("folder_not_found"));
        assert_eq!(e.message, "No such folder — check the id");
        let e = super::error_from_body(502, "", None);
        assert_eq!((e.message.as_str(), e.code), ("HTTP 502", None));
        assert_eq!(
            super::error_from_body(500, "plain text", None).message,
            "plain text"
        );
    }

    #[test]
    fn a_placement_refusal_shows_its_sentence_not_its_json() {
        let body = r#"{"error":"gpu-a: 2 of 3 replicas fit","placements":[{"node_group":"gpu-a","fits":2}]}"#;
        let e = super::error_from_body(409, body, None);
        assert_eq!(e.message, "gpu-a: 2 of 3 replicas fit");
        assert_eq!(e.user_message(), "gpu-a: 2 of 3 replicas fit");
    }

    #[test]
    fn only_a_lost_answer_is_unanswered() {
        assert!(ApiError::net("request timed out after 600s").is_unanswered());
        assert!(ApiError::net("JsValue(TypeError: Failed to fetch)").is_unanswered());
        assert!(!ApiError::net("parse: expected value").is_unanswered());
        let unreadable = ApiError::unreadable("expected value at line 1");
        assert!(!unreadable.is_unanswered());
        assert_eq!(unreadable.user_message(), super::UNREADABLE_ANSWER);
        assert!(!err(500, "x").is_unanswered());
    }

    #[test]
    fn an_openai_error_body_yields_its_message() {
        let body = r#"{"error":{"code":403,"message":"Not allowed.","type":"permission_error"}}"#;
        assert_eq!(
            super::openai_error_message(body).as_deref(),
            Some("Not allowed.")
        );
        assert_eq!(
            super::openai_error_message(r#"{"error_code":"x","message":"m"}"#),
            None
        );
        assert_eq!(super::openai_error_message("not json"), None);
    }

    /// The page Cloudflare serves in place of an origin's 502, cut short.
    const CLOUDFLARE_502: &str = "<!DOCTYPE html>\n<!--[if lt IE 7]> <html class=\"no-js ie6 oldie\" lang=\"en-US\"> <![endif]-->\n\
        <head><title>infervisor.ai | 502: Bad gateway</title></head>\
        <body><div id=\"cf-wrapper\"><h1>Bad gateway <span>Error code 502</span></h1></div></body></html>";

    #[test]
    fn an_error_page_from_in_between_never_becomes_the_message() {
        assert_eq!(message_from_body(502, CLOUDFLARE_502), "HTTP 502");
        // A bucket's XML error, after the whitespace some servers lead with.
        let xml = "\n<?xml version=\"1.0\"?><Error><Code>AccessDenied</Code></Error>";
        assert_eq!(message_from_body(403, xml), "HTTP 403");
    }

    #[test]
    fn our_error_body_gives_its_message() {
        let body = r#"{"error_code":"bad_request","message":"unknown metric 'x'","detail":"known metrics: cpu"}"#;
        assert_eq!(
            message_from_body(400, body),
            "unknown metric 'x' — known metrics: cpu"
        );
        let body = r#"{"error_code":"not_found","message":"Node not found"}"#;
        assert_eq!(message_from_body(404, body), "Node not found");
        assert_eq!(message_from_body(400, "plain words"), "plain words");
        assert_eq!(message_from_body(500, ""), "HTTP 500");
    }

    #[test]
    fn an_error_keeps_its_code_and_the_ids_to_report_it_by() {
        let body = r#"{"error_code":"METRICS_UNAVAILABLE","message":"Metrics unavailable","detail":"prometheus returned HTTP 500"}"#;
        let e = error_from_response(
            503,
            body,
            None,
            Some("6f0c1d2e".into()),
            Some("8c1f2a3b-SIN".into()),
        );
        assert_eq!(e.code.as_deref(), Some("METRICS_UNAVAILABLE"));
        assert_eq!(e.request_id.as_deref(), Some("6f0c1d2e"));
        assert_eq!(e.ray_id.as_deref(), Some("8c1f2a3b-SIN"));
        assert_eq!(
            e.message,
            "Metrics unavailable — prometheus returned HTTP 500"
        );
        // Cloudflare's own page: no code, only its Ray ID.
        let e = error_from_response(502, CLOUDFLARE_502, None, None, Some("8c1f2a3b-SIN".into()));
        assert_eq!(
            (e.code, e.request_id, e.message.as_str()),
            (None, None, "HTTP 502")
        );
    }

    #[test]
    fn a_server_out_of_reach_says_so() {
        // svapi's own 502 reaches the browser as Cloudflare's page.
        let e = err(502, &message_from_body(502, CLOUDFLARE_502));
        assert_eq!(e.user_message(), SERVER_UNAVAILABLE);
        for status in [502, 503, 520, 521, 522, 523, 525, 526, 527, 530] {
            assert_eq!(
                err(status, &format!("HTTP {status}")).user_message(),
                SERVER_UNAVAILABLE,
                "{status}"
            );
        }
        assert_eq!(err(524, "HTTP 524").user_message(), SERVER_TIMEOUT);
    }

    #[test]
    fn a_4xx_keeps_the_servers_message_for_people() {
        let e = err(400, "Folder names can't contain '/'");
        assert_eq!(e.user_message(), "Folder names can't contain '/'");
    }

    #[test]
    fn server_failures_never_show_their_body() {
        let e = err(500, "db error: relation \"generations\" does not exist");
        assert!(e.user_message().contains("Retry once"));
        assert!(!e.user_message().contains("generations"));
        // A bare status with no body says nothing useful either.
        assert!(
            err(404, "HTTP 404")
                .user_message()
                .contains("Return to the list")
        );
    }

    #[test]
    fn network_failures_say_what_to_check() {
        let e = ApiError::net("JsValue(TypeError: Failed to fetch)");
        assert_eq!(e.user_message(), ErrorKind::Offline.message());
        let e = ApiError::net("request timed out after 120s");
        assert_eq!(e.user_message(), SERVER_TIMEOUT);
        let e = ApiError::net("serialize: key must be a string");
        assert_eq!(e.user_message(), ErrorKind::Unknown.message());
    }

    #[test]
    fn session_and_rate_limits() {
        assert_eq!(
            err(401, "unauthorized").user_message(),
            ErrorKind::SignedOut.message()
        );
        assert_eq!(err(429, "slow down").user_message(), SERVER_BUSY);
        // Not the AI-specific wording: this is any request to our API.
        assert!(!SERVER_BUSY.contains("AI") && !SERVER_TIMEOUT.contains("AI"));
    }

    #[test]
    fn a_gateway_answer_without_our_body_means_the_api_is_out_of_reach() {
        // Cloudflare's own pages, in our API's place.
        for status in [502, 503, 504, 520, 521, 522, 523, 524, 525, 526, 527, 530] {
            assert!(!from_our_api(status, None), "{status}");
        }
        // Our API answered, even if to say a part of it is down.
        assert!(from_our_api(503, Some("METRICS_UNAVAILABLE")));
        for status in [200, 204, 400, 401, 403, 404, 409, 429, 500] {
            assert!(from_our_api(status, None), "{status}");
        }
    }
}
