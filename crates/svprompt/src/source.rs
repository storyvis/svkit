//! Transport-agnostic loading. The crate stays free of HTTP/DB deps: each host
//! implements `PromptSource` (backend over pgvis; browser over
//! `GET /api/v1/prompts`), or just fetches the JSON itself and calls `parse_rows`.

use async_trait::async_trait;

use crate::prompt::Prompt;
use crate::registry::PromptRegistry;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("prompt source fetch failed: {0}")]
    Fetch(String),
    #[error("prompt parse failed: {0}")]
    Parse(String),
}

/// A source of prompt rows. `?Send` so the same trait works in the single-threaded
/// wasm runtime (matches `svchat::Agent`).
#[async_trait(?Send)]
pub trait PromptSource {
    async fn fetch_all(&self) -> Result<Vec<Prompt>, LoadError>;
}

impl PromptRegistry {
    /// Fetch from a source and replace the registry contents. Returns the count kept.
    pub async fn load_from<S>(&self, source: &S) -> Result<usize, LoadError>
    where
        S: PromptSource + ?Sized,
    {
        let prompts = source.fetch_all().await?;
        Ok(self.replace(prompts))
    }
}

/// Parse a JSON array of prompt rows (e.g. a pgvis `GET .../prompts` body, or the
/// `/api/v1/prompts` response) into `Vec<Prompt>`. Convenience for sources that
/// already hold the JSON.
pub fn parse_rows(json: &serde_json::Value) -> Result<Vec<Prompt>, LoadError> {
    serde_json::from_value(json.clone()).map_err(|e| LoadError::Parse(e.to_string()))
}
