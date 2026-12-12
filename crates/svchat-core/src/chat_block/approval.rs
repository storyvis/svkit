//! Approval block: one change an agent proposes, which only the user's own click on
//! Approve lets through. Once answered it stays in the thread as a record of what happened.
#![cfg(target_arch = "wasm32")]

use crate::chat_block::types::{AgentAction, ApprovalState};
use leptos::prelude::*;

#[component]
pub fn ApprovalBlock(
    title: String,
    detail: String,
    state: ApprovalState,
    approve: AgentAction,
    decline: AgentAction,
    on_action: Callback<AgentAction>,
) -> impl IntoView {
    let (class, outcome) = match &state {
        ApprovalState::Pending => ("sb-approval sb-approval--pending", None),
        ApprovalState::Running => ("sb-approval sb-approval--running", Some("Approved. Working on it…".to_string())),
        ApprovalState::Approved => ("sb-approval sb-approval--done", Some("Approved by you. The request was accepted.".to_string())),
        ApprovalState::Declined => ("sb-approval sb-approval--declined", Some("Not run. Nothing was changed.".to_string())),
        ApprovalState::Failed(why) => ("sb-approval sb-approval--failed", Some(format!("Approved by you, but it was refused: {why}"))),
        ApprovalState::Unknown => (
            "sb-approval sb-approval--failed",
            Some("Approved by you, then stopped before an answer came back. It may have gone through: check the resource.".to_string()),
        ),
    };
    let pending = state == ApprovalState::Pending;
    let label = title.clone();
    view! {
        <div class=class role="group" aria-label=label>
            <p class="sb-approval__eyebrow">{if pending { "Needs your approval" } else { "Proposed change" }}</p>
            <p class="sb-approval__title">{title}</p>
            <p class="sb-approval__detail">{detail}</p>
            {pending.then(|| view! {
                <div class="sb-approval__actions">
                    <button class="ui-button ui-button--primary ui-button--sm" type="button"
                        on:click=move |_| on_action.run(approve.clone())>"Approve"</button>
                    <button class="ui-button ui-button--secondary ui-button--sm" type="button"
                        on:click=move |_| on_action.run(decline.clone())>"Decline"</button>
                </div>
            })}
            {outcome.map(|text| view! { <p class="sb-approval__outcome" role="status">{text}</p> })}
        </div>
    }
}
