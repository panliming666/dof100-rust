//! Native C160 jar boosters for the K campaign. Only explicitly audited PVF
//! pools are handled here. A whole batch uses one CommitGift save.
use super::*;
use crate::{
    dark_remodel::{self, GiftPlan, Reward},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    tutorial_flags,
};

const RANDOM: [i64; 23] = [
    2500030, 2500029, 2500023, 2500026, 2500020, 2510028, 2510034, 2510031, 2510022, 2510025,
    2520025, 2520031, 2520028, 2520022, 2520034, 2530034, 2530028, 2530025, 2530022, 2530031,
    490706381, 490706382, 490706383,
];
const CHOICE: [i64; 23] = [
    2500043, 2500042, 2500036, 2500039, 2500033, 2510043, 2510049, 2510046, 2510037, 2510040,
    2520040, 2520046, 2520043, 2520037, 2520049, 2530049, 2530043, 2530040, 2530037, 2530046,
    490706384, 490706385, 490706386,
];

fn supported(item: i64) -> bool {
    matches!(item, 490711016..=490711024 | 490711028..=490711031 | 490711040..=490711045)
}

fn draw(random: &mut impl LootRandom, upper: i64) -> Result<i64, StoreError> {
    let ticket = random.draw(DrawKind::NextMax, 0, upper)?;
    if !(0..upper).contains(&ticket) {
        return Err(StoreError::InvalidRecord);
    }
    Ok(ticket)
}

fn rewards(
    source: i64,
    body: &[u8],
    n: u32,
    random: &mut impl LootRandom,
) -> Result<Vec<Reward>, StoreError> {
    let chosen = if source == 490711024 {
        if body.len() != 14 || body[6..8] != [0, 0] || body[12..] != [0, 0] {
            return Ok(vec![]);
        }
        let item = i64::from(u32::from_le_bytes(body[8..12].try_into().unwrap()));
        if !CHOICE.contains(&item) {
            return Ok(vec![]);
        }
        item
    } else {
        if body.len() != 6 && !(body.len() == 8 && body[6..] == [0, 0]) {
            return Ok(vec![]);
        }
        0
    };
    let mut gifts = Vec::new();
    let mut push = |item, count, kind: &str| {
        gifts.push(Reward {
            item,
            count,
            kind: kind.into(),
            model: 3,
            ability: 0,
            upgrade: 0,
            forge: 0,
        })
    };
    for _ in 0..n {
        match source {
            490711016 => push(crate::classic_jar::JAR, 3, "etc"),
            490711017 => push(crate::classic_jar::JAR, 10, "etc"),
            490711018 => push(1, 1, "coin"),
            490711019 => push(24, 30, "creature_food"),
            490711020 => push(24, 50, "creature_food"),
            490711021 => push(24, 100, "creature_food"),
            490711022 | 490711023 => {
                // 023 has two independent, equally weighted [etc] blocks.
                for _ in 0..(source - 490711021) {
                    let i = draw(random, 23_000)? / 1000;
                    push(RANDOM[i as usize], 1, "emblem");
                }
            }
            490711024 => push(chosen, 1, "emblem"),
            490711028 => push(490711026, 20, "etc"),
            490711029 => push(490711027, 20, "etc"),
            490711030 => push(490704411, 1, "etc"),
            490711031 => push(490704427, 1, "etc"),
            490711040..=490711045 => {
                let offset = match draw(random, 10_000)? {
                    0..8000 => 0,
                    8000..9400 => 1,
                    9400..9750 => 2,
                    _ => 3,
                };
                push(490711046 + 4 * (source - 490711040) + offset, 1, "etc");
            }
            _ => return Ok(vec![]),
        }
    }
    Ok(gifts)
}

