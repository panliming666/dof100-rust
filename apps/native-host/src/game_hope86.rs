//! J: solo Operation Hope. C# OperationHope/CharStore.Hope route and roll tables.
//! The 86 profile charges all four areas once at admission. A dropped connection
//! cannot re-roll or duplicate the earned card; claim it on next entry.
use super::{Services, Session, SharedWriter, command_selected_view, current_town_owner, db, send};
use crate::{
    daily_session::fatigue_body,
    ordinary3_pickup::{commit_candidate, item_update, receive_gear},
    room_loading::{RoomGroundDrop, RoomRuntime},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError, fatigue_day},
    town_entry::EntryPacket,
    tutorial_flags::{inventory, write_received_untimed},
};
use dof100_domain::{
    FatigueDay,
    native_operation_hope_metadata::{
        HOPE_SOURCE_DUNGEON as D, HOPE_SOURCE_START as FIRST, HopeSourceCell, HopeSourceGrid,
        HopeSourceRoom, hope_source_grid,
    },
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

const BAD: StoreError = StoreError::InvalidRecord;
const CLAIM: &str = "hope_pending_fragments";
const SHARD: i64 = crate::hope_gear::BRIGHT as i64;
const LIMITS: [u8; 2] = [6, 30];
// The native Black Market selector resolves world map 77 from this area.
// C15/C16 do not supply a world-map ID, so use the session's town location.
const BLACK_MARKET: (u32, u32) = (54, 4);

fn at_selector(rt: &RoomRuntime) -> bool {
    rt.phase == "Town" && (rt.town, rt.area) == BLACK_MARKET
}

fn return_location(rt: &RoomRuntime) -> (u32, u8, u16, u16) {
    (
        BLACK_MARKET.0,
        BLACK_MARKET.1 as u8,
        rt.pre_dungeon_x.clamp(0, 65535) as u16,
        rt.pre_dungeon_y.clamp(0, 65535) as u16,
    )
}

fn diag(stage: &'static str) {
    if std::env::var("DNF100_HOPE_DIAG").as_deref() == Ok("1") {
        eprintln!("hope86 stage={stage}");
    }
}

fn packet(class: u8, opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body: body.into(),
        compressed: false,
    }
}
fn draw(n: u32) -> Result<u32, StoreError> {
    if n == 0 {
        return Err(BAD);
    }
    let limit = u32::MAX - u32::MAX % n;
    loop {
        let x = getrandom::u32().map_err(|_| BAD)?;
        if x < limit {
            return Ok(x % n);
        }
    }
}
fn gear(row: &CharacterRecord) -> Result<i64, StoreError> {
    let branch = (row.state()?["grow_type"].as_u64().ok_or(BAD)? & 15) as u8;
    let own = crate::hope_gear::gear_pool(row.job, branch);
    let pool = if draw(100)? < 12 {
        own.unwrap_or_else(crate::hope_gear::all_pool)
    } else {
        crate::hope_gear::all_pool()
    };
    Ok(i64::from(pool[draw(pool.len() as u32)? as usize]))
}
fn fragments(x: u32) -> i64 {
    match x {
        0..=29 => 130,
        30..=69 => 140,
        _ => 200,
    }
}

fn periods(now: i64) -> [String; 2] {
    let day = FatigueDay::from_unix_seconds(now).ordinal();
    // Unix day 0 was Thursday. China 06:00 Thursday begins the new week.
    [fatigue_day(day), fatigue_day(day - day.rem_euclid(7))]
}
fn spent(state: &Value, dates: &[String; 2]) -> Result<[u8; 2], StoreError> {
    let mut used = [0; 2];
    for (i, (stamp, key)) in [("hope_day", "hope_daily"), ("hope_week", "hope_weekly")]
        .into_iter()
        .enumerate()
    {
        if state[stamp].is_null() {
            continue;
        }
        let seen = state[stamp].as_str().ok_or(BAD)?;
        if seen > dates[i].as_str() {
            return Err(BAD);
        }
        if seen == dates[i] {
            used[i] = u8::try_from(state[key].as_u64().ok_or(BAD)?).map_err(|_| BAD)?;
        }
    }
    Ok(used)
}
fn counts(row: &CharacterRecord, now: i64) -> Result<EntryPacket, StoreError> {
    let used = spent(&row.state()?, &periods(now)).unwrap_or(LIMITS);
    let mut b = D.to_le_bytes().to_vec();
    b.extend([
        LIMITS[0].saturating_sub(used[0]),
        LIMITS[1].saturating_sub(used[1]),
    ]);
    Ok(packet(0, 537, b))
}
fn unlocked(row: &CharacterRecord) -> Result<bool, StoreError> {
    Ok(row.level >= 86
        && crate::quests::NativeQuestCatalog::pinned()?
            .effective_completed(row)?
            .contains(&6170))
}
fn charge(row: &CharacterRecord, now: i64) -> Result<CharacterRecord, StoreError> {
    if !unlocked(row)? {
        diag("locked");
        return Err(BAD);
    }
    let mut state = crate::daily_fatigue::normalize_fatigue(&row.state()?, now)?;
    let dates = periods(now);
    let [daily, weekly] = spent(&state, &dates)?;
    let remaining = state["fatigue"]
        .as_i64()
        .ok_or(BAD)?
        .min(state["fatigue_limit"].as_i64().unwrap_or(156));
    if !state[CLAIM].is_null() || daily >= LIMITS[0] || weekly >= LIMITS[1] || remaining < 4 {
        diag(if !state[CLAIM].is_null() {
            "pending"
        } else if daily >= LIMITS[0] {
            "daily"
        } else if weekly >= LIMITS[1] {
            "weekly"
        } else {
            "fatigue"
        });
        return Err(BAD);
    }
    state["hope_day"] = json!(dates[0]);
    state["hope_week"] = json!(dates[1]);
    state["hope_daily"] = json!(daily + 1);
    state["hope_weekly"] = json!(weekly + 1);
    state["fatigue"] = json!(remaining - 4);
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    Ok(next)
}

