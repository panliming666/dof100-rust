//! CAP-RAID-01 single active party, based on FreshRoot AntonRaid/AntonRaidCatalog.
//! Only the host can verify admission, party membership, costs and a real room
//! completion. A visit is an in-process correlation handle, never client data.
//! Keep a raid in the same session across dungeon returns and both phases.
//! Time arguments are server Unix seconds. No lobby, inventory or SQL side effects.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

pub const DUNGEONS: [u16; 14] = [
    210, 211, 212, 213, 214, 215, 216, 218, 219, 220, 221, 222, 223, 224,
];
pub const TICKET: u32 = 490_014_758;
pub const WEEKLY_CLEAR_LIMIT: u8 = 2;
const PREPARE_SECONDS: u64 = 3;
const PHASE_SECONDS: u64 = 2400;
const BREAK_SECONDS: u64 = 600;
const RECONNECT_SECONDS: u64 = 300;
const FULL_BARRIER: u16 = 10000;
const OPEN: u8 = 0;
const CLOSED: u8 = 2;
const CLEARED: u8 = 3;

/// Native N574 state byte.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum AntonState {
    #[default]
    Recruiting = 0,
    Preparing = 1,
    Fighting = 2,
    Reward = 3,
    Finished = 4,
    Intermission = 5,
    Failed = 6,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AntonError {
    InvalidState,
    StaleTime,
    Disconnected,
    ClosedDungeon,
    Busy,
    StaleVisit,
    BarrierActive,
    InvalidBarrierEvent,
    RewardUnavailable,
    AlreadyGranted,
}

impl std::fmt::Display for AntonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Anton raid: {self:?}")
    }
}
impl std::error::Error for AntonError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AntonVisit {
    id: u64,
    dungeon: u16,
    phase: u8,
}

impl AntonVisit {
    pub fn dungeon(self) -> u16 {
        self.dungeon
    }
    pub fn phase(self) -> u8 {
        self.phase
    }
}

#[derive(Clone, Debug, Default)]
pub struct AntonRaid {
    luke: bool,
    state: AntonState,
    phase: u8,
    last_tick: u64,
    phase_started: u64,
    receipt: Option<[u8; 16]>,
    deadline: u64,
    disconnected: Option<u64>,
    clear_seconds: u32,
    phase_clears: u16,
    deaths: u16,
    visit: Option<AntonVisit>,
    dungeons: BTreeMap<u16, u8>,
    symbols: BTreeMap<u8, u16>,
    // Each dungeon has at most one visible countdown. The internal shield
    // clock is integrated separately and never sent as an N583 timer.
    timers: BTreeMap<u16, (u8, u64)>,
    movie_ack: bool,
    cards: BTreeMap<u8, u8>,
}

