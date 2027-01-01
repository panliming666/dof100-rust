//! Indexed 86 campaign, ordinary NPC disassembly only. No extractor,
//! paid player machine, event counter, special equipment or epic fragments.
use super::*;
use crate::tutorial_flags::{clear_position, expansion, inventory, locked, write_received_untimed};
use dof100_domain::native_shared_materials::SharedMaterialKind as Material;

const NO_SPACE: &str = "分解产物放不下，请检查材料栏空位和叠放上限。";
const NO_RULE: &str = "这件装备没有可用的分解规则。";

pub(super) fn slots(body: &[u8]) -> Result<Vec<u16>, Option<&'static str>> {
    let Some(header) = body.get(..8) else {
        return Err(None);
    };
    // Native list 0, no extractor. The NPC identifier is informational
    // (FreshRoot.HandleDisassembleAsync) and never selects a reward rule.
    let count = usize::from(header[7]);
    if header[..3] != [0, 255, 255] || !(1..=56).contains(&count) || body.len() != 8 + 2 * count {
        return Err(Some(BAD_SELECTION));
    }
    let mut slots = Vec::with_capacity(count);
    for bytes in body[8..].chunks_exact(2) {
        let slot = u16::from_le_bytes([bytes[0], bytes[1]]);
        if !(9..=64).contains(&slot) {
            return Err(Some(BAD_SLOT));
        }
        if slots.contains(&slot) {
            return Err(Some(DUPLICATE));
        }
        slots.push(slot);
    }
    Ok(slots)
}

fn draw(
    random: &mut impl LootRandom,
    kind: DrawKind,
    min: i64,
    max: i64,
) -> Result<i64, StoreError> {
    let n = random.draw(kind, min, max)?;
    (min..max).contains(&n).then_some(n).ok_or_else(invalid)
}

// DisassemblyMaterials.Pvf.cs Regular + Soul. No excluded soul or
// PcRoomRental/PrivilegeRentals template is white/blue/purple in this build.
fn grants(rarities: &[i32], random: &mut impl LootRandom) -> Result<Vec<(u32, i64)>, StoreError> {
    let mut grants = Vec::new();
    for &rarity in rarities {
        grants.push((3037, draw(random, DrawKind::NextRange, 5, 11)?));
        let soul = match rarity {
            0 => Material::CommonSoul,
            1 => {
                let colour = 3033 + draw(random, DrawKind::NextMax, 0, 4)? as u32;
                grants.push((colour, draw(random, DrawKind::NextRange, 1, 6)?));
                Material::HighGradeSoul
            }
            2 => {
                grants.push((3166, draw(random, DrawKind::NextRange, 1, 6)?));
                Material::RareSoul
            }
            _ => return Err(invalid()),
        };
        grants.push((soul.item(), 1));
    }
    Ok(grants)
}

fn place_3166(state: &Value, bag: &mut Vec<(i32, i64, i64)>, qty: i64) -> Option<u16> {
    let rule = crate::plain_material_catalog::lookup(3166)?;
    let mut open = rule.start..=rule.start + 31 + expansion(state);
    if let Some(stack) = bag.iter_mut().find(|r| {
        r.1 == 3166 && open.contains(&r.0) && !locked(state, r.0) && r.2 <= rule.capacity - qty
    }) {
        stack.2 += qty;
        return Some(stack.0 as u16);
    }
    let slot = open.find(|&s| !locked(state, s) && !bag.iter().any(|r| r.0 == s))?;
    if qty > rule.capacity || !crate::main_bag_moves::gear_positions_known(state, &[slot]) {
        return None;
    }
    bag.push((slot, 3166, qty));
    Some(slot as u16)
}

// A world drop need not also be a fixed quest reward. Only consult the
// vetted story pool when the reward table has no definition.
pub(super) fn equipment(
    catalog: &crate::quest_progress::NativeQuestProgressCatalog,
    item: i64,
) -> (i32, i32) {
    let Ok(id) = u32::try_from(item) else {
        return (-1, -1);
    };
    match catalog.reward_equipment(id) {
        (-1, -1) => crate::campaign86::Campaign::story_gear(item)
            .map_or((-1, -1), |(part, _, rarity)| (part, rarity)),
        rule => rule,
    }
}

