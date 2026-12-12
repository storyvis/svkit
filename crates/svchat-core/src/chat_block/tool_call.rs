//! ToolCall block — Claude-Code-style "⏺ tool_name" with collapsible args.
//! The latest tool call auto-expands; older ones auto-collapse.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::{ToolCallId, ToolState};
use leptos::prelude::*;

#[component]
pub fn ToolCallBlock(
    id: ToolCallId,
    tool: String,
    args_summary: String,
    state: Signal<ToolState>,
    is_latest: Signal<bool>,
) -> impl IntoView {
    let _ = id; // currently used only by parent rendering / undo wiring
    let expanded = RwSignal::new(true);
    Effect::new(move |_| {
        if !is_latest.get() {
            expanded.set(false);
        }
    });

    let state_class = move || match state.get() {
        ToolState::Running => "sb-toolcall sb-toolcall--running",
        ToolState::Done => "sb-toolcall sb-toolcall--done",
        ToolState::Failed => "sb-toolcall sb-toolcall--failed",
    };
    let on_toggle = move |_| expanded.update(|e| *e = !*e);

    view! {
        <div class=state_class>
            <button class="sb-toolcall__head" on:click=on_toggle>
                <span class="sb-toolcall__glyph">"⏺"</span>
                <span class="sb-toolcall__name">{ tool.clone() }</span>
                { move || (state.get() == ToolState::Running).then(|| view! {
                    <span class="sb-toolcall__spinner" aria-hidden="true"></span>
                }) }
            </button>
            { move || expanded.get().then(|| view! {
                <div class="sb-toolcall__args">{ args_summary.clone() }</div>
            }) }
        </div>
    }
}
