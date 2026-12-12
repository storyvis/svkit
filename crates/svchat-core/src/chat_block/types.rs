//! ChatBlock — the typed message stream a chat thread renders for agent interactions.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ToolCallId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolState {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AgentAction {
    QuickPasteScript,
    QuickAttachFile,
    Extract(String), // FrameKind::as_str(): "character" | "set" | "prop" | "scene"
    ExtractAll,
    Skip,
    GenerateShots,
    RefineFrame(String), // frame_id
    Retry(ToolCallId),
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuggestionChip {
    pub label: String,
    pub action: AgentAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserMsg {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

/// A file the user sent with a message, for the agent's tools.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub mime: String,
    /// Its content address in the app's blob store.
    pub hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Image,
    Audio,
    Video,
}

/// An image, a recording or a video in the thread: an output, or what the
/// user attached.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub kind: MediaKind,
    /// A URL: `https:`, `blob:` or `data:`.
    pub src: String,
    /// Alt text for an image; a title otherwise.
    pub caption: String,
    /// The file name a download link saves as; none for no link.
    pub download: Option<String>,
    /// Attached by the user (shown on their side) rather than produced.
    pub from_user: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChatBlock {
    Media(Media),
    UserMsg(UserMsg),
    AgentProse(String),
    ToolCall {
        id: ToolCallId,
        tool: String,
        args_summary: String,
        state: ToolState,
    },
    ToolResult {
        parent: ToolCallId,
        summary: String,
        ok: bool,
    },
    Status(String),
    Suggestion(Vec<SuggestionChip>),
    Error {
        kind: String,
        message: String,
        recoverable: bool,
    },
    SystemNote(String),
    Welcome,
    /// A change an agent proposes: nothing runs until the user answers with `approve`.
    Approval {
        title: String,
        detail: String,
        state: ApprovalState,
        approve: AgentAction,
        decline: AgentAction,
    },
}

/// Where a proposed change stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalState {
    /// Waiting for the user.
    Pending,
    /// Approved; the request is on its way.
    Running,
    Approved,
    Declined,
    /// Approved, then refused by the service: why.
    Failed(String),
    /// Approved and sent, then interrupted before an answer: it may have gone through.
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_block_serde_roundtrip() {
        let original = ChatBlock::ToolCall {
            id: ToolCallId("t1".into()),
            tool: "extract_characters".into(),
            args_summary: "from script".into(),
            state: ToolState::Done,
        };
        let json = serde_json::to_string(&original).unwrap();
        let restored: ChatBlock = serde_json::from_str(&json).unwrap();
        assert_eq!(original, restored);
    }

    #[test]
    fn suggestion_chip_extract_carries_kind() {
        let chip = SuggestionChip {
            label: "Extract sets".into(),
            action: AgentAction::Extract("set".into()),
        };
        match chip.action {
            AgentAction::Extract(ref k) => assert_eq!(k, "set"),
            _ => panic!("wrong variant"),
        }
    }
}
