//! Wire compatibility (README, "Compatibility").
//!
//! `tests/wire/v<version>/<name>.json` is what release `<version>` put on the
//! wire for one sample value. Every release's fixtures must still decode with
//! today's types (an older server's or client's JSON keeps working), and no
//! field a fixture holds may be dropped on the way back out.
//!
//! `SVKIT_BLESS=1 cargo test -p svtypes --test wire` writes the current
//! version's fixtures; commit them with the release. Never edit an old
//! version's directory.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svtypes::collab::{HeartbeatResponse, PresenceEntry, SyncDiff};
use svtypes::drive::{ContainerKind, DriveRootResponse};
use svtypes::media::{AppliedMedia, Video, VideoError};
use svtypes::model_card::Architecture;
use svtypes::tenancy::{InviteDecision, MyInvite};
use svtypes::{
    AccountId, ApiErrorBody, CollabSessionId, ContainerId, File, FileId, Folder, FolderId,
    GenerationStatus, RootFolderId, SvIdTag, TeamInviteId, TrashFolderId, UserId, seed_id,
};

fn wire_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wire")
}

/// `fixture` ⊆ `back`: every key and value the old JSON held survives a
/// decode and re-encode.
fn contains(back: &Value, fixture: &Value) -> bool {
    match (back, fixture) {
        (Value::Object(b), Value::Object(f)) => f
            .iter()
            .all(|(k, v)| b.get(k).is_some_and(|bv| contains(bv, v))),
        (Value::Array(b), Value::Array(f)) => {
            b.len() == f.len() && b.iter().zip(f).all(|(b, f)| contains(b, f))
        }
        _ => back == fixture,
    }
}

