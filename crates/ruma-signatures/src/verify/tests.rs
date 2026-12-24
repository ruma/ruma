use std::collections::BTreeMap;

use assert_matches::assert_matches;
use ruma_common::{
    CanonicalJsonObject, CanonicalJsonValue, ServerSigningKeyId, SigningKeyAlgorithm,
    canonical_json::CanonicalJsonFieldError,
    owned_server_name,
    room_version_rules::{RedactionRules, RoomVersionRules, SignaturesRules},
    serde::Base64,
};
use ruma_events::room::policy::RoomPolicyEventContent;
use serde_json::json;
use strass::assert_let;

use super::{
    required_server_signatures_to_verify_event, to_canonical_json_string_for_signing,
    verify_canonical_json_bytes, verify_event,
};
use crate::{
    Ed25519KeyPair, Ed25519VerificationError, JsonError, KeyPair, MAX_PDU_BYTES, PublicKeyMap,
    PublicKeySet, VerificationError, Verified, sign_event, sign_json,
    verify_policy_server_signature,
};

fn generate_key_pair(name: &str) -> Ed25519KeyPair {
    let key_content = Ed25519KeyPair::generate();
    Ed25519KeyPair::from_der(&key_content, name.to_owned())
        .unwrap_or_else(|_| panic!("{key_content:?}"))
}

fn add_key_to_map(public_key_map: &mut PublicKeyMap, name: &str, pair: &Ed25519KeyPair) {
    let sender_key_map = public_key_map.entry(name.to_owned()).or_default();
    let encoded_public_key = Base64::new(pair.public_key().to_vec());
    let version = ServerSigningKeyId::from_parts(
        SigningKeyAlgorithm::Ed25519,
        pair.version().try_into().unwrap(),
    );

    sender_key_map.insert(version.to_string(), encoded_public_key);
}

fn add_invalid_key_to_map(public_key_map: &mut PublicKeyMap, name: &str, pair: &Ed25519KeyPair) {
    let sender_key_map = public_key_map.entry(name.to_owned()).or_default();
    let encoded_public_key = Base64::new(pair.public_key().to_vec());
    let version = ServerSigningKeyId::from_parts(
        SigningKeyAlgorithm::from("an-unknown-algorithm"),
        pair.version().try_into().unwrap(),
    );

    sender_key_map.insert(version.to_string(), encoded_public_key);
}

#[test]
fn verify_event_does_not_check_signatures_invite_via_third_party_id() {
    let signed_event = serde_json::from_str(
            r#"{
                "auth_events": [],
                "content": {
                    "membership": "invite",
                    "third_party_invite": {
                        "display_name": "alice",
                        "signed": {
                            "mxid": "@alice:example.org",
                            "signatures": {
                                "magic.forest": {
                                    "ed25519:3": "fQpGIW1Snz+pwLZu6sTy2aHy/DYWWTspTJRPyNp0PKkymfIsNffysMl6ObMMFdIJhk6g6pwlIqZ54rxo8SLmAg"
                                }
                            },
                            "token": "abc123"
                        }
                    }
                },
                "depth": 3,
                "hashes": {
                    "sha256": "JVnMuH5tZtHIArcZ1eqFJJjhzBSZtQ+xF+9S82X0s24"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@a:domain",
                "signatures": {
                    "domain": {
                        "ed25519:1": "KxwGjPSDEtvnFgU00fwFz+l6d2pJM6XBIaMEn81SXPTRl16AqLAYqfIReFGZlHi5KLjAWbOoMszkwsQma+lYAg"
                    }
                },
                "type": "m.room.member",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#
        ).unwrap();

    let public_key_map = BTreeMap::new();
    let verification = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6).unwrap();

    assert_eq!(verification, Verified::All);
}

