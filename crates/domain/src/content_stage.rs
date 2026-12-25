//! Optional server progression policy: staged 86/90/95/100 content and level caps.
//! The original CN100 level/EXP model stays unchanged; no historical rebalancing or
//! inferred dungeon catalog. Stage configuration and actual grants belong to the host.
use crate::native_level_progression::{
    LevelProgressionPlan, OriginalLevelXp, experience_for_level,
};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum ContentStage {
    Level86 = 86,
    Level90 = 90,
    Level95 = 95,
    #[default]
    Level100 = 100,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentStageError {
    UnsupportedStage,
    Downgrade,
    RoleBeyondConfiguredCap,
}

impl TryFrom<u8> for ContentStage {
    type Error = ContentStageError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            86 => Ok(Self::Level86),
            90 => Ok(Self::Level90),
            95 => Ok(Self::Level95),
            100 => Ok(Self::Level100),
            _ => Err(ContentStageError::UnsupportedStage),
        }
    }
}

impl FromStr for ContentStage {
    type Err = ContentStageError;

    /// Only the four exact supported configuration spellings. Missing configuration
    /// is interpreted by the host using Default, not by silently accepting invalid text.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "86" => Ok(Self::Level86),
            "90" => Ok(Self::Level90),
            "95" => Ok(Self::Level95),
            "100" => Ok(Self::Level100),
            _ => Err(ContentStageError::UnsupportedStage),
        }
    }
}

impl ContentStage {
    pub const fn max_level(self) -> u8 {
        self as u8
    }

    /// Stage changes are monotonic; reapplying the current stage is idempotent.
    pub fn upgrade_to(self, target: Self) -> Result<Self, ContentStageError> {
        if target < self {
            Err(ContentStageError::Downgrade)
        } else {
            Ok(target)
        }
    }
}

/// Requirement from a source-verified catalog maintained by trusted server code.
/// Descriptive data only, not authority to enter content or a client-supplied proof.
/// No concrete stage-by-dungeon assignments are invented here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentRequirement {
    Verified(ContentStage),
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentAdmission {
    Allowed,
    OriginalDenied,
    UnknownRequirement,
    StageLocked,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProgressionPolicy {
    stage: ContentStage,
}

/// Existing original EXP arithmetic/point allowance plus the amount deliberately
/// discarded at an optional earlier stage cap. No XP banking or other reward alteration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageExperiencePlan {
    pub original: LevelProgressionPlan,
    pub discarded_at_stage_cap: u64,
}

impl ProgressionPolicy {
    pub const fn new(stage: ContentStage) -> Self {
        Self { stage }
    }

    pub const fn stage(self) -> ContentStage {
        self.stage
    }

    pub const fn max_level(self) -> u8 {
        self.stage.max_level()
    }

    pub fn upgrade_to(self, target: ContentStage) -> Result<Self, ContentStageError> {
        Ok(Self::new(self.stage.upgrade_to(target)?))
    }

    /// Earlier optional stages stop exactly at the original cumulative threshold
    /// of their maximum level. CN100 has *no new cumulative XP clamp*: its existing
    /// original saturation/cap accounting behavior is left entirely unchanged.
    pub fn capped_experience(self) -> Option<u64> {
        if self.stage == ContentStage::Level100 {
            None
        } else {
            // Every enum variant is a valid original level; mapping retains one threshold authority.
            experience_for_level(self.max_level()).ok()
        }
    }

    /// Reject an incompatible preexisting role, even when its displayed level equals
    /// the stage cap but cumulative XP already exceeds the exact threshold. No repair/downgrade.
    pub fn validate_existing(self, current: OriginalLevelXp) -> Result<(), ContentStageError> {
        if current.level() > self.max_level()
            || self
                .capped_experience()
                .is_some_and(|cap| current.total_exp() > cap)
        {
            return Err(ContentStageError::RoleBeyondConfiguredCap);
        }
        Ok(())
    }

    /// Amount already verified by an actual reward authority; this policy is not a grant.
    /// Gold, items, other progression and content authorization remain separate.
    pub fn plan_verified_amount(
        self,
        current: OriginalLevelXp,
        amount: u64,
    ) -> Result<StageExperiencePlan, ContentStageError> {
        self.validate_existing(current)?;
        let admitted = self
            .capped_experience()
            .map_or(amount, |cap| amount.min(cap - current.total_exp()));
        Ok(StageExperiencePlan {
            original: current.plan_verified_amount(admitted),
            discarded_at_stage_cap: amount - admitted,
        })
    }

    /// Combine a real existing original gate with independently verified stage metadata.
    /// An earlier stage fails closed on unknown content; default CN100 preserves original
    /// behavior including content with no stage annotation. This is NOT a content catalog.
    pub fn admit_content(
        self,
        original_allowed: bool,
        requirement: ContentRequirement,
    ) -> ContentAdmission {
        use ContentAdmission as A;
        if !original_allowed {
            return A::OriginalDenied;
        }
        if self.stage == ContentStage::Level100 {
            return A::Allowed;
        }
        match requirement {
            ContentRequirement::Unknown => A::UnknownRequirement,
            ContentRequirement::Verified(required) if required > self.stage => A::StageLocked,
            ContentRequirement::Verified(_) => A::Allowed,
        }
    }
}
