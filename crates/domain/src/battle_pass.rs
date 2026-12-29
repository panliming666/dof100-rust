//! 原版 100CN 战令的账号级纯领域切片；不绑定角色、数据库或网络。
//! 活动、账号和时钟由可信调用者核验；此模块本身不实施身份或活动验证。
use crate::{AccountId, battle_pass_catalog as catalog};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePassError {
    WrongAccount,
    Inactive,
    InvalidTime,
    FuturePeriod,
    InvalidState,
    InvalidShopVisit,
    InvalidMissionPosition,
    UnknownMission,
    NotInCurrentPeriod,
    Incomplete,
    AlreadyClaimed,
    WeeklyLimit,
    ExperienceOverflow,
}

impl fmt::Display for BattlePassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "battle pass: {self:?}")
    }
}
impl Error for BattlePassError {}

/// 输入只来自未来可信业务层；不是客户端请求格式或认证凭证。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePassContext {
    pub owner: AccountId,
    pub unix_seconds: i64,
    pub activity_open: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissionCategory {
    Daily,
    Weekly,
    Seasonal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissionProgress {
    pub id: u16,
    pub count: u32,
    pub ready: bool,
    pub claimed: bool,
}

/// 仅任务经验，绝不是道具奖励或已持久化收据。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissionXpClaim {
    pub gained: u32,
    pub level: u8,
    pub experience: u32,
}

/// 整个状态属于账号；角色切换不能重建或重置该状态。
/// 本阶段仅支持显式新建，旧赛季迁移、账号CAS及物品发放尚未建立。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BattlePass {
    owner: AccountId,
    level: u8,
    experience: u32,
    premium: bool,
    anchor_day: Option<i64>,
    weekly_anchor: Option<i64>,
    day: Option<i64>,
    week: Option<i64>,
    last_login_day: Option<i64>,
    daily: Vec<MissionProgress>,
    weekly: Vec<MissionProgress>,
    seasonal: Vec<MissionProgress>,
}

/// C# 的正Unix时间日锚：UTC前一天22:00，北京时间06:00。
/// 负Unix时钟及无法表达的输入拒绝，不推断历史赛季状态。
pub fn pass_day(unix_seconds: i64) -> Result<i64, BattlePassError> {
    if unix_seconds < 0 {
        return Err(BattlePassError::InvalidTime);
    }
    unix_seconds
        .checked_add(7200)
        .map(|s| s / 86400)
        .ok_or(BattlePassError::InvalidTime)
}

// Unix第0日为周四。不要与周一的周历编号混用。
fn week_for(day: i64) -> i64 {
    day - day.rem_euclid(7)
}

/// Read-only observation of the original legacy weekly calendar. It does
/// not return a replacement save, alter mission rows or confer eligibility.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyWeekCalendarObservation {
    pub preserved_rotation: u8,
    pub crossed_thursday: bool,
}

/// Only nonnegative legacy dates are in scope; the caller supplies the clock.
/// Mirrors the source's legacy Monday-anchor branch before any row changes.
pub fn observe_legacy_week_calendar(
    saved_day: i64,
    saved_week: i64,
    anchor_day: i64,
    last_login_day: i64,
    unix_seconds: i64,
) -> Result<LegacyWeekCalendarObservation, BattlePassError> {
    let today = pass_day(unix_seconds)?;
    if [saved_day, saved_week, anchor_day, last_login_day]
        .iter()
        .any(|&value| value < 0)
    {
        return Err(BattlePassError::InvalidState);
    }
    if saved_day > today || last_login_day > today {
        return Err(BattlePassError::FuturePeriod);
    }
    let rounds = ((saved_week - anchor_day) / 7).max(0);
    Ok(LegacyWeekCalendarObservation {
        preserved_rotation: (rounds % catalog::WEEKLY.len() as i64) as u8,
        crossed_thursday: week_for(today) > week_for(saved_day),
    })
}

/// Detached scalar observation of the original capped addition. A numeric
/// threshold is not a mission state, accepted fact, or entitlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CappedCountObservation {
    Unchanged,
    Different {
        capped_count: i32,
        at_numeric_threshold: bool,
    },
}

