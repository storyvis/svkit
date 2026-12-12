use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{VoiceError, VoiceErrorKind};
use crate::ids::NodeId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipelineTopology {
    pub nodes: Vec<NodeSpec>,
    pub edges: Vec<EdgeSpec>,
}

impl PipelineTopology {
    pub fn new(nodes: Vec<NodeSpec>, edges: Vec<EdgeSpec>) -> Result<Self, VoiceError> {
        let topology = Self { nodes, edges };
        topology.validate()?;
        Ok(topology)
    }

    pub fn validate(&self) -> Result<(), VoiceError> {
        self.validate_unique_nodes()?;
        self.validate_edges()?;
        self.deterministic_node_order()?;
        Ok(())
    }

    /// Returns a stable topological node order for scheduler start/routing.
    ///
    /// When multiple nodes are ready at the same time, their relative order is
    /// the declaration order from `nodes`. This keeps fan-in behavior explicit
    /// and testable instead of relying on map iteration or channel fairness.
    pub fn deterministic_node_order(&self) -> Result<Vec<NodeId>, VoiceError> {
        let mut remaining = self
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect::<Vec<_>>();
        let mut indegree = self
            .nodes
            .iter()
            .map(|node| (node.id.clone(), 0usize))
            .collect::<BTreeMap<_, _>>();
        let mut outgoing = self
            .nodes
            .iter()
            .map(|node| (node.id.clone(), Vec::<NodeId>::new()))
            .collect::<BTreeMap<_, _>>();

        for edge in &self.edges {
            let Some(edge_indegree) = indegree.get_mut(&edge.to) else {
                return Err(config_error(format!(
                    "edge target node '{}' does not exist",
                    edge.to
                )));
            };
            *edge_indegree += 1;

            let Some(edge_outgoing) = outgoing.get_mut(&edge.from) else {
                return Err(config_error(format!(
                    "edge source node '{}' does not exist",
                    edge.from
                )));
            };
            edge_outgoing.push(edge.to.clone());
        }

        let mut ordered = Vec::with_capacity(self.nodes.len());
        while !remaining.is_empty() {
            let Some(index) = remaining
                .iter()
                .position(|id| indegree.get(id).copied().unwrap_or_default() == 0)
            else {
                return Err(config_error("pipeline topology contains a cycle"));
            };

            let id = remaining.remove(index);
            ordered.push(id.clone());

            if let Some(targets) = outgoing.get(&id) {
                for target in targets {
                    let Some(target_indegree) = indegree.get_mut(target) else {
                        return Err(config_error(format!(
                            "edge target node '{}' does not exist",
                            target
                        )));
                    };
                    *target_indegree = target_indegree.saturating_sub(1);
                }
            }
        }

        Ok(ordered)
    }

    fn validate_unique_nodes(&self) -> Result<(), VoiceError> {
        let mut ids = BTreeSet::new();
        for node in &self.nodes {
            if !ids.insert(node.id.clone()) {
                return Err(config_error(format!(
                    "duplicate pipeline node id '{}'",
                    node.id
                )));
            }
        }
        Ok(())
    }

