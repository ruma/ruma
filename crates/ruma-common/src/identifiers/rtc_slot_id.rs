//! MatrixRTC slot ID.

use ruma_macros::IdDst;

use super::IdParseError;

/// The ID of an `m.rtc.slot`, used as the `state_key` of the event ([MSC4143]).
///
/// A slot ID has the form `{application_type}#{application_slot_id}`, where both parts follow the
/// [Common Namespaced Identifier Grammar], for example `m.call#room`.
///
/// The parts are not exposed because the slot ID must not be parsed, use the event's `application`
/// instead.
///
/// [MSC4143]: https://github.com/matrix-org/matrix-spec-proposals/pull/4143
/// [Common Namespaced Identifier Grammar]: https://spec.matrix.org/v1.19/appendices/#common-namespaced-identifier-grammar
#[repr(transparent)]
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash, IdDst)]
#[ruma_id(validate = ruma_identifiers_validation::rtc_slot_id::validate)]
pub struct RtcSlotId(str);

impl RtcSlotId {
    /// Constructs a new `OwnedRtcSlotId` from the given application type and application-specific
    /// slot ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the resulting slot ID is invalid.
    pub fn from_parts(
        application_type: &str,
        application_slot_id: &str,
    ) -> Result<OwnedRtcSlotId, IdParseError> {
        Self::parse(format!("{application_type}#{application_slot_id}"))
    }
}

#[cfg(test)]
mod tests {
    use ruma_identifiers_validation::Error;

    use super::RtcSlotId;

    #[test]
    fn validate_rtc_slot_id() {
        assert_eq!(RtcSlotId::from_parts("m.call", "room").unwrap(), "m.call#room");
        RtcSlotId::parse("org.example.app#my_slot-2.0").unwrap();

        assert_eq!(RtcSlotId::parse(""), Err(Error::Empty));
        assert_eq!(RtcSlotId::parse("M.call#room"), Err(Error::InvalidCharacters));
        assert_eq!(RtcSlotId::parse("m.call#room!"), Err(Error::InvalidCharacters));
        assert_eq!(
            RtcSlotId::from_parts("m.call", &"a".repeat(250)),
            Err(Error::MaximumLengthExceeded)
        );
    }
}
