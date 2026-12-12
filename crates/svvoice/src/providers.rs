use async_trait::async_trait;

use crate::{VoiceError, ids::TurnId};
use tokio_util::sync::CancellationToken;

/// A thin adapter trait for LLM providers.
/// LLM providers consume STT TextDeltas and stream text back to TTS.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Generates a response stream, emitting text deltas back into the pipeline.
    /// If the `cancellation` token fires, the underlying network stream should be
    /// aborted to save resources.
    async fn generate_response(
        &self,
        turn_id: &TurnId,
        prompt: &str,
        cancellation: &CancellationToken,
    ) -> Result<(), VoiceError>;
}
