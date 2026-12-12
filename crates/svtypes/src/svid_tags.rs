//! Single tag space for all entity IDs across the StoryVis platform.
//!
//! Type values are wire format — never renumber an existing variant.
//! Gaps are intentional (reserved for future expansion within each block).
//! Value 4095 is reserved by `svid` for untyped random IDs; use
//! [`random_id`] instead of adding a variant there.
//!
//! Variants are named with the `Id` suffix because the `Svid` derive emits
//! one newtype per variant using the variant's exact name — so `UserId = 1`
//! generates a `pub struct UserId(pub Svid128)` newtype, which is what callers use.

#[cfg(feature = "strum")]
use strum::{Display, EnumIter, EnumString, IntoStaticStr};
use svid::Svid;

#[derive(Svid, Copy, Clone, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(
    feature = "strum",
    derive(Display, EnumIter, EnumString, IntoStaticStr)
)]
#[svid(registry = SvIdRegistry, bits = 128)]
#[repr(u16)]
pub enum SvIdTag {
    // ─── 0: Default / sentinel ──────────────────────────────────────────
    DefaultId = 0,

    // ─── 1-5: Identity ──────────────────────────────────────────────────
    UserId = 1,
    GroupId = 2,
    AccountId = 3,
    ApiKeyId = 4,
    SessionId = 5,
    FeatureId = 6,

    // ─── 7-8: Storage primitives ────────────────────────────────────────
    FileId = 7,
    FolderId = 8,

    // ─── 9-10: System folders ───────────────────────────────────────────
    RootFolderId = 9,
    TrashFolderId = 10,

    // ─── 11: Project container ──────────────────────────────────────────
    // Folder-like container holding files/images or CRDT documents
    // (image editor / storyboard canvas).
    ProjectId = 11,

    // ─── 16-23: svstudio canvas block ───────────────────────────────────
    CanvasDocId = 16,
    CanvasNodeId = 17,
    EdgeId = 18,
    FrameId = 19,
    ChatId = 20,
    CollabSessionId = 21,
    // Canvas CRDT document file id (image editor / storyboard canvas).
    CanvasFileId = 22,

    // ─── 24-31: Voice platform block ────────────────────────────────────
    VoiceAgentId = 24,
    VoiceAgentRevisionId = 25,
    VoiceDeploymentId = 26,
    VoiceSessionId = 27,

    // ─── 64: AI models ──────────────────────────────────────────────────
    ModelId = 64,

    // ─── 256-511: generations, one block ────────────────────────────────
    // tag = 256 + 16 × input + output, by modality: 0 text, 1 image,
    // 2 video, 3 speech/audio, 4 embedding (output); 5-15 for new
    // modalities (3D, labels/scores for decision models, actions...). A new
    // kind is a new variant here and an id_type_*() function: the tables
    // accept the whole block ([`is_generation_tag`]). 72-86 were the old
    // generation tags: retired, never reuse them.
    GenT2TId = 256,
    GenT2IId = 257,
    GenT2VId = 258,
    GenT2SId = 259,
    GenT2EId = 260,
    GenI2TId = 272,
    GenI2IId = 273,
    GenI2VId = 274,
    GenI2EId = 276,
    GenV2TId = 288,
    GenV2VId = 290,
    GenV2EId = 292,
    GenS2TId = 304,
    GenS2SId = 307,
    GenS2EId = 308,

    // ─── 87-97: Controllers, nodes, jobs, access ────────────────────────
    // 87 (was a cluster id), 91 (was a job event id) and 92 (was an engine
    // reservation id) are retired — controllers use 93, job history is in
    // infra_events and reservations use 97; never reuse them.
    NodeId = 88,
    NodeGroupId = 89,
    JobId = 90,
    ControllerId = 93,
    JobTemplateId = 94,
    SshSessionId = 95,
    SshKeyId = 96,
    ReservationId = 97,
    TemplateRevisionId = 98,
    DeploymentId = 99,

    // ─── 100-102: Content + deployment revisions ────────────────────────
    // 101 was SBFileId (removed — covered by CanvasDocId); never reuse it.
    PromptId = 100,
    DeploymentRevisionId = 102,

    // ─── 103: LLM router replica ────────────────────────────────────────
    // One svapi process's router, minted at boot; keys heartbeats and the
    // idempotent usage writes.
    RouterInstanceId = 103,

    // ─── 104: LLM router endpoint pools ─────────────────────────────────
    // A self-hosted model's endpoints: typed in, or a deployment's replicas.
    EndpointPoolId = 104,

    // ─── 105: Access requests ───────────────────────────────────────────
    // A user asking a superadmin for read or write on a product feature.
    AccessRequestId = 105,

