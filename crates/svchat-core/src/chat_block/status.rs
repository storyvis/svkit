//! Status block — dim italic line, mid-run.
#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;

#[component]
pub fn StatusBlock(text: String) -> impl IntoView {
    view! { <div class="sb-status">{ text }</div> }
}
