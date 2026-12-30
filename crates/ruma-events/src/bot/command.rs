//! Types for the `m.bot.command` content block ([MSC4391]).
//!
//! [MSC4391]: https://github.com/matrix-org/matrix-spec-proposals/pull/4391

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

/// The `m.bot.command` content block, invoking a bot command.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandInvocation {
    /// The name of the command.
    pub command: String,

    /// The arguments, by parameter key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub arguments: BTreeMap<String, JsonValue>,
}

impl BotCommandInvocation {
    /// Creates a new `BotCommandInvocation`.
    pub fn new(command: String, arguments: BTreeMap<String, JsonValue>) -> Self {
        Self { command, arguments }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value as from_json_value, json, to_value as to_json_value};

    use super::BotCommandInvocation;

    #[test]
    fn invocation_round_trip() {
        let json = json!({
            "command": "ban",
            "arguments": {
                "target_room": { "type": "room_id", "room_id": "!room:example.org" },
                "target_users": ["@alice:example.org"],
            },
        });

        let invocation = from_json_value::<BotCommandInvocation>(json.clone()).unwrap();
        assert_eq!(to_json_value(&invocation).unwrap(), json);
    }
}
