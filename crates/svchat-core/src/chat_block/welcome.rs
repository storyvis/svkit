//! Welcome block — first-run greeting card.
//! Chip affordances (Paste / Attach) have moved to the composer pill in
//! `AgentChatDock`; this block is now just the greeting text + icon.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::AgentAction;
use leptos::prelude::*;

#[component]
pub fn WelcomeBlock(on_action: Callback<AgentAction>) -> impl IntoView {
    // `on_action` kept for API stability; no longer wired to chips here.
    let _ = on_action;
    view! {
        <div class="sb-block sb-block--welcome">
            <div class="sb-welcome__icon">"👋"</div>
            <div class="sb-welcome__title">"Welcome to your storyboard."</div>
            <div class="sb-welcome__sub">
                "Paste your script, drop a file, or tell me what you want to make."
            </div>
        </div>
    }
}
