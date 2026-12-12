//! `Deserialize` implementation for RoomMessageEventContent and MessageType.

use as_variant::as_variant;
use ruma_common::serde::{JsonObject, from_raw_json_value};
use serde::{Deserialize, de};
use serde_json::{Value as JsonValue, value::RawValue as RawJsonValue};

#[cfg(feature = "unstable-msc4274")]
use super::gallery::{CustomGalleryItemContent, GalleryItemType};
use super::{
    MessageType, RoomMessageEventContent, RoomMessageEventContentWithoutRelation,
    relation_serde::deserialize_relation,
};
#[cfg(feature = "unstable-msc4144")]
use crate::per_message_profiles::PerMessageProfile;
#[cfg(feature = "unstable-msc4471")]
use crate::stream::StreamDescriptor;
use crate::{Mentions, room::message::CustomMessageContent};

impl<'de> Deserialize<'de> for RoomMessageEventContent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let json = Box::<RawJsonValue>::deserialize(deserializer)?;

        let mut deserializer = serde_json::Deserializer::from_str(json.get());
        let relates_to = deserialize_relation(&mut deserializer).map_err(de::Error::custom)?;

        let MentionsDeHelper {
            mentions,
            #[cfg(feature = "unstable-msc4471")]
            stream,
            #[cfg(feature = "unstable-msc4144")]
            per_message_profile,
        } = from_raw_json_value(&json)?;

        Ok(Self {
            msgtype: from_raw_json_value(&json)?,
            relates_to,
            mentions,
            #[cfg(feature = "unstable-msc4471")]
            stream,
            #[cfg(feature = "unstable-msc4144")]
            per_message_profile,
        })
    }
}

impl<'de> Deserialize<'de> for RoomMessageEventContentWithoutRelation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let json = Box::<RawJsonValue>::deserialize(deserializer)?;

        let MentionsDeHelper {
            mentions,
            #[cfg(feature = "unstable-msc4471")]
            stream,
            #[cfg(feature = "unstable-msc4144")]
            per_message_profile,
        } = from_raw_json_value(&json)?;

        Ok(Self {
            msgtype: from_raw_json_value(&json)?,
            mentions,
            #[cfg(feature = "unstable-msc4471")]
            stream,
            #[cfg(feature = "unstable-msc4144")]
            per_message_profile,
        })
    }
}

#[derive(Deserialize)]
struct MentionsDeHelper {
    #[serde(rename = "m.mentions")]
    mentions: Option<Mentions>,

    #[cfg(feature = "unstable-msc4471")]
    #[serde(rename = "org.matrix.msc4471.stream")]
    stream: Option<StreamDescriptor>,
    #[cfg(feature = "unstable-msc4144")]
    #[serde(rename = "com.beeper.per_message_profile")]
    per_message_profile: Option<PerMessageProfile>,
}

/// Helper struct to determine the msgtype from a `serde_json::value::RawValue`
#[derive(Debug, Deserialize)]
struct MessageTypeDeHelper {
    /// The message type field
    msgtype: String,
}

impl<'de> Deserialize<'de> for MessageType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let json = Box::<RawJsonValue>::deserialize(deserializer)?;
        let MessageTypeDeHelper { msgtype } = from_raw_json_value(&json)?;

        Ok(match msgtype.as_ref() {
            "m.audio" => Self::Audio(from_raw_json_value(&json)?),
            "m.emote" => Self::Emote(from_raw_json_value(&json)?),
            "m.file" => Self::File(from_raw_json_value(&json)?),
            #[cfg(feature = "unstable-msc4274")]
            "dm.filament.gallery" => Self::Gallery(from_raw_json_value(&json)?),
            "m.image" => Self::Image(from_raw_json_value(&json)?),
            "m.location" => Self::Location(from_raw_json_value(&json)?),
            "m.notice" => Self::Notice(from_raw_json_value(&json)?),
            "m.server_notice" => Self::ServerNotice(from_raw_json_value(&json)?),
            "m.text" => Self::Text(from_raw_json_value(&json)?),
            "m.video" => Self::Video(from_raw_json_value(&json)?),
            "m.key.verification.request" => Self::VerificationRequest(from_raw_json_value(&json)?),
            _ => {
                let mut data = from_raw_json_value::<JsonObject, _>(&json)?;
                data.remove("msgtype");
                let body = data
                    .remove("body")
                    .and_then(|value| as_variant!(value, JsonValue::String))
                    .ok_or_else(|| de::Error::missing_field("body"))?;

                Self::_Custom(CustomMessageContent { msgtype, body, data })
            }
        })
    }
}

