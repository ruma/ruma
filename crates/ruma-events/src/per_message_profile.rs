//! Types for per-message profiles. ([MSC4144])
//!
//! [MSC4144]: https://github.com/matrix-org/matrix-spec-proposals/pull/4144
use ruma_common::profile::UserProfile;
use serde::{Deserialize, Serialize};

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

    /// The user profile that should be presented.
    #[serde(flatten)]
    pub profile: UserProfile,
}

impl PerMessageProfile {
    /// Create a new per-message profile with an empty `UserProfile`.
    pub fn new(id: String, has_fallback: bool) -> Self {
        Self { id, has_fallback, profile: UserProfile::new() }
    }
}