    // ─── 106: Deployment placements ─────────────────────────────────────
    // One node group of a deployment, with its own replica count.
    DeploymentPlacementId = 106,

    // ─── 107: LLM router providers ──────────────────────────────────────
    // One upstream the router calls — a cloud API or a model server
    // (vLLM, plowrt) — owned by the platform or an account.
    RouterProviderId = 107,

    // ─── 117-118: Organization ──────────────────────────────────────────
    PlayListId = 117,
    LabelId = 118,

    // ─── 119-125: Billing / Links / Jobs ────────────────────────────────
    BillingEventId = 119,
    BillingOrderId = 121,
    FTJobId = 124,
    CustomJobId = 125,

    // ─── 126-130: Eval runs / datasets / schedules ───────────────────────────────────
    EvalRunId = 126,
    EvalDatasetId = 127,
    EvalDatasetVersionId = 128,
    EvalScheduleId = 129,
    EvalScheduleRunId = 130,

    // ─── 131: Operations ────────────────────────────────────────────────
    OperationId = 131,

    // ─── 132-133: Schedules ─────────────────────────────────────────────
    ScheduleId = 132,
    ScheduleOccurrenceId = 133,

    // ─── 134: Teams ─────────────────────────────────────────────────────
    TeamInviteId = 134,

    // ─── 135: Notifications ─────────────────────────────────────────────
    NotificationId = 135,
    // Cluster-executed agents (separate from voice agents).
    ClusterAgentId = 136,
    ClusterAgentRevisionId = 137,
    AgentRunId = 138,
    AgentAttemptId = 139,
    AgentInstructionId = 140,

    // ─── 141: Benchmarks ────────────────────────────────────────────────
    BenchRunId = 141,
    BenchScheduleId = 142,

    // ─── 143: Overlay network ───────────────────────────────────────────
    OverlayMemberId = 143,

    // ─── 144: Controller pairs ──────────────────────────────────────────
    ControllerMemberId = 144,

    // ─── 145-148: Model registry and install artifacts ──────────────────
    DistModelId = 145,
    DistVariantId = 146,
    DistSubmissionId = 147,
    ArtifactId = 148,

    // ─── 149-150: CI runners and fleet joins ────────────────────────────
    CiRunnerPoolId = 149,
    NodeJoinKeyId = 150,
    // ─── 151: Platform settings (149 and 150 are CI runner pools and node join keys) ──
    NotificationChannelId = 151,

    // ─── 152-153: Benchmark leaderboard ─────────────────────────────────
    BenchProfileId = 152,
    BenchSubmissionId = 153,
    TrafficTierId = 154,
    // 4095 is reserved by svid (RANDOM_ID_TAG128). Use `random_id()` instead.
}

// Defaults retain their type tag, with zero timestamp/random/source fields.
// This makes uninitialized values round-trip through typed CRDT hydration.
macro_rules! impl_default_id {
    ($($t:ident),*) => {
        $(
            impl ::std::default::Default for $t {
                fn default() -> Self { Self(seed_id(SvIdTag::$t as u16, 0)) }
            }
        )*
    };
}

impl_default_id!(
    UserId,
    FileId,
    CanvasDocId,
    CanvasFileId,
    CanvasNodeId,
    EdgeId,
    FrameId,
    ChatId,
    CollabSessionId
);

// Re-export convenience functions from svid (added in v0.5.3).
// Usage: `let id: FrameId = svtypes::mint::<FrameIdMarker>();`
pub use svid::Svid128 as RawId;
pub use svid::mint;

/// Compact display only; retain the complete SVID for links and copying.
pub fn short_id(id: RawId) -> String {
    let full = id.to_string();
    format!("…{}", full.rsplit('-').next().unwrap_or(&full))
}

/// [`short_id`] of an id in text; text that is not an id is shown as is.
pub fn short_id_str(id: &str) -> String {
    id.parse().map(short_id).unwrap_or_else(|_| id.to_string())
}

/// True for a generation-kind tag: the block 256-511 (see `GenT2TId`).
/// Mirrors SQL `is_generation_id`, which the `generations` table checks through.
pub const fn is_generation_tag(tag: u16) -> bool {
    matches!(tag, 256..=511)
}

