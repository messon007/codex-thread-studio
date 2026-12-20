//! Shared per-session options and capability interpretation, independent of GTK.
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub model: String,
    pub effort: String,
    pub service_tier: String,
}
fn is_fast(tier: &str) -> bool {
    let tier = tier.trim();
    tier.eq_ignore_ascii_case("priority") || tier.eq_ignore_ascii_case("fast")
}

// These observations belong to a live backend, never to saved turn overrides.
// Keep them independent of the transcript LRU and off-screen catalog refreshes.
#[derive(Default)]
pub struct ObservedTiers(std::collections::HashMap<String, String>);
impl ObservedTiers {
    pub fn observe(&mut self, backend: &str, id: &str, tier: &Value) -> bool {
        let value = match tier {
            Value::Null => "default",
            Value::String(s) if s.len() <= 128 => s.trim(),
            _ => return false,
        };
        if id.is_empty() || id.len() > 256 {
            return false;
        }
        let key = format!("{backend}:{id}");
        if self.0.len() >= 8192 && !self.0.contains_key(&key) {
            return false;
        }
        let tier = value.to_ascii_lowercase();
        if self.0.get(&key) == Some(&tier) {
            return false;
        }
        self.0.insert(key, tier);
        true
    }
    pub fn observe_response(&mut self, backend: &str, result: &Value) {
        let thread = &result["thread"];
        if thread["ephemeral"] == true {
            return;
        }
        if let (Some(id), Some(tier)) = (
            thread["id"].as_str(),
            result
                .get("serviceTier")
                .or_else(|| thread.get("serviceTier")),
        ) {
            self.observe(backend, id, tier);
        }
    }
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }
    pub fn delete(&mut self, key: &str) {
        self.0.remove(key);
    }
    pub fn clear_backend(&mut self, backend: &str) {
        let prefix = format!("{backend}:");
        self.0.retain(|key, _| !key.starts_with(&prefix));
    }
}
pub fn supports_fast(model: &Value) -> bool {
    model["serviceTiers"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|tier| tier["id"].as_str().is_some_and(is_fast))
        || model["additionalSpeedTiers"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|tier| tier.as_str().is_some_and(is_fast))
}
impl Options {
    pub fn effective_tier<'a>(&'a self, session_tier: &'a str) -> &'a str {
        if self.service_tier.is_empty() {
            if session_tier.is_empty() {
                "default"
            } else {
                session_tier
            }
        } else {
            &self.service_tier
        }
    }
    pub fn fast_enabled(&self, observed: &str, supported: bool, has_catalog: bool) -> bool {
        is_fast(self.effective_tier(observed)) && (supported || !has_catalog)
    }
    pub fn apply(&self, params: &mut Value, codex: bool) {
        if !self.model.is_empty() {
            params["model"] = self.model.clone().into();
        }
        if codex && !self.effort.is_empty() {
            params["effort"] = self.effort.clone().into();
        }
        if codex && !self.service_tier.is_empty() {
            params["serviceTier"] = self.service_tier.clone().into();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn inheritance_explicit_default_and_backend_capabilities_are_preserved() {
        let mut options = Options::default();
        assert_eq!(options.effective_tier("fast"), "fast");
        options.service_tier = "default".into();
        assert_eq!(options.effective_tier("fast"), "default");
        let mut params = json!({});
        options.apply(&mut params, false);
        assert!(params.get("serviceTier").is_none());
        options.apply(&mut params, true);
        assert_eq!(params["serviceTier"], "default");
        assert!(supports_fast(&json!({"serviceTiers":[{"id":"fast"}]})));
        assert!(supports_fast(&json!({"additionalSpeedTiers":["fast"]})));
        assert!(!supports_fast(&json!({})));
    }

    #[test]
    fn wire_tiers_are_scoped_not_overrides_and_omission_is_not_null() {
        let mut tiers = ObservedTiers::default();
        tiers.observe_response(
            "a",
            &json!({"thread":{"id":"1"},"serviceTier":" Priority "}),
        );
        tiers.observe_response("a", &json!({"thread":{"id":"1"}}));
        tiers.observe_response(
            "a",
            &json!({"thread":{"id":"1","ephemeral":true},"serviceTier":null}),
        );
        assert_eq!(tiers.get("a:1"), "priority");
        assert_eq!(tiers.get("b:1"), "");
        assert!(!tiers.observe("a", "1", &json!({"other":1})));
        let mut options = Options::default();
        assert!(options.fast_enabled(tiers.get("a:1"), false, false));
        assert!(!options.fast_enabled(tiers.get("a:1"), false, true));
        assert!(options.fast_enabled(tiers.get("a:1"), true, true));
        let mut params = json!({});
        options.apply(&mut params, true);
        assert_eq!(params, json!({}));
        options.service_tier = "default".into();
        assert!(!options.fast_enabled(tiers.get("a:1"), true, true));
        assert!(supports_fast(&json!({"serviceTiers":[{"id":"priority"}]})));
        assert!(supports_fast(
            &json!({"additionalSpeedTiers":[" PRIORITY "]})
        ));
        tiers.observe_response(
            "a",
            &json!({"thread":{"id":"1","serviceTier":"fast"},"serviceTier":null}),
        );
        assert_eq!(tiers.get("a:1"), "default");
        tiers.observe("b", "1", &json!("fast"));
        tiers.clear_backend("a");
        assert_eq!(tiers.get("a:1"), "");
        assert_eq!(tiers.get("b:1"), "fast");
        tiers.delete("b:1");
        assert_eq!(tiers.get("b:1"), "");
    }
}
