//! AgentProse block — left-aligned text (markdown rendering deferred).
#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;

#[component]
pub fn AgentProseBlock(text: String) -> impl IntoView {
    // Phase 1: render as plain text. Multi-line preserved via white-space: pre-wrap.
    view! {
        <div class="sb-block sb-block--prose">{ text }</div>
    }
}
