//! SuggestionChip — inline clickable chip emitted alongside an agent message.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::{AgentAction, SuggestionChip};
use leptos::prelude::*;

#[component]
pub fn SuggestionChipBtn(chip: SuggestionChip, on_action: Callback<AgentAction>) -> impl IntoView {
    let action = chip.action.clone();
    let label = chip.label.clone();
    let on_click = move |_| on_action.run(action.clone());
    view! {
        <button class="sb-sugg-chip" on:click=on_click>{ label }</button>
    }
}