impl AntonRaid {
    pub fn luke90() -> Self {
        Self {
            luke: true,
            ..Self::default()
        }
    }
    pub fn is_luke(&self) -> bool {
        self.luke
    }
    pub fn state(&self) -> AntonState {
        self.state
    }
    pub fn phase(&self) -> u8 {
        self.phase
    }
    pub fn deadline(&self) -> u64 {
        self.deadline
    }
    pub fn visit(&self) -> Option<AntonVisit> {
        self.visit
    }
    pub fn phase_clears(&self) -> u16 {
        self.phase_clears
    }
    pub fn clear_seconds(&self) -> u32 {
        self.clear_seconds
    }
    pub fn deaths(&self) -> u16 {
        self.deaths
    }
    pub fn rank(&self) -> u8 {
        match self.deaths {
            0..=1 => 0,
            2..=5 => 1,
            6..=9 => 2,
            _ => 3,
        }
    }
    pub fn dungeon_state(&self, dungeon: u16) -> u8 {
        self.dungeons.get(&dungeon).copied().unwrap_or(CLOSED)
    }
    pub fn symbol(&self, key: u8) -> u16 {
        self.symbols.get(&key).copied().unwrap_or_default()
    }
    pub fn clears(&self, dungeon: u16) -> u16 {
        match dungeon {
            210..=216 => self.symbol((dungeon - 160) as u8),
            218..=224 => self.symbol((dungeon - 161) as u8),
            _ => 0,
        }
    }
    pub fn dungeons(&self) -> impl Iterator<Item = (u16, u8)> + '_ {
        self.dungeons.iter().map(|(&id, &state)| (id, state))
    }
    pub fn symbols(&self) -> impl Iterator<Item = (u8, u16)> + '_ {
        self.symbols.iter().map(|(&k, &v)| (k, v))
    }
    pub fn timers(&self) -> impl Iterator<Item = (u8, u16, u64)> + '_ {
        self.timers.iter().map(|(&d, &(kind, due))| (kind, d, due))
    }

    fn advance(&mut self, now: u64) -> Result<(), AntonError> {
        if now < self.last_tick {
            return Err(AntonError::StaleTime);
        }
        self.tick(now);
        if self.disconnected.is_some() {
            return Err(AntonError::Disconnected);
        }
        Ok(())
    }

    /// Bind the proposed start to one host transaction. Publish this clone
    /// only on a known commit. The receipt remains stable across phase two.
    pub fn prepare_paid(&mut self, now: u64, receipt: [u8; 16]) -> Result<(), AntonError> {
        if self.state != AntonState::Recruiting || self.receipt.is_some() {
            return Err(AntonError::InvalidState);
        }
        self.prepare(now)?;
        self.receipt = Some(receipt);
        Ok(())
    }

    pub fn receipt(&self) -> Option<[u8; 16]> {
        self.receipt
    }

    /// Call after committing entry once. Phase two never starts a new round.
    pub fn prepare(&mut self, now: u64) -> Result<(), AntonError> {
        self.advance(now)?;
        match self.state {
            AntonState::Recruiting => self.countdown(now),
            AntonState::Intermission => self.countdown(now),
            AntonState::Preparing => (),
            _ => return Err(AntonError::InvalidState),
        }
        Ok(())
    }

    fn countdown(&mut self, now: u64) {
        if self.state == AntonState::Intermission {
            self.phase = 1;
        }
        self.state = AntonState::Preparing;
        self.deadline = now.saturating_add(PREPARE_SECONDS);
    }

    fn start(&mut self, now: u64) {
        self.state = AntonState::Fighting;
        self.phase_started = now;
        self.deadline = now.saturating_add(PHASE_SECONDS);
        self.last_tick = now;
        self.clear_seconds = 0;
        self.phase_clears = 0;
        self.deaths = 0;
        self.cards.clear();
        self.movie_ack = false;
        self.close_all();
        if self.luke {
            self.start_luke(now);
            return;
        }
        self.symbols = (1..=12)
            .chain(50..=63)
            .chain(100..=115)
            .chain(120..=127)
            .map(|key| (key, 0))
            .collect();
        if self.phase == 0 {
            self.dungeons.insert(210, OPEN);
        } else {
            self.dungeons.insert(218, OPEN);
            self.dungeons.insert(219, OPEN);
            self.symbols.insert(106, 1);
            self.symbols.insert(110, FULL_BARRIER);
            self.timers.insert(219, (3, now.saturating_add(180)));
        }
    }

    fn close_all(&mut self) {
        self.visit = None;
        self.timers.clear();
        if self.luke {
            self.dungeons.extend(luke::IDS.map(|id| (id, CLOSED)));
            return;
        }
        self.dungeons.extend(DUNGEONS.map(|id| (id, CLOSED)));
    }

    pub fn disconnect(&mut self, now: u64) -> Result<(), AntonError> {
        self.advance(now)?;
        self.disconnected = Some(now);
        Ok(())
    }

    /// Caller must recheck identity and stage eligibility first.
    pub fn reconnect(&mut self, now: u64) -> Result<(), AntonError> {
        if now < self.last_tick {
            return Err(AntonError::StaleTime);
        }
        self.tick(now);
        if self.disconnected.take().is_none() || self.state == AntonState::Failed {
            return Err(AntonError::InvalidState);
        }
        Ok(())
    }

    /// Process overdue objectives in chronological order. A quiet session
    /// must not extend the phase or gain a fresh countdown on the next packet.
    pub fn tick(&mut self, now: u64) -> bool {
        if now < self.last_tick {
            return false;
        }
        let mut changed = false;
        if self
            .disconnected
            .is_some_and(|at| now - at >= RECONNECT_SECONDS)
            && !matches!(self.state, AntonState::Finished | AntonState::Failed)
        {
            self.state = AntonState::Failed;
            self.close_all();
            changed = true;
        }
        if self.state == AntonState::Intermission && now >= self.deadline {
            self.countdown(self.deadline);
            changed = true;
        }
        if self.state == AntonState::Preparing && now >= self.deadline {
            self.start(self.deadline);
            changed = true;
        }
        if self.state == AntonState::Fighting && now >= self.deadline {
            self.state = AntonState::Failed;
            self.close_all();
            changed = true;
        }
        if self.luke {
            self.last_tick = now;
            return changed;
        }
        while let Some((kind, dungeon, due)) = self
            .timers()
            .filter(|&(_, _, due)| due <= now)
            .min_by_key(|&(_, _, due)| due)
        {
            self.recharge(due);
            self.timers.remove(&dungeon);
            changed = true;
            match kind {
                2 | 5 => self.open_timed(dungeon, due),
                3 => {
                    for id in 221..=223 {
                        self.open_timed(id, due);
                    }
                    self.symbols.insert(7, 1);
                    self.symbols.insert(8, 221);
                }
                _ if self.phase == 0 => {
                    self.close_all();
                    self.dungeons.insert(210, OPEN);
                    self.symbols.values_mut().for_each(|value| *value = 0);
                    self.symbols.insert(104, 1);
                }
                _ => {
                    let key = (dungeon - 218) as u8;
                    self.symbols.insert(key, self.symbol(key).saturating_add(1));
                    self.open_timed(dungeon, due);
                }
            }
        }
        self.recharge(now) || changed
    }

    fn open_timed(&mut self, id: u16, now: u64) {
        let seconds = match id {
            211 => 480,
            212 | 214 => 300,
            216 => 360,
            221..=224 => 120,
            _ => unreachable!("not a timed objective"),
        };
        self.dungeons.insert(id, OPEN);
        self.timers.insert(id, (1, now.saturating_add(seconds)));
    }

    fn recover(&mut self, id: u16, now: u64) {
        let seconds = match id {
            211 => 300,
            212 | 214 | 216 => 150,
            221..=224 => 240,
            _ => unreachable!("not a recovering objective"),
        };
        self.dungeons.insert(id, CLEARED);
        self.timers.insert(id, (2, now.saturating_add(seconds)));
    }

    pub fn enter(&mut self, dungeon: u16, now: u64) -> Result<AntonVisit, AntonError> {
        self.advance(now)?;
        if self.state != AntonState::Fighting || self.dungeon_state(dungeon) != OPEN {
            return Err(AntonError::ClosedDungeon);
        }
        if self.visit.is_some() {
            return Err(AntonError::Busy);
        }
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let visit = AntonVisit {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            dungeon,
            phase: self.phase,
        };
        if self.luke && dungeon == 5054 && self.symbol(108) == 0 {
            for id in [5055, 5056] {
                if self.dungeon_state(id) == CLOSED {
                    self.dungeons.insert(id, OPEN);
                }
            }
        }
        self.visit = Some(visit);
        Ok(visit)
    }

    fn validate_visit(&mut self, visit: AntonVisit, now: u64) -> Result<(), AntonError> {
        self.advance(now)?;
        if self.state != AntonState::Fighting || self.visit != Some(visit) {
            return Err(AntonError::StaleVisit);
        }
        Ok(())
    }

    pub fn abort(&mut self, visit: AntonVisit, now: u64) -> Result<(), AntonError> {
        self.validate_visit(visit, now)?;
        self.visit = None;
        Ok(())
    }

    pub fn record_death(&mut self, visit: AntonVisit, now: u64) -> Result<(), AntonError> {
        self.validate_visit(visit, now)?;
        self.deaths = self.deaths.saturating_add(1);
        Ok(())
    }

    /// Only after verified dungeon completion, never from a gate or a raw clear request.
    pub fn clear(&mut self, visit: AntonVisit, now: u64) -> Result<(), AntonError> {
        self.validate_visit(visit, now)?;
        let id = visit.dungeon;
        if id == 219 && self.symbol(111) == 0 {
            return Err(AntonError::BarrierActive);
        }
        self.visit = None;
        self.phase_clears = self.phase_clears.saturating_add(1);
        if self.luke {
            self.clear_luke(id, now);
            return Ok(());
        }
        let count = self.clears(id).saturating_add(1);
        let key = if id < 218 { id - 160 } else { id - 161 };
        self.symbols.insert(key as u8, count);
        match id {
            210 if count == 4 => {
                self.dungeons.insert(210, CLOSED);
                self.symbols.insert(120, 1);
                self.symbols.insert(122, 1);
                self.recover(211, now);
                self.open_timed(212, now);
                self.open_timed(214, now);
                self.dungeons.insert(213, OPEN);
                self.dungeons.insert(215, OPEN);
                self.timers.insert(216, (5, now.saturating_add(20)));
            }
            210 => (),
            213 | 215 => {
                if count == 2 {
                    self.dungeons.insert(id, CLEARED);
                }
                if self.clears(213) == 2 && self.clears(215) == 2 {
                    self.complete(now);
                }
            }
            211 | 212 | 214 | 216 => {
                self.recover(id, now);
                if id == 211 {
                    self.symbols.insert(1, 0);
                }
                if id == 216 {
                    self.symbols.insert(2, 0);
                }
            }
            218 => {
                self.symbols.insert(57, 0);
            }
            219 => {
                self.close_all();
                self.dungeons.insert(220, OPEN);
                self.symbols.insert(7, 0);
            }
            220 if count == 5 => self.complete(now),
            220 => (),
            221..=224 => {
                self.symbols.insert((id - 218) as u8, 0);
                if id == self.symbol(8) {
                    self.symbols.insert(7, 0);
                }
                self.recover(id, now);
            }
            _ => unreachable!("visit was issued by enter"),
        }
        Ok(())
    }

    fn complete(&mut self, now: u64) {
        self.state = AntonState::Reward;
        self.clear_seconds = (now - self.phase_started) as u32;
        self.close_all();
        if self.phase == 0 {
            self.symbols.insert(105, 1);
        }
    }

    // C654 key 110. The host must bind the script event to the current visit.
    pub fn change_barrier(
        &mut self,
        operand: u16,
        operation: u8,
        now: u64,
    ) -> Result<(), AntonError> {
        self.advance(now)?;
        if !matches!(self.visit.map(|v| v.dungeon), Some(218 | 221..=224)) || operand > FULL_BARRIER
        {
            return Err(AntonError::InvalidBarrierEvent);
        }
        let current = self.symbol(110);
        let next = match operation {
            0 => operand,
            1 => (current + operand).min(FULL_BARRIER),
            2 => current.saturating_sub(operand),
            _ => return Err(AntonError::InvalidBarrierEvent),
        };
        self.set_barrier(next);
        Ok(())
    }

    fn recharge(&mut self, now: u64) -> bool {
        let elapsed = now - self.last_tick;
        self.last_tick = now;
        if elapsed == 0 || self.dungeon_state(219) != OPEN || self.symbol(110) == FULL_BARRIER {
            return false;
        }
        let rate = if self.symbol(7) > 0 { 34 } else { 17 };
        let next = u64::from(self.symbol(110)) + elapsed * rate;
        self.set_barrier(next.min(u64::from(FULL_BARRIER)) as u16);
        true
    }

    fn set_barrier(&mut self, next: u16) {
        if self.symbol(110) == next {
            return;
        }
        self.symbols.insert(110, next);
        // Once broken, the barrier stays down until fully recharged.
        if next == 0 || next == FULL_BARRIER {
            let down = u16::from(next == 0);
            self.symbols.insert(126, down);
            self.symbols.insert(111, down);
            self.symbols.insert(127, 1 - down);
        }
    }

    pub fn movie_done(&mut self) -> Result<(), AntonError> {
        if self.state != AntonState::Reward || self.disconnected.is_some() {
            return Err(AntonError::InvalidState);
        }
        self.movie_ack = true;
        Ok(())
    }

    pub fn selected_card(&self, kind: u8) -> Option<u8> {
        self.cards.get(&kind).copied()
    }

    pub fn rewards_complete(&self) -> bool {
        self.cards.len() == 3
    }

    /// Kinds 0/1 are chosen by the user. Kind 3 is server-only after both.
    pub fn check_reward(&self, kind: u8, card: u8) -> Result<(), AntonError> {
        if self.cards.contains_key(&kind) {
            return Err(AntonError::AlreadyGranted);
        }
        if self.state != AntonState::Reward
            || !self.movie_ack
            || self.disconnected.is_some()
            || !matches!(kind, 0 | 1 | 3)
            || card > 3
            || (kind == 3 && (self.cards.len() != 2 || card != 1))
        {
            return Err(AntonError::RewardUnavailable);
        }
        Ok(())
    }

    /// Record only after the host has committed the corresponding reward.
    pub fn reward_granted(&mut self, kind: u8, card: u8) -> Result<(), AntonError> {
        self.check_reward(kind, card)?;
        self.cards.insert(kind, card);
        Ok(())
    }

    pub fn finish_rewards(&mut self, now: u64) -> Result<(), AntonError> {
        self.advance(now)?;
        if self.state != AntonState::Reward || !self.rewards_complete() {
            return Err(AntonError::RewardUnavailable);
        }
        if self.phase == 0 {
            self.state = AntonState::Intermission;
            self.deadline = now.saturating_add(BREAK_SECONDS);
        } else {
            self.state = AntonState::Finished;
            self.deadline = 0;
        }
        Ok(())
    }
}

