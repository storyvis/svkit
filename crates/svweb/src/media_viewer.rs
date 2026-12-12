#![cfg(target_arch = "wasm32")]

use leptos::portal::Portal;
use leptos::prelude::*;

use crate::icons::{
    Download, FlipHorizontal, FlipVertical, Fullscreen, Maximize2, RotateCcw, RotateCw, X, ZoomIn,
    ZoomOut,
};

const DEFAULT_DOWNLOAD_NAME: &str = "storyvis-image.png";
const MIN_SCALE: f64 = 0.25;
const MAX_SCALE: f64 = 4.0;
const ZOOM_STEP: f64 = 1.2;

#[component]
pub fn MediaViewerStyles() -> impl IntoView {
    view! {
        <style>
            {r#"
.svweb-media-actions {
  position: absolute;
  top: 8px;
  right: 8px;
  z-index: 2;
  display: flex;
  gap: 6px;
  opacity: 0;
  pointer-events: none;
  transition: opacity 100ms cubic-bezier(0, 0, 0.2, 1);
}
.svweb-media-host:hover .svweb-media-actions,
.svweb-media-actions:hover {
  opacity: 1;
  pointer-events: auto;
}
.svweb-media-action-btn,
.svweb-media-toolbar__btn,
.svweb-media-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  color: var(--text, #fff);
  cursor: pointer;
  border: 1px solid color-mix(in srgb, var(--border-soft, rgba(255,255,255,0.08)) 78%, transparent);
  background: var(--glass-bg, rgba(18, 18, 22, 0.78));
  backdrop-filter: var(--glass-blur, blur(14px) saturate(120%));
  -webkit-backdrop-filter: var(--glass-blur, blur(14px) saturate(120%));
  transition: background 100ms cubic-bezier(0, 0, 0.2, 1), border-color 100ms cubic-bezier(0, 0, 0.2, 1), color 100ms cubic-bezier(0, 0, 0.2, 1);
}
.svweb-media-action-btn {
  width: 28px;
  height: 28px;
  border-radius: var(--radius-md, 8px);
}
.svweb-media-action-btn:hover,
.svweb-media-toolbar__btn:hover,
.svweb-media-close:hover {
  background: color-mix(in srgb, var(--bg-panel, #111) 88%, var(--text, #fff) 5%);
  border-color: color-mix(in srgb, var(--border, rgba(255,255,255,0.16)) 90%, transparent);
}
.svweb-media-action-btn[data-label]::after,
.svweb-media-toolbar__btn[data-label]::after,
.svweb-media-close[data-label]::after {
  content: attr(data-label);
  position: absolute;
  left: 50%;
  bottom: calc(100% + 10px);
  transform: translateX(-50%);
  background: var(--bg-card, #18181c);
  color: var(--text, #fff);
  padding: 6px 10px;
  border-radius: var(--radius-md, 8px);
  border: 1px solid var(--border-soft, rgba(255,255,255,0.08));
  font-size: var(--font-caption, 12px);
  font-weight: var(--font-weight-medium, 500);
  white-space: nowrap;
  opacity: 0;
  pointer-events: none;
  transition: opacity 120ms cubic-bezier(0, 0, 0.2, 1);
  z-index: 1;
}
.svweb-media-action-btn[data-label]:hover::after,
.svweb-media-toolbar__btn[data-label]:hover::after,
.svweb-media-close[data-label]:hover::after {
  opacity: 1;
}
.svweb-media-overlay {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 6, 8, 0.9);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  touch-action: none;
}
.svweb-media-stage {
  max-width: min(92vw, 1600px);
  max-height: calc(100vh - 164px);
  width: 100%;
  height: calc(100vh - 164px);
  display: grid;
  place-items: center;
  overflow: hidden;
}
.svweb-media-image {
  max-width: 100%;
  max-height: calc(100vh - 164px);
  width: auto;
  height: auto;
  border-radius: var(--radius-lg, 12px);
  box-shadow: var(--shadow, 0 20px 60px -20px rgba(0, 0, 0, 0.45));
  transform-origin: center center;
  will-change: transform;
  user-select: none;
}
.svweb-media-image.is-draggable {
  cursor: grab;
}
.svweb-media-image.is-dragging {
  cursor: grabbing;
}
.svweb-media-close {
  position: absolute;
  top: 20px;
  right: 20px;
  width: 36px;
  height: 36px;
  border-radius: 999px;
}
.svweb-media-toolbar {
  position: fixed;
  left: 50%;
  bottom: max(24px, env(safe-area-inset-bottom));
  transform: translateX(-50%);
  z-index: 81;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 8px;
  border: 1px solid var(--border-soft, rgba(255,255,255,0.08));
  border-radius: var(--radius-2xl, 24px);
  background: var(--glass-bg, rgba(18, 18, 22, 0.78));
  box-shadow: var(--shadow, 0 20px 60px -20px rgba(0, 0, 0, 0.45));
  backdrop-filter: var(--glass-blur, blur(14px) saturate(120%));
  -webkit-backdrop-filter: var(--glass-blur, blur(14px) saturate(120%));
}
.svweb-media-toolbar__btn {
  width: 40px;
  height: 40px;
  border-radius: var(--radius-pill, 999px);
}
.svweb-media-toolbar__separator {
  width: 1px;
  height: 22px;
  margin: 0 2px;
  background: var(--border-soft, rgba(255,255,255,0.08));
  opacity: 0.7;
}
"#}
        </style>
    }
}

#[component]
pub fn ImageViewer(
    src: String,
    #[prop(optional, into)] alt: String,
    #[prop(optional, into)] download_name: String,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let on_close = {
        let open = open;
        Callback::new(move |_| open.set(false))
    };
    let on_open = {
        let open = open;
        move |ev: web_sys::MouseEvent| {
            ev.stop_propagation();
            open.set(true);
        }
    };
    let on_download_inline = {
        let src = src.clone();
        let name = if download_name.is_empty() {
            DEFAULT_DOWNLOAD_NAME.to_string()
        } else {
            download_name.clone()
        };
        move |ev: web_sys::MouseEvent| {
            ev.stop_propagation();
            crate::download::start(&name, &src);
        }
    };
    let stop_pointer = move |ev: web_sys::PointerEvent| ev.stop_propagation();

    view! {
        <>
            <div class="svweb-media-actions" on:pointerdown=stop_pointer>
                <button
                    class="svweb-media-action-btn"
                    type="button"
                    aria-label="View fullscreen"
                    title="View fullscreen"
                    data-label="Fullscreen"
                    on:click=on_open
                >
                    <Maximize2 size=12 />
                </button>
                <button
                    class="svweb-media-action-btn"
                    type="button"
                    aria-label="Download image"
                    title="Download image"
                    data-label="Download"
                    on:click=on_download_inline
                >
                    <Download size=12 />
                </button>
            </div>

            <ImageLightbox
                src=src
                alt=alt
                download_name=download_name
                open=Signal::derive(move || open.get())
                on_close=on_close
            />
        </>
    }
}

#[component]
pub fn ImageLightbox(
    src: String,
    #[prop(optional, into)] alt: String,
    #[prop(optional, into)] download_name: String,
    #[prop(into)] open: Signal<bool>,
    on_close: Callback<()>,
) -> impl IntoView {
    let scale = RwSignal::new(1.0);
    let flip_x = RwSignal::new(false);
    let flip_y = RwSignal::new(false);
    let rotation_deg = RwSignal::new(0_i32);
    let pan_x = RwSignal::new(0.0);
    let pan_y = RwSignal::new(0.0);
    let fit_on_open = RwSignal::new(false);
    let drag_state: RwSignal<Option<(f64, f64, f64, f64)>> = RwSignal::new(None);
    let overlay_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let stage_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let image_ref: NodeRef<leptos::html::Img> = NodeRef::new();
    let src_value = StoredValue::new(src);
    let alt_value = StoredValue::new(alt);
    let file_name = StoredValue::new(if download_name.is_empty() {
        DEFAULT_DOWNLOAD_NAME.to_string()
    } else {
        download_name
    });

    let apply_fit = {
        let scale = scale;
        let pan_x = pan_x;
        let pan_y = pan_y;
        move || {
            let (Some(img), Some(stage)) = (image_ref.get_untracked(), stage_ref.get_untracked())
            else {
                return;
            };
            // Fit against the CSS-fitted (rendered) size, which `scale()` multiplies.
            let natural = (
                f64::from(img.natural_width()),
                f64::from(img.natural_height()),
            );
            let rendered = (
                f64::from(img.client_width()),
                f64::from(img.client_height()),
            );
            let stage = (
                f64::from(stage.client_width()),
                f64::from(stage.client_height()),
            );
            if let Some(next) = crate::media_fit::fit_scale(natural, rendered, stage, MAX_SCALE) {
                scale.set(next);
                pan_x.set(0.0);
                pan_y.set(0.0);
            }
        }
    };

    let reset_view = {
        let scale = scale;
        let flip_x = flip_x;
        let flip_y = flip_y;
        let rotation_deg = rotation_deg;
        let pan_x = pan_x;
        let pan_y = pan_y;
        move || {
            scale.set(1.0);
            flip_x.set(false);
            flip_y.set(false);
            rotation_deg.set(0);
            pan_x.set(0.0);
            pan_y.set(0.0);
        }
    };

    Effect::new(move |_| {
        if !open.get() {
            return;
        }
        reset_view();
        fit_on_open.set(true);
        if let Some(el) = overlay_ref.get() {
            let _ = el.focus();
        }
    });

    let on_close_click = move |ev: web_sys::MouseEvent| {
        ev.stop_propagation();
        on_close.run(());
    };
    let on_stage_click = move |ev: web_sys::MouseEvent| ev.stop_propagation();
    let on_overlay_keydown = move |ev: leptos::ev::KeyboardEvent| match ev.key().as_str() {
        "Escape" => on_close.run(()),
        "+" | "=" => scale.update(|s| *s = (*s * ZOOM_STEP).clamp(MIN_SCALE, MAX_SCALE)),
        "-" | "_" => scale.update(|s| *s = (*s / ZOOM_STEP).clamp(MIN_SCALE, MAX_SCALE)),
        "0" => reset_view(),
        "f" | "F" => apply_fit(),
        "h" | "H" => flip_x.update(|v| *v = !*v),
        "v" | "V" => flip_y.update(|v| *v = !*v),
        "r" => rotation_deg.update(|deg| *deg = (*deg + 90).rem_euclid(360)),
        "R" => rotation_deg.update(|deg| *deg = (*deg - 90).rem_euclid(360)),
        _ => {}
    };
    let on_stage_pointermove = move |ev: web_sys::PointerEvent| {
        if let Some((start_x, start_y, base_x, base_y)) = drag_state.get_untracked() {
            let dx = ev.client_x() as f64 - start_x;
            let dy = ev.client_y() as f64 - start_y;
            pan_x.set(base_x + dx);
            pan_y.set(base_y + dy);
        }
    };
    let clear_drag = move |_| drag_state.set(None);
    let on_image_pointerdown = move |ev: web_sys::PointerEvent| {
        ev.stop_propagation();
        if scale.get_untracked() <= 1.0 {
            return;
        }
        drag_state.set(Some((
            ev.client_x() as f64,
            ev.client_y() as f64,
            pan_x.get_untracked(),
            pan_y.get_untracked(),
        )));
    };

    let on_download = {
        let src_value = src_value;
        move |_| {
            crate::download::start(&file_name.get_value(), &src_value.get_value());
        }
    };
    let zoom_in = move |_| scale.update(|s| *s = (*s * ZOOM_STEP).clamp(MIN_SCALE, MAX_SCALE));
    let zoom_out = move |_| scale.update(|s| *s = (*s / ZOOM_STEP).clamp(MIN_SCALE, MAX_SCALE));
    let on_fit = move |_| apply_fit();
    let on_flip_x = move |_| flip_x.update(|v| *v = !*v);
    let on_flip_y = move |_| flip_y.update(|v| *v = !*v);
    let on_rotate = move |_| rotation_deg.update(|deg| *deg = (*deg + 90).rem_euclid(360));
    let on_reset = move |_| reset_view();

    let image_transform = move || {
        let sx = if flip_x.get() {
            -scale.get()
        } else {
            scale.get()
        };
        let sy = if flip_y.get() {
            -scale.get()
        } else {
            scale.get()
        };
        let rot = rotation_deg.get();
        let tx = pan_x.get();
        let ty = pan_y.get();
        format!("translate({tx}px, {ty}px) rotate({rot}deg) scale({sx}, {sy})")
    };
    let image_class = move || {
        if drag_state.get().is_some() {
            "svweb-media-image is-draggable is-dragging"
        } else if scale.get() > 1.0 {
            "svweb-media-image is-draggable"
        } else {
            "svweb-media-image"
        }
    };

    let on_image_load = move |_: web_sys::Event| {
        if fit_on_open.get_untracked() {
            apply_fit();
            fit_on_open.set(false);
        }
    };

    view! {
        <Show when=move || open.get()>
            <Portal>
                <div
                    node_ref=overlay_ref
                    class="svweb-media-overlay"
                    tabindex="0"
                    on:click=move |_| on_close.run(())
                    on:keydown=on_overlay_keydown
                    on:pointermove=on_stage_pointermove
                    on:pointerup=clear_drag
                    on:pointercancel=clear_drag
                    on:pointerleave=clear_drag
                >
                    <button
                        class="svweb-media-close"
                        type="button"
                        aria-label="Close viewer"
                        data-label="Close"
                        on:click=on_close_click
                    >
                        <X size=16 />
                    </button>
                    <div node_ref=stage_ref class="svweb-media-stage" on:click=on_stage_click>
                        <img
                            node_ref=image_ref
                            class=image_class
                            src=move || src_value.get_value()
                            alt=move || alt_value.get_value()
                            style:transform=image_transform
                            on:load=on_image_load
                            on:pointerdown=on_image_pointerdown
                            draggable="false"
                        />
                    </div>
                    <div class="svweb-media-toolbar" on:click=on_stage_click>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Zoom out" title="Zoom out (-)" data-label="Zoom Out" on:click=zoom_out><ZoomOut size=16 /></button>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Zoom in" title="Zoom in (+)" data-label="Zoom In" on:click=zoom_in><ZoomIn size=16 /></button>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Reset view" title="Reset view (0)" data-label="Reset View" on:click=on_reset><RotateCcw size=16 /></button>
                        <span class="svweb-media-toolbar__separator"></span>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Fit to screen" title="Fit to screen (F)" data-label="Fit to Screen" on:click=on_fit><Fullscreen size=16 /></button>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Rotate clockwise" title="Rotate clockwise (R)" data-label="Rotate Clockwise" on:click=on_rotate><RotateCw size=16 /></button>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Flip horizontal" title="Flip horizontal (H)" data-label="Flip Horizontal" on:click=on_flip_x><FlipHorizontal size=16 /></button>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Flip vertical" title="Flip vertical (V)" data-label="Flip Vertical" on:click=on_flip_y><FlipVertical size=16 /></button>
                        <span class="svweb-media-toolbar__separator"></span>
                        <button class="svweb-media-toolbar__btn" type="button" aria-label="Download image" title="Download image" data-label="Download" on:click=on_download><Download size=16 /></button>
                    </div>
                </div>
            </Portal>
        </Show>
    }
}
