//! I-client C160 categories, native option pairs, avatar and pet projections.
use super::*;
use crate::avatar_inventory;
type Products = Vec<[u32; 3]>;
pub(super) type Choice = (u8, u8, Products);
pub(super) type Conditional = (u8, u16, u16, Products);
pub(crate) type Avatar = (u8, u16, Vec<u8>);

pub(crate) fn extra_avatar(item: i64) -> Option<&'static Avatar> {
    if !crate::campaign86::single_awakening() {
        return None;
    }
    catalog()
        .ok()?
        .get(&u32::try_from(item).ok()?)?
        .avatar
        .as_ref()
}
pub(crate) fn timed_item(item: i64, days: i64) -> bool {
    let sources: &[u32] = match days {
        15 => &[10097844, 490700958],
        120 => &[497000029],
        _ => return false,
    };
    crate::campaign86::single_awakening()
        && catalog().is_ok_and(|c| {
            sources.iter().any(|source| {
                c.get(source).is_some_and(|r| {
                    i64::from(r.days) == days
                        && r.choices
                            .iter()
                            .any(|(_, _, g)| g.iter().any(|v| i64::from(v[0]) == item))
                })
            })
        })
}

// Original NewAvatar916 uses the plain row, not an update for an existing slot.
pub(super) fn new_avatars(
    row: &CharacterRecord,
    gift: &GiftPlan,
    now: i64,
) -> Result<Vec<Vec<u8>>, StoreError> {
    if gift.new_avatar_slots.is_empty() {
        return Ok(vec![]);
    }
    let bag = avatar_inventory::read_bag(&row.state()?);
    gift.new_avatar_slots
        .iter()
        .map(|slot| {
            let av = bag.iter().find(|v| v.slot == *slot).ok_or(BAD)?;
            avatar_inventory::bag_row(av, now)
        })
        .collect()
}
impl Rule {
    pub(super) fn opens(&self) -> bool {
        !self.pools.is_empty() || !self.choices.is_empty() || !self.conditional.is_empty()
    }
    pub(super) fn permits(&self, row: &CharacterRecord) -> bool {
        row.job < 16
            && self.jobs & (1 << row.job) != 0
            && u32::from(row.level) >= self.level
            && (self.conditional.is_empty()
                || self.conditional.iter().any(|(job, min, max, _)| {
                    row.job == *job && (*min..=*max).contains(&u16::from(row.level))
                }))
    }
}

type Chosen = (u32, u32, u32, Option<u8>);
fn selection(rule: &Rule, body: &[u8], rules: &Catalog) -> Result<Vec<Chosen>, StoreError> {
    if !(14..=2305).contains(&body.len()) || body.last() != Some(&0) {
        return Err(BAD);
    }
    let (_, _, products) = rule
        .choices
        .iter()
        .find(|(group, color, _)| (*group, *color) == (body[6], body[7]))
        .ok_or(BAD)?;
    let n = if rule.choose == 0 {
        products.len()
    } else {
        usize::from(rule.choose)
    };
    let at = 8 + 4 * n;
    if !(1..=255).contains(&n)
        || body.len() <= at
        || body.len() != at + 2 + 5 * usize::from(body[at])
    {
        return Err(BAD);
    }
    let code = |v: &[u8]| u32::from_le_bytes(v[..4].try_into().unwrap());
    let mut options = BTreeMap::new();
    for pair in body[at + 1..body.len() - 1].chunks_exact(5) {
        let id = code(pair);
        if rules.get(&id).and_then(|v| v.avatar.as_ref()).is_none()
            || options.insert(id, pair[4]).is_some()
        {
            return Err(BAD);
        }
    }
    let mut granted = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in body[8..at].chunks_exact(4) {
        let id = code(raw);
        let &[_, qty, model] = products.iter().find(|p| p[0] == id).ok_or(BAD)?;
        if !seen.insert(id) {
            return Err(BAD);
        }
        granted.push((id, qty, model, options.remove(&id)));
    }
    if !options.is_empty() {
        return Err(BAD);
    }
    Ok(granted)
}

fn avatar_option(
    row: &CharacterRecord,
    id: u32,
    avatar: &Avatar,
    option: Option<u8>,
) -> Result<u8, StoreError> {
    let (part, jobs, options) = avatar;
    if row.job >= 16 || jobs & (1 << row.job) == 0 {
        return Err(BAD);
    }
    let c = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
    let valid = |v: u8| {
        v != 255
            && (options.is_empty() || options.contains(&v))
            && c.avatar_allowed(row, i64::from(id), *part, i32::from(v))
    };
    let fallback = (0..255).find(|v| valid(*v)).ok_or(BAD)?;
    match option {
        Some(255)
            if options.is_empty() && fallback == 0 && !c.has_avatar_options(i64::from(id)) =>
        {
            Ok(0)
        }
        None | Some(0) => Ok(fallback),
        Some(n) if valid(n) && (!options.is_empty() || c.has_avatar_options(i64::from(id))) => {
            Ok(n)
        }
        _ => Err(BAD),
    }
}

