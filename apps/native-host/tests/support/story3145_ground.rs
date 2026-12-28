//! Narrow local fixture observation, not a production protocol reader.
//! Only this test's already verified current ordinary story placements are used.
use std::collections::BTreeSet;

use dof100_wire::{InventoryRow153, ROW_LENGTH};
use serde_json::Value;

const PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const QUEST: u64 = 3145;

struct Provider {
    items: BTreeSet<u32>,
    amounts: BTreeSet<u32>,
}

impl Provider {
    fn single(item: u32) -> Self {
        Self::items(std::iter::once(item).collect())
    }

    fn items(items: BTreeSet<u32>) -> Self {
        Self {
            items,
            amounts: [1].into_iter().collect(),
        }
    }

    fn allows(&self, item: u32, quantity: u32) -> bool {
        self.items.contains(&item) && self.amounts.contains(&quantity)
    }
}

fn num(value: &Value) -> i64 {
    value.as_i64().expect("fixed catalog integer")
}

fn id(value: &Value) -> u32 {
    u32::try_from(num(value)).expect("fixed catalog identifier")
}

fn entries(value: &Value) -> &[Value] {
    value.as_array().expect("fixed catalog array")
}

fn category(rules: &Value, category: usize, kind: usize) -> bool {
    assert!(kind <= 3);
    let factor = |key: &str, index: usize| rules[key][index].as_f64().expect("fixed original rate");
    let probability = factor("Rates", category + 2)
        * factor("Type", category * 4 + kind)
        * factor("Difficulty", category * 5)
        * factor("Party", category * 4);
    probability.floor() > 0.0
}

fn rarities(rules: &Value) -> Vec<i64> {
    // A rarity is reachable only if the original cumulative threshold
    // actually includes at least one value in the original finite draw.
    let mut upper = 0;
    let mut allowed = Vec::new();
    for (index, value) in entries(&rules["Rarity"]).iter().enumerate() {
        let next = num(value).clamp(0, 1_000_000);
        if next > upper {
            upper = next;
            allowed.push(index as i64);
        }
    }
    if upper < 1_000_000 {
        allowed.push(-1);
    }
    allowed
}

fn provider_slots(catalog: &Value, level: i64, kind: usize, monster: u32) -> Vec<Provider> {
    assert!(
        entries(&catalog["Monsters"])
            .iter()
            .any(|candidate| id(candidate) == monster)
    );
    assert!(entries(&catalog["Independent"]).is_empty());
    assert!(catalog["StoryStones"].is_null() || entries(&catalog["StoryStones"]).is_empty());
    let rules = &catalog["Rules"];
    let min = (level - num(&rules["Range"][1])).max(1);
    let end = level + num(&rules["Range"][2]);
    let possible_rarities = rarities(rules);
    let mut slots = Vec::new();

    if category(rules, 0, kind) {
        let base = num(&rules["Gold"][1]);
        let spread = num(&rules["Gold"][2]);
        assert!(base > 0 && (0..=100).contains(&spread));
        let amounts = (-spread..=spread)
            .map(|delta| u32::try_from((base * (100 + delta) / 100).max(1)).unwrap())
            .collect();
        slots.push(Provider {
            items: [0].into_iter().collect(),
            amounts,
        });
    }
    if category(rules, 1, kind) {
        let pool: Vec<_> = entries(&rules["Stacks"])
            .iter()
            .filter(|row| (min..end).contains(&num(&row[1])))
            .collect();
        let mut items = BTreeSet::new();
        for rarity in &possible_rarities {
            let matched: Vec<_> = pool.iter().filter(|row| num(&row[2]) == *rarity).collect();
            if matched.is_empty() {
                // The original stack fallback is rarity zero. Its weighted
                // branch is used only when every matched candidate has positive
                // weight; otherwise the source selects uniformly, including
                // candidates whose separate weight is zero.
                items.extend(
                    pool.iter()
                        .filter(|row| num(&row[2]) == 0)
                        .map(|row| id(&row[0])),
                );
            } else {
                items.extend(matched.iter().map(|row| id(&row[0])));
            }
        }
        if !items.is_empty() {
            slots.push(Provider::items(items));
        }
    }
    if category(rules, 2, kind) {
        let items = entries(&rules["Gear"])
            .iter()
            .filter(|row| {
                (min..end).contains(&num(&row[1]))
                    && possible_rarities.contains(&num(&row[3]))
                    && num(&row[4]) > 0
            })
            .map(|row| id(&row[0]))
            .collect::<BTreeSet<_>>();
        if !items.is_empty() {
            slots.push(Provider::items(items));
        }
    }
    for row in entries(&catalog["WorldMaterials"]) {
        if (num(&row["Min"])..=num(&row["Max"])).contains(&level) && num(&row["Rate"]) > 0 {
            slots.push(Provider::single(id(&row["Item"])));
        }
    }
    if let Some(source) = entries(&catalog["Books"]["Sources"])
        .iter()
        .find(|source| id(&source["Monster"]) == monster)
    {
        for row in entries(&source["Rows"]) {
            if num(&row["Rate"]) <= 0 {
                continue;
            }
            let pool = entries(&catalog["Books"]["Pools"])
                .iter()
                .find(|pool| pool["Id"] == row["Pool"])
                .expect("original book provider");
            let choices = entries(&pool["Choices"]);
            let total = num(&pool["Total"]);
            assert!(
                total > 0
                    && choices
                        .iter()
                        .map(|choice| num(&choice["Weight"]))
                        .sum::<i64>()
                        == total
            );
            let positive = choices
                .iter()
                .filter(|choice| num(&choice["Weight"]) > 0)
                .map(|choice| id(&choice["Item"]))
                .collect::<BTreeSet<_>>();
            assert!(!positive.is_empty());
            slots.push(Provider::items(positive));
        }
    }
    slots
}

