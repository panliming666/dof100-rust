//! Original ordinary career-display response, isolated existing source fixture.
//! Never starts a host, sends a request, or persists an account.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    mailbox::TownMailbox,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::ordinary_entry_packets,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OwnerMetadata {
    id: String,
    created: i64,
}

fn actual_owned_row(physical: &Value, selected: &CharacterRecord) -> CharacterRecord {
    let rows = physical["Characters"].as_array().expect("source rows");
    let mut matches = rows
        .iter()
        .map(|raw| {
            serde_json::from_str::<CharacterRecord>(raw.as_str().expect("source row"))
                .expect("source character")
        })
        .filter(|row| row.id == selected.id && row.account_id == selected.account_id);
    let row = matches.next().expect("actual current owner row");
    assert!(matches.next().is_none());
    row
}

#[test]
#[ignore = "requires the actual same-run isolated C# career777 source fixture"]
fn original_ordinary_legacy_entry_career_display_response() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CAREER777_JSON").expect("private source fixture"))
            .expect("read isolated source fixture"),
    )
    .expect("source fixture");
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert!(source["RustCommit"] == std::env::var("RUST_COMMIT").expect("revision"));
    assert_eq!(source["Complete"], true);
    let entries = source["Entries"].as_array().expect("actual source entries");
    let entry = entries
        .iter()
        .find(|entry| entry["Label"] == "fresh-entry")
        .expect("actual fresh source entry after ordinary changes");
    assert_eq!(entry["SourceWarm"], true);
    let selected: CharacterRecord =
        serde_json::from_value(entry["Selected"].clone()).expect("source selected character");
    assert!(source["Owner"].as_str() == Some(selected.account_id.as_str()));
    let cases = source["Cases"]
        .as_array()
        .expect("actual source operations");
    let first = cases
        .iter()
        .find(|case| case["Label"] == "first-free")
        .expect("actual free change");
    let second = cases
        .iter()
        .find(|case| case["Label"] == "second-paid")
        .expect("actual paid change");
    let repeat = cases
        .iter()
        .find(|case| case["Label"] == "fresh-price-and-branch")
        .expect("actual fresh reselect");
    assert_eq!(first["Success"], true);
    assert_eq!(second["Success"], true);
    assert_eq!(repeat["Success"], false);
    assert!(repeat["Before"] == repeat["After"]);
    let count = |row: &CharacterRecord| {
        row.state().expect("actual state")["low_level_career_changes"]
            .as_i64()
            .unwrap_or(0)
    };
    let free_before = actual_owned_row(&first["Before"], &selected);
    let free_after = actual_owned_row(&first["After"], &selected);
    let paid_after = actual_owned_row(&second["After"], &selected);
    let physical = &repeat["Before"];
    let current = actual_owned_row(physical, &selected);
    assert_eq!(count(&free_after), count(&free_before) + 1);
    assert_eq!(count(&paid_after), count(&free_after) + 1);
    assert_eq!(count(&current), count(&paid_after));
    assert!(count(&current) > 0);
    assert!(current == selected);

    // Only the two non-secret account metadata fields used by ordinary entry
    // views are deserialized. All source snapshots remain private.
    let mut owners = physical["Accounts"]
        .as_array()
        .expect("source account metadata")
        .iter()
        .map(|raw| {
            serde_json::from_str::<OwnerMetadata>(raw.as_str().expect("metadata"))
                .expect("account metadata")
        })
        .filter(|owner| owner.id == selected.account_id);
    let owner = owners.next().expect("source owner");
    assert!(owners.next().is_none());
    let owned_rows = physical["Characters"]
        .as_array()
        .expect("source owned rows")
        .iter()
        .map(|raw| {
            serde_json::from_str::<CharacterRecord>(raw.as_str().expect("row")).expect("character")
        })
        .filter(|row| row.account_id == owner.id)
        .collect();
    let snapshot = NativeAccountSnapshot {
        revision: physical["Revision"].as_i64().expect("source revision"),
        globals: serde_json::from_str(physical["Globals"].as_str().expect("source globals"))
            .expect("source world"),
        account: AccountRecord {
            id: owner.id,
            created: owner.created,
            password_hash: None,
            other: Default::default(),
        },
        characters: owned_rows,
    };
    let before = snapshot.clone();
    let now = entry["Now"].as_i64().expect("source observation time") / 1000;
    let packets = ordinary_entry_packets(
        &snapshot,
        &current,
        now,
        true,
        true,
        &TownMailbox::default(),
    )
    .expect("existing ordinary direct read builder");
    let mut displays = packets
        .iter()
        .filter(|packet| packet.class == 0 && packet.opcode == 1141);
    let display = displays.next().expect("ordinary career display");
    assert!(displays.next().is_none());
    assert!(!display.compressed);

    // Only the original response body is compared. No protocol bytes or
    // source snapshots are printed or uploaded.
    let original = STANDARD
        .decode(
            entry["Price"]
                .as_str()
                .expect("original source observation"),
        )
        .expect("source response");
    assert!(original.len() == 22 && original[0] == 0 && original[15] == 0);
    assert_eq!(u16::from_le_bytes([original[1], original[2]]), 1141);
    assert!(display.body == original[16..]);
    assert!(
        snapshot.revision == before.revision
            && snapshot.globals == before.globals
            && snapshot.characters == before.characters
            && snapshot.account.id == before.account.id
            && snapshot.account.created == before.account.created
            && snapshot.account.other == before.account.other
    );
    println!(
        "NATIVE_ORDINARY_LEGACY_CAREER_DISPLAY_SOURCE_PASS free=1 paid=1 actual-reselect=1 nonzero=true read-only=true"
    );
}