fn place(state: &Value, inventory: &mut Vec<(i32, i64, i64)>, gift: &Reward) -> bool {
    let extra = tutorial_flags::expansion(state);
    let mut range = match gift.item {
        490704411 | 490704427 => 121..=152 + extra,
        _ if gift.kind == "emblem" => 289..=344,
        _ => 65..=96 + extra,
    };
    if let Some(row) = inventory.iter_mut().find(|(slot, id, qty)| {
        *id == gift.item
            && *qty <= i64::from(i32::MAX) - gift.count
            && (range.contains(slot) || *range.start() == 65 && (3..=8).contains(slot))
            && !tutorial_flags::locked(state, *slot)
    }) {
        row.2 += gift.count;
        return true;
    }
    let Some(slot) =
        range.find(|s| !tutorial_flags::locked(state, *s) && inventory.iter().all(|r| r.0 != *s))
    else {
        return false;
    };
    inventory.push((slot, gift.item, gift.count));
    true
}

fn plan(
    row: &CharacterRecord,
    body: &[u8],
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<(GiftPlan, CharacterRecord)>, StoreError> {
    if body.len() < 6 || row.level < 1 {
        return Ok(None);
    }
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let position = i32::from(slot);
    let open_count = u32::from_le_bytes(body[2..6].try_into().unwrap());
    let mut state = row.state()?;
    let end = 96 + tutorial_flags::expansion(&state);
    if !(1..=100).contains(&open_count)
        || !((3..=8).contains(&position) || (65..=end).contains(&position))
        || tutorial_flags::locked(&state, position)
    {
        return Ok(None);
    }
    let mut inventory = tutorial_flags::inventory(&state, now);
    let mut seen = std::collections::BTreeSet::new();
    if inventory.iter().any(|r| !seen.insert(r.0)) {
        return Ok(None);
    }
    let Some(index) = inventory
        .iter()
        .position(|r| r.0 == position && supported(r.1) && r.2 >= i64::from(open_count))
    else {
        return Ok(None);
    };
    let source = inventory[index].1;
    let rewards = rewards(source, body, open_count, random)?;
    if rewards.is_empty() {
        return Ok(None);
    }
    inventory[index].2 -= i64::from(open_count);
    if inventory[index].2 == 0 {
        inventory.remove(index);
        if !tutorial_flags::clear_position(&mut state, &row.state()?, position, false, now) {
            return Ok(None);
        }
    }
    match source {
        490711018 => {
            // Effective inventory omits invalid slot-one rows. Check the raw
            // coin cell before replacing anything at that position.
            if state["inventory"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r[0] == 1 && r[1] != 1))
            {
                return Ok(None);
            }
            let Some(total) = inventory
                .iter()
                .filter(|r| r.1 == 1)
                .try_fold(i64::from(open_count), |balance, r| balance.checked_add(r.2))
                .filter(|n| (1..=i64::from(i32::MAX)).contains(n))
            else {
                return Ok(None);
            };
            inventory.retain(|r| r.1 != 1);
            inventory.push((1, 1, total));
        }
        490711019..=490711021 => {
            if !crate::mailbox_commands::grant_jar_food(
                &mut state,
                rewards.iter().map(|r| r.count).sum(),
            ) {
                return Ok(None);
            }
        }
        _ => {
            for reward in &rewards {
                if !place(&state, &mut inventory, reward) {
                    return Ok(None);
                }
            }
        }
    }
    let Some(candidate) =
        tutorial_flags::write_received_untimed(row, state, &inventory, now, |id| {
            rewards.iter().any(|r| r.item == id).then_some(0)
        })?
    else {
        return Ok(None);
    };
    Ok(Some((
        GiftPlan {
            slot,
            source,
            open_count,
            inventory,
            rewards,
            new_avatar_slots: vec![],
        },
        candidate,
    )))
}

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !matches!(opcode, 160 | 510) || body.len() < 2 || !crate::campaign86::k_profile() {
        return Ok(false);
    }
    let Some(row) = command_selected_view(session).map_err(db)? else {
        return Ok(false);
    };
    let now = (services.clock.unix_millis()? / 1000) as i64;
    let slot = i32::from(u16::from_le_bytes([body[0], body[1]]));
    let before = tutorial_flags::inventory(&row.state().map_err(db)?, now);
    if !before.iter().any(|r| r.0 == slot && supported(r.1)) {
        return Ok(false);
    }
    let reject = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 4, 0]).map(|()| true);
    if opcode != 160
        || session.room_runtime.phase != "Town"
        || session.anton_channel
        || session.anton86.is_some()
        || session.ordinary_run.is_some()
        || session.hope86.is_some()
        || session.room_runtime.siroco_chain_quest != 0
        || !current_town_owner(session, services)?
        || !services.journey_schedule.current().classic_enabled
    {
        return reject(writer);
    }
    let (gift, candidate) = match plan(&row, body, now, &mut TrustedLootRandom) {
        Ok(Some(planned)) => planned,
        Ok(None) | Err(StoreError::InvalidRecord) => return reject(writer),
        Err(e) => return Err(db(e)),
    };
    let pet = if matches!(gift.source, 490711019..=490711021) {
        let Ok(pets) = crate::pet_inventory::read_pets(&candidate) else {
            return reject(writer);
        };
        let (Ok(details), Ok(bag)) = (
            crate::pet_inventory::pet_details_body(&pets),
            crate::pet_inventory::pet_bag_body(&pets),
        ) else {
            return reject(writer);
        };
        Some((details, bag))
    } else {
        None
    };
    let context = dark_remodel::Context {
        opcode,
        current_owner: true,
        phase: "Town",
        now,
        tick: 0,
        ready_at: None,
        fixed_revision: session
            .roster_authority
            .get(&row.id)
            .and_then(|v| v.fixed_revision),
    };
    let outcome =
        dark_remodel::commit_received(&services.store, &row, gift, candidate, before, &context)
            .map_err(db)?;
    let Some(saved) = outcome.prepared.as_ref() else {
        return reject(writer);
    };
    title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    let mut failure = None;
    dark_remodel::publish::<StoreError>(
        outcome,
        || Ok(now),
        |packet| {
            send(writer, packet.class, packet.opcode, &packet.body).map_err(|error| {
                failure = Some(error);
                StoreError::Unavailable
            })
        },
    )
    .map_err(|e| failure.unwrap_or_else(|| db(e)))?;
    if let Some((details, bag)) = pet {
        send(writer, 0, 105, &details)?;
        send(writer, 0, 13, &bag)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const NOW: i64 = 1_800_000_000;

    struct Tickets(Vec<i64>);
    impl LootRandom for Tickets {
        fn draw(&mut self, _: DrawKind, _: i64, _: i64) -> Result<i64, StoreError> {
            Ok(self.0.remove(0))
        }
    }
    fn row(bag: Value) -> CharacterRecord {
        crate::ordinary_hell::tests::fixture(bag)
            .characters
            .remove(0)
    }
    fn open(row: &CharacterRecord, body: &[u8]) -> Option<(GiftPlan, CharacterRecord)> {
        plan(row, body, NOW, &mut Tickets(vec![])).unwrap()
    }
    #[test]
    fn starter86_jar_received_slot_and_batch_are_atomic() {
        let source = row(json!([[82, 490711016, 3], [83, 490711015, 5]]));
        let mut req = [82, 0, 1, 0, 0, 0, 0, 0];
        let (gift, next) = open(&source, &req).unwrap();
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[82, 490711016, 2], [83, 490711015, 8]])
        );
        assert_eq!(dark_remodel::opened(&gift).len(), 28);
        req[2] = 3;
        let (gift, next) = open(&source, &req[..6]).unwrap();
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[83, 490711015, 14]])
        );
        assert_eq!((gift.open_count, gift.rewards.len()), (3, 3));
        assert!(open(&next, &req).is_none());
        req[7] = 1;
        assert!(open(&source, &req).is_none());
        req[7] = 0;
        for n in [0, 4, 101] {
            req[2] = n;
            assert!(open(&source, &req).is_none());
        }
        let mut locked = source.clone();
        let mut state = locked.state().unwrap();
        state["inventory_locks"] = json!({"82":490711016});
        locked.state_json = state.to_string();
        req[2] = 1;
        assert!(open(&locked, &req).is_none());
        let mut full: Vec<_> = (65..=96).map(|s| json!([s, 51, 1])).collect();
        full[17] = json!([82, 490711016, 3]);
        let full = row(json!(full));
        assert!(open(&full, &req).is_none());
        req[2] = 3;
        let (_, next) = open(&full, &req).unwrap();
        assert_eq!(
            next.state().unwrap()["inventory"][17],
            json!([82, 490711015, 9])
        );
    }

    #[test]
    fn starter86_jar_coin_and_food_special_tabs() {
        assert!(
            open(
                &row(json!([[1, 51, 1], [66, 490711018, 1]])),
                &[66, 0, 1, 0, 0, 0]
            )
            .is_none()
        );
        let coins = row(json!([[1, 1, 10], [66, 490711018, 21]]));
        let (_, next) = open(&coins, &[66, 0, 21, 0, 0, 0]).unwrap();
        assert_eq!(next.state().unwrap()["inventory"], json!([[1, 1, 31]]));
        assert!(
            open(
                &row(json!([[1, 1, i32::MAX], [66, 490711018, 1]])),
                &[66, 0, 1, 0, 0, 0]
            )
            .is_none()
        );
        for (source, amount) in [(490711019, 30), (490711020, 50), (490711021, 100)] {
            let req = [4, 0, 1, 0, 0, 0];
            let food = row(json!([[4, source, 2]]));
            let (_, mut next) = open(&food, &req).unwrap();
            let state = next.state().unwrap();
            assert_eq!(state["pet_inventory"][0]["Serial"], amount);
            assert_eq!(state["pet_inventory"][0]["Slot"], 216);
            assert_eq!(state["inventory"], json!([[4, source, 1]]));
            let (_, merged) = open(&next, &req).unwrap();
            let pets = crate::pet_inventory::read_pets(&merged).unwrap();
            assert_eq!(
                (pets.len(), pets[0].item, pets[0].serial),
                (1, 24, 2 * amount)
            );
            let mut state = next.state().unwrap();
            state["pet_inventory"][0]["Serial"] = json!(i32::MAX);
            next.state_json = state.to_string();
            assert!(open(&next, &req).is_none());
        }
    }

    #[test]
    fn starter86_jar_two_emblem_draws_and_exact_choice() {
        let req = [91, 0, 1, 0, 0, 0];
        let source = row(json!([[91, 490711023, 1]]));
        let (plan, next) = plan(&source, &req, NOW, &mut Tickets(vec![0, 22999]))
            .unwrap()
            .unwrap();
        assert_eq!(plan.rewards.len(), 2);
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[289, 2500030, 1], [290, 490706383, 1]])
        );
        let mut req = vec![5, 0, 1, 0, 0, 0, 0, 0];
        req.extend(490706386u32.to_le_bytes());
        req.extend([0, 0]);
        let choice = row(json!([[5, 490711024, 1]]));
        let (_, next) = open(&choice, &req).unwrap();
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[289, 490706386, 1]])
        );
        req[6] = 1;
        assert!(open(&choice, &req).is_none());
        req[6] = 0;
        req[8..12].copy_from_slice(&490711015u32.to_le_bytes());
        assert!(open(&choice, &req).is_none());
    }
    #[test]
    fn starter86_jar_molds_portable_tools_and_ticket_weights() {
        for (source, slot, item, count) in [
            (490711017, 65, 490711015, 10),
            (490711028, 65, 490711026, 20),
            (490711029, 65, 490711027, 20),
            (490711030, 121, 490704411, 1),
            (490711031, 121, 490704427, 1),
        ] {
            let (_, next) = open(&row(json!([[65, source, 1]])), &[65, 0, 1, 0, 0, 0]).unwrap();
            assert_eq!(
                next.state().unwrap()["inventory"],
                json!([[slot, item, count]])
            );
        }
        for (ticket, item) in [
            (7999, 490711066),
            (8000, 490711067),
            (9400, 490711068),
            (9750, 490711069),
        ] {
            let source = row(json!([[65, 490711045, 1]]));
            let (_, next) = plan(
                &source,
                &[65, 0, 1, 0, 0, 0],
                NOW,
                &mut Tickets(vec![ticket]),
            )
            .unwrap()
            .unwrap();
            assert_eq!(next.state().unwrap()["inventory"], json!([[65, item, 1]]));
        }
    }
}