/// A row consumes one matching provider, each of which is optional and can
/// produce at most one row. The original provider order is fixed. Choosing
/// the earliest compatible unconsumed slot cannot block a later row if an
/// ordered assignment exists. Overlapping item choices are not collapsed.
fn match_slots(actual: &[(u32, u32)], slots: &[Provider]) -> bool {
    let mut next = 0;
    for &(item, amount) in actual {
        let Some(offset) = slots[next..]
            .iter()
            .position(|slot| slot.allows(item, amount))
        else {
            return false;
        };
        next += offset + 1;
    }
    true
}

pub struct GroundObservation {
    rules: Value,
    rooms: Value,
    keys: BTreeSet<u32>,
    scenes: BTreeSet<u16>,
    actors: BTreeSet<(u32, u32)>,
    actual_rows: usize,
    repeats: usize,
}

impl GroundObservation {
    pub fn new() -> Self {
        let rules: Value = serde_json::from_str(include_str!(
            "../../resources/native-entry/story3145-combat-catalog.json"
        ))
        .unwrap();
        let rooms: Value = serde_json::from_str(include_str!(
            "../../resources/native-entry/ordinary3-room-catalog.json"
        ))
        .unwrap();
        assert!(rules["SourceCommit"] == PIN && rooms["SourceCommit"] == PIN);
        assert!(rules["Schema"] == 1 && rooms["Schema"] == 1);
        assert!(rules["Quest"] == QUEST && rules["Dungeon"] == 3 && rooms["Dungeon"] == 3);
        assert!(rules["StoryDropsAllowed"] == true);
        let catalog_levels = entries(&rules["Levels"]);
        assert_eq!(catalog_levels.len(), 2);
        assert!(catalog_levels.iter().all(|catalog| catalog["Schema"] == 1
            && catalog["SourceCommit"] == PIN
            && catalog["Dungeon"] == 3
            && catalog["StoryDropWithoutAccepted"] == false));
        assert!(catalog_levels.iter().any(|catalog| catalog["Level"] == 3));
        assert!(catalog_levels.iter().any(|catalog| catalog["Level"] == 5));
        Self {
            rules,
            rooms,
            keys: BTreeSet::new(),
            scenes: BTreeSet::new(),
            actors: BTreeSet::new(),
            actual_rows: 0,
            repeats: 0,
        }
    }

