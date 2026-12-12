//! Media block — an image, an audio player or a video, with an optional
//! download link. A user's attachment sits on their side of the thread.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::{Media, MediaKind};
use leptos::prelude::*;

#[component]
pub fn MediaBlock(media: Media) -> impl IntoView {
    let Media {
        kind,
        src,
        caption,
        download,
        from_user,
    } = media;
    let class = if from_user {
        "sb-media sb-media--user"
    } else {
        "sb-media"
    };
    let body = match kind {
        MediaKind::Image => {
            view! { <img class="sb-media__image" src=src.clone() alt=caption loading="lazy" /> }
                .into_any()
        }
        MediaKind::Audio => {
            view! { <audio class="sb-media__audio" controls src=src.clone() title=caption></audio> }
                .into_any()
        }
        MediaKind::Video => {
            view! { <video class="sb-media__video" controls src=src.clone() title=caption></video> }
                .into_any()
        }
    };
    view! {
        <div class=class>
            {body}
            {download.map(|name| view! { <a class="sb-media__download" href=src download=name>"Download"</a> })}
        </div>
    }
}
