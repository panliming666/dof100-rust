use super::*;
use crate::ordinary3_combat::{DrawKind, LootRandom, encode_ground_death};
use crate::ordinary3_pickup::{OrdinaryPickupContext, OrdinaryPickupPlan, plan43};
use crate::room_loading::RoomGroundDrop;

// FreshRoot DungeonRewards.WorldMaterials.Pvf.cs, independent rolls per item.
const WORLD: &[(i64, u32, u32, i64)] = &[
    (3030, 3, 200, 850),
    (3028, 3, 200, 830),
    (3027, 3, 200, 830),
    (3142, 3, 200, 830),
    (3151, 3, 200, 830),
    (3156, 3, 200, 830),
    (3053, 20, 20, 1000),
    (3021, 20, 200, 100),
    (3020, 20, 200, 100),
    (3019, 20, 200, 100),
    (3022, 20, 200, 100),
    (3023, 20, 200, 100),
    (3050, 21, 30, 1000),
    (3051, 31, 40, 1000),
    (3052, 41, 200, 1000),
    (3187, 49, 54, 5000),
    (3221, 55, 62, 5000),
    (3303, 63, 72, 5000),
    (3332, 73, 110, 500),
];
const EXTRA: &[(i64, i64)] = &[
    (3028, 16600),
    (3142, 16600),
    (3151, 16600),
    (3156, 16600),
    (3019, 2000),
    (3020, 2000),
    (3021, 2000),
    (3022, 2000),
    (3027, 16600),
    (3030, 17000),
    (3176, 20000),
    (3051, 20000),
    (3052, 20000),
    (3053, 20000),
];

fn materials(code: u32, level: u32, rng: &mut impl LootRandom) -> Result<Vec<i64>, StoreError> {
    let mut items = vec![];
    for &(item, min, max, rate) in WORLD {
        if (min..=max).contains(&level) && rng.draw(DrawKind::NextMax, 0, 10000)? < rate {
            items.push(item);
        }
    }
    if matches!(
        code,
        56107
            | 56410
            | 56411
            | 56418
            | 56419
            | 61007
            | 61116
            | 61153
            | 61400
            | 61401
            | 61421
            | 61424
    ) {
        for &(item, rate) in EXTRA {
            if rng.draw(DrawKind::NextMax, 0, 1000000)? < rate {
                items.push(item);
            }
        }
    }
    Ok(items)
}

// White and blue equipment rows from FreshRoot story-drops.json.gz blob
// 064890c9178255e2ae392d921e0080cc42bb898b. Higher rarity rolls are not rerolled.
#[derive(Deserialize)]
struct Gear {
    ranges: Vec<[i64; 3]>,
    rates: Vec<[i64; 3]>,
    kind: [f64; 4],
    difficulty: [f64; 5],
    rarity: [i64; 2],
    gear: Vec<[i64; 5]>,
    ordinary_type5: Vec<[u32; 3]>,
    #[serde(skip)]
    supported: BTreeMap<i64, (i32, i32, i32)>,
}
fn gear() -> Result<&'static Gear, StoreError> {
    static TABLE: OnceLock<Option<Gear>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let mut rows: Gear = serde_json::from_reader(flate2::read::GzDecoder::new(
                include_bytes!("../../resources/native-entry/campaign86-story-gear.json.gz")
                    .as_slice(),
            ))
            .ok()?;
            let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned().ok()?;
            for &[item, _, level, rarity, _] in &rows.gear {
                let [slot, _, start, end, _] = catalog.known_equipment_rule(item)?;
                if matches!(slot, 11..=16|21..=23)
                    && start == 9
                    && end == 64
                    && crate::period_inventory::classify(item) == 0
                {
                    rows.supported
                        .insert(item, (slot, level as i32, rarity as i32));
                }
            }
            Some(rows)
        })
        .as_ref()
        .ok_or(INVALID)
}

