//! Voice-platform API contracts shared by svapi and its clients.
//!
//! Durable platform identities use typed SVIDs. Runtime pipeline identities,
//! provider credentials, authentication tokens, and processor types do not
//! belong in this module.

use std::collections::{BTreeMap, BTreeSet};

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use crate::{
    AccountId, ProjectId, UserId, VoiceAgentId, VoiceAgentRevisionId, VoiceDeploymentId,
    VoiceSessionId,
};

pub const VOICE_AGENT_CONFIG_SCHEMA_V1: u32 = 1;
pub const VOICE_AGENT_CONFIG_SCHEMA_V2: u32 = 2;
pub const VOICE_PROTOCOL_VERSION_V1: u32 = 1;

// ---------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------

pub mod routes {
    use crate::{VoiceAgentId, VoiceDeploymentId, VoiceSessionId};

    pub const AGENTS: &str = "/api/v1/voice/agents";
    pub const ACCOUNTS: &str = "/api/v1/voice/accounts";
    pub const DEPLOYMENTS: &str = "/api/v1/voice/deployments";
    pub const SESSIONS: &str = "/api/v1/voice/sessions";
    pub const WEBSOCKET: &str = "/api/v1/voice/ws";
    // The voice builder's routes: svapi serves them and AI Studio's voice
    // builder calls them (nothing in this workspace does).
    pub const BUILDER_CATALOG: &str = "/api/v1/voice/catalog";
    pub const VALIDATE_CONFIG: &str = "/api/v1/voice/validate";
    pub const VALIDATE_AUTHORING_CONFIG: &str = "/api/v1/voice/validate-authoring";

    pub fn agent(id: VoiceAgentId) -> String {
        format!("{AGENTS}/{id}")
    }

    pub fn agent_draft(id: VoiceAgentId) -> String {
        format!("{AGENTS}/{id}/draft")
    }

    pub fn agent_revisions(id: VoiceAgentId) -> String {
        format!("{AGENTS}/{id}/revisions")
    }

    pub fn deployment(id: VoiceDeploymentId) -> String {
        format!("{DEPLOYMENTS}/{id}")
    }

    pub fn websocket(session_id: VoiceSessionId) -> String {
        format!("{WEBSOCKET}?session_id={session_id}")
    }
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceAgentConfigMode {
    Recipe,
    Graph,
}

/// Versioned, provider-reference-only voice-agent configuration.
///
/// Provider credentials remain server-owned. Version 1 rejects unknown
/// top-level fields so misspelled security- or behavior-sensitive settings do
/// not silently fall back to defaults.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum VoiceAgentConfigEnvelopeV1 {
    Recipe {
        schema_version: u32,
        recipe_id: String,
        system_instruction: String,
        #[serde(default = "empty_json_object")]
        advanced_config: serde_json::Value,
    },
    Graph {
        schema_version: u32,
        system_instruction: String,
        graph: VoiceGraphConfigV1,
    },
}

impl Serialize for VoiceAgentConfigEnvelopeV1 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Recipe {
                schema_version,
                recipe_id,
                system_instruction,
                advanced_config,
            } => {
                let mut state = serializer.serialize_struct("VoiceAgentConfigEnvelopeV1", 5)?;
                state.serialize_field("schema_version", schema_version)?;
                state.serialize_field("mode", "recipe")?;
                state.serialize_field("recipe_id", recipe_id)?;
                state.serialize_field("system_instruction", system_instruction)?;
                state.serialize_field("advanced_config", advanced_config)?;
                state.end()
            }
            Self::Graph {
                schema_version,
                system_instruction,
                graph,
            } => {
                let mut state = serializer.serialize_struct("VoiceAgentConfigEnvelopeV1", 4)?;
                state.serialize_field("schema_version", schema_version)?;
                state.serialize_field("mode", "graph")?;
                state.serialize_field("system_instruction", system_instruction)?;
                state.serialize_field("graph", graph)?;
                state.end()
            }
        }
    }
}

impl VoiceAgentConfigEnvelopeV1 {
    pub fn recipe(recipe_id: impl Into<String>, system_instruction: impl Into<String>) -> Self {
        Self::Recipe {
            schema_version: VOICE_AGENT_CONFIG_SCHEMA_V1,
            recipe_id: recipe_id.into(),
            system_instruction: system_instruction.into(),
            advanced_config: empty_json_object(),
        }
    }

    pub fn graph(system_instruction: impl Into<String>, graph: VoiceGraphConfigV1) -> Self {
        Self::Graph {
            schema_version: VOICE_AGENT_CONFIG_SCHEMA_V1,
            system_instruction: system_instruction.into(),
            graph,
        }
    }

    pub fn schema_version(&self) -> u32 {
        match self {
            Self::Recipe { schema_version, .. } | Self::Graph { schema_version, .. } => {
                *schema_version
            }
        }
    }

    pub fn mode(&self) -> VoiceAgentConfigMode {
        match self {
            Self::Recipe { .. } => VoiceAgentConfigMode::Recipe,
            Self::Graph { .. } => VoiceAgentConfigMode::Graph,
        }
    }

    pub fn system_instruction(&self) -> &str {
        match self {
            Self::Recipe {
                system_instruction, ..
            }
            | Self::Graph {
                system_instruction, ..
            } => system_instruction,
        }
    }

    pub fn recipe_id(&self) -> Option<&str> {
        match self {
            Self::Recipe { recipe_id, .. } => Some(recipe_id),
            Self::Graph { .. } => None,
        }
    }

    pub fn recipe_parts(&self) -> Option<(&str, &str, &serde_json::Value)> {
        match self {
            Self::Recipe {
                recipe_id,
                system_instruction,
                advanced_config,
                ..
            } => Some((recipe_id, system_instruction, advanced_config)),
            Self::Graph { .. } => None,
        }
    }
}

fn empty_json_object() -> serde_json::Value {
    serde_json::Value::Object(serde_json::Map::new())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(transparent)]
pub struct VoiceGraphNodeId(pub String);