pub(super) fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    slots: &[u16],
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Result<Plan, &'static str>, StoreError> {
    let owner = &row.account_id;
    let state = row.state()?;
    if slots.is_empty()
        || slots.len() > 56
        || snapshot.account.id != *owner
        || !snapshot.characters.contains(row)
        || crate::legacy_fixed::blocked(&snapshot.globals, owner)
        || !canonical_inventory(&state, now, true)
        || !canonical_position_metadata(&state)
        || state
            .get("inventory_expansion_stage")
            .is_some_and(|v| !v.is_null() && !matches!(v.as_i64(), Some(0..=3)))
    {
        return Ok(Err(BAD_SLOT));
    }
    for sibling in &snapshot.characters {
        crate::selection_switch::commit_view(snapshot, sibling)?;
    }
    let mut bag = inventory(&state, now);
    let mut next = state.clone();
    let mut rarities = Vec::new();
    let catalog = crate::quest_progress::NativeQuestProgressCatalog::pinned()?;
    for &slot in slots {
        let slot = i32::from(slot);
        if !(9..=40 + expansion(&state)).contains(&slot) {
            return Ok(Err(BAD_SLOT));
        }
        if locked(&state, slot) {
            return Ok(Err(LOCKED));
        }
        let Some(index) = bag.iter().position(|r| r.0 == slot && r.2 == 1) else {
            return Ok(Err(BAD_SLOT));
        };
        let item = bag[index].1;
        let (part, rarity) = equipment(catalog, item);
        let key = slot.to_string();
        if !matches!(part,11..=16|21..=23)
            || !(0..=2).contains(&rarity)
            || crate::main_bag_moves::durable_charm(item)
            || crate::period_inventory::classify(item) != 0
            // C81 stores even an otherwise plain item in equipment_craft.
            // Keep the original fusion, rental and NoDisassembly guards.
            || state["equipment_craft"].get(&key).is_some_and(|v| {
                serde_json::from_value::<crate::craft::CraftState>(v.clone()).map_or(true, |c| {
                    c.item != item || c.no_disassembly || c.fusion.is_some() ||
                        c.privilege_lease != 0 || c.growth_until != 0
                })
            })
            || ["change_ability", "adventure_item_expiry"]
                .iter()
                .any(|name| !state[*name][&key].is_null())
            || !crate::main_bag_moves::gear_positions_known(&state, &[slot])
            || !clear_position(&mut next, &state, slot, false, now)
        {
            return Ok(Err(NO_RULE));
        }
        rarities.push(rarity);
        bag.remove(index);
    }
    let mut staged = snapshot.clone();
    let pool = &mut staged.globals["AccountFixedMaterials"][owner];
    let rev = pool["Revision"]
        .as_i64()
        .and_then(|n| n.checked_add(1))
        .ok_or_else(invalid)?;
    pool["Revision"] = json!(rev);
    let rewards = grants(&rarities, random)?;
    let mut ack = vec![1, slots.len() as u8];
    for slot in slots {
        ack.extend(slot.to_le_bytes());
    }
    ack.extend([0, 255, 255, rewards.len() as u8]);
    // Keep one receipt entry per actual grant, including repeat materials.
    for (item, qty) in rewards {
        let slot = if let Some(kind) = Material::from_item(item) {
            let cell = &mut pool["Counts"][kind as usize];
            let Some(n) = cell
                .as_i64()
                .and_then(|n| n.checked_add(qty))
                .filter(|n| *n <= i64::from(i32::MAX))
            else {
                return Ok(Err(NO_SPACE));
            };
            *cell = json!(n);
            kind.slot()
        } else if item == 3166 {
            let Some(slot) = place_3166(&state, &mut bag, qty) else {
                return Ok(Err(NO_SPACE));
            };
            slot
        } else {
            return Err(invalid());
        };
        ack.extend(slot.to_le_bytes());
        ack.extend(item.to_le_bytes());
        ack.extend((qty as u32).to_le_bytes());
    }
    let Some(physical) =
        write_received_untimed(row, next, &bag, now, |id| (id == 3166).then_some(0))?
    else {
        return Ok(Err(NO_SPACE));
    };
    let logical = crate::selection_switch::source_selected_runtime(&staged, &physical)?;
    let candidate =
        crate::quest_shared_cube::physical_after(row, &logical, snapshot, &staged.globals, now)?;
    let bag = crate::inventory::main_bag_body(&staged, &candidate, now)?;
    let mut packets = vec![packet(1, 26, ack), packet(0, 13, bag)];
    crate::bag_protection::replay(&candidate.state_json, |p| {
        packets.push(p);
        Ok(())
    })?;
    Ok(Ok(Plan {
        row: candidate,
        globals: staged.globals,
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_300_800;
    struct Min;
    impl LootRandom for Min {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert!(matches!(
                (kind, min, max),
                (DrawKind::NextRange, 5, 11)
                    | (DrawKind::NextMax, 0, 4)
                    | (DrawKind::NextRange, 1, 6)
            ));
            Ok(min)
        }
    }
    fn fixture(state: Value) -> NativeAccountSnapshot {
        let row = CharacterRecord {
            id: 7,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 34,
            job: 2,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        NativeAccountSnapshot {
            revision: 1,
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row],
            globals: json!({"AccountFixedMaterials":{"synthetic":{"Version":1,"Revision":12,"Counts":[3,4,0,0,95,0,0,0,8,0,0,0]}},"unrelated":42}),
        }
    }
    #[test]
    fn c26_stage_eleven_slots_with_rented_avatar_and_adjusted_gear() {
        let slots = slots(&[
            0, 255, 255, 61, 1, 0, 0, 11, 9, 0, 10, 0, 11, 0, 12, 0, 13, 0, 14, 0, 15, 0, 17, 0,
            18, 0, 19, 0, 20, 0,
        ])
        .unwrap();
        let s = fixture(json!({
            "inventory":[[9,100330485,1],[10,101030473,1],[11,400080187,1],
                [12,400130184,1],[13,400180184,1],[14,400230182,1],[15,400280189,1],
                [16,400130089,1],[17,400180181,1],[18,400230179,1],[19,400280186,1],[20,400080184,1]],
            "equipment_craft":{"10":{"Item":101030473,"Quality":999999998},"16":{"Item":400130089,"NoDisassembly":true}},
            "worn_avatars":[[0,106501054,15,NOW,0]]
        }));
        let p = plan(&s, &s.characters[0], &slots, NOW, &mut Min)
            .unwrap()
            .unwrap();
        let state = p.row.state().unwrap();
        assert_eq!(state["inventory"], json!([[16, 400130089, 1]]));
        assert_eq!(
            state["equipment_craft"],
            json!({"16":{"Item":400130089,"NoDisassembly":true}})
        );
        assert_eq!(state["worn_avatars"], json!([[0, 106501054, 15, NOW, 0]]));
        assert_eq!(&p.packets[0].body[..2], &[1, 11]);
        let counts = &p.globals["AccountFixedMaterials"]["synthetic"]["Counts"];
        assert_eq!(counts[4], 150);
        assert_eq!(counts[6], 4);
        assert_eq!(counts[7], 7);
        for flag in [
            json!({"NoDisassembly":true}),
            json!({"Fusion":{"Item":31001}}),
            json!({"GrowthUntil":NOW+100}),
            json!({"PrivilegeLease":1}),
        ] {
            let mut state = s.characters[0].state().unwrap();
            state["equipment_craft"]["10"]
                .as_object_mut()
                .unwrap()
                .extend(flag.as_object().unwrap().clone());
            let denied = fixture(state);
            assert!(matches!(
                plan(&denied, &denied.characters[0], &slots, NOW, &mut Min),
                Ok(Err(NO_RULE))
            ));
        }
    }
    #[test]
    fn c26_stage_mixed_receipts_follow_slots_then_repeat_on_nonempty_pool() {
        let mut s = fixture(
            json!({"inventory":[[9,14400,1],[10,14403,1],[11,104000224,1],[12,100060157,1],[121,3166,8],[177,9999,2]],
          "equipment":[[11,104000224]],"durability":{"9":25,"11":30},"sort_lock":{"12":true}}),
        );
        let request = slots(&[0, 255, 255, 11, 0, 0, 0, 3, 9, 0, 10, 0, 11, 0]).unwrap();
        let p = plan(&s, &s.characters[0], &request, NOW, &mut Min)
            .unwrap()
            .unwrap();
        assert_eq!(
            p.globals["AccountFixedMaterials"]["synthetic"]["Counts"],
            json!([4, 4, 0, 0, 110, 0, 1, 1, 9, 0, 0, 0])
        );
        assert_eq!(p.globals["unrelated"], 42);
        let next = p.row.state().unwrap();
        assert_eq!(
            next["inventory"],
            json!([[12, 100060157, 1], [121, 3166, 9], [177, 9999, 2]])
        );
        assert_eq!(next["equipment"], json!([[11, 104000224]]));
        assert_eq!(next["durability"], json!({}));
        let ack = &p.packets[0].body;
        assert_eq!(&ack[..12], &[1, 3, 9, 0, 10, 0, 11, 0, 0, 255, 255, 8]);
        assert_eq!(ack.len(), 92);
        assert_eq!(&ack[72..82], &[121, 0, 94, 12, 0, 0, 1, 0, 0, 0]);
        assert_eq!(p.packets[1].opcode, 13);
        assert_eq!(p.packets.len(), 3);
        let stale = s.characters[0].clone();
        s.globals = p.globals;
        s.characters[0] = p.row;
        assert!(plan(&s, &stale, &[9], NOW, &mut Min).unwrap().is_err());
        assert!(
            plan(&s, &s.characters[0], &[9], NOW, &mut Min)
                .unwrap()
                .is_err()
        );
        assert!(matches!(
            plan(&s, &s.characters[0], &[12], NOW, &mut Min),
            Ok(Err(LOCKED))
        ));
        let mut state = s.characters[0].state().unwrap();
        state["sort_lock"] = json!({});
        s.characters[0].state_json = state.to_string();
        let p = plan(&s, &s.characters[0], &[12], NOW, &mut Min)
            .unwrap()
            .unwrap();
        let pool = &p.globals["AccountFixedMaterials"]["synthetic"];
        assert_eq!(pool["Revision"], 14);
        assert_eq!(pool["Counts"][4], 115);
        assert_eq!(
            p.row.state().unwrap()["inventory"],
            json!([[121, 3166, 10], [177, 9999, 2]])
        );
    }
    #[test]
    fn c26_stage_rejects_extractor_duplicates_invalid_craft_and_overflow() {
        for body in [
            &[0, 1, 0, 11, 0, 0, 0, 1, 9, 0][..],
            &[0, 255, 255, 11, 0, 0, 0, 2, 9, 0, 9, 0],
            &[0, 255, 255, 11, 0, 0, 0, 1, 8, 0],
        ] {
            assert!(slots(body).is_err());
        }
        let mut s = fixture(
            json!({"inventory":[[9,14403,1],[10,104000224,1]],"equipment_craft":{"10":{"NoDisassembly":true}}}),
        );
        assert!(matches!(
            plan(&s, &s.characters[0], &[9, 10], NOW, &mut Min),
            Ok(Err(NO_RULE))
        ));
        s.globals["AccountFixedMaterials"]["synthetic"]["Counts"][4] = json!(i32::MAX);
        assert!(matches!(
            plan(&s, &s.characters[0], &[9], NOW, &mut Min),
            Ok(Err(NO_SPACE))
        ));
    }
    #[test]
    fn c26_stage_purple_creates_stack_and_rejects_full_bag() {
        let mut items = vec![json!([9, 104000224, 1])];
        let s = fixture(json!({"inventory":items}));
        let p = plan(&s, &s.characters[0], &[9], NOW, &mut Min)
            .unwrap()
            .unwrap();
        assert_eq!(p.row.state().unwrap()["inventory"], json!([[121, 3166, 1]]));
        items.extend((121..=152).map(|n| json!([n, 3150, 1])));
        let s = fixture(json!({"inventory":items}));
        assert!(matches!(
            plan(&s, &s.characters[0], &[9], NOW, &mut Min),
            Ok(Err(NO_SPACE))
        ));
    }
}
