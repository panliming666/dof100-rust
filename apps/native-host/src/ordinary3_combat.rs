//! Ordinary dungeon 3 input-backed loot and six-room C39 planning.
use crate::{
    room_loading::{RoomGroundDrop, RoomRuntime},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
    tutorial_combat::{CombatEntropy, TutorialCombatPlan},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LootItem {
    pub item: i64,
    pub count: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawKind {
    NextMax,
    NextRange,
    NextInt64,
}
impl DrawKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::NextMax => "NextMax",
            Self::NextRange => "NextRange",
            Self::NextInt64 => "NextInt64",
        }
    }
}
/// The host owns this source; incoming client bytes never provide draws.
pub trait LootRandom {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError>;
}
pub struct TrustedLootRandom;
impl LootRandom for TrustedLootRandom {
    fn draw(&mut self, _kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        let span = u64::try_from(
            max.checked_sub(min)
                .filter(|v| *v > 0)
                .ok_or_else(invalid)?,
        )
        .map_err(|_| invalid())?;
        let limit = u64::MAX - u64::MAX % span;
        loop {
            let mut bytes = [0; 8];
            getrandom::fill(&mut bytes).map_err(|_| invalid())?;
            let value = u64::from_le_bytes(bytes);
            if value < limit {
                return min
                    .checked_add(i64::try_from(value % span).map_err(|_| invalid())?)
                    .ok_or_else(invalid);
            }
        }
    }
}
fn draw(
    random: &mut impl LootRandom,
    kind: DrawKind,
    min: i64,
    max: i64,
) -> Result<i64, StoreError> {
    let value = random.draw(kind, min, max)?;
    if value < min || value >= max {
        return Err(invalid());
    }
    Ok(value)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rules {
    rates: Vec<i32>,
    rarity: Vec<i32>,
    r#type: Vec<f64>,
    difficulty: Vec<f64>,
    party: Vec<f64>,
    gold: [i32; 3],
    range: [i32; 3],
    gear: Vec<[i32; 5]>,
    stacks: Vec<[i32; 3]>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WorldMaterial {
    item: i64,
    min: i32,
    max: i32,
    rate: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StackWeight {
    item: i32,
    weight: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IndependentItem {
    id: i64,
    r0: i32,
    r1: i32,
    r2: i32,
    r3: i32,
    r4: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Independent {
    monster: u32,
    rows: Vec<IndependentItem>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookRule {
    rate: i32,
    pool: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookSource {
    monster: u32,
    rows: Vec<BookRule>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookChoice {
    item: i64,
    weight: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookPool {
    id: i32,
    total: i32,
    choices: Vec<BookChoice>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Books {
    sources: Vec<BookSource>,
    pools: Vec<BookPool>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ItemRule {
    item: i64,
    durability: u16,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoryStoneDrop {
    item: i64,
    count: i64,
    rate: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoryStoneSource {
    map: u32,
    actor: u32,
    monster: u32,
    difficulty: i32,
    rows: Vec<StoryStoneDrop>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    level: i32,
    #[serde(default)]
    monsters: Vec<u32>,
    story_drop_without_accepted: bool,
    rules: Rules,
    stack_weights: Vec<StackWeight>,
    world_materials: Vec<WorldMaterial>,
    independent: Vec<Independent>,
    #[serde(default)]
    story_stones: Vec<StoryStoneSource>,
    books: Books,
    items: Vec<ItemRule>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.dungeon != 3
            || data.level != 5
            || !data.story_drop_without_accepted
            || data.rules.rates.len() != 7
            || data.rules.rarity.len() != 8
            || data.rules.r#type.len() != 20
            || data.rules.difficulty.len() != 25
            || data.rules.party.len() != 20
            || data.rules.gear.len() != 192
            || data.rules.stacks.len() != 2
            || data.world_materials.len() != 6
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn loot_catalog(dungeon: u32, level: i32) -> Result<&'static Catalog, StoreError> {
    if dungeon == 10 {
        if level != 20 {
            return Err(invalid());
        }
        static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        return DATA
            .get_or_init(|| {
                let data: Catalog = serde_json::from_value(
                    crate::sky_castle_base_resource::combat_content()?.clone(),
                )
                .map_err(|_| invalid())?;
                if data.schema != 1
                    || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                    || data.dungeon != 10
                    || data.level != 20
                    || !data.story_drop_without_accepted
                    || !data.story_stones.is_empty()
                    || data.monsters.len() != 5
                    || data.items.len() != 550
                {
                    return Err(invalid());
                }
                Ok(data)
            })
            .as_ref()
            .map_err(|error| *error);
    }
    // Dungeon identity owns the monster-specific item/book provider. The
    // monster level selects rates within that catalog, not another dungeon.
    if crate::ordinary_catalog::monster_level(dungeon).map(i32::from) != Some(level) {
        return Err(invalid());
    }
    if dungeon == 3 {
        return catalog();
    }
    let (index, route) = crate::ordinary_catalog::additional(dungeon).ok_or_else(invalid)?;
    static DATA: [OnceLock<Result<Catalog, StoreError>>;
        crate::ordinary_catalog::ADDITIONAL_COUNT] =
        [const { OnceLock::new() }; crate::ordinary_catalog::ADDITIONAL_COUNT];
    DATA[index]
        .get_or_init(|| {
            let data: Catalog = serde_json::from_slice(route.metadata).map_err(|_| invalid())?;
            let source = if crate::ordinary_catalog::sky_castle(dungeon) {
                crate::ordinary_catalog::SKY_SOURCE_COMMIT
            } else {
                crate::ordinary_catalog::SOURCE_COMMIT
            };
            if data.schema != 1
                || data.source_commit != source
                || data.dungeon != route.dungeon
                || data.level != i32::from(route.monster_level)
                || !data.story_drop_without_accepted
                || data.rules.rates.len() != 7
                || data.rules.rarity.len() != 8
                || data.rules.r#type.len() != 20
                || data.rules.difficulty.len() != 25
                || data.rules.party.len() != 20
                || if crate::ordinary_catalog::district(dungeon).is_some() {
                    data.story_stones.len() != 5
                        || data.story_stones.iter().enumerate().any(|(index, source)| {
                            source.difficulty != index as i32
                                || source.rows.len() != 2
                                || source.rows.iter().any(|row| {
                                    row.count <= 0 || !(1..=1_000_000).contains(&row.rate)
                                })
                        })
                } else {
                    !data.story_stones.is_empty()
                }
            {
                return Err(invalid());
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)
}
// Pure source level15 rule table and relevant item metadata, independently
// checked against original fd72 3150 actor effects in #507. This resource
// carries only the pure level15 grade0 table; exact independently proven
// current source actor/map scope is checked separately (#531/#538).
fn story3150_event_catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        const BYTES: &[u8] =
            include_bytes!("../resources/native-entry/story3150-one-event-provider.json");
        if format!("{:x}", Sha256::digest(BYTES))
            != "7f1cc28551a6a973d6142d78e0962756c3a8ff8f9199a7f81129cfe638acfd05"
        {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(BYTES).map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
            || data.dungeon != 8
            || data.level != 15
            || data.monsters != [4]
            || data.story_drop_without_accepted
            || data.rules.gear.len() != 422
            || data.rules.stacks.len() != 8
            || data.stack_weights.len() != 8
            || data.world_materials.len() != 6
            || data.items.len() != 436
            || !data.independent.is_empty()
            || !data.story_stones.is_empty()
            || !data.books.sources.is_empty()
            || !data.books.pools.is_empty()
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Story3150TerminalProviders {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    quest: u32,
    levels: Vec<Catalog>,
}

// The two actual unique final providers from #543. They are separate from
// the earlier level-15 grade-zero table and must never serve another route.
fn story3150_terminal_catalog(
    map: u32,
    monster: u32,
    level: u8,
    kind: u8,
) -> Result<&'static Catalog, StoreError> {
    let index = match (map, monster, level, kind) {
        (76175, 12, 14, 0) => 0,
        (76176, 62523, 15, 3) => 1,
        _ => return Err(invalid()),
    };
    static DATA: OnceLock<Result<Story3150TerminalProviders, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            const BYTES: &[u8] =
                include_bytes!("../resources/native-entry/story3150-terminal-providers.json");
            if format!("{:x}", Sha256::digest(BYTES))
                != "30910620d3c06c64ee231bd90d3d383c3bd83d5c28c802340366db7fada6f65f"
            {
                return Err(invalid());
            }
            let data: Story3150TerminalProviders =
                serde_json::from_slice(BYTES).map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.dungeon != 8
                || data.quest != 3150
                || data.levels.len() != 2
            {
                return Err(invalid());
            }
            for (index, provider) in data.levels.iter().enumerate() {
                let (lvl, code, gear, stacks, items) = if index == 0 {
                    (14, 12, 357, 6, 377)
                } else {
                    (15, 62523, 422, 8, 445)
                };
                if provider.schema != 1
                    || provider.source_commit != data.source_commit
                    || provider.dungeon != 8
                    || provider.level != lvl
                    || provider.monsters != [code]
                    || provider.story_drop_without_accepted
                    || provider.rules.gear.len() != gear
                    || provider.rules.stacks.len() != stacks
                    || provider.stack_weights.len() != stacks
                    || provider.world_materials.len() != 6
                    || provider.items.len() != items
                    || !provider.story_stones.is_empty()
                    || provider.books.sources.len() != 1
                    || provider.books.pools.len() != 1
                {
                    return Err(invalid());
                }
                let source = &provider.books.sources[0];
                let pool = &provider.books.pools[0];
                if source.monster != code
                    || source.rows.len() != 1
                    || source.rows[0].rate != 2300
                    || source.rows[0].pool != 0
                    || pool.id != 0
                    || pool.total != 100000
                    || !pool
                        .choices
                        .iter()
                        .map(|choice| (choice.item, choice.weight))
                        .eq((10149045..=10149052).map(|id| (id, 12500)))
                {
                    return Err(invalid());
                }
                if index == 0 {
                    if !provider.independent.is_empty() {
                        return Err(invalid());
                    }
                } else {
                    if provider.independent.len() != 1
                        || provider.independent[0].monster != code
                        || provider.independent[0].rows.len() != 1
                    {
                        return Err(invalid());
                    }
                    let row = &provider.independent[0].rows[0];
                    if row.id != 3604 || [row.r0, row.r1, row.r2, row.r3, row.r4] != [150; 5] {
                        return Err(invalid());
                    }
                }
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)?;
    data.levels.get(index).ok_or_else(invalid)
}

#[cfg(test)]
#[test]
fn story3150_terminal_providers_are_exact_and_not_generic() {
    assert_eq!(
        story3150_terminal_catalog(76175, 12, 14, 0).unwrap().level,
        14
    );
    assert_eq!(
        story3150_terminal_catalog(76176, 62523, 15, 3)
            .unwrap()
            .level,
        15
    );
    for (map, code, level, kind) in [
        (76174, 12, 14, 0),
        (76175, 12, 15, 0),
        (76175, 62523, 15, 3),
        (76176, 62523, 15, 0),
    ] {
        assert!(story3150_terminal_catalog(map, code, level, kind).is_err());
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoryLootCatalog {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    quest: u32,
    story_drops_allowed: bool,
    levels: Vec<Catalog>,
}
/// Expected cardinalities of a route's independently verified source export.
/// Different stories must supply their own verified facts, never borrow a
/// neighboring route's artifact or a default empty provider.
struct StoryLootLevelExpectation {
    level: u8,
    gear: usize,
    stacks: usize,
    items: usize,
    world_materials: usize,
    independent: usize,
    book_sources: usize,
    book_pools: usize,
}
fn verified_story_loot_catalog(
    bytes: &[u8],
    dungeon: u32,
    quest: u32,
    expected_levels: &[StoryLootLevelExpectation],
    expected_monsters: impl Fn(u8) -> Result<std::collections::BTreeSet<u32>, StoreError>,
) -> Result<StoryLootCatalog, StoreError> {
    let data: StoryLootCatalog = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if data.schema != 1
        || data.source_commit != crate::ordinary_catalog::SOURCE_COMMIT
        || data.dungeon != dungeon
        || data.quest != quest
        || !data.story_drops_allowed
        || data.levels.len() != expected_levels.len()
    {
        return Err(invalid());
    }
    for expected in expected_levels {
        let level = expected.level;
        let mut matches = data
            .levels
            .iter()
            .filter(|entry| entry.level == i32::from(level));
        let entry = matches.next().ok_or_else(invalid)?;
        let monster_set = entry
            .monsters
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        if matches.next().is_some()
            || entry.schema != 1
            || entry.source_commit != data.source_commit
            || entry.dungeon != data.dungeon
            || entry.story_drop_without_accepted
            || monster_set.len() != entry.monsters.len()
            || monster_set != expected_monsters(level)?
            || entry.rules.rates.len() != 7
            || entry.rules.rarity.len() != 8
            || entry.rules.r#type.len() != 20
            || entry.rules.difficulty.len() != 25
            || entry.rules.party.len() != 20
            || entry.rules.range[0] != i32::from(level)
            || entry.rules.gold[0] != i32::from(level)
            || entry.rules.gear.len() != expected.gear
            || entry.rules.stacks.len() != expected.stacks
            || entry.stack_weights.len() != expected.stacks
            || entry.items.len() != expected.items
            || entry.world_materials.len() != expected.world_materials
            || entry.independent.len() != expected.independent
            || !entry.story_stones.is_empty()
            || entry.books.sources.len() != expected.book_sources
            || entry.books.pools.len() != expected.book_pools
        {
            return Err(invalid());
        }
        let ids = entry
            .items
            .iter()
            .map(|item| item.item)
            .collect::<std::collections::BTreeSet<_>>();
        if ids.len() != entry.items.len()
            || ids.contains(&0)
            || entry
                .rules
                .gear
                .iter()
                .any(|row| !ids.contains(&i64::from(row[0])))
            || entry
                .rules
                .stacks
                .iter()
                .any(|row| !ids.contains(&i64::from(row[0])))
            || entry
                .world_materials
                .iter()
                .any(|row| !ids.contains(&row.item))
            || entry
                .independent
                .iter()
                .map(|provider| provider.monster)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != entry.independent.len()
            || entry.independent.iter().any(|source| {
                !monster_set.contains(&source.monster)
                    || source.rows.is_empty()
                    || source.rows.iter().any(|row| !ids.contains(&row.id))
            })
            || entry.books.pools.iter().any(|pool| {
                pool.choices
                    .iter()
                    .any(|choice| !ids.contains(&choice.item))
            })
        {
            return Err(invalid());
        }
    }
    Ok(data)
}
fn story3145_loot_catalog(level: u8) -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<StoryLootCatalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            verified_story_loot_catalog(
                include_bytes!("../resources/native-entry/story3145-combat-catalog.json"),
                3,
                3145,
                &[
                    StoryLootLevelExpectation {
                        level: 3,
                        gear: 217,
                        stacks: 986,
                        items: 1217,
                        world_materials: 6,
                        independent: 0,
                        book_sources: 1,
                        book_pools: 1,
                    },
                    StoryLootLevelExpectation {
                        level: 5,
                        gear: 192,
                        stacks: 2,
                        items: 200,
                        world_materials: 6,
                        independent: 0,
                        book_sources: 0,
                        book_pools: 0,
                    },
                ],
                crate::story3145_combat::loot_monsters,
            )
        })
        .as_ref()
        .map_err(|error| *error)?;
    data.levels
        .iter()
        .find(|entry| entry.level == i32::from(level))
        .ok_or_else(invalid)
}
/// The 3146 export is tied to the current original room placement catalogue,
/// not just dungeon 3's generic map table or the adjacent 3145 story.
fn story3146_loot_monsters(level: u8) -> Result<std::collections::BTreeSet<u32>, StoreError> {
    use std::collections::BTreeSet;
    if level != 5 {
        return Err(invalid());
    }
    let source = crate::ordinary3_room::metadata()?;
    if source["Schema"] != 1
        || source["SourceCommit"] != crate::ordinary_catalog::SOURCE_COMMIT
        || source["Dungeon"] != 3
    {
        return Err(invalid());
    }
    let mut routes = source["Layouts"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|route| route["Layout"]["Quest"] == 3146);
    let route = routes.next().ok_or_else(invalid)?;
    let layout: crate::ordinary3_entry::Ordinary3Layout =
        serde_json::from_value(route["Layout"].clone()).map_err(|_| invalid())?;
    if routes.next().is_some()
        || layout.dungeon != 3
        || layout.maze != 2
        || layout.secondary
        || layout.target != 0
        || layout.rooms.len() != 6
        || layout.rooms.iter().any(|cell| cell.layer)
        || layout.rooms.first().map(|cell| cell.id) != Some(layout.first)
        || layout.rooms.last().map(|cell| cell.id) != Some(layout.boss)
        || !route["Scene"].is_null()
        || route["FullClearRequired"] != false
    {
        return Err(invalid());
    }
    let maps = maps(3)?;
    let mut seen_maps = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let mut total = 0usize;
    for (index, cell) in layout.rooms.iter().enumerate() {
        if !seen_maps.insert(cell.id) {
            return Err(invalid());
        }
        let mut matching = maps.maps.iter().filter(|map| map.map == cell.id);
        let map = matching.next().ok_or_else(invalid)?;
        if matching.next().is_some() {
            return Err(invalid());
        }
        let mut actors = BTreeSet::new();
        let mut eligible = 0usize;
        for actor in &map.actors {
            if !actors.insert(actor.id) {
                return Err(invalid());
            }
            if !actor.friend && actor.special == 0 && matches!(actor.kind, 0 | 3) {
                if actor.level != level {
                    return Err(invalid());
                }
                codes.insert(actor.code);
                eligible += 1;
            }
        }
        if usize::try_from(map.room_monster_count).map_err(|_| invalid())? != eligible
            || (index == 0) != (eligible == 0)
        {
            return Err(invalid());
        }
        total += eligible;
    }
    if total != 34 || codes.len() != 8 {
        return Err(invalid());
    }
    Ok(codes)
}
fn story3146_loot_catalog(level: u8) -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<StoryLootCatalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            verified_story_loot_catalog(
                include_bytes!("../resources/native-entry/story3146-combat-catalog.json"),
                3,
                3146,
                &[StoryLootLevelExpectation {
                    level: 5,
                    gear: 192,
                    stacks: 2,
                    items: 202,
                    world_materials: 6,
                    independent: 2,
                    book_sources: 0,
                    book_pools: 0,
                }],
                story3146_loot_monsters,
            )
        })
        .as_ref()
        .map_err(|error| *error)?;
    data.levels
        .iter()
        .find(|entry| entry.level == i32::from(level))
        .ok_or_else(invalid)
}

// This independent route uses the actual original 3147 source placements
// and its own level-eight provider, never the ordinary dungeon-six pool.
fn story3147_loot_monsters(level: u8) -> Result<BTreeSet<u32>, StoreError> {
    if level != 8 {
        return Err(invalid());
    }
    let layout = crate::story3147_room::layout()?;
    let mut codes = BTreeSet::new();
    let mut count = 0usize;
    for room in &layout.rooms {
        for actor in crate::story3147_room::enemy_ids(room.id)? {
            let placement = crate::story3147_catalog::observe_story3147_actor(
                room.id,
                u16::try_from(*actor).map_err(|_| invalid())?,
            )?
            .ok_or_else(invalid)?;
            if placement.level != level || !matches!(placement.kind, 0 | 3) {
                return Err(invalid());
            }
            codes.insert(placement.monster);
            count += 1;
        }
    }
    if codes.len() != 5 || count != 39 {
        return Err(invalid());
    }
    Ok(codes)
}

fn story3147_loot_catalog(level: u8) -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<StoryLootCatalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            crate::story3147_catalog::validate_story3147_source_catalog()?;
            verified_story_loot_catalog(
                include_bytes!("../resources/native-entry/story3147-combat-catalog.json"),
                6,
                3147,
                &[StoryLootLevelExpectation {
                    level: 8,
                    gear: 261,
                    stacks: 3,
                    items: 279,
                    world_materials: 6,
                    independent: 1,
                    book_sources: 1,
                    book_pools: 1,
                }],
                story3147_loot_monsters,
            )
        })
        .as_ref()
        .map_err(|error| *error)?;
    data.levels
        .iter()
        .find(|entry| entry.level == i32::from(level))
        .ok_or_else(invalid)
}

fn story3147_combat_maps() -> Result<&'static CombatMaps, StoreError> {
    static DATA: OnceLock<Result<CombatMaps, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3147_room::validate_story3147_room_resource()?;
        let maps: CombatMaps = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3147-room-resource.json"
        ))
        .map_err(|_| invalid())?;
        if maps.maps.len() != 6 {
            return Err(invalid());
        }
        Ok(maps)
    })
    .as_ref()
    .map_err(|error| *error)
}

fn story3148_loot_monsters(level: u8) -> Result<BTreeSet<u32>, StoreError> {
    if level != 11 {
        return Err(invalid());
    }
    crate::story3148_combat::monster_codes(level)
}

fn story3148_loot_catalog(level: u8) -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<StoryLootCatalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            crate::story3148_catalog::validate_story3148_source_catalog()?;
            verified_story_loot_catalog(
                include_bytes!("../resources/native-entry/story3148-combat-catalog.json"),
                9,
                3148,
                &[StoryLootLevelExpectation {
                    level: 11,
                    gear: 173,
                    stacks: 5,
                    items: 194,
                    world_materials: 6,
                    independent: 2,
                    book_sources: 1,
                    book_pools: 1,
                }],
                story3148_loot_monsters,
            )
        })
        .as_ref()
        .map_err(|error| *error)?;
    data.levels
        .iter()
        .find(|entry| entry.level == i32::from(level))
        .ok_or_else(invalid)
}