/// Human-readable entity kind from the wire-format tag. Unknown tags stay
/// neutral rather than being mistaken for a known resource.
pub fn entity_label(id: RawId) -> &'static str {
    match id.tag() {
        0 => "Platform",
        1 => "User",
        2 => "Group",
        3 => "Account",
        4 => "API key",
        5 => "Login session",
        6 => "Feature",
        7 => "File",
        8 => "Folder",
        9 => "Root folder",
        10 => "Trash",
        11 => "Project",
        16 => "Canvas",
        17 => "Canvas node",
        18 => "Edge",
        19 => "Frame",
        20 => "Chat",
        21 => "Collaboration session",
        22 => "Canvas file",
        24 => "Voice agent",
        25 => "Voice revision",
        26 => "Voice deployment",
        27 => "Voice session",
        64 => "Model",
        256..=511 => "Generation",
        88 => "Node",
        89 => "Node group",
        90 => "Job",
        93 => "Cluster",
        94 => "Job template",
        95 => "SSH session",
        96 => "SSH key",
        97 => "Reservation",
        98 => "Template revision",
        99 => "Deployment",
        100 => "Prompt",
        102 => "Config",
        103 => "Router instance",
        104 => "Pool",
        105 => "Access request",
        106 => "Placement",
        107 => "Provider",
        117 => "Playlist",
        118 => "Label",
        119 => "Billing event",
        121 => "Billing order",
        124 => "Fine-tuning job",
        125 => "Custom job",
        126 => "Evaluation",
        127 => "Dataset",
        128 => "Dataset version",
        129 => "Evaluation schedule",
        130 => "Scheduled evaluation",
        131 => "Operation",
        132 => "Schedule",
        133 => "Schedule occurrence",
        134 => "Team invitation",
        135 => "Notification",
        136 => "Agent template",
        137 => "Agent template revision",
        138 => "Agent run",
        139 => "Agent attempt",
        140 => "Agent instruction",
        141 => "Benchmark run",
        142 => "Benchmark schedule",
        143 => "Overlay member",
        144 => "Controller member",
        145 => "Registry model",
        146 => "Registry variant",
        147 => "Registry submission",
        148 => "Install artifact",
        149 => "CI runner pool",
        150 => "Node join key",
        151 => "Notification channel",
        152 => "Benchmark profile",
        153 => "Leaderboard submission",
        154 => "Traffic tier",
        _ => "ID",
    }
}

#[cfg(test)]
mod display_tests {
    #[test]
    fn display_uses_the_tag_and_preserves_a_distinguishing_suffix() {
        for (tag, label) in [
            (88, "Node"),
            (93, "Cluster"),
            (99, "Deployment"),
            (5, "Login session"),
        ] {
            let id = super::seed_id(tag, 7);
            assert_eq!(super::entity_label(id), label);
            assert!(super::short_id(id).starts_with('…'));
            assert!(
                id.to_string()
                    .ends_with(super::short_id(id).trim_start_matches('…'))
            );
        }
        assert_eq!(super::entity_label(super::seed_id(600, 7)), "ID");
    }

    #[test]
    fn router_and_operational_ids_have_named_tags() {
        use super::SvIdTag;
        for (tag, label) in [
            (SvIdTag::ModelId, "Model"),
            (SvIdTag::EndpointPoolId, "Pool"),
            (SvIdTag::RouterProviderId, "Provider"),
            (SvIdTag::RouterInstanceId, "Router instance"),
            (SvIdTag::EvalDatasetId, "Dataset"),
            (SvIdTag::EvalDatasetVersionId, "Dataset version"),
            (SvIdTag::EvalScheduleId, "Evaluation schedule"),
            (SvIdTag::EvalScheduleRunId, "Scheduled evaluation"),
            (SvIdTag::OperationId, "Operation"),
            (SvIdTag::ScheduleId, "Schedule"),
            (SvIdTag::ScheduleOccurrenceId, "Schedule occurrence"),
        ] {
            assert_eq!(super::entity_label(super::seed_id(tag as u16, 7)), label);
        }
    }
}
pub fn random_id() -> RawId {
    RawId::generate_random()
}

/// Deterministic UUIDv8 for built-in records, typed sentinels and test fixtures.
/// Matches PostgreSQL `svid_seed(tag, sequence)`. Timestamp and source are zero;
/// the sequence occupies the 61 random bits. Use `mint` for runtime entities.
/// Panics if the tag is reserved/out of range or the sequence exceeds 61 bits.
pub const fn seed_id(tag: u16, sequence: u64) -> RawId {
    assert!(tag < svid::RANDOM_ID_TAG128, "invalid seed tag");
    match RawId::from_parts(0, false, tag, sequence) {
        Some(id) => id,
        None => panic!("seed sequence exceeds 61 bits"),
    }
}

/// Owner of platform-scoped records; a valid UUIDv8 with the default tag.
pub const PLATFORM_OWNER_ID: RawId = seed_id(SvIdTag::DefaultId as u16, 0);

