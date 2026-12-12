//! ChatSink — the typed emitter the Agent uses to push ChatBlocks into the dock.

use crate::chat_block::types::{ChatBlock, ToolCallId, ToolState};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct ChatSink {
    blocks: RwSignal<Vec<ChatBlock>>,
    /// The current scope's name; when it changes, the next block is
    /// preceded by a scope note. None: a thread with no scopes.
    scope: Option<Signal<String>>,
}

impl ChatSink {
    pub fn new(blocks: RwSignal<Vec<ChatBlock>>, scope: Signal<String>) -> Self {
        Self {
            blocks,
            scope: Some(scope),
        }
    }

    /// A sink for a thread without scopes.
    pub fn plain(blocks: RwSignal<Vec<ChatBlock>>) -> Self {
        Self {
            blocks,
            scope: None,
        }
    }

    /// Appends `block`; its index, for [`Self::set`].
    pub fn push(&self, block: ChatBlock) -> usize {
        self.emit(block);
        self.blocks.with_untracked(Vec::len) - 1
    }

    /// Replaces block `index` (a streamed reply, a call's progress); none
    /// there, nothing changes (the thread was cleared).
    pub fn set(&self, index: usize, block: ChatBlock) {
        self.blocks.try_update(|v| {
            if let Some(slot) = v.get_mut(index) {
                *slot = block;
            }
        });
    }

    /// Block `index`, when it is there.
    pub fn get(&self, index: usize) -> Option<ChatBlock> {
        self.blocks
            .try_with_untracked(|v| v.get(index).cloned())
            .flatten()
    }

    pub fn emit(&self, block: ChatBlock) {
        if let Some(scope) = self
            .scope
            .filter(|_| !matches!(block, ChatBlock::SystemNote(_) | ChatBlock::Welcome))
        {
            let expected_text = format!("── Scope: {} ──", scope.get());

            let needs_note = self.blocks.with(|v| {
                for b in v.iter().rev() {
                    if let ChatBlock::SystemNote(text) = b {
                        return text != &expected_text;
                    }
                }
                true
            });

            if needs_note {
                self.blocks
                    .update(|v| v.push(ChatBlock::SystemNote(expected_text)));
            }
        }
        self.blocks.update(|v| v.push(block));
    }

    pub fn update_tool_state(&self, id: &ToolCallId, new_state: ToolState) {
        self.blocks.update(|v| {
            for b in v.iter_mut() {
                if let ChatBlock::ToolCall { id: cur, state, .. } = b {
                    if cur == id {
                        *state = new_state;
                        return;
                    }
                }
            }
        });
    }

    pub fn clear(&self) {
        self.blocks.update(|v| v.clear());
    }

    pub fn len(&self) -> usize {
        self.blocks.with(|v| v.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_block::types::{ChatBlock, ToolCallId, ToolState};
    use leptos::prelude::Owner;

    #[test]
    fn emit_appends_block() {
        let owner = Owner::new();
        owner.with(|| {
            let blocks: RwSignal<Vec<ChatBlock>> = RwSignal::new(Vec::new());
            let sink = ChatSink::new(blocks, Signal::derive(|| "Project".to_string()));
            sink.emit(ChatBlock::Status("hi".into()));
            // The "hi" block should be prepended by "── Scope: Project ──" SystemNote, so len is 2.
            assert_eq!(sink.len(), 2);
        });
    }

    #[test]
    fn a_plain_sink_adds_no_scope_notes_and_updates_in_place() {
        let owner = Owner::new();
        owner.with(|| {
            let blocks: RwSignal<Vec<ChatBlock>> = RwSignal::new(Vec::new());
            let sink = ChatSink::plain(blocks);
            let i = sink.push(ChatBlock::AgentProse("Hel".into()));
            assert_eq!(i, 0, "no scope note before it");
            sink.set(i, ChatBlock::AgentProse("Hello".into()));
            sink.set(9, ChatBlock::Status("ignored".into()));
            assert_eq!(
                blocks.get_untracked(),
                vec![ChatBlock::AgentProse("Hello".into())]
            );
            assert_eq!(sink.get(0), Some(ChatBlock::AgentProse("Hello".into())));
        });
    }

    #[test]
    fn update_tool_state_finds_by_id() {
        let owner = Owner::new();
        owner.with(|| {
            let blocks: RwSignal<Vec<ChatBlock>> = RwSignal::new(Vec::new());
            let sink = ChatSink::new(blocks, Signal::derive(|| "Project".to_string()));
            let id = ToolCallId("t1".into());
            sink.emit(ChatBlock::ToolCall {
                id: id.clone(),
                tool: "extract".into(),
                args_summary: "".into(),
                state: ToolState::Running,
            });
            sink.update_tool_state(&id, ToolState::Done);
            let v = blocks.get_untracked();
            // Index 0 is the prepended SystemNote. ToolCall is at index 1.
            match &v[1] {
                ChatBlock::ToolCall { state, .. } => assert_eq!(*state, ToolState::Done),
                _ => panic!(),
            }
        });
    }
}
