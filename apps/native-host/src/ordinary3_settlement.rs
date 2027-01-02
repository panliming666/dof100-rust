//! Original ordinary-three card inputs, packet builders and C69/C70 planning.
use crate::{
    ordinary3_combat::{DrawKind, LootRandom},
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Pool {
    level: u8,
    items: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AdventureExperience {
    level: i32,
    experience: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ClearInput {
    difficulty: u8,
    basis: u32,
    adventure: Vec<AdventureExperience>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    card_pools: Vec<Pool>,
    clear: Vec<ClearInput>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-settlement-catalog.json"
        ))
        .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ClearCatalog {
    clear: Vec<ClearInput>,
}
// Dedicated fixed-source map10 content for the same ordinary C46 clear
// calculation. This is not a live route or a current settlement proof.
// Existing C46 owner/paid/terminal/receipt/card/CAS conditions are unchanged.
fn base10_clear_catalog() -> Result<&'static ClearCatalog, StoreError> {
    static DATA: OnceLock<Result<ClearCatalog, StoreError>> = OnceLock::new();
    const CONTENT: &[u8] = include_bytes!("../resources/native-entry/sky-castle-base10-clear.json");
    const EXISTING: &[u8] =
        include_bytes!("../resources/native-entry/sky-castle-base10-resource.json");
    DATA.get_or_init(|| {
        use sha2::{Digest, Sha256};
        if CONTENT.len() != 16812
            || format!("{:x}", Sha256::digest(CONTENT))
                != "0a27c2c88bb85d56edcf811e93afc3b743b05e592fd61dc80c03f513186fe2da"
        {
            return Err(invalid());
        }
        crate::sky_castle_base_resource::validate_sky_castle_base_source()?;
        let original: Value = serde_json::from_slice(EXISTING).map_err(|_| invalid())?;
        let source: Value = serde_json::from_slice(CONTENT).map_err(|_| invalid())?;
        if source.as_object().map(|object| object.len()) != Some(5)
            || source["Schema"] != 1
            || source["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || source["Dungeon"] != 10
            || source["Level"] != 20
        {
            return Err(invalid());
        }
        let bases = original["ClearExperience"].as_array().ok_or_else(invalid)?;
        let rows = source["Clear"].as_array().ok_or_else(invalid)?;
        if bases.len() != 5 || rows.len() != 5 {
            return Err(invalid());
        }
        for (index, (row, base)) in rows.iter().zip(bases).enumerate() {
            let base_value = base.as_u64().ok_or_else(invalid)?;
            let basis = base_value.checked_mul(3).ok_or_else(invalid)?;
            let adventure = row["Adventure"].as_array().ok_or_else(invalid)?;
            if row.as_object().map(|object| object.len()) != Some(4)
                || row["Difficulty"] != index
                || row["Base"] != *base
                || row["Basis"] != basis
                || adventure.len() != 101
            {
                return Err(invalid());
            }
            for (level, award) in adventure.iter().enumerate() {
                if award.as_object().map(|object| object.len()) != Some(2)
                    || award["Level"] != level
                    || !award["Experience"]
                        .as_u64()
                        .is_some_and(|amount| amount >= basis && amount <= u64::from(u32::MAX))
                {
                    return Err(invalid());
                }
            }
        }
        let data: ClearCatalog = serde_json::from_value(source).map_err(|_| invalid())?;
        if data.clear.first().is_none_or(|row| row.basis != 50592) {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
fn clear_inputs(dungeon: u32) -> Result<&'static [ClearInput], StoreError> {
    if dungeon == 3 {
        return Ok(&catalog()?.clear);
    }
    if dungeon == 10 {
        return Ok(&base10_clear_catalog()?.clear);
    }
    let (index, route) = crate::ordinary_catalog::additional(dungeon).ok_or_else(invalid)?;
    static DATA: [OnceLock<Result<ClearCatalog, StoreError>>;
        crate::ordinary_catalog::ADDITIONAL_COUNT] =
        [const { OnceLock::new() }; crate::ordinary_catalog::ADDITIONAL_COUNT];
    let data = DATA[index]
        .get_or_init(|| serde_json::from_slice(route.metadata).map_err(|_| invalid()))
        .as_ref()
        .map_err(|error| *error)?;
    Ok(&data.clear)
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/ordinary3-settlement-catalog.json"
    ))
    .map_err(|_| invalid())
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct CardDraw {
    pub free: u32,
    pub paid: u32,
    pub gold: u32,
}
fn choose(pool: &[u32], random: &mut impl LootRandom) -> Result<u32, StoreError> {
    if pool.is_empty() {
        return Err(invalid());
    }
    let draw = random.draw(
        DrawKind::NextMax,
        0,
        i64::try_from(pool.len()).map_err(|_| invalid())?,
    )?;
    pool.get(usize::try_from(draw).map_err(|_| invalid())?)
        .copied()
        .ok_or_else(invalid)
}
/// Existing source-level ordinary card pool. Recovery of an already
/// reserved current 3150 card verifies its original draw level; it does
/// not call the random draw or accept the broader legacy item directory.
pub(super) fn current_level_card_item(level: u8, item: u32) -> Result<bool, StoreError> {
    Ok(catalog()?
        .card_pools
        .iter()
        .find(|pool| pool.level == level)
        .is_some_and(|pool| pool.items.contains(&item)))
}

/// The original free choice precedes the round constructor's paid/gold draws.
/// An already frozen nonzero CardEquipment is preserved verbatim.
pub fn draw_round(
    level: u8,
    existing_free: u32,
    random: &mut impl LootRandom,
) -> Result<CardDraw, StoreError> {
    let pool = &catalog()?
        .card_pools
        .iter()
        .find(|p| p.level == level)
        .ok_or_else(invalid)?
        .items;
    let free = if existing_free == 0 {
        choose(pool, random)?
    } else {
        existing_free
    };
    let paid = choose(pool, random)?;
    let min = i64::from(level.max(1)) * 170;
    let max = i64::from(level.max(1)) * 230 + 1;
    let gold = random.draw(DrawKind::NextRange, min, max)?;
    if !(min..max).contains(&gold) {
        return Err(invalid());
    }
    Ok(CardDraw {
        free,
        paid,
        gold: u32::try_from(gold).map_err(|_| invalid())?,
    })
}
#[derive(Clone, Copy, Default)]
pub struct ClearBoosts {
    pub reward_grade: bool,
    pub black_diamond: bool,
    pub fruit: bool,
    pub assault: bool,
    pub joann: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearAward {
    pub basis: u32,
    pub experience: u32,
    pub used_assault: bool,
    pub used_joann: bool,
}
/// Original no-opal ordinary3 basis and personal reward calculation. Callers
/// must establish the real elixir/potion predicates and saving conditions.
pub fn clear_experience(
    level: u8,
    difficulty: u8,
    adventure_level: i32,
    boosts: ClearBoosts,
) -> Result<ClearAward, StoreError> {
    clear_experience_for_dungeon(3, level, difficulty, adventure_level, boosts)
}
pub(super) fn clear_experience_for_dungeon(
    dungeon: u32,
    level: u8,
    difficulty: u8,
    adventure_level: i32,
    boosts: ClearBoosts,
) -> Result<ClearAward, StoreError> {
    let input = clear_inputs(dungeon)?
        .iter()
        .find(|r| r.difficulty == if difficulty > 4 { 0 } else { difficulty })
        .ok_or_else(invalid)?;
    let mut amount = if level >= 100 {
        0
    } else {
        input
            .adventure
            .iter()
            .find(|r| r.level == adventure_level.clamp(0, 100))
            .ok_or_else(invalid)?
            .experience
    };
    let add = i32::from(boosts.reward_grade) * 20 + i32::from(boosts.black_diamond) * 5;
    if amount > 0 && add != 0 {
        amount = (u64::from(amount) * (100 + add) as u64 / 100).min(u64::from(u32::MAX)) as u32;
    }
    if amount > 0 && boosts.fruit {
        amount = amount.saturating_mul(3);
    }
    let used_assault = amount > 0 && boosts.assault;
    if used_assault {
        amount = (u64::from(amount) * 3 / 2).min(u64::from(u32::MAX)) as u32;
    }
    let used_joann = amount > 0 && amount < u32::MAX && boosts.joann;
    if used_joann {
        amount = amount.saturating_mul(2);
    }
    Ok(ClearAward {
        basis: input.basis,
        experience: amount,
        used_assault,
        used_joann,
    })
}
pub fn play_result(character: u16, elapsed: u32, rank: u8) -> Vec<u8> {
    let elapsed = elapsed.min(i32::MAX as u32).to_le_bytes();
    let mut body = vec![0];
    body.extend(elapsed);
    body.extend([0, rank, 1, 1]);
    body.extend(character.to_le_bytes());
    body.extend(elapsed);
    body.push(0);
    body
}
/// Original ordinary solo N35, including all 64 reward groups.
pub fn clear_reward(experience: u32, draw: CardDraw) -> Result<Vec<u8>, StoreError> {
    if draw.free == 0 || draw.paid == 0 || draw.gold == 0 {
        return Err(invalid());
    }
    let mut body = vec![0; 293];
    body[..4].copy_from_slice(&experience.to_le_bytes());
    body[4] = 1;
    body[139] = 1;
    body[159] = 2;
    body[164..168].copy_from_slice(&draw.gold.to_le_bytes());
    body[168..172].copy_from_slice(&draw.free.to_le_bytes());
    body[172] = 1;
    body[179] = 2;
    body[188..192].copy_from_slice(&draw.paid.to_le_bytes());
    body[192] = 1;
    body[199..203].copy_from_slice(&4000u32.to_le_bytes());
    body[227] = 1;
    Ok(body)
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct OrdinaryCardRound {
    pub members: Vec<u16>,
    pub rewards: BTreeMap<i32, u32>,
    pub gold: BTreeMap<i32, u32>,
    pub paid_rewards: BTreeMap<i32, u32>,
    pub free_owners: BTreeMap<i32, i32>,
    pub paid_owners: BTreeMap<i32, i32>,
    pub published_free: BTreeMap<u16, BTreeSet<i32>>,
    pub published_paid: BTreeMap<u16, BTreeSet<i32>>,
    pub deadline_ticks: i64,
    pub daybreak_counts: BTreeMap<i32, u32>,
    pub hope_counts: BTreeMap<i32, u32>,
    pub field_card_mail: BTreeSet<i32>,
    pub published_raid_loot: BTreeSet<i32>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct OrdinaryCardState {
    pub card_equipment: u32,
    pub free_card_index: i32,
    pub free_card_claimed: bool,
    pub paid_card_index: i32,
    pub paid_card_revealed: bool,
    pub card_scroll_ready: bool,
    pub card_layout_ready: bool,
    pub auto_card_due_ticks: i64,
    pub round: Option<OrdinaryCardRound>,
}
impl Default for OrdinaryCardState {
    fn default() -> Self {
        Self {
            card_equipment: 0,
            free_card_index: -1,
            free_card_claimed: false,
            paid_card_index: -1,
            paid_card_revealed: false,
            card_scroll_ready: false,
            card_layout_ready: false,
            auto_card_due_ticks: 0,
            round: None,
        }
    }
}
impl OrdinaryCardState {
    /// Annihilation pays in the final monster transaction, including on
    /// reconnect. Do not carry in a stale draw, owner map or automatic timer.
    pub(super) fn suppress_annihilation_cards(&mut self, dungeon: u32) -> bool {
        if dungeon != 61086 || !crate::campaign86::t_profile() {
            return false;
        }
        *self = Self {
            free_card_claimed: true,
            ..Self::default()
        };
        true
    }

    /// Solo rounds hold the same GameSession reference through C4/C7. The
    /// selected character is only its current observable projection; zero
    /// means that this session is temporarily deselected, never a role id.
    pub fn selection_changed(
        &mut self,
        previous: Option<u16>,
        selected: Option<u16>,
    ) -> Result<(), StoreError> {
        let mut next = self.clone();
        let Some(round) = next.round.as_mut() else {
            return Ok(());
        };
        let before = previous.unwrap_or(0);
        let after = selected.unwrap_or(0);
        if before != after && round.members == [after] {
            // The host updates identity at C4's first Selected assignment,
            // before persistent preparation. Its final runtime adapter may
            // apply this same projection again after successful publication.
            if round.published_free.contains_key(&before)
                || round.published_paid.contains_key(&before)
            {
                return Err(invalid());
            }
            return Ok(());
        }
        if round.members != [before] {
            return Err(invalid());
        }
        round.members[0] = after;
        if before != after {
            if let Some(cards) = round.published_free.remove(&before)
                && round.published_free.insert(after, cards).is_some()
            {
                return Err(invalid());
            }
            if let Some(cards) = round.published_paid.remove(&before)
                && round.published_paid.insert(after, cards).is_some()
            {
                return Err(invalid());
            }
        }
        *self = next;
        Ok(())
    }
}
impl OrdinaryCardRound {
    /// Source SendCardOwnersAsync creates both viewer buckets before awaiting
    /// the write. A failed write retains these buckets, but not the new owners.
    pub(crate) fn begin_owner_publication(&mut self, viewer: u16) {
        self.published_free.entry(viewer).or_default();
        self.published_paid.entry(viewer).or_default();
    }

    pub fn solo(character: u16, draw: CardDraw) -> Self {
        Self {
            members: vec![character],
            rewards: BTreeMap::from([(0, draw.free)]),
            paid_rewards: BTreeMap::from([(0, draw.paid)]),
            gold: BTreeMap::from([(0, draw.gold)]),
            ..Self::default()
        }
    }
}
pub fn card_rejection(error: u8) -> Vec<u8> {
    let mut body = vec![0, error, 0];
    for _ in 0..8 {
        body.extend([255, 255, 0, 0]);
    }
    body
}
pub fn card_owners(round: &OrdinaryCardRound, viewer: Option<u16>) -> Vec<u8> {
    let mut body = vec![1];
    for card in 0..8 {
        let free = round.free_owners.get(&card).copied().filter(|_| {
            !viewer.is_some_and(|v| {
                round
                    .published_free
                    .get(&v)
                    .is_some_and(|p| p.contains(&card))
            })
        });
        let paid = round.paid_owners.get(&card).copied().filter(|_| {
            !viewer.is_some_and(|v| {
                round
                    .published_paid
                    .get(&v)
                    .is_some_and(|p| p.contains(&card))
            })
        });
        body.push(free.filter(|v| *v >= 0).map_or(255, |v| v as u8));
        body.push(paid.filter(|v| *v >= 0).map_or(255, |v| v as u8));
        body.push(if paid.is_some_and(|v| v >= 0) { 2 } else { 0 });
        if let Some(owner) = paid.filter(|v| *v >= 0) {
            body.extend([0; 8]);
            body.extend(
                round
                    .paid_rewards
                    .get(&owner)
                    .copied()
                    .unwrap_or(0)
                    .to_le_bytes(),
            );
            body.extend(1u32.to_le_bytes());
        }
        body.push(0);
    }
    body
}
pub struct CardUiContext<'a> {
    pub phase: &'a str,
    pub settlement_published: bool,
    pub current_owner: bool,
    pub now_ticks: i64,
    pub remaining_fatigue: u16,
    pub free_fatigue: bool,
}
pub struct CardUiPlan {
    pub cards: OrdinaryCardState,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub fn plan_ui(
    row: &CharacterRecord,
    cards: &OrdinaryCardState,
    opcode: u16,
    body: &[u8],
    context: &CardUiContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardUiPlan, StoreError> {
    if !matches!(opcode, 69 | 70) {
        return Err(invalid());
    }
    let mut out = CardUiPlan {
        cards: cards.clone(),
        packets: vec![],
    };
    if !context.current_owner
        || context.phase != "Dungeon"
        || !context.settlement_published
        || (cards.free_card_claimed && cards.round.is_none())
        || !body.is_empty()
        || opcode == 70 && !cards.card_scroll_ready
    {
        out.packets.push(packet(1, opcode, vec![0, 20, 0]));
        return Ok(out);
    }
    if opcode == 69 {
        out.cards.card_scroll_ready = true;
        out.packets.push(packet(1, 69, vec![1]));
        return Ok(out);
    }
    out.cards.card_layout_ready = true;
    if out.cards.free_card_index < 0 {
        if out.cards.round.is_none() {
            let draw = draw_round(row.level, out.cards.card_equipment, random)?;
            out.cards.card_equipment = draw.free;
            out.cards.round = Some(OrdinaryCardRound::solo(row.id, draw));
        }
        let round = out.cards.round.as_mut().ok_or_else(invalid)?;
        if round.deadline_ticks == 0 {
            round.deadline_ticks = context
                .now_ticks
                .checked_add(80_000_000)
                .ok_or_else(invalid)?;
        }
        out.cards.auto_card_due_ticks = round.deadline_ticks;
    }
    let round = out.cards.round.as_mut().ok_or_else(invalid)?;
    if round.members != [row.id]
        || !round.daybreak_counts.is_empty()
        || !round.hope_counts.is_empty()
        || !round.field_card_mail.is_empty()
        || !round.published_raid_loot.is_empty()
    {
        return Err(invalid());
    }
    round.published_free.remove(&row.id);
    round.published_paid.remove(&row.id);
    let mut layout = vec![1];
    layout.extend(context.remaining_fatigue.to_le_bytes());
    for _ in 1..8 {
        layout.extend(u16::MAX.to_le_bytes());
    }
    out.packets.push(packet(1, 70, layout));
    out.packets.push(packet(
        0,
        261,
        vec![if context.free_fatigue || context.remaining_fatigue > 0 {
            9
        } else {
            1
        }],
    ));
    if !round.free_owners.is_empty() || !round.paid_owners.is_empty() {
        out.packets
            .push(packet(1, 71, card_owners(round, Some(row.id))));
        round
            .published_free
            .entry(row.id)
            .or_default()
            .extend(round.free_owners.keys());
        round
            .published_paid
            .entry(row.id)
            .or_default()
            .extend(round.paid_owners.keys());
    }
    Ok(out)
}

pub struct OrdinarySettlementContext<'a> {
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub cards: &'a OrdinaryCardState,
    pub current_owner: bool,
    pub now: i64,
    pub now_ticks: i64,
    /// Cached original session adventure level at the clear edge.
    pub adventure_level: i32,
    pub remaining_fatigue: u16,
    pub fatigue_limit: u16,
    pub boosts: ClearBoosts,
    pub opal_active: bool,
    pub activities_master_enabled: bool,
    pub guild_present: bool,
    pub guild_solo: bool,
    pub store_ok: bool,
}
pub struct OrdinarySettlementPlan {
    pub globals: Value,
    pub character: CharacterRecord,
    pub runtime: crate::room_loading::RoomRuntime,
    pub cards: OrdinaryCardState,
    pub packets: Vec<EntryPacket>,
    pub candidate: Option<CharacterRecord>,
    pub candidate_globals: Option<Value>,
    /// Original AddExp/CreditMaxLevelAdventure may save even a capped value.
    pub requires_save: bool,
    /// Caller retains already changed session/cards and earlier N32 if saving
    /// throws. There is no synthetic C46 failure ACK.
    pub save_failed: bool,
    pub last_mastery_experience: Option<u64>,
}
impl OrdinarySettlementPlan {
    fn synchronized(mut self) -> Self {
        self.runtime.cards = self.cards.clone();
        self
    }
}
/// No-active-quest, no-pet, no-guild ordinary3 C46. Activity master and opal
/// effects retain explicit boundaries until their independent clear planners
/// are composed. This is distinct from the atomic quest-route StoryClear path.
pub fn plan46(
    snapshot: &crate::store::NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    plan46_inner(snapshot, selected, body, context, random, None)
}
/// Only a completed source-compatible pet progression stage may admit this
/// otherwise closed entry marker. The original public planner remains closed.
pub(crate) fn plan46_after_pet(
    snapshot: &crate::store::NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
    resolved: &crate::pet_growth_ordinary::Resolved,
) -> Result<OrdinarySettlementPlan, StoreError> {
    plan46_inner(snapshot, selected, body, context, random, Some(resolved))
}
fn plan46_inner(
    snapshot: &crate::store::NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
    pet: Option<&crate::pet_growth_ordinary::Resolved>,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let mut out = OrdinarySettlementPlan {
        globals: snapshot.globals.clone(),
        character: selected.clone(),
        runtime: context.runtime.clone(),
        cards: context.cards.clone(),
        packets: vec![],
        candidate: None,
        candidate_globals: None,
        requires_save: false,
        save_failed: false,
        last_mastery_experience: None,
    };
    if !context.current_owner {
        out.packets.push(packet(1, 46, vec![0, 20, 0]));
        return Ok(out.synchronized());
    }
    if !out.runtime.settlement_started || out.runtime.settlement_published {
        return Ok(out.synchronized());
    }
    if out.runtime.phase != "Dungeon"
        || !crate::campaign86::boss(&out.runtime)?
        || (out.runtime.entry_pet_serial != 0
            && !pet.is_some_and(|resolved| resolved.matches(selected, &out.runtime)))
        || context.activities_master_enabled
        || context.guild_present
        || context.opal_active
        || context.boosts.assault
        || context.boosts.joann
        || !crate::ordinary3_combat::combat_supported(snapshot, selected, &out.runtime)?
    {
        return Err(invalid());
    }
    let persisted = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    if !out.runtime.campaign86
        && !crate::ordinary3_combat::ordinary_quest_scope(
            out.runtime.dungeon_id,
            &crate::quests::accepted_ids(&persisted.state()?)?,
        )
    {
        return Err(invalid());
    }
    // Base3 has neither a matching specific-clear challenge nor a recommended
    // dungeon counter. No weekly-special/quest/guild clear is eligible in
    // this scope; any admitted ordinary pet stage is resolved separately above.
    // The real source exports verify the whole world.
    if out.runtime.player_dead {
        out.runtime.player_dead = false;
        let mut life = selected.id.to_le_bytes().to_vec();
        life.extend([1, 0]);
        out.packets.push(packet(0, 32, life));
    }
    out.runtime.settlement_published = true;
    let no_cards = out
        .cards
        .suppress_annihilation_cards(out.runtime.dungeon_id)
        || (out.runtime.campaign86 && out.runtime.dungeon_id == 5100);
    if no_cards {
        // Same native empty result as the level 75 trial.
        out.cards.free_card_claimed = true;
    }
    let mut award = if out.runtime.campaign86 {
        crate::campaign86::award(
            &out.runtime,
            selected,
            context.adventure_level,
            context.boosts,
        )?
    } else {
        clear_experience_for_dungeon(
            out.runtime.dungeon_id,
            selected.level,
            out.runtime.dungeon_difficulty,
            context.adventure_level,
            context.boosts,
        )?
    };
    award.experience =
        crate::premium_reconcile::stage86_xp(persisted, u64::from(award.experience))? as u32;
    let rewards = if no_cards {
        // Packets.ClearReward with all 64 groups empty and no paid-card price.
        let mut empty = vec![0; 261];
        empty[..4].copy_from_slice(&award.experience.to_le_bytes());
        empty[4] = 1;
        empty[139] = 1;
        empty[195] = 1;
        empty
    } else {
        if out.cards.round.is_none() {
            let draw = draw_round(selected.level, out.cards.card_equipment, random)?;
            out.cards.card_equipment = draw.free;
            out.cards.round = Some(OrdinaryCardRound::solo(selected.id, draw));
        }
        let round = out.cards.round.as_mut().ok_or_else(invalid)?;
        if round.members != [selected.id]
            || !round.daybreak_counts.is_empty()
            || !round.hope_counts.is_empty()
            || !round.field_card_mail.is_empty()
            || !round.published_raid_loot.is_empty()
        {
            return Err(invalid());
        }
        round.rewards.insert(0, out.cards.card_equipment);
        let draw = CardDraw {
            free: out.cards.card_equipment,
            paid: *round.paid_rewards.get(&0).ok_or_else(invalid)?,
            gold: *round.gold.get(&0).ok_or_else(invalid)?,
        };
        clear_reward(award.experience, draw)?
    };
    let now = context.now;
    let mut candidate = persisted.clone();
    let mut globals = snapshot.globals.clone();
    if selected.level >= 100 {
        globals = crate::tutorial_combat::credit_capped_experience(
            snapshot,
            persisted,
            u64::from(award.basis),
            now,
        )?;
    }
    if award.experience > 0 {
        let total = if persisted.level >= 100 {
            persisted.effective_experience()?
        } else {
            persisted
                .effective_experience()?
                .saturating_add(u64::from(award.experience))
        };
        candidate = crate::premium_reconcile::grant_growth_experience(
            persisted,
            total,
            dof100_domain::native_level_progression::level_for_experience(total),
        )?;
    }
    out.requires_save = selected.level >= 100 || candidate != *persisted;
    out.candidate = Some(candidate.clone());
    out.candidate_globals = Some(globals.clone());
    if out.requires_save && !context.store_ok {
        if out.runtime.campaign86 {
            out.runtime.settlement_published = false;
        }
        out.save_failed = true;
        return Ok(out.synchronized());
    }
    out.character = if award.experience == 0 {
        selected.clone()
    } else {
        candidate
    };
    out.globals = globals;
    if context.guild_solo && selected.level < 10 && out.character.level >= 10 {
        use dof100_domain::native_encoded_name::{
            VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
        };
        let text = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
            .map_err(|_| invalid())?
            .encode_text("已满 10 级，可回城输入“公会帮助”了解创建条件。")
            .map_err(|_| invalid())?;
        let mut notice = vec![2];
        notice.extend((text.len() as u32).to_le_bytes());
        notice.extend(text);
        out.packets.push(packet(0, 488, notice));
    }
    let elapsed =
        dof100_domain::native_second_awakening_result_display::source_ordinary_result_elapsed_ms(
            Some(out.runtime.dungeon_entered_at_ticks),
            context.now_ticks,
        );
    out.packets.push(packet(
        0,
        34,
        play_result(selected.id, elapsed, body.get(10).copied().unwrap_or(0)),
    ));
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
    out.packets.push(packet(0, 35, rewards));
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let source = crate::inventory::runtime_row(snapshot, &out.character, now)?;
    out.packets.push(packet(
        0,
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &source,
            quests,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            now,
        )?
        .active561()?,
    ));
    // GameServer.SendAsync expands an empty active list into the ordered
    // active/completed snapshot, even outside the normal entry projection.
    if out.packets.last().is_some_and(|p| p.body == [0, 0, 0, 0]) {
        out.packets.push(EntryPacket {
            class: 0,
            opcode: 342,
            body: quests.completed342_body(&out.character)?,
            compressed: true,
        });
    }
    if out.character.level > selected.level {
        let premium =
            crate::premium_state::PremiumView::read(&snapshot.globals, &selected.account_id)?;
        out.packets.push(packet(
            0,
            19,
            crate::skills::skill19_body(
                &out.character,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(now),
            )?,
        ));
        let events = BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        out.packets.push(packet(
            0,
            21,
            quests
                .entry_view(&source, &environment)?
                .available_quest21()
                .to_vec(),
        ));
    }
    let mut fatigue = context
        .fatigue_limit
        .saturating_sub(context.remaining_fatigue)
        .to_le_bytes()
        .to_vec();
    fatigue.extend(context.fatigue_limit.to_le_bytes());
    fatigue.extend([0; 6]);
    out.packets.push(packet(0, 36, fatigue));
    Ok(out.synchronized())
}

#[cfg(test)]
#[test]
fn annihilation_reward_suppresses_only_61086_cards() {
    use crate::{
        ordinary3_cards::{CardClaimContext, plan_exit_free, plan71, plan72},
        room_loading::RoomRuntime,
    };
    if !crate::campaign86::t_profile() {
        return;
    }
    #[derive(Default)]
    struct Draws(usize);
    impl LootRandom for Draws {
        fn draw(&mut self, _kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert!(min < max);
            self.0 += 1;
            Ok(min)
        }
    }
    let snap = crate::ordinary_hell::tests::fixture(serde_json::json!([]));
    let row = &snap.characters[0];
    for dungeon in [
        9595, 9596, 9597, 9599, 9600, 9601, 9602, 9603, 9604, 9605, 9606, 9607, 61086,
    ] {
        let challenge = dungeon == 61086;
        let mut random = Draws::default();
        let mut runtime = RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: dungeon,
            dungeon_difficulty: 2,
            map_id: crate::ordinary_catalog::hunt_layout(dungeon)
                .unwrap()
                .boss_map,
            settlement_started: true,
            dungeon_entered_at_ticks: 100_000_000,
            ..Default::default()
        };
        if challenge {
            // A stale round from an earlier dungeon must never be claimable.
            let draw = CardDraw {
                free: 100330492,
                paid: 100330493,
                gold: 16000,
            };
            runtime.cards = OrdinaryCardState {
                round: Some(OrdinaryCardRound::solo(row.id, draw)),
                card_equipment: draw.free,
                card_layout_ready: true,
                auto_card_due_ticks: 123,
                ..Default::default()
            };
        }
        let context = OrdinarySettlementContext {
            runtime: &runtime,
            cards: &runtime.cards,
            current_owner: true,
            now: 1_798_300_000,
            now_ticks: 200_000_000,
            adventure_level: 1,
            remaining_fatigue: 100,
            fatigue_limit: 156,
            boosts: ClearBoosts::default(),
            opal_active: false,
            activities_master_enabled: false,
            guild_present: false,
            guild_solo: false,
            store_ok: true,
        };
        let result = plan46(&snap, row, &[0; 11], &context, &mut random).unwrap();
        assert!(result.runtime.settlement_published);
        let rewards = &result.packets.iter().find(|p| p.opcode == 35).unwrap().body;
        assert_eq!(rewards.len(), if challenge { 261 } else { 293 });
        assert_eq!(rewards[164..172] == [0; 8], challenge);
        assert_eq!(result.cards.free_card_claimed, challenge);
        assert_eq!(result.cards.round.is_none(), challenge);
        assert_eq!(result.runtime.cards, result.cards);
        let ui = CardUiContext {
            phase: "Dungeon",
            settlement_published: true,
            current_owner: true,
            now_ticks: context.now_ticks,
            remaining_fatigue: 100,
            free_fatigue: false,
        };
        let scroll = plan_ui(row, &result.cards, 69, &[], &ui, &mut random).unwrap();
        let layout = plan_ui(row, &scroll.cards, 70, &[], &ui, &mut random).unwrap();
        assert_eq!(layout.cards.card_layout_ready, !challenge);
        let claim = CardClaimContext {
            runtime: &result.runtime,
            cards: &layout.cards,
            current_owner: true,
            now: context.now,
            now_ticks: context.now_ticks,
            mailbox: None,
            persisted_mailbox: None,
            asset_store_ok: true,
            reserve_store_ok: true,
            mail_store_ok: true,
            confirm_store_ok: true,
        };
        let grant = plan71(&snap, row, &[0], &claim).unwrap();
        assert_eq!(grant.asset_candidate.is_none(), challenge);
        if challenge {
            assert_eq!(grant.character, *row);
            assert_eq!(grant.globals, snap.globals);
            assert_eq!(layout.cards.auto_card_due_ticks, 0);
            assert!(
                !plan_exit_free(&snap, row, &claim, &mut random)
                    .unwrap()
                    .attempted
            );
            assert!(
                !plan72(&snap, row, &[1, 0], &claim, &mut random)
                    .unwrap()
                    .attempted
            );
            assert_eq!(random.0, 0);
        } else {
            assert_eq!(random.0, 3);
            assert_eq!(grant.stored_character.state().unwrap()["gold"], 86 * 170);
            assert!(grant.cards.free_card_claimed);
        }
    }
}

#[cfg(test)]
#[test]
fn stage86_xp_ordinary_clear_publishes_actual_gain_and_preserves_cards() {
    use crate::{
        room_loading::RoomRuntime,
        store::{AccountRecord, NativeAccountSnapshot},
    };
    use dof100_domain::native_level_progression::experience_for_level;
    use serde_json::json;
    let enabled = crate::campaign86::configured().unwrap().is_some();
    let cap = experience_for_level(86).unwrap();
    let runtime = RoomRuntime {
        phase: "Dungeon".into(),
        dungeon_id: 3,
        map_id: 58553,
        settlement_started: true,
        dungeon_entered_at_ticks: 100_000_000,
        ..Default::default()
    };
    let context = OrdinarySettlementContext {
        runtime: &runtime,
        cards: &runtime.cards,
        current_owner: true,
        now: 1_800_000_000,
        now_ticks: 200_000_000,
        adventure_level: 1,
        remaining_fatigue: 155,
        fatigue_limit: 156,
        boosts: ClearBoosts {
            fruit: true,
            ..Default::default()
        },
        opal_active: false,
        activities_master_enabled: false,
        guild_present: false,
        guild_solo: false,
        store_ok: true,
    };
    for (level, left) in [(85, 7_u64), (86, 0)] {
        let row = CharacterRecord {
            id:1, account_id:"fixture".into(), slot:0, favorite_slot:0, name:"fixture".into(),
            level, job:2, other:Default::default(),
            state_json:json!({"level":level,"job":2,"grow_type":1,"exp":cap-left,"tutorial_finished":true,
                "created":1_700_000_000,"inventory":[],"equipment":[],"skills":[],"accepted_quests":[],
                "completed_quests":[],"fatigue":155,"gold":0}).to_string(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{"fixture":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        let plan = plan46(
            &snapshot,
            &row,
            &[0; 11],
            &context,
            &mut crate::ordinary3_combat::TrustedLootRandom,
        )
        .unwrap();
        let amount = if enabled {
            left
        } else {
            u64::from(
                clear_experience(level, 0, 1, context.boosts)
                    .unwrap()
                    .experience,
            )
        };
        let find = |opcode| {
            &plan
                .packets
                .iter()
                .find(|p| p.opcode == opcode)
                .unwrap()
                .body
        };
        assert_eq!(&find(35)[..4], &(amount as u32).to_le_bytes());
        assert_eq!(&find(37)[1..9], &(cap - left + amount).to_le_bytes());
        assert_eq!(
            plan.character.effective_experience().unwrap(),
            cap - left + amount
        );
        assert!(plan.runtime.settlement_published && plan.cards.round.is_some());
    }
}

#[cfg(test)]
mod synthetic_card_viewer_state_test {
    use super::{OrdinaryCardRound, OrdinaryCardState};
    use crate::store::StoreError;
    use std::collections::{BTreeMap, BTreeSet};

    fn synthetic_round() -> OrdinaryCardRound {
        OrdinaryCardRound {
            members: vec![1],
            rewards: BTreeMap::from([(0, 777)]),
            free_owners: BTreeMap::from([(0, 0)]),
            published_free: BTreeMap::from([(1, BTreeSet::from([0]))]),
            published_paid: BTreeMap::from([(1, BTreeSet::from([1]))]),
            ..OrdinaryCardRound::default()
        }
    }

    #[test]
    fn initial_and_repeated_publication_only_prepare_viewer_buckets() {
        let mut round = synthetic_round();
        let prior = round.clone();
        round.begin_owner_publication(2);
        assert_eq!(round.published_free.get(&2), Some(&BTreeSet::new()));
        assert_eq!(round.published_paid.get(&2), Some(&BTreeSet::new()));
        assert_eq!(round.free_owners, prior.free_owners);
        assert_eq!(round.paid_owners, prior.paid_owners);
        assert_eq!(round.published_free.get(&1), prior.published_free.get(&1));
        assert_eq!(round.published_paid.get(&1), prior.published_paid.get(&1));
        let once = round.clone();
        round.begin_owner_publication(2);
        assert_eq!(round, once);
    }

    #[test]
    fn existing_round_projection_preserves_frozen_state() {
        let mut state = OrdinaryCardState {
            round: Some(synthetic_round()),
            free_card_claimed: true,
            ..OrdinaryCardState::default()
        };
        let before = state.round.clone().unwrap();
        state.selection_changed(Some(1), Some(2)).unwrap();
        let after = state.round.as_ref().unwrap();
        assert_eq!(after.members, vec![2]);
        assert_eq!(after.rewards, before.rewards);
        assert_eq!(after.free_owners, before.free_owners);
        assert_eq!(after.paid_owners, before.paid_owners);
        assert_eq!(after.published_free.get(&2), before.published_free.get(&1));
        assert_eq!(after.published_paid.get(&2), before.published_paid.get(&1));
        assert!(!after.published_free.contains_key(&1));
        assert!(!after.published_paid.contains_key(&1));
        assert!(state.free_card_claimed);
        let once = state.clone();
        state.selection_changed(Some(1), Some(2)).unwrap();
        assert_eq!(state, once);
    }

    #[test]
    fn stale_or_ambiguous_projection_is_rejected_without_mutation() {
        let mut stale = OrdinaryCardState {
            round: Some(synthetic_round()),
            ..OrdinaryCardState::default()
        };
        let before = stale.clone();
        assert!(matches!(
            stale.selection_changed(Some(3), Some(2)),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(stale, before);

        let mut members = synthetic_round();
        members.members.push(2);
        let mut ambiguous = OrdinaryCardState {
            round: Some(members),
            ..OrdinaryCardState::default()
        };
        let before = ambiguous.clone();
        assert!(matches!(
            ambiguous.selection_changed(Some(1), Some(2)),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(ambiguous, before);
    }

    #[test]
    fn conflicting_viewer_bucket_does_not_partially_adopt_changes() {
        let mut round = synthetic_round();
        round.published_paid.insert(2, BTreeSet::from([3]));
        let mut state = OrdinaryCardState {
            round: Some(round),
            ..OrdinaryCardState::default()
        };
        let before = state.clone();
        assert!(matches!(
            state.selection_changed(Some(1), Some(2)),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(state, before);
    }
}

#[cfg(test)]
mod ordinary_source_clear_matrix_tests {
    use super::{ClearBoosts, clear_experience_for_dungeon};
    use serde_json::Value;
    use sha2::{Digest, Sha256};

    #[test]
    fn existing_ordinary_base_clear_values_match_fixed_source_matrix() {
        // These are the already registered ordinary base source catalogs.
        // The fixed C# OrdinaryCatalogOracle exported the actual
        // ClearExpFor/OrdinaryClearBasis/AdventureRules.ClearReward values.
        // No role, current run, reward publication or store is constructed.
        let fixtures: [(u32, u8, &[u8], &str); 6] = [
            (
                5,
                6,
                crate::ordinary_catalog::DUNGEON5,
                "8abcc888e2a0304aebec38b6af582a17cde70436a4b59ac7fdd26066d9f8139e",
            ),
            (
                6,
                8,
                crate::ordinary_catalog::DUNGEON6,
                "edb6d6a8133adad9f387b311f5fedab7f2c8e77c7447ff486322477951918d80",
            ),
            (
                7,
                13,
                crate::ordinary_catalog::DUNGEON7,
                "b384e326e1c9f754cbd0fdc6371a15df65784e5ae35afd10a2c10e53759b521d",
            ),
            (
                8,
                15,
                crate::ordinary_catalog::DUNGEON8,
                "79572c1b0e4e36dbfee201a1774ff99562f5e94ca7336d6328582dc3c5e18011",
            ),
            (
                9,
                11,
                crate::ordinary_catalog::DUNGEON9,
                "b77b59190533b47771ef9e99d80fc5daac8b4c330db3b817f7cdecf1b25690f4",
            ),
            (
                1000,
                16,
                crate::ordinary_catalog::DUNGEON1000,
                "858e752fe6617d7ae672786696a7809a595fc3743917d31cb15bbf304505c6f4",
            ),
        ];
        let mut total = 0usize;
        for (dungeon, level, raw, digest) in fixtures {
            assert_eq!(format!("{:x}", Sha256::digest(raw)), digest);
            let original: Value = serde_json::from_slice(raw).unwrap();
            assert_eq!(original["Schema"], 1);
            assert_eq!(
                original["SourceCommit"],
                "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            );
            assert_eq!(original["Dungeon"], dungeon);
            assert_eq!(original["Level"], level);
            assert!((1..100).contains(&level));
            let difficulties = original["Clear"].as_array().unwrap();
            assert_eq!(difficulties.len(), 5);
            for (difficulty, source) in difficulties.iter().enumerate() {
                assert_eq!(source["Difficulty"].as_u64(), Some(difficulty as u64));
                let basis = u32::try_from(source["Basis"].as_u64().unwrap()).unwrap();
                assert!(basis > 0);
                let levels = source["Adventure"].as_array().unwrap();
                assert_eq!(levels.len(), 101);
                for (index, source) in levels.iter().enumerate() {
                    assert_eq!(source["Level"].as_u64(), Some(index as u64));
                    let experience = u32::try_from(source["Experience"].as_u64().unwrap()).unwrap();
                    let actual = clear_experience_for_dungeon(
                        dungeon,
                        level,
                        u8::try_from(difficulty).unwrap(),
                        i32::try_from(index).unwrap(),
                        ClearBoosts::default(),
                    )
                    .unwrap();
                    assert_eq!((actual.basis, actual.experience), (basis, experience));
                    assert!(!actual.used_assault && !actual.used_joann);
                    total += 1;
                }
            }
        }
        assert_eq!(total, 3_030);
    }
}

#[cfg(test)]
mod sky_castle_base_clear_content_tests {
    use super::*;

    #[test]
    fn current_source_map10_shared_clear_inputs_match_every_original_vector() {
        let source: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/sky-castle-base10-clear.json"
        ))
        .unwrap();
        let rows = source["Clear"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        assert_eq!(clear_inputs(10).unwrap().len(), 5);
        let mut vectors = 0;
        for (difficulty, row) in rows.iter().enumerate() {
            for (adventure_level, entry) in row["Adventure"].as_array().unwrap().iter().enumerate()
            {
                let result = clear_experience_for_dungeon(
                    10,
                    18,
                    u8::try_from(difficulty).unwrap(),
                    i32::try_from(adventure_level).unwrap(),
                    ClearBoosts::default(),
                )
                .unwrap();
                assert_eq!(u64::from(result.basis), row["Basis"].as_u64().unwrap());
                assert_eq!(
                    u64::from(result.experience),
                    entry["Experience"].as_u64().unwrap()
                );
                assert!(!result.used_assault && !result.used_joann);
                vectors += 1;
            }
        }
        assert_eq!(vectors, 505);
        assert_eq!(
            crate::ordinary_catalog::native_ordinary(10),
            crate::campaign86::k_profile()
        );
    }
}
