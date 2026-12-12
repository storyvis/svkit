//! SystemNote — thin centered chip used for scope shifts / context separators.
#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;

#[component]
pub fn SystemNoteBlock(text: String) -> impl IntoView {
    view! {
        <div class="sb-sysnote">
            <span class="sb-sysnote__line"></span>
            <span class="sb-sysnote__text">{ text }</span>
            <span class="sb-sysnote__line"></span>
        </div>
    }
}