impl VoiceGraphNodeId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceProviderRef {
    pub provider: String,
    pub model: String,
}

impl VoiceProviderRef {
    pub fn new(provider: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceGraphConfigV1 {
    pub nodes: Vec<VoiceGraphNodeV1>,
    pub edges: Vec<VoiceGraphEdgeV1>,
    pub turn_strategy: VoiceGraphTurnStrategyV1,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum VoiceGraphNodeV1 {
    Ingress {
        id: VoiceGraphNodeId,
    },
    Vad {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceVadParametersV1,
    },
    Stt {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceSttParametersV1,
    },
    Llm {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceLlmParametersV1,
    },
    Tts {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceTtsParametersV1,
    },
    Egress {
        id: VoiceGraphNodeId,
    },
}

impl VoiceGraphNodeV1 {
    pub fn id(&self) -> &VoiceGraphNodeId {
        match self {
            Self::Ingress { id }
            | Self::Vad { id, .. }
            | Self::Stt { id, .. }
            | Self::Llm { id, .. }
            | Self::Tts { id, .. }
            | Self::Egress { id } => id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceGraphEdgeV1 {
    pub from: VoiceGraphNodeId,
    pub to: VoiceGraphNodeId,
    #[serde(default)]
    pub route: VoiceGraphEdgeRoute,
    #[serde(default)]
    pub capacity: Option<u16>,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceGraphEdgeRoute {
    #[default]
    Data,
    AssistantOutput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum VoiceGraphTurnStrategyV1 {
    Local,
    ProviderManaged,
    Hybrid,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceVadParametersV1 {
    pub confidence_threshold: Option<f64>,
    pub start_ms: Option<u32>,
    pub stop_ms: Option<u32>,
    pub min_energy: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceSttParametersV1 {
    pub language: Option<String>,
    pub endpointing_ms: Option<u32>,
    pub eot_threshold: Option<f64>,
    pub eager_eot_threshold: Option<f64>,
    pub eot_timeout_ms: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceLlmParametersV1 {
    pub temperature: Option<f64>,
    pub max_output_tokens: Option<u32>,
    #[serde(default)]
    pub use_context_caching: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceTtsParametersV1 {
    pub first_chunk_min_chars: Option<u16>,
}

// ---------------------------------------------------------------------------
// Version 2 authoring graph
// ---------------------------------------------------------------------------

/// Stable identity for an authoring edge. Runtime edges intentionally do not
/// inherit this identity because configuration edges never enter the runtime.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(transparent)]
pub struct VoiceGraphEdgeId(pub String);

impl VoiceGraphEdgeId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoicePortRef {
    pub node_id: VoiceGraphNodeId,
    pub port_id: String,
}

impl VoicePortRef {
    pub fn new(node_id: impl Into<String>, port_id: impl Into<String>) -> Self {
        Self {
            node_id: VoiceGraphNodeId::new(node_id),
            port_id: port_id.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum VoiceAuthoringNodeV2 {
    Ingress {
        id: VoiceGraphNodeId,
    },
    Vad {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceVadParametersV1,
    },
    Stt {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceSttParametersV1,
    },
    SystemPrompt {
        id: VoiceGraphNodeId,
        prompt: String,
    },
    Llm {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceLlmParametersV1,
    },
    Tts {
        id: VoiceGraphNodeId,
        provider: VoiceProviderRef,
        #[serde(default)]
        parameters: VoiceTtsParametersV1,
    },
    Egress {
        id: VoiceGraphNodeId,
    },
}

impl VoiceAuthoringNodeV2 {
    pub fn id(&self) -> &VoiceGraphNodeId {
        match self {
            Self::Ingress { id }
            | Self::Vad { id, .. }
            | Self::Stt { id, .. }
            | Self::SystemPrompt { id, .. }
            | Self::Llm { id, .. }
            | Self::Tts { id, .. }
            | Self::Egress { id } => id,
        }
    }

    pub fn role(&self) -> VoiceGraphNodeRole {
        match self {
            Self::Ingress { .. } => VoiceGraphNodeRole::Ingress,
            Self::Vad { .. } => VoiceGraphNodeRole::Vad,
            Self::Stt { .. } => VoiceGraphNodeRole::Stt,
            Self::SystemPrompt { .. } => VoiceGraphNodeRole::SystemPrompt,
            Self::Llm { .. } => VoiceGraphNodeRole::Llm,
            Self::Tts { .. } => VoiceGraphNodeRole::Tts,
            Self::Egress { .. } => VoiceGraphNodeRole::Egress,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceAuthoringEdgeV2 {
    pub id: VoiceGraphEdgeId,
    pub from: VoicePortRef,
    pub to: VoicePortRef,
    #[serde(default)]
    pub capacity: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceAuthoringGraphV2 {
    pub nodes: Vec<VoiceAuthoringNodeV2>,
    pub edges: Vec<VoiceAuthoringEdgeV2>,
    pub turn_strategy: VoiceGraphTurnStrategyV1,
}

impl VoiceAuthoringGraphV2 {
    pub const MAX_NODES: usize = 7;
    pub const MAX_EDGES: usize = 6;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum VoiceAgentConfigEnvelopeV2 {
    Graph {
        schema_version: u32,
        graph: VoiceAuthoringGraphV2,
    },
}

impl VoiceAgentConfigEnvelopeV2 {
    pub fn graph(graph: VoiceAuthoringGraphV2) -> Self {
        Self::Graph {
            schema_version: VOICE_AGENT_CONFIG_SCHEMA_V2,
            graph,
        }
    }

    pub fn schema_version(&self) -> u32 {
        match self {
            Self::Graph { schema_version, .. } => *schema_version,
        }
    }

    pub fn graph_ref(&self) -> &VoiceAuthoringGraphV2 {
        match self {
            Self::Graph { graph, .. } => graph,
        }
    }
}

/// Imports a graph-v1 configuration without changing any existing processor
/// node IDs. Edge IDs and port IDs are deterministic, so repeated imports
/// produce identical canonical documents.
pub fn migrate_graph_v1_to_v2(
    config: &VoiceAgentConfigEnvelopeV1,
) -> Result<VoiceAgentConfigEnvelopeV2, &'static str> {
    let VoiceAgentConfigEnvelopeV1::Graph {
        system_instruction,
        graph,
        ..
    } = config
    else {
        return Err("recipe configurations must be explicitly converted to nodes");
    };

    let mut prompt_id = "system-prompt".to_string();
    let existing = graph
        .nodes
        .iter()
        .map(|node| node.id().as_str())
        .collect::<BTreeSet<_>>();
    let mut suffix = 2;
    while existing.contains(prompt_id.as_str()) {
        prompt_id = format!("system-prompt-{suffix}");
        suffix += 1;
    }

    let mut nodes = graph
        .nodes
        .iter()
        .map(|node| match node {
            VoiceGraphNodeV1::Ingress { id } => VoiceAuthoringNodeV2::Ingress { id: id.clone() },
            VoiceGraphNodeV1::Vad {
                id,
                provider,
                parameters,
            } => VoiceAuthoringNodeV2::Vad {
                id: id.clone(),
                provider: provider.clone(),
                parameters: parameters.clone(),
            },
            VoiceGraphNodeV1::Stt {
                id,
                provider,
                parameters,
            } => VoiceAuthoringNodeV2::Stt {
                id: id.clone(),
                provider: provider.clone(),
                parameters: parameters.clone(),
            },
            VoiceGraphNodeV1::Llm {
                id,
                provider,
                parameters,
            } => VoiceAuthoringNodeV2::Llm {
                id: id.clone(),
                provider: provider.clone(),
                parameters: parameters.clone(),
            },
            VoiceGraphNodeV1::Tts {
                id,
                provider,
                parameters,
            } => VoiceAuthoringNodeV2::Tts {
                id: id.clone(),
                provider: provider.clone(),
                parameters: parameters.clone(),
            },
            VoiceGraphNodeV1::Egress { id } => VoiceAuthoringNodeV2::Egress { id: id.clone() },
        })
        .collect::<Vec<_>>();
    nodes.push(VoiceAuthoringNodeV2::SystemPrompt {
        id: VoiceGraphNodeId::new(&prompt_id),
        prompt: system_instruction.clone(),
    });

    let llm_id = graph.nodes.iter().find_map(|node| match node {
        VoiceGraphNodeV1::Llm { id, .. } => Some(id.as_str()),
        _ => None,
    });
    let mut edges = graph
        .edges
        .iter()
        .map(|edge| {
            let source_port = v2_output_port_for_v1_node(&graph.nodes, &edge.from);
            let target_port = v2_input_port_for_v1_node(&graph.nodes, &edge.to);
            VoiceAuthoringEdgeV2 {
                id: VoiceGraphEdgeId::new(format!(
                    "edge-{}-{}",
                    edge.from.as_str(),
                    edge.to.as_str()
                )),
                from: VoicePortRef {
                    node_id: edge.from.clone(),
                    port_id: source_port.to_string(),
                },
                to: VoicePortRef {
                    node_id: edge.to.clone(),
                    port_id: target_port.to_string(),
                },
                capacity: edge.capacity,
            }
        })
        .collect::<Vec<_>>();
    if let Some(llm_id) = llm_id {
        edges.push(VoiceAuthoringEdgeV2 {
            id: VoiceGraphEdgeId::new(format!("edge-{prompt_id}-{llm_id}-system-prompt")),
            from: VoicePortRef::new(&prompt_id, "prompt"),
            to: VoicePortRef::new(llm_id, "system_prompt"),
            capacity: None,
        });
    }

    Ok(VoiceAgentConfigEnvelopeV2::graph(VoiceAuthoringGraphV2 {
        nodes,
        edges,
        turn_strategy: graph.turn_strategy.clone(),
    }))
}

fn v2_output_port_for_v1_node(nodes: &[VoiceGraphNodeV1], id: &VoiceGraphNodeId) -> &'static str {
    match nodes.iter().find(|node| node.id() == id) {
        Some(VoiceGraphNodeV1::Ingress { .. })
        | Some(VoiceGraphNodeV1::Vad { .. })
        | Some(VoiceGraphNodeV1::Tts { .. }) => "audio",
        Some(VoiceGraphNodeV1::Stt { .. }) | Some(VoiceGraphNodeV1::Llm { .. }) => "text",
        _ => "unknown",
    }
}

fn v2_input_port_for_v1_node(nodes: &[VoiceGraphNodeV1], id: &VoiceGraphNodeId) -> &'static str {
    match nodes.iter().find(|node| node.id() == id) {
        Some(VoiceGraphNodeV1::Vad { .. })
        | Some(VoiceGraphNodeV1::Stt { .. })
        | Some(VoiceGraphNodeV1::Egress { .. }) => "audio",
        Some(VoiceGraphNodeV1::Llm { .. }) | Some(VoiceGraphNodeV1::Tts { .. }) => "text",
        _ => "unknown",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceConfigIssue {
    pub path: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceProviderRole {
    Vad,
    Stt,
    Llm,
    Tts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceProviderModelDescriptor {
    pub provider: VoiceProviderRef,
    pub role: VoiceProviderRole,
    pub speech_activity: bool,
    pub provider_managed_turns: bool,
    pub stt_endpointing: bool,
    pub available_for_new_configs: bool,
    pub deprecated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceGraphNodeRole {
    Ingress,
    Vad,
    Stt,
    SystemPrompt,
    Llm,
    Tts,
    Egress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceNodeExecutionKind {
    Endpoint,
    Processor,
    Configuration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoicePortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoicePortValueType {
    Audio,
    Text,
    SystemPrompt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoicePortDescriptor {
    pub id: String,
    pub label: String,
    pub direction: VoicePortDirection,
    pub value_type: VoicePortValueType,
    pub required: bool,
    pub max_connections: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceParameterValueType {
    String,
    Boolean,
    Integer,
    Number,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceParameterControl {
    Text,
    MultilineText,
    Boolean,
    Integer,
    Number,
    Duration,
    ModelSelect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum VoiceParameterApplicability {
    All,
    Providers { providers: Vec<VoiceProviderRef> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceParameterDescriptor {
    pub key: String,
    pub label: String,
    pub value_type: VoiceParameterValueType,
    pub control: VoiceParameterControl,
    pub default: serde_json::Value,
    pub minimum: Option<serde_json::Value>,
    pub maximum: Option<serde_json::Value>,
    pub step: Option<serde_json::Value>,
    pub unit: Option<String>,
    pub advanced: bool,
    pub nullable: bool,
    pub supported: bool,
    pub unavailable_reason: Option<String>,
    pub applicability: VoiceParameterApplicability,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceGraphNodeDescriptor {
    pub role: VoiceGraphNodeRole,
    pub required: bool,
    pub max_instances: u8,
    #[serde(default)]
    pub type_id: String,
    #[serde(default = "default_descriptor_version")]
    pub version: u32,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default = "default_execution_kind")]
    pub execution_kind: VoiceNodeExecutionKind,
    #[serde(default)]
    pub inputs: Vec<VoicePortDescriptor>,
    #[serde(default)]
    pub outputs: Vec<VoicePortDescriptor>,
    #[serde(default)]
    pub parameters: Vec<VoiceParameterDescriptor>,
}

fn default_descriptor_version() -> u32 {
    1
}

fn default_execution_kind() -> VoiceNodeExecutionKind {
    VoiceNodeExecutionKind::Processor
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceAgentBuilderCatalog {
    pub catalog_version: u32,
    pub config_schema_version: u32,
    pub compiler_version: u32,
    /// Controls new graph mutations only; immutable graph revisions may still execute.
    #[serde(default)]
    pub graph_creation_enabled: bool,
    pub nodes: Vec<VoiceGraphNodeDescriptor>,
    pub providers: Vec<VoiceProviderModelDescriptor>,
    pub supported_turn_strategies: Vec<VoiceGraphTurnStrategyV1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct ValidateVoiceAgentConfigRequest {
    pub config: VoiceAgentConfigEnvelopeV1,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct ValidateVoiceAgentConfigResponse {
    pub valid: bool,
    pub normalized_config: Option<VoiceAgentConfigEnvelopeV1>,
    pub issues: Vec<VoiceConfigIssue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct ValidateVoiceAuthoringConfigRequestV2 {
    pub config: VoiceAgentConfigEnvelopeV2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct ValidateVoiceAuthoringConfigResponseV2 {
    pub valid: bool,
    pub normalized_config: Option<VoiceAgentConfigEnvelopeV2>,
    /// Executable graph produced by the authoritative compiler. Authoring
    /// clients persist the v2 document locally while the current lifecycle
    /// endpoints continue to store this normalized runtime envelope.
    #[serde(default)]
    pub executable_config: Option<VoiceAgentConfigEnvelopeV1>,
    pub issues: Vec<VoiceConfigIssue>,
}

impl VoiceGraphConfigV1 {
    pub const MAX_NODES: usize = 6;
    pub const MAX_EDGES: usize = 5;
    pub const MAX_EDGE_CAPACITY: u16 = 256;

    /// Validates the constrained version-1 voice graph without consulting a
    /// provider catalog. Issues are returned in deterministic discovery order.
    pub fn validate_structure(&self) -> Vec<VoiceConfigIssue> {
        let mut issues = Vec::new();
        if self.nodes.len() > Self::MAX_NODES {
            issue(
                &mut issues,
                "graph.nodes",
                "too_many_nodes",
                format!("graph version 1 supports at most {} nodes", Self::MAX_NODES),
            );
        }
        if self.edges.len() > Self::MAX_EDGES {
            issue(
                &mut issues,
                "graph.edges",
                "too_many_edges",
                format!("graph version 1 supports at most {} edges", Self::MAX_EDGES),
            );
        }

        let mut ids = BTreeSet::new();
        let mut roles = BTreeMap::<VoiceGraphRole, Vec<&VoiceGraphNodeId>>::new();
        for (index, node) in self.nodes.iter().enumerate() {
            let path = format!("graph.nodes[{index}].id");
            validate_node_id(node.id(), &path, &mut issues);
            if !ids.insert(node.id().as_str()) {
                issue(
                    &mut issues,
                    path,
                    "duplicate_node_id",
                    format!("node ID '{}' is duplicated", node.id().as_str()),
                );
            }
            roles.entry(node.role()).or_default().push(node.id());
            validate_node_parameters(node, index, &mut issues);
        }

        for (role, expected) in [
            (VoiceGraphRole::Ingress, 1),
            (VoiceGraphRole::Stt, 1),
            (VoiceGraphRole::Llm, 1),
            (VoiceGraphRole::Tts, 1),
            (VoiceGraphRole::Egress, 1),
        ] {
            let actual = roles.get(&role).map_or(0, Vec::len);
            if actual != expected {
                issue(
                    &mut issues,
                    "graph.nodes",
                    "invalid_role_count",
                    format!(
                        "graph requires exactly one {} node; found {actual}",
                        role.name()
                    ),
                );
            }
        }

        let vad_count = roles.get(&VoiceGraphRole::Vad).map_or(0, Vec::len);
        let expected_vad = match self.turn_strategy {
            VoiceGraphTurnStrategyV1::Local | VoiceGraphTurnStrategyV1::Hybrid => 1,
            VoiceGraphTurnStrategyV1::ProviderManaged => 0,
        };
        if vad_count != expected_vad {
            issue(
                &mut issues,
                "graph.turn_strategy",
                "vad_strategy_mismatch",
                format!(
                    "{} turn strategy requires {expected_vad} VAD node; found {vad_count}",
                    self.turn_strategy.name()
                ),
            );
        }

        let mut edge_keys = BTreeSet::new();
        for (index, edge) in self.edges.iter().enumerate() {
            let path = format!("graph.edges[{index}]");
            if edge.from == edge.to {
                issue(
                    &mut issues,
                    format!("{path}.to"),
                    "self_edge",
                    "an edge cannot connect a node to itself",
                );
            }
            if !ids.contains(edge.from.as_str()) {
                issue(
                    &mut issues,
                    format!("{path}.from"),
                    "missing_edge_source",
                    format!("source node '{}' does not exist", edge.from.as_str()),
                );
            }
            if !ids.contains(edge.to.as_str()) {
                issue(
                    &mut issues,
                    format!("{path}.to"),
                    "missing_edge_target",
                    format!("target node '{}' does not exist", edge.to.as_str()),
                );
            }
            if !edge_keys.insert((edge.from.as_str(), edge.to.as_str(), edge.route)) {
                issue(
                    &mut issues,
                    path.clone(),
                    "duplicate_edge",
                    "the same routed edge is declared more than once",
                );
            }
            if edge.capacity.is_some_and(|capacity| {
                capacity == 0 || capacity > VoiceGraphConfigV1::MAX_EDGE_CAPACITY
            }) {
                issue(
                    &mut issues,
                    format!("{path}.capacity"),
                    "capacity_out_of_range",
                    format!(
                        "edge capacity must be between 1 and {}",
                        VoiceGraphConfigV1::MAX_EDGE_CAPACITY
                    ),
                );
            }
        }

        if let Some(expected_path) = expected_linear_path(&roles, expected_vad == 1) {
            let expected_edges = expected_path
                .windows(2)
                .map(|pair| {
                    let route = if pair[0].0 == VoiceGraphRole::Tts {
                        VoiceGraphEdgeRoute::AssistantOutput
                    } else {
                        VoiceGraphEdgeRoute::Data
                    };
                    (pair[0].1.as_str(), pair[1].1.as_str(), route)
                })
                .collect::<BTreeSet<_>>();
            let actual_edges = self
                .edges
                .iter()
                .map(|edge| (edge.from.as_str(), edge.to.as_str(), edge.route))
                .collect::<BTreeSet<_>>();
            if actual_edges != expected_edges {
                issue(
                    &mut issues,
                    "graph.edges",
                    "unsupported_topology",
                    "graph version 1 must be one linear ingress → [vad] → stt → llm → tts → egress path",
                );
            }
        }

        issues
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum VoiceGraphRole {
    Ingress,
    Vad,
    Stt,
    Llm,
    Tts,
    Egress,
}

impl VoiceGraphRole {
    fn name(self) -> &'static str {
        match self {
            Self::Ingress => "ingress",
            Self::Vad => "vad",
            Self::Stt => "stt",
            Self::Llm => "llm",
            Self::Tts => "tts",
            Self::Egress => "egress",
        }
    }
}

impl VoiceGraphNodeV1 {
    fn role(&self) -> VoiceGraphRole {
        match self {
            Self::Ingress { .. } => VoiceGraphRole::Ingress,
            Self::Vad { .. } => VoiceGraphRole::Vad,
            Self::Stt { .. } => VoiceGraphRole::Stt,
            Self::Llm { .. } => VoiceGraphRole::Llm,
            Self::Tts { .. } => VoiceGraphRole::Tts,
            Self::Egress { .. } => VoiceGraphRole::Egress,
        }
    }
}

impl VoiceGraphTurnStrategyV1 {
    fn name(&self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::ProviderManaged => "provider-managed",
            Self::Hybrid => "hybrid",
        }
    }
}

fn expected_linear_path<'a>(
    roles: &'a BTreeMap<VoiceGraphRole, Vec<&'a VoiceGraphNodeId>>,
    with_vad: bool,
) -> Option<Vec<(VoiceGraphRole, &'a VoiceGraphNodeId)>> {
    let mut path = Vec::new();
    for role in [
        VoiceGraphRole::Ingress,
        VoiceGraphRole::Vad,
        VoiceGraphRole::Stt,
        VoiceGraphRole::Llm,
        VoiceGraphRole::Tts,
        VoiceGraphRole::Egress,
    ] {
        if role == VoiceGraphRole::Vad && !with_vad {
            continue;
        }
        let nodes = roles.get(&role)?;
        if nodes.len() != 1 {
            return None;
        }
        path.push((role, nodes[0]));
    }
    Some(path)
}

fn validate_node_id(id: &VoiceGraphNodeId, path: &str, issues: &mut Vec<VoiceConfigIssue>) {
    let value = id.as_str();
    let valid = (1..=64).contains(&value.len())
        && value
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    if !valid {
        issue(
            issues,
            path,
            "invalid_node_id",
            "node IDs must be 1–64 ASCII characters, start with a letter, and contain only letters, digits, '_' or '-'",
        );
    }
}

fn validate_node_parameters(
    node: &VoiceGraphNodeV1,
    index: usize,
    issues: &mut Vec<VoiceConfigIssue>,
) {
    let path = format!("graph.nodes[{index}]");
    let provider = match node {
        VoiceGraphNodeV1::Vad {
            provider,
            parameters,
            ..
        } => {
            validate_unit_interval(
                parameters.confidence_threshold,
                &format!("{path}.parameters.confidence_threshold"),
                issues,
            );
            validate_range(
                parameters.start_ms,
                10,
                5_000,
                &format!("{path}.parameters.start_ms"),
                issues,
            );
            validate_range(
                parameters.stop_ms,
                10,
                5_000,
                &format!("{path}.parameters.stop_ms"),
                issues,
            );
            validate_unit_interval(
                parameters.min_energy,
                &format!("{path}.parameters.min_energy"),
                issues,
            );
            Some(provider)
        }
        VoiceGraphNodeV1::Stt {
            provider,
            parameters,
            ..
        } => {
            if let Some(language) = parameters.language.as_deref()
                && (language.is_empty()
                    || language.len() > 32
                    || !language
                        .bytes()
                        .all(|byte| byte.is_ascii_alphabetic() || byte == b'-'))
            {
                issue(
                    issues,
                    format!("{path}.parameters.language"),
                    "invalid_language",
                    "language must be a 1–32 character ASCII language tag",
                );
            }
            validate_range(
                parameters.endpointing_ms,
                50,
                10_000,
                &format!("{path}.parameters.endpointing_ms"),
                issues,
            );
            validate_unit_interval(
                parameters.eot_threshold,
                &format!("{path}.parameters.eot_threshold"),
                issues,
            );
            validate_unit_interval(
                parameters.eager_eot_threshold,
                &format!("{path}.parameters.eager_eot_threshold"),
                issues,
            );
            if let (Some(eager), Some(confirmed)) =
                (parameters.eager_eot_threshold, parameters.eot_threshold)
                && eager > confirmed
            {
                issue(
                    issues,
                    format!("{path}.parameters.eager_eot_threshold"),
                    "invalid_threshold_order",
                    "eager EOT threshold cannot exceed confirmed EOT threshold",
                );
            }
            validate_range(
                parameters.eot_timeout_ms,
                100,
                30_000,
                &format!("{path}.parameters.eot_timeout_ms"),
                issues,
            );
            Some(provider)
        }
        VoiceGraphNodeV1::Llm {
            provider,
            parameters,
            ..
        } => {
            validate_float_range(
                parameters.temperature,
                0.0,
                2.0,
                &format!("{path}.parameters.temperature"),
                issues,
            );
            validate_range(
                parameters.max_output_tokens,
                1,
                65_536,
                &format!("{path}.parameters.max_output_tokens"),
                issues,
            );
            Some(provider)
        }
        VoiceGraphNodeV1::Tts {
            provider,
            parameters,
            ..
        } => {
            validate_range(
                parameters.first_chunk_min_chars,
                1,
                512,
                &format!("{path}.parameters.first_chunk_min_chars"),
                issues,
            );
            Some(provider)
        }
        VoiceGraphNodeV1::Ingress { .. } | VoiceGraphNodeV1::Egress { .. } => None,
    };

    if let Some(provider) = provider {
        for (field, value, max_len) in [
            ("provider", provider.provider.as_str(), 64),
            ("model", provider.model.as_str(), 128),
        ] {
            if value.is_empty()
                || value.len() > max_len
                || value.chars().any(char::is_whitespace)
                || value.contains("://")
            {
                issue(
                    issues,
                    format!("{path}.provider.{field}"),
                    "invalid_provider_reference",
                    format!(
                        "{field} must be non-empty, at most {max_len} characters, contain no whitespace, and not be a URL"
                    ),
                );
            }
        }
    }
}

fn validate_unit_interval(value: Option<f64>, path: &str, issues: &mut Vec<VoiceConfigIssue>) {
    validate_float_range(value, 0.0, 1.0, path, issues);
}

fn validate_float_range(
    value: Option<f64>,
    minimum: f64,
    maximum: f64,
    path: &str,
    issues: &mut Vec<VoiceConfigIssue>,
) {
    if value.is_some_and(|value| !value.is_finite() || value < minimum || value > maximum) {
        issue(
            issues,
            path,
            "parameter_out_of_range",
            format!("value must be finite and between {minimum} and {maximum}"),
        );
    }
}

fn validate_range<T>(
    value: Option<T>,
    minimum: T,
    maximum: T,
    path: &str,
    issues: &mut Vec<VoiceConfigIssue>,
) where
    T: Copy + PartialOrd + std::fmt::Display,
{
    if value.is_some_and(|value| value < minimum || value > maximum) {
        issue(
            issues,
            path,
            "parameter_out_of_range",
            format!("value must be between {minimum} and {maximum}"),
        );
    }
}

fn issue(
    issues: &mut Vec<VoiceConfigIssue>,
    path: impl Into<String>,
    code: impl Into<String>,
    message: impl Into<String>,
) {
    issues.push(VoiceConfigIssue {
        path: path.into(),
        code: code.into(),
        message: message.into(),
    });
}

// ---------------------------------------------------------------------------
// Public lifecycle enums
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceAgentStatus {
    Draft,
    Active,
    Archived,
    /// A value a newer server sent that this release doesn't know
    /// (feature `forward-compat`; README, "Compatibility").
    #[cfg(feature = "forward-compat")]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceDeploymentEnvironment {
    Development,
    Staging,
    Production,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceDeploymentStatus {
    Pending,
    Active,
    Disabled,
    Failed,
    /// A value a newer server sent that this release doesn't know
    /// (feature `forward-compat`; README, "Compatibility").
    #[cfg(feature = "forward-compat")]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceSessionStatus {
    Reserved,
    Connecting,
    Running,
    Completed,
    Failed,
    Expired,
    Rejected,
    /// A value a newer server sent that this release doesn't know
    /// (feature `forward-compat`; README, "Compatibility").
    #[cfg(feature = "forward-compat")]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceCredentialKind {
    Session,
    ApiKey,
    Dev,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VoiceAudioFormat {
    Pcm16Mono16k,
}

// ---------------------------------------------------------------------------
// Resource DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceAccountSummary {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: AccountId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceAgent {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: VoiceAgentId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub account_id: AccountId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub creator_id: UserId,
    pub name: String,
    pub description: Option<String>,
    pub draft_config: VoiceAgentConfigEnvelopeV1,
    pub draft_version: i64,
    pub status: VoiceAgentStatus,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceAgentRevision {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: VoiceAgentRevisionId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub agent_id: VoiceAgentId,
    pub revision_number: i64,
    pub schema_version: i32,
    pub compiler_version: i32,
    pub config: VoiceAgentConfigEnvelopeV1,
    pub config_sha256: String,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub created_by: UserId,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceDeployment {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: VoiceDeploymentId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub account_id: AccountId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub agent_id: VoiceAgentId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub revision_id: VoiceAgentRevisionId,
    pub environment: VoiceDeploymentEnvironment,
    pub status: VoiceDeploymentStatus,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub created_by: UserId,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceSession {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: VoiceSessionId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub account_id: AccountId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub user_id: UserId,
    pub credential_kind: VoiceCredentialKind,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub agent_id: Option<VoiceAgentId>,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub revision_id: Option<VoiceAgentRevisionId>,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub deployment_id: Option<VoiceDeploymentId>,
    pub config_mode: VoiceAgentConfigMode,
    pub recipe_id: Option<String>,
    pub runtime_label: String,
    pub config_sha256: Option<String>,
    pub plan_schema_version: i32,
    pub compiler_version: i32,
    pub status: VoiceSessionStatus,
    pub reserved_at: String,
    pub reservation_expires_at: String,
    pub claimed_at: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub termination_reason: Option<String>,
}

// ---------------------------------------------------------------------------
// Request/response envelopes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct CreateVoiceAgentRequest {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub account_id: AccountId,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub project_id: Option<ProjectId>,
    pub name: String,
    pub description: Option<String>,
    pub draft_config: VoiceAgentConfigEnvelopeV1,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct UpdateVoiceAgentDraftRequest {
    pub expected_draft_version: i64,
    pub name: String,
    pub description: Option<String>,
    pub draft_config: VoiceAgentConfigEnvelopeV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PublishVoiceAgentRevisionRequest {
    pub expected_draft_version: i64,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PublishVoiceAgentRevisionResponse {
    pub revision: VoiceAgentRevision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct CreateVoiceDeploymentRequest {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub account_id: AccountId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub agent_id: VoiceAgentId,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub revision_id: VoiceAgentRevisionId,
    pub environment: VoiceDeploymentEnvironment,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateVoiceDeploymentResponse {
    pub deployment: VoiceDeployment,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct VoiceSessionClient {
    pub protocol_version: u32,
    pub audio_format: VoiceAudioFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct CreateVoiceSessionRequest {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub deployment_id: VoiceDeploymentId,
    pub idempotency_key: String,
    pub client: VoiceSessionClient,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateVoiceSessionResponse {
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub session_id: VoiceSessionId,
    pub websocket_url: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceAgentListResponse {
    pub agents: Vec<VoiceAgent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceAccountListResponse {
    pub accounts: Vec<VoiceAccountSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VoiceAgentRevisionListResponse {
    pub revisions: Vec<VoiceAgentRevision>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SessionId, SvIdTag, UserId};

    fn raw_id(tag: u16, sequence: i64) -> crate::RawId {
        crate::RawId::from_parts(1, false, tag, sequence as u64).expect("valid voice fixture")
    }

    #[test]
    fn voice_tags_are_the_reserved_values() {
        assert_eq!(SvIdTag::VoiceAgentId as u16, 24);
        assert_eq!(SvIdTag::VoiceAgentRevisionId as u16, 25);
        assert_eq!(SvIdTag::VoiceDeploymentId as u16, 26);
        assert_eq!(SvIdTag::VoiceSessionId as u16, 27);
    }

    #[test]
    fn typed_voice_ids_serialize_as_human_readable_strings() {
        let ids = [
            VoiceAgentId(raw_id(24, 1)).to_str(),
            VoiceAgentRevisionId(raw_id(25, 2)).to_str(),
            VoiceDeploymentId(raw_id(26, 3)).to_str(),
            VoiceSessionId(raw_id(27, 4)).to_str(),
        ];

        let json = serde_json::to_value((
            VoiceAgentId(raw_id(24, 1)),
            VoiceAgentRevisionId(raw_id(25, 2)),
            VoiceDeploymentId(raw_id(26, 3)),
            VoiceSessionId(raw_id(27, 4)),
        ))
        .expect("voice IDs should serialize");

        assert_eq!(json, serde_json::json!([ids[0], ids[1], ids[2], ids[3]]));
    }

    #[test]
    fn voice_session_rejects_login_session_and_user_tags() {
        let wrong_ids = [
            serde_json::to_string(&SessionId(raw_id(SvIdTag::SessionId as u16, 1)))
                .expect("login session ID should serialize"),
            serde_json::to_string(&UserId(raw_id(SvIdTag::UserId as u16, 2)))
                .expect("user ID should serialize"),
        ];

        for encoded in wrong_ids {
            let error = serde_json::from_str::<VoiceSessionId>(&encoded)
                .expect_err("a non-voice ID must not deserialize as a voice session ID");
            assert!(error.to_string().contains("expected 27"));
        }
    }

    #[test]
    fn recipe_config_round_trips_and_rejects_unknown_fields() {
        let config = VoiceAgentConfigEnvelopeV1::recipe(
            "nova-silero",
            "Answer conversationally and concisely.",
        );
        assert_eq!(
            serde_json::to_string(&config).expect("recipe config should serialize"),
            r#"{"schema_version":1,"mode":"recipe","recipe_id":"nova-silero","system_instruction":"Answer conversationally and concisely.","advanced_config":{}}"#
        );
        let json = serde_json::to_value(&config).expect("config should serialize");
        let decoded: VoiceAgentConfigEnvelopeV1 =
            serde_json::from_value(json.clone()).expect("config should deserialize");
        assert_eq!(decoded, config);

        let mut invalid = json;
        invalid
            .as_object_mut()
            .expect("config should be an object")
            .insert("temperatur".to_string(), serde_json::json!(0.5));
        assert!(serde_json::from_value::<VoiceAgentConfigEnvelopeV1>(invalid).is_err());
    }

    #[test]
    fn graph_config_round_trips_with_strict_typed_nodes() {
        let config = VoiceAgentConfigEnvelopeV1::graph("Be helpful", provider_managed_graph());
        let json = serde_json::to_value(&config).expect("graph config should serialize");
        assert_eq!(json["mode"], "graph");
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["graph"]["nodes"][1]["type"], "stt");
        assert_eq!(
            serde_json::from_value::<VoiceAgentConfigEnvelopeV1>(json.clone())
                .expect("graph config should deserialize"),
            config
        );

        let mut unknown_node_field = json;
        unknown_node_field["graph"]["nodes"][1]["api_key"] = serde_json::json!("secret");
        assert!(
            serde_json::from_value::<VoiceAgentConfigEnvelopeV1>(unknown_node_field).is_err(),
            "typed graph nodes must reject credential-shaped unknown fields"
        );
    }

    #[test]
    fn graph_v1_migration_preserves_nodes_and_adds_stable_prompt_connection() {
        let v1 = VoiceAgentConfigEnvelopeV1::graph("Be helpful", provider_managed_graph());
        let first = migrate_graph_v1_to_v2(&v1).expect("graph should migrate");
        let second = migrate_graph_v1_to_v2(&v1).expect("migration should be deterministic");
        assert_eq!(first, second);

        let graph = first.graph_ref();
        assert_eq!(graph.nodes.len(), 6);
        assert_eq!(graph.edges.len(), 5);
        assert!(graph.nodes.iter().any(|node| matches!(
            node,
            VoiceAuthoringNodeV2::SystemPrompt { prompt, .. } if prompt == "Be helpful"
        )));
        assert!(
            graph.edges.iter().any(|edge| {
                edge.from.port_id == "prompt" && edge.to.port_id == "system_prompt"
            })
        );
    }

    #[test]
    fn v2_authoring_contract_round_trips_strictly() {
        let v1 = VoiceAgentConfigEnvelopeV1::graph("Be helpful", provider_managed_graph());
        let config = migrate_graph_v1_to_v2(&v1).unwrap();
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["schema_version"], 2);
        assert_eq!(json["mode"], "graph");
        assert_eq!(
            serde_json::from_value::<VoiceAgentConfigEnvelopeV2>(json.clone()).unwrap(),
            config
        );

        let mut invalid = json;
        invalid["graph"]["nodes"][0]["runtime_processor"] = serde_json::json!("secret");
        assert!(serde_json::from_value::<VoiceAgentConfigEnvelopeV2>(invalid).is_err());
    }

    #[test]
    fn graph_structure_accepts_only_the_supported_linear_shape() {
        let graph = provider_managed_graph();
        assert_eq!(graph.validate_structure(), Vec::<VoiceConfigIssue>::new());

        let mut branched = graph.clone();
        branched.edges.push(VoiceGraphEdgeV1 {
            from: VoiceGraphNodeId::new("input"),
            to: VoiceGraphNodeId::new("brain"),
            route: VoiceGraphEdgeRoute::Data,
            capacity: None,
        });
        assert!(
            branched
                .validate_structure()
                .iter()
                .any(|issue| issue.code == "unsupported_topology")
        );

        let mut mismatched_vad = graph;
        mismatched_vad.turn_strategy = VoiceGraphTurnStrategyV1::Local;
        assert!(
            mismatched_vad
                .validate_structure()
                .iter()
                .any(|issue| issue.code == "vad_strategy_mismatch")
        );
    }

    #[test]
    fn graph_structure_rejects_invalid_ids_references_and_parameters() {
        let mut graph = provider_managed_graph();
        let VoiceGraphNodeV1::Llm { parameters, .. } = &mut graph.nodes[2] else {
            panic!("fixture LLM node moved");
        };
        parameters.temperature = Some(f64::INFINITY);
        graph.edges[0].to = VoiceGraphNodeId::new("missing node");
        let issues = graph.validate_structure();

        assert!(
            issues
                .iter()
                .any(|issue| issue.code == "parameter_out_of_range")
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.code == "missing_edge_target")
        );
    }

    fn provider_managed_graph() -> VoiceGraphConfigV1 {
        VoiceGraphConfigV1 {
            nodes: vec![
                VoiceGraphNodeV1::Ingress {
                    id: VoiceGraphNodeId::new("input"),
                },
                VoiceGraphNodeV1::Stt {
                    id: VoiceGraphNodeId::new("transcriber"),
                    provider: VoiceProviderRef::new("deepgram", "flux-general-en"),
                    parameters: VoiceSttParametersV1::default(),
                },
                VoiceGraphNodeV1::Llm {
                    id: VoiceGraphNodeId::new("brain"),
                    provider: VoiceProviderRef::new("gemini", "gemini-3.1-flash-lite"),
                    parameters: VoiceLlmParametersV1::default(),
                },
                VoiceGraphNodeV1::Tts {
                    id: VoiceGraphNodeId::new("speaker"),
                    provider: VoiceProviderRef::new("deepgram", "aura-asteria-en"),
                    parameters: VoiceTtsParametersV1::default(),
                },
                VoiceGraphNodeV1::Egress {
                    id: VoiceGraphNodeId::new("output"),
                },
            ],
            edges: vec![
                VoiceGraphEdgeV1 {
                    from: VoiceGraphNodeId::new("input"),
                    to: VoiceGraphNodeId::new("transcriber"),
                    route: VoiceGraphEdgeRoute::Data,
                    capacity: None,
                },
                VoiceGraphEdgeV1 {
                    from: VoiceGraphNodeId::new("transcriber"),
                    to: VoiceGraphNodeId::new("brain"),
                    route: VoiceGraphEdgeRoute::Data,
                    capacity: None,
                },
                VoiceGraphEdgeV1 {
                    from: VoiceGraphNodeId::new("brain"),
                    to: VoiceGraphNodeId::new("speaker"),
                    route: VoiceGraphEdgeRoute::Data,
                    capacity: None,
                },
                VoiceGraphEdgeV1 {
                    from: VoiceGraphNodeId::new("speaker"),
                    to: VoiceGraphNodeId::new("output"),
                    route: VoiceGraphEdgeRoute::AssistantOutput,
                    capacity: None,
                },
            ],
            turn_strategy: VoiceGraphTurnStrategyV1::ProviderManaged,
        }
    }

    #[test]
    fn websocket_route_uses_the_human_readable_session_id() {
        let id = VoiceSessionId(raw_id(27, 5));
        assert_eq!(
            routes::websocket(id),
            format!("/api/v1/voice/ws?session_id={}", id.to_str())
        );
    }
}
