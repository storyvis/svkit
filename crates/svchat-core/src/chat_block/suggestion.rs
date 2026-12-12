//! Suggestion block — row of inline action chips inside an agent message.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::suggestion_chip::SuggestionChipBtn;
use crate::chat_block::types::{AgentAction, SuggestionChip};
use leptos::prelude::*;

#[component]
pub fn SuggestionBlock(
    chips: Vec<SuggestionChip>,
    on_action: Callback<AgentAction>,
) -> impl IntoView {
    view! {
        <div class="sb-sugg-row">
            { chips.into_iter().map(|chip| view! {
                <SuggestionChipBtn chip=chip on_action=on_action.clone() />
            }).collect_view() }
        </div>
    }
}
