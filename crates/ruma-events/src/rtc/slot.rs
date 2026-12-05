//! Types for the MatrixRTC `m.rtc.slot` event ([MSC4143]).
//!
//! [MSC4143]: https://github.com/matrix-org/matrix-spec-proposals/pull/4143

use std::borrow::Cow;

use ruma_common::{
    OwnedRtcSlotId, RtcSlotId,
    serde::{JsonObject, StringEnum},
};
use ruma_macros::EventContent;
use serde::{Deserialize, Deserializer, Serialize};

use crate::PrivOwnedStr;

/// The content of an `m.rtc.slot` event.
///
/// A slot is a virtual location in a room in which a MatrixRTC application can run. The state key
/// is the [`RtcSlotId`].
///
/// A slot that is not [`RtcSlotStatus::Open`], or that is open but lacks a valid `application`
/// (or, in an encrypted room, a valid `encryption`) object, must be treated as closed.
#[derive(Clone, Debug, Deserialize, Serialize, EventContent)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
#[ruma_event(type = "m.rtc.slot", kind = State, state_key_type = OwnedRtcSlotId)]
pub struct RtcSlotEventContent {
    /// The slot's current status.
    pub status: RtcSlotStatus,

    /// The application that can run in this slot.
    ///
    /// Required if the slot is open. May be kept on a closed slot to simplify re-opening it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application: Option<RtcSlotApplication>,

    /// The encryption mechanism to use in this slot.
    ///
    /// If absent, encryption is disabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption: Option<RtcSlotEncryption>,
}

impl RtcSlotEventContent {
    /// Creates a new `RtcSlotEventContent` with the given status, without application or
    /// encryption.
    pub fn new(status: RtcSlotStatus) -> Self {
        Self { status, application: None, encryption: None }
    }

    /// Creates a new open `RtcSlotEventContent` for the given application, without encryption.
    pub fn open(application: RtcSlotApplication) -> Self {
        Self { status: RtcSlotStatus::Open, application: Some(application), encryption: None }
    }
}

/// The status of an `m.rtc.slot`.
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/doc/string_enum.md"))]
#[derive(Clone, StringEnum)]
#[ruma_enum(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RtcSlotStatus {
    /// The slot is open and members can join it.
    Open,

    /// The slot is closed.
    Closed,

    #[doc(hidden)]
    _Custom(PrivOwnedStr),
}

/// The application that can run in an `m.rtc.slot`.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
#[serde(tag = "type")]
pub enum RtcSlotApplication {
    /// The voice and video calling application, as defined in [MSC4196].
    ///
    /// [MSC4196]: https://github.com/matrix-org/matrix-spec-proposals/pull/4196
    #[serde(rename = "m.call")]
    Call(CallApplication),

    /// A custom application.
    #[doc(hidden)]
    #[serde(untagged)]
    _Custom(CustomRtcSlotApplication),
}

impl<'de> Deserialize<'de> for RtcSlotApplication {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;

        let mut obj = JsonObject::deserialize(deserializer)?;
        let application_type = match obj.remove("type") {
            Some(serde_json::Value::String(s)) => s,
            Some(_) => return Err(D::Error::custom("`type` must be a string")),
            None => return Err(D::Error::missing_field("type")),
        };

        Self::new(&application_type, obj).map_err(D::Error::custom)
    }
}

impl RtcSlotApplication {
    /// A constructor to create a custom application.
    ///
    /// Prefer to use the public variants of `RtcSlotApplication` where possible; this constructor
    /// is meant to be used for unsupported application types only and does not allow setting
    /// arbitrary data for supported ones.
    ///
    /// # Errors
    ///
    /// Returns an error if the `application_type` is known and deserialization of `data` to the
    /// corresponding `RtcSlotApplication` variant fails.
    pub fn new(application_type: &str, data: JsonObject) -> serde_json::Result<Self> {
        Ok(match application_type {
            "m.call" => Self::Call(serde_json::from_value(serde_json::Value::Object(data))?),
            _ => Self::_Custom(CustomRtcSlotApplication {
                application_type: application_type.to_owned(),
                data,
            }),
        })
    }

    /// Returns the type of this application.
    pub fn application_type(&self) -> &str {
        match self {
            Self::Call(_) => "m.call",
            Self::_Custom(custom) => &custom.application_type,
        }
    }

    /// Returns the associated data.
    ///
    /// The returned JSON object won't contain the `type` field, please use
    /// [`.application_type()`][Self::application_type] to access that.
    ///
    /// Prefer to use the public variants of `RtcSlotApplication` where possible; this method is
    /// meant to be used for custom application types only.
    pub fn data(&self) -> Cow<'_, JsonObject> {
        match self {
            Self::Call(info) => Cow::Owned(serialize_object_data(info)),
            Self::_Custom(info) => Cow::Borrowed(&info.data),
        }
    }
}

