//! Types for the [`m.ignored_user_list`] event.
//!
//! [`m.ignored_user_list`]: https://spec.matrix.org/v1.19/client-server-api/#mignored_user_list

use std::collections::BTreeMap;

use ruma_common::OwnedUserId;
#[cfg(feature = "unstable-msc4596")]
use ruma_common::{OwnedRoomId, RoomId};
use ruma_macros::EventContent;
#[cfg(feature = "unstable-msc4596")]
use ruma_macros::StringEnum;
use serde::{Deserialize, Serialize};

#[cfg(feature = "unstable-msc4596")]
use crate::PrivOwnedStr;

/// The content of an `m.ignored_user_list` event.
///
/// A list of users to ignore.
#[derive(Clone, Debug, Default, Deserialize, Serialize, EventContent)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
#[ruma_event(type = "m.ignored_user_list", kind = GlobalAccountData)]
pub struct IgnoredUserListEventContent {
    /// A map of users to ignore.
    ///
    /// As [`IgnoredUser`] is currently empty, only the user IDs are useful and
    /// can be accessed with the `.keys()` and `into_keys()` iterators.
    pub ignored_users: BTreeMap<OwnedUserId, IgnoredUser>,
}

impl IgnoredUserListEventContent {
    /// Creates a new `IgnoredUserListEventContent` from the given map of ignored user.
    pub fn new(ignored_users: BTreeMap<OwnedUserId, IgnoredUser>) -> Self {
        Self { ignored_users }
    }

    /// Creates a new `IgnoredUserListEventContent` from the given list of users.
    pub fn users(ignored_users: impl IntoIterator<Item = OwnedUserId>) -> Self {
        Self::new(ignored_users.into_iter().map(|id| (id, IgnoredUser::default())).collect())
    }
}

/// The ignore mode to apply to user ignores.
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/doc/string_enum.md"))]
#[cfg(feature = "unstable-msc4596")]
#[derive(StringEnum, Default, Clone)]
#[ruma_enum(rename_all = "lowercase")]
#[non_exhaustive]
pub enum IgnoredUserMode {
    /// The user is ignored on the server, so events will not be sent to the client, nor fetchable
    /// on-demand.
    #[default]
    Hard,

    /// The user is only ignored on the client, so events will be sent to the client, but not
    /// displayed by default.
    Soft,

    #[doc(hidden)]
    _Custom(PrivOwnedStr),
}

/// Details about an ignored user.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct IgnoredUser {
    /// The "ignore mode" for this user, which determines whether the user is ignored on the server
    /// or only on the client.
    /// Uses the unstable prefix from [MSC4596].
    ///
    /// [MSC4596]: https://github.com/matrix-org/matrix-spec-proposals/pull/4596
    #[cfg(feature = "unstable-msc4596")]
    #[serde(
        default,
        rename = "uk.timedout.msc4596.mode",
        skip_serializing_if = "ruma_common::serde::is_default"
    )]
    pub mode: IgnoredUserMode,

    /// Any overrides for this user's ignore metadata in specific rooms.
    /// Uses the unstable prefix from [MSC4596].
    ///
    /// [MSC4596]: https://github.com/matrix-org/matrix-spec-proposals/pull/4596
    #[cfg(feature = "unstable-msc4596")]
    #[serde(
        default,
        rename = "uk.timedout.msc4596.overrides",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub overrides: BTreeMap<OwnedRoomId, IgnoredUserOverride>,
}

impl IgnoredUser {
    /// Creates an empty `IgnoredUser`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Determines the effective ignore mode for this user in the given room, taking into account
    /// any per-room overrides, according to [MSC4596].
    ///
    /// [MSC4596]: https://github.com/matrix-org/matrix-spec-proposals/pull/4596
    #[cfg(feature = "unstable-msc4596")]
    pub fn mode(&self, room_id: &RoomId) -> &IgnoredUserMode {
        self.overrides.get(room_id).and_then(|ov| ov.mode.as_ref()).unwrap_or(&self.mode)
    }
}

/// Override content for per-user ignore metadata, per [MSC4596].
///
/// [MSC4596]: https://github.com/matrix-org/matrix-spec-proposals/pull/4596
#[cfg(feature = "unstable-msc4596")]
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[cfg_attr(not(ruma_unstable_exhaustive_types), non_exhaustive)]
pub struct IgnoredUserOverride {
    /// The overridden ignore mode for this user in the specified room.
    ///
    /// If this value is None, the global value should be used instead.
    #[serde(default, rename = "uk.timedout.msc4596.mode", skip_serializing_if = "Option::is_none")]
    pub mode: Option<IgnoredUserMode>,
}

