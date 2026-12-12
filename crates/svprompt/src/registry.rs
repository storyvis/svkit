//! In-memory prompt registry. Loaded once at startup (and refreshable), shared
//! across the app. Cheap to clone — clones share one `Arc`.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::prompt::{Prompt, Rendered};
use crate::render;

/// Active prompts keyed by `system_key`. Holds `Send + Sync` on native (axum
/// state) and works in the single-threaded wasm runtime.
#[derive(Clone, Default)]
pub struct PromptRegistry {
    inner: Arc<RwLock<HashMap<String, Prompt>>>,
}

impl PromptRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a registry from a set of prompts (keeps only `status = active`).
    pub fn from_prompts<I: IntoIterator<Item = Prompt>>(prompts: I) -> Self {
        let r = Self::new();
        r.replace(prompts);
        r
    }

    /// Replace the whole table (startup load / refresh). Keeps only active rows;
    /// last write wins per `system_key`. Returns the number kept.
    pub fn replace<I: IntoIterator<Item = Prompt>>(&self, prompts: I) -> usize {
        let map: HashMap<String, Prompt> = prompts
            .into_iter()
            .filter(Prompt::is_active)
            .map(|p| (p.system_key.clone(), p))
            .collect();
        let n = map.len();
        *self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = map;
        n
    }

    /// Look up a prompt by key (cloned out so no lock is held by the caller).
    pub fn get(&self, system_key: &str) -> Option<Prompt> {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(system_key)
            .cloned()
    }

    pub fn keys(&self) -> Vec<String> {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .keys()
            .cloned()
            .collect()
    }

    /// Snapshot every active prompt (e.g. for the browser to build its own
    /// in-memory registry via the bulk `/api/v1/prompts/all` endpoint).
    pub fn all(&self) -> Vec<Prompt> {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .cloned()
            .collect()
    }

    pub fn len(&self) -> usize {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Render a prompt's `system` + `user` templates with `vars`. The system body
    /// is static (cacheable prefix); only `user` carries `{{vars}}`. Returns `None`
    /// for an unknown key.
    pub fn render(&self, system_key: &str, vars: &HashMap<String, String>) -> Option<Rendered> {
        let p = self.get(system_key)?;
        Some(Rendered {
            system: render(&p.system_prompt, vars),
            user: render(&p.user_prompt, vars),
            negative: p.negative_prompt,
            model_hint: p.model_hint,
            params: p.params,
        })
    }
}