/// The slot-level properties of the `m.call` application ([MSC4196]).
///
/// The application currently doesn't define any properties.
///
/// [MSC4196]: https://github.com/matrix-org/matrix-spec-proposals/pull/4196
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct CallApplication {}

impl CallApplication {
    /// Creates a new `CallApplication`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The ID of the room-wide slot used by the `m.call` application, `m.call#room`.
    pub fn room_call_slot_id() -> OwnedRtcSlotId {
        RtcSlotId::parse("m.call#room").expect("`m.call#room` should be a valid slot ID")
    }
}

/// Information about a custom application.
///
/// This type does not implement `Deserialize` to prevent users from constructing the `_Custom`
/// variant of [`RtcSlotApplication`] for a known `type`. Deserialize through
/// [`RtcSlotApplication`] instead.
#[doc(hidden)]
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct CustomRtcSlotApplication {
    /// The type of application.
    #[serde(rename = "type")]
    application_type: String,

    /// Remaining application data.
    #[serde(flatten)]
    data: JsonObject,
}

/// The encryption mechanism used in an `m.rtc.slot`.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
#[serde(tag = "type")]
pub enum RtcSlotEncryption {
    /// Per-member encryption, as defined in [MSC4143].
    ///
    /// Every member maintains a unique sender key that is shared with the other members via
    /// to-device messages.
    ///
    /// [MSC4143]: https://github.com/matrix-org/matrix-spec-proposals/pull/4143
    #[serde(rename = "m.per_member")]
    PerMember(PerMemberEncryption),

    /// A custom encryption mechanism.
    #[doc(hidden)]
    #[serde(untagged)]
    _Custom(CustomRtcSlotEncryption),
}

impl<'de> Deserialize<'de> for RtcSlotEncryption {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;

        let mut obj = JsonObject::deserialize(deserializer)?;
        let encryption_type = match obj.remove("type") {
            Some(serde_json::Value::String(s)) => s,
            Some(_) => return Err(D::Error::custom("`type` must be a string")),
            None => return Err(D::Error::missing_field("type")),
        };

        Self::new(&encryption_type, obj).map_err(D::Error::custom)
    }
}

impl RtcSlotEncryption {
    /// A constructor to create a custom encryption mechanism.
    ///
    /// Prefer to use the public variants of `RtcSlotEncryption` where possible; this constructor
    /// is meant to be used for unsupported encryption types only and does not allow setting
    /// arbitrary data for supported ones.
    ///
    /// # Errors
    ///
    /// Returns an error if the `encryption_type` is known and deserialization of `data` to the
    /// corresponding `RtcSlotEncryption` variant fails.
    pub fn new(encryption_type: &str, data: JsonObject) -> serde_json::Result<Self> {
        Ok(match encryption_type {
            "m.per_member" => {
                Self::PerMember(serde_json::from_value(serde_json::Value::Object(data))?)
            }
            _ => Self::_Custom(CustomRtcSlotEncryption {
                encryption_type: encryption_type.to_owned(),
                data,
            }),
        })
    }

    /// Returns the type of this encryption mechanism.
    pub fn encryption_type(&self) -> &str {
        match self {
            Self::PerMember(_) => "m.per_member",
            Self::_Custom(custom) => &custom.encryption_type,
        }
    }

    /// Returns the associated data.
    ///
    /// The returned JSON object won't contain the `type` field, please use
    /// [`.encryption_type()`][Self::encryption_type] to access that.
    ///
    /// Prefer to use the public variants of `RtcSlotEncryption` where possible; this method is
    /// meant to be used for custom encryption types only.
    pub fn data(&self) -> Cow<'_, JsonObject> {
        match self {
            Self::PerMember(info) => Cow::Owned(serialize_object_data(info)),
            Self::_Custom(info) => Cow::Borrowed(&info.data),
        }
    }
}

/// The properties of the `m.per_member` encryption mechanism.
///
/// The mechanism currently doesn't define any properties.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct PerMemberEncryption {}

