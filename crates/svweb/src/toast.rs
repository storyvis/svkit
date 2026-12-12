//! Toast notifications: one queue per app, rendered by [`ToastHost`].
//!
//! Push from anywhere with [`error`], [`error_with_action`], [`success`] or
//! [`info`]: event handlers, `spawn_local` futures, plain functions. There is
//! no handle to capture first, because most failures surface inside a spawned
//! future, where `use_context` finds no owner. [`show`] takes everything at
//! once, for an app that wraps these in its own helpers.
//!
//! The host renders through [`Portal`], a direct child of `<body>`, for the
//! same reason as [`crate::PopoverMenu`]: a `position: fixed` element inside a
//! transformed or filtered ancestor is placed against that ancestor, not the
//! viewport.
//!
//! Text shown here is for people. Pass a `svtypes::user_error` sentence or
//! [`crate::http::ApiError::user_message`], never raw error text.

#![cfg(target_arch = "wasm32")]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::portal::Portal;
use leptos::prelude::*;

use crate::icons::{CircleAlert, CircleCheck, Info, X};
use crate::mark::{GridMark, Mark};

/// How long a toast stays up. Errors stay longer: they usually ask the reader
/// to do something.
const NOTICE_MS: u64 = 5_000;
const ERROR_MS: u64 = 9_000;
/// Beyond this many, the oldest toast makes room.
const MAX_VISIBLE: usize = 3;

/// What a toast reports: a neutral notice, a confirmation, or a failure.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone)]
struct Toast {
    id: u64,
    kind: ToastKind,
    title: String,
    body: String,
    /// Button label; the callback lives in `ACTIONS`, keyed by `id`, since a
    /// closure is not `Send` and the queue signal needs its items to be.
    action: Option<String>,
    progress: bool,
    /// Dismissed and fading out (`sv-toast--out`); removed a moment later.
    leaving: bool,
}

type Queue = RwSignal<Vec<Toast>>;

/// A notification's identity, also provided to custom `Extra` content.
#[derive(Clone, Copy)]
pub struct ToastHandle {
    queue: Queue,
    id: u64,
}

impl ToastHandle {
    pub fn update(self, title: String) {
        self.queue.try_update(|toasts| {
            if let Some(toast) = toasts.iter_mut().find(|t| t.id == self.id) {
                toast.title = title;
            }
        });
    }

    pub fn dismiss(self) {
        dismiss(self.queue, self.id);
    }
}

/// A toast's button: its label and what it runs.
pub type Action = (String, Rc<dyn Fn()>);
/// Builds what a toast shows under its text, such as a disclosure of the ids
/// to quote when reporting a failure.
pub type Extra = Rc<dyn Fn() -> AnyView>;

thread_local! {
    static QUEUE: Cell<Option<Queue>> = const { Cell::new(None) };
    static NEXT_ID: Cell<u64> = const { Cell::new(0) };
    static ACTIONS: RefCell<HashMap<u64, Rc<dyn Fn()>>> = RefCell::new(HashMap::new());
    /// Kept beside the queue like `ACTIONS`: a view is not `Send` either.
    static EXTRAS: RefCell<HashMap<u64, Extra>> = RefCell::new(HashMap::new());
    /// Set by the host: errors stay until dismissed.
    static KEEP_ERRORS: Cell<bool> = const { Cell::new(false) };
}

/// Show an error. `title` says what failed ("Couldn't rename the frame"),
/// `body` says what to do about it.
pub fn error(title: impl Into<String>, body: impl Into<String>) {
    show(ToastKind::Error, title.into(), body.into(), None, None);
}

/// [`error`] with a button, e.g. "Retry". Pressing it closes the toast.
pub fn error_with_action(
    title: impl Into<String>,
    body: impl Into<String>,
    label: impl Into<String>,
    on_action: impl Fn() + 'static,
) {
    let action: Rc<dyn Fn()> = Rc::new(on_action);
    show(
        ToastKind::Error,
        title.into(),
        body.into(),
        Some((label.into(), action)),
        None,
    );
}

/// Confirm something finished.
pub fn success(title: impl Into<String>) {
    show(ToastKind::Success, title.into(), String::new(), None, None);
}

/// A neutral notice ("Nothing to play yet").
pub fn info(title: impl Into<String>) {
    show(ToastKind::Info, title.into(), String::new(), None, None);
}

/// Any toast: `body` may be empty; `action` is a button that closes the toast
/// and runs; `extra` renders under the text.
pub fn show(
    kind: ToastKind,
    title: String,
    body: String,
    action: Option<Action>,
    extra: Option<Extra>,
) {
    enqueue(kind, title, body, action, extra, false);
}

/// A persistent, updateable notice. Active transfers aren't evicted by other
/// messages or dismissible as if cancelling the operation. Its owner ends it.
pub fn progress(title: String) -> Option<ToastHandle> {
    enqueue(ToastKind::Info, title, String::new(), None, None, true)
}