#[path = "luke90.rs"]
mod luke;

#[cfg(test)]
mod tests {
    use super::*;

    fn fighting() -> AntonRaid {
        let mut raid = AntonRaid::default();
        assert_eq!(raid.state(), AntonState::Recruiting);
        assert!(raid.enter(210, 0).is_err());
        raid.prepare(0).unwrap();
        raid.prepare(1).unwrap();
        assert_eq!(raid.deadline(), 3);
        assert!(raid.enter(210, 2).is_err());
        assert!(raid.tick(3));
        assert_eq!(raid.deadline(), 2403);
        assert_eq!(raid.dungeons().count(), 14);
        assert_eq!(raid.symbols().count(), 50);
        assert_eq!(
            raid.dungeons()
                .filter(|&(_, s)| s == OPEN)
                .collect::<Vec<_>>(),
            [(210, OPEN)]
        );
        raid
    }

    fn complete(raid: &mut AntonRaid, dungeon: u16, now: u64) {
        let visit = raid.enter(dungeon, now).unwrap();
        raid.clear(visit, now).unwrap();
    }

    fn smoke() -> AntonRaid {
        let mut raid = fighting();
        for now in 4..=7 {
            assert!(raid.enter(213, now).is_err());
            complete(&mut raid, 210, now);
        }
        assert_eq!(raid.symbol(50), 4);
        assert_eq!(raid.dungeon_state(210), CLOSED);
        assert_eq!(raid.dungeon_state(211), CLEARED);
        assert_eq!(raid.dungeon_state(212), OPEN);
        assert_eq!(raid.dungeon_state(214), OPEN);
        assert_eq!(raid.dungeon_state(216), CLOSED);
        raid
    }

