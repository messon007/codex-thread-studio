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
/// Match Web Desktop's ModelReference for both session and catalog payloads.
pub fn model_id(value: &Value) -> Option<&str> {
    value
        .as_str()
        .or_else(|| {
            ["model", "id", "modelID"]
                .into_iter()
                .filter_map(|key| value.get(key)?.as_str())
                .find(|id| !id.trim().is_empty())
        })
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

fn session_model(result: &Value) -> String {
    model_id(&result["model"])
        .or_else(|| model_id(&result["thread"]["model"]))
        .unwrap_or_default()
        .to_owned()
}

/// Observations from the app server, distinct from per-session overrides.
/// Never serialize these into a turn or the preferences database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionSettings {
    pub model: String,
    effort: String,
}

impl SessionSettings {
    pub fn from_response(result: &Value) -> Self {
        Self {
            model: session_model(result),
            effort: result["reasoningEffort"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .into(),
        }
    }

    pub fn weight(&self) -> usize {
        self.model.capacity() + self.effort.capacity()
    }

    // A partial tier notification carries no model information. A different
    // model, however, cannot inherit the old model's reasoning effort.
    pub fn observe(&mut self, settings: &Value) -> bool {
        let mut changed = false;
        if let Some(model) = model_id(&settings["model"]).filter(|id| *id != self.model) {
            self.model = model.into();
            self.effort.clear();
            changed = true;
        }
        if let Some(value) = settings.get("effort") {
            let effort = match value {
                Value::Null => "",
                Value::String(value) => value.trim(),
                _ => return changed,
            };
            if self.effort != effort {
                self.effort = effort.into();
                changed = true;
            }
        }
        changed
    }
}

#[derive(Default)]
pub struct Catalog {
    pub models: Vec<String>,
    pub default_model: String,
    capabilities: std::collections::HashMap<String, Capabilities>,
}

struct Capabilities {
    fast: Option<bool>,
    efforts: Option<Vec<String>>,
    default_effort: Option<String>,
}

impl Catalog {
    pub fn read(result: &Value) -> Self {
        let mut catalog = Self::default();
        for entry in result["data"].as_array().into_iter().flatten() {
            let Some(id) = model_id(entry) else { continue };
            if entry["isDefault"] == true && catalog.default_model.is_empty() {
                catalog.default_model = id.to_owned();
            }
            // One picker row per wire identity. Like Web, use the first matching descriptor.
            if catalog.capabilities.contains_key(id) {
                continue;
            }
            let fast = (entry["serviceTiers"].is_array()
                || entry["additionalSpeedTiers"].is_array())
            .then(|| supports_fast(entry));
            let efforts = entry["supportedReasoningEfforts"].as_array().map(|list| {
                list.iter()
                    .filter_map(|effort| effort["reasoningEffort"].as_str())
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            });
            let default_effort = entry["defaultReasoningEffort"].as_str().map(str::to_owned);
            catalog.models.push(id.to_owned());
            catalog.capabilities.insert(
                id.to_owned(),
                Capabilities {
                    fast,
                    efforts,
                    default_effort,
                },
            );
        }
        catalog
    }

