//! Types for the `m.bot.command_description` event ([MSC4391]).
//!
//! [MSC4391]: https://github.com/matrix-org/matrix-spec-proposals/pull/4391

use js_int::Int;
use ruma_common::serde::StringEnum;
use ruma_macros::EventContent;
use serde::{Deserialize, Serialize, Serializer, ser::SerializeStruct};
use serde_json::Value as JsonValue;

use crate::{PrivOwnedStr, message::TextContentBlock};

/// The content of an `m.bot.command_description` state event.
///
/// The state key is the padded base64 encoding of the SHA-256 digest of `command` followed by the
/// sender's user ID.
#[derive(Clone, Debug, Serialize, Deserialize, EventContent)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
#[ruma_event(
    type = "org.matrix.msc4391.command_description",
    alias = "m.bot.command_description",
    kind = State,
    state_key_type = String
)]
pub struct BotCommandDescriptionEventContent {
    /// The name of the command, with words separated by spaces.
    pub command: String,

    /// The parameters of the command.
    pub parameters: Vec<BotCommandParameter>,

    /// A description of the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<BotCommandText>,
}

impl BotCommandDescriptionEventContent {
    /// Creates a new `BotCommandDescriptionEventContent`.
    pub fn new(command: String, parameters: Vec<BotCommandParameter>) -> Self {
        Self { command, parameters, description: None }
    }
}

/// A parameter of a bot command.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandParameter {
    /// The key of the argument in a
    /// [`BotCommandInvocation`](super::command::BotCommandInvocation).
    pub key: String,

    /// The type of the argument.
    pub schema: BotCommandSchema,

    /// Whether the argument can be omitted.
    #[serde(default, skip_serializing_if = "ruma_common::serde::is_default")]
    pub optional: bool,

    /// The value that clients should pre-fill for the argument.
    ///
    /// It should match the `schema`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub static_default_value: Option<JsonValue>,

    /// A description of the parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<BotCommandText>,
}

impl BotCommandParameter {
    /// Creates a new required `BotCommandParameter`.
    pub fn new(key: String, schema: BotCommandSchema) -> Self {
        Self { key, schema, optional: false, static_default_value: None, description: None }
    }
}

/// A description of a bot command or parameter.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandText {
    /// The text of the description.
    #[serde(rename = "m.text")]
    pub text: TextContentBlock,
}

impl BotCommandText {
    /// Creates a plain text `BotCommandText`.
    pub fn plain(body: impl Into<String>) -> Self {
        Self { text: TextContentBlock::plain(body) }
    }
}

/// The type of a bot command argument.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "schema_type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum BotCommandSchema {
    /// A value of a primitive type.
    Primitive(BotCommandPrimitiveSchema),

    /// A fixed value.
    Literal(BotCommandLiteralSchema),

    /// A value matching any of the variants.
    Union(BotCommandUnionSchema),

    /// An array of values.
    Array(BotCommandArraySchema),
}

/// The schema of a value of a primitive type.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandPrimitiveSchema {
    /// The type of the value.
    #[serde(rename = "type")]
    pub primitive_type: BotCommandPrimitiveType,
}

impl BotCommandPrimitiveSchema {
    /// Creates a new `BotCommandPrimitiveSchema`.
    pub fn new(primitive_type: BotCommandPrimitiveType) -> Self {
        Self { primitive_type }
    }
}

/// The schema of a fixed value.
///
/// The `literal_type` is inferred from the `value` during serialization, and ignored during
/// deserialization.
#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandLiteralSchema {
    /// The value.
    pub value: BotCommandLiteralValue,

    /// The label to use for the value in UI elements.
    pub label: Option<String>,
}

impl BotCommandLiteralSchema {
    /// Creates a new `BotCommandLiteralSchema` without a label.
    pub fn new(value: BotCommandLiteralValue) -> Self {
        Self { value, label: None }
    }
}

impl Serialize for BotCommandLiteralSchema {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let Self { value, label } = self;

        let literal_type = match value {
            BotCommandLiteralValue::Boolean(_) => BotCommandPrimitiveType::Boolean,
            BotCommandLiteralValue::Integer(_) => BotCommandPrimitiveType::Integer,
            BotCommandLiteralValue::String(_) => BotCommandPrimitiveType::String,
        };

