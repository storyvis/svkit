use serde::{Deserialize, Serialize};

use crate::conversation::{AssistantDiscardReason, ConversationRole};
use crate::{
    ConversationId, Epoch, OutputResetReason, ProviderRef, ProviderTurnId, SessionId,
    TurnDiscardReason, TurnId, VoiceDuration, VoiceInstant,
};

/// Identity shared by every authoritative voice observation.
///
/// Turn and provider-turn IDs are optional only for session/provider events
/// that happen before a conversational turn exists. Epoch is always present
/// because output validity is session-owned even outside an active turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationContext {
    pub session_id: SessionId,
    pub turn_id: Option<TurnId>,
    pub provider_turn_id: Option<ProviderTurnId>,
    pub epoch: Epoch,
    pub recipe_id: String,
    pub provider: ProviderRef,
    pub timestamp: VoiceInstant,
}

impl ObservationContext {
    pub fn same_turn_epoch(&self, other: &Self) -> bool {
        self.session_id == other.session_id
            && self.turn_id == other.turn_id
            && self.epoch == other.epoch
            && self.recipe_id == other.recipe_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderRole {
    SpeechActivity,
    Stt,
    Llm,
    Tts,
    MediaOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderState {
    Connecting,
    Ready,
    Busy,
    Draining,
    Closed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TurnLatencyMilestones {
    pub speech_started_at: Option<VoiceInstant>,
    pub speech_stopped_at: Option<VoiceInstant>,
    pub stt_first_audio_at: Option<VoiceInstant>,
    pub stt_first_interim_at: Option<VoiceInstant>,
    pub stt_final_at: Option<VoiceInstant>,
    pub llm_request_started_at: Option<VoiceInstant>,
    pub llm_first_token_at: Option<VoiceInstant>,
    pub llm_completed_at: Option<VoiceInstant>,
    pub tts_request_started_at: Option<VoiceInstant>,
    pub tts_first_speak_at: Option<VoiceInstant>,
    pub tts_first_audio_at: Option<VoiceInstant>,
    pub tts_provider_flush_at: Option<VoiceInstant>,
    pub runtime_first_egress_at: Option<VoiceInstant>,
    pub runtime_output_end_at: Option<VoiceInstant>,
    pub client_first_received_at: Option<VoiceInstant>,
    pub playback_first_scheduled_at: Option<VoiceInstant>,
    pub playback_started_at: Option<VoiceInstant>,
    pub playback_completed_at: Option<VoiceInstant>,
    pub interrupt_requested_at: Option<VoiceInstant>,
    pub runtime_reset_at: Option<VoiceInstant>,
    pub playback_reset_observed_at: Option<VoiceInstant>,
}

impl TurnLatencyMilestones {
    pub fn merge_from(&mut self, newer: &Self) {
        macro_rules! merge {
            ($field:ident) => {
                if newer.$field.is_some() {
                    self.$field = newer.$field;
                }
            };
        }
        merge!(speech_started_at);
        merge!(speech_stopped_at);
        merge!(stt_first_audio_at);
        merge!(stt_first_interim_at);
        merge!(stt_final_at);
        merge!(llm_request_started_at);
        merge!(llm_first_token_at);
        merge!(llm_completed_at);
        merge!(tts_request_started_at);
        merge!(tts_first_speak_at);
        merge!(tts_first_audio_at);
        merge!(tts_provider_flush_at);
        merge!(runtime_first_egress_at);
        merge!(runtime_output_end_at);
        merge!(client_first_received_at);
        merge!(playback_first_scheduled_at);
        merge!(playback_started_at);
        merge!(playback_completed_at);
        merge!(interrupt_requested_at);
        merge!(runtime_reset_at);
        merge!(playback_reset_observed_at);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TurnLatencyDurations {
    pub speech_stop_to_commit: Option<VoiceDuration>,
    pub commit_to_llm_first_token: Option<VoiceDuration>,
    pub first_speak_to_tts_audio: Option<VoiceDuration>,
    pub tts_audio_to_first_egress: Option<VoiceDuration>,
    pub first_egress_to_playback_start: Option<VoiceDuration>,
    pub speech_stop_to_playback_start: Option<VoiceDuration>,
    pub interrupt_to_runtime_reset: Option<VoiceDuration>,
    pub interrupt_to_playback_reset_observed: Option<VoiceDuration>,
}

impl TurnLatencyDurations {
    pub fn from_milestones(milestones: &TurnLatencyMilestones) -> Self {
        Self {
            speech_stop_to_commit: ordered_delta(
                milestones.stt_final_at,
                milestones.speech_stopped_at,
            ),
            commit_to_llm_first_token: ordered_delta(
                milestones.llm_first_token_at,
                milestones.stt_final_at,
            ),
            first_speak_to_tts_audio: ordered_delta(
                milestones.tts_first_audio_at,
                milestones.tts_first_speak_at,
            ),
            tts_audio_to_first_egress: ordered_delta(
                milestones.runtime_first_egress_at,
                milestones.tts_first_audio_at,
            ),
            first_egress_to_playback_start: ordered_delta(
                milestones.playback_started_at,
                milestones.runtime_first_egress_at,
            ),
            speech_stop_to_playback_start: ordered_delta(
                milestones.playback_started_at,
                milestones.speech_stopped_at,
            ),
            interrupt_to_runtime_reset: ordered_delta(
                milestones.runtime_reset_at,
                milestones.interrupt_requested_at,
            ),
            interrupt_to_playback_reset_observed: ordered_delta(
                milestones.playback_reset_observed_at,
                milestones.interrupt_requested_at,
            ),
        }
    }
}

fn ordered_delta(
    later: Option<VoiceInstant>,
    earlier: Option<VoiceInstant>,
) -> Option<VoiceDuration> {
    let (Some(later), Some(earlier)) = (later, earlier) else {
        return None;
    };
    (later >= earlier).then(|| later.saturating_duration_since(earlier))
}

pub fn nearest_rank_percentile(
    durations: impl IntoIterator<Item = VoiceDuration>,
    percentile: u8,
) -> Option<VoiceDuration> {
    if percentile == 0 || percentile > 100 {
        return None;
    }
    let mut values = durations.into_iter().collect::<Vec<_>>();
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let rank = (usize::from(percentile) * values.len()).div_ceil(100);
    values.get(rank.saturating_sub(1)).copied()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnLatencySummary {
    pub context: ObservationContext,
    pub milestones: TurnLatencyMilestones,
    pub transcript: Option<String>,
    pub commit_source: Option<String>,
}

impl TurnLatencySummary {
    pub fn new(context: ObservationContext) -> Self {
        Self {
            context,
            milestones: TurnLatencyMilestones::default(),
            transcript: None,
            commit_source: None,
        }
    }

    pub fn merge_from(&mut self, newer: &Self) -> bool {
        if !self.context.same_turn_epoch(&newer.context) {
            return false;
        }
        self.context.timestamp = newer.context.timestamp;
        self.context.provider_turn_id = newer
            .context
            .provider_turn_id
            .clone()
            .or_else(|| self.context.provider_turn_id.clone());
        self.milestones.merge_from(&newer.milestones);
        if newer.transcript.is_some() {
            self.transcript = newer.transcript.clone();
        }
        if newer.commit_source.is_some() {
            self.commit_source = newer.commit_source.clone();
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnDiscardedObservation {
    pub context: ObservationContext,
    pub reason: TurnDiscardReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderStateChanged {
    pub context: ObservationContext,
    pub role: ProviderRole,
    pub state: ProviderState,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderHealthSnapshot {
    pub context: ObservationContext,
    pub role: ProviderRole,
    pub connection_attempts: u64,
    pub connection_failures: u64,
    pub runtime_disconnects: u64,
    pub request_attempts: u64,
    pub request_failures: u64,
    pub clear_timeouts: u64,
    pub consecutive_failures: u64,
}

/// Provider-neutral evidence for a speech-activity event observed while
/// deciding whether to interrupt assistant output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BargeInObservation {
    pub context: ObservationContext,
    pub event: String,
    pub assistant_output_active: bool,
    pub barge_in_enabled: bool,
    pub interrupt_requested: bool,
    pub confidence: Option<f32>,
    pub audio_window_start_seconds: f64,
    pub audio_window_end_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputPlaybackStarted {
    pub context: ObservationContext,
    pub sequence: u64,
    pub client_time_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputPlaybackCompleted {
    pub context: ObservationContext,
    pub client_time_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputPlaybackReset {
    pub context: ObservationContext,
    pub previous_epoch: Epoch,
    pub new_epoch: Epoch,
    pub reason: OutputResetReason,
    pub client_time_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputQueueLocation {
    RuntimeEgress,
    ClientPlayback,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputQueueStats {
    pub context: ObservationContext,
    pub location: OutputQueueLocation,
    pub queue_depth_ms: f64,
    pub scheduled_sources: u32,
    pub dropped_frames: u64,
    #[serde(default)]
    pub dropped_bytes: u64,
    #[serde(default)]
    pub dropped_samples: u64,
    #[serde(default)]
    pub dropped_duration_ms: f64,
    pub capacity_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VoiceObservabilityEvent {
    TurnLatencySummary {
        summary: TurnLatencySummary,
    },
    TurnDiscarded {
        discarded: TurnDiscardedObservation,
    },
    ProviderStateChanged {
        change: ProviderStateChanged,
    },
    ProviderHealth {
        health: ProviderHealthSnapshot,
    },
    BargeInDecision {
        barge_in: BargeInObservation,
    },
    OutputPlaybackStarted {
        playback: OutputPlaybackStarted,
    },
    OutputPlaybackCompleted {
        playback: OutputPlaybackCompleted,
    },
    OutputPlaybackReset {
        reset: OutputPlaybackReset,
    },
    OutputQueueStats {
        stats: OutputQueueStats,
    },
    ConversationCreated {
        created: ConversationCreatedObservation,
    },
    ConversationMessageCommitted {
        committed: ConversationMessageCommittedObservation,
    },
    ConversationAssistantDiscarded {
        discarded: ConversationAssistantDiscardedObservation,
    },
    ConversationHistoryEvicted {
        evicted: ConversationHistoryEvictedObservation,
    },
    ConversationMessageTruncated {
        truncated: ConversationMessageTruncatedObservation,
    },
}

impl VoiceObservabilityEvent {
    pub fn context(&self) -> &ObservationContext {
        match self {
            Self::TurnLatencySummary { summary } => &summary.context,
            Self::TurnDiscarded { discarded } => &discarded.context,
            Self::ProviderStateChanged { change } => &change.context,
            Self::ProviderHealth { health } => &health.context,
            Self::BargeInDecision { barge_in } => &barge_in.context,
            Self::OutputPlaybackStarted { playback } => &playback.context,
            Self::OutputPlaybackCompleted { playback } => &playback.context,
            Self::OutputPlaybackReset { reset } => &reset.context,
            Self::OutputQueueStats { stats } => &stats.context,
            Self::ConversationCreated { created } => &created.context,
            Self::ConversationMessageCommitted { committed } => &committed.context,
            Self::ConversationAssistantDiscarded { discarded } => &discarded.context,
            Self::ConversationHistoryEvicted { evicted } => &evicted.context,
            Self::ConversationMessageTruncated { truncated } => &truncated.context,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientOutputObservation {
    Received {
        turn_id: TurnId,
        epoch: Epoch,
        sequence: u64,
        client_time_ms: f64,
    },
    Scheduled {
        turn_id: TurnId,
        epoch: Epoch,
        sequence: u64,
        client_time_ms: f64,
        queue_depth_ms: f64,
        scheduled_sources: u32,
        capacity_ms: u32,
    },
    PlaybackStarted {
        turn_id: TurnId,
        epoch: Epoch,
        sequence: u64,
        client_time_ms: f64,
    },
    PlaybackCompleted {
        turn_id: TurnId,
        epoch: Epoch,
        client_time_ms: f64,
    },
    PlaybackReset {
        turn_id: Option<TurnId>,
        previous_epoch: Epoch,
        new_epoch: Epoch,
        reason: OutputResetReason,
        client_time_ms: f64,
    },
    QueueStats {
        turn_id: Option<TurnId>,
        epoch: Epoch,
        client_time_ms: f64,
        queue_depth_ms: f64,
        scheduled_sources: u32,
        dropped_frames: u64,
        #[serde(default)]
        dropped_bytes: u64,
        #[serde(default)]
        dropped_samples: u64,
        #[serde(default)]
        dropped_duration_ms: f64,
        capacity_ms: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TurnLifecycleState;

    fn context(turn: &str, epoch: u64) -> ObservationContext {
        ObservationContext {
            session_id: SessionId::new("session_1"),
            turn_id: Some(TurnId::new(turn)),
            provider_turn_id: None,
            epoch: Epoch::new(epoch),
            recipe_id: "flux".to_string(),
            provider: ProviderRef::new("svvoice", "pipeline"),
            timestamp: VoiceInstant::ZERO,
        }
    }

    #[test]
    fn latency_merge_requires_the_same_session_turn_epoch_and_recipe() {
        let mut summary = TurnLatencySummary::new(context("turn_1", 2));
        summary.milestones.speech_stopped_at = Some(VoiceInstant::from_micros(10));

        let mut matching = TurnLatencySummary::new(context("turn_1", 2));
        matching.milestones.stt_final_at = Some(VoiceInstant::from_micros(20));
        assert!(summary.merge_from(&matching));
        assert_eq!(
            summary.milestones.stt_final_at,
            Some(VoiceInstant::from_micros(20))
        );

        let different_epoch = TurnLatencySummary::new(context("turn_1", 3));
        assert!(!summary.merge_from(&different_epoch));
    }

    #[test]
    fn phase_seven_durations_use_the_authoritative_boundaries() {
        let milestones = TurnLatencyMilestones {
            speech_stopped_at: Some(VoiceInstant::from_micros(1_000_000)),
            stt_final_at: Some(VoiceInstant::from_micros(1_320_000)),
            llm_first_token_at: Some(VoiceInstant::from_micros(1_760_000)),
            tts_first_speak_at: Some(VoiceInstant::from_micros(1_900_000)),
            tts_first_audio_at: Some(VoiceInstant::from_micros(2_280_000)),
            runtime_first_egress_at: Some(VoiceInstant::from_micros(2_295_000)),
            playback_started_at: Some(VoiceInstant::from_micros(2_340_000)),
            interrupt_requested_at: Some(VoiceInstant::from_micros(3_000_000)),
            runtime_reset_at: Some(VoiceInstant::from_micros(3_015_000)),
            playback_reset_observed_at: Some(VoiceInstant::from_micros(3_072_000)),
            ..TurnLatencyMilestones::default()
        };

        let durations = TurnLatencyDurations::from_milestones(&milestones);
        assert_eq!(durations.speech_stop_to_commit.unwrap().as_millis(), 320);
        assert_eq!(
            durations.commit_to_llm_first_token.unwrap().as_millis(),
            440
        );
        assert_eq!(durations.first_speak_to_tts_audio.unwrap().as_millis(), 380);
        assert_eq!(durations.tts_audio_to_first_egress.unwrap().as_millis(), 15);
        assert_eq!(
            durations
                .first_egress_to_playback_start
                .unwrap()
                .as_millis(),
            45
        );
        assert_eq!(
            durations.speech_stop_to_playback_start.unwrap().as_millis(),
            1_340
        );
        assert_eq!(
            durations.interrupt_to_runtime_reset.unwrap().as_millis(),
            15
        );
        assert_eq!(
            durations
                .interrupt_to_playback_reset_observed
                .unwrap()
                .as_millis(),
            72
        );
    }

    #[test]
    fn latency_durations_reject_reversed_clocks_and_compute_nearest_rank_p50() {
        let milestones = TurnLatencyMilestones {
            speech_stopped_at: Some(VoiceInstant::from_micros(2_000)),
            stt_final_at: Some(VoiceInstant::from_micros(1_000)),
            ..TurnLatencyMilestones::default()
        };
        assert!(
            TurnLatencyDurations::from_milestones(&milestones)
                .speech_stop_to_commit
                .is_none()
        );

        let p50 = nearest_rank_percentile(
            [100_u64, 500, 300, 200, 400]
                .into_iter()
                .map(VoiceDuration::from_millis),
            50,
        )
        .unwrap();
        assert_eq!(p50.as_millis(), 300);
        assert!(nearest_rank_percentile([], 50).is_none());
        assert!(nearest_rank_percentile([VoiceDuration::ZERO], 0).is_none());
    }

    #[test]
    fn every_observation_variant_exposes_its_identity_context() {
        let expected = context("turn_1", 2);
        let events = vec![
            VoiceObservabilityEvent::TurnLatencySummary {
                summary: TurnLatencySummary::new(expected.clone()),
            },
            VoiceObservabilityEvent::TurnDiscarded {
                discarded: TurnDiscardedObservation {
                    context: expected.clone(),
                    reason: TurnDiscardReason::NoTranscript,
                },
            },
            VoiceObservabilityEvent::ProviderStateChanged {
                change: ProviderStateChanged {
                    context: expected.clone(),
                    role: ProviderRole::Stt,
                    state: ProviderState::Ready,
                    detail: None,
                },
            },
            VoiceObservabilityEvent::ProviderHealth {
                health: ProviderHealthSnapshot {
                    context: expected.clone(),
                    role: ProviderRole::Stt,
                    connection_attempts: 1,
                    connection_failures: 0,
                    runtime_disconnects: 0,
                    request_attempts: 0,
                    request_failures: 0,
                    clear_timeouts: 0,
                    consecutive_failures: 0,
                },
            },
            VoiceObservabilityEvent::BargeInDecision {
                barge_in: BargeInObservation {
                    context: expected.clone(),
                    event: "StartOfTurn".to_string(),
                    assistant_output_active: true,
                    barge_in_enabled: true,
                    interrupt_requested: true,
                    confidence: Some(0.8),
                    audio_window_start_seconds: 0.0,
                    audio_window_end_seconds: 1.0,
                },
            },
            VoiceObservabilityEvent::OutputPlaybackStarted {
                playback: OutputPlaybackStarted {
                    context: expected.clone(),
                    sequence: 1,
                    client_time_ms: 1.0,
                },
            },
            VoiceObservabilityEvent::OutputPlaybackCompleted {
                playback: OutputPlaybackCompleted {
                    context: expected.clone(),
                    client_time_ms: 2.0,
                },
            },
            VoiceObservabilityEvent::OutputPlaybackReset {
                reset: OutputPlaybackReset {
                    context: expected.clone(),
                    previous_epoch: Epoch::new(1),
                    new_epoch: Epoch::new(2),
                    reason: OutputResetReason::Interrupted,
                    client_time_ms: 3.0,
                },
            },
            VoiceObservabilityEvent::OutputQueueStats {
                stats: OutputQueueStats {
                    context: expected.clone(),
                    location: OutputQueueLocation::ClientPlayback,
                    queue_depth_ms: 10.0,
                    scheduled_sources: 1,
                    dropped_frames: 0,
                    dropped_bytes: 0,
                    dropped_samples: 0,
                    dropped_duration_ms: 0.0,
                    capacity_ms: 2_000,
                },
            },
        ];

        for event in events {
            assert_eq!(event.context(), &expected);
            let identity = serde_json::to_value(event.context()).unwrap();
            for required in [
                "session_id",
                "turn_id",
                "provider_turn_id",
                "epoch",
                "recipe_id",
                "provider",
                "timestamp",
            ] {
                assert!(identity.get(required).is_some(), "missing {required}");
            }
        }
    }

    #[test]
    fn client_output_observations_round_trip_with_turn_and_epoch() {
        let observations = vec![
            ClientOutputObservation::Received {
                turn_id: TurnId::new("turn_1"),
                epoch: Epoch::new(2),
                sequence: 1,
                client_time_ms: 1.0,
            },
            ClientOutputObservation::Scheduled {
                turn_id: TurnId::new("turn_1"),
                epoch: Epoch::new(2),
                sequence: 1,
                client_time_ms: 2.0,
                queue_depth_ms: 20.0,
                scheduled_sources: 1,
                capacity_ms: 2_000,
            },
            ClientOutputObservation::PlaybackStarted {
                turn_id: TurnId::new("turn_1"),
                epoch: Epoch::new(2),
                sequence: 1,
                client_time_ms: 3.0,
            },
            ClientOutputObservation::PlaybackCompleted {
                turn_id: TurnId::new("turn_1"),
                epoch: Epoch::new(2),
                client_time_ms: 4.0,
            },
            ClientOutputObservation::PlaybackReset {
                turn_id: Some(TurnId::new("turn_1")),
                previous_epoch: Epoch::new(2),
                new_epoch: Epoch::new(3),
                reason: OutputResetReason::Interrupted,
                client_time_ms: 5.0,
            },
            ClientOutputObservation::QueueStats {
                turn_id: Some(TurnId::new("turn_1")),
                epoch: Epoch::new(2),
                client_time_ms: 6.0,
                queue_depth_ms: 10.0,
                scheduled_sources: 1,
                dropped_frames: 0,
                dropped_bytes: 0,
                dropped_samples: 0,
                dropped_duration_ms: 0.0,
                capacity_ms: 2_000,
            },
        ];

        for observation in observations {
            let encoded = serde_json::to_string(&observation).unwrap();
            let decoded: ClientOutputObservation = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, observation);
        }
    }

    #[test]
    fn output_completed_is_distinct_from_runtime_output_end() {
        let mut summary = TurnLatencySummary::new(context("turn_1", 2));
        summary.milestones.runtime_output_end_at = Some(VoiceInstant::from_micros(100));
        assert!(summary.milestones.playback_completed_at.is_none());
    }

    #[test]
    fn terminal_lifecycle_remains_a_separate_typed_value() {
        let state = TurnLifecycleState::Discarded {
            reason: TurnDiscardReason::NoTranscript,
        };
        assert!(matches!(state, TurnLifecycleState::Discarded { .. }));
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationCreatedObservation {
    #[serde(flatten)]
    pub context: ObservationContext,
    pub conversation_id: ConversationId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationMessageCommittedObservation {
    #[serde(flatten)]
    pub context: ObservationContext,
    pub conversation_id: ConversationId,
    pub role: ConversationRole,
    pub chars: usize,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationAssistantDiscardedObservation {
    #[serde(flatten)]
    pub context: ObservationContext,
    pub conversation_id: ConversationId,
    pub reason: AssistantDiscardReason,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationHistoryEvictedObservation {
    #[serde(flatten)]
    pub context: ObservationContext,
    pub conversation_id: ConversationId,
    pub evicted_turns: usize,
    pub evicted_messages: usize,
    pub evicted_chars: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationMessageTruncatedObservation {
    #[serde(flatten)]
    pub context: ObservationContext,
    pub conversation_id: ConversationId,
    pub role: ConversationRole,
    pub original_chars: usize,
    pub retained_chars: usize,
}
