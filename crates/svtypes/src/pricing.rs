//! Model prices on the wire: a binding's rates as the console edits them, and
//! a model's `pricing` as `/api/v1/models` lists it (OpenRouter's shape).

use serde::{Deserialize, Serialize};

/// A binding's list price (`model_providers.price_meta`): token rates in USD
/// per million tokens, `image` and `request` in USD per unit. Lenient on the
/// wire; the server validates it strictly (the platform router).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PriceRates {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input: Option<f64>,
    /// Prompt tokens written to the provider's cache (Anthropic's
    /// `cache_creation_input_tokens`); the prompt rate when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<f64>,
}

/// A model's `pricing` in `/api/v1/models`: USD per token (per unit for
/// `image` and `request`) as decimal strings, as OpenRouter prints them;
/// `null` when unpriced, `"0"` when free.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ModelPricing {
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub completion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_cache_read: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_cache_write: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_reasoning: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub request: Option<String>,
}

/// `v` as a plain decimal, without float noise: 0.2 per million is
/// "0.0000002", not "0.00000020000000000000002".
fn decimal(v: f64) -> String {
    let s = format!("{v:.12}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

impl ModelPricing {
    /// The listing of `rates`; every field `null` when unpriced.
    pub fn of(rates: Option<&PriceRates>) -> Self {
        let Some(r) = rates else {
            return Self::default();
        };
        let per_token = |v: Option<f64>| v.map(|r| decimal(r / 1_000_000.0));
        let per_unit = |v: Option<f64>| v.map(decimal);
        Self {
            prompt: per_token(r.prompt),
            completion: per_token(r.completion),
            input_cache_read: per_token(r.cached_input),
            input_cache_write: per_token(r.cache_write),
            internal_reasoning: per_token(r.reasoning),
            image: per_unit(r.image),
            request: per_unit(r.request),
        }
    }

    /// "$0.15 / $0.60", per million tokens in and out; none when unpriced.
    pub fn per_million(&self) -> Option<String> {
        let rate = |v: &Option<String>| {
            v.as_deref()
                .and_then(|v| v.parse::<f64>().ok())
                .map(|v| format!("${:.2}", v * 1_000_000.0))
        };
        match (rate(&self.prompt), rate(&self.completion)) {
            (None, None) => None,
            (prompt, completion) => Some(format!(
                "{} / {}",
                prompt.as_deref().unwrap_or("—"),
                completion.as_deref().unwrap_or("—")
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_per_million_list_per_token_and_read_back() {
        let rates = PriceRates {
            prompt: Some(0.2),
            completion: Some(0.6),
            ..Default::default()
        };
        let listed = ModelPricing::of(Some(&rates));
        assert_eq!(listed.prompt.as_deref(), Some("0.0000002"));
        assert_eq!(listed.completion.as_deref(), Some("0.0000006"));
        let free = ModelPricing::of(Some(&PriceRates {
            prompt: Some(0.0),
            request: Some(0.01),
            ..Default::default()
        }));
        assert_eq!(
            (free.prompt.as_deref(), free.request.as_deref()),
            (Some("0"), Some("0.01"))
        );
        assert_eq!(listed.per_million().as_deref(), Some("$0.20 / $0.60"));
        assert_eq!(ModelPricing::of(None).per_million(), None);
    }

    #[test]
    fn an_unpriced_model_lists_nulls_and_skips_the_optional_rates() {
        let v = serde_json::to_value(ModelPricing::of(None)).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "prompt": null, "completion": null, "image": null, "request": null })
        );
    }

    #[test]
    fn rates_from_a_newer_server_are_still_read() {
        let r: PriceRates = serde_json::from_str(r#"{"prompt":1.0,"audio":2.0}"#).unwrap();
        assert_eq!(r.prompt, Some(1.0));
    }
}
