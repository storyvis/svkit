//! UserMsg block — right-aligned chat bubble with optional attachment count badge.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::UserMsg;
use leptos::prelude::*;

#[component]
pub fn UserMsgBlock(msg: UserMsg) -> impl IntoView {
    let n = msg.attachments.len();
    let text = msg.text.clone();
    view! {
        <div class="sb-block sb-block--user">
            <div class="sb-block__bubble">{ text }</div>
            { (n > 0).then(|| {
                let label = if n == 1 { "1 attachment".to_string() }
                            else      { format!("{} attachments", n) };
                view! {
                    <div class="sb-block__attach-strip">
                        <div class="sb-block__attach">"📎 " { label }</div>
                    </div>
                }
            }) }
        </div>
    }
}