    fn first_reward() -> AntonRaid {
        let mut raid = smoke();
        for (now, dungeon) in [(8, 213), (9, 215), (10, 215)] {
            complete(&mut raid, dungeon, now);
            assert_eq!(raid.state(), AntonState::Fighting);
        }
        assert!(raid.enter(215, 11).is_err());
        complete(&mut raid, 213, 11);
        assert_eq!(raid.state(), AntonState::Reward);
        assert_eq!(raid.phase(), 0);
        assert_eq!(raid.phase_clears(), 8);
        assert_eq!(raid.clear_seconds(), 8);
        assert!(raid.timers().next().is_none());
        assert_eq!(raid.symbol(105), 1);
        raid
    }

    fn settle(raid: &mut AntonRaid, now: u64) {
        assert_eq!(
            raid.reward_granted(0, 0),
            Err(AntonError::RewardUnavailable)
        );
        raid.movie_done().unwrap();
        assert!(raid.reward_granted(2, 1).is_err());
        assert!(raid.reward_granted(1, 4).is_err());
        raid.reward_granted(1, 2).unwrap();
        assert_eq!(raid.reward_granted(1, 0), Err(AntonError::AlreadyGranted));
        assert_eq!(raid.selected_card(1), Some(2));
        assert!(raid.reward_granted(3, 1).is_err());
        raid.reward_granted(0, 0).unwrap();
        assert!(raid.finish_rewards(now).is_err());
        raid.reward_granted(3, 1).unwrap();
        assert!(raid.rewards_complete());
        raid.finish_rewards(now).unwrap();
        assert!(raid.finish_rewards(now).is_err());
    }

