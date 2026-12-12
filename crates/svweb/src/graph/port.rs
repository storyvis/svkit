//! Accessible generic graph port.

use leptos::prelude::*;

use super::{EdgeEndpoint, Point, PortDirection, PortKeyboardAction, keyboard_port_action};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GraphPortState {
    #[default]
    Neutral,
    Connected,
    Source,
    Compatible,
    Incompatible,
}

#[component]
pub fn GraphPort(
    node_id: String,
    port_id: String,
    label: String,
    direction: PortDirection,
    on_drag_start: Callback<(EdgeEndpoint, i32, Point)>,
    on_drop: Callback<EdgeEndpoint>,
    #[prop(optional)] on_drag_move: Option<Callback<(i32, Point)>>,
    #[prop(optional)] on_drag_cancel: Option<Callback<i32>>,
    #[prop(optional)] value_type: Option<String>,
    #[prop(optional)] state: Option<Signal<GraphPortState>>,
) -> impl IntoView {
    let state = state.unwrap_or_else(|| Signal::stored(GraphPortState::Neutral));
    let endpoint = EdgeEndpoint {
        node_id,
        port_id,
        direction,
    };
    let endpoint_pointer = endpoint.clone();
    let endpoint_drop = endpoint.clone();
    let endpoint_key = endpoint.clone();
    let direction_name = match direction {
        PortDirection::Input => "input",
        PortDirection::Output => "output",
    };
    let value_type_name = value_type.unwrap_or_else(|| "data".to_string());
    let type_class = semantic_port_class(&value_type_name);
    let label_for_accessibility = label.clone();
    let label_tooltip = label.clone();
    let value_type_for_accessibility = value_type_name.clone();
    let port_class = format!("sv-graph-port sv-graph-port-{direction_name} {type_class}");

    view! {
        <button
            type="button"
            class=port_class
            class:sv-graph-port-connected=move || state.get() == GraphPortState::Connected
            class:sv-graph-port-source=move || state.get() == GraphPortState::Source
            class:sv-graph-port-compatible=move || state.get() == GraphPortState::Compatible
            class:sv-graph-port-incompatible=move || state.get() == GraphPortState::Incompatible
            data-graph-port=""
            data-node-id=endpoint.node_id.clone()
            data-port-id=endpoint.port_id.clone()
            data-port-direction=direction_name
            data-value-type=value_type_name
            aria-label=move || port_accessible_label(
                &label_for_accessibility,
                direction_name,
                &value_type_for_accessibility,
                state.get(),
            )
            aria-disabled=move || (state.get() == GraphPortState::Incompatible).to_string()
            data-port-state=move || port_state_name(state.get())
            on:pointerdown=move |event: web_sys::PointerEvent| {
                event.stop_propagation();
                event.prevent_default();
                if state.get_untracked() == GraphPortState::Incompatible {
                    return;
                }
                if let Some(target) = event.current_target() {
                    use wasm_bindgen::JsCast;
                    if let Ok(element) = target.dyn_into::<web_sys::Element>() {
                        let _ = element.set_pointer_capture(event.pointer_id());
                    }
                }
                on_drag_start.run((
                    endpoint_pointer.clone(),
                    event.pointer_id(),
                    Point::new(event.client_x() as f64, event.client_y() as f64),
                ));
            }
            on:pointerup=move |event: web_sys::PointerEvent| {
                event.stop_propagation();
                let hovered = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| {
                        document.element_from_point(
                            event.client_x() as f32,
                            event.client_y() as f32,
                        )
                    })
                    .and_then(|element| element.closest("[data-graph-port]").ok().flatten())
                    .and_then(|element| {
                        let node_id = element.get_attribute("data-node-id")?;
                        let port_id = element.get_attribute("data-port-id")?;
                        let direction = match element
                            .get_attribute("data-port-direction")?
                            .as_str()
                        {
                            "input" => PortDirection::Input,
                            "output" => PortDirection::Output,
                            _ => return None,
                        };
                        Some(EdgeEndpoint {
                            node_id,
                            port_id,
                            direction,
                        })
                    });
                on_drop.run(hovered.unwrap_or_else(|| endpoint_drop.clone()));
            }
            on:pointermove=move |event: web_sys::PointerEvent| {
                if let Some(callback) = on_drag_move {
                    callback.run((
                        event.pointer_id(),
                        Point::new(event.client_x() as f64, event.client_y() as f64),
                    ));
                }
            }
            on:pointercancel=move |event: web_sys::PointerEvent| {
                if let Some(callback) = on_drag_cancel {
                    callback.run(event.pointer_id());
                }
            }
            on:keydown=move |event: web_sys::KeyboardEvent| {
                if state.get_untracked() == GraphPortState::Incompatible {
                    return;
                }
                if let Some(action) = keyboard_port_action(direction, &event.key()) {
                    event.prevent_default();
                    match action {
                        PortKeyboardAction::BeginConnection => on_drag_start.run((
                            endpoint_key.clone(),
                            -1,
                            Point::default(),
                        )),
                        PortKeyboardAction::FinishConnection => {
                            on_drop.run(endpoint_key.clone())
                        }
                    }
                }
            }
        >
            <span aria-hidden="true" class="sv-graph-port-dot"></span>
            <span class="sv-graph-port-label" title=label_tooltip>{label}</span>
        </button>
    }
}

fn semantic_port_class(value_type: &str) -> &'static str {
    match super::geometry::semantic_value_kind(value_type) {
        "audio" => "sv-graph-port-type-audio",
        "text" => "sv-graph-port-type-text",
        "context" => "sv-graph-port-type-context",
        "control" => "sv-graph-port-type-control",
        "event" => "sv-graph-port-type-event",
        _ => "sv-graph-port-type-data",
    }
}

fn port_state_name(state: GraphPortState) -> &'static str {
    match state {
        GraphPortState::Neutral => "neutral",
        GraphPortState::Connected => "connected",
        GraphPortState::Source => "connection source",
        GraphPortState::Compatible => "compatible target",
        GraphPortState::Incompatible => "incompatible target",
    }
}

fn port_accessible_label(
    label: &str,
    direction: &str,
    value_type: &str,
    state: GraphPortState,
) -> String {
    let mut parts = vec![label, direction];
    if !value_type.is_empty() {
        parts.push(value_type);
    }
    if state != GraphPortState::Neutral {
        parts.push(port_state_name(state));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::{GraphPortState, port_accessible_label, semantic_port_class};

    #[test]
    fn maps_semantic_port_types_to_stable_classes() {
        assert_eq!(semantic_port_class("Audio"), "sv-graph-port-type-audio");
        assert_eq!(semantic_port_class("text"), "sv-graph-port-type-text");
        assert_eq!(semantic_port_class("Prompt"), "sv-graph-port-type-context");
        assert_eq!(semantic_port_class("unknown"), "sv-graph-port-type-data");
    }

    #[test]
    fn accessible_label_describes_connection_state_without_color() {
        assert_eq!(
            port_accessible_label("Transcript", "output", "Text", GraphPortState::Connected),
            "Transcript, output, Text, connected"
        );
        assert_eq!(
            port_accessible_label("Audio", "input", "Audio", GraphPortState::Incompatible),
            "Audio, input, Audio, incompatible target"
        );
    }
}
