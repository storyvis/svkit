use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::{AdvancedVoiceConfig, EdgeRoute, NodeId, PipelineTopology, ProviderRef, TurnStrategy};

pub const RESOLVED_VOICE_PLAN_SCHEMA_V2: u32 = 2;

/// The compiler version a plan must carry to be executable by this engine.
/// Lives here rather than in the application that emits plans so the emitter
/// and the executor cannot drift — `validate_versions` compares exactly.
pub const EXECUTABLE_PLAN_COMPILER_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResolvedPlanSource {
    Recipe { recipe_id: String },
    Graph,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedVoiceNodeBindings {
    pub ingress: NodeId,
    pub vad: Option<NodeId>,
    pub stt: NodeId,
    pub llm: NodeId,
    pub tts: NodeId,
    pub egress: NodeId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedVoicePlanV2 {
    pub plan_schema_version: u32,
    pub compiler_version: u32,
    pub source: ResolvedPlanSource,
    pub runtime_label: String,
    pub system_instruction: String,
    pub topology: PipelineTopology,
    pub nodes: ResolvedVoiceNodeBindings,
    pub turn_strategy: TurnStrategy,
    pub stt: ProviderRef,
    pub llm: ProviderRef,
    pub tts: ProviderRef,
    pub advanced_config: AdvancedVoiceConfig,
}

impl ResolvedVoicePlanV2 {
    pub fn validate_versions(&self, compiler_version: u32) -> Result<(), &'static str> {
        if self.plan_schema_version != RESOLVED_VOICE_PLAN_SCHEMA_V2 {
            return Err("unsupported resolved voice plan schema");
        }
        if self.compiler_version != compiler_version {
            return Err("resolved voice plan compiler version mismatch");
        }
        Ok(())
    }

    pub fn validate_for_execution(&self, compiler_version: u32) -> Result<(), String> {
        self.validate_versions(compiler_version)
            .map_err(str::to_string)?;
        self.topology
            .validate()
            .map_err(|error| error.to_string())?;
        if self.runtime_label.trim().is_empty() {
            return Err("resolved voice plan runtime label is empty".to_string());
        }

        let mut roles = BTreeMap::from([
            (self.nodes.ingress.clone(), "ingress"),
            (self.nodes.stt.clone(), "stt"),
            (self.nodes.llm.clone(), "llm"),
            (self.nodes.tts.clone(), "tts"),
            (self.nodes.egress.clone(), "egress"),
        ]);
        if let Some(vad) = &self.nodes.vad
            && roles.insert(vad.clone(), "vad").is_some()
        {
            return Err("resolved voice plan binds one node to multiple roles".to_string());
        }
        let topology_ids = self
            .topology
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect::<BTreeSet<_>>();
        let binding_ids = roles.keys().cloned().collect::<BTreeSet<_>>();
        if topology_ids != binding_ids || self.topology.nodes.len() != roles.len() {
            return Err(
                "resolved voice plan topology does not exactly match role bindings".to_string(),
            );
        }
        for node in &self.topology.nodes {
            if roles.get(&node.id).copied() != Some(node.kind.as_str()) {
                return Err(format!(
                    "resolved voice node '{}' has the wrong role kind",
                    node.id
                ));
            }
        }

        let mut path = vec![self.nodes.ingress.clone()];
        match &self.turn_strategy {
            TurnStrategy::Local { stt, .. } => {
                if stt != &self.stt || self.nodes.vad.is_none() {
                    return Err("local turn strategy bindings are inconsistent".to_string());
                }
                path.push(self.nodes.vad.clone().expect("checked above"));
            }
            TurnStrategy::ProviderManaged { conversational_stt } => {
                if conversational_stt != &self.stt || self.nodes.vad.is_some() {
                    return Err(
                        "provider-managed turn strategy bindings are inconsistent".to_string()
                    );
                }
            }
            TurnStrategy::Hybrid { semantic_turns, .. } => {
                if semantic_turns != &self.stt || self.nodes.vad.is_none() {
                    return Err("hybrid turn strategy bindings are inconsistent".to_string());
                }
                path.push(self.nodes.vad.clone().expect("checked above"));
            }
        }
        path.extend([
            self.nodes.stt.clone(),
            self.nodes.llm.clone(),
            self.nodes.tts.clone(),
            self.nodes.egress.clone(),
        ]);
        if self.topology.edges.len() + 1 != path.len() {
            return Err("resolved voice plan must be one linear pipeline".to_string());
        }
        for (index, edge) in self.topology.edges.iter().enumerate() {
            let expected_route = if index + 1 == self.topology.edges.len() {
                EdgeRoute::assistant_output()
            } else {
                EdgeRoute::data()
            };
            if edge.from != path[index]
                || edge.to != path[index + 1]
                || edge.route != expected_route
                || edge.capacity > 256
            {
                return Err("resolved voice plan contains an unsupported edge".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EdgeSpec, NodeKind, NodeSpec};

    fn plan() -> ResolvedVoicePlanV2 {
        let nodes = ResolvedVoiceNodeBindings {
            ingress: NodeId::new("in"),
            vad: None,
            stt: NodeId::new("stt"),
            llm: NodeId::new("llm"),
            tts: NodeId::new("tts"),
            egress: NodeId::new("out"),
        };
        ResolvedVoicePlanV2 {
            plan_schema_version: RESOLVED_VOICE_PLAN_SCHEMA_V2,
            compiler_version: 2,
            source: ResolvedPlanSource::Graph,
            runtime_label: "graph".to_string(),
            system_instruction: "hello".to_string(),
            topology: PipelineTopology::new(
                vec![
                    NodeSpec::new("in", NodeKind::new("ingress")),
                    NodeSpec::new("stt", NodeKind::new("stt")),
                    NodeSpec::new("llm", NodeKind::new("llm")),
                    NodeSpec::new("tts", NodeKind::new("tts")),
                    NodeSpec::new("out", NodeKind::new("egress")),
                ],
                vec![
                    EdgeSpec::new("in", "stt", 128, EdgeRoute::data()),
                    EdgeSpec::new("stt", "llm", 128, EdgeRoute::data()),
                    EdgeSpec::new("llm", "tts", 128, EdgeRoute::data()),
                    EdgeSpec::new("tts", "out", 8, EdgeRoute::assistant_output()),
                ],
            )
            .unwrap(),
            nodes,
            turn_strategy: TurnStrategy::ProviderManaged {
                conversational_stt: ProviderRef::new("deepgram", "flux"),
            },
            stt: ProviderRef::new("deepgram", "flux"),
            llm: ProviderRef::new("gemini", "flash"),
            tts: ProviderRef::new("deepgram", "aura"),
            advanced_config: AdvancedVoiceConfig::default(),
        }
    }

    #[test]
    fn execution_validation_rejects_deserialized_topology_tampering() {
        let valid = plan();
        valid.validate_for_execution(2).unwrap();

        let mut wrong_kind = valid.clone();
        wrong_kind.topology.nodes[1].kind = NodeKind::new("tts");
        assert!(wrong_kind.validate_for_execution(2).is_err());

        let mut oversized_edge = valid.clone();
        oversized_edge.topology.edges[0].capacity = 257;
        assert!(oversized_edge.validate_for_execution(2).is_err());

        let mut wrong_binding = valid;
        wrong_binding.nodes.llm = NodeId::new("stt");
        assert!(wrong_binding.validate_for_execution(2).is_err());
    }
}
