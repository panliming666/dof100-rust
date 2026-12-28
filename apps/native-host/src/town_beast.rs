//! Native-only visual set recognition and volatile action semantics.
//! Eligibility is derived from current worn items, never from a requested type.
use crate::{
    avatar_inventory,
    skill_switch_projection::SkillSwitchCatalog,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};

// Pinned native source has 28 ordinary visual sets, each with eight ordered slots.
// Optional modifications and unknown items are intentionally unsupported.
const SETS: [[i64; 8]; 28] = [
    [
        401550200, 401560131, 401570102, 401500166, 401510139, 401540136, 401520115, 401530109,
    ],
    [
        412550191, 412560117, 412570083, 412500150, 412510124, 412540125, 412520109, 412530101,
    ],
    [
        403550175, 403560108, 403570084, 403500144, 403510120, 403540116, 403520095, 403530089,
    ],
    [
        402550183, 402560111, 402570076, 402500148, 402510120, 402540120, 402520102, 402530093,
    ],
    [
        404550176, 404560106, 404570082, 404500143, 404510118, 404540115, 404520094, 404530088,
    ],
    [
        405550179, 405560107, 405570076, 405500143, 405510116, 405540115, 405520097, 405530088,
    ],
    [
        407550190, 407560122, 407570097, 407500158, 407510134, 407540130, 407520109, 407530103,
    ],
    [
        406550189, 406560116, 406570081, 406500153, 406510123, 406540124, 406520106, 406530096,
    ],
    [
        408550171, 408560102, 408570082, 408500144, 408510114, 408540111, 408520090, 408530084,
    ],
    [
        415550243, 415560190, 415570170, 415500208, 415510189, 415540190, 415520177, 415530186,
    ],
    [
        409550180, 409560110, 409570076, 409500148, 409510118, 409540081, 409520099, 409530090,
    ],
    [
        413550314, 413560250, 413570225, 413500280, 413510255, 413540255, 413520234, 413530235,
    ],
    [
        414550264, 414560215, 414570202, 414500236, 414510221, 414540218, 414520196, 414530205,
    ],
    [
        416550202, 416560155, 416570146, 416500171, 416510159, 416540157, 416520144, 416530154,
    ],
    [
        401550235, 401560163, 401570127, 401500203, 401510172, 401540172, 401520151, 401530138,
    ],
    [
        412550223, 412560147, 412570106, 412500183, 412510155, 412540159, 412520143, 412530128,
    ],
    [
        403550206, 403560137, 403570106, 403500176, 403510150, 403540149, 403520128, 403530115,
    ],
    [
        402550213, 402560139, 402570097, 402500179, 402510149, 402540152, 402520134, 402530118,
    ],
    [
        404550206, 404560134, 404570103, 404500174, 404510147, 404540147, 404520126, 404530113,
    ],
    [
        405550209, 405560135, 405570097, 405500174, 405510145, 405540147, 405520129, 405530113,
    ],
    [
        407550220, 407560150, 407570118, 407500189, 407510163, 407540162, 407520141, 407530128,
    ],
    [
        406550223, 406560148, 406570106, 406500188, 406510156, 406540160, 406520142, 406530125,
    ],
    [
        408550201, 408560130, 408570103, 408500175, 408510143, 408540143, 408520122, 408530109,
    ],
    [
        415550275, 415560220, 415570193, 415500241, 415510220, 415540224, 415520211, 415530213,
    ],
    [
        409550210, 409560138, 409570097, 409500179, 409510147, 409540113, 409520131, 409530115,
    ],
    [
        413550346, 413560280, 413570248, 413500313, 413510286, 413540289, 413520268, 413530262,
    ],
    [
        414550296, 414560245, 414570225, 414500269, 414510252, 414540252, 414520230, 414530232,
    ],
    [
        416550234, 416560185, 416570169, 416500204, 416510190, 416540191, 416520178, 416530181,
    ],
];
const DELAY_MS: i64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Active {
    owner: u16,
    kind: u8,
    action: u8,
    next_action: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Transition {
    Rejected,
    Missing { changed: bool },
    Unchanged,
    Changed,
}

/// The valid native set must be present in both archive views, unexpired and
/// accepted by the existing source-derived job, part and option rules.
pub(crate) fn worn(row: &CharacterRecord, now: i64) -> Result<Option<u8>, StoreError> {
    let state = row.state()?;
    let avatars = avatar_inventory::read_worn(&state);
    let Some(equipment) = state.get("equipment").and_then(serde_json::Value::as_array) else {
        return Ok(None);
    };
    let rules = SkillSwitchCatalog::pinned()?;
    let mut slots = [None; 8];
    for avatar in avatars {
        let Ok(slot) = usize::try_from(avatar.slot) else {
            continue;
        };
        if slot >= slots.len() {
            continue;
        }
        let Some(kind) = SETS.iter().position(|set| set[slot] == avatar.item) else {
            return Ok(None);
        };
        if slots[slot].is_some()
            || !rules.avatar_allowed(row, avatar.item, slot as u8, avatar.ability)
            || avatar_inventory::expiry(avatar.period, avatar.started, now)?.0 == u32::MAX
        {
            return Ok(None);
        }
        let mut actual = equipment.iter().filter_map(|raw| {
            let cells = raw.as_array().filter(|cells| cells.len() == 2)?;
            (cells[0].as_u64() == Some(slot as u64)).then(|| cells[1].as_i64())
        });
        if actual.next() != Some(Some(avatar.item)) || actual.next().is_some() {
            return Ok(None);
        }
        slots[slot] = Some(kind);
    }
    let Some(kind) = slots[0] else {
        return Ok(None);
    };
    Ok(slots
        .iter()
        .all(|part| *part == Some(kind))
        .then_some(kind as u8))
}

/// Normal active-owner Town action only; never changes archived equipment,
/// items, privileges, or an unrelated character.
pub(crate) fn apply(
    active: &mut Option<Active>,
    row: &CharacterRecord,
    eligible: bool,
    action: u8,
    now: i64,
    monotonic: i64,
) -> Result<Transition, StoreError> {
    if !eligible || !(1..=3).contains(&action) || monotonic < 0 {
        return Ok(Transition::Rejected);
    }
    let Some(kind) = worn(row, now)? else {
        return Ok(Transition::Missing {
            changed: active.take().is_some(),
        });
    };
    if let Some(live) = active.filter(|live| live.owner == row.id && live.kind == kind) {
        if live.action == action {
            return Ok(Transition::Unchanged);
        }
        if monotonic < live.next_action {
            return Ok(Transition::Rejected);
        }
    }
    *active = Some(Active {
        owner: row.id,
        kind,
        action,
        next_action: monotonic
            .checked_add(DELAY_MS)
            .ok_or(StoreError::InvalidRecord)?,
    });
    Ok(Transition::Changed)
}

pub(crate) fn discard_changed(
    active: &mut Option<Active>,
    row: &CharacterRecord,
    now: i64,
) -> Result<(), StoreError> {
    if let Some(live) = *active {
        if live.owner != row.id || worn(row, now)? != Some(live.kind) {
            *active = None;
        }
    }
    Ok(())
}

/// Projection never grants an appearance when the current set is incomplete.
/// A non-town view always returns the static worn appearance.
pub(crate) fn appearance(
    row: &CharacterRecord,
    active: Option<Active>,
    town: bool,
    now: i64,
) -> Result<(u8, u8), StoreError> {
    let Some(kind) = worn(row, now)? else {
        return Ok((0, u8::MAX));
    };
    if let Some(live) = active.filter(|live| town && live.owner == row.id && live.kind == kind) {
        return Ok((live.action, kind));
    }
    Ok((1, kind))
}

// Normal self-view refresh from the authoritative current snapshot. This is
// read-only, so an action does not alter ownership or archive revision.
pub(crate) fn actor_views(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    appearance: (u8, u8),
    now: i64,
    guild: (u32, u32),
    detail: bool,
) -> Result<(Vec<u8>, Option<Vec<u8>>), StoreError> {
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let facts = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: guild.0,
        guild_group: guild.1,
    };
    let mut summary = crate::entry_actor::scene_actor(row, &facts, now)?;
    summary[136] = appearance.0;
    summary[137] = appearance.1;
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    craft.project_packet(0, 2, &mut summary)?;
    let details = if detail {
        let mut details = crate::entry_actor::detailed_actor(row, &facts, true, now)?;
        craft.project_packet(0, 2, &mut details)?;
        Some(details)
    } else {
        None
    };
    Ok((summary, details))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(kind: usize) -> CharacterRecord {
        let items = SETS[kind];
        let mut row = CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 100,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({
                "equipment": items.iter().enumerate().map(|(slot, item)| json!([slot,item])).collect::<Vec<_>>(),
                "worn_avatars": items.iter().enumerate().map(|(slot,item)| json!([slot,item,3,0,0])).collect::<Vec<_>>(),
            }).to_string(),
        };
        let catalog = SkillSwitchCatalog::pinned().unwrap();
        row.job = (0..16)
            .find(|job| {
                let candidate = CharacterRecord {
                    job: *job,
                    ..row.clone()
                };
                items
                    .iter()
                    .enumerate()
                    .all(|(slot, item)| catalog.avatar_allowed(&candidate, *item, slot as u8, 0))
            })
            .unwrap();
        row
    }

    fn edit(row: &CharacterRecord, f: impl FnOnce(&mut serde_json::Value)) -> CharacterRecord {
        let mut data = row.state().unwrap();
        f(&mut data);
        CharacterRecord {
            state_json: data.to_string(),
            ..row.clone()
        }
    }

    #[test]
    fn all_native_sets_use_actual_worn_part_and_equipment_authority() {
        for kind in 0..SETS.len() {
            let row = row(kind);
            assert_eq!(worn(&row, 1).unwrap(), Some(kind as u8));
            assert_eq!(appearance(&row, None, true, 1).unwrap(), (1, kind as u8));
        }
        let original = row(0);
        let facts = crate::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "Synthetic",
            adventure_level: 1,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let summary = crate::entry_actor::scene_actor(&original, &facts, 1).unwrap();
        assert_eq!(summary[136..138], [1, 0]);
        let dungeon = crate::entry_actor::dungeon_scene_actor(&original, &facts, 1).unwrap();
        assert_eq!(dungeon[136..138], [1, 0]);
    }

    #[test]
    fn incomplete_expired_mixed_wrong_slot_or_unowned_views_are_rejected() {
        let original = row(0);
        for invalid in [
            edit(&original, |s| {
                s["worn_avatars"].as_array_mut().unwrap().pop();
            }),
            edit(&original, |s| {
                s["worn_avatars"][0][1] = json!(SETS[1][0]);
            }),
            edit(&original, |s| {
                s["worn_avatars"][0][0] = json!(1);
            }),
            edit(&original, |s| {
                s["worn_avatars"][0][2] = json!(1);
            }),
            edit(&original, |s| {
                s["equipment"].as_array_mut().unwrap().pop();
            }),
            edit(&original, |s| {
                s["equipment"][0][1] = json!(SETS[1][0]);
            }),
            edit(&original, |s| {
                let duplicate = s["equipment"][0].clone();
                s["equipment"].as_array_mut().unwrap().push(duplicate);
            }),
            CharacterRecord {
                job: 16,
                ..original.clone()
            },
        ] {
            assert_eq!(worn(&invalid, 604800).unwrap(), None);
            assert_eq!(appearance(&invalid, None, true, 604800).unwrap(), (0, 255));
        }
    }

    #[test]
    fn action_is_volatile_idempotent_and_cooldown_is_not_extended_on_repeat() {
        let row = row(0);
        let original = row.clone();
        let mut active = None;
        assert_eq!(
            apply(&mut active, &row, false, 2, 1, 100).unwrap(),
            Transition::Rejected
        );
        assert_eq!(
            apply(&mut active, &row, true, 4, 1, 100).unwrap(),
            Transition::Rejected
        );
        assert_eq!(active, None);
        assert_eq!(
            apply(&mut active, &row, true, 2, 1, 100).unwrap(),
            Transition::Changed
        );
        assert_eq!(appearance(&row, active, true, 1).unwrap(), (2, 0));
        assert_eq!(appearance(&row, active, false, 1).unwrap(), (1, 0));
        let first = active;
        assert_eq!(
            apply(&mut active, &row, true, 2, 1, 1099).unwrap(),
            Transition::Unchanged
        );
        assert_eq!(
            apply(&mut active, &row, true, 3, 1, 1099).unwrap(),
            Transition::Rejected
        );
        assert_eq!(active, first);
        assert_eq!(
            apply(&mut active, &row, true, 3, 1, 1100).unwrap(),
            Transition::Changed
        );
        assert_eq!(appearance(&row, active, true, 1).unwrap(), (3, 0));
        assert_eq!(row, original);
    }

    #[test]
    fn unequip_and_role_switch_discard_previous_visual_action() {
        let row = row(0);
        let mut active = None;
        assert_eq!(
            apply(&mut active, &row, true, 2, 1, 100).unwrap(),
            Transition::Changed
        );
        let incomplete = edit(&row, |s| {
            s["worn_avatars"].as_array_mut().unwrap().pop();
        });
        assert_eq!(
            apply(&mut active, &incomplete, true, 3, 1, 101).unwrap(),
            Transition::Missing { changed: true }
        );
        assert_eq!(active, None);
        assert_eq!(
            apply(&mut active, &row, true, 3, 1, 102).unwrap(),
            Transition::Changed
        );
        let other = CharacterRecord {
            id: 2,
            ..row.clone()
        };
        assert_eq!(appearance(&other, active, true, 1).unwrap(), (1, 0));
        discard_changed(&mut active, &other, 1).unwrap();
        assert_eq!(active, None);
        assert_eq!(appearance(&row, active, true, 1).unwrap(), (1, 0));
    }
}
