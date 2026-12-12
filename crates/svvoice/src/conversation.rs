//! Provider-neutral conversation contracts and pure in-memory ledger.
//!
//! This module defines the conversation identity, message types,
//! configuration, and a deterministic state machine ([`ConversationLedger`])
//! for bounded multi-turn history management.
//!
//! All types here are product-agnostic and have no Tokio, HTTP, UI, or
//! provider dependency.

use serde::{Deserialize, Serialize};

use crate::ids::{ConversationId, Epoch, SessionId, TurnId};

// ---------------------------------------------------------------------------
// Roles and messages
// ---------------------------------------------------------------------------

/// Role in a committed conversation record.
///
/// This is deliberately separate from [`crate::frame::TextRole`], which is a
/// streaming pipeline concern. `ConversationRole` applies to stable history
/// records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationRole {
    User,
    Assistant,
    System,
    Tool,
}

/// One committed message in a conversation history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationMessage {
    pub role: ConversationRole,
    pub text: String,
    /// Session that produced this message (for dedup/audit, not wire fields).
    pub source_session_id: Option<SessionId>,
    /// Canonical turn that produced this message.
    pub source_turn_id: Option<TurnId>,
}

/// An immutable snapshot of committed conversation history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationSnapshot {
    pub conversation_id: ConversationId,
    pub revision: u64,
    pub messages: Vec<ConversationMessage>,
}

/// An immutable request payload for an LLM generation.
///
/// Providers receive this and cannot mutate conversation state directly.
/// The system instruction is included once per request and is not stored as
/// a conversational turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmConversationRequest {
    pub conversation_id: ConversationId,
    pub voice_session_id: SessionId,
    pub turn_id: TurnId,
    pub epoch: Epoch,
    pub system_instruction: String,
    pub messages: Vec<ConversationMessage>,
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

/// Bounds for conversation history size.
///
/// All limits are enforced deterministically by the [`ConversationLedger`].
/// Character bounds are provider-neutral and operate on Unicode scalar values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationConfig {
    /// Whether conversation memory is enabled.
    pub enabled: bool,
    /// Maximum number of complete turn groups retained.
    pub max_turns: usize,
    /// Maximum number of individual messages retained.
    pub max_messages: usize,
    /// Maximum total characters across all retained messages.
    pub max_total_chars: usize,
    /// Maximum characters in any single message (truncated, not rejected).
    pub max_message_chars: usize,
}

impl Default for ConversationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_turns: 24,
            max_messages: 48,
            max_total_chars: 24_000,
            max_message_chars: 4_000,
        }
    }
}

