//! SVG edge primitives.

use leptos::prelude::*;

use super::{Point, bezier_path};

#[component]
pub fn GraphEdge(
    id: String,
    source: Signal<Point>,
    target: Signal<Point>,
    selected: Signal<bool>,
    on_activate: Callback<()>,
    #[prop(optional)] label: Option<String>,
    #[prop(optional)] running: Option<Signal<bool>>,
    #[prop(optional)] value_type: Option<String>,
) -> impl IntoView {
    let is_running = running.unwrap_or_else(|| Signal::stored(false));
    let type_class = semantic_edge_class(value_type.as_deref().unwrap_or(""));
    view! {
        <g
            class=type_class
            class:sv-graph-edge=true
            class:sv-graph-edge-selected=move || selected.get()
            class:sv-graph-edge-running=move || is_running.get()
            data-edge-id=id
            role="button"
            tabindex="0"
            aria-label=label.unwrap_or_else(|| "Graph connection".into())
            on:click=move |event| {
                event.stop_propagation();
                on_activate.run(());
            }
            on:keydown=move |event: web_sys::KeyboardEvent| {
                if event.key() == "Enter" || event.key() == " " {
                    event.prevent_default();
                    on_activate.run(());
                }
            }
        >
            <path
                class="sv-graph-edge-hit"
                d=move || bezier_path(source.get(), target.get())
                fill="none"
                stroke="transparent"
                stroke-width="16"
            ></path>
            <path
                class="sv-graph-edge-line"
                d=move || bezier_path(source.get(), target.get())
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
            ></path>
            <Show when=move || is_running.get()>
                <path
                    class="sv-graph-edge-pulse sv-graph-edge-pulse--outer"
                    d=move || bezier_path(source.get(), target.get())
                    fill="none"
                    stroke-linecap="round"
                ></path>
                <path
                    class="sv-graph-edge-pulse sv-graph-edge-pulse--mid"
                    d=move || bezier_path(source.get(), target.get())
                    fill="none"
                    stroke-linecap="round"
                ></path>
                <path
                    class="sv-graph-edge-pulse sv-graph-edge-pulse--inner"
                    d=move || bezier_path(source.get(), target.get())
                    fill="none"
                    stroke-linecap="round"
                ></path>
            </Show>
        </g>
    }
}

fn semantic_edge_class(value_type: &str) -> &'static str {
    match super::geometry::semantic_value_kind(value_type) {
        "audio" => "sv-graph-edge-type-audio",
        "text" => "sv-graph-edge-type-text",
        "context" => "sv-graph-edge-type-context",
        "control" => "sv-graph-edge-type-control",
        "event" => "sv-graph-edge-type-event",
        _ => "sv-graph-edge-type-data",
    }
}

#[component]
pub fn GraphEdgePreview(source: Signal<Point>, target: Signal<Point>) -> impl IntoView {
    view! {
        <path
            class="sv-graph-edge-preview"
            d=move || bezier_path(source.get(), target.get())
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-dasharray="6 4"
            pointer-events="none"
        ></path>
    }
}
