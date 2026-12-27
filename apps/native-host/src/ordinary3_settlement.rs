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
    let input = catalog()?
        .clear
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
impl OrdinaryCardRound {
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
