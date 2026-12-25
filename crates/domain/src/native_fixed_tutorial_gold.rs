//! Original fixed 7115 tutorial gold pickup planning only.
use crate::native_tutorial::{NativeTutorialRun, TutorialScope};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedTutorialGoldRule {
    pub map: u32,
    pub actor: u16,
    pub key: u16,
    pub counter: u8,
    pub gold: u32,
}

/// Numeric facts of the original fixed Op38_Clear170 and pickup handler.
/// Neither unknown actor nor caller-supplied amount is an award rule.
pub fn fixed_tutorial_gold_rule(key: u16) -> Option<FixedTutorialGoldRule> {
    match key {
        415 => Some(FixedTutorialGoldRule {
            map: 53129,
            actor: 412,
            key,
            counter: 1,
            gold: 18,
        }),
        421 => Some(FixedTutorialGoldRule {
            map: 53130,
            actor: 416,
            key,
            counter: 2,
            gold: 17,
        }),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixedGoldError {
    UnsupportedTutorial,
    AlreadyLoaded,
    WrongRun,
    Stale,
    WrongRoom,
    UnknownKey,
    WrongActor,
    WrongPublication,
    AlreadyPublished,
    NotPublished,
    AlreadyPlanned,
    GoldOutOfBounds,
}

/// An independent trusted combat observation of a confirmed actor death.
/// Not a C39 message, raw client confirmation or a mechanism for proving death.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedTutorialActorDeath {
    pub scope: TutorialScope,
    pub map: u32,
    pub actor: u16,
}

/// A separate trusted host observation that the exact native Op38_Clear170
/// drop was actually published; these fields must match the fixed rule.
/// No packet building or genuine network publication is implemented here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedTutorialGoldPublication {
    pub scope: TutorialScope,
    pub map: u32,
    pub actor: u16,
    pub key: u16,
    pub counter: u8,
    pub gold: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PendingFixedGold {
    scope: TutorialScope,
    rule: FixedTutorialGoldRule,
}

impl PendingFixedGold {
    pub fn rule(&self) -> FixedTutorialGoldRule {
        self.rule
    }
    pub fn scope(&self) -> TutorialScope {
        self.scope
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedGoldPickupPlan {
    pub pending: PendingFixedGold,
    pub gold_before: u32,
    pub gold_after: u32,
}

/// Pure run-local planning state. The trusted host creates exactly one at
/// run start. It is not a persistent role wallet, actual pickup, or receipt
/// for a real committed gold award. One successful plan per known run/key.
#[derive(Debug, Eq, PartialEq)]
pub struct NativeFixedTutorialGold {
    origin: TutorialScope,
    published: [Option<PendingFixedGold>; 2],
    planned: [bool; 2],
}

impl NativeFixedTutorialGold {
    pub fn for_run(run: &NativeTutorialRun) -> Result<Self, FixedGoldError> {
        if run.route().dungeon != 7115 || run.route().job != 0 {
            return Err(FixedGoldError::UnsupportedTutorial);
        }
        if !run.fixed_gold_can_start() {
            return Err(FixedGoldError::AlreadyLoaded);
        }
        Ok(Self {
            origin: run.scope(),
            published: [None; 2],
            planned: [false; 2],
        })
    }

    fn index(key: u16) -> Result<usize, FixedGoldError> {
        match key {
            415 => Ok(0),
            421 => Ok(1),
            _ => Err(FixedGoldError::UnknownKey),
        }
    }

    fn verify_current(
        &self,
        run: &NativeTutorialRun,
        scope: TutorialScope,
        map: u32,
    ) -> Result<(), FixedGoldError> {
        use FixedGoldError as E;
        if run.route().dungeon != 7115 || run.route().job != 0 {
            return Err(E::UnsupportedTutorial);
        }
        if scope.owner != self.origin.owner
            || scope.character != self.origin.character
            || scope.run != self.origin.run
            || run.scope().owner != self.origin.owner
            || run.scope().character != self.origin.character
            || run.scope().run != self.origin.run
        {
            return Err(E::WrongRun);
        }
        if scope != run.scope() || scope.revision < self.origin.revision {
            return Err(E::Stale);
        }
        if run.fixed_gold_loaded_room().map(|r| r.map) != Some(map) {
            return Err(E::WrongRoom);
        }
        Ok(())
    }

    /// Require both independent, current trusted facts. A caller cannot
    /// request a desired amount or publish a drop merely by naming a key.
    pub fn observe_published(
        &mut self,
        run: &NativeTutorialRun,
        death: TrustedTutorialActorDeath,
        publication: TrustedTutorialGoldPublication,
    ) -> Result<PendingFixedGold, FixedGoldError> {
        use FixedGoldError as E;
        self.verify_current(run, death.scope, death.map)?;
        self.verify_current(run, publication.scope, publication.map)?;
        let rule = fixed_tutorial_gold_rule(publication.key).ok_or(E::UnknownKey)?;
        if death.map != rule.map || publication.map != rule.map {
            return Err(E::WrongRoom);
        }
        if death.actor != rule.actor || publication.actor != rule.actor {
            return Err(E::WrongActor);
        }
        if publication.counter != rule.counter || publication.gold != rule.gold {
            return Err(E::WrongPublication);
        }
        let index = Self::index(rule.key)?;
        if self.published[index].is_some() {
            return Err(E::AlreadyPublished);
        }
        let pending = PendingFixedGold {
            scope: publication.scope,
            rule,
        };
        self.published[index] = Some(pending);
        Ok(pending)
    }

    /// Prepare the existing pure one-shot plan on a staged planning state.
    /// Keep this state untouched until the real storage caller succeeds; a
    /// failed write or rejected CAS cannot consume a published candidate.
    pub fn staged_pickup(
        &self,
        run: &NativeTutorialRun,
        scope: TutorialScope,
        key: u16,
        trusted_gold: u64,
    ) -> Result<(Self, FixedGoldPickupPlan), FixedGoldError> {
        let mut staged = Self {
            origin: self.origin,
            published: self.published,
            planned: self.planned,
        };
        let plan = staged.plan_pickup(run, scope, key, trusted_gold)?;
        Ok((staged, plan))
    }

    /// Pure one-shot pickup plan on a trusted current gold observation. No
    /// wallet changes, reward execution or storage commit occur here.
    pub fn plan_pickup(
        &mut self,
        run: &NativeTutorialRun,
        scope: TutorialScope,
        key: u16,
        trusted_gold: u64,
    ) -> Result<FixedGoldPickupPlan, FixedGoldError> {
        use FixedGoldError as E;
        let rule = fixed_tutorial_gold_rule(key).ok_or(E::UnknownKey)?;
        self.verify_current(run, scope, rule.map)?;
        let index = Self::index(key)?;
        if self.planned[index] {
            return Err(E::AlreadyPlanned);
        }
        let pending = self.published[index].ok_or(E::NotPublished)?;
        // This narrow slice never carries publication proof across a room or
        // observation-version change. A stale proof cannot be refreshed by
        // another raw pickup request.
        if pending.scope != scope {
            return Err(E::Stale);
        }
        let gold_before = u32::try_from(trusted_gold).map_err(|_| E::GoldOutOfBounds)?;
        let gold_after = gold_before
            .checked_add(rule.gold)
            .filter(|&gold| gold <= i32::MAX as u32)
            .ok_or(E::GoldOutOfBounds)?;
        self.planned[index] = true;
        Ok(FixedGoldPickupPlan {
            pending,
            gold_before,
            gold_after,
        })
    }
}