    pub fn observe(&mut self, step: &Value, frames: &[Vec<u8>], duplicate: bool) {
        let runtime = &step["Runtime"];
        assert!(runtime["Quest"] == QUEST && runtime["DungeonId"] == 3);
        assert!(runtime["Phase"] == "Dungeon");
        let map = id(&runtime["MapId"]);
        let layout = entries(&self.rooms["Layouts"])
            .iter()
            .find(|layout| layout["Layout"]["Quest"] == QUEST)
            .expect("original current story route");
        assert!(
            entries(&layout["Layout"]["Rooms"])
                .iter()
                .any(|room| id(&room["Id"]) == map)
        );
        let map_data = entries(&self.rooms["Maps"])
            .iter()
            .find(|row| id(&row["Map"]) == map)
            .expect("current original room");
        let request = super::decode(&step["Body"]);
        assert_eq!(request.len(), 38);
        let actor = u32::from_le_bytes(request[..4].try_into().unwrap());
        let actor_data = entries(&map_data["Actors"])
            .iter()
            .find(|row| id(&row["Id"]) == actor)
            .expect("actual original room actor");
        assert!(actor_data["Friend"] == false && actor_data["Special"] == 0);
        let kind = usize::try_from(num(&actor_data["Kind"])).unwrap();
        assert!(matches!(kind, 0 | 3));
        let level = num(&actor_data["Level"]);
        let monster = id(&actor_data["Code"]);
        let catalog = entries(&self.rules["Levels"])
            .iter()
            .find(|catalog| num(&catalog["Level"]) == level)
            .expect("actual source actor level");

        let mut notices = frames
            .iter()
            .filter(|frame| frame[0] == 0 && super::op(frame) == 38);
        let frame = notices.next().expect("actual owned ground event");
        assert!(notices.next().is_none());
        assert!(frame.len() >= 25 && frame[15] == 0);
        let body = &frame[16..];
        assert_eq!(
            u32::from(u16::from_le_bytes(body[..2].try_into().unwrap())),
            actor
        );
        let count = usize::from(u16::from_le_bytes(body[2..4].try_into().unwrap()));
        let row_len = 4 + ROW_LENGTH + 4;
        assert_eq!(body.len(), 4 + count * row_len + 5);
        assert_eq!(&body[body.len() - 5..], &[0, 0, 255, 0, 0]);
        if duplicate {
            assert!(self.actors.contains(&(map, actor)) && count == 0);
            self.repeats += 1;
            return;
        }
        assert!(
            self.actors.insert((map, actor)),
            "actual actor not credited twice"
        );
        let slots = provider_slots(catalog, level, kind, monster);
        assert!(count <= slots.len());
        let mut actual = Vec::with_capacity(count);
        for bytes in body[4..body.len() - 5].chunks_exact(row_len) {
            let key = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            let row = InventoryRow153::decode(&bytes[4..4 + ROW_LENGTH])
                .expect("existing local wire inventory row");
            let trailer = &bytes[4 + ROW_LENGTH..];
            assert_eq!(trailer, &[255, 255, 0, 0], "actual own solo ground row");
            assert!(key > 0 && row.slot > 0 && row.quantity > 0);
            assert!(
                self.keys.insert(key) && self.scenes.insert(row.slot),
                "unique unpicked ground"
            );
            let maximum = if row.template == 0 {
                0
            } else {
                let item = entries(&catalog["Items"])
                    .iter()
                    .find(|item| id(&item["Item"]) == row.template)
                    .expect("actual source item durability");
                u16::try_from(num(&item["Durability"])).unwrap()
            };
            assert_eq!(
                u16::from_le_bytes(row.attributes[1..3].try_into().unwrap()),
                maximum,
                "original ground durability"
            );
            actual.push((row.template, row.quantity));
        }
        assert!(
            match_slots(&actual, &slots),
            "only original reachable per-actor providers"
        );
        self.actual_rows += count;
    }

    pub fn finish(&self) -> usize {
        assert_eq!(self.actors.len(), 28);
        assert_eq!(self.repeats, 2);
        assert_eq!(self.keys.len(), self.actual_rows);
        assert_eq!(self.scenes.len(), self.actual_rows);
        self.actual_rows
    }
}