fn enqueue(
    kind: ToastKind,
    title: String,
    body: String,
    action: Option<Action>,
    extra: Option<Extra>,
    progress: bool,
) -> Option<ToastHandle> {
    let Some(queue) = QUEUE.with(Cell::get) else {
        // No host on this page (or not mounted yet): the console is all
        // that is left.
        web_sys::console::warn_1(&format!("{title} {body}").into());
        return None;
    };
    // Plain repeated failures collapse. Actionable notices must remain
    // distinct: identically worded Undo buttons can target different files.
    let actionable = action.is_some() || extra.is_some();
    if !progress
        && !actionable
        && queue.with_untracked(|v| {
            v.iter()
                .any(|t| !t.progress && t.title == title && t.body == body)
        })
    {
        return None;
    }
    let id = NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    });
    let label = action.map(|(label, run)| {
        ACTIONS.with(|a| a.borrow_mut().insert(id, run));
        label
    });
    if let Some(extra) = extra {
        EXTRAS.with(|e| e.borrow_mut().insert(id, extra));
    }
    queue.update(|v| {
        v.push(Toast {
            id,
            kind,
            title,
            body,
            action: label,
            progress,
            leaving: false,
        });
        let mut overflow = v
            .iter()
            .filter(|t| !t.progress)
            .count()
            .saturating_sub(MAX_VISIBLE);
        v.retain(|t| {
            if t.progress || overflow == 0 {
                return true;
            }
            overflow -= 1;
            ACTIONS.with(|a| a.borrow_mut().remove(&t.id));
            EXTRAS.with(|e| e.borrow_mut().remove(&t.id));
            false
        });
    });
    let handle = ToastHandle { queue, id };
    if progress {
        return Some(handle);
    }
    let ms = match kind {
        ToastKind::Error if KEEP_ERRORS.with(Cell::get) => return Some(handle),
        ToastKind::Error => ERROR_MS,
        _ if actionable => 8_000,
        _ => NOTICE_MS,
    };
    set_timeout(move || dismiss(queue, id), Duration::from_millis(ms));
    Some(handle)
}

/// How long a dismissed toast takes to fade (`--duration-base`).
const LEAVE_MS: u64 = 180;

fn dismiss(queue: Queue, id: u64) {
    ACTIONS.with(|a| a.borrow_mut().remove(&id));
    // `try_`: the timer can outlive the host.
    queue.try_update(|v| {
        v.iter_mut()
            .filter(|t| t.id == id)
            .for_each(|t| t.leaving = true)
    });
    set_timeout(
        move || {
            EXTRAS.with(|e| e.borrow_mut().remove(&id));
            queue.try_update(|v| v.retain(|t| t.id != id));
        },
        Duration::from_millis(LEAVE_MS),
    );
}

/// Renders the app's toasts, bottom right. Mount exactly once, at the root.
#[component]
pub fn ToastHost(
    /// Errors stay until dismissed, instead of closing on a timer.
    #[prop(optional)]
    keep_errors: bool,
    #[prop(optional, into)] class: String,
) -> impl IntoView {
    let queue: Queue = RwSignal::new(Vec::new());
    QUEUE.with(|q| q.set(Some(queue)));
    KEEP_ERRORS.with(|k| k.set(keep_errors));
    on_cleanup(|| {
        QUEUE.with(|q| q.set(None));
        ACTIONS.with(|a| a.borrow_mut().clear());
        EXTRAS.with(|e| e.borrow_mut().clear());
    });

    view! {
        <Portal>
            <section class=format!("sv-toasts {class}") aria-label="Notifications">
                <For each=move || queue.get() key=|t| t.id let:toast>
                    <ToastCard toast=toast queue=queue />
                </For>
            </section>
        </Portal>
    }
}

#[component]
fn ToastCard(toast: Toast, queue: Queue) -> impl IntoView {
    let id = toast.id;
    provide_context(ToastHandle { queue, id });
    let title = move || {
        queue.with(|v| {
            v.iter()
                .find(|t| t.id == id)
                .map(|t| t.title.clone())
                .unwrap_or_default()
        })
    };
    let leaving = move || queue.with(|v| v.iter().any(|t| t.id == id && t.leaving));
    // Errors interrupt (`alert`); confirmations wait their turn (`status`).
    let (class, role) = match toast.kind {
        ToastKind::Error => ("sv-toast sv-toast--error", "alert"),
        ToastKind::Success => ("sv-toast sv-toast--success", "status"),
        ToastKind::Info => ("sv-toast", "status"),
    };
    let icon = match toast.kind {
        // Work under way (an upload, a download being prepared).
        _ if toast.progress => view! { <GridMark kind=Mark::Orbit /> }.into_any(),
        ToastKind::Error => view! { <CircleAlert size=16 /> }.into_any(),
        ToastKind::Success => view! { <CircleCheck size=16 /> }.into_any(),
        ToastKind::Info => view! { <Info size=16 /> }.into_any(),
    };
    let run_action = move |_| {
        let action = ACTIONS.with(|a| a.borrow().get(&id).cloned());
        dismiss(queue, id);
        if let Some(run) = action {
            run();
        }
    };
    let body = toast.body;
    let extra = EXTRAS.with(|e| e.borrow().get(&id).cloned());

    view! {
        <div class=class class:sv-toast--progress=toast.progress class:sv-toast--out=leaving role=role aria-atomic="true">
            <span class="sv-toast__icon" aria-hidden="true">{icon}</span>
            <div class="sv-toast__text">
                <p class="sv-toast__title">{title}</p>
                {(!body.is_empty()).then(|| view! { <p class="sv-toast__body">{body}</p> })}
                {toast.action.map(|label| view! {
                    <button type="button" class="sv-toast__action" on:click=run_action>
                        {label}
                    </button>
                })}
                {extra.map(|extra| extra())}
            </div>
            {(!toast.progress).then(|| view! { <button
                type="button"
                class="sv-toast__close"
                aria-label="Dismiss notification"
                on:click=move |_| dismiss(queue, id)
            >
                <X size=14 />
            </button> })}
        </div>
    }
}
