//! Framework-independent graph interaction state.

use super::geometry::Point;
use super::viewport::GraphViewport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortKeyboardAction {
    BeginConnection,
    FinishConnection,
}

pub fn keyboard_port_action(direction: PortDirection, key: &str) -> Option<PortKeyboardAction> {
    if key != "Enter" && key != " " {
        return None;
    }
    Some(match direction {
        PortDirection::Output => PortKeyboardAction::BeginConnection,
        PortDirection::Input => PortKeyboardAction::FinishConnection,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeEndpoint {
    pub node_id: String,
    pub port_id: String,
    pub direction: PortDirection,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub node_ids: Vec<String>,
    pub edge_ids: Vec<String>,
}

impl Selection {
    pub fn select_node(&mut self, node_id: impl Into<String>, extend: bool) {
        if !extend {
            self.clear();
        }
        let node_id = node_id.into();
        if !self.node_ids.contains(&node_id) {
            self.node_ids.push(node_id);
        }
    }

    pub fn select_edge(&mut self, edge_id: impl Into<String>, extend: bool) {
        if !extend {
            self.clear();
        }
        let edge_id = edge_id.into();
        if !self.edge_ids.contains(&edge_id) {
            self.edge_ids.push(edge_id);
        }
    }

    pub fn clear(&mut self) {
        self.node_ids.clear();
        self.edge_ids.clear();
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeDrag {
    pub pointer_id: i32,
    pub node_id: String,
    pub pointer_origin: Point,
    pub node_origin: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdgeDrag {
    pub pointer_id: i32,
    pub source: EdgeEndpoint,
    pub cursor: Point,
    pub target: Option<EdgeEndpoint>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphInteraction {
    pub selection: Selection,
    pub node_drag: Option<NodeDrag>,
    pub edge_drag: Option<EdgeDrag>,
}

/// Return a keyboard-moved position for an arrow key.
pub fn keyboard_nudge(position: Point, key: &str, precision: bool) -> Option<Point> {
    let step = if precision { 1.0 } else { 10.0 };
    let delta = match key {
        "ArrowLeft" => Point::new(-step, 0.0),
        "ArrowRight" => Point::new(step, 0.0),
        "ArrowUp" => Point::new(0.0, -step),
        "ArrowDown" => Point::new(0.0, step),
        _ => return None,
    };
    Some(Point::new(position.x + delta.x, position.y + delta.y))
}

impl GraphInteraction {
    pub fn begin_node_drag(
        &mut self,
        pointer_id: i32,
        node_id: impl Into<String>,
        pointer_world: Point,
        node_origin: Point,
    ) {
        let node_id = node_id.into();
        self.selection.select_node(node_id.clone(), false);
        self.edge_drag = None;
        self.node_drag = Some(NodeDrag {
            pointer_id,
            node_id,
            pointer_origin: pointer_world,
            node_origin,
        });
    }

    pub fn update_node_drag(&self, pointer_id: i32, pointer_world: Point) -> Option<Point> {
        let drag = self.node_drag.as_ref()?;
        (drag.pointer_id == pointer_id).then(|| {
            Point::new(
                drag.node_origin.x + pointer_world.x - drag.pointer_origin.x,
                drag.node_origin.y + pointer_world.y - drag.pointer_origin.y,
            )
        })
    }

    pub fn begin_edge_drag(&mut self, pointer_id: i32, source: EdgeEndpoint, cursor: Point) {
        self.node_drag = None;
        self.edge_drag = Some(EdgeDrag {
            pointer_id,
            source,
            cursor,
            target: None,
        });
    }

    pub fn update_edge_drag(
        &mut self,
        pointer_id: i32,
        cursor: Point,
        target: Option<EdgeEndpoint>,
    ) {
        if let Some(drag) = self.edge_drag.as_mut()
            && drag.pointer_id == pointer_id
        {
            drag.cursor = cursor;
            drag.target = target.filter(|target| {
                target.direction != drag.source.direction && target.node_id != drag.source.node_id
            });
        }
    }

    pub fn finish_edge_drag(&mut self, pointer_id: i32) -> Option<(EdgeEndpoint, EdgeEndpoint)> {
        let drag = self.edge_drag.take()?;
        if drag.pointer_id != pointer_id {
            self.edge_drag = Some(drag);
            return None;
        }
        let target = drag.target?;
        match drag.source.direction {
            PortDirection::Output => Some((drag.source, target)),
            PortDirection::Input => Some((target, drag.source)),
        }
    }

    pub fn finish_pointer(&mut self, pointer_id: i32) {
        if self
            .node_drag
            .as_ref()
            .is_some_and(|drag| drag.pointer_id == pointer_id)
        {
            self.node_drag = None;
        }
    }

    pub fn cancel(&mut self) {
        self.node_drag = None;
        self.edge_drag = None;
    }

    pub fn pointer_world(viewport: GraphViewport, screen: Point) -> Point {
        viewport.screen_to_world(screen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(node: &str, port: &str, direction: PortDirection) -> EdgeEndpoint {
        EdgeEndpoint {
            node_id: node.into(),
            port_id: port.into(),
            direction,
        }
    }

    #[test]
    fn node_drag_uses_world_delta_and_cancels() {
        let mut interaction = GraphInteraction::default();
        interaction.begin_node_drag(
            7,
            "node-a",
            Point::new(100.0, 100.0),
            Point::new(20.0, 30.0),
        );
        assert_eq!(
            interaction.update_node_drag(7, Point::new(130.0, 80.0)),
            Some(Point::new(50.0, 10.0))
        );
        interaction.cancel();
        assert_eq!(
            interaction.update_node_drag(7, Point::new(140.0, 90.0)),
            None
        );
    }

    #[test]
    fn edge_drag_normalizes_input_to_output_order() {
        let mut interaction = GraphInteraction::default();
        interaction.begin_edge_drag(
            1,
            endpoint("b", "in", PortDirection::Input),
            Point::default(),
        );
        interaction.update_edge_drag(
            1,
            Point::new(20.0, 30.0),
            Some(endpoint("a", "out", PortDirection::Output)),
        );
        let (source, target) = interaction.finish_edge_drag(1).unwrap();
        assert_eq!(source.node_id, "a");
        assert_eq!(target.node_id, "b");
    }

    #[test]
    fn edge_drag_rejects_same_direction_and_self_edges() {
        let mut interaction = GraphInteraction::default();
        interaction.begin_edge_drag(
            1,
            endpoint("a", "out", PortDirection::Output),
            Point::default(),
        );
        interaction.update_edge_drag(
            1,
            Point::default(),
            Some(endpoint("b", "also-out", PortDirection::Output)),
        );
        assert!(interaction.edge_drag.as_ref().unwrap().target.is_none());
        interaction.update_edge_drag(
            1,
            Point::default(),
            Some(endpoint("a", "in", PortDirection::Input)),
        );
        assert!(interaction.finish_edge_drag(1).is_none());
    }

    #[test]
    fn selection_is_deduplicated_and_extendable() {
        let mut selection = Selection::default();
        selection.select_node("a", false);
        selection.select_node("a", true);
        selection.select_edge("edge", true);
        assert_eq!(selection.node_ids, ["a"]);
        assert_eq!(selection.edge_ids, ["edge"]);
    }

    #[test]
    fn keyboard_nudge_supports_normal_and_precision_steps() {
        assert_eq!(
            keyboard_nudge(Point::new(20.0, 30.0), "ArrowRight", false),
            Some(Point::new(30.0, 30.0))
        );
        assert_eq!(
            keyboard_nudge(Point::new(20.0, 30.0), "ArrowUp", true),
            Some(Point::new(20.0, 29.0))
        );
    }

    #[test]
    fn keyboard_connections_start_at_outputs_and_finish_at_inputs() {
        assert_eq!(
            keyboard_port_action(PortDirection::Output, "Enter"),
            Some(PortKeyboardAction::BeginConnection)
        );
        assert_eq!(
            keyboard_port_action(PortDirection::Input, " "),
            Some(PortKeyboardAction::FinishConnection)
        );
        assert_eq!(keyboard_port_action(PortDirection::Input, "Escape"), None);
    }
}
