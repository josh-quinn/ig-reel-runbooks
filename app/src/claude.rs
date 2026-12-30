//! Requests to Claude Code with every tool switched off, and what they used.

use crate::ai::{first_line, run};
use crate::{Result, config::Config};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::process::Command;

/// What one or more requests used, as Claude Code reports it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub model: String,
    /// The level that was asked for. Claude Code does not report one.
    pub effort: String,
    /// All tokens that were read, with the ones from its cache.
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    pub requests: u64,
}

impl Usage {
    pub fn add(&mut self, other: Usage) {
        for (mine, name) in [
            (&mut self.model, other.model),
            (&mut self.effort, other.effort),
        ] {
            if mine.is_empty() {
                *mine = name;
            } else if !mine.split(", ").any(|known| known == name) {
                *mine = format!("{mine}, {name}");
            }
        }
        self.input += other.input;
        self.cached += other.cached;
        self.output += other.output;
        self.requests += other.requests;
    }
}

impl Usage {
    /// What came on top of an earlier count of the same work.
    pub fn since(self, before: Option<&Usage>) -> Option<Usage> {
        let Some(before) = before else {
            return Some(self);
        };
        let more = Usage {
            input: self.input.saturating_sub(before.input),
            cached: self.cached.saturating_sub(before.cached),
            output: self.output.saturating_sub(before.output),
            requests: self.requests.saturating_sub(before.requests),
            ..self
        };
        Some(more).filter(|more| more.requests > 0)
    }
}

/// Claude Code for one piece of work. It adds up what its requests use.
pub struct Claude {
    command: String,
    model: String,
    effort: String,
    used: RefCell<Usage>,
}

impl Claude {
    pub fn new(config: &Config, model: &str) -> Claude {
        Claude {
            command: config.ai_command.clone(),
            model: model.into(),
            effort: config.ai_effort.clone(),
            used: RefCell::default(),
        }
    }

    /// For work that goes on where it ended.
    pub fn and_before(self, used: Option<Usage>) -> Claude {
        self.used.replace(used.unwrap_or_default());
        self
    }

    /// Nothing when no request reported it.
    pub fn used(&self) -> Option<Usage> {
        Some(self.used.borrow().clone()).filter(|used| used.requests > 0)
    }

    /// With a schema the answer is JSON of that shape, without one it is text.
    pub fn ask(
        &self,
        system: &str,
        input: &Value,
        schema: Option<Value>,
        stopped: impl Fn() -> bool,
    ) -> Result<Value> {
        let mut command = Command::new(&self.command);
        // It would win over the level given here.
        command.env_remove("CLAUDE_CODE_EFFORT_LEVEL");
        command.args([
            "-p",
            "--safe-mode",
            "--tools",
            "",
            "--strict-mcp-config",
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--output-format",
            "json",
            "--model",
            &self.model,
            "--effort",
            &self.effort,
            "--system-prompt",
            system,
        ]);
        if let Some(schema) = &schema {
            command.args(["--json-schema", &schema.to_string()]);
        }
        let output = run(command, input.to_string(), stopped)?;
        let reply: Value = serde_json::from_str(&output)
            .map_err(|_| format!("Claude gave no usable answer: {}", first_line(&output)))?;
        // Newer versions print the whole conversation as a list; the result is its last entry.
        let reply = match &reply {
            Value::Array(entries) => entries.last().cloned().unwrap_or_default(),
            _ => reply,
        };
        // A failed request has used something too.
        if let Some(used) = reported(&reply, &self.effort) {
            self.used.borrow_mut().add(used);
        }
        if reply["is_error"] == true {
            let why = reply["result"].as_str().unwrap_or("unknown error");
            return Err(format!("Claude stopped: {}", first_line(why)).into());
        }
        Ok(match schema {
            Some(_) => reply["structured_output"].clone(),
            None => reply["result"].clone(),
        })
    }
}

/// `usage.input_tokens` of a reply leaves out what went through the cache, which is nearly all of it.
fn reported(reply: &Value, effort: &str) -> Option<Usage> {
    let mut all: Option<Usage> = None;
    for (model, used) in reply["modelUsage"].as_object()? {
        let tokens = |name: &str| used[name].as_u64().unwrap_or(0);
        let cached = tokens("cacheReadInputTokens");
        all.get_or_insert_default().add(Usage {
            model: model.clone(),
            effort: effort.into(),
            input: tokens("inputTokens") + tokens("cacheCreationInputTokens") + cached,
            cached,
            output: tokens("outputTokens"),
            requests: 0,
        });
    }
    all.map(|used| Usage {
        requests: 1,
        ..used
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// What a reply says about its use, in the form of Claude Code.
    pub(crate) fn spent(input: u64, output: u64) -> Value {
        json!({"claude-sonnet-5-6": {"inputTokens": 2, "outputTokens": output, "cacheReadInputTokens": 100,
               "cacheCreationInputTokens": input - 102}})
    }

    #[test]
    fn counts_what_went_through_the_cache() {
        let used = reported(&json!({"modelUsage": spent(3553, 86)}), "medium").unwrap();
        let expected = Usage {
            model: "claude-sonnet-5-6".into(),
            effort: "medium".into(),
            input: 3553,
            cached: 100,
            output: 86,
            requests: 1,
        };
        assert_eq!(used, expected);
        assert_eq!(reported(&json!({"result": "x"}), "medium"), None);
        assert_eq!(reported(&json!({"modelUsage": {}}), "medium"), None);
    }

    #[test]
    fn work_that_goes_on_keeps_its_count() {
        let config = Config::for_tests(std::path::Path::new("/nonexistent"));
        let before = reported(&json!({"modelUsage": spent(500, 10)}), "medium");
        assert_eq!(Claude::new(&config, "x").used(), None);
        assert_eq!(
            Claude::new(&config, "x").and_before(before.clone()).used(),
            before
        );
    }

    #[test]
    fn adds_up_requests_and_names_each_model_once() {
        let mut all = Usage::default();
        for model in ["a", "b", "a"] {
            all.add(Usage {
                model: model.into(),
                effort: "low".into(),
                input: 10,
                cached: 1,
                output: 2,
                requests: 1,
            });
        }
        assert_eq!((all.model.as_str(), all.effort.as_str()), ("a, b", "low"));
        assert_eq!(
            (all.input, all.cached, all.output, all.requests),
            (30, 3, 6, 3)
        );
    }
}