#[derive(Clone)]
pub(super) struct Run {
    owner: u16,
    grid: HopeSourceGrid,
    path: Vec<u32>,
    loaded: bool,
    dead: BTreeSet<u16>,
    drops: BTreeMap<u32, RoomGroundDrop>,
    entered: u64,
    reward: Option<i64>,
    published: bool,
    scrolled: bool,
    layout: bool,
    retry_preview: bool,
}
impl Run {
    fn new(owner: u16, maze: u8, entered: u64) -> Result<Self, StoreError> {
        Ok(Self {
            owner,
            grid: hope_source_grid(D, maze).ok_or(BAD)?,
            path: vec![FIRST],
            loaded: false,
            dead: BTreeSet::new(),
            drops: BTreeMap::new(),
            entered,
            reward: None,
            published: false,
            scrolled: false,
            layout: false,
            retry_preview: false,
        })
    }
    // Type 2 previews a choice. A subsequent C16 for the same dungeon
    // may replace the run; a preview alone charges nothing.
    fn choice(&mut self, body: &[u8]) -> Result<EntryPacket, StoreError> {
        if !self.published
            || self.reward.is_some()
            || !matches!(body, [1, 0..=3] | [1, 0..=3, _] | [2, 0..=3, 1])
        {
            return Err(BAD);
        }
        self.retry_preview = body == [2, 0, 1];
        Ok(packet(1, 72, [1, body[0], body[1]]))
    }
    fn may_retry(&self) -> bool {
        self.retry_preview && self.published && self.reward.is_none() && self.won()
    }
    fn map(&self) -> u32 {
        *self.path.last().unwrap()
    }
    fn cell(&self, m: u32) -> Option<HopeSourceRoom> {
        match self.grid.source_cell(m)? {
            HopeSourceCell::Room(r) => Some(r),
            _ => None,
        }
    }
    fn cleared(&self) -> bool {
        self.loaded && placements(self.map()).is_some_and(|a| a.len() == self.dead.len())
    }
    fn won(&self) -> bool {
        self.cleared() && self.path.len() == 8 && self.grid.has_source_end_marker(self.map())
    }
    fn advance(&mut self, x: u8, y: u8) -> Result<(), StoreError> {
        if !self.cleared() || self.path.len() >= 8 {
            return Err(BAD);
        }
        let a = self.cell(self.map()).ok_or(BAD)?;
        let b = self
            .grid
            .maps()
            .iter()
            .filter_map(|&m| self.cell(m))
            .find(|r| r.x == x && r.y == y)
            .ok_or(BAD)?;
        let valid = if a.source_use_fatigue_marker {
            !b.source_use_fatigue_marker && a.source_destination_areas.contains(&b.area)
        } else {
            b.source_use_fatigue_marker
                && a.area == b.area
                && a.x.abs_diff(x) + a.y.abs_diff(y) == 1
        };
        if !valid || self.path.contains(&b.map) {
            return Err(BAD);
        }
        self.path.push(b.map);
        self.loaded = false;
        self.dead.clear();
        self.drops.clear();
        Ok(())
    }
    fn info(&self) -> EntryPacket {
        let mut b = vec![0; 38];
        b[..4].copy_from_slice(&D.to_le_bytes());
        b[4] = 2;
        b[7..12].copy_from_slice(&[self.grid.maze, 8, 1, 255, 255]);
        b[20..24].fill(255);
        packet(0, 28, b)
    }
    fn room(&self) -> Result<EntryPacket, StoreError> {
        let r = self.cell(self.map()).ok_or(BAD)?;
        let actors = placements(r.map).ok_or(BAD)?;
        let mut b = vec![0; 23 + actors.len() * 22];
        b[0] = r.x;
        b[1] = r.y;
        b[3..7].copy_from_slice(&523124044u32.to_le_bytes());
        b[7] = 2;
        b[9] = 1;
        b[13] = 1;
        b[14..18].copy_from_slice(&r.map.to_le_bytes());
        b[18] = actors.len() as u8;
        for (i, &code) in actors.iter().enumerate() {
            let actor = &mut b[19 + 22 * i..][..22];
            actor[2..6].copy_from_slice(&(i as u32).to_le_bytes());
            actor[6..8].copy_from_slice(&(402 + i as u16).to_le_bytes());
            actor[8..12].copy_from_slice(&code.unsigned_abs().to_le_bytes());
            actor[12] = 86;
            actor[13] = if code < 0 { 3 } else { 0 };
            actor[16] = 255;
        }
        *b.last_mut().unwrap() = 255;
        Ok(packet(0, 29, b))
    }