#[test]
fn verify_event_check_signatures_for_sender_of_invite_via_third_party_id_with_hash_mismatch() {
    let key_pair = generate_key_pair("1");
    let unsigned_event = invite_via_third_party_id("5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos");
    let public_keys = BTreeMap::new();

    // Before room version 11, the redacted event is a regular invite.
    let verification_result = verify_event(&public_keys, &unsigned_event, &RoomVersionRules::V6);

    assert_let!(Err(VerificationError::NoSignaturesForEntity(entity)) = verification_result);
    assert_eq!(entity, "domain-sender");

    // Since room version 11, the redacted event is still an invite via third-party ID.
    let verification = verify_event(&public_keys, &unsigned_event, &RoomVersionRules::V11).unwrap();

    assert_eq!(verification, Verified::Signatures);

    let redaction_rules = &RoomVersionRules::V6.redaction;
    let signed_event = with_signature(unsigned_event, "domain-sender", &key_pair, redaction_rules);
    let public_keys = public_keys_for("domain-sender", &key_pair);
    let verification = verify_event(&public_keys, &signed_event, &RoomVersionRules::V6).unwrap();

    assert_eq!(verification, Verified::Signatures);
}

#[test]
fn verify_event_checks_event_id_before_content_hash_of_invite_via_third_party_id() {
    let too_large_event = serde_json::from_value(json!({
        "auth_events": [],
        "content": {
            "membership": "invite",
            "third_party_invite": {
                "display_name": "a".repeat(MAX_PDU_BYTES),
            },
        },
        "depth": 3,
        "hashes": {
            "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
        },
        "origin": "domain",
        "origin_server_ts": 1_000_000,
        "prev_events": [],
        "room_id": "!x:domain",
        "sender": "@name:domain-sender",
        "signatures": {},
        "state_key": "@name:domain-target-user",
        "type": "m.room.member",
    }))
    .unwrap();

    let public_keys = BTreeMap::new();
    let verification_result = verify_event(&public_keys, &too_large_event, &RoomVersionRules::V1);

    assert_let!(
        Err(VerificationError::Json(JsonError::Field(CanonicalJsonFieldError::Missing { path }))) =
            verification_result
    );

    assert_eq!(path, "event_id");
}

/// An `m.room.member` invite that results from a third-party invite.
///
/// The hash of its content is `LpLnyd1JRNfArcBqC6M/XoHQ4/Nhz7juX5XoB6p+f4o`.
fn invite_via_third_party_id(content_hash: &str) -> CanonicalJsonObject {
    serde_json::from_value(json!({
        "event_id": "$event_id:domain-event",
        "auth_events": [
            "$room_create",
            "$power_levels",
            "$sender_room_member",
        ],
        "content": {
            "membership": "invite",
            "third_party_invite": {},
        },
        "depth": 3,
        "hashes": {
            "sha256": content_hash,
        },
        "origin": "domain",
        "origin_server_ts": 1_000_000,
        "prev_events": [
            "$another_message",
        ],
        "room_id": "!x:domain",
        "sender": "@name:domain-sender",
        "signatures": {},
        "state_key": "@name:domain-target-user",
        "type": "m.room.member",
        "unsigned": {
            "age_ts": 1_000_000,
        }
    }))
    .unwrap()
}

fn with_signature(
    mut object: CanonicalJsonObject,
    name: &str,
    pair: &Ed25519KeyPair,
    rules: &RedactionRules,
) -> CanonicalJsonObject {
    sign_event(name, pair, &mut object, rules).unwrap();

    object
}

fn public_keys_for(name: &str, pair: &Ed25519KeyPair) -> PublicKeyMap {
    let mut public_keys = BTreeMap::new();

    add_key_to_map(&mut public_keys, name, pair);

    public_keys
}

#[test]
fn verify_event_check_signatures_for_both_sender_and_event_id() {
    let key_pair_sender = generate_key_pair("1");
    let key_pair_event = generate_key_pair("2");
    let mut signed_event = serde_json::from_str(
        r#"{
                "event_id": "$event_id:domain-event",
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();
    sign_json("domain-event", &key_pair_event, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);
    add_key_to_map(&mut public_key_map, "domain-event", &key_pair_event);

    let verification = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V1).unwrap();

    assert_eq!(verification, Verified::Signatures);
}

#[test]
fn verify_event_check_signatures_for_authorized_user() {
    let key_pair_sender = generate_key_pair("1");
    let key_pair_authorized = generate_key_pair("2");
    let mut signed_event = serde_json::from_str(
        r#"{
                "event_id": "$event_id:domain-event",
                "auth_events": [],
                "content": {
                    "membership": "join",
                    "join_authorised_via_users_server": "@authorized:domain-authorized"
                },
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "m.room.member",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();
    sign_json("domain-authorized", &key_pair_authorized, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);
    add_key_to_map(&mut public_key_map, "domain-authorized", &key_pair_authorized);

    let verification = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V9).unwrap();

    assert_eq!(verification, Verified::Signatures);
}

