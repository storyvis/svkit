//! `PopoverMenu` — shared trigger-anchored dropdown.
//!
//! Renders its content through [`leptos::portal::Portal`], i.e. as a direct
//! child of `<body>`, instead of in place. This matters: a plain
//! `position: fixed` popover nested inside an ancestor that has a
//! `transform`, `filter`, or `backdrop-filter` (common for glass-panel chrome
//! in this app) gets that ancestor as its containing block instead of the
//! viewport, so `inset: 0` silently covers only that ancestor's box — an
//! outside-click scrim built that way never receives clicks for the rest of
//! the screen. Portaling to `<body>` sidesteps the problem entirely rather
//! than fighting it with z-index.
//!
//! Dismisses on outside pointerdown, Escape, or when `open` is set to
//! `false` by the caller (e.g. after clicking a menu item). Position is
//! computed from the trigger's `getBoundingClientRect()` and opens upward
//! (this app's popover triggers all sit near the bottom of the viewport);
//! `align` picks which horizontal edge of the trigger the menu hangs from.

#![cfg(target_arch = "wasm32")]

use leptos::html;
use leptos::portal::Portal;
use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Which edge of the trigger the menu's corresponding edge aligns to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PopoverAlign {
    /// Menu's left edge aligns with the trigger's left edge.
    Start,
    /// Menu's right edge aligns with the trigger's right edge.
    End,
}

#[component]
pub fn PopoverMenu(
    /// The trigger button this menu is anchored to. Caller owns and renders
    /// the trigger itself; this component only measures it for positioning.
    trigger_ref: NodeRef<html::Button>,
    open: RwSignal<bool>,
    #[prop(default = PopoverAlign::Start)] align: PopoverAlign,
    children: ChildrenFn,
) -> impl IntoView {
    let bottom_px = RwSignal::new(0.0_f64);
    let side_px = RwSignal::new(0.0_f64);

    Effect::new(move |_| {
        if !open.get() {
            return;
        }
        let Some(el) = trigger_ref.get() else { return };
        let rect = el.get_bounding_client_rect();
        let Some(win) = web_sys::window() else { return };
        let vh = win
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(800.0);
        let vw = win
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(1280.0);
        bottom_px.set((vh - rect.top() + 10.0).max(8.0));
        side_px.set(match align {
            PopoverAlign::Start => rect.left().max(8.0),
            PopoverAlign::End => (vw - rect.right()).max(8.0),
        });
    });

    // Escape dismissal — mirrors `svweb::context_menu::ContextMenu`.
    {
        if let Some(win) = web_sys::window() {
            let closure: Closure<dyn FnMut(web_sys::KeyboardEvent)> =
                Closure::wrap(Box::new(move |ev: web_sys::KeyboardEvent| {
                    if ev.key() == "Escape" && open.get_untracked() {
                        open.set(false);
                    }
                }) as Box<dyn FnMut(web_sys::KeyboardEvent)>);

            let _ =
                win.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());

            let fn_ref = closure.as_ref().unchecked_ref::<js_sys::Function>().clone();
            let closure_sw = SendWrapper::new(closure);

            // The cleanup owns the closure: it must outlive the listener. (A bare
            // `let _ = closure_sw;` captures nothing under Rust 2021, so the
            // closure was dropped at once and every keypress hit a dropped closure.)
            on_cleanup(move || {
                if let Some(w) = web_sys::window() {
                    let _ = w.remove_event_listener_with_callback("keydown", &fn_ref);
                }
                drop(closure_sw);
            });
        }
    }

    let stop_wheel = |ev: web_sys::WheelEvent| ev.stop_propagation();
    let stop_pointerdown = |ev: web_sys::PointerEvent| ev.stop_propagation();

    view! {
        <Show when=move || open.get()>
            {
                // `children` (an `Arc<dyn Fn>`) must be cloned before it's
                // moved into this inner `Portal` closure — otherwise the
                // first call of the outer `Show` closure would move it away
                // for good, leaving nothing for the next open/close cycle.
                let children = children.clone();
                view! {
                    <Portal>
                        <div class="sb-popover-scrim" on:pointerdown=move |_| open.set(false)></div>
                        <div
                            class="sb-popover-menu sb-scroll-thin"
                            role="menu"
                            style:bottom=move || format!("{}px", bottom_px.get())
                            style:left=move || if align == PopoverAlign::Start { format!("{}px", side_px.get()) } else { "auto".to_string() }
                            style:right=move || if align == PopoverAlign::End { format!("{}px", side_px.get()) } else { "auto".to_string() }
                            on:wheel=stop_wheel
                            on:pointerdown=stop_pointerdown
                        >
                            {children()}
                        </div>
                    </Portal>
                }
            }
        </Show>
    }
}
