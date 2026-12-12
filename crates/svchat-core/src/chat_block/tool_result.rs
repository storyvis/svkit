//! ToolResult block — indented "⎿ result" beneath its parent ToolCall.
#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;

#[component]
pub fn ToolResultBlock(summary: String, ok: bool) -> impl IntoView {
    let class = if ok {
        "sb-toolresult sb-toolresult--ok"
    } else {
        "sb-toolresult sb-toolresult--fail"
    };
    view! {
        <div class=class>
            <span class="sb-toolresult__glyph">"⎿"</span>
            <span class="sb-toolresult__summary">{ summary }</span>
        </div>
    }
}