/// Helper struct to determine the itemtype from a `serde_json::value::RawValue`
#[derive(Debug, Deserialize)]
#[cfg(feature = "unstable-msc4274")]
struct ItemTypeDeHelper {
    /// The item type field
    itemtype: String,
}

#[cfg(feature = "unstable-msc4274")]
impl<'de> Deserialize<'de> for GalleryItemType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let json = Box::<RawJsonValue>::deserialize(deserializer)?;
        let ItemTypeDeHelper { itemtype } = from_raw_json_value(&json)?;

        Ok(match itemtype.as_ref() {
            "m.audio" => Self::Audio(from_raw_json_value(&json)?),
            "m.file" => Self::File(from_raw_json_value(&json)?),
            "m.image" => Self::Image(from_raw_json_value(&json)?),
            "m.video" => Self::Video(from_raw_json_value(&json)?),
            _ => {
                let mut data = from_raw_json_value::<JsonObject, _>(&json)?;
                data.remove("itemtype");
                let body = data
                    .remove("body")
                    .and_then(|value| as_variant!(value, JsonValue::String))
                    .ok_or_else(|| de::Error::missing_field("body"))?;

                Self::_Custom(CustomGalleryItemContent { itemtype, body, data })
            }
        })
    }
}

#[allow(unreachable_pub)] // https://github.com/rust-lang/rust/issues/112615
#[cfg(feature = "unstable-msc3488")]
pub(in super::super) mod msc3488 {
    use ruma_common::MilliSecondsSinceUnixEpoch;
    use serde::{Deserialize, Serialize};

    use crate::{
        location::{AssetContent, LocationContent},
        message::historical_serde::MessageContentBlock,
        room::message::{LocationInfo, LocationMessageEventContent},
    };

    /// Deserialize helper type for `LocationMessageEventContent` with unstable fields from msc3488.
    #[derive(Serialize, Deserialize)]
    pub(in super::super) struct LocationMessageEventContentSerDeHelper {
        pub body: String,

        pub geo_uri: String,

        #[serde(skip_serializing_if = "Option::is_none")]
        pub info: Option<Box<LocationInfo>>,

        #[serde(flatten)]
        pub message: Option<MessageContentBlock>,

        #[serde(rename = "org.matrix.msc3488.location", skip_serializing_if = "Option::is_none")]
        pub location: Option<LocationContent>,

        #[serde(rename = "org.matrix.msc3488.asset", skip_serializing_if = "Option::is_none")]
        pub asset: Option<AssetContent>,

        #[serde(rename = "org.matrix.msc3488.ts", skip_serializing_if = "Option::is_none")]
        pub ts: Option<MilliSecondsSinceUnixEpoch>,
    }

    impl From<LocationMessageEventContent> for LocationMessageEventContentSerDeHelper {
        fn from(value: LocationMessageEventContent) -> Self {
            let LocationMessageEventContent { body, geo_uri, info, message, location, asset, ts } =
                value;

            Self { body, geo_uri, info, message: message.map(Into::into), location, asset, ts }
        }
    }

    impl From<LocationMessageEventContentSerDeHelper> for LocationMessageEventContent {
        fn from(value: LocationMessageEventContentSerDeHelper) -> Self {
            let LocationMessageEventContentSerDeHelper {
                body,
                geo_uri,
                info,
                message,
                location,
                asset,
                ts,
            } = value;

            LocationMessageEventContent {
                body,
                geo_uri,
                info,
                message: message.map(Into::into),
                location,
                asset,
                ts,
            }
        }
    }
}
