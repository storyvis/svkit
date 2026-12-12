//! Drive REST API client — thin typed wrappers over `svweb::http`.
//!
//! Each function composes the URL from `svtypes::drive::routes` and the request
//! body from the shared `svtypes::drive` types, then delegates to the unified
//! fetch client. Cookies flow automatically (same-origin).

#![cfg(target_arch = "wasm32")]

use crate::http::{self, ApiError};
use crate::transfer::UploadProgress;
use svtypes::drive::{
    self, ContainerKind, CreateFolderRequest, DriveRootResponse, ListAccessorsResponse,
    ListFolderResponse, ListSharedResponse, ListTrashResponse, MoveFileRequest, MoveFolderRequest,
    MoveToTrashResponse, RenameFileRequest, RenameFolderRequest, ResourceAclResponse,
    ResourceLocationResponse, RestoreResponse, ShareWithUserRequest,
};
use wasm_bindgen::JsValue;

// Re-export so the rest of svdrive uses a single error type.
pub use crate::http::ApiError as DriveError;

// ── Reads ──────────────────────────────────────────────────────────────────

pub async fn get_drive_root() -> Result<DriveRootResponse, ApiError> {
    http::get_json(drive::routes::ROOT).await
}

pub async fn list_folder(id: &str) -> Result<ListFolderResponse, ApiError> {
    list_folder_page(id, None, None).await
}

/// Find a named child without downloading every sibling folder.
pub async fn find_child_folder(id: &str, name: &str) -> Result<Option<svtypes::Folder>, ApiError> {
    let url = format!(
        "{}?subfolder_name={}",
        drive::routes::folder(id),
        urlencoding::encode(name)
    );
    let page: ListFolderResponse = http::get_json(&url).await?;
    Ok(page.subfolders.into_iter().next())
}

pub async fn get_file(id: &str) -> Result<svtypes::File, ApiError> {
    http::get_json(&drive::routes::file(id)).await
}