#[test]
fn verification_fails_if_missing_signatures_for_authorized_user() {
    let key_pair_sender = generate_key_pair("1");
    let mut signed_event = serde_json::from_str(
        r#"{
                "event_id": "$event_id:domain-event",
                "auth_events": [],
                "content": {"join_authorised_via_users_server": "@authorized:domain-authorized"},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let verification_result = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V9);

    assert_let!(Err(VerificationError::NoSignaturesForEntity(server)) = verification_result);
    assert_eq!(server, "domain-authorized");
}

#[test]
fn verification_fails_if_required_keys_are_not_given() {
    let key_pair_sender = generate_key_pair("1");

    let mut signed_event = serde_json::from_str(
        r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();

    // Verify with an empty public key map should fail due to missing public keys
    let public_key_map = BTreeMap::new();
    let verification_result = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6);

    assert_let!(Err(VerificationError::NoPublicKeysForEntity(entity)) = verification_result);
    assert_eq!(entity, "domain-sender");
}

#[test]
fn verify_event_fails_if_public_key_is_invalid() {
    let key_pair_sender = generate_key_pair("1");

    let mut signed_event = serde_json::from_str(
        r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = PublicKeyMap::new();
    let mut sender_key_map = PublicKeySet::new();
    let newly_generated_key_pair = generate_key_pair("2");
    let encoded_public_key = Base64::new(newly_generated_key_pair.public_key().to_vec());
    let version = ServerSigningKeyId::from_parts(
        SigningKeyAlgorithm::Ed25519,
        key_pair_sender.version().try_into().unwrap(),
    );
    sender_key_map.insert(version.to_string(), encoded_public_key);
    public_key_map.insert("domain-sender".to_owned(), sender_key_map);

    let verification_result = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6);

    assert_let!(
        Err(VerificationError::Ed25519(Ed25519VerificationError::SignatureVerification(error))) =
            verification_result
    );
    // dalek doesn't expose InternalError :(
    // https://github.com/dalek-cryptography/ed25519-dalek/issues/174
    assert!(format!("{error:?}").contains("Some(Verification equation was not satisfied)"));
}

#[test]
fn verify_event_check_signatures_for_sender_is_allowed_with_unknown_algorithms_in_key_map() {
    let key_pair_sender = generate_key_pair("1");
    let mut signed_event = serde_json::from_str(
        r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);
    add_invalid_key_to_map(&mut public_key_map, "domain-sender", &generate_key_pair("2"));

    let verification = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6).unwrap();

    assert_eq!(verification, Verified::Signatures);
}

#[test]
fn verify_event_succeeds_when_missing_key_and_event_is_signed_multiple_times_by_same_entity() {
    let key_pair_sender = generate_key_pair("1");
    let secondary_key_pair_sender = generate_key_pair("2");
    let mut signed_event = serde_json::from_str(
        r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();
    sign_json("domain-sender", &secondary_key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let verification = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6).unwrap();
    assert_eq!(verification, Verified::Signatures);
}

#[test]
fn verify_event_fails_when_missing_key_and_event_is_signed_once_by_entity() {
    let key_pair_sender = generate_key_pair("1");
    let secondary_key_pair_sender = generate_key_pair("2");
    let mut signed_event = serde_json::from_str(
        r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &secondary_key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let verification_result = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6);
    assert_let!(
        Err(VerificationError::NoSupportedSignatureForEntity(entity)) = verification_result
    );
    assert_eq!(entity, "domain-sender");
}

#[test]
fn verify_event_checks_all_signatures_from_sender_entity() {
    let key_pair_sender = generate_key_pair("1");
    let secondary_key_pair_sender = generate_key_pair("2");
    let mut signed_event = serde_json::from_str(
        r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                }
            }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();
    sign_json("domain-sender", &secondary_key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);
    add_key_to_map(&mut public_key_map, "domain-sender", &secondary_key_pair_sender);

    let verification = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6).unwrap();

    assert_eq!(verification, Verified::Signatures);
}