// A paid box must be usable by this character for *every* possible
// fixed/random avatar result. Do not drop bad rows or redraw a lottery.
pub(super) fn sale_compatible(rule: &Rule, row: &CharacterRecord, rules: &Catalog) -> bool {
    if !rule.opens() || !rule.permits(row) {
        return false;
    }
    rule.pools.iter().enumerate().all(|(g, group)| {
        group.iter().enumerate().all(|(i, &[id, _, _])| {
            if id == 0 {
                return true;
            }
            let Some(target) = rules.get(&id) else {
                return false;
            };
            let Some(avatar) = &target.avatar else {
                return true;
            };
            let option = if rule.abilities.is_empty() {
                None
            } else {
                let Some(&a) = rule.abilities.get(g).and_then(|v| v.get(i)) else {
                    return false;
                };
                Some(a)
            };
            avatar_option(row, id, avatar, option).is_ok()
        })
    })
}

fn append_avatar(
    state: &mut Value,
    id: u32,
    period: i32,
    ability: u8,
    now: i64,
) -> Result<i32, StoreError> {
    let last = 119 + i32::from(avatar_inventory::extra_slots(state));
    let parsed = avatar_inventory::read_bag(state);
    let slots: BTreeSet<_> = parsed.iter().map(|a| a.slot).collect();
    if state["avatar_inventory"].is_null() {
        state["avatar_inventory"] = json!([]);
    }
    let bag = state["avatar_inventory"].as_array_mut().ok_or(BAD)?;
    if slots.len() != bag.len() || slots.iter().any(|s| *s > last) {
        return Err(BAD);
    }
    let slot = (0..=last).find(|s| !slots.contains(s)).ok_or(BAD)?;
    bag.push(json!([slot, id, period, now, 1, ability]));
    bag.sort_by_key(|v| v[0].as_i64());
    Ok(slot)
}

fn append_pet(state: &mut Value, id: u32) -> Result<(), StoreError> {
    if state["pet_inventory"].is_null() {
        state["pet_inventory"] = json!([]);
    }
    let pets = state["pet_inventory"].as_array_mut().ok_or(BAD)?;
    let mut slots = BTreeSet::new();
    let mut serial = 0;
    for p in pets.iter() {
        let slot = p["Slot"].as_i64().ok_or(BAD)?;
        if !slots.insert(slot) {
            return Err(BAD);
        }
        if (0..=159).contains(&slot) || matches!(slot, 1000 | 1001) {
            serial = serial.max(u32::try_from(p["Serial"].as_u64().ok_or(BAD)?).map_err(|_| BAD)?);
        }
    }
    let slot = (0..=159).find(|s| !slots.contains(s)).ok_or(BAD)?;
    let serial = serial.checked_add(1).ok_or(BAD)?;
    pets.push(json!({"Slot":slot,"Item":id,"Serial":serial,"Level":1,"Exp":0,"Satiety":100}));
    Ok(())
}

// FreshRoot MiangCatalog chooses a weighted option in each distinct group.
// Only validated copies are committed by the caller's inventory transaction.
fn weighted(
    weights: impl Iterator<Item = u32> + Clone,
    random: &mut impl LootRandom,
) -> Result<usize, StoreError> {
    let total = weights.clone().map(i64::from).sum::<i64>();
    if total <= 0 {
        return Err(BAD);
    }
    let mut roll = random.draw(DrawKind::NextMax, 0, total)?;
    if !(0..total).contains(&roll) {
        return Err(BAD);
    }
    weights
        .enumerate()
        .find_map(|(i, weight)| {
            roll -= i64::from(weight);
            (roll < 0).then_some(i)
        })
        .ok_or(BAD)
}

fn append_compass(
    state: &mut Value,
    id: u32,
    floor: u8,
    (count, groups): &CompassFloor,
    random: &mut impl LootRandom,
) -> Result<(), StoreError> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let existing = crate::compass_display::body(state)?;
    let mut used = [false; 100];
    for row in existing[3..].chunks_exact(153) {
        used[usize::from(u16::from_le_bytes([row[0], row[1]]))] = true;
    }
    let slot = used.iter().position(|&x| !x).ok_or(BAD)?;
    let mut raw = [0u8; 153];
    raw[2..6].copy_from_slice(&id.to_le_bytes());
    raw[6] = 1;
    let mut remaining: Vec<_> = groups.iter().collect();
    if !(1..=8).contains(count) {
        return Err(BAD);
    }
    for dst in &mut raw[128..128 + usize::from(*count)] {
        let index = weighted(remaining.iter().map(|g| g.0), random)?;
        let choices = &remaining.remove(index).1;
        *dst = choices[weighted(choices.iter().map(|o| o.0), random)?].1;
    }
    let pair = match floor {
        11 => [1, 39],
        12 | 13 => [2, 39],
        14 => [2, 40],
        15 => [3, 40],
        16 | 17 => [3, 41],
        _ => return Err(BAD),
    };
    raw[136..138].copy_from_slice(&pair);
    if state["miang_compasses"].is_null() {
        state["miang_compasses"] = json!([]);
    }
    state["miang_compasses"]
        .as_array_mut()
        .ok_or(BAD)?
        .push(json!({"Slot":slot,"ItemId":id,"Raw":STANDARD.encode(raw)}));
    crate::compass_display::body(state)?;
    Ok(())
}