fn story3148_combat_maps() -> Result<&'static CombatMaps, StoreError> {
    static DATA: OnceLock<Result<CombatMaps, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3148_room::validate_story3148_room_resource()?;
        let maps: CombatMaps = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3148-room-resource.json"
        ))
        .map_err(|_| invalid())?;
        if maps.maps.len() != 6 {
            return Err(invalid());
        }
        Ok(maps)
    })
    .as_ref()
    .map_err(|error| *error)
}

fn story3149_loot_monsters(level: u8) -> Result<BTreeSet<u32>, StoreError> {
    if level != 13 {
        return Err(invalid());
    }
    crate::story3149_combat::monster_codes(level)
}

fn story3149_loot_catalog(level: u8) -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<StoryLootCatalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            crate::story3149_catalog::validate_story3149_source_catalog()?;
            verified_story_loot_catalog(
                include_bytes!("../resources/native-entry/story3149-combat-catalog.json"),
                7,
                3149,
                &[StoryLootLevelExpectation {
                    level: 13,
                    gear: 357,
                    stacks: 6,
                    items: 379,
                    world_materials: 6,
                    independent: 2,
                    book_sources: 1,
                    book_pools: 1,
                }],
                story3149_loot_monsters,
            )
        })
        .as_ref()
        .map_err(|error| *error)?;
    data.levels
        .iter()
        .find(|entry| entry.level == i32::from(level))
        .ok_or_else(invalid)
}