    fn kill(&mut self, row: &CharacterRecord, body: &[u8]) -> Result<Vec<EntryPacket>, StoreError> {
        if !self.loaded
            || !matches!(body.len(), 4 | 74 | 88)
            || crate::ordinary3_object::is_object_report(body)
        {
            return Err(BAD);
        }
        let actor =
            u16::try_from(u32::from_le_bytes(body[..4].try_into().unwrap())).map_err(|_| BAD)?;
        let code = *placements(self.map())
            .and_then(|a| a.get(usize::from(actor.checked_sub(402)?)))
            .ok_or(BAD)?;
        let mut drops = vec![];
        if self.dead.insert(actor) {
            let mut items = vec![];
            if code < 0 && self.grid.has_source_end_marker(self.map()) {
                items.push(gear(row)?);
            }
            for &(card, odds) in cards(code.unsigned_abs()) {
                if draw(1_000_000)? < odds {
                    items.push(card)
                }
            }
            for (i, item) in items.into_iter().enumerate() {
                // Room and actor are unique within this run. Never reuse a
                // ground handle after pickup, including a late duplicate C43.
                let scene = 2000 + 512 * self.path.len() as u16 + 4 * (actor - 402) + i as u16;
                let key = 200_000 + u32::from(scene);
                let drop = RoomGroundDrop {
                    key,
                    scene,
                    item,
                    count: 1,
                    map: self.map(),
                    picked: false,
                    slot: -1,
                    raw: None,
                    coin_source: None,
                };
                self.drops.insert(key, drop.clone());
                drops.push(drop);
            }
        }
        let body = crate::ordinary3_combat::encode_ground_death(actor, &drops, |id| {
            crate::repair_catalog::max_durability(id as u32).ok()
        })?;
        Ok(vec![packet(0, 38, body)])
    }
    fn settle(
        &mut self,
        row: &CharacterRecord,
        ms: u64,
        body: &[u8],
    ) -> Result<Vec<EntryPacket>, StoreError> {
        if !matches!(body.len(), 11 | 16 | 53) || !self.won() || self.published {
            return Err(BAD);
        }
        let count = self.reward.ok_or(BAD)?;
        let elapsed = ms.saturating_sub(self.entered).min(u64::from(u32::MAX)) as u32;
        let mut b = vec![0; 277];
        b[4] = 1;
        b[139] = 1;
        b[159] = 2;
        b[168..172].copy_from_slice(&crate::hope_gear::BRIGHT.to_le_bytes());
        b[172..176].copy_from_slice(&(count as u32).to_le_bytes());
        b[211] = 1;
        self.published = true;
        Ok(vec![
            packet(
                0,
                34,
                crate::ordinary3_settlement::play_result(row.id, elapsed, 0),
            ),
            packet(0, 35, b),
        ])
    }
}

fn cards(actor: u32) -> &'static [(i64, u32)] {
    match actor {
        107002807 => &[(10307423, 133), (10307426, 133), (10307427, 133)],
        107005223 => &[(10307429, 400)],
        107002892 => &[(10307431, 200), (10307433, 200)],
        107001276 => &[(10307435, 400)],
        _ => &[],
    }
}
fn receive(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    item: i64,
    now: i64,
) -> Result<(CharacterRecord, u16, EntryPacket), StoreError> {
    let state = row.state()?;
    let before = inventory(&state, now);
    let next = if crate::hope_gear::is_gear(item) {
        receive_gear(snapshot, row, item, now)?.ok_or(BAD)?
    } else {
        let mut next = state.clone();
        let (start, count, cap) = if item == SHARD {
            let count = next
                .as_object_mut()
                .and_then(|r| r.remove(CLAIM))
                .and_then(|v| v.as_i64())
                .filter(|v| matches!(v, 130 | 140 | 200))
                .ok_or(BAD)?;
            let rule = crate::plain_material_catalog::lookup(item).ok_or(BAD)?;
            (rule.start, count, rule.capacity)
        } else if matches!(
            item,
            10307423 | 10307426 | 10307427 | 10307429 | 10307431 | 10307433 | 10307435
        ) {
            (233, 1, 1000)
        } else {
            return Err(BAD);
        };
        let stage = state["inventory_expansion_stage"]
            .as_i64()
            .unwrap_or(0)
            .clamp(0, 3) as i32;
        let range = start..=start + 31 + 8 * stage;
        let available =
            |p| range.contains(&p) && !crate::terranium_sale::locked_for_craft(&state, p);
        let mut items = before.clone();
        if let Some(t) = items
            .iter_mut()
            .find(|&&mut (p, id, n)| id == item && n > 0 && n <= cap - count && available(p))
        {
            t.2 += count;
        } else {
            let slot = range
                .clone()
                .find(|&p| available(p) && !items.iter().any(|v| v.0 == p))
                .ok_or(BAD)?;
            items.push((slot, item, count));
        }
        write_received_untimed(row, next, &items, now, |id| (id == item).then_some(0))?
            .ok_or(BAD)?
            .state()?
    };
    let (slot, _, count) = inventory(&next, now)
        .into_iter()
        .find(|v| v.1 == item && !before.contains(v))
        .ok_or(BAD)?;
    let update = item_update(
        &next,
        slot,
        item,
        count,
        crate::repair_catalog::max_durability(item as u32)?,
    )?;
    Ok((
        commit_candidate(snapshot, row, next, now)?,
        slot as u16,
        packet(0, 14, update),
    ))
}