    pub fn resolve<'a>(&'a self, model: &'a str, session: &'a str) -> &'a str {
        [model, session, &self.default_model]
            .into_iter()
            .map(str::trim)
            .find(|id| !id.is_empty())
            .unwrap_or_default()
    }

    pub fn inherited_effort<'a>(&'a self, model: &str, session: &'a SessionSettings) -> &'a str {
        if !session.effort.is_empty()
            && (model == session.model || session.model.is_empty() && model == self.default_model)
        {
            return &session.effort;
        }
        self.capabilities
            .get(model)
            .and_then(|c| c.default_effort.as_deref())
            .filter(|default| {
                self.efforts(model)
                    .is_none_or(|list| list.iter().any(|v| v == default))
            })
            .unwrap_or_default()
    }

    pub fn fast(&self, model: &str) -> Option<bool> {
        self.capabilities.get(model)?.fast
    }

    pub fn efforts(&self, model: &str) -> Option<&[String]> {
        self.capabilities.get(model)?.efforts.as_deref()
    }

    /// A picker change is an explicit choice. Merely reading a catalog, a
    /// session or a live tier update must never rewrite saved settings.
    pub fn change_model(&self, options: &mut Options, model: String, session: &str) {
        options.model = model;
        let selected = self.resolve(&options.model, session);
        let caps = self.capabilities.get(selected);
        let efforts = self.efforts(selected).unwrap_or_default();
        if options.model.is_empty() {
            // Returning to inheritance must not pin a prior model's effort.
            options.effort.clear();
        } else if !efforts.contains(&options.effort) {
            options.effort = caps
                .and_then(|c| c.default_effort.as_ref())
                .filter(|default| efforts.contains(default))
                .cloned()
                .unwrap_or_default();
        }
        if is_fast(&options.service_tier) && self.fast(selected) != Some(true) {
            options.service_tier = "default".into();
        }
    }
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
    fn catalog_follows_web_aliases_and_keeps_capabilities_together() {
        let catalog = Catalog::read(&json!({"data":[
            {"modelID":" first ","serviceTiers":[],"isDefault":true},
            {"id":"second","additionalSpeedTiers":["priority"]},
            {"id":"second","serviceTiers":[]},
            {"model":"third","id":"alias"},
            {"model":"", "id":"fourth"}, {}, null
        ]}));
        assert_eq!(catalog.models, ["first", "second", "third", "fourth"]);
        assert_eq!(catalog.resolve("", ""), "first");
        assert_eq!(catalog.resolve("", "second"), "second");
        assert_eq!(catalog.resolve("third", "second"), "third");
        assert_eq!(catalog.fast("first"), Some(false));
        assert_eq!(catalog.fast("second"), Some(true));
        assert_eq!(catalog.fast("third"), None);
        assert_eq!(
            session_model(&json!({"model":{"modelID":" first "}})),
            "first"
        );
        assert_eq!(
            session_model(&json!({"thread":{"id":"not-a-model","model":{"id":"second"}}})),
            "second"
        );
        assert_eq!(session_model(&json!({"thread":{"id":"not-a-model"}})), "");
    }

    #[test]
    fn observed_effort_is_scoped_to_its_model_and_never_replayed() {
        let catalog = Catalog::read(&json!({"data":[
            {"id":"first","isDefault":true,"defaultReasoningEffort":"low"},
            {"id":"second","defaultReasoningEffort":"high"}
        ]}));
        let mut session =
            SessionSettings::from_response(&json!({"model":"second","reasoningEffort":"medium"}));
        assert_eq!(catalog.inherited_effort("second", &session), "medium");
        assert_eq!(catalog.inherited_effort("first", &session), "low");
        assert!(!session.observe(&json!({"serviceTier":null})));
        assert_eq!(catalog.inherited_effort("second", &session), "medium");
        assert!(session.observe(&json!({"effort":null})));
        assert_eq!(catalog.inherited_effort("second", &session), "high");
        assert!(session.observe(&json!({"effort":"xhigh"})));
        assert!(session.observe(&json!({"model":"first"})));
        assert_eq!(catalog.inherited_effort("first", &session), "low");
        assert_eq!(catalog.inherited_effort("missing", &session), "");
        let mut options = Options {
            model: "second".into(),
            effort: "high".into(),
            ..Default::default()
        };
        catalog.change_model(&mut options, String::new(), &session.model);
        let mut params = json!({});
        options.apply(&mut params, true);
        assert_eq!(params, json!({}));
    }

    #[test]
    fn model_change_keeps_compatible_overrides_and_drops_unsupported_effort() {
        let catalog = Catalog::read(&json!({"data":[
            {"id":"first", "supportedReasoningEfforts":[{"reasoningEffort":"high"}],
             "defaultReasoningEffort":"high", "serviceTiers":[{"id":"priority"}]},
            {"model":"second","supportedReasoningEfforts":[{"reasoningEffort":"high"}],
             "defaultReasoningEffort":"low","serviceTiers":[]},
            {"model":"third","supportedReasoningEfforts":[],"defaultReasoningEffort":"bad"}
        ]}));
        let mut options = Options {
            effort: "low".into(),
            ..Default::default()
        };
        catalog.change_model(&mut options, "first".into(), "");
        assert_eq!(options.effort, "high");
        assert_eq!(options.service_tier, "");
        options.service_tier = "fast".into();
        catalog.change_model(&mut options, "second".into(), "");
        assert_eq!(options.effort, "high");
        assert_eq!(options.service_tier, "default");
        catalog.change_model(&mut options, String::new(), "third");
        assert_eq!(options.effort, "");
        let mut params = json!({});
        options.apply(&mut params, true);
        assert_eq!(params, json!({"serviceTier":"default"}));
    }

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