    fn second_phase() -> AntonRaid {
        let mut raid = first_reward();
        settle(&mut raid, 12);
        assert_eq!(raid.state(), AntonState::Intermission);
        assert_eq!(raid.deadline(), 612);
        raid.prepare(13).unwrap();
        assert!(raid.tick(16));
        assert_eq!(raid.state(), AntonState::Fighting);
        assert_eq!(raid.phase(), 1);
        assert_eq!(raid.symbol(110), 10000);
        assert_eq!(raid.phase_clears(), 0);
        assert!(!raid.rewards_complete());
        assert!(raid.enter(220, 16).is_err());
        raid
    }

    #[test]
    fn two_phases_require_down_barrier_volcano_hearts_and_both_settlements() {
        let mut raid = second_phase();
        let volcano = raid.enter(219, 16).unwrap();
        assert_eq!(raid.clear(volcano, 17), Err(AntonError::BarrierActive));
        assert!(raid.change_barrier(0, 0, 17).is_err());
        raid.abort(volcano, 17).unwrap();
        let energy = raid.enter(218, 18).unwrap();
        assert!(raid.change_barrier(10001, 0, 18).is_err());
        assert!(raid.change_barrier(100, 3, 18).is_err());
        raid.change_barrier(10000, 2, 18).unwrap();
        assert_eq!(raid.symbol(111), 1);
        raid.clear(energy, 19).unwrap();
        assert_eq!(raid.symbol(110), 17);
        complete(&mut raid, 219, 20);
        assert!(raid.timers().next().is_none());
        assert!(raid.enter(218, 21).is_err());
        for now in 21..26 {
            assert_eq!(raid.state(), AntonState::Fighting);
            complete(&mut raid, 220, now);
        }
        assert_eq!(raid.state(), AntonState::Reward);
        assert_eq!(raid.clears(220), 5);
        assert_eq!(raid.phase_clears(), 7);
        settle(&mut raid, 26);
        assert_eq!(raid.state(), AntonState::Finished);
        assert!(raid.prepare(27).is_err());
        assert!(!raid.tick(u64::MAX));
    }