fn story3149_combat_maps() -> Result<&'static CombatMaps, StoreError> {
    static DATA: OnceLock<Result<CombatMaps, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3149_room::validate_story3149_room_resource()?;
        let maps: CombatMaps = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3149-room-resource.json"
        ))
        .map_err(|_| invalid())?;
        if maps.maps.len() != 6 {
            return Err(invalid());
        }
        Ok(maps)
    })
    .as_ref()
    .map_err(|error| *error)
}

/// Read-only verification of the independently generated source artifact.
/// This never admits a route, selects a real actor, rolls or grants loot,
/// or starts a combat/settlement action.
pub fn validate_story3146_combat_catalog() -> Result<(), StoreError> {
    story3146_loot_catalog(5).map(|_| ())
}
/// Independent canonical layout for the explicitly supported 3146 combat
/// route. The actual frozen provider and room-source validation must both
/// succeed before this internal read-only authority is available.
pub(crate) fn story3146_layout()
-> Result<&'static crate::ordinary3_entry::Ordinary3Layout, StoreError> {
    static LAYOUT: OnceLock<Result<crate::ordinary3_entry::Ordinary3Layout, StoreError>> =
        OnceLock::new();
    LAYOUT
        .get_or_init(|| {
            validate_story3146_combat_catalog()?;
            let source = crate::ordinary3_room::metadata()?;
            let route = source["Layouts"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .find(|route| route["Layout"]["Quest"] == 3146)
                .ok_or_else(invalid)?;
            serde_json::from_value(route["Layout"].clone()).map_err(|_| invalid())
        })
        .as_ref()
        .map_err(|error| *error)
}

