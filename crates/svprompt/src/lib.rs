//! `svprompt` — shared prompt registry for the agent workflow.
//!
//! Holds the prompt **types** and an in-memory **registry**; the canonical store is
//! the Postgres `prompts` table (see `migrations/.../seed_workflow_prompts`). The
//! backend loads it from pgvis at startup; the browser loads it from
//! `GET /api/v1/prompts`. There is **no compiled-in prompt text** — pgvis is the
//! single source.
//!
//! Compiles to **wasm + native**: no `tokio`, no `wasm-bindgen`, no HTTP/DB deps.
//! The only async surface is the [`PromptSource`] trait (`?Send`), which each host
//! implements with its own transport.
//!
//! ```ignore
//! let reg = svprompt::PromptRegistry::new();
//! reg.load_from(&my_source).await?;            // or: reg.replace(parse_rows(&json)?)
//! let mut vars = std::collections::HashMap::new();
//! vars.insert("PROMPT".to_string(), "a red fox".to_string());
//! let r = reg.render("GEN_IMAGE_CINEMATIC", &vars).unwrap();
//! // r.system (cached prefix) + r.user (vars substituted) + r.negative + r.params
//! ```

mod prompt;
mod registry;
mod source;

use std::collections::HashMap;

pub use prompt::{Prompt, Rendered};
pub use registry::PromptRegistry;
pub use source::{LoadError, PromptSource, parse_rows};

/// Substitute `{{KEY}}` placeholders in `template` with values from `vars`.
/// Unknown placeholders are left intact. Keys are matched verbatim (case-sensitive).
/// A no-op fast path avoids copying templates that contain no `{{`.
pub fn render(template: &str, vars: &HashMap<String, String>) -> String {
    if !template.contains("{{") {
        return template.to_string();
    }
    let mut out = template.to_string();
    for (k, v) in vars {
        let needle = ["{{", k.as_str(), "}}"].concat();
        if out.contains(&needle) {
            out = out.replace(&needle, v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn render_substitutes_known_and_keeps_unknown() {
        let t = "Hi {{NAME}}, draw {{SUBJECT}} and {{MISSING}}.";
        let got = render(t, &vars(&[("NAME", "Ada"), ("SUBJECT", "a fox")]));
        assert_eq!(got, "Hi Ada, draw a fox and {{MISSING}}.");
    }

    #[test]
    fn render_noop_when_no_placeholders() {
        let t = "fully static system prompt";
        assert_eq!(render(t, &vars(&[("X", "y")])), t);
    }

    #[test]
    fn registry_keeps_active_and_renders() {
        let active = Prompt {
            id: svtypes::PromptId(svtypes::seed_id(100, 1u64)),
            system_key: "GREET".into(),
            title: "Greet".into(),
            kind: "chat".into(),
            version: 1,
            system_prompt: "You are terse.".into(),
            user_prompt: "Say hi to {{NAME}}.".into(),
            negative_prompt: String::new(),
            model_hint: Some("gemini-2.5-flash".into()),
            compatible_models: vec![],
            model_ids: vec![],
            params: serde_json::json!({"template_vars": ["NAME"]}),
            input_modalities: vec!["text".into()],
            output_modalities: vec!["text".into()],
            creator_id: None,
            status: "active".into(),
        };
        let mut deprecated = active.clone();
        deprecated.system_key = "OLD".into();
        deprecated.status = "deprecated".into();

        let reg = PromptRegistry::from_prompts([active, deprecated]);
        assert_eq!(reg.len(), 1, "deprecated row is dropped");
        assert!(reg.get("OLD").is_none());

        let r = reg.render("GREET", &vars(&[("NAME", "Sam")])).unwrap();
        assert_eq!(r.system, "You are terse.");
        assert_eq!(r.user, "Say hi to Sam.");
        assert_eq!(r.model_hint.as_deref(), Some("gemini-2.5-flash"));
        assert!(reg.render("NOPE", &vars(&[])).is_none());
    }

    #[test]
    fn parse_rows_round_trips_api_shape_with_defaults() {
        // parse_rows reads the API/registry JSON shape (typed ids as UUID strings),
        // not raw pgvis numeric rows. Round-trip a minimal prompt through JSON and
        // confirm defaults fill in for omitted columns.
        // A valid PromptId (tag must be 100) — minted so the deserializer's tag
        // check passes on the round-trip.
        let id = svtypes::mint::<svtypes::PromptIdMarker>();
        let p = Prompt {
            id,
            system_key: "K".into(),
            title: String::new(),
            kind: "general".into(),
            version: 1,
            system_prompt: "hi".into(),
            user_prompt: String::new(),
            negative_prompt: String::new(),
            model_hint: None,
            compatible_models: vec![],
            model_ids: vec![],
            params: serde_json::Value::Null,
            input_modalities: vec!["text".into()],
            output_modalities: vec!["text".into()],
            creator_id: None,
            status: "active".into(),
        };
        let json = serde_json::json!([serde_json::to_value(&p).unwrap()]);
        let prompts = parse_rows(&json).unwrap();
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0].id, id);
        assert_eq!(prompts[0].kind, "general");
        assert!(prompts[0].user_prompt.is_empty());
    }
}