#[test]
fn verify_event_with_single_key_with_unknown_algorithm_should_not_accept_event() {
    let key_pair_sender = generate_key_pair("1");
    let signed_event = serde_json::from_str(
            r#"{
                "auth_events": [],
                "content": {},
                "depth": 3,
                "hashes": {
                    "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
                },
                "origin": "domain",
                "origin_server_ts": 1000000,
                "prev_events": [],
                "room_id": "!x:domain",
                "sender": "@name:domain-sender",
                "type": "X",
                "unsigned": {
                    "age_ts": 1000000
                },
                "signatures": {
                    "domain-sender": {
                        "an-unknown-algorithm:1": "pE5UT/4JiY7YZDtZDOsEaxc0wblurdoYqNQx4bCXORA3vLFOGOK10Q/xXVLPWWgIKo15LNvWwWd/2YjmdPvYCg"
                    }
                }
            }"#,
        )
        .unwrap();

    let mut public_key_map = BTreeMap::new();
    add_invalid_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let verification_result = verify_event(&public_key_map, &signed_event, &RoomVersionRules::V6);
    assert_let!(
        Err(VerificationError::NoSupportedSignatureForEntity(entity)) = verification_result
    );
    assert_eq!(entity, "domain-sender");
}

#[test]
fn required_server_signatures_to_verify_event_message() {
    let message_event_json = json!({
        "event_id": "$event_id:domain-event",
        "auth_events": [
            "$room_create",
            "$power_levels",
            "$sender_room_member",
        ],
        "content": {
            "msgtype": "text",
            "body": "Hello world!",
        },
        "depth": 3,
        "hashes": {
            "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
        },
        "origin": "domain",
        "origin_server_ts": 1_000_000,
        "prev_events": [
            "$another_message",
        ],
        "room_id": "!x:domain",
        "sender": "@name:domain-sender",
        "type": "m.room.message",
        "unsigned": {
            "age_ts": 1_000_000,
        }
    });
    let object = serde_json::from_value(message_event_json).unwrap();

    // Check for room v1.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V1).unwrap();
    assert_eq!(servers.len(), 2);
    assert!(servers.contains("domain-sender"));
    assert!(servers.contains("domain-event"));

    // Check for room v3.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V3).unwrap();
    assert_eq!(servers.len(), 1);
    assert!(servers.contains("domain-sender"));
}

#[test]
fn required_server_signatures_to_verify_event_invite_via_third_party() {
    let object = invite_via_third_party_id("LpLnyd1JRNfArcBqC6M/XoHQ4/Nhz7juX5XoB6p+f4o");

    // Check for room v1.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V1).unwrap();
    assert_eq!(servers.len(), 1);
    assert!(servers.contains("domain-event"));

    // Check for room v3.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V3).unwrap();
    assert_eq!(servers.len(), 0);
}

#[test]
fn required_server_signatures_to_verify_event_invite_via_third_party_with_hash_mismatch() {
    // The redacted event is used instead, which is a regular invite before room version 11.
    let object = invite_via_third_party_id("5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos");
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V1).unwrap();

    assert_eq!(servers.len(), 2);
    assert!(servers.contains("domain-event"));
    assert!(servers.contains("domain-sender"));

    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V3).unwrap();

    assert_eq!(servers.len(), 1);
    assert!(servers.contains("domain-sender"));

    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V11).unwrap();

    assert_eq!(servers.len(), 0);
}

#[test]
fn required_server_signatures_to_verify_event_invite_via_third_party_without_content_hash() {
    // `verify_event()` refuses an event without a content hash, so the exemption is kept.
    let object = without_field(invite_via_third_party_id(""), "hashes");
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V3).unwrap();

    assert_eq!(servers.len(), 0);
}

fn without_field(mut object: CanonicalJsonObject, field: &str) -> CanonicalJsonObject {
    object.remove(field);

    object
}