        let len = 2 + usize::from(label.is_some());
        let mut state = serializer.serialize_struct("BotCommandLiteralSchema", len)?;
        state.serialize_field("literal_type", &literal_type)?;
        state.serialize_field("value", value)?;
        if let Some(label) = label {
            state.serialize_field("label", label)?;
        }
        state.end()
    }
}

/// The schema of a value matching any of several schemas.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandUnionSchema {
    /// The accepted schemas.
    pub variants: Vec<BotCommandSchema>,
}

impl BotCommandUnionSchema {
    /// Creates a new `BotCommandUnionSchema`.
    pub fn new(variants: Vec<BotCommandSchema>) -> Self {
        Self { variants }
    }
}

/// The schema of an array of values.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct BotCommandArraySchema {
    /// The schema of the items.
    pub items: Box<BotCommandSchema>,
}

impl BotCommandArraySchema {
    /// Creates a new `BotCommandArraySchema`.
    pub fn new(items: BotCommandSchema) -> Self {
        Self { items: Box::new(items) }
    }
}

/// A primitive type of a bot command argument.
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/doc/string_enum.md"))]
#[derive(Clone, StringEnum)]
#[ruma_enum(rename_all = "snake_case")]
#[non_exhaustive]
pub enum BotCommandPrimitiveType {
    /// A string.
    String,

    /// An integer.
    Integer,

    /// A boolean.
    Boolean,

    /// A user ID, as a string.
    UserId,

    /// A server name, as a string.
    ServerName,

    /// A room alias, as a string.
    RoomAlias,

    /// A room reference object, with a `room_id` and optionally `via`.
    RoomId,

    /// An event reference object, a room reference with an `event_id`.
    EventId,

    #[doc(hidden)]
    _Custom(PrivOwnedStr),
}

/// The value of a [`BotCommandLiteralSchema`].
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(clippy::exhaustive_enums)]
pub enum BotCommandLiteralValue {
    /// A boolean.
    Boolean(bool),

    /// An integer.
    Integer(Int),

    /// A string.
    String(String),
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value as from_json_value, json, to_value as to_json_value};
    use strass::assert_let;

    use super::BotCommandDescriptionEventContent;
    use crate::{AnyStateEvent, StateEvent};

    #[test]
    fn description_round_trip() {
        let json = json!({
            "command": "ban",
            "parameters": [
                {
                    "key": "target_room",
                    "schema": { "schema_type": "primitive", "type": "room_id" },
                    "description": { "m.text": [{ "body": "The room ID" }] },
                },
                {
                    "key": "target_users",
                    "schema": {
                        "schema_type": "array",
                        "items": { "schema_type": "primitive", "type": "user_id" },
                    },
                    "optional": true,
                },
                {
                    "key": "mode",
                    "schema": {
                        "schema_type": "union",
                        "variants": [
                            { "schema_type": "literal", "literal_type": "string", "value": "soft" },
                            { "schema_type": "literal", "literal_type": "integer", "value": 2, "label": "Hard" },
                        ],
                    },
                    "static_default_value": "soft",
                },
            ],
            "description": { "m.text": [{ "body": "Ban a user" }] },
        });

        let content = from_json_value::<BotCommandDescriptionEventContent>(json.clone()).unwrap();
        assert_eq!(to_json_value(&content).unwrap(), json);
    }

    #[test]
    fn deserialize_description_event() {
        let json = json!({
            "type": "org.matrix.msc4391.command_description",
            "state_key": "JBDLR6YMe+72yqsEMi/MVdTmjN3ynPThMz+M7QLATZQ=",
            "content": { "command": "ping", "parameters": [] },
            "origin_server_ts": 111,
            "event_id": "$event",
            "room_id": "!room:example.org",
            "sender": "@bot:example.org",
        });

        assert_let!(
            Ok(AnyStateEvent::BotCommandDescription(StateEvent::Original(event))) =
                from_json_value::<AnyStateEvent>(json)
        );
        assert_eq!(event.content.command, "ping");
    }
}