impl PerMemberEncryption {
    /// Creates a new `PerMemberEncryption`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Information about a custom encryption mechanism.
///
/// This type does not implement `Deserialize` to prevent users from constructing the `_Custom`
/// variant of [`RtcSlotEncryption`] for a known `type`. Deserialize through
/// [`RtcSlotEncryption`] instead.
#[doc(hidden)]
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct CustomRtcSlotEncryption {
    /// The type of encryption mechanism.
    #[serde(rename = "type")]
    encryption_type: String,

    /// Remaining encryption data.
    #[serde(flatten)]
    data: JsonObject,
}

/// Serializes the data of a known application or encryption type to a JSON object.
fn serialize_object_data<T: Serialize>(object: &T) -> JsonObject {
    use serde_json::Value as JsonValue;

    match serde_json::to_value(object).expect("slot object serialization to succeed") {
        JsonValue::Object(object) => object,
        _ => panic!("all slot application and encryption types must serialize to objects"),
    }
}

#[cfg(test)]
mod tests {
    use ruma_common::{canonical_json::assert_to_canonical_json_eq, serde::JsonObject};
    use serde_json::{from_value as from_json_value, json};
    use strass::assert_let;

    use super::{
        CallApplication, PerMemberEncryption, RtcSlotApplication, RtcSlotEncryption,
        RtcSlotEventContent, RtcSlotStatus,
    };
    use crate::{AnyStateEvent, StateEvent};

    #[test]
    fn open_slot_serialization() {
        let mut content =
            RtcSlotEventContent::open(RtcSlotApplication::Call(CallApplication::new()));
        content.encryption = Some(RtcSlotEncryption::PerMember(PerMemberEncryption::new()));

        assert_to_canonical_json_eq!(
            content,
            json!({
                "status": "open",
                "application": { "type": "m.call" },
                "encryption": { "type": "m.per_member" },
            })
        );
    }

    #[test]
    fn closed_slot_serialization() {
        assert_to_canonical_json_eq!(
            RtcSlotEventContent::new(RtcSlotStatus::Closed),
            json!({ "status": "closed" })
        );
    }

    #[test]
    fn custom_application_serialization() {
        let mut data = JsonObject::new();
        data.insert("foo".to_owned(), "bar".into());
        let content = RtcSlotEventContent::open(
            RtcSlotApplication::new("org.example.app", data.clone()).unwrap(),
        );

        assert_to_canonical_json_eq!(
            content,
            json!({
                "status": "open",
                "application": { "type": "org.example.app", "foo": "bar" },
            })
        );

        let application = content.application.unwrap();
        assert_eq!(application.application_type(), "org.example.app");
        assert_eq!(*application.data(), data);
    }

    #[test]
    fn slot_event_deserialization() {
        let json_data = json!({
            "content": {
                "status": "open",
                "application": { "type": "m.call" },
                "encryption": { "type": "m.per_member" },
            },
            "event_id": "$event:notareal.hs",
            "origin_server_ts": 134_829_848,
            "room_id": "!roomid:notareal.hs",
            "sender": "@user:notareal.hs",
            "state_key": "m.call#room",
            "type": "m.rtc.slot",
        });

        let event = from_json_value::<AnyStateEvent>(json_data).unwrap();
        assert_let!(AnyStateEvent::RtcSlot(StateEvent::Original(slot_event)) = event);
        assert_eq!(slot_event.state_key, CallApplication::room_call_slot_id());
        assert_eq!(slot_event.state_key.as_str(), "m.call#room");

        let content = slot_event.content;
        assert_eq!(content.status, RtcSlotStatus::Open);
        assert_let!(Some(RtcSlotApplication::Call(_)) = content.application);
        assert_let!(Some(RtcSlotEncryption::PerMember(_)) = content.encryption);
    }

    #[test]
    fn custom_application_deserialization() {
        let json_data = json!({
            "content": {
                "status": "closed",
                "application": { "type": "org.example.app", "foo": "bar" },
            },
            "event_id": "$event:notareal.hs",
            "origin_server_ts": 134_829_848,
            "room_id": "!roomid:notareal.hs",
            "sender": "@user:notareal.hs",
            "state_key": "org.example.app#main",
            "type": "m.rtc.slot",
        });

        let event = from_json_value::<AnyStateEvent>(json_data).unwrap();
        assert_let!(AnyStateEvent::RtcSlot(StateEvent::Original(slot_event)) = event);
        assert_eq!(slot_event.state_key.as_str(), "org.example.app#main");

        let content = slot_event.content;
        assert_eq!(content.status, RtcSlotStatus::Closed);
        let application = content.application.unwrap();
        assert_eq!(application.application_type(), "org.example.app");
        assert_eq!(application.data().get("foo").unwrap(), "bar");
        assert!(content.encryption.is_none());
    }

    #[test]
    fn invalid_slot_id_deserialization() {
        let json_data = json!({
            "content": { "status": "closed" },
            "event_id": "$event:notareal.hs",
            "origin_server_ts": 134_829_848,
            "room_id": "!roomid:notareal.hs",
            "sender": "@user:notareal.hs",
            "state_key": "m.call#Room",
            "type": "m.rtc.slot",
        });

        from_json_value::<AnyStateEvent>(json_data).unwrap_err();
    }
}
