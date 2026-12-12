//! `svweb`: the StoryVis client kit for Leptos/wasm apps.
//!
//! - [`http`]: typed fetch client (same-origin, cookie session)
//! - [`auth`]: the sign-in gate and redirect, sign-out
//! - [`drive_api`]: Drive folders, files, sharing and uploads
//! - [`toast`], [`context_menu`], [`popover_menu`], [`media_viewer`]: components
//! - [`graph`]: graph geometry and canvas primitives
//! - [`icons`]: the icon macro and shared icons

pub mod auth;
#[cfg(target_arch = "wasm32")]
pub mod context_menu;
#[cfg(target_arch = "wasm32")]
pub mod dates;
#[cfg(target_arch = "wasm32")]
pub mod download;
pub mod drive_api;
pub mod graph;
pub mod http;
#[cfg(target_arch = "wasm32")]
pub mod icons;
#[cfg(target_arch = "wasm32")]
pub mod long_press;
#[cfg(target_arch = "wasm32")]
pub mod mark;
pub mod media_fit;
#[cfg(target_arch = "wasm32")]
pub mod media_viewer;
#[cfg(target_arch = "wasm32")]
pub mod popover_menu;
#[cfg(target_arch = "wasm32")]
pub mod toast;
pub mod transfer;
#[cfg(target_arch = "wasm32")]
pub use popover_menu::{PopoverAlign, PopoverMenu};

use leptos::prelude::*;

/// A reusable page shell component with a title.
#[component]
pub fn PageShell(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <main>
            <h1>{title}</h1>
            {children()}
        </main>
    }
}