/// Only the original eligible enemy placements of a room in that layout.
pub(crate) fn story3146_enemy_ids(
    map_id: u32,
) -> Result<std::collections::BTreeSet<u32>, StoreError> {
    if !story3146_layout()?
        .rooms
        .iter()
        .any(|cell| cell.id == map_id)
    {
        return Err(invalid());
    }
    let map = maps(3)?
        .maps
        .iter()
        .find(|entry| entry.map == map_id)
        .ok_or_else(invalid)?;
    Ok(map
        .actors
        .iter()
        .filter(|actor| !actor.friend && actor.special == 0 && matches!(actor.kind, 0 | 3))
        .map(|actor| actor.id)
        .collect())
}
pub fn combat_metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/ordinary3-combat-catalog.json"
    ))
    .map_err(|_| invalid())
}
#[derive(Clone, Copy)]
pub struct LootContext {
    pub dungeon: u32,
    pub map: u32,
    pub actor: u32,
    pub level: i32,
    pub kind: i32,
    pub difficulty: i32,
    pub members: i32,
    pub monster: u32,
    pub allow_items: bool,
    pub equipment_percent: i32,
    pub world_percent: i32,
}
fn category(
    data: &Catalog,
    context: &LootContext,
    category: usize,
    random: &mut impl LootRandom,
) -> Result<bool, StoreError> {
    let mut probability = f64::from(data.rules.rates[category + 2])
        * data.rules.r#type[category * 4 + context.kind.clamp(0, 3) as usize]
        * data.rules.difficulty[category * 5 + context.difficulty.clamp(0, 4) as usize]
        * data.rules.party[category * 4 + (context.members.clamp(1, 4) - 1) as usize];
    if category == 2 && context.equipment_percent != 100 {
        probability = (probability * f64::from(context.equipment_percent) / 100.0).min(10000.0);
    }
    Ok((draw(random, DrawKind::NextMax, 0, 10000)? as f64) < probability.floor())
}
fn rarity(data: &Catalog, random: &mut impl LootRandom) -> Result<i32, StoreError> {
    let value = draw(random, DrawKind::NextRange, 1, 1000001)?;
    Ok(data
        .rules
        .rarity
        .iter()
        .position(|limit| value <= i64::from(*limit))
        .map_or(-1, |i| i as i32))
}
fn stack(
    data: &Catalog,
    rows: &[&[i32; 3]],
    random: &mut impl LootRandom,
) -> Result<i64, StoreError> {
    let weight = |item: i32| {
        data.stack_weights
            .iter()
            .find(|row| row.item == item)
            .map_or(0, |row| row.weight)
    };
    if rows.first().is_some_and(|r| r[2] == 0) {
        let total = rows.iter().try_fold(0i32, |total, row| {
            total.checked_add(weight(row[0])).ok_or_else(invalid)
        })?;
        if total > 0 && rows.iter().all(|r| weight(r[0]) > 0) {
            let mut value = draw(random, DrawKind::NextMax, 0, i64::from(total))?;
            for row in rows {
                value -= i64::from(weight(row[0]));
                if value < 0 {
                    return Ok(i64::from(row[0]));
                }
            }
            return Err(invalid());
        }
    }
    let index = usize::try_from(draw(random, DrawKind::NextMax, 0, rows.len() as i64)?)
        .map_err(|_| invalid())?;
    Ok(i64::from(rows[index][0]))
}
/// Exact source category order, weighted draws, world rows, independent cards,
/// and book provider. The pinned six-room placements all have monster level 5.
pub fn roll_loot(
    context: &LootContext,
    random: &mut impl LootRandom,
) -> Result<Vec<LootItem>, StoreError> {
    if context.equipment_percent < 0 || context.world_percent < 0 {
        return Err(invalid());
    }
    // These ordinary Anton placements have no C# independent rows and
    // do not use the story drop table. Do not substitute a raid reward.
    if crate::ordinary_catalog::hunt_layout(context.dungeon).is_some() {
        if context.difficulty != 2
            || crate::ordinary_catalog::monster_level(context.dungeon).map(i32::from)
                != Some(context.level)
            || !source_placement(context)?
        {
            return Err(invalid());
        }
        return Ok(Vec::new());
    }
    if context.dungeon == 10 && !map10_source_placement(context)? {
        return Err(invalid());
    }
    let data = loot_catalog(context.dungeon, context.level)?;
    let world_pool = crate::campaign86::single_awakening()
        && (1..=101).contains(&context.level)
        && crate::ordinary_catalog::native_ordinary(context.dungeon);
    roll_loot_data_for(data, context, random, world_pool)
}
// The growth pack has both difficulties and uses the same base placements.
// Quest 3163/3164 belongs to the separate tower, never to this provider.
fn map10_source_placement(context: &LootContext) -> Result<bool, StoreError> {
    if context.dungeon != 10
        || context.level != 20
        || if crate::campaign86::k_profile() {
            !(0..=1).contains(&context.difficulty) || !(1..=4).contains(&context.members)
        } else {
            context.difficulty != 0 || context.members != 1
        }
    {
        return Ok(false);
    }
    source_placement(context)
}
fn source_placement(context: &LootContext) -> Result<bool, StoreError> {
    Ok(maps(context.dungeon)?
        .maps
        .iter()
        .find(|map| map.map == context.map)
        .is_some_and(|map| {
            map.actors.iter().any(|actor| {
                actor.id == context.actor
                    && actor.code == context.monster
                    && i32::from(actor.kind) == context.kind
                    && i32::from(actor.level) == context.level
                    && !actor.friend
                    && actor.special == 0
            })
        }))
}
fn roll_loot_data(
    data: &Catalog,
    context: &LootContext,
    random: &mut impl LootRandom,
) -> Result<Vec<LootItem>, StoreError> {
    roll_loot_data_for(data, context, random, false)
}
fn roll_loot_data_for(
    data: &Catalog,
    context: &LootContext,
    random: &mut impl LootRandom,
    world_pool: bool,
) -> Result<Vec<LootItem>, StoreError> {
    let rules = &data.rules;
    let mut loot = Vec::new();
    let min = 1.max(context.level - rules.range[1]);
    let end = context.level + rules.range[2];
    if category(data, context, 0, random)? {
        let gold = rules.gold;
        let delta = draw(
            random,
            DrawKind::NextRange,
            i64::from(-gold[2]),
            i64::from(gold[2]) + 1,
        )?;
        let count = (i64::from(gold[1]) * (100 + delta) / 100).max(1);
        loot.push(LootItem { item: 0, count });
    }
    if !context.allow_items {
        return Ok(loot);
    }
    if category(data, context, 1, random)? {
        let rarity = rarity(data, random)?;
        let pool = rules
            .stacks
            .iter()
            .filter(|r| r[1] >= min && r[1] < end)
            .collect::<Vec<_>>();
        let mut matches = pool
            .iter()
            .copied()
            .filter(|r| r[2] == rarity)
            .collect::<Vec<_>>();
        if matches.is_empty() {
            matches = pool.iter().copied().filter(|r| r[2] == 0).collect();
        }
        if !matches.is_empty() {
            loot.push(LootItem {
                item: stack(data, &matches, random)?,
                count: 1,
            });
        }
    }
    if category(data, context, 2, random)? {
        let rarity = rarity(data, random)?;
        let pool = rules
            .gear
            .iter()
            .filter(|r| r[3] == rarity && r[1] >= min && r[1] < end)
            .collect::<Vec<_>>();
        let total = pool.iter().try_fold(0i64, |total, row| {
            total.checked_add(i64::from(row[4])).ok_or_else(invalid)
        })?;
        if total > 0 {
            let mut value = draw(random, DrawKind::NextInt64, 0, total)?;
            for row in pool {
                value -= i64::from(row[4]);
                if value < 0 {
                    loot.push(LootItem {
                        item: i64::from(row[0]),
                        count: 1,
                    });
                    break;
                }
            }
        }
    }
    let eligible = data
        .world_materials
        .iter()
        .filter(|world| (world.min..=world.max).contains(&context.level));
    if world_pool {
        crate::campaign86::expedition::append_material(
            context.level,
            context.world_percent,
            eligible.map(|w| (w.item, w.rate)),
            random,
            &mut loot,
        )?;
    } else {
        for world in eligible {
            let rate = (i64::from(world.rate) * i64::from(context.world_percent) / 100).min(10000);
            if draw(random, DrawKind::NextMax, 0, 10000)? < rate {
                loot.push(LootItem {
                    item: world.item,
                    count: 1,
                });
            }
        }
    }
    if let Some(source) = data
        .independent
        .iter()
        .find(|source| source.monster == context.monster)
    {
        for row in &source.rows {
            let rate = match context.difficulty {
                0 => row.r0,
                1 => row.r1,
                2 => row.r2,
                3 => row.r3,
                4 => row.r4,
                _ => 0,
            };
            if rate > 0 && draw(random, DrawKind::NextMax, 0, 1000000)? < i64::from(rate) {
                loot.push(LootItem {
                    item: row.id,
                    count: 1,
                });
            }
        }
    }
    // Story stone drops belong to the exact verified source boss placement
    // and difficulty, not every monster with the same code or level.
    if let Some(source) = data.story_stones.iter().find(|source| {
        source.map == context.map
            && source.actor == context.actor
            && source.monster == context.monster
            && source.difficulty == context.difficulty
    }) {
        for rule in &source.rows {
            if loot.len() >= usize::from(u8::MAX) || loot.iter().any(|item| item.item == rule.item)
            {
                continue;
            }
            if draw(random, DrawKind::NextMax, 0, 1_000_000)? < rule.rate {
                loot.push(LootItem {
                    item: rule.item,
                    count: rule.count,
                });
            }
        }
    }
    if let Some(source) = data
        .books
        .sources
        .iter()
        .find(|source| source.monster == context.monster)
    {
        for row in &source.rows {
            if draw(random, DrawKind::NextMax, 0, 1000000)? >= i64::from(row.rate) {
                continue;
            }
            let pool = data
                .books
                .pools
                .iter()
                .find(|pool| pool.id == row.pool)
                .ok_or_else(invalid)?;
            let mut value = draw(random, DrawKind::NextMax, 0, i64::from(pool.total))?;
            for choice in &pool.choices {
                value -= i64::from(choice.weight);
                if value < 0 {
                    loot.push(LootItem {
                        item: choice.item,
                        count: 1,
                    });
                    break;
                }
            }
        }
    }
    Ok(loot)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Monster {
    id: u32,
    code: u32,
    level: u8,
    kind: u8,
    special: u8,
    friend: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombatMap {
    map: u32,
    room_monster_count: i32,
    boss_room: bool,
    actors: Vec<Monster>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombatMaps {
    maps: Vec<CombatMap>,
}
fn story3150_event_maps() -> &'static CombatMaps {
    static DATA: OnceLock<CombatMaps> = OnceLock::new();
    DATA.get_or_init(|| {
        let source_map = |map, count, actors: &[(u32, u32)]| CombatMap {
            map,
            room_monster_count: count,
            boss_room: false,
            actors: actors
                .iter()
                .map(|&(id, code)| Monster {
                    id,
                    code,
                    level: 15,
                    kind: 0,
                    special: 0,
                    friend: false,
                })
                .collect(),
        };
        // #531/#538/#543 actual fixed fd72 original placements.
        CombatMaps {
            maps: vec![
                source_map(
                    76172,
                    5,
                    &[(404, 4), (405, 4), (406, 4), (407, 7), (408, 7)],
                ),
                source_map(
                    76173,
                    6,
                    &[
                        (409, 13),
                        (410, 11),
                        (411, 11),
                        (412, 11),
                        (413, 13),
                        (414, 11),
                    ],
                ),
                source_map(
                    76174,
                    8,
                    &[
                        (415, 5002),
                        (416, 5002),
                        (417, 5003),
                        (418, 5002),
                        (419, 7),
                        (420, 7),
                        (421, 7),
                        (422, 13),
                    ],
                ),
                CombatMap {
                    map: 76175,
                    room_monster_count: 6,
                    boss_room: false,
                    actors: [
                        (423, 7, 15),
                        (424, 7, 15),
                        (425, 4, 15),
                        (426, 12, 14),
                        (427, 4, 15),
                        (428, 7, 15),
                    ]
                    .into_iter()
                    .map(|(id, code, level)| Monster {
                        id,
                        code,
                        level,
                        kind: 0,
                        special: 0,
                        friend: false,
                    })
                    .collect(),
                },
                CombatMap {
                    map: 76176,
                    room_monster_count: 1,
                    boss_room: true,
                    actors: vec![Monster {
                        id: 429,
                        code: 62523,
                        level: 15,
                        kind: 3,
                        special: 0,
                        friend: false,
                    }],
                },
            ],
        }
    })
}
fn maps(dungeon: u32) -> Result<&'static CombatMaps, StoreError> {
    if dungeon == 10 {
        static DATA: OnceLock<Result<CombatMaps, StoreError>> = OnceLock::new();
        return DATA
            .get_or_init(|| {
                use sha2::{Digest, Sha256};
                crate::sky_castle_base_resource::combat_content()?;
                let raw =
                    include_bytes!("../resources/native-entry/sky-castle-base10-content.json");
                if raw.len() != 10023
                    || format!("{:x}", Sha256::digest(raw))
                        != "866cf20a4ecea11d5def974febcecffcbdfa3849fcf16933580ebfda5a267442"
                {
                    return Err(invalid());
                }
                let data: CombatMaps = serde_json::from_slice(raw).map_err(|_| invalid())?;
                if data.maps.len() != 8
                    || data.maps.iter().map(|map| map.actors.len()).sum::<usize>() != 78
                    || data.maps.iter().filter(|map| map.boss_room).count() != 1
                    || data.maps.iter().any(|map| {
                        map.actors.iter().any(|actor| {
                            actor.level != 20
                                || actor.friend
                                || actor.special != 0
                                || !matches!(actor.kind, 0 | 3)
                        })
                    })
                {
                    return Err(invalid());
                }
                Ok(data)
            })
            .as_ref()
            .map_err(|error| *error);
    }
    if let Some((index, route)) = crate::ordinary_catalog::additional(dungeon) {
        static DATA_EXTRA: [OnceLock<Result<CombatMaps, StoreError>>;
            crate::ordinary_catalog::ADDITIONAL_COUNT] =
            [const { OnceLock::new() }; crate::ordinary_catalog::ADDITIONAL_COUNT];
        return DATA_EXTRA[index]
            .get_or_init(|| serde_json::from_slice(route.metadata).map_err(|_| invalid()))
            .as_ref()
            .map_err(|error| *error);
    }
    if dungeon != 3 {
        return Err(invalid());
    }
    static DATA: OnceLock<Result<CombatMaps, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-room-catalog.json"
        ))
        .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
