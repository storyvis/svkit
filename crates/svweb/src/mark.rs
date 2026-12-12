//! The Infervisor grid as a status mark: nine cells whose lit centre column
//! is the logo's "i". Styles: `.ui-mark` in infra-ui's `components.css`.

use leptos::prelude::*;

/// What a [`GridMark`] shows. The two loaders differ by what is awaited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A request in flight, on a button or a row, and a console starting
    /// (drawn by its `index.html`): a light runs round the ring.
    Orbit,
    /// Waiting on a long job or a model's reply: the dot hops.
    Hop,
    Error,
    Warning,
}

impl Mark {
    pub fn class(self) -> &'static str {
        match self {
            Mark::Orbit => "ui-mark ui-mark--orbit",
            Mark::Hop => "ui-mark ui-mark--hop",
            Mark::Error => "ui-mark ui-mark--error",
            Mark::Warning => "ui-mark ui-mark--warning",
        }
    }
}

/// Sized by the font. Decoration: the text beside it says what is happening.
#[component]
pub fn GridMark(kind: Mark) -> impl IntoView {
    // Where the clock says the cycle is (14.4 s holds a whole number of each
    // loader's cycles), so a mark redrawn by a poll keeps its rhythm.
    let phase = format!("--mark-t: -{}ms", (js_sys::Date::now() % 14_400.0) as u32);
    view! {
        <span class=kind.class() style=phase aria-hidden="true">
            {(0..9).map(|_| view! { <i></i> }).collect_view()}
        </span>
    }
}
