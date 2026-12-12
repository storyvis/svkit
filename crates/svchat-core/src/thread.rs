//! ChatThread — renders a `Vec<ChatBlock>` stream, each block on its own, so
//! a block that changes (a streamed reply, a tool call finishing) redraws
//! alone: an image or a playing recording elsewhere in the thread is kept.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::{AgentAction, ChatBlock, ToolCallId};
use crate::chat_block::{
    AgentProseBlock, ApprovalBlock, ErrorBlock, MediaBlock, StatusBlock, SuggestionBlock,
    SystemNoteBlock, ToolCallBlock, ToolResultBlock, UserMsgBlock, WelcomeBlock,
};
use leptos::prelude::*;

/// The blocks in order. The welcome block shows only while it is alone.
#[component]
pub fn ChatThread(
    blocks: RwSignal<Vec<ChatBlock>>,
    on_action: Callback<AgentAction>,
    /// How an agent's prose is drawn, for an app that turns parts of it into links. Plain text otherwise.
    #[prop(optional)]
    prose: Option<Callback<String, AnyView>>,
) -> impl IntoView {
    let has_history =
        Memo::new(move |_| blocks.with(|v| v.iter().any(|b| !matches!(b, ChatBlock::Welcome))));
    view! {
        <For each=move || 0..blocks.with(Vec::len) key=|i| *i let:i>
            {
                let block = Memo::new(move |_| blocks.with(|v| v.get(i).cloned()));
                move || match block.get() {
                    Some(ChatBlock::Welcome) if has_history.get() => ().into_any(),
                    Some(ChatBlock::AgentProse(text)) if prose.is_some() => prose.expect("checked").run(text),
                    Some(b) => chat_block_view(b, on_action),
                    None => ().into_any(),
                }
            }
        </For>
    }
}

/// One block's view.
pub fn chat_block_view(b: ChatBlock, on_action: Callback<AgentAction>) -> AnyView {
    match b {
        ChatBlock::UserMsg(m) => view! { <UserMsgBlock msg=m /> }.into_any(),
        ChatBlock::AgentProse(t) => view! { <AgentProseBlock text=t /> }.into_any(),
        ChatBlock::Media(m) => view! { <MediaBlock media=m /> }.into_any(),
        ChatBlock::ToolCall {
            id,
            tool,
            args_summary,
            state,
        } => {
            let state_sig = Signal::derive(move || state);
            let is_latest_sig = Signal::derive(|| true);
            view! { <ToolCallBlock id=id tool=tool args_summary=args_summary state=state_sig is_latest=is_latest_sig /> }.into_any()
        }
        ChatBlock::ToolResult { summary, ok, .. } => {
            view! { <ToolResultBlock summary=summary ok=ok /> }.into_any()
        }
        ChatBlock::Status(t) => view! { <StatusBlock text=t /> }.into_any(),
        ChatBlock::Suggestion(c) => {
            view! { <SuggestionBlock chips=c on_action=on_action /> }.into_any()
        }
        ChatBlock::Error {
            kind,
            message,
            recoverable,
        } => {
            let parent = ToolCallId(String::new());
            view! { <ErrorBlock kind=kind message=message recoverable=recoverable parent=parent on_action=on_action /> }.into_any()
        }
        ChatBlock::SystemNote(t) => view! { <SystemNoteBlock text=t /> }.into_any(),
        ChatBlock::Welcome => view! { <WelcomeBlock on_action=on_action /> }.into_any(),
        ChatBlock::Approval {
            title,
            detail,
            state,
            approve,
            decline,
        } => view! { <ApprovalBlock title detail state approve decline on_action /> }.into_any(),
    }
}