pub struct OrdinaryCombatContext<'a> {
    pub runtime: &'a RoomRuntime,
    pub current_owner: bool,
    /// Original Activities.Enabled(2520). New kills need its account planner
    /// when enabled; absence of recommended-map status does not suppress it.
    pub battle_pass_open: bool,
    pub now: i64,
    pub wear: CombatEntropy,
    pub equipment_percent: i32,
    pub world_percent: i32,
}
pub type OrdinaryCombatPlan = TutorialCombatPlan;
/// Initial complete scope is the ordinary six-room route with no active quest
/// objectives. Story mazes and quest reward callbacks own separate plans.
pub(crate) fn ordinary_quest_scope(dungeon: u32, quests: &[u32]) -> bool {
    (dungeon == 61086 && crate::campaign86::t_profile()) || quests.is_empty()
        // CN100 auto-accepts dailies in Black Fog and Energy. Both remain
        // active on return to town, including when visiting another district.
        || (crate::campaign86::k_profile()
            && quests.iter().all(|id| matches!(*id, 13050 | 13053 | 2683 | 10019)))
        || crate::ordinary_catalog::district(dungeon)
            .is_some_and(|district| quests.iter().all(|id| *id == district.auto_quest))
}

/// Return only the original normal/boss placement after the combat planner
/// has established a new confirmed room kill. Never use arbitrary item/body
/// fields as quest credit.
pub(crate) fn district_hunt_target(
    runtime: &RoomRuntime,
    actor: u32,
) -> Result<Option<(u32, bool)>, StoreError> {
    if crate::ordinary_catalog::district(runtime.dungeon_id).is_none() {
        return Ok(None);
    }
    Ok(maps(runtime.dungeon_id)?
        .maps
        .iter()
        .find(|map| map.map == runtime.map_id)
        .and_then(|map| {
            map.actors.iter().find(|monster| {
                monster.id == actor
                    && !monster.friend
                    && monster.special == 0
                    && matches!(monster.kind, 0 | 3)
            })
        })
        .map(|monster| (monster.code, monster.kind == 3)))
}

pub fn combat_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
) -> Result<bool, StoreError> {
    if runtime.campaign86 {
        let Some(persisted) = snapshot
            .characters
            .iter()
            .find(|c| c.id == row.id && c.account_id == row.account_id)
        else {
            return Ok(false);
        };
        return Ok(snapshot.account.id == row.account_id
            && runtime.dungeon_entered_at_ticks > 0
            && runtime.pending_room.is_none()
            && crate::campaign86::boss(runtime)?
            && (row == persisted
                || crate::selection_switch::source_selected_runtime(snapshot, persisted)?
                    == *row)
            && (runtime.handed_in_this_clear(persisted)?
                || crate::quests::accepted_ids(&persisted.state()?)?
                    .contains(&runtime.siroco_chain_quest)
                    && runtime
                        .accepted_quests
                        .contains(&runtime.siroco_chain_quest)
                    && crate::quests::accepted_ids(&row.state()?)?
                        .contains(&runtime.siroco_chain_quest))
            && snapshot
                .globals
                .get("DevilServices")
                .and_then(|v| v.get(&row.account_id))
                .is_none_or(Value::is_null));
    }
    Ok(crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
        && runtime.active_dungeon_route.is_none()
        && runtime.siroco_chain_quest == 0
        && ordinary_quest_scope(runtime.dungeon_id, &runtime.accepted_quests)
        && ordinary_quest_scope(
            runtime.dungeon_id,
            &crate::quests::accepted_ids(&row.state()?)?,
        )
        && snapshot
            .globals
            .get("DevilServices")
            .and_then(|v| v.get(&row.account_id))
            .is_none_or(Value::is_null)
        && crate::ordinary_catalog::base_map(runtime.dungeon_id, runtime.map_id)?
        && maps(runtime.dungeon_id)?
            .maps
            .iter()
            .any(|r| r.map == runtime.map_id))
}
fn entry_packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
// The source-tested normal death form is distinct from a passive-object
// report. This shape check provides no owner, actor or terminal authority.
fn story3146_terminal_report_shape(body: &[u8]) -> bool {
    body.len() == 38 && body.last() == Some(&0)
}