impl FrameId {
    /// Stable identity of this frame's canvas document. Preserve time, source
    /// and randomness while assigning the document's own type tag.
    pub const fn canvas_doc_id(self) -> CanvasDocId {
        CanvasDocId(
            RawId::from_parts(
                self.0.millis(),
                self.0.is_client(),
                SvIdTag::CanvasDocId as u16,
                self.0.random_bits(),
            )
            .expect("retagging preserves valid UUIDv8 fields"),
        )
    }
}

#[cfg(test)]
mod frame_document_tests {
    use super::*;
    #[test]
    fn document_identity_keeps_payload_and_validates_its_own_type() {
        let frame = mint::<FrameIdMarker>();
        let doc = frame.canvas_doc_id();
        assert_eq!(doc.0.tag(), SvIdTag::CanvasDocId as u16);
        assert_eq!(doc.0.as_u128() >> 12, frame.0.as_u128() >> 12);
        assert_eq!(doc.to_string().parse::<CanvasDocId>().unwrap(), doc);
        assert_ne!(doc.0, frame.0);
    }

    /// For every defined tag: an id prints to the 36-character form and parses
    /// back to itself (text and JSON), a typed id accepts it only when the tag
    /// is its own, and `entity_label` names the kind.
    #[cfg(feature = "strum")]
    #[test]
    fn every_tag_round_trips_is_refused_by_other_types_and_has_a_label() {
        use strum::IntoEnumIterator;
        for tag in SvIdTag::iter() {
            let value = tag as u16;
            for sequence in [0, 1, RawId::RANDOM_MASK] {
                let id = seed_id(value, sequence);
                let text = id.to_string();
                assert_eq!((id.tag(), text.len()), (value, 36), "{tag:?}");
                assert_eq!(text.parse::<RawId>().unwrap(), id, "{tag:?}");
                let json = serde_json::to_value(id).unwrap();
                assert_eq!(json.as_str(), Some(text.as_str()), "{tag:?}");
                assert_eq!(
                    serde_json::from_value::<RawId>(json.clone()).unwrap(),
                    id,
                    "{tag:?}"
                );
                assert_eq!(
                    text.parse::<UserId>().is_ok(),
                    tag == SvIdTag::UserId,
                    "{tag:?} as a user id"
                );
                assert_eq!(
                    serde_json::from_value::<FileId>(json).is_ok(),
                    tag == SvIdTag::FileId,
                    "{tag:?} as a file id"
                );
            }
            assert_ne!(
                entity_label(seed_id(value, 1)),
                "ID",
                "{tag:?} has no entity_label entry"
            );
        }
    }

    #[test]
    fn seeds_and_defaults_are_valid_uuidv8() {
        for tag in [0, 1, 127, 128, 256, 2048, 4094] {
            for sequence in [0, 1, (1 << 49) - 1, 1 << 49, RawId::RANDOM_MASK] {
                let id = seed_id(tag, sequence);
                assert_eq!(
                    (id.tag(), id.random_bits(), id.millis(), id.is_client()),
                    (tag, sequence, 0, false)
                );
                assert_eq!(id.to_string().parse::<RawId>().unwrap(), id);
                assert_eq!(RawId::from_be_bytes(id.to_be_bytes()), Some(id));
            }
        }
        assert_eq!(
            PLATFORM_OWNER_ID.to_string(),
            "00000000-0000-8000-8000-000000000000"
        );
        let default = UserId::default();
        assert_eq!(
            serde_json::from_str::<UserId>(&serde_json::to_string(&default).unwrap()).unwrap(),
            default
        );
        assert!(
            "00000000-0000-0000-0000-000000000001"
                .parse::<UserId>()
                .is_err()
        );
        assert!(
            "00000000-0000-0000-0000-000000000000"
                .parse::<RawId>()
                .is_err()
        );
    }

    #[test]
    fn retagging_preserves_uuid_fields_with_all_type_bits_set() {
        // Exercise the full 12-bit mask, even though today's frame tag is 19.
        let original =
            RawId::from_parts(RawId::MILLIS_MASK, true, 4094, RawId::RANDOM_MASK).unwrap();
        let doc = FrameId(original).canvas_doc_id();
        assert_eq!(doc.0.tag(), SvIdTag::CanvasDocId as u16);
        assert_eq!(
            (doc.0.millis(), doc.0.random_bits(), doc.0.is_client()),
            (original.millis(), original.random_bits(), true)
        );
        assert_eq!(doc.to_string().parse::<CanvasDocId>().unwrap(), doc);
    }

    #[test]
    #[should_panic(expected = "seed sequence exceeds 61 bits")]
    fn seed_rejects_sequence_overflow() {
        seed_id(1, RawId::RANDOM_MASK + 1);
    }

    #[test]
    #[should_panic(expected = "invalid seed tag")]
    fn seed_rejects_reserved_tag() {
        seed_id(4095, 0);
    }
}