/// The positive arithmetic input is synthetic or supplied by a future trusted
/// caller, never an actual event. Unchanged has no new Ready-like value.
pub fn observe_capped_count(
    current: i32,
    required: i32,
    increment: i32,
) -> Option<CappedCountObservation> {
    if current < 0 || required <= 0 || current > required || increment <= 0 {
        return None;
    }
    let next = (i64::from(current) + i64::from(increment)).min(i64::from(required)) as i32;
    Some(if next == current {
        CappedCountObservation::Unchanged
    } else {
        CappedCountObservation::Different {
            capped_count: next,
            at_numeric_threshold: next >= required,
        }
    })
}

fn rows(ids: &[u16]) -> Vec<MissionProgress> {
    ids.iter()
        .map(|&id| MissionProgress {
            id,
            count: 0,
            ready: false,
            claimed: false,
        })
        .collect()
}

impl BattlePass {
    pub fn new(owner: AccountId) -> Self {
        Self {
            owner,
            level: 1,
            experience: 0,
            premium: false,
            anchor_day: None,
            weekly_anchor: None,
            day: None,
            week: None,
            last_login_day: None,
            daily: Vec::new(),
            weekly: Vec::new(),
            seasonal: Vec::new(),
        }
    }

    pub fn owner(&self) -> AccountId {
        self.owner
    }
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn experience(&self) -> u32 {
        self.experience
    }
    pub fn day(&self) -> Option<i64> {
        self.day
    }
    pub fn week(&self) -> Option<i64> {
        self.week
    }
    pub fn last_login_day(&self) -> Option<i64> {
        self.last_login_day
    }
    pub fn missions(&self, category: MissionCategory) -> &[MissionProgress] {
        match category {
            MissionCategory::Daily => &self.daily,
            MissionCategory::Weekly => &self.weekly,
            MissionCategory::Seasonal => &self.seasonal,
        }
    }

    fn check_context(&self, context: BattlePassContext) -> Result<i64, BattlePassError> {
        if context.owner != self.owner {
            return Err(BattlePassError::WrongAccount);
        }
        if !context.activity_open {
            return Err(BattlePassError::Inactive);
        }
        let day = pass_day(context.unix_seconds)?;
        if self.day.is_some_and(|prior| prior > day)
            || self.last_login_day.is_some_and(|prior| prior > day)
        {
            return Err(BattlePassError::FuturePeriod);
        }
        Ok(day)
    }

    /// 所有公有更新先计划至副本；合法重放返回false，非法请求原状态不变。
    pub fn refresh(&mut self, context: BattlePassContext) -> Result<bool, BattlePassError> {
        let today = self.check_context(context)?;
        let mut next = self.clone();
        next.refresh_inner(today)?;
        if next == *self {
            return Ok(false);
        }
        *self = next;
        Ok(true)
    }

    fn refresh_inner(&mut self, today: i64) -> Result<(), BattlePassError> {
        let week = week_for(today);
        if self.anchor_day.is_none() && self.weekly_anchor.is_none() {
            self.anchor_day = Some(week);
            self.weekly_anchor = Some(week);
        }
        let anchor = self.anchor_day.ok_or(BattlePassError::InvalidState)?;
        let weekly_anchor = self.weekly_anchor.ok_or(BattlePassError::InvalidState)?;
        if anchor > today || weekly_anchor > week {
            return Err(BattlePassError::InvalidState);
        }
        if self.day.is_none_or(|day| day < today) {
            let i = (today - anchor).rem_euclid(catalog::DAILY.len() as i64) as usize;
            self.daily = rows(&catalog::DAILY[i]);
            self.day = Some(today);
        }
        if self.week.is_none_or(|old| old < week) {
            let i = ((week - weekly_anchor) / 7).rem_euclid(catalog::WEEKLY.len() as i64) as usize;
            self.weekly = rows(&catalog::WEEKLY[i]);
            self.week = Some(week);
        }
        if self.seasonal.is_empty() {
            self.seasonal = rows(&catalog::SEASONAL);
        }
        if self.daily.len() != 6 || self.weekly.len() != 6 || self.seasonal.len() != 32 {
            return Err(BattlePassError::InvalidState);
        }
        // 登录事实只登记实际发生的当天；离线跳日不补历史登录。
        if self.last_login_day.is_none_or(|prior| prior < today) {
            self.apply_fact(30, 1, -1)?;
            self.last_login_day = Some(today);
        }
        Ok(())
    }

