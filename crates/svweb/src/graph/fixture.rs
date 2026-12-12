//! Small generic fixture used to exercise the shared graph primitives.

use leptos::prelude::*;

use super::{
    EdgeEndpoint, GraphCanvas, GraphEdge, GraphInteraction, GraphNode, GraphPort, GraphViewport,
    Point, PortDirection, Rect, port_anchor,
};

const NODE_WIDTH: f64 = 220.0;
const NODE_HEIGHT: f64 = 120.0;

/// Two movable generic nodes whose ports can be connected. It intentionally
/// has no product model or persistence dependency.
#[component]
pub fn GraphFixture() -> impl IntoView {
    let viewport = RwSignal::new(GraphViewport::default());
    let source_position = RwSignal::new(Point::new(80.0, 100.0));
    let target_position = RwSignal::new(Point::new(460.0, 220.0));
    let interaction = RwSignal::new(GraphInteraction::default());
    let connected = RwSignal::new(false);

    let begin_edge = Callback::new(move |(endpoint, pointer_id, screen)| {
        let cursor = viewport.get_untracked().screen_to_world(screen);
        interaction.update(|state| state.begin_edge_drag(pointer_id, endpoint, cursor));
    });
    let move_edge = Callback::new(move |(pointer_id, screen)| {
        let cursor = viewport.get_untracked().screen_to_world(screen);
        interaction.update(|state| state.update_edge_drag(pointer_id, cursor, None));
    });
    let finish_edge = Callback::new(move |target: EdgeEndpoint| {
        interaction.update(|state| {
            let Some(drag) = state.edge_drag.as_mut() else {
                state.begin_edge_drag(0, target, Point::default());
                return;
            };
            let pointer_id = drag.pointer_id;
            drag.target = Some(target);
            connected.set(state.finish_edge_drag(pointer_id).is_some());
        });
    });
    let cancel_edge = Callback::new(move |pointer_id| {
        interaction.update(|state| {
            if state
                .edge_drag
                .as_ref()
                .is_some_and(|drag| drag.pointer_id == pointer_id)
            {
                state.cancel();
            }
        });
    });

    let source_anchor = Signal::derive(move || {
        let position = source_position.get();
        port_anchor(
            Rect::new(position.x, position.y, NODE_WIDTH, NODE_HEIGHT),
            PortDirection::Output,
            0,
            1,
        )
    });
    let target_anchor = Signal::derive(move || {
        let position = target_position.get();
        port_anchor(
            Rect::new(position.x, position.y, NODE_WIDTH, NODE_HEIGHT),
            PortDirection::Input,
            0,
            1,
        )
    });
    view! {
        <GraphCanvas viewport=viewport class="sv-graph-fixture">
            <svg
                aria-hidden="true"
                style="position:absolute;inset:0;width:2000px;height:1200px;overflow:visible;"
            >
                {move || connected.get().then(|| view! {
                    <GraphEdge
                        id="fixture-edge".into()
                        source=source_anchor
                        target=target_anchor
                        selected=Signal::derive(|| false)
                        on_activate=Callback::new(move |_| connected.set(false))
                    />
                })}
            </svg>

            <GraphNode
                id="fixture-source".into()
                title="Source".into()
                position=Signal::derive(move || source_position.get())
                viewport=viewport
                selected=Signal::derive(move || interaction.with(|state| {
                    state.selection.node_ids.iter().any(|id| id == "fixture-source")
                }))
                on_position_change=Callback::new(move |position| source_position.set(position))
                on_activate=Callback::new(move |_| {
                    interaction.update(|state| state.selection.select_node("fixture-source", false))
                })
                width=NODE_WIDTH
            >
                <GraphPort
                    node_id="fixture-source".into()
                    port_id="out".into()
                    label="Output".into()
                    direction=PortDirection::Output
                    on_drag_start=begin_edge
                    on_drag_move=move_edge
                    on_drag_cancel=cancel_edge
                    on_drop=finish_edge
                />
            </GraphNode>

            <GraphNode
                id="fixture-target".into()
                title="Target".into()
                position=Signal::derive(move || target_position.get())
                viewport=viewport
                selected=Signal::derive(move || interaction.with(|state| {
                    state.selection.node_ids.iter().any(|id| id == "fixture-target")
                }))
                on_position_change=Callback::new(move |position| target_position.set(position))
                on_activate=Callback::new(move |_| {
                    interaction.update(|state| state.selection.select_node("fixture-target", false))
                })
                width=NODE_WIDTH
            >
                <GraphPort
                    node_id="fixture-target".into()
                    port_id="in".into()
                    label="Input".into()
                    direction=PortDirection::Input
                    on_drag_start=begin_edge
                    on_drag_move=move_edge
                    on_drag_cancel=cancel_edge
                    on_drop=finish_edge
                />
            </GraphNode>
        </GraphCanvas>
    }
}
