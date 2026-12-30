//! Source-derived synthetic tests. No actual shortcuts, host admission or SQL.
#[path = "../src/shortcut_quality_preferences.rs"]
mod shortcut_quality_preferences;
use shortcut_quality_preferences::{Edit, Plan, PreferenceKind as Kind, plan};

fn read(kind: Kind, data: Option<&[u8]>, legacy: bool) -> Plan {
    let version = match kind {
        Kind::Sale => 2,
        Kind::Disjoint => 3,
    };
    plan(kind, 81, 81, Some(version), data, legacy, Edit::Read)
}

fn save(kind: Kind, data: Option<&[u8]>, mask: i32, previous: Option<i32>) -> Plan {
    let version = match kind {
        Kind::Sale => 2,
        Kind::Disjoint => 3,
    };
    plan(
        kind,
        81,
        81,
        Some(version),
        data,
        false,
        Edit::Save { mask, previous },
    )
}

#[test]
fn defaults_and_document_keys_are_independent() {
    assert_eq!(
        Kind::Sale.document_key(),
        "gear-preferences-shortcut-sale.json"
    );
    assert_eq!(
        Kind::Disjoint.document_key(),
        "gear-preferences-shortcut-disjoint.json"
    );
    assert_eq!(
        read(Kind::Sale, None, false),
        Plan::Settings {
            role: 81,
            mask: 3,
            defaults: false
        }
    );
    assert_eq!(
        read(Kind::Disjoint, Some(br#"{"82":7}"#), false),
        Plan::Settings {
            role: 81,
            mask: 15,
            defaults: true
        }
    );
    assert_eq!(
        read(Kind::Disjoint, Some(br#"{"81":0}"#), false),
        Plan::Settings {
            role: 81,
            mask: 0,
            defaults: false
        }
    );
}

#[test]
fn legacy_file_requires_explicit_import_only_when_document_absent() {
    for kind in [Kind::Sale, Kind::Disjoint] {
        assert_eq!(read(kind, None, true), Plan::Preferences);
        assert_eq!(
            read(kind, Some(br#"{"81":7}"#), true),
            Plan::Settings {
                role: 81,
                mask: 7,
                defaults: false
            }
        );
    }
}

#[test]
fn role_mismatch_and_wrong_per_kind_version_produce_no_write_plan() {
    for (role, requested, version, expected) in [
        (81, 82, Some(2), Plan::Character),
        (0, 0, Some(2), Plan::Character),
        (81, 81, Some(3), Plan::Version),
        (81, 81, None, Plan::Version),
    ] {
        assert_eq!(
            plan(
                Kind::Sale,
                role,
                requested,
                version,
                None,
                false,
                Edit::Save {
                    mask: 7,
                    previous: Some(3)
                }
            ),
            expected
        );
    }
}

#[test]
fn mask_and_previous_must_match_including_disjoint_draft() {
    assert_eq!(save(Kind::Disjoint, None, 15, Some(15)), Plan::Stale);
    assert_eq!(
        save(Kind::Disjoint, None, 0, Some(-1)),
        Plan::Write {
            role: 81,
            mask: 0,
            document: br#"{"81":0}"#.to_vec()
        }
    );
    assert_eq!(save(Kind::Sale, None, 0, Some(-1)), Plan::Stale);
    assert_eq!(
        save(Kind::Sale, None, 255, Some(3)),
        Plan::Write {
            role: 81,
            mask: 255,
            document: br#"{"81":255}"#.to_vec()
        }
    );
    assert_eq!(save(Kind::Sale, None, 256, Some(3)), Plan::Invalid);
    assert_eq!(save(Kind::Sale, None, -1, Some(3)), Plan::Invalid);
    assert_eq!(save(Kind::Sale, None, 7, None), Plan::Invalid);
}

#[test]
fn save_retains_other_roles_order_and_roundtrip_saved_zero() {
    let previous = br#"{"82":5,"81":6,"83":12}"#;
    let result = save(Kind::Sale, Some(previous), 0, Some(6));
    let Plan::Write {
        role,
        mask,
        document,
    } = result
    else {
        panic!("write expected")
    };
    assert_eq!((role, mask), (81, 0));
    assert_eq!(document, br#"{"82":5,"81":0,"83":12}"#);
    assert_eq!(
        read(Kind::Sale, Some(&document), false),
        Plan::Settings {
            role: 81,
            mask: 0,
            defaults: false
        }
    );
    assert_eq!(save(Kind::Sale, Some(&document), 0, Some(6)), Plan::Stale);
    assert_eq!(
        save(Kind::Sale, Some(&document), 0, Some(0)),
        Plan::Write {
            role: 81,
            mask: 0,
            document
        }
    );
}

#[test]
fn invalid_native_document_is_not_defaulted_or_replaced() {
    for data in [
        &b"null"[..],
        b"{} trailing",
        b"[]",
        b"{",
        br#"{"0":3}"#,
        br#"{"-1":3}"#,
        br#"{"2147483648":3}"#,
        br#"{"81":256}"#,
        br#"{"81":-1}"#,
        br#"{"81":1.0}"#,
        br#"{"81":"3"}"#,
        br#"{"81":null}"#,
        br#"{"bad":3}"#,
        br#"{"81":3,"82":false}"#,
        br#"{"81":false,"81":3}"#,
    ] {
        assert_eq!(read(Kind::Sale, Some(data), false), Plan::Preferences);
        assert_eq!(save(Kind::Sale, Some(data), 1, Some(3)), Plan::Preferences);
    }
}

#[test]
fn debug_never_exposes_sibling_role_document() {
    let plan = Plan::Write {
        role: 81,
        mask: 7,
        document: br#"{"81":7,"777777":211}"#.to_vec(),
    };
    assert_eq!(
        format!("{plan:?}"),
        "Write { role: 81, mask: 7, document: \"[redacted]\" }"
    );
    assert!(!format!("{plan:#?}").contains("777777"));
}