    // 任意战斗、交易、通关事实暂不对外开放；只有本模块已证事实可调用。
    fn apply_fact(
        &mut self,
        fact_type: u16,
        count: u32,
        param: i32,
    ) -> Result<(), BattlePassError> {
        if count == 0 {
            return Err(BattlePassError::InvalidState);
        }
        for progress in self
            .daily
            .iter_mut()
            .chain(self.weekly.iter_mut())
            .chain(self.seasonal.iter_mut())
        {
            let mission = catalog::mission(progress.id).ok_or(BattlePassError::UnknownMission)?;
            if progress.claimed || mission.fact_type != fact_type {
                continue;
            }
            if mission.param != -1 && param != mission.param {
                continue;
            }
            let capped =
                (u64::from(progress.count) + u64::from(count)).min(u64::from(mission.required));
            if capped == u64::from(progress.count) {
                continue;
            }
            progress.count = capped as u32;
            progress.ready = progress.count >= mission.required;
        }
        Ok(())
    }

    /// 原商城到访任务ID2；count只用于确认正数，不能作为累积次数。
    /// 必须由已核验到访的可信调用者进入；不实施C1767客户端入口。
    pub fn record_shop_visit(
        &mut self,
        context: BattlePassContext,
        mission_id: u16,
        visit_count: i32,
        reserved: i32,
    ) -> Result<bool, BattlePassError> {
        let today = self.check_context(context)?;
        if mission_id != 2 || visit_count <= 0 || reserved != 0 {
            return Err(BattlePassError::InvalidShopVisit);
        }
        let m = catalog::mission(mission_id).ok_or(BattlePassError::UnknownMission)?;
        if m.fact_type != 11 || m.required != 1 || m.param != -1 {
            return Err(BattlePassError::InvalidState);
        }
        let mut next = self.clone();
        next.refresh_inner(today)?;
        let mut found = false;
        for progress in next.daily.iter_mut().chain(next.weekly.iter_mut()) {
            if progress.id != mission_id {
                continue;
            }
            found = true;
            if !progress.claimed && progress.count < m.required {
                progress.count = m.required;
                progress.ready = true;
            }
        }
        if !found {
            return Err(BattlePassError::NotInCurrentPeriod);
        }
        if next == *self {
            return Ok(false);
        }
        *self = next;
        Ok(true)
    }

    /// 原任务XP领取约束。不发物品、不开通高级资格、不直接保存账号。
    /// 与C#一致，index只做当前类别范围检查，实际任务以所属类别ID查找。
    pub fn claim_mission(
        &mut self,
        context: BattlePassContext,
        category: MissionCategory,
        id: u16,
        index: usize,
    ) -> Result<MissionXpClaim, BattlePassError> {
        let today = self.check_context(context)?;
        let limit = match category {
            MissionCategory::Daily | MissionCategory::Weekly => 6,
            MissionCategory::Seasonal => 32,
        };
        if index >= limit {
            return Err(BattlePassError::InvalidMissionPosition);
        }
        let mission = catalog::mission(id).ok_or(BattlePassError::UnknownMission)?;
        let mut next = self.clone();
        next.refresh_inner(today)?;
        let selected = match category {
            MissionCategory::Daily => &mut next.daily,
            MissionCategory::Weekly => &mut next.weekly,
            MissionCategory::Seasonal => &mut next.seasonal,
        };
        let claimed_count = selected.iter().filter(|row| row.claimed).count();
        let progress = selected
            .iter_mut()
            .find(|row| row.id == id)
            .ok_or(BattlePassError::NotInCurrentPeriod)?;
        if progress.claimed {
            return Err(BattlePassError::AlreadyClaimed);
        }
        if progress.count < mission.required {
            return Err(BattlePassError::Incomplete);
        }
        if category == MissionCategory::Weekly && claimed_count >= catalog::WEEKLY_CLAIM_LIMIT {
            return Err(BattlePassError::WeeklyLimit);
        }
        progress.claimed = true;
        let gained = if category == MissionCategory::Daily && next.premium {
            mission
                .xp
                .checked_mul(catalog::GOLDEN_RATIO)
                .ok_or(BattlePassError::ExperienceOverflow)?
        } else {
            mission.xp
        };
        next.gain_experience(gained)?;
        match category {
            MissionCategory::Daily => next.apply_fact(36, 1, 0)?,
            MissionCategory::Weekly => next.apply_fact(36, 1, 1)?,
            MissionCategory::Seasonal => {}
        }
        let result = MissionXpClaim {
            gained,
            level: next.level,
            experience: next.experience,
        };
        *self = next;
        Ok(result)
    }

