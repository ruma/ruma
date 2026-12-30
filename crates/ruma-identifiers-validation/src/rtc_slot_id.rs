use crate::{Error, ID_MAX_BYTES};

/// Validate the ID of an `m.rtc.slot`, as defined in [MSC4143].
///
/// The slot ID must not be empty, must not exceed 255 bytes, and must only contain the characters
/// allowed by the [Common Namespaced Identifier Grammar], plus `#`.
///
/// [MSC4143]: https://github.com/matrix-org/matrix-spec-proposals/pull/4143
/// [Common Namespaced Identifier Grammar]: https://spec.matrix.org/v1.19/appendices/#common-namespaced-identifier-grammar
pub fn validate(slot_id: &str) -> Result<(), Error> {
    if slot_id.is_empty() {
        return Err(Error::Empty);
    }

    if slot_id.len() > ID_MAX_BYTES {
        return Err(Error::MaximumLengthExceeded);
    }

    if !slot_id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'#'))
    {
        return Err(Error::InvalidCharacters);
    }

    Ok(())
}
