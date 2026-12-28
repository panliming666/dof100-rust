//! Pinned, source-confirmed ordinary free-binding armor metadata. These rows
//! authorize no inventory grant: the existing owner, slot, lock, deadline,
//! and original-instance transaction remain mandatory at each call.
use std::{collections::BTreeMap, io::Read, sync::OnceLock};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArmorRule {
    pub(crate) internal: i32,
    pub(crate) actor: u16,
}
const SOURCE: &str = "source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const COUNT: usize = 1487;
pub(crate) fn by_actor(actor: u16) -> Option<i32> {
    match actor {
        15 => Some(12),
        14 => Some(13),
        18 => Some(14),
        16 => Some(15),
        17 => Some(16),
        _ => None,
    }
}
fn actor(internal: i32) -> Option<u16> {
    [14, 15, 16, 17, 18]
        .into_iter()
        .find(|&slot| by_actor(slot) == Some(internal))
}
fn load() -> Option<BTreeMap<i64, ArmorRule>> {
    let data = include_bytes!("../resources/native-entry/ordinary-armor-move-catalog.tsv.gz");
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
        if fields.next().is_some()
            || item <= last
            || !(10000..1000000).contains(&item)
            || !(1..=100).contains(&level)
            || !(0..=1).contains(&rarity)
            || durability == 0
            || catalog.known_equipment_rule(item) != Some([internal, level, 9, 64, 0])
            || crate::period_inventory::classify(item) != 0
            || crate::repair_catalog::max_durability(item as u32).ok() != Some(durability)
        {
            return None;
        }
        rows.insert(
            item,
            ArmorRule {
                internal,
                actor: actor(internal)?,
            },
        );
        last = item;
    }
    (rows.len() == COUNT).then_some(rows)
}
pub(crate) fn lookup(item: i64) -> Option<ArmorRule> {
    static DATA: OnceLock<Option<BTreeMap<i64, ArmorRule>>> = OnceLock::new();
    DATA.get_or_init(load).as_ref()?.get(&item).copied()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_pinned_ordinary_armor_catalog() {
        let catalog = load().expect("validated source and native armor directory");
        assert_eq!(catalog.len(), COUNT);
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
            .map(|slot| catalog.values().filter(|r| r.internal == slot).count())
            .collect::<Vec<_>>();
        assert_eq!(counts, [294, 299, 295, 299, 300]);
    }
}
