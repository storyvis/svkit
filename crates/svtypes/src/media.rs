//! The gateway's image and video replies (OpenAI's shapes plus `sv_*`
//! extensions), as clients read them. Lenient: a newer gateway's fields are
//! ignored.
use serde::{Deserialize, Serialize};

pub mod routes {
    pub const IMAGES: &str = "/api/v1/images/generations";
    /// The same reply as [`IMAGES`], for a prompt and the images it edits.
    pub const IMAGE_EDITS: &str = "/api/v1/images/edits";
    pub const VIDEOS: &str = "/api/v1/videos";
    pub fn video(id: &str) -> String {
        format!("{VIDEOS}/{id}")
    }
    /// The MP4, streamed from the stored Drive file on the caller's session.
    pub fn video_content(id: &str) -> String {
        format!("{VIDEOS}/{id}/content")
    }
}

/// `POST /images/generations`: `{created, data: [...]}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImagesResponse {
    pub created: i64,
    pub data: Vec<ImageItem>,
}

/// One image: a URL, or the bytes when `response_format` was `b64_json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageItem {
    pub url: Option<String>,
    pub b64_json: Option<String>,
    /// Extension: the Drive file it is stored as.
    pub sv_file_id: Option<String>,
    pub revised_prompt: Option<String>,
}

/// OpenAI's video object: `queued`, `in_progress`, `completed` or `failed`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub id: String,
    pub model: Option<String>,
    pub status: String,
    /// 0 to 100.
    pub progress: Option<f64>,
    pub seconds: Option<String>,
    pub size: Option<String>,
    pub error: Option<VideoError>,
    /// Extension: the Drive file a completed video is stored as.
    pub sv_file_id: Option<String>,
    /// Extension: what the provider was sent of the request's media
    /// parameters, when known.
    pub sv_applied: Option<AppliedMedia>,
    /// Extension: options the request was taken with that no provider was
    /// sent (`generate_audio`, `end_frame_reference`).
    pub sv_ignored: Option<Vec<String>>,
}

/// A failed video's reason: `code` is stable (`content_policy_violation`,
/// `unsupported_parameter`, `rate_limit_exceeded`, `generation_cancelled`,
/// ...), `message` says why, `param` names a refused request field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoError {
    pub code: Option<String>,
    pub message: Option<String>,
    pub param: Option<String>,
}

/// The media parameters a provider was sent, as it mapped the request's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppliedMedia {
    pub aspect_ratio: Option<String>,
    pub resolution: Option<String>,
    pub outputs: Option<u32>,
}

impl Video {
    pub fn finished(&self) -> bool {
        matches!(self.status.as_str(), "completed" | "failed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_read_leniently() {
        let images: ImagesResponse = serde_json::from_str(
            r#"{"created":1,"data":[{"b64_json":"aGk=","sv_file_id":"f"}],"usage":{}}"#,
        )
        .unwrap();
        assert_eq!(images.data[0].b64_json.as_deref(), Some("aGk="));
        let video: Video = serde_json::from_str(r#"{"id":"v","object":"video","status":"failed","progress":100,"error":{"code":"x","message":"no"}}"#).unwrap();
        assert!(video.finished());
        assert_eq!(video.error.unwrap().message.as_deref(), Some("no"));
        let queued: Video =
            serde_json::from_str(r#"{"id":"v","status":"queued","seconds":"4"}"#).unwrap();
        assert!(!queued.finished());
    }
}
