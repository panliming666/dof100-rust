//! Detached A111 fixed source paid-rumor receipt comparison.
//! Exact original #669 ordinary current port301 and one real source
//! outcome. No RNG call, choice, writer, permission, packet output,
//! source-state import or runtime declaration.
use super::*;
use crate::town_entry::EntryPacket;

/// Independently observed actual own pre/post documents and decoded
/// original packet groups. This pure comparator cannot establish live
/// authority, prior publication, ownership or actual RNG provenance.
#[cfg(test)]
pub(crate) struct ObservedRumor<'a> {
    pub(crate) initial: &'a JourneyDocument,
    pub(crate) paid: &'a JourneyDocument,
    pub(crate) initial_panel: &'a [u8],
    pub(crate) request: &'a [u8],
    pub(crate) response: &'a [EntryPacket],
    pub(crate) fresh_panel: &'a [u8],
}

fn put(out: &mut [u8], at: usize, value: i32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

type PaidRumorImage = (JourneyDocument, Vec<EntryPacket>, Vec<u8>);

pub(crate) fn first_paid_image(
    row: &CharacterRecord,
    prior: &JourneyDocument,
    now: i64,
    rumor: i64,
) -> Result<Option<PaidRumorImage>, StoreError> {
    let request: Vec<u8> = [2557i32, 8]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect();
    if row.id == 0
        || row.account_id.is_empty()
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        || !(1..=253_402_300_799).contains(&now)
        || prior.revision <= 0
        || prior.revision.checked_add(1).is_none()
    {
        return Ok(None);
    }
    let day = service_day(now)?;
    let market = day
        .checked_sub(service_day(0)?)
        .ok_or_else(invalid)?
        .rem_euclid(49);
    let Some(raw) = prior.document.as_ref() else {
        return Ok(None);
    };
    let Some(before_owner) = raw.get("Festivals").and_then(|v| v.get(&row.account_id)) else {
        return Ok(None);
    };
    if !exact_first_fleet_archive(row, before_owner, before_owner, now)
        || before_owner["Air2557"]["Day"] != day
    {
        return Ok(None);
    }
    let Some(sites) = Sites::from_fleet(&before_owner["Air2557"]) else {
        return Ok(None);
    };
    // Whole canonical source document, not merely an owned book projection.
    let mut initial = NativeJourneyCatalog::pinned()?.document(None)?;
    let catalog = NativeFestivalCatalog::pinned()?;
    let mut defaults = catalog.normalize_account(None)?;
    defaults["Air2557"] = exact_fleet(&defaults["Air2557"], day, &sites);
    defaults["Ship"] = exact_side(&defaults["Ship"], day);
    initial["Festivals"][row.account_id.as_str()] = defaults;
    if &initial != raw {
        return Ok(None);
    }
    if ![24, 25, 26, 27].contains(&rumor) {
        return Ok(None);
    }
    let owner = &mut initial["Festivals"][row.account_id.as_str()];
    owner["Air2557"]["Version"] = json!(2);
    owner["Air2557"]["Silver"] = json!(995);
    owner["Air2557"]["LastRumor"] = json!(rumor);
    owner["Ship"]["Revision"] = json!(2);
    owner["Ship"]["Total"] = json!({"37":1,"40":1});
    let mut panel = body(market, &sites);
    put(&mut panel, 0x2c, 995);
    for id in [37usize, 40] {
        put(&mut panel, 0x4d0 + (id - 1) * 15 + 4, 1);
    }
    let section = [&panel[..0x44], &panel[0x4d0..0x890]].concat();
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..9].copy_from_slice(&request);
    Ok(Some((
        JourneyDocument {
            revision: prior.revision.checked_add(1).ok_or_else(invalid)?,
            document: Some(initial),
        },
        vec![
            EntryPacket {
                class: 0,
                opcode: 2074,
                body: section,
                compressed: false,
            },
            EntryPacket {
                class: 1,
                opcode: 681,
                body: ack,
                compressed: false,
            },
        ],
        panel.to_vec(),
    )))
}