impl Campaign {
    pub(crate) fn story_gear(item: i64) -> Option<(i32, i32, i32)> {
        gear().ok()?.supported.get(&item).copied()
    }
    pub(crate) fn story_items() -> Result<Vec<(i64, i32, i32)>, StoreError> {
        let mut rows: Vec<_> = WORLD.iter().map(|r| (r.0, -1, -1)).collect();
        rows.push((3176, -1, -1));
        rows.extend(
            gear()?
                .supported
                .iter()
                .map(|(&item, &(slot, _, rarity))| (item, slot, rarity)),
        );
        Ok(rows)
    }
    pub(crate) fn world_loot(
        &self,
        r: &mut RoomRuntime,
        uid: u32,
        rng: &mut impl LootRandom,
    ) -> Result<Vec<u8>, StoreError> {
        let room = &self.rooms[&r.map_id];
        let mut items = vec![];
        if room.enemies.contains(&uid)
            && !matches!(r.dungeon_id, 5100 | 9609 | 9610 | 100000157..=100000161)
        {
            let &[_, code, level, kind, _, _] =
                room.monsters.iter().find(|m| m[0] == uid).ok_or(INVALID)?;
            items = materials(code, level, rng)?;
            // StoryDropGrade treats several ordinary wire-type 5 actors as normal enemies.
            let kind = if kind == 5 && gear()?.ordinary_type5.contains(&[r.map_id, uid, code]) {
                0
            } else {
                kind
            };
            if let Some(id) = roll_gear(level, kind, r.dungeon_difficulty, rng)? {
                items.push(id);
            }
        }
        place(r, uid, items)
    }
    pub(crate) fn pickup_story(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        r: &RoomRuntime,
        body: &[u8],
        now: i64,
        rules: &serde_json::Value,
    ) -> Result<OrdinaryPickupPlan, StoreError> {
        let current_owner = r.campaign86
            && self.current(r).is_some()
            && r.pending_room.is_none()
            && !r.player_dead
            && r.dungeon_entered_at_ticks > 0
            && snapshot.characters.contains(row);
        plan43(
            snapshot,
            row,
            body,
            &OrdinaryPickupContext {
                runtime: r,
                current_owner,
                now,
                journey_visible: false,
                pickup_rules: rules,
                store_ok: true,
            },
        )
    }
}
fn place(r: &mut RoomRuntime, uid: u32, items: Vec<i64>) -> Result<Vec<u8>, StoreError> {
    let mut ground = vec![];
    for item in items {
        let scene = u16::try_from(2000 + r.ground_drops.len()).map_err(|_| INVALID)?;
        let key = 200000 + u32::from(scene);
        if r.ground_drops.contains_key(&key) {
            return Err(INVALID);
        }
        let drop = RoomGroundDrop {
            key,
            scene,
            item,
            count: 1,
            map: r.map_id,
            picked: false,
            slot: -1,
            raw: None,
            coin_source: None,
        };
        r.ground_drops.insert(key, drop.clone());
        ground.push(drop);
    }
    encode_ground_death(uid as u16, &ground, |id| {
        if id < 10000 {
            Some(0)
        } else {
            crate::repair_catalog::max_durability(id as u32).ok()
        }
    })
}
fn roll_gear(
    level: u32,
    kind: u32,
    difficulty: u8,
    rng: &mut impl LootRandom,
) -> Result<Option<i64>, StoreError> {
    let g = gear()?;
    let level = i64::from(level.clamp(1, 200));
    let Some(&[_, _, base]) = g.rates.iter().find(|r| (r[0]..=r[1]).contains(&level)) else {
        return Ok(None);
    };
    let rate =
        base as f64 * g.kind[kind.min(3) as usize] * g.difficulty[difficulty.min(4) as usize];
    if rng.draw(DrawKind::NextMax, 0, 10000)? >= rate as i64 {
        return Ok(None);
    }
    let roll = rng.draw(DrawKind::NextRange, 1, 1000001)?;
    let Some(rarity) = g.rarity.iter().position(|&limit| roll <= limit) else {
        return Ok(None);
    };
    let Some(&[_, lower, upper]) = g.ranges.get(level as usize - 1) else {
        return Ok(None);
    };
    let range = (level - lower).max(1)..level + upper;
    let pool = g
        .gear
        .iter()
        .filter(|r| r[3] == rarity as i64 && r[2] <= 85 && range.contains(&r[1]) && r[4] > 0);
    let total = pool.clone().map(|r| r[4]).sum::<i64>();
    if total == 0 {
        return Ok(None);
    }
    let mut draw = rng.draw(DrawKind::NextInt64, 0, total)?;
    for row in pool {
        draw -= row[4];
        if draw < 0 {
            return Ok(Campaign::story_gear(row[0]).map(|_| row[0]));
        }
    }
    Err(INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture(level: u8, state: serde_json::Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "story-test".into(),
            slot: 0,
            name: "fixture".into(),
            level,
            job: 2,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    fn snapshot(row: &CharacterRecord) -> crate::store::NativeAccountSnapshot {
        crate::store::NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(row.account_id.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        }
    }

    struct Fixed(i64);
    impl LootRandom for Fixed {
        fn draw(&mut self, _kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert!((min..max).contains(&self.0));
            Ok(self.0)
        }
    }
    #[test]
    #[ignore = "requires private AradForge story86 index"]
    fn story_kill_creates_at_most_one_death_per_actor() {
        let book = configured().unwrap().unwrap();
        let l = book.layout(3151).unwrap();
        let room = l
            .rooms
            .iter()
            .find(|room| !book.rooms[&room.id].enemies.is_empty())
            .unwrap();
        let uid = *book.rooms[&room.id].enemies.iter().next().unwrap();
        let mut r = RoomRuntime {
            campaign86: true,
            phase: "Dungeon".into(),
            dungeon_entered_at_ticks: 121,
            siroco_chain_quest: l.quest,
            dungeon_id: l.dungeon,
            accepted_quests: vec![l.quest],
            map_id: room.id,
            room: l.rooms.iter().position(|c| c.id == room.id).unwrap() as i32,
            ..Default::default()
        };
        let row = fixture(
            15,
            json!({"tutorial_finished":true,"accepted_quests":[3151],"completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],"job":2,"level":15,"grow_type":1,"inventory":[],"wisdom_map_ready":{}}),
        );
        let (next, packets) = book
            .command(
                &mut r,
                &snapshot(&row),
                &row,
                39,
                &uid.to_le_bytes(),
                1700000000,
            )
            .unwrap();
        let body = &packets.iter().find(|p| p.opcode == 38).unwrap().body;
        assert_eq!(body.len(), 9 + 161 * r.ground_drops.len());
        let ground = r.ground_drops.clone();
        let (same, again) = book
            .command(
                &mut r,
                &snapshot(&next),
                &next,
                39,
                &uid.to_le_bytes(),
                1700000001,
            )
            .unwrap();
        assert_eq!(next, same);
        assert_eq!(r.ground_drops, ground);
        assert!(!again.iter().any(|p| p.opcode == 38));
    }
    #[test]
    fn world_materials_use_real_monster_level_and_independent_bounds() {
        let has = |item, level, roll| {
            materials(1, level, &mut Fixed(roll))
                .unwrap()
                .contains(&item)
        };
        assert!(!has(3020, 19, 0));
        assert!(has(3020, 20, 99));
        assert!(!has(3020, 20, 100));
        assert!(has(3020, 200, 0));
        assert!(!has(3020, 201, 0));
        assert!(!has(3027, 2, 0));
        assert!(has(3027, 3, 829));
        assert!(!has(3027, 3, 830));
        assert!(has(3027, 200, 829));
        assert!(!has(3027, 201, 0));
        assert!(!has(3176, 30, 0));
        assert!(materials(56107, 30, &mut Fixed(0)).unwrap().contains(&3176));
    }
    fn pickup(
        s: &NativeAccountSnapshot,
        r: &RoomRuntime,
        key: u32,
        store_ok: bool,
    ) -> OrdinaryPickupPlan {
        plan43(
            s,
            &s.characters[0],
            &key.to_le_bytes(),
            &OrdinaryPickupContext {
                runtime: r,
                current_owner: true,
                now: 1700000000,
                journey_visible: false,
                pickup_rules: &json!([]),
                store_ok,
            },
        )
        .unwrap()
    }
    #[test]
    fn world_loot_reuses_ground_receipts_and_physical_inventory_without_regranting() {
        let row = fixture(
            20,
            json!({"level":20,"job":2,"accepted_quests":[3151],"inventory":[],"equipment":[],"created":1699999999,"tutorial_finished":true}),
        );
        let mut s = snapshot(&row);
        let mut r = RoomRuntime {
            phase: "Dungeon".into(),
            campaign86: true,
            dungeon_id: 3,
            map_id: 123,
            siroco_chain_quest: 3151,
            accepted_quests: vec![3151],
            dungeon_entered_at_ticks: 1498001,
            killed_by_map: BTreeMap::from([(123, BTreeSet::from([402]))]),
            ..Default::default()
        };
        let gear = Campaign::story_items()
            .unwrap()
            .into_iter()
            .find(|&(_, slot, rarity)| slot > 0 && rarity == 1)
            .unwrap()
            .0;
        let body = place(&mut r, 402, vec![3020, 3027, gear, 3020]).unwrap();
        assert_eq!(body.len(), 9 + 161 * 4);
        assert_eq!(&body[..4], &[146, 1, 4, 0]);
        let key = u32::from_le_bytes(body[4..8].try_into().unwrap());
        assert!(pickup(&s, &r, key + 4, true).candidate.is_none());
        let failed = pickup(&s, &r, key, false);
        assert_eq!(failed.character, row);
        assert!(!failed.runtime.ground_drops[&key].picked);
        for n in 0..4 {
            let plan = pickup(&s, &r, key + n, true);
            assert_eq!(plan.packets[0].body, vec![1]);
            assert_eq!(plan.packets[1].opcode, 39);
            assert_eq!(plan.packets[2].opcode, 14);
            r = plan.runtime;
            s.characters[0] = plan.character;
            assert!(r.ground_drops[&(key + n)].picked);
            let replay = pickup(&s, &r, key + n, true);
            assert!(replay.candidate.is_none());
            assert_eq!(replay.character, s.characters[0]);
        }
        let items = crate::tutorial_flags::inventory(&s.characters[0].state().unwrap(), 1700000000);
        assert!(items.contains(&(121, 3020, 2)));
        assert!(items.contains(&(122, 3027, 1)));
        assert!(items.contains(&(9, gear, 1)));
        let mut recycled = s.characters[0].clone();
        crate::ordinary_starter_disassembly::recycle_story_fixture(
            &mut s,
            &mut recycled,
            1700000000,
        );
        let pool = &s.globals["AccountFixedMaterials"][&row.account_id]["Counts"];
        assert_eq!(pool[4], 5);
        assert_eq!(pool[0], 1);
        assert_eq!(
            crate::tutorial_flags::inventory(&recycled.state().unwrap(), 1700000000).len(),
            2
        );
    }
}
