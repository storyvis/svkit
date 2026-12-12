//! Generic node chrome. Domain-specific controls are supplied as children.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::{GraphViewport, Point, keyboard_nudge};

/// How far the pointer travels, in screen pixels, before a press on a card
/// is a drag: a click that wobbles must not move the card.
const DRAG_THRESHOLD: f64 = 3.0;

#[component]
pub fn GraphNode(
    id: String,
    title: String,
    position: Signal<Point>,
    viewport: RwSignal<GraphViewport>,
    selected: Signal<bool>,
    on_position_change: Callback<Point>,
    on_activate: Callback<()>,
    children: Children,
    #[prop(default = 220.0)] width: f64,
    #[prop(optional)] variant_class: Option<String>,
    #[prop(optional)] subtitle: Option<String>,
    #[prop(optional)] on_frame_sample: Option<Callback<f64>>,
    #[prop(optional)] running: Option<Signal<bool>>,
    #[prop(optional)] warning: Option<Signal<bool>>,
    #[prop(optional)] error: Option<Signal<bool>>,
    #[prop(optional)] unconfigured: Option<Signal<bool>>,
) -> impl IntoView {
    let is_running = running.unwrap_or_else(|| Signal::stored(false));
    let has_warning = warning.unwrap_or_else(|| Signal::stored(false));
    let has_error = error.unwrap_or_else(|| Signal::stored(false));
    let is_unconfigured = unconfigured.unwrap_or_else(|| Signal::stored(false));
    // The pointer, where it went down on screen, where the card was then,
    // and whether it has moved since.
    let drag = RwSignal::new(None::<(i32, Point, Point, bool)>);
    let id_for_pointer = id.clone();
    let title_for_accessibility = title.clone();
    let title_tooltip = title.clone();
    let subtitle_view = subtitle.map(|subtitle| {
        let subtitle_tooltip = subtitle.clone();
        view! { <span class="sv-graph-node-subtitle" title=subtitle_tooltip>{subtitle}</span> }
    });

    let on_pointerdown = move |event: web_sys::PointerEvent| {
        if event.button() != 0 {
            return;
        }
        let Some(target) = event.target() else {
            return;
        };
        let Ok(element) = target.dyn_into::<web_sys::Element>() else {
            return;
        };
        if element
            .closest("input, textarea, select, button, [data-graph-port]")
            .ok()
            .flatten()
            .is_some()
        {
            return;
        }
        event.stop_propagation();
        event.prevent_default();
        let Some(node) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let _ = node.set_pointer_capture(event.pointer_id());
        drag.set(Some((
            event.pointer_id(),
            Point::new(event.client_x() as f64, event.client_y() as f64),
            position.get_untracked(),
            false,
        )));
    };

    let on_pointermove = move |event: web_sys::PointerEvent| {
        let Some((pointer_id, pressed_at, node_origin, moved)) = drag.get_untracked() else {
            return;
        };
        if pointer_id != event.pointer_id() {
            return;
        }
        let (dx, dy) = (
            event.client_x() as f64 - pressed_at.x,
            event.client_y() as f64 - pressed_at.y,
        );
        if !moved {
            if dx.abs() < DRAG_THRESHOLD && dy.abs() < DRAG_THRESHOLD {
                return;
            }
            drag.set(Some((pointer_id, pressed_at, node_origin, true)));
        }
        // A screen pixel is 1/zoom of a world unit.
        let zoom = viewport.with_untracked(|viewport| viewport.zoom);
        on_position_change.run(Point::new(
            node_origin.x + dx / zoom,
            node_origin.y + dy / zoom,
        ));
        sample_next_frame(on_frame_sample);
    };

    let finish_drag = move |event: web_sys::PointerEvent| {
        if let Some((pointer_id, _, _, moved)) = drag.get_untracked()
            && pointer_id == event.pointer_id()
        {
            drag.set(None);
            if !moved {
                on_activate.run(());
            }
        }
    };

    let on_keydown = move |event: web_sys::KeyboardEvent| {
        // Keys pressed on a control inside the card are that control's:
        // taking Enter or Space here would swallow a button's click.
        if event.target() != event.current_target() {
            return;
        }
        match event.key().as_str() {
            "Enter" | " " => {
                event.prevent_default();
                on_activate.run(());
            }
            key => {
                if let Some(next) = keyboard_nudge(position.get_untracked(), key, event.shift_key())
                {
                    event.prevent_default();
                    on_position_change.run(next);
                }
            }
        }
    };

    view! {
        <section
            class=variant_class.unwrap_or_default()
            class:sv-graph-node=true
            class:sv-graph-node-selected=move || selected.get()
            class:sv-graph-node-running=move || is_running.get()
            class:sv-graph-node-warning=move || has_warning.get()
            class:sv-graph-node-error=move || has_error.get()
            class:sv-graph-node-unconfigured=move || is_unconfigured.get()
            class:sv-graph-node-dragging=move || drag.get().is_some_and(|(_, _, _, moved)| moved)
            data-graph-node=id_for_pointer
            tabindex="0"
            aria-label=move || node_accessible_label(
                &title_for_accessibility,
                selected.get(),
                is_running.get(),
                has_warning.get(),
                has_error.get(),
                is_unconfigured.get(),
            )
            aria-invalid=move || (has_error.get() || is_unconfigured.get()).to_string()
            // Placed by a transform: moving a card then costs no layout, and
            // a card on its own layer (see `sv-graph-node-dragging`) no paint.
            style=move || {
                let value = position.get();
                format!(
                    "position:absolute;left:0;top:0;transform:translate({}px,{}px);width:{}px;box-sizing:border-box;",
                    value.x, value.y, width
                )
            }
            on:pointerdown=on_pointerdown
            on:pointermove=on_pointermove
            on:pointerup=finish_drag
            on:pointercancel=finish_drag
            on:lostpointercapture=finish_drag
            on:keydown=on_keydown
        >
            <header class="sv-graph-node-title">
                <span class="sv-graph-node-icon" aria-hidden="true"></span>
                <span class="sv-graph-node-identity">
                    <strong title=title_tooltip>{title.clone()}</strong>
                    {subtitle_view}
                </span>
                <span class="sv-graph-node-status" aria-hidden="true"></span>
            </header>
            <div class="sv-graph-node-body">{children()}</div>
        </section>
    }
}

fn node_accessible_label(
    title: &str,
    selected: bool,
    running: bool,
    warning: bool,
    error: bool,
    unconfigured: bool,
) -> String {
    let state = if unconfigured {
        "unconfigured"
    } else if error {
        "error"
    } else if warning {
        "warning"
    } else if running {
        "active"
    } else if selected {
        "selected"
    } else {
        return title.to_string();
    };
    format!("{title}, {state}")
}

fn sample_next_frame(callback: Option<Callback<f64>>) {
    let (Some(callback), Some(window)) = (callback, web_sys::window()) else {
        return;
    };
    let Some(performance) = window.performance() else {
        return;
    };
    let started_at = performance.now();
    let closure = wasm_bindgen::closure::Closure::once(move |timestamp: f64| {
        callback.run((timestamp - started_at).max(0.0));
    });
    if window
        .request_animation_frame(closure.as_ref().unchecked_ref())
        .is_ok()
    {
        closure.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::node_accessible_label;

    #[test]
    fn accessible_node_state_uses_validation_priority() {
        assert_eq!(
            node_accessible_label("Language Model", true, true, true, false, false),
            "Language Model, warning"
        );
        assert_eq!(
            node_accessible_label("Language Model", true, true, false, true, true),
            "Language Model, unconfigured"
        );
    }
}
