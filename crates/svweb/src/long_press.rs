//! Long-press detection for touch pointers.
//!
//! iOS Safari never fires `contextmenu` on long-press, so touch UIs need an
//! explicit timer: a `pointerdown` of type `"touch"` arms a ~500 ms timeout
//! that is cancelled by `pointerup`/`pointercancel` or by moving more than a
//! small tolerance. When the timer fires, the callback receives the press's
//! client coordinates — call sites typically open their context menu there.
//!
//! Wiring (all four handlers on the same element; pointer events bubble, so
//! container-level move/up handlers do not interfere):
//!
//! ```ignore
//! let lp = LongPress::new(move |x, y| menu.set(Some((x, y))));
//! view! {
//!     <div
//!         on:pointerdown={let lp = lp.clone(); move |ev| lp.on_pointerdown(&ev)}
//!         on:pointermove={let lp = lp.clone(); move |ev| lp.on_pointermove(&ev)}
//!         on:pointerup={let lp = lp.clone(); move |_| lp.cancel()}
//!         on:pointercancel={let lp = lp.clone(); move |_| lp.cancel()}
//!     />
//! }
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::PointerEvent;

/// Hold duration before the long-press fires.
const LONG_PRESS_MS: i32 = 500;
/// Movement beyond this many client px cancels the press (it's a drag/scroll).
const MOVE_TOLERANCE_PX: f64 = 8.0;

struct Pending {
    pointer_id: i32,
    start: (f64, f64),
    timeout_id: i32,
    /// Keeps the timeout callback alive; dropped on cancel or after firing.
    _closure: Closure<dyn FnMut()>,
}

struct Inner {
    pending: RefCell<Option<Pending>>,
    on_fire: Box<dyn Fn(f64, f64)>,
}

/// Cloneable long-press detector. One instance per pressable element.
#[derive(Clone)]
pub struct LongPress {
    inner: Rc<Inner>,
}

impl LongPress {
    /// `on_fire(x, y)` runs after an uninterrupted [`LONG_PRESS_MS`] touch
    /// hold, with the press's client coordinates.
    pub fn new(on_fire: impl Fn(f64, f64) + 'static) -> Self {
        Self {
            inner: Rc::new(Inner {
                pending: RefCell::new(None),
                on_fire: Box::new(on_fire),
            }),
        }
    }

    /// Arm the timer. No-op for non-touch pointers.
    pub fn on_pointerdown(&self, ev: &PointerEvent) {
        if ev.pointer_type() != "touch" {
            return;
        }
        self.cancel();
        let Some(win) = web_sys::window() else {
            return;
        };
        let (x, y) = (ev.client_x() as f64, ev.client_y() as f64);
        let inner = self.inner.clone();
        let closure = Closure::wrap(Box::new(move || {
            // Take pending first so `cancel` inside `on_fire` is a no-op.
            // Dropping `Pending` here drops this closure mid-invocation, which
            // wasm-bindgen defers until the call returns.
            if inner.pending.borrow_mut().take().is_some() {
                (inner.on_fire)(x, y);
            }
        }) as Box<dyn FnMut()>);
        let Ok(timeout_id) = win.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            LONG_PRESS_MS,
        ) else {
            return;
        };
        *self.inner.pending.borrow_mut() = Some(Pending {
            pointer_id: ev.pointer_id(),
            start: (x, y),
            timeout_id,
            _closure: closure,
        });
    }

    /// Cancel if the armed pointer moved beyond [`MOVE_TOLERANCE_PX`].
    pub fn on_pointermove(&self, ev: &PointerEvent) {
        let moved_too_far = {
            let pending = self.inner.pending.borrow();
            match pending.as_ref() {
                Some(p) if p.pointer_id == ev.pointer_id() => {
                    let dx = ev.client_x() as f64 - p.start.0;
                    let dy = ev.client_y() as f64 - p.start.1;
                    dx.hypot(dy) > MOVE_TOLERANCE_PX
                }
                _ => false,
            }
        };
        if moved_too_far {
            self.cancel();
        }
    }

    /// Disarm the timer (pointerup / pointercancel / new press). Idempotent.
    pub fn cancel(&self) {
        if let Some(p) = self.inner.pending.borrow_mut().take()
            && let Some(win) = web_sys::window()
        {
            win.clear_timeout_with_handle(p.timeout_id);
        }
    }
}