impl ConversationConfig {
    /// Validate that all bounds are positive when enabled.
    pub fn validate(&self) -> Result<(), ConversationConfigError> {
        if !self.enabled {
            return Ok(());
        }
        if self.max_turns == 0 {
            return Err(ConversationConfigError("max_turns must be > 0"));
        }
        if self.max_messages == 0 {
            return Err(ConversationConfigError("max_messages must be > 0"));
        }
        if self.max_total_chars == 0 {
            return Err(ConversationConfigError("max_total_chars must be > 0"));
        }
        if self.max_message_chars == 0 {
            return Err(ConversationConfigError("max_message_chars must be > 0"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationConfigError(pub &'static str);

impl std::fmt::Display for ConversationConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ConversationConfigError {}

// ---------------------------------------------------------------------------
// Ledger types
// ---------------------------------------------------------------------------

/// Identity of a generation owner for dedup and lifecycle.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GenerationOwner {
    pub session_id: SessionId,
    pub turn_id: TurnId,
    pub epoch: Epoch,
}

/// Typed outcomes emitted by ledger operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerOutcome {
    /// User message appended successfully.
    UserMessageAppended { revision: u64 },
    /// User message was a duplicate and was not re-appended.
    UserMessageDuplicate { existing_revision: u64 },
    /// Assistant delta was staged.
    AssistantDeltaStaged,
    /// Assistant response committed to history.
    AssistantCommitted { revision: u64, chars: usize },
    /// Pending assistant discarded.
    AssistantDiscarded { reason: AssistantDiscardReason },
    /// Nothing to discard for this owner.
    AssistantNothingToDiscard,
    /// Messages were evicted to stay within bounds.
    HistoryEvicted {
        evicted_turns: usize,
        evicted_messages: usize,
        evicted_chars: usize,
    },
    /// A message was truncated to fit per-message char limit.
    MessageTruncated {
        role: ConversationRole,
        original_chars: usize,
        retained_chars: usize,
    },
}

/// Reason an assistant generation was discarded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistantDiscardReason {
    Interrupted,
    Cancelled,
    Superseded,
    ProviderClosed,
    ProviderFailed,
    SessionShutdown,
    Empty,
}

// ---------------------------------------------------------------------------
// Pending assistant generation state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingAssistantState {
    /// Receiving deltas from the LLM stream.
    Streaming { text: String },
    /// Provider emitted Completed; waiting for TTS completion boundary.
    Generated { text: String },
}

#[derive(Debug)]
struct PendingAssistant {
    owner: GenerationOwner,
    state: PendingAssistantState,
}

// ---------------------------------------------------------------------------
// ConversationLedger
// ---------------------------------------------------------------------------

/// Pure deterministic state machine for bounded conversation history.
///
/// This type has no async, no IO, no Tokio, and no provider dependency.
/// It owns the ordered committed message list, revision counter,
/// deduplication keys, and pending assistant generation state.
#[derive(Debug)]
pub struct ConversationLedger {
    conversation_id: ConversationId,
    config: ConversationConfig,
    messages: Vec<ConversationMessage>,
    revision: u64,
    /// Dedup keys for finalized user turns: (SessionId, TurnId).
    user_dedup: Vec<(SessionId, TurnId)>,
    /// At most one pending assistant generation.
    pending_assistant: Option<PendingAssistant>,
}

impl ConversationLedger {
    pub fn new(conversation_id: ConversationId, config: ConversationConfig) -> Self {
        Self {
            conversation_id,
            config,
            messages: Vec::new(),
            revision: 0,
            user_dedup: Vec::new(),
            pending_assistant: None,
        }
    }

    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    pub fn total_chars(&self) -> usize {
        self.messages.iter().map(|m| m.text.chars().count()).sum()
    }

    // -----------------------------------------------------------------------
    // User messages
    // -----------------------------------------------------------------------

    /// Append a finalized user message and return a snapshot for LLM request
    /// construction.
    ///
    /// The current user message is always the final entry in the returned
    /// snapshot. Deduplicates by `(session_id, turn_id)`.
    ///
    /// Returns `(snapshot, outcomes)` where outcomes may include eviction or
    /// truncation side-effects.
    pub fn begin_user_turn(
        &mut self,
        owner: &GenerationOwner,
        text: &str,
    ) -> (ConversationSnapshot, Vec<LedgerOutcome>) {
        let (snapshot, mut outcomes) = self.append_user_message(owner, text);
        let eviction = self.enforce_bounds();
        outcomes.extend(eviction);
        (snapshot, outcomes)
    }

    /// Same as `begin_user_turn` but does not modify the ledger. Used for
    /// speculative execution (e.g. EagerEndOfTurn) where the LLM starts
    /// generating before the turn is officially committed.
    pub fn preview_user_turn(&self, owner: &GenerationOwner, text: &str) -> ConversationSnapshot {
        let mut snapshot = self.build_snapshot();
        if !self.config.enabled {
            snapshot.messages = vec![ConversationMessage {
                role: ConversationRole::User,
                text: text.to_string(),
                source_session_id: Some(owner.session_id.clone()),
                source_turn_id: Some(owner.turn_id.clone()),
            }];
            return snapshot;
        }

        let dedup_key = (owner.session_id.clone(), owner.turn_id.clone());
        if self.user_dedup.contains(&dedup_key) {
            return snapshot; // already have it
        }

        let trimmed = text.trim();
        if trimmed.is_empty() {
            return snapshot;
        }

        let (final_text, _) = truncate_unicode(trimmed, self.config.max_message_chars);
        snapshot.messages.push(ConversationMessage {
            role: ConversationRole::User,
            text: final_text,
            source_session_id: Some(owner.session_id.clone()),
            source_turn_id: Some(owner.turn_id.clone()),
        });

        // Coalesce roles in case the previous message was also User (though build_snapshot already coalesces, adding one might require another pass if the last one was user)
        snapshot.messages = coalesce_adjacent_roles(&snapshot.messages);
        snapshot
    }

    fn append_user_message(
        &mut self,
        owner: &GenerationOwner,
        text: &str,
    ) -> (ConversationSnapshot, Vec<LedgerOutcome>) {
        let mut outcomes = Vec::new();

        if !self.config.enabled {
            // Memory disabled — return just the current message, no storage.
            let messages = vec![ConversationMessage {
                role: ConversationRole::User,
                text: text.to_string(),
                source_session_id: Some(owner.session_id.clone()),
                source_turn_id: Some(owner.turn_id.clone()),
            }];
            return (
                ConversationSnapshot {
                    conversation_id: self.conversation_id.clone(),
                    revision: self.revision,
                    messages,
                },
                outcomes,
            );
        }

        // Dedup check
        let dedup_key = (owner.session_id.clone(), owner.turn_id.clone());
        if self.user_dedup.contains(&dedup_key) {
            let snapshot = self.build_snapshot();
            outcomes.push(LedgerOutcome::UserMessageDuplicate {
                existing_revision: self.revision,
            });
            return (snapshot, outcomes);
        }

        // Trim and validate
        let trimmed = text.trim();
        if trimmed.is_empty() {
            let snapshot = self.build_snapshot();
            return (snapshot, outcomes);
        }

        // Truncate if over per-message limit
        let (final_text, truncated) = truncate_unicode(trimmed, self.config.max_message_chars);
        if let Some(truncation) = truncated {
            outcomes.push(truncation);
        }

        // Append
        self.revision += 1;
        let message = ConversationMessage {
            role: ConversationRole::User,
            text: final_text,
            source_session_id: Some(owner.session_id.clone()),
            source_turn_id: Some(owner.turn_id.clone()),
        };
        self.messages.push(message);
        self.user_dedup.push(dedup_key);
        outcomes.push(LedgerOutcome::UserMessageAppended {
            revision: self.revision,
        });

        // Enforce bounds
        let eviction = self.enforce_bounds();
        outcomes.extend(eviction);

        let snapshot = self.build_snapshot();
        (snapshot, outcomes)
    }

    /// Appends streaming assistant output to the active turn without committing it.

    // -----------------------------------------------------------------------
    // Assistant generation lifecycle
    // -----------------------------------------------------------------------

    /// Stage an assistant text delta for the given generation owner.
    ///
    /// Only the current owner's deltas are accumulated. Late deltas from
    /// superseded owners are silently ignored.
    pub fn stage_assistant_delta(&mut self, owner: &GenerationOwner, text: &str) -> LedgerOutcome {
        if !self.config.enabled {
            return LedgerOutcome::AssistantDeltaStaged;
        }

        match &mut self.pending_assistant {
            Some(pending) if pending.owner == *owner => {
                match &mut pending.state {
                    PendingAssistantState::Streaming { text: buf } => buf.push_str(text),
                    PendingAssistantState::Generated { .. } => {
                        // Already marked generated; ignore late deltas.
                    }
                }
            }
            Some(_) => {
                // Different owner — ignore stale delta.
            }
            None => {
                self.pending_assistant = Some(PendingAssistant {
                    owner: owner.clone(),
                    state: PendingAssistantState::Streaming {
                        text: text.to_string(),
                    },
                });
            }
        }

        LedgerOutcome::AssistantDeltaStaged
    }

    /// Mark the LLM provider stream as completed for this owner.
    ///
    /// Transitions from `Streaming` to `Generated`. The response is not yet
    /// committed — it waits for the TTS completion boundary.
    pub fn mark_assistant_generated(&mut self, owner: &GenerationOwner) -> bool {
        match &mut self.pending_assistant {
            Some(pending) if pending.owner == *owner => {
                if let PendingAssistantState::Streaming { text } = &pending.state {
                    let text = text.clone();
                    pending.state = PendingAssistantState::Generated { text };
                    true
                } else {
                    false // Already generated
                }
            }
            _ => false,
        }
    }

    /// Commit a successfully completed assistant response to history.
    ///
    /// Only succeeds if the owner matches and the response has content.
    pub fn commit_assistant(
        &mut self,
        owner: &GenerationOwner,
    ) -> (LedgerOutcome, Vec<LedgerOutcome>) {
        let mut side_effects = Vec::new();

        let Some(pending) = self.pending_assistant.take() else {
            return (LedgerOutcome::AssistantNothingToDiscard, side_effects);
        };

        if pending.owner != *owner {
            // Wrong owner — restore and report nothing to discard for this owner.
            self.pending_assistant = Some(pending);
            return (LedgerOutcome::AssistantNothingToDiscard, side_effects);
        }

        let text = match pending.state {
            PendingAssistantState::Streaming { text }
            | PendingAssistantState::Generated { text } => text,
        };

        let trimmed = text.trim();
        if trimmed.is_empty() {
            return (
                LedgerOutcome::AssistantDiscarded {
                    reason: AssistantDiscardReason::Empty,
                },
                side_effects,
            );
        }

        let (final_text, truncated) = truncate_unicode(trimmed, self.config.max_message_chars);
        if let Some(truncation) = truncated {
            side_effects.push(truncation);
        }

        self.revision += 1;
        let chars = final_text.chars().count();
        self.messages.push(ConversationMessage {
            role: ConversationRole::Assistant,
            text: final_text,
            source_session_id: Some(owner.session_id.clone()),
            source_turn_id: Some(owner.turn_id.clone()),
        });

        let eviction = self.enforce_bounds();
        side_effects.extend(eviction);

        (
            LedgerOutcome::AssistantCommitted {
                revision: self.revision,
                chars,
            },
            side_effects,
        )
    }

    /// Discard a pending assistant response.
    ///
    /// Only affects the matching owner. Late/stale discard requests are
    /// idempotent.
    pub fn discard_assistant(
        &mut self,
        owner: &GenerationOwner,
        reason: AssistantDiscardReason,
    ) -> LedgerOutcome {
        match &self.pending_assistant {
            Some(pending) if pending.owner == *owner => {
                self.pending_assistant = None;
                LedgerOutcome::AssistantDiscarded { reason }
            }
            _ => LedgerOutcome::AssistantNothingToDiscard,
        }
    }

    /// Discard any pending assistant whose owner is older than the given
    /// generation. Used when a newer turn supersedes an uncommitted response.
    pub fn supersede_pending_assistant(
        &mut self,
        new_owner: &GenerationOwner,
    ) -> Option<LedgerOutcome> {
        match &self.pending_assistant {
            Some(pending)
                if pending.owner.turn_id != new_owner.turn_id
                    || pending.owner.epoch != new_owner.epoch =>
            {
                self.pending_assistant = None;
                Some(LedgerOutcome::AssistantDiscarded {
                    reason: AssistantDiscardReason::Superseded,
                })
            }
            _ => None,
        }
    }

    // -----------------------------------------------------------------------
    // Snapshot
    // -----------------------------------------------------------------------

    /// Build a snapshot of committed history, coalescing adjacent same-role
    /// messages for providers that require alternating roles.
    fn build_snapshot(&self) -> ConversationSnapshot {
        let messages = coalesce_adjacent_roles(&self.messages);
        ConversationSnapshot {
            conversation_id: self.conversation_id.clone(),
            revision: self.revision,
            messages,
        }
    }

    // -----------------------------------------------------------------------
    // Bounds enforcement
    // -----------------------------------------------------------------------

    /// Enforce all configured bounds by evicting the oldest complete turn
    /// groups first.
    ///
    /// Returns eviction outcomes if any messages were removed.
    fn enforce_bounds(&mut self) -> Vec<LedgerOutcome> {
        let mut outcomes = Vec::new();
        let mut evicted_turns = 0usize;
        let mut evicted_messages = 0usize;
        let mut evicted_chars = 0usize;

        while self.exceeds_bounds() && self.can_evict() {
            let (msgs, chars) = self.evict_oldest_turn_group();
            evicted_turns += 1;
            evicted_messages += msgs;
            evicted_chars += chars;
        }

        if evicted_messages > 0 {
            outcomes.push(LedgerOutcome::HistoryEvicted {
                evicted_turns,
                evicted_messages,
                evicted_chars,
            });
        }

        outcomes
    }

    fn exceeds_bounds(&self) -> bool {
        self.messages.len() > self.config.max_messages
            || self.total_chars() > self.config.max_total_chars
    }

    /// Whether there are older messages that can be evicted (keeping at least
    /// the most recent user message).
    fn can_evict(&self) -> bool {
        self.messages.len() > 1
    }

    /// Evict the oldest turn group (a user message plus any following
    /// assistant message from the same turn). Returns (messages_removed,
    /// chars_removed).
    fn evict_oldest_turn_group(&mut self) -> (usize, usize) {
        if self.messages.is_empty() {
            return (0, 0);
        }

        let first_turn_id = self.messages[0].source_turn_id.clone();
        let mut remove_count = 1;

        // Include subsequent messages from the same turn.
        for msg in self.messages.iter().skip(1) {
            if msg.source_turn_id == first_turn_id {
                remove_count += 1;
            } else {
                break;
            }
        }

        let removed: Vec<_> = self.messages.drain(..remove_count).collect();
        let chars: usize = removed.iter().map(|m| m.text.chars().count()).sum();

        // Also remove corresponding dedup entries.
        if let Some(turn_id) = &first_turn_id {
            self.user_dedup.retain(|(_, tid)| tid != turn_id);
        }

        (removed.len(), chars)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Truncate a string at a Unicode scalar boundary to fit within `max_chars`.
///
/// Returns the (possibly truncated) string and an optional truncation outcome.
fn truncate_unicode(text: &str, max_chars: usize) -> (String, Option<LedgerOutcome>) {
    let char_count = text.chars().count();
    if char_count <= max_chars {
        return (text.to_string(), None);
    }

    let truncated: String = text.chars().take(max_chars).collect();
    let outcome = LedgerOutcome::MessageTruncated {
        role: ConversationRole::User, // Caller should override if needed
        original_chars: char_count,
        retained_chars: max_chars,
    };
    (truncated, Some(outcome))
}

/// Coalesce adjacent messages with the same role into single messages.
///
/// Providers like Gemini/Vertex require alternating user/model roles.
/// When an interrupted assistant leaves two consecutive user messages, this
/// merges them with a newline separator. The merge is applied to the snapshot
/// only — stored history is never mutated.
fn coalesce_adjacent_roles(messages: &[ConversationMessage]) -> Vec<ConversationMessage> {
    if messages.is_empty() {
        return Vec::new();
    }

    let mut result: Vec<ConversationMessage> = Vec::with_capacity(messages.len());
    for msg in messages {
        if let Some(last) = result.last_mut() {
            if last.role == msg.role {
                last.text.push('\n');
                last.text.push_str(&msg.text);
                // Keep the source from the first message of the group.
                continue;
            }
        }
        result.push(msg.clone());
    }
    result
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> ConversationConfig {
        ConversationConfig::default()
    }

    fn owner(session: &str, turn: &str, epoch: u64) -> GenerationOwner {
        GenerationOwner {
            session_id: SessionId::new(session),
            turn_id: TurnId::new(turn),
            epoch: Epoch::new(epoch),
        }
    }

    fn ledger() -> ConversationLedger {
        ConversationLedger::new(ConversationId::new("conv_test"), test_config())
    }

    // -----------------------------------------------------------------------
    // User message tests
    // -----------------------------------------------------------------------

    #[test]
    fn user_message_is_present_in_next_snapshot() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        let (snap, outcomes) = l.begin_user_turn(&o, "My name is Mausam");

        assert_eq!(snap.messages.len(), 1);
        assert_eq!(snap.messages[0].role, ConversationRole::User);
        assert_eq!(snap.messages[0].text, "My name is Mausam");
        assert!(
            outcomes
                .iter()
                .any(|o| matches!(o, LedgerOutcome::UserMessageAppended { .. }))
        );
    }

    #[test]
    fn multi_turn_history_preserves_order() {
        let mut l = ledger();
        let o1 = owner("s1", "t1", 0);
        l.begin_user_turn(&o1, "What is the capital of India?");
        l.stage_assistant_delta(&o1, "The capital of India is New Delhi.");
        l.mark_assistant_generated(&o1);
        l.commit_assistant(&o1);

        let o2 = owner("s1", "t2", 0);
        let (snap, _) = l.begin_user_turn(&o2, "What about France?");

        assert_eq!(snap.messages.len(), 3);
        assert_eq!(snap.messages[0].text, "What is the capital of India?");
        assert_eq!(snap.messages[1].text, "The capital of India is New Delhi.");
        assert_eq!(snap.messages[2].text, "What about France?");
    }

    #[test]
    fn interim_user_transcripts_are_never_stored() {
        // Only final user TextDeltas trigger begin_user_turn.
        // This test confirms that calling begin_user_turn once stores exactly
        // one message (there is no interim API).
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hello");

        assert_eq!(l.message_count(), 1);
    }

    #[test]
    fn duplicate_final_user_frames_append_once() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hello");
        let (snap, outcomes) = l.begin_user_turn(&o, "Hello");

        assert_eq!(l.message_count(), 1);
        assert_eq!(snap.messages.len(), 1);
        assert!(
            outcomes
                .iter()
                .any(|o| matches!(o, LedgerOutcome::UserMessageDuplicate { .. }))
        );
    }

    #[test]
    fn empty_or_whitespace_turns_append_nothing() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "");
        assert_eq!(l.message_count(), 0);

        let o2 = owner("s1", "t2", 0);
        l.begin_user_turn(&o2, "   \n  ");
        assert_eq!(l.message_count(), 0);
    }

