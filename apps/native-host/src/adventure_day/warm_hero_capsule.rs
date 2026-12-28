//! Original low-level owned hero capsule consumption.
use super::*;
use crate::adventure_session::{AdventureCommandContext, after_tutorial_command};

const CAPSULE_EXP: i32 = 50_000;
const CAPSULE_LIMIT: i32 = 10_000;

fn target(body: &[u8], opcode: u16) -> Option<u16> {
    if opcode != 1802 || body.len() != 13 || body[0] != 0 {
        return None;
    }
    let character = u32::from_le_bytes(body[1..5].try_into().ok()?);
    let mercenary = u32::from_le_bytes(body[5..9].try_into().ok()?);
    if character == 0 || !matches!(mercenary, 0 | u32::MAX) {
        return None;
    }
    u16::try_from(character).ok()
}

fn plan(
    data: &Value,
    owned: &[u16],
    opcode: u16,
    body: &[u8],
    catalog: &AradCatalog,
) -> Result<Option<(Value, AradAccountState)>, StoreError> {
    let Some(id) = target(body, opcode).filter(|id| owned.contains(id)) else {
        return Ok(None);
    };
    let mut state = AradAccountState::read_native(data["AradState"].as_str())?;
    if !(0..=CAPSULE_LIMIT).contains(&state.roster.capsules) {
        return Err(StoreError::InvalidRecord);
    }
    if !state.recruited
        || state.roster.mercenaries.is_empty()
        || state.roster.mercenaries.iter().any(|unit| {
            unit.id <= 0 || !(1..=4).contains(&unit.grade) || catalog.template(unit).is_none()
        })
    {
        return Ok(None);
    }
    let Some(unit) = state
        .roster
        .heroes
        .iter_mut()
        .find(|unit| unit.id == i32::from(id))
    else {
        return Ok(None);
    };
    if unit.grade != 5 || catalog.template(unit).is_none() {
        return Ok(None);
    }
    let Some(max) = catalog
        .arad_roster
        .thresholds
        .get(4)
        .and_then(|thresholds| thresholds.last())
        .copied()
    else {
        return Err(StoreError::InvalidRecord);
    };
    if unit.exp < 0 || unit.exp > max || catalog.unit_level(unit) >= 10 || unit.reward_level != 0 {
        return Ok(None);
    }
    let count = i32::from_le_bytes(body[9..13].try_into().expect("validated body"));
    if count <= 0
        || count > state.roster.capsules
        || count > CAPSULE_LIMIT
        || unit.exp >= max
        || i64::from(count - 1) * i64::from(CAPSULE_EXP) >= i64::from(max - unit.exp)
    {
        return Ok(None);
    }
    unit.exp = (i64::from(unit.exp) + i64::from(count) * i64::from(CAPSULE_EXP))
        .min(i64::from(max)) as i32;
    // No unverified level reward or other asset is awarded by this operation.
    if catalog.unit_level(unit) >= 10 {
        return Ok(None);
    }
    state.roster.capsules -= count;
    let mut next = data.clone();
    next["AradState"] = json!(state.write_native()?);
    Ok(Some((next, state)))
}