    fn validate_edges(&self) -> Result<(), VoiceError> {
        let node_ids = self
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect::<BTreeSet<_>>();
        let mut edge_keys = BTreeSet::new();

        for edge in &self.edges {
            if edge.capacity == 0 {
                return Err(config_error(format!(
                    "edge '{} -> {}' must have positive capacity",
                    edge.from, edge.to
                )));
            }

            if !node_ids.contains(&edge.from) {
                return Err(config_error(format!(
                    "edge source node '{}' does not exist",
                    edge.from
                )));
            }

            if !node_ids.contains(&edge.to) {
                return Err(config_error(format!(
                    "edge target node '{}' does not exist",
                    edge.to
                )));
            }

            let key = (edge.from.clone(), edge.to.clone(), edge.route.clone());
            if !edge_keys.insert(key) {
                return Err(config_error(format!(
                    "duplicate pipeline edge '{} -> {}' for route '{}'",
                    edge.from, edge.to, edge.route
                )));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSpec {
    pub id: NodeId,
    pub kind: NodeKind,
}

impl NodeSpec {
    pub fn new(id: impl Into<NodeId>, kind: impl Into<NodeKind>) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeSpec {
    pub from: NodeId,
    pub to: NodeId,
    pub capacity: usize,
    pub route: EdgeRoute,
}

impl EdgeSpec {
    pub fn new(
        from: impl Into<NodeId>,
        to: impl Into<NodeId>,
        capacity: usize,
        route: impl Into<EdgeRoute>,
    ) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            capacity,
            route: route.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeKind(String);

impl NodeKind {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl From<String> for NodeKind {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for NodeKind {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for NodeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EdgeRoute(String);

impl EdgeRoute {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn data() -> Self {
        Self::new("data")
    }

    pub fn assistant_output() -> Self {
        Self::new("assistant_output")
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl Default for EdgeRoute {
    fn default() -> Self {
        Self::data()
    }
}

impl From<String> for EdgeRoute {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for EdgeRoute {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for EdgeRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn config_error(message: impl Into<String>) -> VoiceError {
    VoiceError::new(VoiceErrorKind::Config, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str) -> NodeSpec {
        NodeSpec::new(id, "test")
    }

    fn edge(from: &str, to: &str) -> EdgeSpec {
        EdgeSpec::new(from, to, 4, EdgeRoute::data())
    }

    #[test]
    fn topology_rejects_duplicate_nodes() {
        let error = PipelineTopology::new(vec![node("a"), node("a")], Vec::new())
            .expect_err("duplicate nodes must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn topology_rejects_missing_edge_source() {
        let error = PipelineTopology::new(vec![node("b")], vec![edge("a", "b")])
            .expect_err("missing source must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("source"));
    }

    #[test]
    fn topology_rejects_missing_edge_target() {
        let error = PipelineTopology::new(vec![node("a")], vec![edge("a", "b")])
            .expect_err("missing target must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("target"));
    }

    #[test]
    fn topology_rejects_zero_capacity_edges() {
        let error = PipelineTopology::new(
            vec![node("a"), node("b")],
            vec![EdgeSpec::new("a", "b", 0, EdgeRoute::data())],
        )
        .expect_err("zero capacity must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("positive capacity"));
    }

    #[test]
    fn topology_rejects_duplicate_edges() {
        let error = PipelineTopology::new(
            vec![node("a"), node("b")],
            vec![edge("a", "b"), edge("a", "b")],
        )
        .expect_err("duplicate edges must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn topology_rejects_cycles() {
        let error = PipelineTopology::new(
            vec![node("a"), node("b")],
            vec![edge("a", "b"), edge("b", "a")],
        )
        .expect_err("cycles must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("cycle"));
    }

    #[test]
    fn topology_deterministic_order_is_stable() {
        let topology = PipelineTopology::new(
            vec![node("llm"), node("input"), node("stt"), node("tts")],
            vec![edge("input", "stt"), edge("stt", "llm"), edge("llm", "tts")],
        )
        .expect("topology should validate");

        let order = topology
            .deterministic_node_order()
            .expect("order should exist");

        assert_eq!(
            order,
            vec![
                NodeId::from("input"),
                NodeId::from("stt"),
                NodeId::from("llm"),
                NodeId::from("tts"),
            ]
        );
    }

    #[test]
    fn topology_preserves_declaration_order_for_independent_ready_nodes() {
        let topology = PipelineTopology::new(
            vec![node("b"), node("a"), node("merge")],
            vec![edge("b", "merge"), edge("a", "merge")],
        )
        .expect("topology should validate");

        let order = topology
            .deterministic_node_order()
            .expect("order should exist");

        assert_eq!(
            order,
            vec![NodeId::from("b"), NodeId::from("a"), NodeId::from("merge")]
        );
    }
}