pub async fn list_folder_page(
    id: &str,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<ListFolderResponse, ApiError> {
    let mut url = drive::routes::folder(id);
    let mut sep = '?';
    if let Some(limit) = limit {
        url.push(sep);
        url.push_str("limit=");
        url.push_str(&limit.to_string());
        sep = '&';
    }
    if let Some(cursor) = cursor {
        url.push(sep);
        url.push_str("cursor=");
        url.push_str(&urlencoding::encode(cursor));
    }
    http::get_json(&url).await
}

pub async fn breadcrumb(id: &str) -> Result<ResourceLocationResponse, ApiError> {
    http::get_json(&drive::routes::resource(id)).await
}

pub async fn list_shared() -> Result<ListSharedResponse, ApiError> {
    list_shared_page(None, None).await
}

pub async fn list_shared_page(
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<ListSharedResponse, ApiError> {
    let mut url = drive::routes::SHARED.to_string();
    let mut sep = '?';
    if let Some(limit) = limit {
        url.push(sep);
        url.push_str("limit=");
        url.push_str(&limit.to_string());
        sep = '&';
    }
    if let Some(cursor) = cursor {
        url.push(sep);
        url.push_str("cursor=");
        url.push_str(&urlencoding::encode(cursor));
    }
    http::get_json(&url).await
}

pub async fn get_resource_acl(id: &str) -> Result<ResourceAclResponse, ApiError> {
    http::get_json(&drive::routes::acl(id)).await
}

pub async fn list_accessors(id: &str) -> Result<ListAccessorsResponse, ApiError> {
    http::get_json(&drive::routes::acl_accessors(id)).await
}

pub async fn share_with_user_readonly(id: &str, email: &str) -> Result<(), ApiError> {
    http::put_json(
        &drive::routes::acl_user(id),
        &ShareWithUserRequest {
            email: Some(email.to_string()),
            user_id: None,
            read: true,
            write: false,
            share: false,
            delete: false,
            comment: false,
            lock: false,
        },
    )
    .await
}

pub async fn revoke_user_access(id: &str, user_id: &str) -> Result<(), ApiError> {
    let url = format!(
        "{}?user_id={}",
        drive::routes::acl_user(id),
        urlencoding::encode(user_id)
    );
    http::delete(&url).await
}

// ── Mutations ───────────────────────────────────────────────────────────────

pub async fn create_folder(parent: &str, name: &str) -> Result<(), ApiError> {
    http::post_json_no_content(
        drive::routes::FOLDERS,
        &CreateFolderRequest {
            parent_folder_id: parent.to_string(),
            name: name.to_string(),
            kind: ContainerKind::Folder,
        },
    )
    .await
}

pub async fn rename_folder(id: &str, name: &str) -> Result<(), ApiError> {
    http::patch_json(
        &drive::routes::folder(id),
        &RenameFolderRequest {
            name: name.to_string(),
        },
    )
    .await
}

pub async fn rename_file(id: &str, name: &str) -> Result<(), ApiError> {
    http::patch_json(
        &drive::routes::file(id),
        &RenameFileRequest {
            name: name.to_string(),
        },
    )
    .await
}

pub async fn move_folder(id: &str, dest: &str) -> Result<(), ApiError> {
    http::post_json_no_content(
        &drive::routes::folder_move(id),
        &MoveFolderRequest {
            destination_folder_id: dest.to_string(),
        },
    )
    .await
}

pub async fn move_file(id: &str, dest: &str) -> Result<(), ApiError> {
    http::post_json_no_content(
        &drive::routes::file_move(id),
        &MoveFileRequest {
            destination_folder_id: dest.to_string(),
        },
    )
    .await
}

/// Move to trash; the response names the trash it went to (personal or the
/// item's account trash).
pub async fn trash_folder(id: &str) -> Result<MoveToTrashResponse, ApiError> {
    http::post_json(&drive::routes::folder_trash(id), &()).await
}

pub async fn trash_file(id: &str) -> Result<MoveToTrashResponse, ApiError> {
    http::post_json(&drive::routes::file_trash(id), &()).await
}

/// The trash containers the caller can open (personal first, then accounts).
pub async fn list_trash() -> Result<ListTrashResponse, ApiError> {
    http::get_json(drive::routes::TRASH).await
}

/// Move a trashed item back where it was trashed from. A 409 means that is
/// unknown or gone: the caller picks a destination and moves it instead.
pub async fn restore_folder(id: &str) -> Result<(), ApiError> {
    http::post_json::<_, RestoreResponse>(&drive::routes::folder_restore(id), &())
        .await
        .map(|_| ())
}

pub async fn restore_file(id: &str) -> Result<(), ApiError> {
    http::post_json::<_, RestoreResponse>(&drive::routes::file_restore(id), &())
        .await
        .map(|_| ())
}

pub async fn delete_folder(id: &str) -> Result<(), ApiError> {
    http::delete(&drive::routes::folder(id)).await
}

pub async fn delete_file(id: &str) -> Result<(), ApiError> {
    http::delete(&drive::routes::file(id)).await
}

/// Files up to this size go in one request; larger ones are chunked (the
/// server's single-request cap is 100 MiB).
const SINGLE_UPLOAD_MAX: f64 = 90.0 * 1024.0 * 1024.0;
const PART_ATTEMPTS: u32 = 3;

/// Upload a single `File` (from an `<input>` or drag-drop) into `folder_id`.
/// A small file is sent as the raw body with its name in `?filename=`; a large
/// one is sent in parts that the server assembles. `on_progress` is told the
/// bytes in completed parts, then a separate finalizing stage. A single
/// request is indeterminate until it completes (Fetch has no upload events).
pub async fn upload_file(
    folder_id: &str,
    file: &web_sys::File,
    on_progress: impl Fn(UploadProgress),
) -> Result<(), ApiError> {
    let name = file.name();
    let encoded = urlencoding::encode(&name);
    let size = file.size();
    on_progress(UploadProgress::Sending {
        sent: 0,
        total: size as u64,
    });
    if size <= SINGLE_UPLOAD_MAX {
        let url = format!(
            "{}?filename={encoded}",
            drive::routes::folder_upload(folder_id)
        );
        return http::post_raw(&url, JsValue::from(file.clone()), None).await;
    }
    if size > drive::MAX_CHUNKED_FILE_BYTES as f64 {
        return Err(ApiError::net(format!(
            "{name} is over the 32 GiB upload limit"
        )));
    }
    let part_bytes = drive::upload_part_bytes(size as u64) as f64;
    let parts = (size / part_bytes).ceil() as u32;
    let upload_id = format!(
        "{:x}-{:x}",
        js_sys::Date::now() as u64,
        (js_sys::Math::random() * 4_294_967_296.0) as u64
    );
    for n in 0..parts {
        let start = f64::from(n) * part_bytes;
        let blob = file
            .slice_with_f64_and_f64(start, (start + part_bytes).min(size))
            .map_err(|e| ApiError::net(format!("{e:?}")))?;
        let url = drive::routes::upload_part(folder_id, &upload_id, n);
        let mut attempt = 1;
        loop {
            match http::put_raw(&url, JsValue::from(blob.clone()), None).await {
                Ok(()) => break,
                Err(e) if attempt >= PART_ATTEMPTS || e.is_unauthorized() => return Err(e),
                Err(_) => attempt += 1,
            }
        }
        on_progress(UploadProgress::Sending {
            sent: ((start + part_bytes).min(size)) as u64,
            total: size as u64,
        });
    }
    on_progress(UploadProgress::Finalizing);
    let url = format!(
        "{}?filename={encoded}&parts={parts}",
        drive::routes::upload_complete(folder_id, &upload_id)
    );
    http::post_empty(&url).await
}