    #[test]
    fn timed_defense_resets_active_visit_and_forces_four_new_smoke_clears() {
        let mut raid = smoke();
        raid.tick(27);
        assert_eq!(raid.dungeon_state(216), OPEN);
        complete(&mut raid, 216, 28);
        raid.tick(178);
        assert_eq!(raid.dungeon_state(216), OPEN);
        complete(&mut raid, 213, 180);
        let visit = raid.enter(215, 181).unwrap();
        assert_eq!(raid.clear(visit, 307), Err(AntonError::StaleVisit));
        assert_eq!(raid.clears(213), 0);
        assert_eq!(raid.symbol(104), 1);
        assert_eq!(raid.dungeon_state(210), OPEN);
        assert_eq!(raid.deadline(), 2403);
        assert!(raid.timers().next().is_none());
        assert!(raid.enter(213, 308).is_err());
    }

    #[test]
    fn only_current_server_visit_can_clear_once_and_only_before_deadline() {
        let mut raid = fighting();
        let mut other = fighting();
        let first = raid.enter(210, 4).unwrap();
        assert_eq!(raid.enter(210, 4), Err(AntonError::Busy));
        let foreign = other.enter(210, 4).unwrap();
        assert_eq!(raid.clear(foreign, 5), Err(AntonError::StaleVisit));
        raid.abort(first, 5).unwrap();
        let second = raid.enter(210, 5).unwrap();
        assert!(raid.clear(first, 5).is_err());
        assert_eq!(raid.clear(second, 4), Err(AntonError::StaleTime));
        raid.clear(second, 6).unwrap();
        assert!(raid.clear(second, 6).is_err());
        assert_eq!(raid.clears(210), 1);
        let last = raid.enter(210, 2402).unwrap();
        assert!(raid.clear(last, 2403).is_err());
        assert_eq!(raid.state(), AntonState::Failed);
        assert!(raid.visit().is_none());
        assert!(raid.dungeons().all(|(_, s)| s == CLOSED));
    }