pub(super) fn open_box(
    s: &mut Stock<'_>,
    row: &CharacterRecord,
    request: (u32, u16, u32, &[u8]),
    now: i64,
    random: &mut impl LootRandom,
) -> Result<GiftPlan, StoreError> {
    let (item, slot, count, body) = request;
    let rule = s.rules.get(&item).ok_or(BAD)?;
    if !rule.opens() || !rule.permits(row) || !(1..=100).contains(&count) {
        return Err(BAD);
    }
    let selected = if rule.choices.is_empty() {
        if !body.is_empty() {
            return Err(BAD);
        }
        Vec::new()
    } else {
        selection(rule, body, s.rules)?
    };
    s.debit(item, i64::from(count), Some(i32::from(slot)))?;
    let mut rewards = Vec::new();
    let mut added = Vec::new();
    for _ in 0..count {
        let mut grants = selected.clone();
        for (group_index, group) in rule
            .pools
            .iter()
            .chain(rule.conditional.iter().filter_map(|(job, lo, hi, g)| {
                (*job == row.job && (*lo..=*hi).contains(&u16::from(row.level))).then_some(g)
            }))
            .enumerate()
        {
            let total = group.iter().map(|v| i64::from(v[1])).sum::<i64>();
            let mut roll = random.draw(DrawKind::NextMax, 0, total)?;
            if !(0..total).contains(&roll) {
                return Err(BAD);
            }
            let (index, &[id, _, qty]) = group
                .iter()
                .enumerate()
                .find(|(_, v)| {
                    roll -= i64::from(v[1]);
                    roll < 0
                })
                .ok_or(BAD)?;
            if id != 0 {
                let option = if rule.abilities.is_empty() {
                    None
                } else {
                    Some(
                        *rule
                            .abilities
                            .get(group_index)
                            .and_then(|g| g.get(index))
                            .ok_or(BAD)?,
                    )
                };
                grants.push((id, qty, 3, option));
            }
        }
        if grants.is_empty() || grants.len() + rewards.len() > 4096 {
            return Err(BAD);
        }
        for (id, qty, model, option) in grants {
            let product = s.rules.get(&id).ok_or(BAD)?;
            let mut ability = 0;
            let kind = if product.compass != 0 {
                if qty != 1 || option.is_some() {
                    return Err(BAD);
                }
                let plan = s
                    .rules
                    .get(&0)
                    .and_then(|r| r.floors.get(&product.compass))
                    .ok_or(BAD)?;
                append_compass(&mut s.state, id, product.compass, plan, random)?;
                "compass"
            } else if let Some(avatar) = &product.avatar {
                ability = avatar_option(row, id, avatar, option)?;
                let period = match rule.days {
                    0 => 3,
                    7 => 1,
                    30 => 2,
                    days @ (15 | 120) if timed_item(i64::from(id), i64::from(days)) => {
                        i32::from(days)
                    }
                    _ => return Err(BAD),
                };
                for _ in 0..qty {
                    added.push(append_avatar(&mut s.state, id, period, ability, now)?);
                }
                "avatar"
            } else if product.hope_equipment || product.gear {
                if qty != 1 || option.is_some() {
                    return Err(BAD);
                }
                s.credit(id, 1)?;
                "equipment"
            } else if product.pet {
                for _ in 0..qty {
                    append_pet(&mut s.state, id)?;
                }
                "creature"
            } else if id == 1 {
                let mut n = i64::from(qty);
                for r in &s.bag {
                    if r.0 == 1 && r.1 != 1 {
                        return Err(BAD);
                    }
                    if r.1 == 1 {
                        n = n
                            .checked_add(r.2)
                            .filter(|&x| x <= i64::from(i32::MAX))
                            .ok_or(BAD)?;
                    }
                }
                s.bag.retain(|r| r.1 != 1);
                s.bag.push((1, 1, n));
                "coin"
            } else {
                s.credit(id, i64::from(qty))?;
                "etc"
            };
            rewards.push(Reward {
                item: i64::from(id),
                count: i64::from(qty),
                kind: kind.into(),
                model: i32::try_from(model).map_err(|_| BAD)?,
                ability: i32::from(ability),
                upgrade: i32::from(rule.craft[0]),
                forge: rule.craft[1],
            });
        }
    }
    Ok(GiftPlan {
        slot,
        source: i64::from(item),
        open_count: count,
        inventory: s.bag.clone(),
        rewards,
        new_avatar_slots: added,
    })
}