pub(crate) fn retained_paid_body(
    row: &CharacterRecord,
    paid: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some(revision) = paid.revision.checked_sub(1).filter(|r| *r > 0) else {
        return Ok(None);
    };
    let Some(raw) = paid.document.as_ref() else {
        return Ok(None);
    };
    let Some(member) = raw
        .get("Festivals")
        .and_then(|v| v.get(&row.account_id))
        .and_then(|v| v.get("Air2557"))
        .and_then(|v| v.get("LastRumor"))
        .and_then(Value::as_i64)
    else {
        return Ok(None);
    };
    let mut predecessor = raw.clone();
    let own = &mut predecessor["Festivals"][row.account_id.as_str()];
    if !own["Air2557"].is_object() || !own["Ship"].is_object() {
        return Ok(None);
    }
    let defaults = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    own["Air2557"]["Version"] = json!(1);
    own["Air2557"]["Silver"] = json!(1000);
    own["Air2557"]["LastRumor"] = defaults["Air2557"]["LastRumor"].clone();
    own["Ship"]["Revision"] = json!(1);
    own["Ship"]["Total"] = defaults["Ship"]["Total"].clone();
    let prior = JourneyDocument {
        revision,
        document: Some(predecessor),
    };
    let Some((expected, _, panel)) = first_paid_image(row, &prior, now, member)? else {
        return Ok(None);
    };
    Ok((expected == *paid).then_some(panel))
}
pub(crate) fn exact_paid_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
    whole: &Value,
) -> bool {
    if raw != normalized || row.account_id.is_empty() || !(1..=253_402_300_799).contains(&now) {
        return false;
    }
    let Ok(today) = service_day(now) else {
        return false;
    };
    if raw["Air2557"]["Day"] != today {
        return false;
    }
    let Some(member) = raw["Air2557"]["LastRumor"]
        .as_i64()
        .filter(|v| (24..=27).contains(v))
    else {
        return false;
    };
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    let Ok(catalog) = NativeFestivalCatalog::pinned() else {
        return false;
    };
    let Ok(mut canonical) = catalog.normalize_account(None) else {
        return false;
    };
    canonical["Air2557"] = exact_fleet(&canonical["Air2557"], today, &sites);
    canonical["Ship"] = exact_side(&canonical["Ship"], today);
    if !exact_first_fleet_archive(row, &canonical, &canonical, now) {
        return false;
    }
    canonical["Air2557"]["Version"] = json!(2);
    canonical["Air2557"]["Silver"] = json!(995);
    canonical["Air2557"]["LastRumor"] = json!(member);
    canonical["Ship"]["Revision"] = json!(2);
    canonical["Ship"]["Total"] = json!({"37":1,"40":1});
    if &canonical != raw {
        return false;
    }
    let Ok(catalog) = NativeJourneyCatalog::pinned() else {
        return false;
    };
    let Ok(mut expected) = catalog.document(None) else {
        return false;
    };
    expected["Festivals"][row.account_id.as_str()] = canonical;
    &expected == whole
}
#[cfg(test)]
fn matches_ordinary_paid_rumor(
    row: &CharacterRecord,
    now: i64,
    observed: ObservedRumor<'_>,
) -> Result<bool, StoreError> {
    let request: Vec<u8> = [2557i32, 8]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect();
    if observed.request != request
        || row.id == 0
        || row.account_id.is_empty()
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        || !(1..=253_402_300_799).contains(&now)
        || observed.initial.revision <= 0
        || observed.initial.revision.checked_add(1) != Some(observed.paid.revision)
    {
        return Ok(false);
    }
    let day = service_day(now)?;
    let market = day
        .checked_sub(service_day(0)?)
        .ok_or_else(invalid)?
        .rem_euclid(49);
    let Some(raw) = observed.initial.document.as_ref() else {
        return Ok(false);
    };
    let Some(before_owner) = raw.get("Festivals").and_then(|v| v.get(&row.account_id)) else {
        return Ok(false);
    };
    if !exact_first_fleet_archive(row, before_owner, before_owner, now)
        || before_owner["Air2557"]["Day"] != day
    {
        return Ok(false);
    }
    let Some(sites) = Sites::from_fleet(&before_owner["Air2557"]) else {
        return Ok(false);
    };
    // Whole canonical source document, not merely an owned book projection.
    let mut initial = NativeJourneyCatalog::pinned()?.document(None)?;
    let catalog = NativeFestivalCatalog::pinned()?;
    let mut defaults = catalog.normalize_account(None)?;
    defaults["Air2557"] = exact_fleet(&defaults["Air2557"], day, &sites);
    defaults["Ship"] = exact_side(&defaults["Ship"], day);
    initial["Festivals"][row.account_id.as_str()] = defaults;
    if &initial != raw || observed.initial_panel != body(market, &sites) {
        return Ok(false);
    }
    let Some(paid_raw) = observed.paid.document.as_ref() else {
        return Ok(false);
    };
    // Only inspect the actual single resulting source member; no random
    // function, choice, retry, injection or source value import.
    let Some(rumor) =
        paid_raw["Festivals"][row.account_id.as_str()]["Air2557"]["LastRumor"].as_i64()
    else {
        return Ok(false);
    };
    if ![24, 25, 26, 27].contains(&rumor) {
        return Ok(false);
    }
    let owner = &mut initial["Festivals"][row.account_id.as_str()];
    owner["Air2557"]["Version"] = json!(2);
    owner["Air2557"]["Silver"] = json!(995);
    owner["Air2557"]["LastRumor"] = json!(rumor);
    owner["Ship"]["Revision"] = json!(2);
    owner["Ship"]["Total"] = json!({"37":1,"40":1});
    if &initial != paid_raw {
        return Ok(false);
    }
    let mut panel = body(market, &sites);
    put(&mut panel, 0x2c, 995);
    for id in [37usize, 40] {
        put(&mut panel, 0x4d0 + (id - 1) * 15 + 4, 1);
    }
    if observed.fresh_panel != panel {
        return Ok(false);
    }
    let section = [&panel[..0x44], &panel[0x4d0..0x890]].concat();
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..9].copy_from_slice(&request);
    Ok(matches!(
        observed.response,
        [first, second] if first.class == 0 && first.opcode == 2074 && first.body == section
            && second.class == 1 && second.opcode == 681 && second.body == ack
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_source_once_paid_rumor_compares_only_observed_member() -> Result<(), StoreError> {
        // Pure synthetic comparator values only; never inserted into any
        // actual database or used to select an actual rumor outcome.
        let row = CharacterRecord {
            id: 1,
            account_id: "pure_rumor_fixture".into(),
            name: "fixture".into(),
            slot: 0,
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let now = 1_798_598_400;
        let day = service_day(now)?;
        let market = (day - service_day(0)?).rem_euclid(49);
        let sites = Sites {
            boxes: BOXES[..10].try_into().unwrap(),
            treasures: std::array::from_fn(|i| TREASURES[i][0]),
        };
        let mut initial = NativeJourneyCatalog::pinned()?.document(None)?;
        let mut book = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        book["Air2557"] = exact_fleet(&book["Air2557"], day, &sites);
        book["Ship"] = exact_side(&book["Ship"], day);
        initial["Festivals"][row.account_id.as_str()] = book;
        let before = JourneyDocument {
            revision: 1,
            document: Some(initial.clone()),
        };
        let first = body(market, &sites);
        let mut panel = first;
        put(&mut panel, 0x2c, 995);
        for id in [37usize, 40] {
            assert_eq!(
                i32::from_le_bytes(
                    panel[0x4d0 + (id - 1) * 15..0x4d0 + (id - 1) * 15 + 4]
                        .try_into()
                        .unwrap()
                ),
                id as i32
            );
            put(&mut panel, 0x4d0 + (id - 1) * 15 + 4, 1);
        }
        let request: Vec<u8> = [2557i32, 8]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect();
        let mut ack = vec![0; 45];
        ack[0] = 1;
        ack[1..9].copy_from_slice(&request);
        let packets = vec![
            EntryPacket {
                class: 0,
                opcode: 2074,
                body: [&panel[..0x44], &panel[0x4d0..0x890]].concat(),
                compressed: false,
            },
            EntryPacket {
                class: 1,
                opcode: 681,
                body: ack,
                compressed: false,
            },
        ];
        macro_rules! check {
            ($paid:expr, $owner:expr, $time:expr, $output:expr) => {
                matches_ordinary_paid_rumor(
                    $owner,
                    $time,
                    ObservedRumor {
                        initial: &before,
                        paid: $paid,
                        initial_panel: &first,
                        request: &request,
                        response: $output,
                        fresh_panel: &panel,
                    },
                )
            };
        }
        for synthetic_observed_member in [24, 25, 26, 27, 28] {
            let mut actual = initial.clone();
            let own = &mut actual["Festivals"][row.account_id.as_str()];
            own["Air2557"]["Version"] = json!(2);
            own["Air2557"]["Silver"] = json!(995);
            own["Air2557"]["LastRumor"] = json!(synthetic_observed_member);
            own["Ship"]["Revision"] = json!(2);
            own["Ship"]["Total"] = json!({"37":1,"40":1});
            let paid = JourneyDocument {
                revision: 2,
                document: Some(actual),
            };
            let planned = first_paid_image(&row, &before, now, synthetic_observed_member)?;
            if synthetic_observed_member == 28 {
                assert!(planned.is_none());
            } else {
                let (expected, actual_packets, expected_panel) = planned.ok_or_else(invalid)?;
                assert!(expected == paid);
                assert!(
                    actual_packets.len() == packets.len()
                        && actual_packets
                            .iter()
                            .zip(&packets)
                            .all(|(a, b)| a.class == b.class
                                && a.opcode == b.opcode
                                && a.body == b.body
                                && a.compressed == b.compressed)
                );
                assert_eq!(expected_panel, panel);
                assert_eq!(retained_paid_body(&row, &paid, now)?, Some(panel.to_vec()));
            }
            assert_eq!(
                check!(&paid, &row, now, &packets)?,
                synthetic_observed_member != 28
            );
            if synthetic_observed_member == 24 {
                // Local planner diagnostic only: no account, SQL, or runtime
                // admission is established by these source-shaped vectors.
                let initial_raw = before.document.as_ref().ok_or_else(invalid)?;
                let paid_raw = paid.document.as_ref().ok_or_else(invalid)?;
                assert!(
                    crate::mailbox::prepare_mail(Some(initial_raw), &row, now).is_ok(),
                    "baseline first fleet archive must pass the existing planner"
                );
                assert!(
                    crate::mailbox::prepare_mail(Some(paid_raw), &row, now).is_ok(),
                    "A111 exact source-shaped paid archive must pass the scoped support comparison"
                );
                let mut wrong = paid.clone();
                wrong.revision += 1;
                assert!(!check!(&wrong, &row, now, &packets)?);
                assert!(!check!(&paid, &row, now + 86400, &packets)?);
                let mut foreign = row.clone();
                foreign.account_id = "other".into();
                assert!(!check!(&paid, &foreign, now, &packets)?);
                assert!(!check!(&paid, &row, now, &packets[..1])?);
            }
        }
        Ok(())
    }
}