fn current(
    s: &Session,
    svc: &Services,
) -> Result<(NativeAccountSnapshot, CharacterRecord), StoreError> {
    let logical = command_selected_view(s)?.ok_or(BAD)?;
    let snap = svc.store.account_snapshot(&logical.account_id)?;
    if !crate::ordinary3_card_session::selected_matches_current(&snap, &logical)? {
        diag("stale_selection");
        return Err(StoreError::RevisionConflict);
    }
    let row = snap
        .characters
        .iter()
        .find(|r| r.id == logical.id && r.account_id == logical.account_id)
        .ok_or(BAD)?
        .clone();
    Ok((snap, row))
}
fn commit(
    s: &mut Session,
    svc: &Services,
    snap: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<(), StoreError> {
    // This transaction updates a character even when account globals stay
    // identical. The adventure-only writer skips that case.
    let saved = svc
        .store
        .save_ordinary3_pickup(snap, row, &snap.globals)
        .inspect_err(|_| diag("commit"))?;
    s.selected = Some(saved.character);
    s.adopt_roster_snapshot(&saved.snapshot);
    s.owner_snapshot = Some(saved.snapshot);
    Ok(())
}
fn valid_entry(b: &[u8]) -> bool {
    matches!(b.len(), 5 | 20 | 21 | 25)
        && b[..4] == D.to_le_bytes()
        && matches!(b[4], 0 | 2)
        && (b.len() == 5
            || (b[5..9] == [0; 4]
                && (b[9..11] == [0; 2] || b[9..11] == [255; 2])
                && b[11..].iter().all(|&x| x == 0)))
}
fn enter(
    s: &mut Session,
    svc: &Services,
    b: &[u8],
    ms: u64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let rt = &s.room_runtime;
    let eligible = match &s.hope86 {
        None => at_selector(rt),
        Some(run) => {
            run.may_retry()
                && rt.phase == "Dungeon"
                && rt.dungeon_id == D
                && rt.map_id == run.map()
                && !rt.player_dead
                && (rt.pre_dungeon_town, rt.pre_dungeon_area) == BLACK_MARKET
        }
    };
    if s.rejected
        || !valid_entry(b)
        || s.ordinary_run.is_some()
        || s.anton_channel
        || s.anton86.is_some()
        || !rt.backpack_init_sent
        || s.entry_quest_pending
        || rt.seria_motion.is_some()
        || !eligible
    {
        diag(if s.rejected {
            "rejected"
        } else if !valid_entry(b) {
            "shape"
        } else if s.ordinary_run.is_some() {
            "ordinary"
        } else if s.anton_channel || s.anton86.is_some() {
            "raid"
        } else if !rt.backpack_init_sent {
            "backpack"
        } else if s.entry_quest_pending {
            "quest_pending"
        } else if rt.seria_motion.is_some() {
            "motion"
        } else if rt.phase != "Town" {
            "phase"
        } else {
            "location"
        });
        return Err(BAD);
    }
    let now = (ms / 1000) as i64;
    let (snap, mut row) = current(s, svc).inspect_err(|_| diag("current"))?;
    let mut out = vec![];
    if !row.state()?[CLAIM].is_null() {
        let (claimed, _, update) =
            receive(&snap, &row, SHARD, now).inspect_err(|_| diag("recovery"))?;
        row = claimed;
        out.push(update);
    }
    let next = charge(&row, now).inspect_err(|_| diag("charge"))?;
    diag("prepare_actor");
    let maze = if draw(100)? < 26 {
        1 + draw(4)? as u8
    } else {
        0
    };
    let run = Run::new(row.id, maze, ms)?;
    let [lo, hi] = row.id.to_le_bytes();
    // Keep the normal dungeon permission, scene and equipped avatar refresh.
    // In particular N5 identifies the target dungeon before the maze and spawn.
    let adventure = crate::adventure::NativeAdventureProfile::from_snapshot(&snap, now)?;
    let premium = crate::premium_state::PremiumView::read(&snap.globals, &row.account_id)?;
    let actor = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &s.adventure_group,
        adventure_level: adventure.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snap.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: s.scene_guild,
        guild_group: s.scene_circle,
    };
    out.extend([
        packet(0, 9, [1, 0, 15, 39, 0, 0, 99, 14, 0, 3, 0]),
        packet(1, 16, [1, 3, lo, hi]),
    ]);
    let permission =
        crate::tutorial_bootstrap::NativeTutorialCatalog::pinned()?.template("DungeonOp5")?;
    out.extend(
        crate::dungeon_entry::profile(&snap, &next, &actor, now, D, permission)
            .inspect_err(|_| diag("profile"))?,
    );
    out.extend([
        run.info(),
        run.room()?,
        packet(0, 36, fatigue_body(&next, now)),
        packet(0, 120, crate::entry_static::TownLiteral::N120.body()),
        counts(&next, now)?,
        packet(0, 707, []),
    ]);
    commit(s, svc, &snap, &next)?;
    diag("entered");
    let rt = &mut s.room_runtime;
    rt.phase = "Dungeon".into();
    if s.hope86.is_none() {
        rt.pre_dungeon_town = rt.town;
        rt.pre_dungeon_area = rt.area;
        rt.pre_dungeon_x = rt.x;
        rt.pre_dungeon_y = rt.y;
        rt.pre_dungeon_dir = rt.dir;
    }
    rt.backpack_init_sent = true;
    rt.dungeon_id = D;
    rt.map_id = FIRST;
    rt.room = 0;
    rt.dungeon_difficulty = 2;
    rt.player_dead = false;
    s.hope86 = Some(run);
    Ok(out)
}

