//! Shared session-auth helpers for all Leptos WASM SPAs.
//!
//! Every app's fetch calls already go through [`crate::http`]; putting
//! "redirect to /login on session loss" and "log out" here means each is
//! implemented once instead of once per app.

#[cfg(target_arch = "wasm32")]
mod wasm_impl {
    use std::cell::Cell;

    thread_local! {
        static REDIRECTING: Cell<bool> = const { Cell::new(false) };
        static SIGNED_OUT_OK: Cell<bool> = const { Cell::new(false) };
        static SIGNING_OUT: Cell<bool> = const { Cell::new(false) };
    }

    /// For an app a signed-out visitor may read (the docs): a 401 no longer
    /// sends the browser to sign in; the caller sees the error instead.
    pub fn allow_signed_out() {
        SIGNED_OUT_OK.with(|ok| ok.set(true));
    }

    /// Redirect to `/login?reauth=1&redirect=<current path+search+hash>` after a 401.
    ///
    /// No-ops if already under `/login` (avoids a self-redirect loop), if
    /// a redirect is already in flight — several requests can 401 around
    /// the same instant, and this fires the navigation at most once — or in
    /// an app that [`allow_signed_out`].
    pub fn redirect_to_login() {
        if SIGNED_OUT_OK.with(Cell::get) {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        let location = window.location();
        let Ok(path) = location.pathname() else {
            return;
        };
        if path == "/login" || path.starts_with("/login/") {
            return;
        }
        if REDIRECTING.with(|r| r.replace(true)) {
            return;
        }
        let search = location.search().unwrap_or_default();
        let hash = location.hash().unwrap_or_default();
        let target = format!("{path}{search}{hash}");
        let encoded = js_sys::encode_uri_component(&target);
        // A 401 already refused this session. Do not let the login page's
        // optimistic session check bounce straight back to the failing page.
        // Replace the refused page so Back does not retry it and bounce here.
        let _ = location.replace(&format!("/login?reauth=1&redirect={encoded}"));
    }

    /// A 401 is sending the browser to sign in: a page must not hold it back
    /// (`beforeunload`).
    pub fn redirecting() -> bool {
        REDIRECTING.with(Cell::get)
    }

    /// [`logout`] has begun: a page keeps nothing of its own from here on
    /// (a form's draft).
    pub fn signing_out() -> bool {
        SIGNING_OUT.with(Cell::get)
    }

    /// Log out: revoke the session server-side, then unconditionally land
    /// on `/login`. Landing there even if the `DELETE` fails is deliberate
    /// — the login page's own "already authenticated" check sends the user
    /// right back if the cookie is somehow still valid, a graceful no-op
    /// rather than a stuck state. The caller has asked about unsaved input
    /// first, so the page does not ask again as it goes.
    pub async fn logout() {
        SIGNING_OUT.with(|s| s.set(true));
        REDIRECTING.with(|r| r.set(true));
        let _ = crate::http::delete(svtypes::auth::routes::LOGOUT).await;
        if let Some(window) = web_sys::window() {
            let _ = window.location().set_href("/login");
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_impl::{allow_signed_out, logout, redirect_to_login, redirecting, signing_out};

/// Render-gate: shows `fallback` while the session check is in flight, then
/// `children` once `GET /me` resolves with `authenticated: true`.
///
/// Does not redirect on failure itself — `svweb::http`'s 401 interceptor
/// already does that via the same `get_json` call, before this component's
/// failure branch would even run. This is what turns a page from reactive
/// (redirect only once some other call happens to fail) to proactive (no
/// flash of protected content), without a second redirect mechanism.
#[cfg(target_arch = "wasm32")]
#[leptos::component]
pub fn AuthGate(
    #[prop(into)] fallback: leptos::children::ViewFn,
    children: leptos::children::ChildrenFn,
) -> impl leptos::IntoView {
    use leptos::prelude::*;
    use svtypes::auth::{MeResponse, routes};

    let ok = RwSignal::new(false);
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(resp) = crate::http::get_json::<MeResponse>(routes::ME).await {
            if resp.authenticated {
                ok.set(true);
            }
        }
    });

    move || {
        if ok.get() {
            children().into_any()
        } else {
            fallback.run()
        }
    }
}
