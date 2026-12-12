//! Browser-streamed downloads with a same-origin permission/existence check.
//! Never buffers the file in WASM or claims that saving to disk has completed.

use crate::{http, toast, transfer::TransferNotice};
use wasm_bindgen::JsCast;

pub fn start(filename: &str, url: &str) {
    let (filename, url) = (filename.to_string(), url.to_string());
    leptos::task::spawn_local(async move {
        let notice = TransferNotice::new("Preparing download…");
        let result = async {
            let window =
                web_sys::window().ok_or_else(|| http::ApiError::net("No browser window"))?;
            let base = window.location().href().map_err(js_error)?;
            let target = web_sys::Url::new_with_base(&url, &base).map_err(js_error)?;
            // Native cross-origin downloads don't require CORS; probing them
            // would. For API redirects the HEAD check stops at the redirect.
            if matches!(target.protocol().as_str(), "http:" | "https:")
                && target.origin() == window.location().origin().map_err(js_error)?
            {
                http::check_download(&target.href()).await?;
            }
            trigger(&filename, &target.href())
        }
        .await;
        match result {
            Ok(()) => {
                drop(notice);
                toast::info("Download requested. Check your browser's downloads for progress.");
            }
            Err(error) => notice.error(format!(
                "Could not download the file. {}",
                error.user_message()
            )),
        }
    });
}

fn js_error(error: wasm_bindgen::JsValue) -> http::ApiError {
    http::ApiError::net(format!("{error:?}"))
}

fn trigger(filename: &str, url: &str) -> Result<(), http::ApiError> {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| http::ApiError::net("No browser document"))?;
    let anchor = document
        .create_element("a")
        .map_err(js_error)?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|e| js_error(e.into()))?;
    anchor.set_href(url);
    anchor.set_download(filename);
    let body = document
        .body()
        .ok_or_else(|| http::ApiError::net("No document body"))?;
    body.append_child(&anchor).map_err(js_error)?;
    anchor.click();
    anchor.remove();
    Ok(())
}