// Ordered placements from C# OperationHope.Pvf.cs. Negative IDs denote boss type 3.
fn placements(map: u32) -> Option<&'static [i32]> {
    Some(match map {
        550021 => &[
            107002915, 107002915, 107002915, 107002900, 107002900, 107002900, 107002900, 107002915,
            107002915, 107002915, 107002915, 107002918, 107002918, 107002912, 107002912, 107002914,
            107002914, 107002914, 107002915, 107001276, 107002931,
        ],
        550022 => &[
            107002917, 107002917, 107002917, 107002917, 107002909, 107002909, 107002909, 107002909,
            107002917, 107002917, 107002909, 107002917, 107001279, 107001283, 107001283, 107001283,
            107001283, 107001276, 107002931,
        ],
        550023 => &[
            107002910, 107002914, 107002916, 107002916, 107002916, 107002914, 107002914, 107002910,
            107002910, 107002916, 107002912, 107002912, 107002909, 107002909, 107002918, 107002919,
            107002919, 107002919, 107002912, 107002912, 107002912, -107002807, 107001276,
            107002931,
        ],
        550024 => &[
            107002910, 107002910, 107002910, 107002910, 107002914, 107002914, 107002914, 107002914,
            107002891, -107002892, 107001276, 107002931,
        ],
        550040 => &[
            107002895, 107002895, 107002895, 107002897, 107002897, 107002898, 107002897, 107002897,
            107002898, 107002898, 107002895, 107002895, 107002895, 107002898, 107002898, 107002898,
            107002898, 107002895, 107002895, 107002895, 107002895,
        ],
        550041 => &[
            107002900, 107002900, 107002900, 107002900, 107002900, 107002900, 107002902, 107002902,
            107002900, 107002902, 107002898, 107002900, 107002898, 107002898, 107002899, 107002899,
            107002899, 107002899, 107002899, 107001274, 109006519,
        ],
        550042 => &[
            107002902, 107002899, 107002899, 107002899, 107002902, 107002902, 107002900, 107002900,
            107002900, 107002900, 107002903, 107002903, 107002903, 107002903, 107002897, 107002897,
            107002897, 107002897, 107001273, 109006519,
        ],
        550043 => &[
            107002906, 107002906, 107002906, 107002906, 107002896, 107002896, 107002896, 107002896,
            107002896, 107002896, 107002908, 107002908, 107002908, 107002908, 107002908, 107002903,
            107002903, 107002903, 107002903, 107002903,
        ],
        550044 => &[
            107005225, 107005225, 107005225, 107005226, 107005226, 107005226, 107002896, 107002896,
            107002896, 107002896, 107002896, 107005225, 107005226, 107005225, 107005226, 107005222,
            109006520,
        ],
        550045 => &[
            107002908, 107002908, 107002908, 107002908, 107002908, 107002901, 107002901, 107002901,
            107002901, 107002906, 107002906, 107002906, 107005217, 107002903, 107002903, 107002903,
            107002903, 107002903, 109006520,
        ],
        550046 => &[
            107002901, 107002901, 107002902, 107002901, 107002902, 107002901, 107002902, 107002901,
            107002902, 107002901, 107002903, 107002903, 107002903, 107002900, 107002896, 107002900,
            107002900, 107002896, 107002900, 107002896, 107002900, 107002896,
        ],
        550047 => &[
            107002796, 107002905, 107002905, 107002897, 107002897, 107002905, 107002905, 107002897,
            107002897, 107002905, 107002905, 107002905, 107002905, 107002905, 107002905, 107002905,
            107002897, 107002897, 107002897,
        ],
        550049 => &[
            107001284, 107001284, 107001284, 107002907, 107002907, 107002907, 107002907, 107001284,
            107001284, 107001284, 107001284, 107001284, 107001284, 107001271,
        ],
        550050 => &[
            107002905, 107002905, 107002905, 107002905, 107002905, 107002905, 107002907, 107002907,
            107002907, 107002907, 107001284, 107001284, 107001285, 107001284, 107001285, 107001285,
            107001270,
        ],
        550052 => &[
            107002918, 107002918, 107002918, 107002918, 107002918, 107002916, 107002916, 107002916,
            107002906, 107002906, 107002906, 107002906, 107002906, 107002906, 107005229, 107005229,
            107005229, 107005229, 107005229, 107005229,
        ],
        550053 => &[
            107002899, 107002899, 107002899, 107002899, 107002899, 107002899, 107002916, 107002916,
            107005227, 107005227, 107005227, 107005228, 107005228, 107005221, 107005218, 107005228,
            109006521,
        ],
        550054 => &[
            107002912, 107002912, 107002912, 107002912, 107002912, 107002916, 107002916, 107002898,
            107002898, 107002898, 107002898, 107005229, 107005229, 107005229, 107005227, 107005227,
            107005227, 107005220, 107005221, 109006521,
        ],
        550055 => &[
            107002915, 107002915, 107002915, 107002900, 107002900, 107002900, 107002900, 107002915,
            107002915, 107002915, 107002915, 107002918, 107002918, 107002912, 107002912, 107002914,
            107002914, 107002914, 107002915,
        ],
        550056 => &[
            107002910, 107002910, 107002910, 107002910, 107002897, 107002897, 107002897, 107002897,
            107002914, 107002914, 107002914, 107002914, 107002916, 107002916, 107002916, 107002894,
            107002930, 109006522,
        ],
        550057 => &[
            107002781, 107002781, 107002781, 107002782, 107002782, 107002738, 107002897, 107002738,
            107002738, 107002738, 107002897, 107002897, 107002893, 107002911, 107002917, 107002917,
            107002917, 107002911, 107002911, 107002911, 107002917, 109006522,
        ],
        550058 => &[
            107002917, 107002917, 107002917, 107002917, 107002909, 107002909, 107002909, 107002909,
            107002917, 107002917, 107002909, 107002917, 107001279, 107001283, 107001283, 107001283,
            107001283,
        ],
        550059 => &[
            107002909, 107002909, 107002909, 107002909, 107002909, 107002917, 107002917, 107002917,
            107002909, 107002909, 107001280, 107001280, 107002909, 107002909, 107002909, 107002909,
            -107005223,
        ],
        550060 => &[
            107002899, 107002896, 107002901, 107002918, 107002896, 107002896, 107002901, 107002899,
            107002899, 107002899, 107002909, 107002912, 107002918, 107002912, 107002918, 107002912,
            107002909, 107002909, 107002912, 107002918,
        ],
        550061 => &[
            107002910, 107002914, 107002916, 107002916, 107002916, 107002914, 107002914, 107002910,
            107002910, 107002916, 107002912, 107002912, 107002909, 107002909, 107002918, 107002919,
            107002919, 107002919, 107002912, 107002912, 107002912, -107002807,
        ],
        550062 => &[
            107002920, 107002920, 107002920, 107002920, 107002920, 107002921, 107002921, 107002921,
            107002924, 107002900, 107002900, 107002900, 107002900, 107002914, 107002914, 107002914,
            107002906, 107002906, 107002906, 107002906, 107002906, 107002906,
        ],
        550063 => &[
            107002910, 107002910, 107002910, 107002910, 107002914, 107002914, 107002914, 107002914,
            107002891, -107002892,
        ],
        550064 => &[
            107002900, 107002900, 107002900, 107002900, 107002900, 107002900, 107002902, 107002902,
            107002900, 107002902, 107002898, 107002900, 107002898, 107002898, 107002899, 107002899,
            107002899, 107002899, 107002899, 107001274, 109006519, 107001276, 107002931,
        ],
        550065 => &[
            107002902, 107002899, 107002899, 107002899, 107002902, 107002902, 107002900, 107002900,
            107002900, 107002900, 107002903, 107002903, 107002903, 107002903, 107002897, 107002897,
            107002897, 107002897, 107001273, 109006519, 107001276, 107002931,
        ],
        550066 => &[
            107002906, 107002906, 107002906, 107002906, 107002896, 107002896, 107002896, 107002896,
            107002896, 107002896, 107002908, 107002908, 107002908, 107002908, 107002908, 107002903,
            107002903, 107002903, 107002903, 107002903, 107001276, 107002931,
        ],
        550067 => &[
            107002796, 107002905, 107002905, 107002897, 107002897, 107002905, 107002905, 107002897,
            107002897, 107002905, 107002905, 107002905, 107002905, 107002905, 107002905, 107002905,
            107002897, 107002897, 107002897, 107001276,
        ],
        550068 => &[
            107001284, 107001284, 107001284, 107002907, 107002907, 107002907, 107002907, 107001284,
            107001284, 107001284, 107001284, 107001284, 107001284, 107001271, 107001276, 107002931,
        ],
        550069 => &[
            107002899, 107002899, 107002899, 107002899, 107002899, 107002899, 107002916, 107002916,
            107005227, 107005227, 107005227, 107005228, 107005228, 107005221, 107005218, 107005228,
            109006521, 107001276, 107002931,
        ],
        550070 => &[
            107002912, 107002912, 107002912, 107002912, 107002912, 107002916, 107002916, 107002898,
            107002898, 107002898, 107002898, 107005229, 107005229, 107005229, 107005227, 107005227,
            107005227, 107005220, 107005221, 109006521, 107001276, 107002931,
        ],
        _ => return None,
    })
}

