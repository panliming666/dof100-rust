//! Pinned, source-confirmed ordinary free-binding armor, accessory and weapon metadata. These rows
//! authorize no inventory grant: the existing owner, slot, lock, deadline,
//! and original-instance transaction remain mandatory at each call.
use std::{collections::BTreeMap, io::Read, sync::OnceLock};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArmorRule {
    pub(crate) internal: i32,
    pub(crate) actor: u16,
}
#[derive(Clone, Copy)]
struct CatalogEntry {
    rule: ArmorRule,
    level: i32,
    rarity: i32,
}
const SOURCE: &str = "source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const ARMOR_COUNT: usize = 1487;
const ACCESSORY_COUNT: usize = 195;
const WEAPON_COUNT: usize = 1152;
pub(crate) fn by_actor(actor: u16) -> Option<i32> {
    match actor {
        12 => Some(11),
        15 => Some(12),
        14 => Some(13),
        18 => Some(14),
        16 => Some(15),
        17 => Some(16),
        19 => Some(21),
        20 => Some(22),
        21 => Some(23),
        _ => None,
    }
}
fn actor(internal: i32) -> Option<u16> {
    [12, 14, 15, 16, 17, 18, 19, 20, 21]
        .into_iter()
        .find(|&slot| by_actor(slot) == Some(internal))
}
fn load_group(accessories: bool) -> Option<BTreeMap<i64, CatalogEntry>> {
    let data: &[u8] = if accessories {
        include_bytes!("../resources/native-entry/ordinary-accessory-move-catalog.tsv.gz")
    } else {
        include_bytes!("../resources/native-entry/ordinary-armor-move-catalog.tsv.gz")
    };
    let mut text = String::new();
    flate2::read::GzDecoder::new(data)
        .take(262145)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() > 262144 {
        return None;
    }
    let mut lines = text.lines();
    if lines.next()? != "schema=1"
        || lines.next()? != SOURCE
        || lines.next()? != "item\tinternal\tlevel\tdurability\trarity"
    {
        return None;
    }
    let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned().ok()?;
    let mut rows = BTreeMap::new();
    let mut last = 0;
    for line in lines {
        let mut fields = line.split('\t');
        let item: i64 = fields.next()?.parse().ok()?;
        let internal: i32 = fields.next()?.parse().ok()?;
        let level: i32 = fields.next()?.parse().ok()?;
        let durability: u16 = fields.next()?.parse().ok()?;
        let rarity: i32 = fields.next()?.parse().ok()?;
        let valid_group = if accessories {
            (21..=23).contains(&internal) && durability == 0
        } else {
            (12..=16).contains(&internal) && durability > 0
        };
        if fields.next().is_some()
            || item <= last
            || !(10000..1000000).contains(&item)
            || !(1..=100).contains(&level)
            || !(0..=1).contains(&rarity)
            // Ordinary jewelry has no repairable durability in the original.
            // Keep the groups disjoint: no special unlock or unknown slot.
            || !valid_group
            || catalog.known_equipment_rule(item) != Some([internal, level, 9, 64, 0])
            || crate::period_inventory::classify(item) != 0
            || crate::repair_catalog::max_durability(item as u32).ok() != Some(durability)
        {
            return None;
        }
        rows.insert(
            item,
            CatalogEntry {
                rule: ArmorRule {
                    internal,
                    actor: actor(internal)?,
                },
                level,
                rarity,
            },
        );
        last = item;
    }
    (rows.len()
        == if accessories {
            ACCESSORY_COUNT
        } else {
            ARMOR_COUNT
        })
    .then_some(rows)
}
fn load_weapons() -> Option<BTreeMap<i64, CatalogEntry>> {
    let data = include_bytes!("../resources/native-entry/ordinary-weapon-move-catalog.tsv.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(data.as_slice())
        .take(262145)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() > 262144 {
        return None;
    }
    let mut lines = text.lines();
    if lines.next()? != "schema=1"
        || lines.next()? != SOURCE
        || lines.next()? != "item\tinternal\tlevel\tdurability\trarity\tjob_mask"
    {
        return None;
    }
    let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned().ok()?;
    let mut rows = BTreeMap::new();
    let mut last = 0;
    for line in lines {
        let mut fields = line.split('\t');
        let item: i64 = fields.next()?.parse().ok()?;
        let internal: i32 = fields.next()?.parse().ok()?;
        let level: i32 = fields.next()?.parse().ok()?;
        let durability: u16 = fields.next()?.parse().ok()?;
        let rarity: i32 = fields.next()?.parse().ok()?;
        let mask: i32 = fields.next()?.parse().ok()?;
        let original = catalog.known_weapon_rule(item)?;
        if fields.next().is_some()
            || item <= last
            || !(10000..1000000).contains(&item)
            || internal != 11
            || !(1..=100).contains(&level)
            || !(0..=1).contains(&rarity)
            || durability == 0
            || !(1..=65535).contains(&mask)
            || original[2] != mask
            || original[3] != 0
            || (original[4] != 0 && original[4] != level)
            || catalog.known_equipment_rule(item) != Some([11, level, 9, 64, 0])
            || crate::period_inventory::classify(item) != 0
            || crate::repair_catalog::max_durability(item as u32).ok() != Some(durability)
        {
            return None;
        }
        rows.insert(
            item,
            CatalogEntry {
                rule: ArmorRule {
                    internal: 11,
                    actor: 12,
                },
                level,
                rarity,
            },
        );
        last = item;
    }
    (rows.len() == WEAPON_COUNT).then_some(rows)
}
fn lookup_entry(item: i64) -> Option<CatalogEntry> {
    static ARMOR: OnceLock<Option<BTreeMap<i64, CatalogEntry>>> = OnceLock::new();
    static ACCESSORIES: OnceLock<Option<BTreeMap<i64, CatalogEntry>>> = OnceLock::new();
    static WEAPONS: OnceLock<Option<BTreeMap<i64, CatalogEntry>>> = OnceLock::new();
    ARMOR
        .get_or_init(|| load_group(false))
        .as_ref()
        .and_then(|rows| rows.get(&item).copied())
        .or_else(|| {
            ACCESSORIES
                .get_or_init(|| load_group(true))
                .as_ref()
                .and_then(|rows| rows.get(&item).copied())
        })
        .or_else(|| {
            WEAPONS
                .get_or_init(load_weapons)
                .as_ref()
                .and_then(|rows| rows.get(&item).copied())
        })
}
pub(crate) fn lookup(item: i64) -> Option<ArmorRule> {
    lookup_entry(item).map(|entry| entry.rule)
}
pub(crate) fn sort_key(item: i64) -> Option<(i32, std::cmp::Reverse<i32>, std::cmp::Reverse<i32>)> {
    let entry = lookup_entry(item)?;
    Some((
        entry.rule.internal,
        std::cmp::Reverse(entry.level),
        std::cmp::Reverse(entry.rarity),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_pinned_ordinary_armor_catalog() {
        let catalog = load_group(false).expect("validated source and native armor directory");
        assert_eq!(catalog.len(), ARMOR_COUNT);
        for (item, internal, actor) in [
            (14000, 12, 15),
            (10401, 13, 14),
            (16000, 14, 18),
            (12000, 15, 16),
            (18000, 16, 17),
        ] {
            assert_eq!(lookup(item), Some(ArmorRule { internal, actor }));
        }
        for item in [10416, 10420, 0, 24, 10302653, 490022652] {
            assert!(lookup(item).is_none());
        }
        let counts = (12..=16)
            .map(|slot| catalog.values().filter(|r| r.rule.internal == slot).count())
            .collect::<Vec<_>>();
        assert_eq!(counts, [294, 299, 295, 299, 300]);
    }
    #[test]
    fn complete_pinned_ordinary_accessory_catalog() {
        let catalog = load_group(true).expect("validated source and native accessory directory");
        assert_eq!(catalog.len(), ACCESSORY_COUNT);
        for (item, internal, actor) in [(20000, 21, 19), (22000, 22, 20), (24000, 23, 21)] {
            assert_eq!(lookup(item), Some(ArmorRule { internal, actor }));
            assert_eq!(
                crate::repair_catalog::max_durability(item as u32).unwrap(),
                0
            );
        }
        let counts = (21..=23)
            .map(|slot| catalog.values().filter(|r| r.rule.internal == slot).count())
            .collect::<Vec<_>>();
        assert_eq!(counts, [66, 63, 66]);
        for slot in [22, 23, 25, 13, 26, 33] {
            assert!(by_actor(slot).is_none());
        }
    }
    #[test]
    fn complete_pinned_ordinary_weapon_catalog() {
        let rows = load_weapons().expect("validated explicit source weapon rules");
        assert_eq!(rows.len(), WEAPON_COUNT);
        for item in [27000, 27850, 29001, 31001, 33000, 35001, 37002] {
            assert_eq!(
                lookup(item),
                Some(ArmorRule {
                    internal: 11,
                    actor: 12
                })
            );
        }
        let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned().unwrap();
        let mut masks = BTreeMap::new();
        for &item in rows.keys() {
            let rule = catalog.known_weapon_rule(item).unwrap();
            assert_eq!(rule[3], 0);
            *masks.entry(rule[2]).or_insert(0) += 1;
        }
        assert_eq!(
            masks,
            BTreeMap::from([
                (36, 273),
                (64, 91),
                (130, 261),
                (1288, 153),
                (2561, 1),
                (6657, 223),
                (16400, 150)
            ])
        );
        assert!(lookup(28200).is_none()); // explicit source skill-required family
        assert!(lookup(10416).is_none()); // source sealed nonordinary item
    }
}
