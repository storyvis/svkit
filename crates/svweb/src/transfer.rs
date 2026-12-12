//! Transfer state and notifications shared by browser SPAs.

/// Only acknowledged bytes count as sent. Finalizing is not upload success.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadProgress {
    Sending { sent: u64, total: u64 },
    Finalizing,
}

impl UploadProgress {
    pub fn label(self, name: &str) -> String {
        match self {
            Self::Sending { sent: 0, .. } | Self::Sending { total: 0, .. } => {
                format!("Uploading {name}…")
            }
            Self::Sending { sent, total } => {
                let percent = u128::from(sent.min(total)) * 100 / u128::from(total);
                format!("Uploading {name} ({percent}%)…")
            }
            Self::Finalizing => format!("Finalizing {name}…"),
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn snapshot_files(files: &web_sys::FileList) -> Vec<web_sys::File> {
    // FileList is live: input clearing and the end of a drop event can empty
    // it before a spawned task first runs. Capture File objects synchronously.
    (0..files.length()).filter_map(|i| files.get(i)).collect()
}

/// Owned by a transfer future, rather than its launching form. The shared
/// app-root host keeps it visible across in-app navigation. Dropping a future
/// also removes its progress notice.
#[cfg(target_arch = "wasm32")]
pub struct TransferNotice(Option<crate::toast::ToastHandle>);

#[cfg(target_arch = "wasm32")]
impl TransferNotice {
    pub fn new(message: impl Into<String>) -> Self {
        Self(crate::toast::progress(message.into()))
    }

    pub fn update(&self, message: impl Into<String>) {
        if let Some(handle) = self.0 {
            handle.update(message.into());
        }
    }

    pub fn success(self, message: impl Into<String>) {
        drop(self);
        crate::toast::success(message);
    }

    pub fn error(self, message: impl Into<String>) {
        drop(self);
        crate::toast::error("Transfer failed", message);
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for TransferNotice {
    fn drop(&mut self) {
        if let Some(handle) = self.0 {
            handle.dismiss();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UploadProgress;

    #[test]
    fn progress_distinguishes_uploading_from_finalizing() {
        assert_eq!(
            UploadProgress::Sending { sent: 0, total: 0 }.label("empty"),
            "Uploading empty…"
        );
        assert_eq!(
            UploadProgress::Sending {
                sent: 32,
                total: 90
            }
            .label("zip"),
            "Uploading zip (35%)…"
        );
        assert_eq!(
            UploadProgress::Sending {
                sent: u64::MAX,
                total: 90
            }
            .label("zip"),
            "Uploading zip (100%)…"
        );
        assert_eq!(UploadProgress::Finalizing.label("zip"), "Finalizing zip…");
    }
}