pub struct WarmHeroCapsuleScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub opcode: u16,
    pub body: &'a [u8],
    pub now: i64,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub guild: (u32, u32),
}
pub struct PreparedWarmHeroCapsule {
    pub saved: Option<(NativeAccountSnapshot, AdventureSession)>,
    pub packets: Vec<EntryPacket>,
}
fn rejected(opcode: u16) -> PreparedWarmHeroCapsule {
    PreparedWarmHeroCapsule {
        saved: None,
        packets: vec![EntryPacket {
            class: 1,
            opcode,
            body: vec![0, 1, 0],
            compressed: false,
        }],
    }
}
pub fn warm_owned_hero_capsule(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmHeroCapsuleScope<'_>,
) -> Result<Option<PreparedWarmHeroCapsule>, StoreError> {
    let WarmHeroCapsuleScope {
        row,
        cache,
        opcode,
        body,
        now,
        runtime,
        guild,
    } = scope;
    if warm_owner_overview(snapshot, row, cache, now)?.is_none() {
        return Ok(None);
    }
    let owned = snapshot
        .characters
        .iter()
        .filter(|r| r.account_id == row.account_id)
        .map(|r| r.id)
        .collect::<Vec<_>>();
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let catalog = AradCatalog::pinned()?;
    let Some((next_data, arad)) = plan(&data, &owned, opcode, body, catalog)? else {
        return Ok(Some(rejected(opcode)));
    };
    let next_data = account_challenges(Some(previous), &next_data, now)?;
    if ChallengeCatalog::pinned()?.has_unclaimed_completed(&next_data)? {
        return Ok(None);
    }
    let next = globals(snapshot, next_data);
    let mut planned = snapshot.clone();
    planned.globals = next.clone();
    let post = after_tutorial_command(
        &planned,
        row,
        &AdventureCommandContext {
            before: row,
            runtime,
            cache,
            now,
            guild,
        },
    )?;
    let post_data = post
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&snapshot.account.id))
        .ok_or(StoreError::InvalidRecord)?;
    if post.globals != next || ChallengeCatalog::pinned()?.has_unclaimed_completed(post_data)? {
        return Ok(None);
    }
    let overview = AradOverview {
        state: &arad,
        characters: &snapshot.characters,
        team_level: i32::from(post.cache.progress.level),
        team_coins: post.cache.progress.coins,
        today: crate::journey::service_day(now)?,
        region: 0,
    };
    let mut packets = post.packets;
    if let Some(index) = packets
        .iter()
        .position(|p| p.class == 0 && p.opcode == 1337)
    {
        let progress = packets.remove(index);
        packets.insert(0, progress);
    }
    packets.push(packet(1880, overview.members(catalog, true, false)?));
    packets.push(packet(1882, overview.members(catalog, false, false)?));
    packets.push(packet(1883, overview.status()));
    packets.push(EntryPacket {
        class: 1,
        opcode,
        body: vec![1],
        compressed: false,
    });
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let saved = store.save_ordinary3_adventure(snapshot, physical, &next)?;
    Ok(Some(PreparedWarmHeroCapsule {
        saved: Some((saved.snapshot, post.cache)),
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(id: u32, mercenary: u32, count: i32) -> Vec<u8> {
        let mut body = vec![0];
        body.extend(id.to_le_bytes());
        body.extend(mercenary.to_le_bytes());
        body.extend(count.to_le_bytes());
        body
    }

    #[test]
    fn original_owned_low_level_capsule_conservation() {
        let catalog = AradCatalog::pinned().unwrap();
        let mut state = AradAccountState::default();
        // Pure planner model only; actual host evidence requires source paid duplicate.
        state.recruited = true;
        state.roster.capsules = 1;
        state.roster.mercenaries.push(crate::arad_state::AradUnit {
            id: 1,
            job: 0,
            grow: 1,
            grade: 1,
            ..Default::default()
        });
        state.roster.heroes.push(crate::arad_state::AradUnit {
            id: 7,
            job: 0,
            grow: 1,
            grade: 5,
            ..Default::default()
        });
        let data = json!({"Coins":100,"AradState":state.write_native().unwrap()});
        for body in [
            request(7, 0, 2),
            request(8, 0, 1),
            request(0, 7, 1),
            request(7, 0, 0),
        ] {
            assert!(plan(&data, &[7], 1802, &body, catalog).unwrap().is_none());
        }
        let (next, state) = plan(&data, &[7], 1802, &request(7, 0, 1), catalog)
            .unwrap()
            .unwrap();
        assert_eq!(state.roster.capsules, 0);
        assert_eq!(state.roster.heroes[0].exp, 50_000);
        assert_eq!(state.roster.heroes[0].reward_level, 0);
        assert_eq!(next["Coins"], 100);
        assert!(
            plan(&next, &[7], 1802, &request(7, 0, 1), catalog)
                .unwrap()
                .is_none()
        );
    }
}