fn check<T: Serialize + DeserializeOwned>(name: &str, sample: T) {
    let current = wire_dir().join(format!("v{}", env!("CARGO_PKG_VERSION")));
    if std::env::var_os("SVKIT_BLESS").is_some() {
        std::fs::create_dir_all(&current).unwrap();
        let text = serde_json::to_string_pretty(&sample).unwrap() + "\n";
        std::fs::write(current.join(format!("{name}.json")), text).unwrap();
    }
    let mut versions: Vec<_> = std::fs::read_dir(wire_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    versions.sort();
    let mut seen = 0;
    for dir in versions {
        let path = dir.join(format!("{name}.json"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let fixture: Value = serde_json::from_str(&text).unwrap();
        let decoded: T = serde_json::from_value(fixture.clone())
            .unwrap_or_else(|e| panic!("{} no longer decodes: {e}", path.display()));
        let back = serde_json::to_value(&decoded).unwrap();
        assert!(
            contains(&back, &fixture),
            "{} loses fields on re-encode:\n{back:#}",
            path.display()
        );
        seen += 1;
    }
    assert!(seen > 0, "no fixture for {name}: run with SVKIT_BLESS=1");
}

fn session(n: u64) -> CollabSessionId {
    CollabSessionId(seed_id(SvIdTag::CollabSessionId as u16, n))
}

#[test]
fn collab_heartbeat() {
    let presence = PresenceEntry {
        session_id: session(1),
        user_id: UserId(seed_id(SvIdTag::UserId as u16, 1)),
        access_level: "write".into(),
        user_metadata: json!({ "name": "Ada" }),
        cursor_x: Some(12.5),
        cursor_y: None,
    };
    let diff = SyncDiff {
        id: 42,
        sender_session: session(2),
        doc_type: "studio".into(),
        sync_data: "AAEC".into(),
        created_at: Some("2026-12-12T00:00:00Z".into()),
    };
    check(
        "collab_heartbeat_response",
        HeartbeatResponse {
            is_snapshot_leader: true,
            presence_changed: false,
            presence_hash: 7,
            presence: vec![presence],
            sync: vec![diff],
            sync_has_more: false,
        },
    );
}

#[test]
fn api_error_body() {
    check(
        "api_error_body",
        ApiErrorBody {
            error_code: "NOT_FOUND".into(),
            message: "That file is gone.".into(),
            detail: Some("Reload the folder.".into()),
        },
    );
}

#[test]
fn drive() {
    check(
        "drive_root_response",
        DriveRootResponse {
            root_folder_id: RootFolderId(seed_id(SvIdTag::RootFolderId as u16, 1)),
            trash_folder_id: TrashFolderId(seed_id(SvIdTag::TrashFolderId as u16, 1)),
        },
    );
    check(
        "drive_folder",
        Folder {
            id: ContainerId::Folder(FolderId(seed_id(SvIdTag::FolderId as u16, 3))),
            name: "Scenes".into(),
            owner_id: seed_id(SvIdTag::UserId as u16, 1),
            parent_folder_id: Some(ContainerId::Root(RootFolderId(seed_id(
                SvIdTag::RootFolderId as u16,
                1,
            )))),
            created_at: "2026-12-12T00:00:00Z".into(),
            updated_at: "2026-12-12T00:00:00Z".into(),
            deleted_at: None,
        },
    );
    check(
        "drive_file",
        File {
            id: FileId(seed_id(SvIdTag::FileId as u16, 9)),
            name: "shot_1.png".into(),
            creator_id: UserId(seed_id(SvIdTag::UserId as u16, 1)),
            sha256: "00".repeat(32),
            mime_type: "image/png".into(),
            size: 1024,
            r2_url: None,
            s3_url: None,
            gcs_url: None,
            local_path: None,
            external_url: None,
            metadata: Some(json!({ "width": 1920, "height": 1080 })),
            created_at: "2026-12-12T00:00:00Z".into(),
            updated_at: "2026-12-12T00:00:00Z".into(),
            deleted_at: None,
        },
    );
    check(
        "drive_container_kinds",
        vec![ContainerKind::Folder, ContainerKind::Project],
    );
}

#[test]
fn generation_statuses() {
    use GenerationStatus::*;
    check(
        "generation_statuses",
        vec![
            Created, Queued, Running, Partial, Completed, Failed, Cancelled,
        ],
    );
}

#[test]
fn team_invites() {
    let account = AccountId(seed_id(SvIdTag::AccountId as u16, 5));
    check(
        "tenancy_my_invite",
        MyInvite {
            id: TeamInviteId(seed_id(SvIdTag::TeamInviteId as u16, 1)),
            account_id: account,
            account_name: "Studio".into(),
            can_write: true,
            invited_by_name: "Ada".into(),
            created_at: "2026-12-12T00:00:00Z".into(),
            expires_at: "2026-12-19T00:00:00Z".into(),
        },
    );
    check(
        "tenancy_invite_decision",
        InviteDecision {
            account_id: account,
            account_name: "Studio".into(),
            accepted: true,
        },
    );
}

#[test]
fn media_video() {
    check(
        "media_video",
        Video {
            id: "video_1".into(),
            model: Some("veo-3".into()),
            status: "failed".into(),
            progress: Some(100.0),
            seconds: Some("8".into()),
            size: Some("1280x720".into()),
            error: Some(VideoError {
                code: Some("unsupported_parameter".into()),
                message: Some("That size is not offered.".into()),
                param: Some("size".into()),
            }),
            sv_file_id: None,
            sv_applied: Some(AppliedMedia {
                aspect_ratio: Some("16:9".into()),
                resolution: Some("720p".into()),
                outputs: Some(1),
            }),
            sv_ignored: Some(vec!["generate_audio".into()]),
        },
    );
}

#[test]
fn model_architecture() {
    check(
        "model_architecture",
        Architecture {
            modality: "text+image->text".into(),
            input_modalities: vec!["text".into(), "image".into()],
            output_modalities: vec!["text".into()],
            tokenizer: None,
            modalities_source: "described".into(),
        },
    );
}

/// v0.1.0 wrote these without the fields v0.2.0 added; they still read, as
/// absent.
#[test]
fn v0_1_0_media_and_architecture_read_without_new_fields() {
    let video: Video = serde_json::from_value(json!({
        "id": "video_1", "model": "veo-3", "status": "failed", "progress": 100.0,
        "seconds": "8", "size": "1280x720",
        "error": { "code": "unsupported_parameter", "message": "no" },
        "sv_file_id": null,
    }))
    .unwrap();
    assert_eq!(video.sv_applied, None);
    assert_eq!(video.sv_ignored, None);
    assert_eq!(video.error.unwrap().param, None);
    let architecture: Architecture = serde_json::from_value(json!({
        "modality": "text->text", "input_modalities": ["text"],
        "output_modalities": ["text"], "tokenizer": null,
    }))
    .unwrap();
    assert_eq!(architecture.modalities_source, "");
}

/// A client built with `forward-compat` reads a value a newer server added
/// as `Unknown` instead of failing the whole response.
#[cfg(feature = "forward-compat")]
#[test]
fn newer_enum_values_read_as_unknown() {
    let status: GenerationStatus = serde_json::from_str("\"paused_for_review\"").unwrap();
    assert_eq!(status, GenerationStatus::Unknown);
    let kind: ContainerKind = serde_json::from_str("\"album\"").unwrap();
    assert_eq!(kind, ContainerKind::Unknown);
}