    #[test]
    fn hatchery_uses_elapsed_charge_rates_and_recovery_timer() {
        let mut raid = second_phase();
        let visit = raid.enter(218, 16).unwrap();
        raid.change_barrier(0, 0, 16).unwrap();
        raid.clear(visit, 17).unwrap();
        raid.tick(197);
        assert_eq!(raid.symbol(110), 180 * 17 + 34);
        assert_eq!(raid.symbol(8), 221);
        assert_eq!(raid.dungeon_state(224), CLOSED);
        complete(&mut raid, 221, 197);
        assert_eq!(raid.symbol(7), 0);
        raid.tick(198);
        assert_eq!(raid.symbol(110), 180 * 17 + 34 + 17);
        raid.tick(316);
        assert_eq!(raid.symbol(4), 1);
        assert_eq!(raid.dungeon_state(221), CLEARED);
        raid.tick(437);
        assert_eq!(raid.dungeon_state(221), OPEN);
        raid.tick(650);
        assert_eq!(raid.symbol(110), 10000);
        assert_eq!(raid.symbol(111), 0);
        assert_eq!(raid.symbol(127), 1);
    }

    #[test]
    fn intermission_reconnect_and_timeout_do_not_extend_clocks() {
        let mut raid = first_reward();
        settle(&mut raid, 12);
        assert!(raid.tick(615));
        assert_eq!(raid.phase(), 1);
        assert_eq!(raid.deadline(), 3015);
        raid.disconnect(620).unwrap();
        assert_eq!(raid.enter(218, 630), Err(AntonError::Disconnected));
        raid.reconnect(919).unwrap();
        assert_eq!(raid.state(), AntonState::Fighting);
        assert_eq!(raid.deadline(), 3015);
        raid.disconnect(920).unwrap();
        assert!(raid.reconnect(1220).is_err());
        assert_eq!(raid.state(), AntonState::Failed);
        let mut expired = AntonRaid::default();
        expired.prepare(1).unwrap();
        expired.tick(2404);
        assert_eq!(expired.state(), AntonState::Failed);
    }
}