#[cfg(feature = "unstable-msc4596")]
impl IgnoredUserOverride {
    /// Creates an empty `IgnoredUserOverride`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `IgnoredUserOverride` with the given mode.
    pub fn with_mode(mode: IgnoredUserMode) -> Self {
        Self { mode: Some(mode) }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "unstable-msc4596")]
    use std::collections::BTreeMap;

    #[cfg(feature = "unstable-msc4596")]
    use assign::assign;
    #[cfg(feature = "unstable-msc4596")]
    use ruma_common::owned_room_id;
    use ruma_common::{canonical_json::assert_to_canonical_json_eq, owned_user_id};
    use serde_json::{from_value as from_json_value, json};
    use strass::assert_let;

    use super::IgnoredUserListEventContent;
    #[cfg(feature = "unstable-msc4596")]
    use super::{IgnoredUser, IgnoredUserMode, IgnoredUserOverride};
    use crate::AnyGlobalAccountDataEvent;

    #[test]
    fn serialization() {
        let ignored_user_list =
            IgnoredUserListEventContent::users(vec![owned_user_id!("@carl:example.com")]);

        assert_to_canonical_json_eq!(
            ignored_user_list,
            json!({
                "ignored_users": {
                    "@carl:example.com": {}
                },
            }),
        );
    }

    #[test]
    fn deserialization() {
        let json = json!({
            "content": {
                "ignored_users": {
                    "@carl:example.com": {}
                }
            },
            "type": "m.ignored_user_list"
        });

        assert_let!(
            Ok(AnyGlobalAccountDataEvent::IgnoredUserList(ev)) =
                from_json_value::<AnyGlobalAccountDataEvent>(json)
        );
        assert_eq!(ev.content.ignored_users.keys().collect::<Vec<_>>(), &["@carl:example.com"]);
    }

    #[cfg(feature = "unstable-msc4596")]
    #[test]
    fn serialization_with_mode() {
        let carl = owned_user_id!("@carl:example.com");
        let mut ignored_user_list = IgnoredUserListEventContent::new(BTreeMap::new());
        ignored_user_list
            .ignored_users
            .insert(carl.clone(), assign!(IgnoredUser::new(), {mode: IgnoredUserMode::Soft}));

        assert_to_canonical_json_eq!(
            ignored_user_list,
            json!({
                "ignored_users": {
                    "@carl:example.com": {
                        "uk.timedout.msc4596.mode": "soft"
                    }
                },
            }),
        );

        // Add an override for a specific room
        let room_id = owned_room_id!("!roomid:example.com");
        ignored_user_list
            .ignored_users
            .get_mut(&carl)
            .unwrap()
            .overrides
            .insert(room_id.clone(), IgnoredUserOverride::with_mode(IgnoredUserMode::Hard));

        assert_to_canonical_json_eq!(
            ignored_user_list,
            json!({
                "ignored_users": {
                    "@carl:example.com": {
                        "uk.timedout.msc4596.mode": "soft",
                        "uk.timedout.msc4596.overrides": {
                            "!roomid:example.com": {
                                "uk.timedout.msc4596.mode": "hard"
                            }
                        }
                    }
                },
            }),
        );
    }

    #[cfg(feature = "unstable-msc4596")]
    #[test]
    fn deserialization_with_mode() {
        let json = json!({
            "content": {
                "ignored_users": {
                    "@carl:example.com": {
                        "uk.timedout.msc4596.mode": "soft",
                        "uk.timedout.msc4596.overrides": {
                            "!roomid:example.com": {
                                "uk.timedout.msc4596.mode": "hard"
                            }
                        }
                    }
                }
            },
            "type": "m.ignored_user_list"
        });

        assert_let!(
            Ok(AnyGlobalAccountDataEvent::IgnoredUserList(ev)) =
                from_json_value::<AnyGlobalAccountDataEvent>(json)
        );
        let carl = owned_user_id!("@carl:example.com");
        let room_id = owned_room_id!("!roomid:example.com");
        assert_eq!(ev.content.ignored_users[&carl].mode, IgnoredUserMode::Soft);
        assert_eq!(
            ev.content.ignored_users[&carl].overrides[&room_id].mode,
            Some(IgnoredUserMode::Hard)
        );
    }

    #[cfg(feature = "unstable-msc4596")]
    #[test]
    fn effective_mode_calculates_correctly() {
        let carl = owned_user_id!("@carl:example.com");
        let room_id = owned_room_id!("!roomid:example.com");

        let mut ignored_user_list = IgnoredUserListEventContent::new(BTreeMap::new());
        let ignored_user_override = IgnoredUserOverride::with_mode(IgnoredUserMode::Soft);
        let mut ignored_user = IgnoredUser::new();
        ignored_user.overrides.insert(room_id.clone(), ignored_user_override);
        ignored_user_list.ignored_users.insert(carl.clone(), ignored_user);
        // The default mode for carl will be "hard" because it isn't set in UserIgnore,
        // but it should be "soft" when checking !roomid:example.com because of the override.
        // Likewise, it should be "hard" when checking any other room because there's
        // no override, so the default mode is used.

        assert_eq!(ignored_user_list.ignored_users[&carl].mode, IgnoredUserMode::Hard);
        assert_eq!(ignored_user_list.ignored_users[&carl].mode(&room_id), &IgnoredUserMode::Soft);
        let other_room_id = owned_room_id!("!otherroomid:example.com");
        assert_eq!(
            ignored_user_list.ignored_users[&carl].mode(&other_room_id),
            &IgnoredUserMode::Hard
        );
    }
}
