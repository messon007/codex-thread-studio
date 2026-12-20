//! Background presentation state; loading idle is not a new completion.
use crate::model::text;
use serde_json::Value;
use std::collections::VecDeque;
#[derive(Default)]
pub struct Activity {
    pub active: bool,
    pub attention: bool,
    pub stale: bool,
    turn: Option<String>,
    finished: VecDeque<String>,
}
pub fn turn_id(params: &Value) -> Option<&str> {
    params
        .pointer("/turn/id")
        .and_then(Value::as_str)
        .or_else(|| params["turnId"].as_str())
        .filter(|id| !id.is_empty())
}

impl Activity {
    pub fn active_turn(&self) -> Option<&str> {
        self.turn.as_deref().filter(|_| self.active && !self.stale)
    }

    pub fn remember_finished(&mut self, turn: &str) {
        if !turn.is_empty() && turn.len() <= 256 && !self.finished(turn) {
            self.finished.push_back(turn.into());
            if self.finished.len() > 64 {
                self.finished.pop_front();
            }
        }
    }

    pub fn finished(&self, turn: &str) -> bool {
        self.finished.iter().any(|id| id == turn)
    }
    pub fn apply(&mut self, method: &str, params: &Value, selected: bool) -> bool {
        let mut completed = false;
        self.stale = false;
        let turn = turn_id(params);
        match method {
            "turn/started" => {
                if turn.is_some_and(|id| self.finished(id)) {
                    return false;
                }
                self.active = true;
                self.turn = turn.map(str::to_owned);
            }
            "turn/completed" => {
                if let Some(id) = turn {
                    if self.finished(id) {
                        return false;
                    }
                    self.remember_finished(id);
                    if self.active_turn().is_some_and(|current| current != id) {
                        return false;
                    }
                }
                completed = turn.is_some() || self.active;
                if completed {
                    self.attention = !selected;
                }
                self.active = false;
                self.turn = None;
            }
            "thread/status/changed" => {
                let status = params["status"]
                    .as_str()
                    .unwrap_or_else(|| text(&params["status"], "type"));
                self.active = matches!(status, "active" | "running" | "busy" | "retry");
                if !self.active {
                    self.turn = None;
                }
                if matches!(status, "failed" | "systemError") && !selected {
                    self.attention = true;
                }
            }
            _ => {}
        }
        if selected {
            self.attention = false;
        }
        completed
    }
    pub fn read(&mut self, active: Option<String>) {
        self.active = active.is_some();
        self.turn = active;
        self.attention = false;
        self.stale = false;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn idle_loading_and_duplicate_completion_do_not_create_attention() {
        let mut activity = Activity::default();
        activity.apply(
            "thread/status/changed",
            &json!({"status":{"type":"idle"}}),
            false,
        );
        assert!(!activity.attention && !activity.active);
        activity.apply("turn/started", &json!({"turn":{"id":"t"}}), false);
        activity.apply("turn/completed", &json!({"turn":{"id":"t"}}), false);
        assert!(activity.attention && !activity.active);
        activity.read(None);
        activity.apply("turn/completed", &json!({"turn":{"id":"t"}}), false);
        activity.apply("turn/started", &json!({"turn":{"id":"t"}}), false);
        assert!(!activity.attention && !activity.active);
    }
    #[test]
    fn selected_completion_is_read_and_background_completion_needs_attention() {
        let mut selected = Activity::default();
        selected.apply("turn/completed", &json!({"turn":{"id":"a"}}), true);
        assert!(!selected.attention);
        let mut background = Activity::default();
        background.apply("turn/completed", &json!({"turn":{"id":"b"}}), false);
        assert!(background.attention);
    }
    #[test]
    fn old_events_do_not_finish_or_replace_the_new_turn() {
        let mut activity = Activity::default();
        let old = json!({"turn":{"id":"old"}});
        activity.apply("turn/completed", &old, true);
        activity.apply("turn/started", &json!({"turnId":"new"}), false);
        for (method, params) in [
            ("turn/completed", old.clone()),
            ("turn/started", old),
            ("turn/completed", json!({"turnId":"unknown-old"})),
        ] {
            assert!(!activity.apply(method, &params, false));
            assert_eq!(activity.active_turn(), Some("new"));
            assert!(!activity.attention);
        }
        assert!(activity.apply("turn/completed", &json!({"turnId":"new"}), false));
        assert_eq!(activity.active_turn(), None);
    }

    #[test]
    fn idless_idle_can_end_each_opencode_turn() {
        let mut activity = Activity::default();
        for _ in 0..2 {
            activity.apply(
                "turn/started",
                &json!({"turn":{"id":"opencode-session"}}),
                true,
            );
            assert!(activity.active);
            assert!(activity.apply("turn/completed", &json!({}), true));
            assert!(!activity.active);
        }
    }

    #[test]
    fn only_new_live_completions_are_notification_candidates() {
        let mut activity = Activity::default();
        assert!(!activity.apply("turn/completed", &json!({}), false));
        assert!(!activity.apply("turn/started", &json!({}), false));
        assert!(activity.apply("turn/completed", &json!({}), true));
        assert!(!activity.apply("turn/completed", &json!({}), true));
        assert!(activity.apply("turn/completed", &json!({"turn":{"id":"completed"}}), true));
        assert!(!activity.apply("turn/completed", &json!({"turn":{"id":"completed"}}), false));
    }
}