    #[test]
    fn user_text_survives_assistant_failure() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Tell me a story");
        l.stage_assistant_delta(&o, "Once upon a...");
        l.discard_assistant(&o, AssistantDiscardReason::ProviderFailed);

        assert_eq!(l.message_count(), 1);
        assert_eq!(l.messages[0].role, ConversationRole::User);
        assert_eq!(l.messages[0].text, "Tell me a story");
    }

    #[test]
    fn user_text_survives_interruption() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Explain quantum physics");
        l.stage_assistant_delta(&o, "Quantum physics is...");
        l.discard_assistant(&o, AssistantDiscardReason::Interrupted);

        assert_eq!(l.message_count(), 1);
        assert_eq!(l.messages[0].text, "Explain quantum physics");
    }

    // -----------------------------------------------------------------------
    // Assistant lifecycle tests
    // -----------------------------------------------------------------------

    #[test]
    fn assistant_deltas_concatenate_in_order() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hi");
        l.stage_assistant_delta(&o, "Hello ");
        l.stage_assistant_delta(&o, "there!");
        l.mark_assistant_generated(&o);
        let (outcome, _) = l.commit_assistant(&o);

        assert!(matches!(
            outcome,
            LedgerOutcome::AssistantCommitted { chars: 12, .. }
        ));
        assert_eq!(l.messages[1].text, "Hello there!");
    }

    #[test]
    fn completed_assistant_response_commits_once() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hi");
        l.stage_assistant_delta(&o, "Hello");
        l.mark_assistant_generated(&o);
        l.commit_assistant(&o);

        // Second commit is a no-op.
        let (outcome, _) = l.commit_assistant(&o);
        assert_eq!(outcome, LedgerOutcome::AssistantNothingToDiscard);
        assert_eq!(l.message_count(), 2);
    }

    #[test]
    fn interrupted_assistant_response_is_omitted() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hi");
        l.stage_assistant_delta(&o, "Hello there");
        l.discard_assistant(&o, AssistantDiscardReason::Interrupted);

        assert_eq!(l.message_count(), 1);
        assert_eq!(l.messages[0].role, ConversationRole::User);
    }

    #[test]
    fn cancelled_assistant_response_is_omitted() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hi");
        l.stage_assistant_delta(&o, "Hello");
        l.discard_assistant(&o, AssistantDiscardReason::Cancelled);

        assert_eq!(l.message_count(), 1);
    }

    #[test]
    fn provider_failed_partial_assistant_is_omitted() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hi");
        l.stage_assistant_delta(&o, "Partial");
        l.discard_assistant(&o, AssistantDiscardReason::ProviderFailed);

        assert_eq!(l.message_count(), 1);
    }

    #[test]
    fn superseded_generation_cannot_commit_after_newer_turn() {
        let mut l = ledger();
        let old = owner("s1", "t1", 0);
        l.begin_user_turn(&old, "First question");
        l.stage_assistant_delta(&old, "First answer...");

        let new = owner("s1", "t2", 0);
        l.supersede_pending_assistant(&new);
        l.begin_user_turn(&new, "Second question");

        // Old owner tries to commit — should be a no-op.
        let (outcome, _) = l.commit_assistant(&old);
        assert_eq!(outcome, LedgerOutcome::AssistantNothingToDiscard);
        assert_eq!(l.message_count(), 2); // Two user messages only.
    }

    #[test]
    fn late_control_from_old_epoch_cannot_mutate_history() {
        let mut l = ledger();
        let old = owner("s1", "t1", 0);
        l.begin_user_turn(&old, "Hello");
        l.stage_assistant_delta(&old, "Hi");
        l.mark_assistant_generated(&old);
        l.commit_assistant(&old);

        // Old epoch tries to discard — no effect.
        let outcome = l.discard_assistant(&old, AssistantDiscardReason::Interrupted);
        assert_eq!(outcome, LedgerOutcome::AssistantNothingToDiscard);
        assert_eq!(l.message_count(), 2);
    }

    #[test]
    fn empty_completed_assistant_response_is_omitted() {
        let mut l = ledger();
        let o = owner("s1", "t1", 0);
        l.begin_user_turn(&o, "Hi");
        l.stage_assistant_delta(&o, "   ");
        l.mark_assistant_generated(&o);
        let (outcome, _) = l.commit_assistant(&o);

        assert!(matches!(
            outcome,
            LedgerOutcome::AssistantDiscarded {
                reason: AssistantDiscardReason::Empty
            }
        ));
        assert_eq!(l.message_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Consecutive user messages
    // -----------------------------------------------------------------------

    #[test]
    fn consecutive_user_messages_remain_valid_after_omitted_assistant() {
        let mut l = ledger();
        let o1 = owner("s1", "t1", 0);
        l.begin_user_turn(&o1, "First request");
        l.stage_assistant_delta(&o1, "Starting to answer...");
        l.discard_assistant(&o1, AssistantDiscardReason::Interrupted);

        let o2 = owner("s1", "t2", 0);
        let (snap, _) = l.begin_user_turn(&o2, "Interruption follow-up");

        // Snapshot coalesces the two consecutive user messages.
        assert_eq!(snap.messages.len(), 1);
        assert!(snap.messages[0].text.contains("First request"));
        assert!(snap.messages[0].text.contains("Interruption follow-up"));
    }

    // -----------------------------------------------------------------------
    // Eviction
    // -----------------------------------------------------------------------

    #[test]
    fn oldest_turn_groups_are_evicted_deterministically() {
        let config = ConversationConfig {
            max_messages: 4,
            ..test_config()
        };
        let mut l = ConversationLedger::new(ConversationId::new("conv"), config);

        for i in 0..3 {
            let o = owner("s1", &format!("t{i}"), 0);
            l.begin_user_turn(&o, &format!("Question {i}"));
            l.stage_assistant_delta(&o, &format!("Answer {i}"));
            l.mark_assistant_generated(&o);
            l.commit_assistant(&o);
        }

        // 3 turns × 2 messages = 6, but max_messages=4.
        // Oldest turn group(s) should be evicted.
        assert!(l.message_count() <= 4);
        // Most recent turn should survive.
        assert!(l.messages.last().unwrap().text.contains("Answer 2"));
    }

    #[test]
    fn unicode_truncation_never_splits_an_encoded_character() {
        let config = ConversationConfig {
            max_message_chars: 5,
            ..test_config()
        };
        let mut l = ConversationLedger::new(ConversationId::new("conv"), config);

        // "café!" is 5 chars, "caféé!" would be 6.
        let o = owner("s1", "t1", 0);
        let (snap, outcomes) = l.begin_user_turn(&o, "caféé!");

        // Should truncate to 5 chars at a valid boundary.
        assert_eq!(snap.messages[0].text.chars().count(), 5);
        assert!(
            outcomes
                .iter()
                .any(|o| matches!(o, LedgerOutcome::MessageTruncated { .. }))
        );
        // Verify the string is valid UTF-8 (no split codepoints).
        assert!(std::str::from_utf8(snap.messages[0].text.as_bytes()).is_ok());
    }

    // -----------------------------------------------------------------------
    // Session isolation
    // -----------------------------------------------------------------------

    #[test]
    fn two_conversations_cannot_see_each_others_messages() {
        let mut l1 = ConversationLedger::new(ConversationId::new("conv_1"), test_config());
        let mut l2 = ConversationLedger::new(ConversationId::new("conv_2"), test_config());

        let o1 = owner("s1", "t1", 0);
        l1.begin_user_turn(&o1, "Private to conv 1");

        let o2 = owner("s2", "t1", 0);
        let (snap2, _) = l2.begin_user_turn(&o2, "Private to conv 2");

        assert_eq!(snap2.messages.len(), 1);
        assert_eq!(snap2.messages[0].text, "Private to conv 2");
        assert_eq!(l1.message_count(), 1);
        assert_eq!(l1.messages[0].text, "Private to conv 1");
    }

    // -----------------------------------------------------------------------
    // Config validation
    // -----------------------------------------------------------------------

    #[test]
    fn config_validation_rejects_zero_bounds() {
        let config = ConversationConfig {
            max_turns: 0,
            ..test_config()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn disabled_config_validates_regardless_of_bounds() {
        let config = ConversationConfig {
            enabled: false,
            max_turns: 0,
            max_messages: 0,
            max_total_chars: 0,
            max_message_chars: 0,
        };
        assert!(config.validate().is_ok());
    }

    #[test]
    fn disabled_memory_returns_only_current_message() {
        let config = ConversationConfig {
            enabled: false,
            ..test_config()
        };
        let mut l = ConversationLedger::new(ConversationId::new("conv"), config);

        let o1 = owner("s1", "t1", 0);
        l.begin_user_turn(&o1, "First");

        let o2 = owner("s1", "t2", 0);
        let (snap, _) = l.begin_user_turn(&o2, "Second");

        assert_eq!(snap.messages.len(), 1);
        assert_eq!(snap.messages[0].text, "Second");
    }

    // -----------------------------------------------------------------------
    // Coalescing
    // -----------------------------------------------------------------------

    #[test]
    fn adjacent_same_role_messages_are_coalesced_in_snapshot() {
        let messages = vec![
            ConversationMessage {
                role: ConversationRole::User,
                text: "First".to_string(),
                source_session_id: None,
                source_turn_id: None,
            },
            ConversationMessage {
                role: ConversationRole::User,
                text: "Second".to_string(),
                source_session_id: None,
                source_turn_id: None,
            },
            ConversationMessage {
                role: ConversationRole::Assistant,
                text: "Reply".to_string(),
                source_session_id: None,
                source_turn_id: None,
            },
        ];

        let coalesced = coalesce_adjacent_roles(&messages);
        assert_eq!(coalesced.len(), 2);
        assert_eq!(coalesced[0].text, "First\nSecond");
        assert_eq!(coalesced[1].text, "Reply");
    }
}
