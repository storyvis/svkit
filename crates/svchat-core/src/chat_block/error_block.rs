//! ErrorBlock — failure line with optional [Retry] chip.
//!
//! `message` is shown as-is, so producers pass a sentence written for the
//! user (`svtypes::user_error`), never raw error text. `kind` is an internal
//! tag (`flow_error`, `image_edit`): kept on the element for debugging, not
//! shown.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::{AgentAction, ToolCallId};
use leptos::prelude::*;

#[component]
pub fn ErrorBlock(
    kind: String,
    message: String,
    recoverable: bool,
    parent: ToolCallId,
    on_action: Callback<AgentAction>,
) -> impl IntoView {
    let parent_for_retry = parent.clone();
    let on_retry = move |_| on_action.run(AgentAction::Retry(parent_for_retry.clone()));
    view! {
        <div class="sb-error" data-kind=kind role="alert">
            <span class="sb-error__glyph" aria-hidden="true">"✗"</span>
            <span class="sb-error__msg">{ message }</span>
            { recoverable.then(|| view! {
                <button class="sb-error__retry" on:click=on_retry>"Retry"</button>
            }) }
        </div>
    }
}