fn confirmed_death_replay(actor: u16) -> EntryPacket {
    let mut replay = actor.to_le_bytes().to_vec();
    replay.extend([0, 0, 0, 0, 255, 0, 0]);
    entry_packet(0, 38, replay)
}
fn ground_death(
    data: &Catalog,
    actor: u16,
    drops: &[RoomGroundDrop],
) -> Result<Vec<u8>, StoreError> {
    encode_ground_death(actor, drops, |item| {
        if crate::campaign86::expedition::active(item) {
            return Some(0);
        }
        data.items
            .iter()
            .find(|i| i.item == item)
            .map(|i| i.durability)
    })
}
pub(crate) fn encode_ground_death(
    actor: u16,
    drops: &[RoomGroundDrop],
    durability: impl Fn(i64) -> Option<u16>,
) -> Result<Vec<u8>, StoreError> {
    let mut body = actor.to_le_bytes().to_vec();
    body.extend(
        u16::try_from(drops.len())
            .map_err(|_| invalid())?
            .to_le_bytes(),
    );
    for drop in drops {
        body.extend(drop.key.to_le_bytes());
        let mut row = vec![0; 153];
        row[..2].copy_from_slice(&drop.scene.to_le_bytes());
        row[2..6].copy_from_slice(
            &u32::try_from(drop.item)
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        row[6..10].copy_from_slice(
            &u32::try_from(drop.count)
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        let maximum = if drop.item == 0 {
            0
        } else {
            durability(drop.item).ok_or_else(invalid)?
        };
        row[11..13].copy_from_slice(&maximum.to_le_bytes());
        body.extend(row);
        body.extend([255, 255, 0, 0]);
    }
    body.extend([0, 0, 255, 0, 0]);
    Ok(body)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum CombatRoute {
    Base,
    Story3145,
    Story3146,
    Story3147,
    Story3148,
    Story3149,
    Story3150OneEvent,
}
fn plan39_core(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    route: CombatRoute,
    roll: impl FnOnce(&Monster) -> Result<Vec<LootItem>, StoreError>,
) -> Result<OrdinaryCombatPlan, StoreError> {
    let runtime = context.runtime;
    let mut out = TutorialCombatPlan {
        globals: snapshot.globals.clone(),
        character: row.clone(),
        runtime: runtime.clone(),
        packets: vec![],
        last_mastery_experience: None,
    };
    if !context.current_owner {
        out.packets.push(entry_packet(1, 39, vec![0, 20, 0]));
        return Ok(out);
    }
    if runtime.phase != "Dungeon" || body.len() < 4 {
        return Ok(out);
    }
    let story = route != CombatRoute::Base;
    let story_scope = match route {
        CombatRoute::Base => true,
        CombatRoute::Story3145 => {
            crate::story3145_combat::route_supported(snapshot, row, runtime, context.current_owner)?
        }
        CombatRoute::Story3146 => {
            crate::story3146_combat::route_supported(snapshot, row, runtime, context.current_owner)?
        }
        CombatRoute::Story3147 => {
            crate::story3147_combat::route_supported(snapshot, row, runtime, context.current_owner)?
        }
        CombatRoute::Story3148 => {
            crate::story3148_combat::route_supported(snapshot, row, runtime, context.current_owner)?
        }
        CombatRoute::Story3149 => {
            crate::story3149_combat::route_supported(snapshot, row, runtime, context.current_owner)?
        }
        CombatRoute::Story3150OneEvent => crate::story3150_entry::event_request_scope(
            snapshot,
            row,
            runtime,
            body,
            context.now,
            context.current_owner,
        )?,
    };
    if !story_scope {
        // Original C39 confirms a current map's already processed actor
        // before rejecting a new death in settlement. Only the legitimate
        // retained terminal witness for this exact story can use the
        // separate zero-loot replay; normal combat scope remains unchanged.
        if matches!(
            route,
            CombatRoute::Story3146
                | CombatRoute::Story3147
                | CombatRoute::Story3148
                | CombatRoute::Story3149
        ) {
            let actor = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
            let replay = match route {
                CombatRoute::Story3146 if story3146_terminal_report_shape(body) => {
                    crate::story3146_combat::terminal_replay_supported(
                        snapshot,
                        row,
                        runtime,
                        context.current_owner,
                        actor,
                    )?
                }
                CombatRoute::Story3147 => crate::story3147_combat::terminal_replay_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3148 => crate::story3148_combat::terminal_replay_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3149 => crate::story3149_combat::terminal_replay_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                _ => false,
            };
            if replay {
                out.packets.push(confirmed_death_replay(
                    u16::try_from(actor).map_err(|_| invalid())?,
                ));
                return Ok(out);
            }
        }
        return Err(invalid());
    }
    let actor = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    if actor > u32::from(u16::MAX) {
        return Ok(out);
    }
    if runtime
        .killed_by_map
        .get(&runtime.map_id)
        .is_some_and(|dead| dead.contains(&actor))
    {
        out.packets.push(confirmed_death_replay(actor as u16));
        return Ok(out);
    }
    if !story && !crate::ordinary_catalog::base_map(runtime.dungeon_id, runtime.map_id)? {
        return Err(invalid());
    }
    if !story
        && runtime.hell86.is_some()
        && snapshot.account.id == row.account_id
        && !context.battle_pass_open
        && combat_supported(snapshot, row, runtime)?
        && crate::ordinary_hell::report(
            &mut out.runtime,
            body,
            &mut TrustedLootRandom,
            &mut out.packets,
        )?
    {
        return Ok(out);
    }
    let source_maps = if route == CombatRoute::Story3147 {
        story3147_combat_maps()?
    } else if route == CombatRoute::Story3148 {
        story3148_combat_maps()?
    } else if route == CombatRoute::Story3149 {
        story3149_combat_maps()?
    } else if route == CombatRoute::Story3150OneEvent {
        story3150_event_maps()
    } else {
        maps(runtime.dungeon_id)?
    };
    let map = source_maps
        .maps
        .iter()
        .find(|m| m.map == runtime.map_id)
        .ok_or_else(invalid)?;
    let Some(monster) = map.actors.iter().find(|m| m.id == actor) else {
        return Ok(out);
    };
    if story {
        if context.battle_pass_open
            || context.equipment_percent != 100
            || context.world_percent != 100
            || !match route {
                CombatRoute::Story3145 => crate::story3145_combat::actor_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3146 => crate::story3146_combat::actor_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3147 => crate::story3147_combat::actor_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3148 => crate::story3148_combat::actor_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3149 => crate::story3149_combat::actor_supported(
                    snapshot,
                    row,
                    runtime,
                    context.current_owner,
                    actor,
                )?,
                CombatRoute::Story3150OneEvent => {
                    crate::story3150_entry::current_actor(runtime.map_id, actor)
                        && crate::story3150_entry::event_request_scope(
                            snapshot,
                            row,
                            runtime,
                            body,
                            context.now,
                            context.current_owner,
                        )?
                }
                CombatRoute::Base => false,
            }
        {
            return Err(invalid());
        }
    } else if snapshot.account.id != row.account_id
        || context.battle_pass_open
        || !combat_supported(snapshot, row, runtime)?
        || Some(monster.level) != crate::ordinary_catalog::monster_level(runtime.dungeon_id)
        || monster.special != 0
        || monster.friend
    {
        return Err(invalid());
    }
    let loot = roll(monster)?;
    let mut ground = Vec::new();
    for item in loot {
        // A J hell run grants a single stack on the last wave. Suppress
        // the world roll throughout this run, including later rooms.
        if item.item == crate::campaign86::expedition::ITEM
            && runtime.hell86.is_some()
            && crate::campaign86::j_profile()
        {
            continue;
        }
        if item.item < 0 || item.count <= 0 {
            return Err(invalid());
        }
        let scene = u16::try_from(
            2000usize
                .checked_add(out.runtime.ground_drops.len())
                .ok_or_else(invalid)?,
        )
        .map_err(|_| invalid())?;
        let key = 200000 + u32::from(scene);
        if out.runtime.ground_drops.contains_key(&key) {
            return Err(invalid());
        }
        let drop = RoomGroundDrop {
            key,
            scene,
            item: item.item,
            count: item.count,
            map: runtime.map_id,
            picked: false,
            slot: -1,
            raw: None,
            coin_source: None,
        };
        out.runtime.ground_drops.insert(key, drop.clone());
        ground.push(drop);
    }
    out.runtime.kills = out.runtime.kills.wrapping_add(1);
    out.packets.push(entry_packet(
        0,
        38,
        if !story && crate::ordinary_catalog::anton_hunt(runtime.dungeon_id) {
            if !ground.is_empty() {
                return Err(invalid());
            }
            encode_ground_death(actor as u16, &[], |_| None)?
        } else {
            ground_death(
                match route {
                    CombatRoute::Story3145 => story3145_loot_catalog(monster.level)?,
                    CombatRoute::Story3146 => story3146_loot_catalog(monster.level)?,
                    CombatRoute::Story3147 => story3147_loot_catalog(monster.level)?,
                    CombatRoute::Story3148 => story3148_loot_catalog(monster.level)?,
                    CombatRoute::Story3149 => story3149_loot_catalog(monster.level)?,
                    CombatRoute::Story3150OneEvent => {
                        story3150_actor_catalog(runtime.map_id, monster)?
                    }
                    CombatRoute::Base => {
                        loot_catalog(runtime.dungeon_id, i32::from(monster.level))?
                    }
                },
                actor as u16,
                &ground,
            )?
        },
    ));
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    if story && premium.active(84, context.now) {
        return Err(invalid());
    }
    let mut amount = u64::from(crate::tutorial_combat::monster_experience(
        monster.level,
        row.level,
        runtime.dungeon_difficulty,
    )?)
    .saturating_mul(2)
    .min(u64::from(u32::MAX));
    if amount > 0 && row.level < 100 && premium.active(84, context.now) {
        amount = (amount + amount * 20 / 100).min(u64::from(u32::MAX));
    }
    let amount = crate::premium_reconcile::stage86_xp(row, amount)?;
    if row.level >= 100 {
        out.globals =
            crate::tutorial_combat::credit_capped_experience(snapshot, row, amount, context.now)?;
    } else {
        let total = row.effective_experience()?.saturating_add(amount);
        let level = dof100_domain::native_level_progression::level_for_experience(total);
        out.character = crate::premium_reconcile::grant_growth_experience(row, total, level)?;
    }
    out.packets.push(crate::tutorial_combat::experience_packet(
        &out.character,
        &out.globals,
    )?);
    if out.character.level >= 100 {
        out.last_mastery_experience = Some(crate::tutorial_combat::character_mastery(
            &out.globals,
            &out.character,
        )?);
    }
    if out.character.level > row.level {
        out.packets.push(entry_packet(
            0,
            19,
            crate::skills::skill19_body(
                &out.character,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(context.now),
            )?,
        ));
    }
    out.runtime.room_kills.insert(actor);
    let dead = out.runtime.killed_by_map.entry(runtime.map_id).or_default();
    dead.insert(actor);
    if dead.len() == 1
        && !runtime.player_dead
        && !runtime.settlement_started
        && !runtime.settlement_published
    {
        let (after, packets) =
            crate::tutorial_combat::combat_wear(&out.character, context.wear, context.now)?;
        out.character = after;
        out.packets.extend(packets);
    }
    if !story
        && !out.runtime.settlement_started
        && map.boss_room
        && map.room_monster_count > 0
        && map.actors.iter().all(|m| {
            out.runtime
                .killed_by_map
                .get(&runtime.map_id)
                .is_some_and(|dead| dead.contains(&m.id))
        })
    {
        out.runtime.settlement_started = true;
        if runtime.dungeon_id == 61086 && crate::campaign86::t_profile() {
            out.packets
                .extend(crate::ordinary_catalog::annihilation_reward::clear(
                    snapshot,
                    &mut out.character,
                    &mut out.globals,
                    runtime.dungeon_entered_at_ticks,
                    context.now,
                )?);
        }
        if let Some(info) = crate::ordinary_catalog::anton_progress::clear(
            &mut out.character,
            runtime.dungeon_id,
            context.now,
        )? {
            out.packets.push(entry_packet(0, 589, info));
        }
        if out.runtime.player_dead {
            out.runtime.player_dead = false;
            let mut alive = row.id.to_le_bytes().to_vec();
            alive.extend([1, 0]);
            out.packets.push(entry_packet(0, 32, alive));
        }
        out.packets.push(entry_packet(0, 31, vec![0]));
    }
    Ok(out)
}
fn ordinary_population(dungeon: u32) -> Result<BTreeSet<(u32, u32)>, StoreError> {
    let level = crate::ordinary_catalog::monster_level(dungeon).ok_or_else(invalid)?;
    let mut placements = BTreeSet::new();
    for room in &maps(dungeon)?.maps {
        if !crate::ordinary_catalog::base_map(dungeon, room.map)? {
            continue;
        }
        for monster in &room.actors {
            if !monster.friend && monster.special == 0 && monster.level == level {
                placements.insert((room.map, monster.id));
            }
        }
    }
    Ok(placements)
}

// plan39_core has already rejected replays, summons and unknown actors.
// Only count static placements of the admitted base map, including side
// rooms. Each award is a single pickup, just like the original PVF row.
fn ordinary_payout(
    rt: &RoomRuntime,
    actor: u32,
    loot: &mut Vec<LootItem>,
) -> Result<(), StoreError> {
    use crate::campaign86::expedition::{ITEM, active, ordinary_share};
    if !active(ITEM)
        || rt.hell86.is_some()
        || rt.campaign86
        || !crate::ordinary_catalog::native_ordinary(rt.dungeon_id)
        || crate::ordinary_catalog::anton_hunt(rt.dungeon_id)
    {
        return Ok(());
    }
    let placements = ordinary_population(rt.dungeon_id)?;
    let Some(index) = placements.iter().position(|&key| key == (rt.map_id, actor)) else {
        return Ok(());
    };
    let digest = Sha256::new()
        .chain_update(rt.dungeon_entered_at_ticks.to_le_bytes())
        .chain_update(rt.dungeon_id.to_le_bytes())
        .finalize();
    let phase = u64::from_le_bytes(digest[..8].try_into().map_err(|_| invalid())?);
    for _ in 0..ordinary_share(placements.len(), index, phase) {
        loot.push(LootItem {
            item: ITEM,
            count: 1,
        });
    }
    Ok(())
}

pub fn plan39(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(snapshot, row, body, context, CombatRoute::Base, |monster| {
        let mut loot = roll_loot(
            &LootContext {
                dungeon: context.runtime.dungeon_id,
                map: context.runtime.map_id,
                actor: monster.id,
                level: i32::from(monster.level),
                kind: i32::from(monster.kind),
                difficulty: i32::from(context.runtime.dungeon_difficulty),
                members: 1,
                monster: monster.code,
                allow_items: true,
                equipment_percent: context.equipment_percent,
                world_percent: context.world_percent,
            },
            random,
        )?;
        if context.world_percent > 0 {
            ordinary_payout(context.runtime, monster.id, &mut loot)?;
        }
        Ok(loot)
    })
}
/// A host adapter can supply an already rolled structured outcome. This is
/// useful for checking an unseeded original dispatcher independently of the
/// separately verified probability/draw component; it accepts no wire bytes.
/// The host calls this only after its normal authenticated ordinary route
/// dispatch selected the exact natural story. Production owns all entropy.
pub(crate) fn plan39_story3145(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(
        snapshot,
        row,
        body,
        context,
        CombatRoute::Story3145,
        |monster| {
            let data = story3145_loot_catalog(monster.level)?;
            if !data.monsters.contains(&monster.code) {
                return Err(invalid());
            }
            roll_loot_data(
                data,
                &LootContext {
                    dungeon: 3,
                    map: context.runtime.map_id,
                    actor: monster.id,
                    monster: monster.code,
                    level: i32::from(monster.level),
                    kind: i32::from(monster.kind),
                    difficulty: i32::from(context.runtime.dungeon_difficulty),
                    members: 1,
                    equipment_percent: context.equipment_percent,
                    world_percent: context.world_percent,
                    allow_items: true,
                },
                random,
            )
        },
    )
}

/// Existing ordinary combat stages for the exact independently verified
/// 3146 route. No caller-supplied outcome, no general story admission, and no
/// base-room clear or task completion is added here.
pub(crate) fn plan39_story3146(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(
        snapshot,
        row,
        body,
        context,
        CombatRoute::Story3146,
        |monster| {
            let data = story3146_loot_catalog(monster.level)?;
            if !data.monsters.contains(&monster.code) {
                return Err(invalid());
            }
            roll_loot_data(
                data,
                &LootContext {
                    dungeon: 3,
                    map: context.runtime.map_id,
                    actor: monster.id,
                    monster: monster.code,
                    level: i32::from(monster.level),
                    kind: i32::from(monster.kind),
                    difficulty: i32::from(context.runtime.dungeon_difficulty),
                    members: 1,
                    equipment_percent: context.equipment_percent,
                    world_percent: context.world_percent,
                    allow_items: true,
                },
                random,
            )
        },
    )
}
/// Existing production ordinary kill stages for the exact admitted story.
pub(crate) fn plan39_story3147(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(
        snapshot,
        row,
        body,
        context,
        CombatRoute::Story3147,
        |monster| {
            let data = story3147_loot_catalog(monster.level)?;
            if !data.monsters.contains(&monster.code) {
                return Err(invalid());
            }
            roll_loot_data(
                data,
                &LootContext {
                    dungeon: 6,
                    map: context.runtime.map_id,
                    actor: monster.id,
                    monster: monster.code,
                    level: i32::from(monster.level),
                    kind: i32::from(monster.kind),
                    difficulty: i32::from(context.runtime.dungeon_difficulty),
                    members: 1,
                    equipment_percent: context.equipment_percent,
                    world_percent: context.world_percent,
                    allow_items: true,
                },
                random,
            )
        },
    )
}

/// Existing production ordinary kill stages for the exact admitted story.
pub(crate) fn plan39_story3148(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(
        snapshot,
        row,
        body,
        context,
        CombatRoute::Story3148,
        |monster| {
            let data = story3148_loot_catalog(monster.level)?;
            if !data.monsters.contains(&monster.code) {
                return Err(invalid());
            }
            roll_loot_data(
                data,
                &LootContext {
                    dungeon: 9,
                    map: context.runtime.map_id,
                    actor: monster.id,
                    monster: monster.code,
                    level: i32::from(monster.level),
                    kind: i32::from(monster.kind),
                    difficulty: i32::from(context.runtime.dungeon_difficulty),
                    members: 1,
                    equipment_percent: context.equipment_percent,
                    world_percent: context.world_percent,
                    allow_items: true,
                },
                random,
            )
        },
    )
}

/// Existing production ordinary kill stages for the exact admitted story.
pub(crate) fn plan39_story3149(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(
        snapshot,
        row,
        body,
        context,
        CombatRoute::Story3149,
        |monster| {
            let data = story3149_loot_catalog(monster.level)?;
            if !data.monsters.contains(&monster.code) {
                return Err(invalid());
            }
            roll_loot_data(
                data,
                &LootContext {
                    dungeon: 7,
                    map: context.runtime.map_id,
                    actor: monster.id,
                    monster: monster.code,
                    level: i32::from(monster.level),
                    kind: i32::from(monster.kind),
                    difficulty: i32::from(context.runtime.dungeon_difficulty),
                    members: 1,
                    equipment_percent: context.equipment_percent,
                    world_percent: context.world_percent,
                    allow_items: true,
                },
                random,
            )
        },
    )
}

fn story3150_actor_catalog(map: u32, monster: &Monster) -> Result<&'static Catalog, StoreError> {
    match (map, monster.id, monster.code, monster.level, monster.kind) {
        (76175, 426, 12, 14, 0) | (76176, 429, 62523, 15, 3) => {
            story3150_terminal_catalog(map, monster.code, monster.level, monster.kind)
        }
        (76172, 404..=406, 4, 15, 0)
        | (76172, 407..=408, 7, 15, 0)
        | (76173, 409 | 413, 13, 15, 0)
        | (76173, 410..=412 | 414, 11, 15, 0)
        | (76174, 415 | 416 | 418, 5002, 15, 0)
        | (76174, 417, 5003, 15, 0)
        | (76174, 419..=421, 7, 15, 0)
        | (76174, 422, 13, 15, 0)
        | (76175, 423 | 424 | 428, 7, 15, 0)
        | (76175, 425 | 427, 4, 15, 0) => story3150_event_catalog(),
        _ => Err(invalid()),
    }
}

pub(crate) fn plan39_story3150_one_event(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(
        snapshot,
        row,
        body,
        context,
        CombatRoute::Story3150OneEvent,
        |monster| {
            // #531/#538/#543 prove the exact source provider for each original placement.
            if !matches!(
                (
                    context.runtime.map_id,
                    monster.id,
                    monster.code,
                    monster.level,
                    monster.kind
                ),
                (76172, 404..=406, 4, 15, 0)
                    | (76172, 407..=408, 7, 15, 0)
                    | (76173, 409 | 413, 13, 15, 0)
                    | (76173, 410..=412 | 414, 11, 15, 0)
                    | (76174, 415 | 416 | 418, 5002, 15, 0)
                    | (76174, 417, 5003, 15, 0)
                    | (76174, 419..=421, 7, 15, 0)
                    | (76174, 422, 13, 15, 0)
                    | (76175, 423 | 424 | 428, 7, 15, 0)
                    | (76175, 425 | 427, 4, 15, 0)
                    | (76175, 426, 12, 14, 0)
                    | (76176, 429, 62523, 15, 3)
            ) {
                return Err(invalid());
            }
            roll_loot_data(
                story3150_actor_catalog(context.runtime.map_id, monster)?,
                &LootContext {
                    dungeon: 8,
                    map: context.runtime.map_id,
                    actor: monster.id,
                    monster: monster.code,
                    level: i32::from(monster.level),
                    kind: i32::from(monster.kind),
                    difficulty: 0,
                    members: 1,
                    equipment_percent: 100,
                    world_percent: 100,
                    allow_items: true,
                },
                random,
            )
        },
    )
}

pub fn plan39_with_outcome(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    loot: &[LootItem],
) -> Result<OrdinaryCombatPlan, StoreError> {
    plan39_core(snapshot, row, body, context, CombatRoute::Base, |_| {
        Ok(loot.to_vec())
    })
}

#[cfg(test)]
mod story3145_catalog_tests {
    use super::*;

    #[test]
    fn exact_original_story_levels_and_reject_unlisted_level() {
        let three = story3145_loot_catalog(3).unwrap();
        let five = story3145_loot_catalog(5).unwrap();
        assert_eq!(
            (
                three.level,
                three.rules.gear.len(),
                three.rules.stacks.len()
            ),
            (3, 217, 986)
        );
        assert_eq!(
            (five.level, five.rules.gear.len(), five.rules.stacks.len()),
            (5, 192, 2)
        );
        assert!(!three.story_drop_without_accepted && !five.story_drop_without_accepted);
        assert!(story3145_loot_catalog(4).is_err());
    }
}

#[cfg(test)]
mod story3146_catalog_tests {
    use super::*;

    #[test]
    fn terminal_replay_shape_matches_only_observed_normal_form() {
        assert!(story3146_terminal_report_shape(&[0; 38]));
        assert!(!story3146_terminal_report_shape(&[0; 4]));
        assert!(!story3146_terminal_report_shape(&[0; 37]));
        assert!(!story3146_terminal_report_shape(&[0; 39]));
        assert!(!story3146_terminal_report_shape(&[0; 70]));
        let mut other = [0; 38];
        other[37] = 1;
        assert!(!story3146_terminal_report_shape(&other));
    }

    #[test]
    fn actual_fixed_source_catalog_matches_original_story_placement_scope() {
        assert!(validate_story3146_combat_catalog().is_ok());
        assert_eq!(
            story3146_loot_monsters(5).map(|monsters| monsters.len()),
            Ok(8)
        );
        assert!(story3146_loot_catalog(3).is_err());
        assert!(story3146_loot_catalog(4).is_err());
        assert!(story3146_loot_monsters(4).is_err());
    }
}

#[cfg(test)]
mod story3147_combat_catalog_tests {
    use super::*;
    #[test]
    fn confirmed_replay_packet_is_original_zero_loot_only() {
        let layout = crate::story3147_room::layout().unwrap();
        let actor = *crate::story3147_room::enemy_ids(layout.target)
            .unwrap()
            .iter()
            .next()
            .unwrap();
        let actor = u16::try_from(actor).unwrap();
        let packet = confirmed_death_replay(actor);
        let mut expected = actor.to_le_bytes().to_vec();
        expected.extend([0, 0, 0, 0, 255, 0, 0]);
        assert_eq!((packet.class, packet.opcode), (0, 38));
        assert_eq!(packet.body, expected);
        assert!(!packet.compressed);
    }

    #[test]
    fn exact_original_story_level_eight_provider_and_room_metadata() {
        assert!(story3147_loot_catalog(8).is_ok());
        assert_eq!(story3147_loot_monsters(8).map(|codes| codes.len()), Ok(5));
        assert!(story3147_loot_catalog(5).is_err());
        assert!(story3147_combat_maps().is_ok());
    }
}

#[cfg(test)]
mod story3148_combat_catalog_tests {
    use super::*;
    #[test]
    fn actual_story3148_provider_has_only_its_original_level() {
        assert!(story3148_loot_catalog(11).is_ok());
        assert_eq!(story3148_loot_monsters(11).map(|codes| codes.len()), Ok(7));
        assert!(story3148_loot_catalog(8).is_err());
        assert!(story3148_combat_maps().is_ok());
    }
}
#[cfg(test)]
mod story3149_combat_catalog_tests {
    use super::*;
    #[test]
    fn starter86_ordinary_placement_denominator() {
        for (dungeon, expected) in [(5, 50), (9, 55), (101, 88), (194, 130)] {
            let placements = ordinary_population(dungeon).unwrap();
            assert_eq!(placements.len(), expected);
            if !crate::campaign86::single_awakening() {
                continue;
            }
            let mut rt = RoomRuntime {
                dungeon_id: dungeon,
                dungeon_entered_at_ticks: 321_654_987,
                ..Default::default()
            };
            let mut loot = Vec::new();
            for (map, actor) in placements {
                rt.map_id = map;
                ordinary_payout(&rt, actor, &mut loot).unwrap();
            }
            assert!((7..=8).contains(&loot.len()));
            let clear = loot.clone();
            ordinary_payout(&rt, u32::MAX, &mut loot).unwrap();
            assert_eq!(loot, clear);
        }
    }
    #[test]
    fn actual_story3149_provider_has_only_its_original_level() {
        assert!(story3149_loot_catalog(13).is_ok());
        assert_eq!(story3149_loot_monsters(13).map(|codes| codes.len()), Ok(6));
        assert!(story3149_loot_catalog(8).is_err());
        assert!(story3149_combat_maps().is_ok());
    }
}

#[cfg(test)]
mod sky_castle_base_combat_content_tests {
    use super::*;

    #[test]
    fn current_source_map10_shared_combat_catalog_keeps_exact_base_placements() {
        let provider = loot_catalog(10, 20).unwrap();
        assert_eq!(provider.items.len(), 550);
        assert_eq!(provider.rules.gear.len(), 525);
        assert_eq!(provider.rules.stacks.len(), 4);
        assert!(provider.story_drop_without_accepted && provider.story_stones.is_empty());
        assert!(loot_catalog(10, 19).is_err());
        let maps = maps(10).unwrap();
        let expected = [4, 7, 11, 8, 6, 12, 20, 10];
        let mut actors = 0;
        for (map, count) in maps.maps.iter().zip(expected) {
            assert_eq!(map.actors.len(), count);
            assert_eq!(map.room_monster_count, i32::try_from(count).unwrap());
            for actor in &map.actors {
                assert!(provider.monsters.contains(&actor.code));
                let mut context = LootContext {
                    dungeon: 10,
                    map: map.map,
                    actor: actor.id,
                    level: 20,
                    kind: i32::from(actor.kind),
                    difficulty: 0,
                    members: 1,
                    monster: actor.code,
                    allow_items: true,
                    equipment_percent: 100,
                    world_percent: 100,
                };
                assert!(map10_source_placement(&context).unwrap());
                context.difficulty = 1;
                assert_eq!(
                    map10_source_placement(&context).unwrap(),
                    crate::campaign86::k_profile()
                );
                context.difficulty = 0;
                context.actor = 0;
                assert!(!map10_source_placement(&context).unwrap());
                actors += 1;
            }
        }
        assert_eq!(actors, 78);
        assert_eq!(
            crate::ordinary_catalog::native_ordinary(10),
            crate::campaign86::k_profile()
        );
    }
}
