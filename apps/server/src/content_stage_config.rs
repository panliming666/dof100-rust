//! Trusted host configuration only. No client field, live startup, or realm persistence.
use dof100_domain::content_stage::{ContentStage, ContentStageError, ProgressionPolicy};
use std::ffi::OsStr;

pub const CONTENT_STAGE_ENV: &str = "DOF100_CONTENT_STAGE";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostContentStageError {
    NonUnicode,
    InvalidSetting(ContentStageError),
    DowngradeForbidden {
        authoritative: ContentStage,
        requested: ContentStage,
    },
    ExplicitUpgradeRequired {
        authoritative: ContentStage,
        requested: ContentStage,
    },
}

/// The operator's requested configuration, not authority to change a stored realm.
/// The actual host must read its realm's stage and full current role state under
/// the repository's lock before enabling actions with this requested policy.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HostContentStageConfig {
    requested: ContentStage,
}

impl HostContentStageConfig {
    /// Absent setting preserves the original 100CN stage. Present invalid input
    /// (including the empty string) is an error, never a fallback.
    pub fn parse(value: Option<&OsStr>) -> Result<Self, HostContentStageError> {
        let requested = match value {
            None => ContentStage::default(),
            Some(value) => value
                .to_str()
                .ok_or(HostContentStageError::NonUnicode)?
                .parse()
                .map_err(HostContentStageError::InvalidSetting)?,
        };
        Ok(Self { requested })
    }

    /// Read only the explicit host setting; does not read user data or other
    /// environment keys. No startup side effect or persistent transition.
    pub fn from_environment() -> Result<Self, HostContentStageError> {
        Self::parse(std::env::var_os(CONTENT_STAGE_ENV).as_deref())
    }

    pub const fn requested(self) -> ContentStage {
        self.requested
    }

    pub const fn requested_policy(self) -> ProgressionPolicy {
        ProgressionPolicy::new(self.requested)
    }

    /// Pure equality check against a stage supplied by trusted storage code.
    /// This does not authenticate that observation, inspect any role, or authorize
    /// an upgrade. A higher requested setting must not silently change storage.
    pub fn check_authoritative_stage(
        self,
        authoritative: ContentStage,
    ) -> Result<(), HostContentStageError> {
        if self.requested == authoritative {
            return Ok(());
        }
        if authoritative.upgrade_to(self.requested).is_err() {
            return Err(HostContentStageError::DowngradeForbidden {
                authoritative,
                requested: self.requested,
            });
        }
        Err(HostContentStageError::ExplicitUpgradeRequired {
            authoritative,
            requested: self.requested,
        })
    }

    /// Historical schemas without a stage field are original CN100 only.
    /// No inference from a roster's highest level may change that identity.
    pub fn check_historical_cn100(self) -> Result<(), HostContentStageError> {
        self.check_authoritative_stage(ContentStage::Level100)
    }
}