fn claim(s: &mut Session, svc: &Services, now: i64, count: i64) -> Result<EntryPacket, StoreError> {
    let (snap, row) = current(s, svc)?;
    if row.state()?[CLAIM].as_i64() != Some(count) {
        return Err(BAD);
    }
    let (next, _, update) = receive(&snap, &row, SHARD, now)?;
    commit(s, svc, &snap, &next)?;
    Ok(update)
}
fn play(
    s: &mut Session,
    svc: &Services,
    op: u16,
    b: &[u8],
    ms: u64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let now = (ms / 1000) as i64;
    let mut run = s.hope86.clone().ok_or(BAD)?;
    let rt = &s.room_runtime;
    if rt.phase != "Dungeon"
        || rt.dungeon_id != D
        || rt.map_id != run.map()
        || (rt.player_dead && !matches!(op, 40 | 42))
    {
        return Err(BAD);
    }
    let row = s.selected.as_ref().ok_or(BAD)?;
    let [lo, hi] = row.id.to_le_bytes();
    let mut out = vec![];
    match (op, b) {
        (37, _) if matches!(b.len(), 0 | 8) => {
            run.loaded = true;
            out.extend([
                packet(1, 37, [1]),
                packet(0, 30, [0; 5]),
                packet(0, 3, [1, lo, hi, 1]),
                packet(0, 36, fatigue_body(row, now)),
            ]);
        }
        (39, _) => {
            let was_won = run.won();
            out.extend(run.kill(row, b)?);
            if !was_won && run.won() {
                let (snap, mut next) = current(s, svc)?;
                let mut state = next.state()?;
                if !state[CLAIM].is_null() {
                    return Err(BAD);
                }
                let count = fragments(draw(100)?);
                state[CLAIM] = json!(count);
                next.state_json = crate::source_state_json::state(&state)?;
                commit(s, svc, &snap, &next)?;
                run.reward = Some(count);
                out.push(packet(0, 31, [0]));
            }
        }
        (40, _) if b.len() == 6 && !run.won() => {
            s.room_runtime.player_dead = true;
            s.room_runtime.potion_ready_at.clear();
            out.push(packet(0, 32, [lo, hi, 0, 0]));
        }
        (43, _) if b.len() >= 4 => {
            let key = u32::from_le_bytes(b[..4].try_into().unwrap());
            let drop = run
                .drops
                .remove(&key)
                .filter(|d| d.map == run.map())
                .ok_or(BAD)?;
            let (snap, source) = current(s, svc)?;
            let (next, slot, update) = receive(&snap, &source, drop.item, now)?;
            let mut removed = key.to_le_bytes().to_vec();
            removed.extend(row.id.to_le_bytes());
            removed.extend([0; 8]);
            removed.extend(row.id.to_le_bytes());
            removed.extend(slot.to_le_bytes());
            removed.push(0);
            out.extend([packet(1, 43, [1]), packet(0, 39, removed), update]);
            commit(s, svc, &snap, &next)?;
        }
        (45, [x, y, ..]) if b.len() == 2 || (matches!(b.len(), 64 | 100) && b[10] == 0) => {
            run.advance(*x, *y)?;
            out.extend([
                packet(1, 45, [1]),
                run.room()?,
                packet(0, 36, fatigue_body(row, now)),
            ]);
            s.room_runtime.map_id = run.map();
            s.room_runtime.room = (run.path.len() - 1) as i32;
        }
        (46, _) => out.extend(run.settle(row, ms, b)?),
        (69, []) if run.published && run.reward.is_some() => {
            run.scrolled = true;
            out.push(packet(1, 69, [1]));
        }
        (70, []) if run.scrolled && run.reward.is_some() => {
            run.layout = true;
            let f = fatigue_body(row, now);
            let remaining =
                u16::from_le_bytes([f[2], f[3]]).saturating_sub(u16::from_le_bytes([f[0], f[1]]));
            let mut layout = vec![1];
            layout.extend(remaining.to_le_bytes());
            layout.extend([255; 14]);
            out.extend([packet(1, 70, layout), packet(0, 261, [1])]);
        }
        (71, [index] | [0, index]) if run.layout && *index < 4 => {
            let update = claim(s, svc, now, run.reward.take().ok_or(BAD)?)?;
            let mut owners = vec![1];
            for card in 0..8 {
                owners.extend([if *index == card { 0 } else { 255 }, 255, 0, 0]);
            }
            out.extend([update, packet(1, 71, owners)]);
        }
        (42, _) | (72, _)
            if op == 42
                || (run.published && matches!(b, [1, 0..=3] | [1, 0..=3, _] | [2, 0..=3, 1])) =>
        {
            if let Some(n) = run.reward {
                match claim(s, svc, now, n) {
                    Ok(update) => {
                        run.reward = None;
                        out.push(update);
                    }
                    // C42 is an explicit retreat. Retain the committed claim
                    // for a future selector visit even if inventory is full.
                    Err(_) if op == 42 => {}
                    Err(err) => return Err(err),
                }
            }
            if op == 72 {
                out.push(run.choice(b)?)
            }
            if op == 42 || b[0] == 1 {
                let (town, area, x, y) = return_location(&s.room_runtime);
                out.extend(super::anton86::area(s, run.owner, town, area, x, y));
                s.hope86 = None;
                if op == 42 {
                    out.push(packet(1, 42, [1]))
                }
                return Ok(out);
            }
        }
        _ => return Err(BAD),
    }
    s.hope86 = Some(run);
    Ok(out)
}

