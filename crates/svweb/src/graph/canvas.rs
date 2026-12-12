//! Layered graph canvas shell with pointer-captured panning and anchored zoom.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::{GraphViewport, Point};

#[component]
pub fn GraphCanvas(
    viewport: RwSignal<GraphViewport>,
    children: Children,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] aria_label: Option<String>,
    #[prop(optional)] on_cancel: Option<Callback<()>>,
    #[prop(optional)] on_background_activate: Option<Callback<()>>,
    #[prop(optional)] on_context_menu: Option<Callback<Point>>,
) -> impl IntoView {
    let pan = RwSignal::new(None::<(i32, Point)>);
    let touches = RwSignal::new(std::collections::BTreeMap::<i32, Point>::new());
    let local_point = move |event: &web_sys::PointerEvent| {
        let rect = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .map(|element| element.get_bounding_client_rect());
        Point::new(
            event.client_x() as f64 - rect.as_ref().map_or(0.0, |r| r.left()),
            event.client_y() as f64 - rect.as_ref().map_or(0.0, |r| r.top()),
        )
    };
    let class = if class.is_empty() {
        "sv-graph-canvas".to_string()
    } else {
        format!("sv-graph-canvas {class}")
    };

    let on_pointerdown = move |event: web_sys::PointerEvent| {
        if event.button() != 0 && event.button() != 1 {
            return;
        }
        let Some(target) = event.target() else {
            return;
        };
        let Ok(element) = target.dyn_into::<web_sys::Element>() else {
            return;
        };
        if element
            .closest("[data-graph-node], [data-graph-port]")
            .ok()
            .flatten()
            .is_some()
        {
            return;
        }
        if event.button() == 0 {
            if let Some(callback) = on_background_activate {
                callback.run(());
            }
        }
        event.prevent_default();
        if let Some(canvas) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        {
            let _ = canvas.set_pointer_capture(event.pointer_id());
        }
        if event.pointer_type() == "touch" {
            touches.update(|points| {
                points.insert(event.pointer_id(), local_point(&event));
            });
            if touches.with_untracked(|points| points.len() >= 2) {
                pan.set(None);
                return;
            }
        }
        pan.set(Some((
            event.pointer_id(),
            Point::new(event.client_x() as f64, event.client_y() as f64),
        )));
    };
    let on_contextmenu = move |event: web_sys::MouseEvent| {
        let Some(callback) = on_context_menu else {
            return;
        };
        let is_node = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .and_then(|element| {
                element
                    .closest("[data-graph-node], [data-graph-port]")
                    .ok()
                    .flatten()
            })
            .is_some();
        if is_node {
            return;
        }
        event.prevent_default();
        callback.run(Point::new(event.client_x() as f64, event.client_y() as f64));
    };

    let on_pointermove = move |event: web_sys::PointerEvent| {
        if event.pointer_type() == "touch"
            && touches.with_untracked(|points| points.contains_key(&event.pointer_id()))
        {
            let previous = touches.get_untracked();
            touches.update(|points| {
                points.insert(event.pointer_id(), local_point(&event));
            });
            let current = touches.get_untracked();
            if previous.len() >= 2 {
                let mut before = previous.values().copied();
                let mut after = current.values().copied();
                viewport.update(|viewport| {
                    viewport.pinch(
                        (before.next().unwrap(), before.next().unwrap()),
                        (after.next().unwrap(), after.next().unwrap()),
                    )
                });
                event.prevent_default();
                return;
            }
        }
        let Some((pointer_id, previous)) = pan.get_untracked() else {
            return;
        };
        if pointer_id != event.pointer_id() {
            return;
        }
        // Don't pan if dragging over a node (node handles its own drag)
        if let Some(target) = event.target() {
            if let Ok(element) = target.dyn_into::<web_sys::Element>() {
                if element
                    .closest("[data-graph-node]")
                    .ok()
                    .flatten()
                    .is_some()
                {
                    return;
                }
            }
        }
        let current = Point::new(event.client_x() as f64, event.client_y() as f64);
        viewport.update(|value| {
            value.pan_by(Point::new(current.x - previous.x, current.y - previous.y))
        });
        pan.set(Some((pointer_id, current)));
    };

    let finish_pan = move |event: web_sys::PointerEvent| {
        touches.update(|points| {
            points.remove(&event.pointer_id());
        });
        if event.pointer_type() == "touch" {
            pan.set(None);
        }
        if pan
            .get_untracked()
            .is_some_and(|(pointer_id, _)| pointer_id == event.pointer_id())
        {
            pan.set(None);
        }
    };

    let on_wheel = move |event: web_sys::WheelEvent| {
        event.prevent_default();
        let anchor = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .map(|element| {
                let bounds = element.get_bounding_client_rect();
                Point::new(
                    event.client_x() as f64 - bounds.left(),
                    event.client_y() as f64 - bounds.top(),
                )
            })
            .unwrap_or_else(|| Point::new(event.offset_x() as f64, event.offset_y() as f64));
        let factor = (-event.delta_y() * 0.0015).exp();
        viewport.update(|value| value.zoom_at(factor, anchor));
    };
    let on_keydown = move |event: web_sys::KeyboardEvent| {
        if event.target() != event.current_target() {
            return;
        }
        let delta = match event.key().as_str() {
            "ArrowLeft" => Some(Point::new(40.0, 0.0)),
            "ArrowRight" => Some(Point::new(-40.0, 0.0)),
            "ArrowUp" => Some(Point::new(0.0, 40.0)),
            "ArrowDown" => Some(Point::new(0.0, -40.0)),
            _ => None,
        };
        if let Some(delta) = delta {
            event.prevent_default();
            viewport.update(|v| v.pan_by(delta));
        }
        if event.key() == "Escape" {
            if let Some(callback) = on_cancel {
                event.prevent_default();
                callback.run(());
            }
        }
    };

    view! {
        <div
            class=class
            class:sv-graph-canvas-panning=move || pan.with(Option::is_some)
            role="application"
            aria-label=aria_label.unwrap_or_else(|| "Graph editor".into())
            tabindex="0"
            style="position:relative;overflow:hidden;touch-action:none;outline:none;"
            on:pointerdown=on_pointerdown
            on:pointermove=on_pointermove
            on:pointerup=finish_pan
            on:pointercancel=finish_pan
            on:lostpointercapture=finish_pan
            on:wheel=on_wheel
            on:keydown=on_keydown
            on:contextmenu=on_contextmenu
        >
            <div
                class="sv-graph-world"
                style=move || {
                    let value = viewport.get();
                    format!(
                        "position:absolute;inset:0;transform-origin:0 0;transform:translate({}px,{}px) scale({});",
                        value.offset.x, value.offset.y, value.zoom
                    )
                }
            >
                {children()}
            </div>
        </div>
    }
}