    fn gain_experience(&mut self, gained: u32) -> Result<(), BattlePassError> {
        if !(1..=100).contains(&self.level) {
            return Err(BattlePassError::InvalidState);
        }
        let mut xp = u64::from(self.experience) + u64::from(gained);
        let mut level = self.level;
        while level < 100 {
            let cost = u64::from(catalog::XP_FOR_LEVEL[usize::from(level)]);
            if cost == 0 {
                return Err(BattlePassError::InvalidState);
            }
            if xp < cost {
                break;
            }
            xp -= cost;
            level += 1;
        }
        // C#存档字段是有符号Int32；拒绝无法安全表示的状态。
        if xp > i32::MAX as u64 {
            return Err(BattlePassError::ExperienceOverflow);
        }
        self.level = level;
        self.experience = xp as u32;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 7000; // Thursday, exact week epoch.
    fn owner() -> AccountId {
        AccountId::new(1).unwrap()
    }
    fn at(day: i64) -> BattlePassContext {
        BattlePassContext {
            owner: owner(),
            unix_seconds: day * 86400 - 7200,
            activity_open: true,
        }
    }
    fn row(pass: &BattlePass, category: MissionCategory, id: u16) -> MissionProgress {
        *pass.missions(category).iter().find(|r| r.id == id).unwrap()
    }
    fn ids(pass: &BattlePass, category: MissionCategory) -> Vec<u16> {
        pass.missions(category).iter().map(|r| r.id).collect()
    }

    #[test]
    fn fixed_catalog_has_native_rows_and_experience() {
        use std::collections::BTreeSet;
        assert_eq!(catalog::MISSIONS.len(), 89);
        assert_eq!(catalog::DAILY.len(), 127);
        assert_eq!(catalog::WEEKLY.len(), 18);
        assert_eq!(catalog::SEASONAL.len(), 32);
        let unique: BTreeSet<_> = catalog::MISSIONS.iter().map(|r| r.id).collect();
        assert_eq!(unique.len(), catalog::MISSIONS.len());
        for group in catalog::DAILY.iter().chain(catalog::WEEKLY.iter()) {
            assert_eq!(group.iter().collect::<BTreeSet<_>>().len(), 6);
            assert!(group.iter().all(|id| catalog::mission(*id).is_some()));
        }
        assert!(catalog::DAILY.iter().all(|group| group.contains(&2)));
        assert!(
            catalog::SEASONAL
                .iter()
                .all(|id| catalog::mission(*id).is_some())
        );
        assert_eq!(catalog::SEASONAL.iter().collect::<BTreeSet<_>>().len(), 32);
        assert!(catalog::XP_FOR_LEVEL[1..100].iter().all(|v| *v > 0));
        assert_eq!(catalog::XP_FOR_LEVEL[100], 0);
        assert_eq!(catalog::WEEKLY_CLAIM_LIMIT, 3);
    }

    #[test]
    fn day_boundary_and_native_week_anchor() {
        let start = at(START);
        assert_eq!(pass_day(start.unix_seconds - 1), Ok(START - 1));
        assert_eq!(pass_day(start.unix_seconds), Ok(START));
        assert_eq!(week_for(START - 1), START - 7);
        assert_eq!(week_for(START), START);
        assert_eq!(pass_day(-1), Err(BattlePassError::InvalidTime));
        assert_eq!(pass_day(i64::MAX), Err(BattlePassError::InvalidTime));
        let mut pass = BattlePass::new(owner());
        assert_eq!(pass.refresh(at(START + 2)), Ok(true));
        assert_eq!(pass.week(), Some(START));
        assert_eq!(pass.day(), Some(START + 2));
        assert_eq!(ids(&pass, MissionCategory::Daily), catalog::DAILY[2]);
        assert_eq!(ids(&pass, MissionCategory::Weekly), catalog::WEEKLY[0]);
        assert_eq!(ids(&pass, MissionCategory::Seasonal), catalog::SEASONAL);
        assert_eq!(pass.refresh(at(START + 2)), Ok(false));
    }

    #[test]
    fn same_day_noop_and_daily_weekly_rollover_preserve_seasonal() {
        let mut pass = BattlePass::new(owner());
        pass.refresh(at(START)).unwrap();
        pass.record_shop_visit(at(START), 2, 1, 0).unwrap();
        pass.claim_mission(at(START), MissionCategory::Daily, 2, 1)
            .unwrap();
        // Known ready weekly input is private synthetic test data, not a public arbitrary fact.
        pass.weekly[0].count = catalog::mission(pass.weekly[0].id).unwrap().required;
        pass.weekly[0].ready = true;
        let week = pass.weekly.clone();
        let season = pass.seasonal.clone();
        let same = pass.clone();
        assert_eq!(pass.refresh(at(START)), Ok(false));
        assert_eq!(pass, same);
        assert_eq!(pass.refresh(at(START + 1)), Ok(true));
        assert_eq!(ids(&pass, MissionCategory::Daily), catalog::DAILY[1]);
        assert_eq!(row(&pass, MissionCategory::Daily, 2).count, 0);
        assert_eq!(pass.weekly, week);
        assert_eq!(pass.seasonal, season);
        pass.refresh(at(START + 7)).unwrap();
        assert_eq!(ids(&pass, MissionCategory::Weekly), catalog::WEEKLY[1]);
        assert!(pass.weekly.iter().all(|m| m.count == 0 && !m.claimed));
        assert_eq!(pass.seasonal, season);
    }

    #[test]
    fn private_scalar_fact_preserves_ready_on_equal_count_and_clamps_over_cap() {
        // Detached private fixture only; no activity, public fact, or claim.
        let mission = catalog::mission(2).unwrap();
        let mut pass = BattlePass::new(owner());
        pass.daily = rows(&[mission.id]);
        pass.daily[0].count = mission.required;
        pass.daily[0].ready = false;
        let prior = pass.clone();
        assert_eq!(pass.apply_fact(mission.fact_type, 1, mission.param), Ok(()));
        assert_eq!(pass, prior);

        // The source equality check is not an >= guard: a stored over-cap
        // count must be clamped and its numerical Ready flag recomputed.
        pass.daily[0].count = mission.required + 1;
        let mut expected = pass.clone();
        expected.daily[0].count = mission.required;
        expected.daily[0].ready = true;
        assert_eq!(pass.apply_fact(mission.fact_type, 1, mission.param), Ok(()));
        assert_eq!(pass, expected);
    }

    #[test]
    fn both_future_dates_reject_all_operations_without_mutation() {
        for login_only in [false, true] {
            let mut pass = BattlePass::new(owner());
            pass.refresh(at(START)).unwrap();
            pass.record_shop_visit(at(START), 2, 1, 0).unwrap();
            if login_only {
                pass.last_login_day = Some(START + 1);
            } else {
                pass.day = Some(START + 1);
            }
            let prior = pass.clone();
            assert_eq!(pass.refresh(at(START)), Err(BattlePassError::FuturePeriod));
            assert_eq!(
                pass.record_shop_visit(at(START), 2, 1, 0),
                Err(BattlePassError::FuturePeriod)
            );
            assert_eq!(
                pass.claim_mission(at(START), MissionCategory::Daily, 2, 1),
                Err(BattlePassError::FuturePeriod)
            );
            assert_eq!(pass, prior);
        }
    }

    #[test]
    fn account_and_activity_boundaries_do_not_initialize_pass() {
        let mut pass = BattlePass::new(owner());
        let prior = pass.clone();
        let mut context = at(START);
        context.owner = AccountId::new(2).unwrap();
        assert_eq!(pass.refresh(context), Err(BattlePassError::WrongAccount));
        assert_eq!(
            pass.record_shop_visit(context, 2, 1, 0),
            Err(BattlePassError::WrongAccount)
        );
        assert_eq!(
            pass.claim_mission(context, MissionCategory::Daily, 2, 1),
            Err(BattlePassError::WrongAccount)
        );
        context.owner = owner();
        context.activity_open = false;
        assert_eq!(pass.refresh(context), Err(BattlePassError::Inactive));
        assert_eq!(
            pass.record_shop_visit(context, 2, 1, 0),
            Err(BattlePassError::Inactive)
        );
        assert_eq!(
            pass.claim_mission(context, MissionCategory::Daily, 2, 1),
            Err(BattlePassError::Inactive)
        );
        assert_eq!(pass, prior);
    }

    #[test]
    fn shop_fact_is_capped_and_idempotent_even_after_claim() {
        let mut pass = BattlePass::new(owner());
        let prior = pass.clone();
        for (id, count, reserved) in [(1, 1, 0), (2, 0, 0), (2, -1, 0), (2, 1, 1)] {
            assert_eq!(
                pass.record_shop_visit(at(START), id, count, reserved),
                Err(BattlePassError::InvalidShopVisit)
            );
            assert_eq!(pass, prior);
        }
        assert_eq!(pass.record_shop_visit(at(START), 2, i32::MAX, 0), Ok(true));
        assert_eq!(row(&pass, MissionCategory::Daily, 2).count, 1);
        assert!(row(&pass, MissionCategory::Daily, 2).ready);
        assert_eq!(row(&pass, MissionCategory::Daily, 1).count, 0);
        let first = pass.clone();
        assert_eq!(pass.record_shop_visit(at(START), 2, 1, 0), Ok(false));
        assert_eq!(pass, first);
        let claim = pass
            .claim_mission(at(START), MissionCategory::Daily, 2, 1)
            .unwrap();
        assert_eq!(
            claim,
            MissionXpClaim {
                gained: 200,
                level: 1,
                experience: 200
            }
        );
        assert_eq!(pass.record_shop_visit(at(START), 2, 1, 0), Ok(false));
        assert!(row(&pass, MissionCategory::Daily, 2).claimed);
        for id in [71, 72, 88] {
            assert_eq!(row(&pass, MissionCategory::Seasonal, id).count, 1);
        }
        for id in [73, 74, 89] {
            assert_eq!(row(&pass, MissionCategory::Seasonal, id).count, 0);
        }
    }

    #[test]
    fn rejected_claim_has_no_refresh_or_experience_side_effect() {
        let mut pass = BattlePass::new(owner());
        let fresh = pass.clone();
        assert_eq!(
            pass.claim_mission(at(START), MissionCategory::Daily, 2, 1),
            Err(BattlePassError::Incomplete)
        );
        assert_eq!(pass, fresh);
        pass.refresh(at(START)).unwrap();
        let prior = pass.clone();
        assert_eq!(
            pass.claim_mission(at(START), MissionCategory::Daily, 2, 6),
            Err(BattlePassError::InvalidMissionPosition)
        );
        assert_eq!(
            pass.claim_mission(at(START), MissionCategory::Weekly, 2, 0),
            Err(BattlePassError::NotInCurrentPeriod)
        );
        assert_eq!(
            pass.claim_mission(at(START), MissionCategory::Daily, 65535, 0),
            Err(BattlePassError::UnknownMission)
        );
        assert_eq!(pass, prior);
        pass.record_shop_visit(at(START), 2, 1, 0).unwrap();
        pass.claim_mission(at(START), MissionCategory::Daily, 2, 1)
            .unwrap();
        let claimed = pass.clone();
        assert_eq!(
            pass.claim_mission(at(START), MissionCategory::Daily, 2, 1),
            Err(BattlePassError::AlreadyClaimed)
        );
        assert_eq!(pass, claimed);
    }

    #[test]
    fn login_counts_observed_days_only_and_levels_use_original_xp() {
        let mut pass = BattlePass::new(owner());
        pass.refresh(at(START)).unwrap();
        // Weekly rotation 3 contains native login task 23. Missed days are not backfilled.
        let day = START + 21;
        pass.refresh(at(day)).unwrap();
        assert_eq!(row(&pass, MissionCategory::Weekly, 23).count, 1);
        assert_eq!(pass.refresh(at(day)), Ok(false));
        assert_eq!(pass.last_login_day(), Some(day));
        pass.refresh(at(day + 2)).unwrap();
        assert_eq!(row(&pass, MissionCategory::Weekly, 23).count, 2);
        pass.refresh(at(day + 3)).unwrap();
        assert!(row(&pass, MissionCategory::Weekly, 23).ready);
        pass.refresh(at(day + 4)).unwrap();
        assert_eq!(row(&pass, MissionCategory::Weekly, 23).count, 3);
        let claim = pass
            .claim_mission(at(day + 4), MissionCategory::Weekly, 23, 1)
            .unwrap();
        assert_eq!(
            claim,
            MissionXpClaim {
                gained: 4500,
                level: 5,
                experience: 500
            }
        );
        for id in [73, 74, 89] {
            assert_eq!(row(&pass, MissionCategory::Seasonal, id).count, 1);
        }
    }

    #[test]
    fn weekly_three_limit_and_thursday_reset() {
        let mut pass = BattlePass::new(owner());
        pass.refresh(at(START)).unwrap();
        // Explicit internal fixture seeds ready rows from real weekly catalog;
        // no public gameplay fact generator is exposed.
        for progress in &mut pass.weekly {
            progress.count = catalog::mission(progress.id).unwrap().required;
            progress.ready = true;
        }
        let chosen: Vec<_> = pass.weekly.iter().map(|r| r.id).collect();
        for (index, id) in chosen.iter().take(3).enumerate() {
            assert!(
                pass.claim_mission(at(START), MissionCategory::Weekly, *id, index)
                    .is_ok()
            );
        }
        let before = pass.clone();
        assert_eq!(
            pass.claim_mission(at(START), MissionCategory::Weekly, chosen[3], 3),
            Err(BattlePassError::WeeklyLimit)
        );
        assert_eq!(pass, before);
        assert_eq!(row(&pass, MissionCategory::Seasonal, 73).count, 3);
        pass.refresh(at(START + 7)).unwrap();
        assert_eq!(pass.weekly.iter().filter(|r| r.claimed).count(), 0);
        assert_eq!(row(&pass, MissionCategory::Seasonal, 73).count, 3);
    }

    #[test]
    fn premium_multiplier_and_ordinary_max_level_xp_are_only_internal_fixtures() {
        let mut pass = BattlePass::new(owner());
        pass.refresh(at(START)).unwrap();
        // Existing trusted premium state is fixture only, no purchase or activation API.
        pass.premium = true;
        pass.level = 99;
        pass.experience = 9800;
        pass.record_shop_visit(at(START), 2, 1, 0).unwrap();
        let claim = pass
            .claim_mission(at(START), MissionCategory::Daily, 2, 1)
            .unwrap();
        assert_eq!(
            claim,
            MissionXpClaim {
                gained: 400,
                level: 100,
                experience: 200
            }
        );
        pass.refresh(at(START + 1)).unwrap();
        pass.record_shop_visit(at(START + 1), 2, 1, 0).unwrap();
        pass.experience = i32::MAX as u32;
        let before = pass.clone();
        assert_eq!(
            pass.claim_mission(at(START + 1), MissionCategory::Daily, 2, 1),
            Err(BattlePassError::ExperienceOverflow)
        );
        assert_eq!(pass, before);
    }

    #[test]
    fn rotation_indexes_wrap_at_the_real_catalog_lengths() {
        let mut pass = BattlePass::new(owner());
        pass.refresh(at(START)).unwrap();
        pass.refresh(at(START + 126)).unwrap();
        assert_eq!(ids(&pass, MissionCategory::Weekly), catalog::WEEKLY[0]);
        pass.refresh(at(START + 127)).unwrap();
        assert_eq!(ids(&pass, MissionCategory::Daily), catalog::DAILY[0]);
        assert_eq!(ids(&pass, MissionCategory::Seasonal), catalog::SEASONAL);
    }
}

mod ordinary_snapshot;
pub use ordinary_snapshot::{
    ORDINARY_BATTLE_PASS_BODY_BYTES, ORDINARY_BATTLE_PASS_CATALOG_GENERATION,
};

pub mod native_quest_handin;