#[test]
fn required_server_signatures_to_verify_event_restricted() {
    let message_event_json = json!({
        "event_id": "$event_id:domain-event",
        "auth_events": [
            "$room_create",
            "$power_levels",
            "$sender_room_member",
        ],
        "content": {
            "membership": "join",
            "join_authorised_via_users_server": "@name:domain-authorize-user",
        },
        "depth": 3,
        "hashes": {
            "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
        },
        "origin": "domain",
        "origin_server_ts": 1_000_000,
        "prev_events": [
            "$another_message",
        ],
        "room_id": "!x:domain",
        "sender": "@name:domain-sender",
        "state_key": "@name:domain-sender",
        "type": "m.room.member",
        "unsigned": {
            "age_ts": 1_000_000,
        }
    });
    let object = serde_json::from_value(message_event_json).unwrap();

    // Check for room v1.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V1).unwrap();
    assert_eq!(servers.len(), 2);
    assert!(servers.contains("domain-sender"));
    assert!(servers.contains("domain-event"));

    // Check for room v3.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V3).unwrap();
    assert_eq!(servers.len(), 1);
    assert!(servers.contains("domain-sender"));

    // Check for room v8.
    let servers =
        required_server_signatures_to_verify_event(&object, &SignaturesRules::V8).unwrap();
    assert_eq!(servers.len(), 2);
    assert!(servers.contains("domain-sender"));
    assert!(servers.contains("domain-authorize-user"));
}

#[test]
fn verify_canonical_json_bytes_success() {
    let json = serde_json::from_value(json!({
        "foo": "bar",
        "bat": "baz",
    }))
    .unwrap();
    let canonical_json = to_canonical_json_string_for_signing(&json).unwrap();

    let key_pair = generate_key_pair("1");
    let signature = key_pair.sign(canonical_json.as_bytes());

    verify_canonical_json_bytes(
        &signature.algorithm(),
        key_pair.public_key().as_slice(),
        signature.as_bytes(),
        canonical_json.as_bytes(),
    )
    .unwrap();
}

#[test]
fn verify_canonical_json_bytes_unsupported_algorithm() {
    let json = serde_json::from_value(json!({
        "foo": "bar",
        "bat": "baz",
    }))
    .unwrap();
    let canonical_json = to_canonical_json_string_for_signing(&json).unwrap();

    let key_pair = generate_key_pair("1");
    let signature = key_pair.sign(canonical_json.as_bytes());

    let err = verify_canonical_json_bytes(
        &"unknown".into(),
        key_pair.public_key().as_slice(),
        signature.as_bytes(),
        canonical_json.as_bytes(),
    )
    .unwrap_err();
    assert_matches!(err, VerificationError::UnsupportedAlgorithm);
}

#[test]
fn verify_canonical_json_bytes_wrong_key() {
    let json = serde_json::from_value(json!({
        "foo": "bar",
        "bat": "baz",
    }))
    .unwrap();
    let canonical_json = to_canonical_json_string_for_signing(&json).unwrap();

    let valid_key_pair = generate_key_pair("1");
    let signature = valid_key_pair.sign(canonical_json.as_bytes());

    let wrong_key_pair = generate_key_pair("2");

    let err = verify_canonical_json_bytes(
        &"ed25519".into(),
        wrong_key_pair.public_key().as_slice(),
        signature.as_bytes(),
        canonical_json.as_bytes(),
    )
    .unwrap_err();
    assert_matches!(
        err,
        VerificationError::Ed25519(Ed25519VerificationError::SignatureVerification(_))
    );
}

#[test]
fn canonical_json_complex() {
    let data = json!({
        "auth": {
            "success": true,
            "mxid": "@john.doe:example.com",
            "profile": {
                "display_name": "John Doe",
                "three_pids": [
                    {
                        "medium": "email",
                        "address": "john.doe@example.org"
                    },
                    {
                        "medium": "msisdn",
                        "address": "123456789"
                    }
                ]
            }
        }
    });

    let canonical = r#"{"auth":{"mxid":"@john.doe:example.com","profile":{"display_name":"John Doe","three_pids":[{"address":"john.doe@example.org","medium":"email"},{"address":"123456789","medium":"msisdn"}]},"success":true}}"#;

    assert_let!(CanonicalJsonValue::Object(object) = CanonicalJsonValue::try_from(data).unwrap());
    assert_eq!(to_canonical_json_string_for_signing(&object).unwrap(), canonical);
}

