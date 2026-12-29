//! Detached UpgradeAvatar work before its one CommitTeamAndCharacter boundary.
//! The original host draws the primary roll before parsing the request. Reward
//! draws happen here only after eligibility and account-gauge validation.
use super::{Catalog, Mode, Request, transition};
use crate::{
    adventure_account,
    avatar_inventory::{self, Avatar},
    ordinary3_combat::{DrawKind, LootRandom},
    store::{CharacterRecord, StoreError},
    tutorial_flags,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Debug)]
pub struct UpgradePlan {
    /// Logical CommitCharacterState input. The caller must still apply exact
    /// Selected CAS, switch pruning, fixed-material stripping and atomic save.
    pub character: CharacterRecord,
    pub account: Value,
    pub request: Request,
    pub upgraded: bool,
    pub product: u32,
    pub value: i32,
    pub gauge: i32,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
struct Tint {
    #[serde(default)]
    item: i64,
    #[serde(default)]
    period: i32,
    #[serde(default)]
    started: i64,
    #[serde(default)]
    color: u16,
}
// .NET Dictionary<int,...> canonicalizes keys, retains first insertion order,
// and lets the last spelling of an integer key replace its value.
fn tints(state: &Value) -> Result<Vec<(i32, Option<Tint>)>, StoreError> {
    let Some(value) = state.get("avatar_dyes").filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let mut out: Vec<(i32, Option<Tint>)> = Vec::new();
    for (key, value) in value.as_object().ok_or_else(invalid)? {
        let key = key.parse::<i32>().map_err(|_| invalid())?;
        let value = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
        if let Some(prior) = out.iter_mut().find(|entry| entry.0 == key) {
            prior.1 = value;
        } else {
            out.push((key, value));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod source_tint_tests {
    use super::*;
    #[test]
    #[ignore = "actual NET10 fd72 AvatarTints reader, no database"]
    fn actual_fd72_avatar_tint_dictionary_keys_and_defaults() {
        let bytes =
            std::fs::read(std::env::var("CSHARP_UNIQUE_TINT_SOURCE_JSON").unwrap()).unwrap();
        assert!(bytes.len() < 536_870_912);
        let source: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert!(source["Framework"].as_str().unwrap().starts_with("10."));
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 39);
        for case in cases {
            let state: Value = serde_json::from_str(case["Raw"].as_str().unwrap()).unwrap();
            let actual = tints(&state);
            if case["Error"].is_null() {
                let mut result = serde_json::Map::new();
                for (key, value) in actual.unwrap() {
                    result.insert(key.to_string(), serde_json::to_value(value).unwrap());
                }
                assert_eq!(
                    Value::Object(result).to_string(),
                    case["Result"].to_string(),
                    "all typed values and canonical dictionary insertion order {}",
                    case["Name"]
                );
            } else {
                assert_eq!(case["Error"], "JsonException");
                assert!(
                    matches!(actual, Err(StoreError::InvalidRecord)),
                    "{}",
                    case["Name"]
                );
            }
        }
        println!("\nNATIVE_FD72_UNIQUE_TINT_PURE_PASS cases=39 keys=29 no-mysql=true");
    }
}
fn panda(item: i64) -> bool {
    // MayRewardsCN.Pvf.cs PandaJobs, unchanged between c1 and fd72.
    matches!(
        item,
        401500284
            | 401550316
            | 401600072
            | 402500249
            | 402550287
            | 402600062
            | 403500246
            | 403550280
            | 403600061
            | 404500249
            | 404550286
            | 404600062
            | 405500244
            | 405550284
            | 405600061
            | 406500260
            | 406550302
            | 406600067
            | 407500261
            | 407550295
            | 407600063
            | 408500247
            | 408550277
            | 408600063
            | 409500249
            | 409550285
            | 409600097
            | 412500266
            | 412550311
            | 412600271
            | 413500383
            | 413550420
            | 413600091
            | 414500335
            | 414550366
            | 414600085
            | 415500309
            | 415550347
            | 415600087
            | 416500270
            | 416550304
            | 416600074
    )
}
fn input<'a>(
    avatars: &'a [Avatar],
    tints: &[(i32, Option<Tint>)],
    state: &Value,
    slot: i32,
    last: i32,
) -> Option<&'a Avatar> {
    let avatar = avatars.iter().find(|a| a.slot == slot)?;
    let locked = state
        .get("avatar_locks")
        .filter(|v| !v.is_null())
        .is_some_and(|v| {
            v.as_object()
                .is_none_or(|map| map.contains_key(&slot.to_string()))
        });
    if slot < 0
        || slot > last
        || avatar.count != 1
        || avatar.period != 3
        || locked
        || panda(avatar.item)
    {
        return None;
    }
    if let Some((_, tint)) = tints.iter().find(|entry| entry.0 == slot) {
        let tint = tint.as_ref()?;
        if tint.item != avatar.item
            || tint.started != avatar.started
            || tint.period != avatar.period
        {
            return None;
        }
    }
    Some(avatar)
}
fn draw(random: &mut dyn LootRandom, maximum: i64) -> Result<i32, StoreError> {
    let value = random.draw(DrawKind::NextMax, 0, maximum)?;
    i32::try_from(value)
        .ok()
        .filter(|v| (0..maximum).contains(&i64::from(*v)))
        .ok_or_else(invalid)
}
fn place_reward(
    catalog: &Catalog,
    row: &CharacterRecord,
    bag: &mut Vec<(i32, i64, i64)>,
    item: i64,
    count: i64,
    emblem: bool,
) -> Result<bool, StoreError> {
    let source = catalog.raw["RewardItems"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|v| v["Item"].as_i64() == Some(item))
        .ok_or_else(invalid)?;
    // All 41 original failure rewards have this stack behavior. Refuse a
    // resource change rather than silently adopting the separate-copy path.
    if source["Single"] != false || source["Stack"].as_i64() != Some(i64::from(i32::MAX)) {
        return Err(invalid());
    }
    let state = row.state()?;
    let stage = tutorial_flags::expansion(&state) / 8;
    let range = source["Unlocked"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|v| v["Stage"].as_i64() == Some(i64::from(stage)))
        .ok_or_else(invalid)?;
    let (start, end) = if emblem {
        (289, 344)
    } else {
        (
            i32::try_from(range["Start"].as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?,
            i32::try_from(range["End"].as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?,
        )
    };
    if let Some(old) = bag.iter_mut().find(|entry| {
        entry.1 == item
            && entry.2 <= i64::from(i32::MAX) - count
            && !tutorial_flags::locked(&state, entry.0)
            && ((start..=end).contains(&entry.0) || start == 65 && (3..=8).contains(&entry.0))
    }) {
        old.2 += count;
        return Ok(true);
    }
    let used: BTreeSet<_> = bag.iter().map(|entry| entry.0).collect();
    if used.len() != bag.len() {
        return Ok(false);
    }
    let free = (start..=end)
        .chain((3..=8).filter(|_| start == 65))
        .find(|slot| !used.contains(slot) && !tutorial_flags::locked(&state, *slot));
    let Some(slot) = free else {
        return Ok(false);
    };
    bag.push((slot, item, count));
    Ok(true)
}

/// Plans the real source inventory/account mutation, without publishing or
/// persisting it. `roll`, `now` and `random` are trusted host inputs.
pub fn plan(
    globals: &Value,
    row: &CharacterRecord,
    body: &[u8],
    roll: i32,
    now: i64,
    random: &mut dyn LootRandom,
) -> Result<Option<UpgradePlan>, StoreError> {
    let Some(inputs) = prepare_inputs(row, body, roll, now)? else {
        return Ok(None);
    };
    finish(globals, row, roll, now, random, inputs)
}

pub(super) struct Inputs {
    request: Request,
    avatars: Vec<Avatar>,
    dyes: Vec<(i32, Option<Tint>)>,
    state: Value,
    bag: Vec<(i32, i64, i64)>,
    last: i32,
    product: i64,
}
/// Source reads all detached character eligibility before AdventureData.
/// A malformed/rejected request does not require a SQL owner snapshot.
pub(super) fn prepare_inputs(
    row: &CharacterRecord,
    body: &[u8],
    roll: i32,
    now: i64,
) -> Result<Option<Inputs>, StoreError> {
    if row.job >= 16 || row.level < 1 || !(0..10000).contains(&roll) {
        return Ok(None);
    }
    let Some(request) = Request::parse(body) else {
        return Ok(None);
    };
    let catalog = Catalog::pinned()?;
    let before = row.state()?;
    let avatars = avatar_inventory::read_bag(&before);
    let last = 119 + i32::from(avatar_inventory::extra_slots(&before));
    let dyes = tints(&before)?;
    let mut state = before.clone();
    state.as_object().ok_or_else(invalid)?;
    if before
        .get("avatar_inventory")
        .and_then(Value::as_array)
        .is_none_or(|v| v.len() != avatars.len())
        || avatars
            .iter()
            .map(|a| a.slot)
            .collect::<BTreeSet<_>>()
            .len()
            != avatars.len()
        || ["avatar_emblems", "avatar_sockets"]
            .iter()
            .any(|key| before.get(*key).is_some_and(|v| !v.is_null()))
    {
        return Ok(None);
    }
    let Some(primary) = input(&avatars, &dyes, &before, request.target, last)
        .and_then(|a| catalog.rare_input(request.season, row.job, a.item))
    else {
        return Ok(None);
    };
    let mut clone = primary.clone_item == 0;
    if request.mode == Mode::Guaranteed {
        let Some(other) = input(&avatars, &dyes, &before, request.second, last)
            .and_then(|a| catalog.rare_input(request.season, row.job, a.item))
            .filter(|a| a.part == primary.part)
        else {
            return Ok(None);
        };
        clone |= other.clone_item == 0;
    }
    if request.mode == Mode::AdvancedAvatars
        && (request.target == request.first
            || request.target == request.second
            || [request.first, request.second].iter().any(|slot| {
                input(&avatars, &dyes, &before, *slot, last)
                    .and_then(|a| catalog.advanced_part(row.job, a.item))
                    .is_none()
            }))
    {
        return Ok(None);
    }
    let Some(product) = catalog
        .product(request.season, row.job, primary.part, clone)
        .filter(|p| {
            p.item == i64::from(request.product) && p.selectable.contains(&request.ability)
        })
    else {
        return Ok(None);
    };
    let mut bag = tutorial_flags::inventory(&before, now);
    if request.mode != Mode::AdvancedAvatars {
        let stage = tutorial_flags::expansion(&before) / 8;
        if !catalog.crystal_position(stage, request.material)
            || tutorial_flags::locked(&before, request.material)
            || bag
                .iter()
                .filter(|entry| entry.0 == request.material)
                .count()
                != 1
        {
            return Ok(None);
        }
        let Some(at) = bag.iter().position(|entry| {
            entry.0 == request.material && entry.1 == 490706388 && entry.2 >= request.crystals()
        }) else {
            return Ok(None);
        };
        bag[at].2 -= request.crystals();
        if bag[at].2 == 0 {
            bag.remove(at);
            if !tutorial_flags::clear_position(&mut state, &before, request.material, false, now) {
                return Ok(None);
            }
        }
    }
    Ok(Some(Inputs {
        request,
        avatars,
        dyes,
        state,
        bag,
        last,
        product: product.item,
    }))
}

pub(super) fn finish(
    globals: &Value,
    row: &CharacterRecord,
    roll: i32,
    now: i64,
    random: &mut dyn LootRandom,
    inputs: Inputs,
) -> Result<Option<UpgradePlan>, StoreError> {
    let Inputs {
        request,
        mut avatars,
        mut dyes,
        state,
        mut bag,
        last,
        product,
    } = inputs;
    let catalog = Catalog::pinned()?;
    let previous = globals
        .get("AdventureAccounts")
        .and_then(|book| book.get(&row.account_id));
    let mut account = adventure_account::normalized_account(previous, now)?;
    let gauge = account["UniqueGauge"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)?;
    let Some(outcome) = transition(request.mode, gauge, roll) else {
        return Ok(None);
    };
    account["UniqueGauge"] = json!(outcome.gauge);
    if request.mode != Mode::Crystal {
        avatars.retain(|a| a.slot != request.first && a.slot != request.second);
        dyes.retain(|entry| entry.0 != request.first && entry.0 != request.second);
    }
    let (result, value) = if outcome.upgraded {
        if request.mode != Mode::Guaranteed {
            avatars.retain(|a| a.slot != request.target);
            if let Some((_, Some(tint))) = dyes.iter_mut().find(|entry| entry.0 == request.target) {
                tint.item = product;
                tint.started = now;
            }
        }
        avatars.push(Avatar {
            slot: request.target,
            item: product,
            period: 3,
            started: now,
            count: 1,
            ability: request.ability,
        });
        (request.product as u32, request.ability)
    } else {
        let amount = draw(random, 10000)?;
        let index = if request.mode == Mode::AdvancedAvatars {
            draw(random, 40)? as usize
        } else {
            0
        };
        let (item, count) = catalog
            .failure_reward(request.mode, amount, index)
            .ok_or_else(invalid)?;
        if !place_reward(
            catalog,
            row,
            &mut bag,
            i64::from(item),
            count,
            request.mode == Mode::AdvancedAvatars,
        )? {
            return Ok(None);
        }
        (item, i32::try_from(count).map_err(|_| invalid())?)
    };
    let Some(mut character) =
        tutorial_flags::write_received_untimed(row, state, &bag, now, |item| {
            catalog.raw["RewardItems"]
                .as_array()?
                .iter()
                .any(|v| v["Item"].as_i64() == Some(item))
                .then_some(0)
        })?
    else {
        return Ok(None);
    };
    let mut state = character.state()?;
    if last > 119 {
        state["avatar_expansion_stage"] = json!((last - 119) / 8);
    }
    avatars.sort_by_key(|a| a.slot);
    state["avatar_inventory"] = json!(
        avatars
            .iter()
            .map(|a| json!([a.slot, a.item, a.period, a.started, a.count, a.ability]))
            .collect::<Vec<_>>()
    );
    if dyes.is_empty() {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("avatar_dyes");
    } else {
        let mut serialized = serde_json::Map::new();
        for (slot, tint) in dyes {
            serialized.insert(
                slot.to_string(),
                serde_json::to_value(tint).map_err(|_| invalid())?,
            );
        }
        state["avatar_dyes"] = Value::Object(serialized);
    }
    character.state_json = super::source_json::state(&state)?;
    // Source WithAccountChallenges runs inside CommitTeamAndCharacter, after
    // all detached inventory checks, and rolls back with a rejected save.
    let account = adventure_account::account_challenges(previous, &account, now)?;
    Ok(Some(UpgradePlan {
        character,
        account,
        request,
        upgraded: outcome.upgraded,
        product: result,
        value,
        gauge: outcome.gauge,
    }))
}
