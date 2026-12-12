//! `svchat-core` — an agent chat thread: the block model, the sink an agent
//! writes through, the thread that renders it and the composer. Markup is
//! headless (`sb-*` classes); each app styles it. The Gateway Playground
//! uses it, and AI Studio builds its canvas chat (docks, attachments,
//! scopes) on top of it.

pub mod chat_block;
pub use chat_block::types::{
    AgentAction, ApprovalState, Attachment, ChatBlock, Media, MediaKind, SuggestionChip,
    ToolCallId, ToolState, UserMsg,
};

pub mod sink;
pub use sink::ChatSink;

#[cfg(target_arch = "wasm32")]
pub use chat_block::{
    AgentProseBlock, ApprovalBlock, ErrorBlock, MediaBlock, StatusBlock, SuggestionBlock,
    SuggestionChipBtn, SystemNoteBlock, ToolCallBlock, ToolResultBlock, UserMsgBlock, WelcomeBlock,
};

#[cfg(target_arch = "wasm32")]
pub mod thread;
#[cfg(target_arch = "wasm32")]
pub use thread::{ChatThread, chat_block_view};

#[cfg(target_arch = "wasm32")]
pub mod composer;
