//! `svvoice` — product-agnostic contracts for a low-latency voice runtime.
//!
//! This crate starts with the stable grammar shared by all future runtimes:
//! typed IDs, epochs, timestamps, descriptor-only audio references, frames,
//! events, commands, and serializable configuration.
//!
//! Core contracts deliberately contain no Tokio, no wasm-bindgen, no Leptos,
//! no browser APIs, and no product-specific UI logic.

pub mod audio;
pub mod buffer;
pub mod cancellation;
pub mod channel;
pub mod command;
pub mod config;
pub mod conversation;
pub mod epoch;
pub mod error;
pub mod event;
pub mod frame;
pub mod ids;
pub mod observability;
pub mod plan;
pub mod processor;
pub mod protocol;
pub mod providers;
pub mod runtime;
pub mod scheduler;
pub mod time;
pub mod topology;

pub use audio::{
    AudioDirection, AudioFormat, AudioFrameRef, AudioFrameShape, AudioSource, SampleFormat,
    SampleRange,
};
pub use buffer::{
    AudioBufferStats, AudioBufferStore, AudioReadLease, AudioReadSamples, AudioWriteLease,
    AudioWriteSamples, MemoryAudioBufferStore,
};
pub use cancellation::{CancellationReason, CancellationSource, CancellationToken, Cancelled};
pub use channel::{
    BoundedQueueStats, BoundedReceiver, BoundedSender, ProcessorControlHandle, ProcessorInbox,
    ProcessorInboxFrame, RecvError, SendError, SendOrCancelError, TryRecvError, TrySendError,
    bounded_channel, send_or_cancel,
};
pub use command::{InputMuteState, OutputMuteState, VoiceCommand};
pub use config::{
    AdvancedLlmConfig, AdvancedSttConfig, AdvancedTtsConfig, AdvancedVoiceConfig, AudioConfig,
    ChannelCapacityConfig, EndpointingConfig, ProviderCapabilities, ProviderRef, ProviderTopology,
    SessionConfig, TurnStrategy, VadConfig, VoiceRecipeCatalog, VoiceRecipeDescriptor,
    VoiceSessionRecipe, VoiceTurnStrategyKind,
};
pub use conversation::{
    AssistantDiscardReason, ConversationConfig, ConversationConfigError, ConversationLedger,
    ConversationMessage, ConversationRole, ConversationSnapshot, GenerationOwner, LedgerOutcome,
    LlmConversationRequest,
};
pub use epoch::{EpochManager, EpochTransition};
pub use error::{VoiceError, VoiceErrorKind};
pub use event::{
    AssistantState, EnvironmentIssue, SessionLifecycleState, SpeechStopReason, TranscriptCommit,
    TurnDiscardReason, TurnLifecycleState, VoiceEvent,
};
pub use frame::{
    AssistantOutputEndReason, ControlFrame, DataFrame, FrameRoute, FrameSource, SystemFrame,
    TextRole, ToolCall, ToolResult, TurnSignal, VoiceFrame,
};
pub use ids::{
    BufferId, ConversationId, Epoch, FrameSeq, NodeId, ProviderSessionId, ProviderTurnId,
    SessionId, SpeechSegmentId, ToolCallId, TurnId,
};
pub use observability::{
    BargeInObservation, ClientOutputObservation, ObservationContext, OutputPlaybackCompleted,
    OutputPlaybackReset, OutputPlaybackStarted, OutputQueueLocation, OutputQueueStats,
    ProviderHealthSnapshot, ProviderRole, ProviderState, ProviderStateChanged,
    TurnDiscardedObservation, TurnLatencyDurations, TurnLatencyMilestones, TurnLatencySummary,
    VoiceObservabilityEvent, nearest_rank_percentile,
};
pub use plan::{
    EXECUTABLE_PLAN_COMPILER_VERSION, RESOLVED_VOICE_PLAN_SCHEMA_V2, ResolvedPlanSource,
    ResolvedVoiceNodeBindings, ResolvedVoicePlanV2,
};
pub use processor::{
    FrameProcessor, ProcessorCapabilities, ProcessorContext, ProcessorContextPorts,
    ProcessorEventSink,
};
pub use protocol::{
    MediaOutput, MediaOutputCapabilities, MediaOutputFrame, OutputResetReason, VoiceCaptureConfig,
    VoiceClientMessage, VoiceServerMessage,
};
pub use scheduler::{Scheduler, SchedulerConfig, SchedulerStateSnapshot, SchedulerStatus};
pub use time::{VoiceDuration, VoiceInstant};
pub use topology::{EdgeRoute, EdgeSpec, NodeKind, NodeSpec, PipelineTopology};
