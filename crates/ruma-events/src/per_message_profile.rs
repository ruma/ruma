//! Types for per-message profiles. ([MSC4144])
//!
//! [MSC4144]: https://github.com/matrix-org/matrix-spec-proposals/pull/4144
use ruma_common::OwnedMxcUri;
use serde::{
    Deserialize, Serialize,
    de::{self, IntoDeserializer},
    ser::SerializeStruct,
};

use crate::room::EncryptedFile;

/// A profile that can be attached to a message, overriding the profile for that message.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct PerMessageProfile {
    /// An opaque string identifying this per-message profile. Clients may use it to group messages
    /// with the same ID like they would group messages from the same sender.
    pub id: String,

    /// Whether a fallback is provided for old clients.
    #[serde(default, skip_serializing_if = "ruma_common::serde::is_default")]
    pub has_fallback: bool,

    /// The display name for the per-message profile.
    ///
    /// If omitted, null or is an empty string, the displayname from the member event should be
    /// used instead.
    #[serde(
        default,
        deserialize_with = "ruma_common::serde::empty_string_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub displayname: Option<String>,

    /// The avatar for the per-message profile.
    #[serde(flatten)]
    pub avatar: Option<AvatarSource>,
}

impl PerMessageProfile {
    /// Creates a new per-message profile, with the given id, whether the fallback is provided,
    /// optional display name and avatar.
    pub fn new(
        id: String,
        has_fallback: bool,
        displayname: Option<String>,
        avatar: Option<AvatarSource>,
    ) -> Self {
        Self { id, has_fallback, displayname, avatar }
    }
}

/// The source of the per-message avatar.
#[derive(Clone, Debug)]
#[allow(clippy::exhaustive_enums)]
pub enum AvatarSource {
    /// The MXC URI to the unencrypted avatar.
    Plain(OwnedMxcUri),

    /// The encryption info of the encrypted avatar.
    Encrypted(Box<EncryptedFile>),

    /// Unsets the avatar of the per-message profile.
    Unset,
}

// Custom implementation of `Serialize`, because we have special serialization of unset avatar.
impl Serialize for AvatarSource {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("AvatarSource", 1)?;

        match self {
            AvatarSource::Plain(owned_mxc_uri) => {
                state.serialize_field("avatar_url", owned_mxc_uri)?;
            }
            AvatarSource::Encrypted(encrypted_file) => {
                state.serialize_field("avatar_file", encrypted_file)?;
            }
            AvatarSource::Unset => state.serialize_field("avatar_url", "")?,
        }

        state.end()
    }
}

// Custom implementation of `Deserialize`, because serde doesn't guarantee what variant will be
// deserialized for "externally tagged"¹ enums where multiple "tag" fields exist. We also have
// special deserialization for unset avatar.
//
// ¹ https://serde.rs/enum-representations.html
impl<'de> Deserialize<'de> for AvatarSource {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct AvatarSourceJsonRepr {
            avatar_url: Option<String>,
            avatar_file: Option<Box<EncryptedFile>>,
        }

        match AvatarSourceJsonRepr::deserialize(deserializer)? {
            AvatarSourceJsonRepr { avatar_url: None, avatar_file: None } => {
                Err(de::Error::missing_field("avatar_url"))
            }
            // Prefer avatar_file if it is set
            AvatarSourceJsonRepr { avatar_file: Some(avatar_file), .. } => {
                Ok(AvatarSource::Encrypted(avatar_file))
            }
            AvatarSourceJsonRepr { avatar_url: Some(avatar_url), .. } => {
                if avatar_url.is_empty() {
                    Ok(AvatarSource::Unset)
                } else {
                    Ok(AvatarSource::Plain(OwnedMxcUri::deserialize(
                        avatar_url.into_deserializer(),
                    )?))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use strass::assert_let;

    use super::{AvatarSource, PerMessageProfile};

    #[test]
    fn deserialize_avatar_plain() {
        let body = json!({
            "id": "example",
            "avatar_url": "mxc://maunium.net/hgXsKqlmRfpKvCZdUoWDkFQo"
        });

        let profile = serde_json::from_value::<PerMessageProfile>(body).unwrap();
        assert_let!(Some(AvatarSource::Plain(avatar_url)) = profile.avatar);
        assert_eq!(avatar_url, "mxc://maunium.net/hgXsKqlmRfpKvCZdUoWDkFQo");
    }

    #[test]
    fn deserialize_avatar_encrypted() {
        let body = json!({
            "id": "example",
            "avatar_file": {
                "v": "v2",
                "key": {
                    "alg": "A256CTR",
                    "ext": true,
                    "k": "8dXeBMBMthuXGY5zmUh9Mi0aqC1kndMZ4NCa-0RhELc",
                    "key_ops": [
                        "encrypt",
                        "decrypt"
                    ],
                    "kty": "oct"
                },
                "iv": "L6zup2cR570AAAAAAAAAAA",
                "hashes": {
                    "sha256": "/cTs+PajUcznbV3h1w5gh1AHnLjrKQVl2jU3xLCqoBI"
                },
                "url": "mxc://maunium.net/eKLhozQduElYSgBkWjtwSXoi"
            }
        });

        let source = serde_json::from_value::<PerMessageProfile>(body).unwrap();
        assert_let!(Some(AvatarSource::Encrypted(encrypted_avatar)) = source.avatar);
        assert_eq!(encrypted_avatar.url, "mxc://maunium.net/eKLhozQduElYSgBkWjtwSXoi");
    }

    #[test]
    fn deserialize_avatar_unset() {
        let body = json!({
            "id": "example",
            "avatar_url": ""
        });

        let source = serde_json::from_value::<PerMessageProfile>(body).unwrap();
        assert_let!(Some(AvatarSource::Unset) = source.avatar);
    }

    #[test]
    fn deserialize_avatar_none() {
        let body = json!({
            "id": "example",
        });

        let source = serde_json::from_value::<PerMessageProfile>(body).unwrap();
        assert_let!(None = source.avatar);
    }
}
