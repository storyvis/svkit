//! Composer surface: textarea only.
//!
//! Multi-line textarea grows up to 6 lines then scrolls. Enter sends,
//! Shift+Enter newline. The send button lives in the chip row below

#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlTextAreaElement;

#[component]
pub fn Composer(
    placeholder: Signal<String>,
    text: RwSignal<String>,
    submit_enabled: Signal<bool>,
    has_attachments: Signal<bool>,
    on_submit: Callback<()>,
) -> impl IntoView {
    let send_disabled = Signal::derive(move || {
        !submit_enabled.get() || (text.with(|t| t.trim().is_empty()) && !has_attachments.get())
    });

    let on_input = move |ev: web_sys::Event| {
        if let Some(target) = ev.target() {
            if let Ok(ta) = target.dyn_into::<HtmlTextAreaElement>() {
                text.set(ta.value());
                autosize(&ta);
            }
        }
    };

    let on_keydown = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Enter" && !ev.shift_key() && !ev.is_composing() {
            ev.prevent_default();
            if !send_disabled.get() {
                on_submit.run(());
            }
        }
    };

    let textarea_ref = NodeRef::<leptos::html::Textarea>::new();
    Effect::new(move |_| {
        if text.get().is_empty() {
            if let Some(ta) = textarea_ref.get() {
                let style = AsRef::<web_sys::HtmlElement>::as_ref(&*ta).style();
                let _ = style.set_property("height", "auto");
            }
        }
    });

    view! {
        <div class="sb-composer">
            <textarea
                node_ref=textarea_ref
                class="sb-composer__input"
                placeholder=move || placeholder.get()
                prop:value=move || text.get()
                on:input=on_input
                on:keydown=on_keydown
                rows="1"
            />
        </div>
    }
}

fn autosize(ta: &HtmlTextAreaElement) {
    // Six-line cap. The textarea grows by setting height to scrollHeight, capped at 6× line-height.
    let style = AsRef::<web_sys::HtmlElement>::as_ref(ta).style();
    let _ = style.set_property("height", "auto");
    let line_height = 22.0; // matches CSS line-height for body text
    let max = line_height * 6.0;
    let scroll = ta.scroll_height() as f64;
    let target = scroll.min(max);
    let _ = style.set_property("height", &format!("{target}px"));
    let _ = style.set_property("overflow-y", if scroll > max { "auto" } else { "hidden" });
}