#[test]
fn verify_policy_server_signature_succeeds_with_signature_from_policy_server() {
    let key_pair_sender = generate_key_pair("1");
    let key_pair_policy_server = generate_key_pair("policy_server");
    let mut signed_event = serde_json::from_str(
        r#"{
            "auth_events": [],
            "content": {},
            "depth": 3,
            "hashes": {
                "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
            },
            "origin": "domain",
            "origin_server_ts": 1000000,
            "prev_events": [],
            "room_id": "!x:domain",
            "sender": "@name:domain-sender",
            "type": "X",
            "unsigned": {
                "age_ts": 1000000
            }
        }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();
    sign_json("domain-policy-server", &key_pair_policy_server, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let room_policy = RoomPolicyEventContent::new(
        owned_server_name!("domain-policy-server"),
        Base64::new(key_pair_policy_server.public_key().to_vec()),
    );

    let verification_result =
        verify_policy_server_signature(&room_policy, &signed_event, &RoomVersionRules::V6);
    assert_matches!(verification_result, Ok(()));
}

#[test]
fn verify_policy_server_signature_fails_with_invalid_signature_from_policy_server() {
    let key_pair_sender = generate_key_pair("1");
    let key_pair_policy_server = generate_key_pair("policy_server");
    let second_key_pair_policy_server = generate_key_pair("policy_server");
    let mut signed_event = serde_json::from_str(
        r#"{
            "auth_events": [],
            "content": {},
            "depth": 3,
            "hashes": {
                "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
            },
            "origin": "domain",
            "origin_server_ts": 1000000,
            "prev_events": [],
            "room_id": "!x:domain",
            "sender": "@name:domain-sender",
            "type": "X",
            "unsigned": {
                "age_ts": 1000000
            }
        }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();
    sign_json("domain-policy-server", &key_pair_policy_server, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let room_policy = RoomPolicyEventContent::new(
        owned_server_name!("domain-policy-server"),
        Base64::new(second_key_pair_policy_server.public_key().to_vec()),
    );

    let verification_result =
        verify_policy_server_signature(&room_policy, &signed_event, &RoomVersionRules::V6);
    assert_matches!(
        verification_result,
        Err(VerificationError::Ed25519(Ed25519VerificationError::SignatureVerification(_)))
    );
}

#[test]
fn verify_policy_server_signature_fails_with_missing_signature_from_policy_server() {
    let key_pair_sender = generate_key_pair("1");
    let key_pair_policy_server = generate_key_pair("policy_server");
    let mut signed_event = serde_json::from_str(
        r#"{
            "auth_events": [],
            "content": {},
            "depth": 3,
            "hashes": {
                "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
            },
            "origin": "domain",
            "origin_server_ts": 1000000,
            "prev_events": [],
            "room_id": "!x:domain",
            "sender": "@name:domain-sender",
            "type": "X",
            "unsigned": {
                "age_ts": 1000000
            }
        }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let room_policy = RoomPolicyEventContent::new(
        owned_server_name!("domain-policy-server"),
        Base64::new(key_pair_policy_server.public_key().to_vec()),
    );

    let verification_result =
        verify_policy_server_signature(&room_policy, &signed_event, &RoomVersionRules::V6);
    assert_let!(Err(VerificationError::NoSignaturesForEntity(domain)) = verification_result);
    assert_eq!(domain, "domain-policy-server");
}

#[test]
fn verify_policy_server_signature_succeeds_with_missing_signature_from_policy_server_on_room_policy_event()
 {
    let key_pair_sender = generate_key_pair("1");
    let key_pair_policy_server = generate_key_pair("policy_server");
    let mut signed_event = serde_json::from_str(
        r#"{
            "auth_events": [],
            "content": {},
            "depth": 3,
            "hashes": {
                "sha256": "5jM4wQpv6lnBo7CLIghJuHdW+s2CMBJPUOGOC89ncos"
            },
            "origin": "domain",
            "origin_server_ts": 1000000,
            "prev_events": [],
            "room_id": "!x:domain",
            "sender": "@name:domain-sender",
            "type": "m.room.policy",
            "state_key": "",
            "unsigned": {
                "age_ts": 1000000
            }
        }"#,
    )
    .unwrap();
    sign_json("domain-sender", &key_pair_sender, &mut signed_event).unwrap();

    let mut public_key_map = BTreeMap::new();
    add_key_to_map(&mut public_key_map, "domain-sender", &key_pair_sender);

    let room_policy = RoomPolicyEventContent::new(
        owned_server_name!("domain-policy-server"),
        Base64::new(key_pair_policy_server.public_key().to_vec()),
    );

    let verification_result =
        verify_policy_server_signature(&room_policy, &signed_event, &RoomVersionRules::V6);
    assert_matches!(verification_result, Ok(()));
}
