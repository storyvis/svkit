//! Generic reusable `ContextMenu` component.
//!
//! Renders a fixed-position popup menu at the given viewport coordinates.
//! Dismisses on outside pointer-down via a fullscreen backdrop, Escape key,
//! or after clicking any non-separator item. The Escape listener is detached
//! on unmount.

#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Describes the visual and behavioral role of a menu item.
#[derive(Clone)]
pub enum ItemKind {
    /// Normal action item.
    Normal,
    /// Destructive action (rendered in red). For Delete-style actions.
    Destructive,
    /// Visual separator. `label` / `on_click` are ignored.
    Separator,
}

/// A single menu item passed to [`ContextMenu`].
#[derive(Clone)]
pub struct ContextMenuItem {
    pub label: String,
    pub kind: ItemKind,
    /// Optional hint text on the right side (e.g. `"▸"` for submenus).
    pub hint: Option<String>,
    /// Optional colored dot rendered before the label (hex string).
    pub swatch_color: Option<String>,
    pub on_click: Callback<()>,
    /// If true (default), the menu closes after this item is clicked. Set
    /// false for items that re-open the menu at a different level (submenus).
    pub closes_menu: bool,
}

/// Floating context menu rendered at `(x, y)` in viewport space.
///
/// # Behaviour
/// - Entrance: 180 ms opacity + scale(0.96 → 1) animation.
/// - Viewport overflow correction: clamps position so the menu stays at
///   least 8 px from the right and bottom edges of the viewport.
/// - Outside pointer-down (via backdrop) and Escape both call `on_close`.
/// - Clicking an item calls the item's `on_click` and then `on_close`.
/// - The global Escape listener is removed when the component unmounts.
#[component]
pub fn ContextMenu(
    /// Viewport-space x coordinate (clientX from the source event).
    x: f64,
    /// Viewport-space y coordinate (clientY).
    y: f64,
    /// Menu items in render order. Use `ItemKind::Separator` for dividers.
    items: Vec<ContextMenuItem>,
    /// Called when the user dismisses the menu (click outside, Esc, or
    /// after clicking an item).
    on_close: Callback<()>,
) -> impl IntoView {
    let menu_ref: NodeRef<leptos::html::Ul> = NodeRef::new();

    // ── Viewport overflow correction ──────────────────────────────────────
    // Wrap (x, y) in signals so the Effect below can update them after
    // measuring the menu's bounding rect on first mount.
    let left_sig = RwSignal::new(x);
    let top_sig = RwSignal::new(y);

    {
        let menu_ref_clamp = menu_ref;
        Effect::new(move |_| {
            let Some(el) = menu_ref_clamp.get() else {
                return;
            };
            let rect = el.get_bounding_client_rect();
            let Some(win) = web_sys::window() else {
                return;
            };
            let vw = win
                .inner_width()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(1280.0);
            let vh = win
                .inner_height()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(800.0);
            let menu_w = rect.width();
            let menu_h = rect.height();

            let clamped_x = x.min(vw - menu_w - 8.0).max(8.0);
            let clamped_y = y.min(vh - menu_h - 8.0).max(8.0);

            if clamped_x != x {
                left_sig.set(clamped_x);
            }
            if clamped_y != y {
                top_sig.set(clamped_y);
            }
        });
    }

    // ── Escape key dismissal ──────────────────────────────────────────────
    {
        let on_close_esc = on_close;

        if let Some(win) = web_sys::window() {
            let closure: Closure<dyn FnMut(web_sys::KeyboardEvent)> =
                Closure::wrap(Box::new(move |ev: web_sys::KeyboardEvent| {
                    if ev.key() == "Escape" {
                        on_close_esc.run(());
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

    // ── Render ────────────────────────────────────────────────────────────
    // Wrap `items` in SendWrapper to satisfy Leptos's Send+Sync requirement
    // on view closure captures.
    let items_sw = SendWrapper::new(items);

    view! {
        <>
            <div class="context-menu-backdrop" on:pointerdown=move |_| on_close.run(())></div>
            <ul
                class="context-menu"
                node_ref=menu_ref
                style:left=move || format!("{}px", left_sig.get())
                style:top=move || format!("{}px", top_sig.get())
            >
                {move || {
                    items_sw.iter().map(|item| {
                        match item.kind {
                            ItemKind::Separator => view! {
                                <li class="context-menu-separator" aria-hidden="true"></li>
                            }.into_any(),
                            _ => {
                                let dest        = matches!(item.kind, ItemKind::Destructive);
                                let click       = item.on_click.clone();
                                let close       = on_close;
                                let closes_menu = item.closes_menu;
                                let label       = item.label.clone();
                                let hint        = item.hint.clone();
                                let swatch      = item.swatch_color.clone();
                                view! {
                                    <li
                                        class=if dest {
                                            "context-menu-item destructive"
                                        } else {
                                            "context-menu-item"
                                        }
                                        on:click=move |_| {
                                            click.run(());
                                            if closes_menu {
                                                close.run(());
                                            }
                                        }
                                    >
                                        {swatch.map(|c| view! {
                                            <span class="context-menu-swatch" style:background-color=c></span>
                                        })}
                                        <span class="context-menu-label">{label}</span>
                                        {hint.map(|h| view! {
                                            <span class="context-menu-hint">{h}</span>
                                        })}
                                    </li>
                                }.into_any()
                            }
                        }
                    }).collect_view()
                }}
            </ul>
        </>
    }
}
