//! F219 isolated source default N2055 read-only projection. Caller must
//! independently prove the current ordinary owner and source visibility at
//! a genuine completed C4. No event, room, allocation or award authority.
use serde_json::Value;

const FESTIVAL_FIELDS: [&str; 20] = [
    "Leaves",
    "Opal",
    "Emerald",
    "Topaz",
    "Sapphire",
    "Ruby",
    "Amethyst",
    "Diamond",
    "DanjinCoin",
    "PixelPieces",
    "AnniversarySeals",
    "ChaosSeals",
    "PandaCoin",
    "BambooCoin",
    "JarFragment",
    "SanctuaryMark",
    "DestinyOwned",
    "WorldTreeFruit",
    "NeoEssence",
    "NeoFragments",
];

/// Source ReadFestival(state, owner) creates an in-memory default only for
/// an absent/null owner. An explicit own Destiny:null, malformed object or
/// any persisted book is outside this verified default-only scope.
fn own_book_absent(document: Option<&Value>, owner: &str) -> Option<()> {
    let Some(document) = document else {
        return Some(());
    };
    let object = document.as_object()?;
    let Some(festivals) = object.get("Festivals") else {
        return Some(());
    };
    let own = festivals.as_object()?.get(owner);
    match own {
        None | Some(Value::Null) => Some(()),
        Some(value) => (!value.as_object()?.contains_key("Destiny")).then_some(()),
    }
}

fn own_default_festival(globals: &Value, owner: &str, now: i64) -> Option<()> {
    let account = match globals.as_object()?.get("AdventureAccounts") {
        None => None,
        Some(data) => data.as_object()?.get(owner).filter(|v| !v.is_null()),
    };
    // Existing source-compatible default/period parser; never save its
    // normalized account. Only the selected owner's Festival is inspected.
    let normalized = crate::adventure_account::normalized_account(account, now).ok()?;
    let festival = normalized["Materials"]["Festival"].as_object()?;
    (festival.len() == FESTIVAL_FIELDS.len()
        && FESTIVAL_FIELDS
            .iter()
            .all(|key| festival.get(*key).and_then(Value::as_i64) == Some(0)))
    .then_some(())
}

pub(crate) fn default_body(
    display_only: bool,
    selected_owner: &str,
    level: u8,
    globals: &Value,
    auction_document: Option<&Value>,
    now: i64,
) -> Option<[u8; 178]> {
    if !display_only || selected_owner.is_empty() || level < 100 || now <= 0 {
        return None;
    }
    own_book_absent(auction_document, selected_owner)?;
    own_default_festival(globals, selected_owner, now)?;
    let mut status = [0u8; 178];
    for id in 0..7usize {
        let trait_id = (id as i32 + 1).to_le_bytes();
        for offset in [0x11 + 8 * id, 0x4d + 8 * id] {
            status[offset..offset + 4].copy_from_slice(&trait_id);
        }
    }
    // Source StoryViewed >= Chapters for the empty original default.
    status[151] = 1;
    Some(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const NOW: i64 = 1_798_632_000;
    fn body(globals: &Value, document: Option<&Value>) -> Option<[u8; 178]> {
        default_body(true, "fixture_owner", 100, globals, document, NOW)
    }
    #[test]
    fn exact_original_default_profile_and_owner_only() {
        let mut expected = [0u8; 178];
        for i in 0..7 {
            expected[0x11 + 8 * i] = (i + 1) as u8;
            expected[0x4d + 8 * i] = (i + 1) as u8;
        }
        expected[151] = 1;
        let globals =
            json!({"AdventureAccounts":{"other":{"Materials":{"Festival":{"DestinyOwned":123}}}}});
        for doc in [
            json!({}),
            json!({"Festivals":{}}),
            json!({"Festivals":{"fixture_owner":null,"other":{"Destiny":{"Angel":99}}}}),
            json!({"Festivals":{"fixture_owner":{"OtherKnownSourceField":0},"other":{"Destiny":{"Angel":99}}}}),
        ] {
            let unchanged = doc.clone();
            assert_eq!(body(&globals, Some(&doc)), Some(expected));
            assert_eq!(doc, unchanged);
        }
        assert_eq!(body(&globals, None), Some(expected));
        // The caller's dedicated validated display-only flag is false when
        // closed/rejected. This helper never produces a permission/entry.
        assert_eq!(
            default_body(false, "fixture_owner", 100, &globals, None, NOW),
            None
        );
        assert_eq!(
            default_body(true, "fixture_owner", 1, &globals, None, NOW),
            None
        );
        assert_eq!(default_body(true, "", 100, &globals, None, NOW), None);
    }
    #[test]
    fn dedicated_validated_config_never_adds_general_visibility() {
        use crate::journey_schedule::JourneySchedule;
        let closed = JourneySchedule::default();
        let make = |master, enabled, dust, other| {
            JourneySchedule::from_shared_json(
                &json!({"Revision":1,"MasterEnabled":master,"Events":[
                    {"Id":4171,"Name":"Destiny","Enabled":enabled},
                    {"Id":2403,"Name":"Dust","Enabled":dust},
                    {"Id":320,"Name":"Assault","Enabled":other}
                ]})
                .to_string(),
            )
            .unwrap()
        };
        let visible = make(true, true, false, false);
        assert!(
            visible.destiny_default_read_only
                && !visible.enabled
                && !visible.golden_dust_read_only
                && !visible.assault_gift_read_only
        );
        assert_eq!(visible.visibility().unwrap(), closed.visibility().unwrap());
        for schedule in [
            make(false,true,false,false),make(true,false,false,false),
            make(true,true,true,false), make(true,true,false,true),
            JourneySchedule::from_shared_json(r#"{"Revision":1,"MasterEnabled":true,"Events":[{"Id":4171,"Name":"Destiny","Enabled":true}]}"#).unwrap(),
        ] {
            assert!(!schedule.destiny_default_read_only);
        }
        assert!(JourneySchedule::from_shared_json("not json").is_err());
    }

    #[test]
    fn persisted_or_malformed_source_book_and_materials_are_not_defaults() {
        for doc in [
            json!([]),
            json!({"Festivals":null}),
            json!({"Festivals":[]}),
            json!({"Festivals":{"fixture_owner":false}}),
            json!({"Festivals":{"fixture_owner":{"Destiny":null}}}),
            json!({"Festivals":{"fixture_owner":{"Destiny":{}}}}),
            json!({"Festivals":{"fixture_owner":{"Destiny":{"Angel":1}}}}),
        ] {
            assert_eq!(body(&json!({}), Some(&doc)), None);
        }
        for globals in [
            json!([]),
            json!({"AdventureAccounts":null}),
            json!({"AdventureAccounts":[]}),
            json!({"AdventureAccounts":{"fixture_owner":{"Materials":null}}}),
            json!({"AdventureAccounts":{"fixture_owner":{"Materials":{"Festival":null}}}}),
            json!({"AdventureAccounts":{"fixture_owner":{"Materials":{"Festival":{"DestinyOwned":1}}}}}),
            json!({"AdventureAccounts":{"fixture_owner":{"Materials":{"Festival":{"DestinyOwned":"0"}}}}}),
            json!({"AdventureAccounts":{"fixture_owner":{"Materials":{"Festival":{"Unknown":0}}}}}),
        ] {
            assert_eq!(body(&globals, None), None);
        }
    }
}