pub(super) fn dispatch(
    w: &mut SharedWriter,
    s: &mut Session,
    svc: &Services,
    op: u16,
    b: &[u8],
    ms: u64,
) -> io::Result<bool> {
    let Some(row) = s.selected.as_ref() else {
        s.hope86 = None;
        return Ok(false);
    };
    if matches!(op, 1 | 4 | 7 | 8) || s.hope86.as_ref().is_some_and(|r| r.owner != row.id) {
        s.hope86 = None;
        return Ok(false);
    }
    if s.hope86.is_none() {
        if op == 15
            && at_selector(&s.room_runtime)
            && current_town_owner(s, svc)?
            && unlocked(row).unwrap_or(false)
        {
            send(
                w,
                0,
                537,
                &counts(row, (ms / 1000) as i64).map_err(db)?.body,
            )?;
            send(w, 0, 707, &[])?;
            // Recovery is separate from admission: a full weekly ledger or
            // zero fatigue must never prevent collecting an old reward.
            if let Some(n) = row.state().map_err(db)?[CLAIM].as_i64()
                && let Ok(update) = claim(s, svc, (ms / 1000) as i64, n)
            {
                send(w, update.class, update.opcode, &update.body)?;
            }
            return Ok(false);
        }
        if op != 16 || !b.starts_with(&D.to_le_bytes()) {
            return Ok(false);
        }
        diag("c16");
    } else if !matches!(op,10|11|14..=16|36|37|39..=43|45|46|69..=72) {
        return Ok(false);
    }
    if !current_town_owner(s, svc)? {
        diag("owner");
        send(w, 1, op, &[0, 20, 0])?;
        return Ok(true);
    }
    let Some(binding) = s
        .endpoint
        .binding()
        .map_err(db)?
        .filter(|v| v.character == row.id && v.account == row.account_id)
    else {
        diag("binding");
        send(w, 1, op, &[0, 20, 0])?;
        return Ok(true);
    };
    let in_run = s.hope86.is_some();
    let result = if op == 16 {
        if svc
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town lock"))?
            .current_party(&binding)
            .is_some()
        {
            diag("party");
            Err(BAD)
        } else {
            enter(s, svc, b, ms)
        }
    } else {
        play(s, svc, op, b, ms)
    };
    let out = match result {
        Ok(out) => out,
        Err(_) => {
            let mut out = vec![if op == 71 {
                packet(1, 71, crate::ordinary3_settlement::card_rejection(22))
            } else if op == 72 {
                packet(1, 72, [0, 22, 0, b.get(1).copied().unwrap_or(0)])
            } else {
                packet(1, op, [0, if op == 43 { 22 } else { 20 }, 0])
            }];
            if op == 16 {
                crate::ordinary3_entry::feedback(
                    &mut out,
                    "代号希望：86级完成前置任务后，请单人从黑市进入。请检查剩余次数、4点疲劳及背包空间。",
                )
                .map_err(db)?
            }
            out
        }
    };
    for p in out {
        send(w, p.class, p.opcode, &p.body)?
    }
    // This handler precedes DispatchPost. Remove the player from town on
    // admission and re-register on exit, just like the ordinary C16/C42 path.
    if s.hope86.is_some() != in_run {
        super::sync_peer_binding(s, svc)?;
        super::sync_town_presence(s, svc, op, b, ms, false)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_700_000_000;
    fn fixture() -> NativeAccountSnapshot {
        let mut snap = crate::ordinary_hell::tests::fixture(json!([]));
        let row = &mut snap.characters[0];
        let mut v = row.state().unwrap();
        v["completed_quests"] = json!([6170]);
        row.state_json = v.to_string();
        snap
    }
    #[test]
    fn only_black_market_opens_hope_and_receives_returning_players() {
        let mut rt = RoomRuntime {
            phase: "Town".into(),
            town: 14,
            area: 2,
            ..Default::default()
        };
        assert!(!at_selector(&rt));
        rt.town = 54;
        assert!(!at_selector(&rt));
        rt.area = 4;
        assert!(at_selector(&rt));
        rt.phase = "Dungeon".into();
        rt.pre_dungeon_x = 925;
        rt.pre_dungeon_y = 304;
        assert!(!at_selector(&rt));
        assert_eq!(return_location(&rt), (54, 4, 925, 304));
    }
    #[test]
    fn admission_requires_unlock_charges_four_and_refreshes_on_thursday() {
        let mut row = fixture().characters.remove(0);
        assert!(
            charge(
                &crate::ordinary_hell::tests::fixture(json!([])).characters[0],
                NOW
            )
            .is_err()
        );
        row.level = 85;
        assert!(charge(&row, NOW).is_err());
        row.level = 90;
        assert!(unlocked(&row).unwrap());
        row.level = 86;
        let mut selector = [0; 25];
        selector[..4].copy_from_slice(&D.to_le_bytes());
        selector[4] = 2;
        selector[9..11].fill(255);
        assert!(valid_entry(&selector));
        selector[5] = 1;
        assert!(!valid_entry(&selector));
        let thursday = NOW.div_euclid(604800) * 604800 - 7200;
        for d in 0..5 {
            let at = thursday + 86400 * d;
            for n in 0..6 {
                row = charge(&row, at).unwrap();
                let state = row.state().unwrap();
                assert_eq!(
                    state["fatigue"],
                    if d == 0 {
                        100 - (n + 1) * 4
                    } else {
                        156 - (n + 1) * 4
                    }
                );
                assert_eq!(counts(&row, at).unwrap().body[4], 5 - n as u8);
            }
            assert!(charge(&row, at).is_err());
        }
        assert!(charge(&row, thursday).is_err());
        assert!(charge(&row, thursday + 604799).is_err());
        assert_eq!(counts(&row, thursday + 604800).unwrap().body[4..], [6, 30]);
        let mut v = row.state().unwrap();
        v["fatigue"] = json!(3);
        v["hope_daily"] = json!(0);
        v["hope_weekly"] = json!(0);
        row.state_json = v.to_string();
        assert!(charge(&row, thursday + 86400 * 4).is_err());
    }
    fn traverse(mut run: Run, row: &CharacterRecord) -> usize {
        let monsters = placements(run.map()).unwrap();
        let p = run.room().unwrap();
        assert_eq!(p.body[18] as usize, monsters.len());
        assert!(run.kill(row, &402u32.to_le_bytes()).is_err());
        run.loaded = true;
        assert!(run.advance(0, 0).is_err());
        assert!(run.kill(row, &401u32.to_le_bytes()).is_err());
        for i in 0..monsters.len() {
            let actor = (402 + i as u32).to_le_bytes();
            run.kill(row, &actor).unwrap();
            let size = run.drops.len();
            assert_eq!(run.kill(row, &actor).unwrap()[0].body[2..4], [0; 2]);
            assert_eq!(run.drops.len(), size);
        }
        assert!(run.cleared());
        assert!(run.advance(8, 1).is_err());
        if run.won() {
            assert_eq!(run.path.len(), 8);
            assert_eq!(
                run.drops
                    .values()
                    .filter(|d| crate::hope_gear::is_gear(d.item))
                    .count(),
                1
            );
            run.reward = Some(140);
            let out = run.settle(row, 1000, &[0; 53]).unwrap();
            assert_eq!(out[1].opcode, 35);
            assert_eq!(
                out[1].body[168..172],
                crate::hope_gear::BRIGHT.to_le_bytes()
            );
            assert_eq!(out[1].body[172..176], 140u32.to_le_bytes());
            assert!(run.settle(row, 1001, &[0; 53]).is_err());
            assert!(run.choice(&[2, 0, 1]).is_err());
            run.reward = None;
            assert!(!run.may_retry());
            assert!(run.choice(&[2, 0]).is_err());
            assert_eq!(run.choice(&[2, 0, 1]).unwrap().body, [1, 2, 0]);
            assert!(run.may_retry());
            assert!(!Run::new(row.id, 0, 1002).unwrap().may_retry());
            assert_eq!(run.choice(&[1, 2]).unwrap().body, [1, 1, 2]);
            assert!(!run.may_retry());
            return 1;
        }
        assert!(run.settle(row, 1000, &[0; 53]).is_err());
        let mut ends = 0;
        for &m in run.grid.maps() {
            if let Some(r) = run.cell(m) {
                let mut next = run.clone();
                if next.advance(r.x, r.y).is_ok() {
                    ends += traverse(next, row);
                }
            }
        }
        assert!(ends > 0);
        ends
    }
    #[test]
    fn five_grids_all_forty_paths_advance_by_area_and_award_once() {
        let snap = fixture();
        let row = &snap.characters[0];
        for maze in 0..5 {
            let run = Run::new(row.id, maze, 0).unwrap();
            assert_eq!(run.info().body[7..10], [maze, 8, 1]);
            assert_eq!(traverse(run, row), 8);
        }
    }
    #[test]
    fn grant_weapon_and_shards_once_keep_pending_when_bag_full() {
        let mut snap = fixture();
        let row = &snap.characters[0];
        let gear = i64::from(crate::hope_gear::gear_pool(2, 1).unwrap()[0]);
        let (mut row, slot, update) = receive(&snap, row, gear, NOW).unwrap();
        assert_eq!(slot, 9);
        assert_eq!(update.opcode, 14);
        let mut v = row.state().unwrap();
        v[CLAIM] = json!(200);
        row.state_json = v.to_string();
        snap.characters[0] = row.clone();
        let (settled, slot, _) = receive(&snap, &row, SHARD, NOW).unwrap();
        assert_eq!(slot, 121);
        let items = inventory(&settled.state().unwrap(), NOW);
        assert!(items.contains(&(121, SHARD, 200)));
        assert!(items.contains(&(9, gear, 1)));
        assert!(receive(&snap, &settled, SHARD, NOW).is_err());
        v["inventory"] = json!((121..=152).map(|p| [p, 3037, 1]).collect::<Vec<_>>());
        row.state_json = v.to_string();
        snap.characters[0] = row.clone();
        assert!(receive(&snap, &row, SHARD, NOW).is_err());
        assert_eq!(row.state().unwrap()[CLAIM], 200);
        assert!(charge(&row, NOW).is_err());
        assert_eq!(
            [0, 29, 30, 69, 70, 99].map(fragments),
            [130, 130, 140, 140, 200, 200]
        );
    }
}
