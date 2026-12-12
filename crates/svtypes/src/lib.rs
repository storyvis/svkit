//! `svtypes`: the StoryVis platform's client contract.
//!
//! Typed ids ([`SvIdTag`] and one newtype per tag, minted with [`mint`]) and
//! the wire types of the platform API that clients use. Module names follow
//! the API's route groups. Wire rules: README, "Compatibility".

pub mod auth;
pub mod collab;
pub mod decimal_i64;
pub mod drive;
pub mod entities;
pub mod error;
pub mod generation;
pub mod health;
pub mod media;
pub mod model_card;
pub mod pricing;
pub mod serving;
pub mod svid_tags;
pub mod tenancy;
pub mod user_error;
pub mod voice;

pub use auth::{
    ACCESS_TOKEN_MAX_AGE_SECS, AccountSelectionResponse, AccountSummary, AllowedCredential,
    AuthResponse, AuthUser, LocalCallbackRequest, LocalInitRequest, LocalInitResponse,
    LoginSession, MAX_SESSIONS_PER_USER, MeResponse, PasskeyCallbackRequest, PasskeyInitRequest,
    PasskeyInitResponse, PasskeyOptions, SESSION_COOKIE_NAME, SelectAccountRequest,
    SessionHandoffExchange, SessionHandoffRequest, SessionHandoffResponse,
};
pub use collab::*;
pub use entities::*;
pub use error::ApiErrorBody;
pub use generation::*;
pub use health::*;
pub use serving::{ServingCapabilities, ServingTask, SpeechVoices};
pub use svid_tags::*;
pub use voice::{
    CreateVoiceAgentRequest, CreateVoiceDeploymentRequest, CreateVoiceDeploymentResponse,
    CreateVoiceSessionRequest, CreateVoiceSessionResponse, PublishVoiceAgentRevisionRequest,
    PublishVoiceAgentRevisionResponse, UpdateVoiceAgentDraftRequest, VOICE_AGENT_CONFIG_SCHEMA_V1,
    VOICE_AGENT_CONFIG_SCHEMA_V2, VOICE_PROTOCOL_VERSION_V1, ValidateVoiceAgentConfigRequest,
    ValidateVoiceAgentConfigResponse, ValidateVoiceAuthoringConfigRequestV2,
    ValidateVoiceAuthoringConfigResponseV2, VoiceAccountListResponse, VoiceAccountSummary,
    VoiceAgent, VoiceAgentBuilderCatalog, VoiceAgentConfigEnvelopeV1, VoiceAgentConfigEnvelopeV2,
    VoiceAgentConfigMode, VoiceAgentListResponse, VoiceAgentRevision,
    VoiceAgentRevisionListResponse, VoiceAgentStatus, VoiceAudioFormat, VoiceAuthoringEdgeV2,
    VoiceAuthoringGraphV2, VoiceAuthoringNodeV2, VoiceConfigIssue, VoiceCredentialKind,
    VoiceDeployment, VoiceDeploymentEnvironment, VoiceDeploymentStatus, VoiceGraphConfigV1,
    VoiceGraphEdgeId, VoiceGraphEdgeRoute, VoiceGraphEdgeV1, VoiceGraphNodeDescriptor,
    VoiceGraphNodeId, VoiceGraphNodeRole, VoiceGraphNodeV1, VoiceGraphTurnStrategyV1,
    VoiceLlmParametersV1, VoiceNodeExecutionKind, VoiceParameterApplicability,
    VoiceParameterControl, VoiceParameterDescriptor, VoiceParameterValueType, VoicePortDescriptor,
    VoicePortDirection, VoicePortRef, VoicePortValueType, VoiceProviderModelDescriptor,
    VoiceProviderRef, VoiceProviderRole, VoiceSession, VoiceSessionClient, VoiceSessionStatus,
    VoiceSttParametersV1, VoiceTtsParametersV1, VoiceVadParametersV1, migrate_graph_v1_to_v2,
};
