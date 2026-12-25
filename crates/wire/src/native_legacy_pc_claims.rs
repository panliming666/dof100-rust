//! Ordinary Legacy PC-room daily claim status, prepared-only.
//! Current account login and current selected role's effective rental claim
//! must be observed under the same real service-day authority. No grant,
//! day reset, launcher fallback, selection, authorization or publication.
use crate::{MessageKey, WireError};

pub const LEGACY_PC_LOGIN1505_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1505,
};
pub const LEGACY_PC_RENTALBOX1627_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1627,
};
pub const LEGACY_PC_RENTAL1740_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1740,
};

// Same nonnegative, original supported host clock range as the closed
// native birth/entry FatigueDay (UTC+08:00 06:00), not a day reset policy.
const MAX_DAY_ORDINAL: i64 = 2_932_896;

/// Host-local identity and current service-day ordinal. These fields are
/// only used to reject cross-scope projections; they are not wire data or
/// an authentication proof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacyPcClaimScope {
    pub account_id: u64,
    pub role_id: u64,
    pub day_ordinal: i64,
}
impl LegacyPcClaimScope {
    fn valid(self) -> bool {
        self.account_id != 0
            && (1..=u64::from(u16::MAX)).contains(&self.role_id)
            && (0..=MAX_DAY_ORDINAL).contains(&self.day_ordinal)
    }
}

/// Actual effective current-day observation. The host must evaluate the
/// account's login receipt and selected role's rental receipt, including
/// the original legacy Box=true rule, using the real account authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedLegacyPcClaims {
    pub scope: LegacyPcClaimScope,
    pub account_login_claimed: bool,
    pub selected_role_effectively_rented: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinaryLegacyPcClaimFacts {
    pub current_scope: LegacyPcClaimScope,
    pub observed_perks: Option<(u8, bool)>,
    pub observed_claims: Option<ObservedLegacyPcClaims>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedLegacyPcClaimStatus {
    login1505: [u8; 5],
    rentalbox1627: [u8; 1],
    rental1740: [u8; 1],
}
impl PreparedLegacyPcClaimStatus {
    /// Only observed Legacy room2/no diamond and actual same-scope claims.
    /// Unknown, stale/future day, changed account/role or other grades are
    /// refused. This type never interprets missing records as unclaimed.
    pub fn new(facts: Option<OrdinaryLegacyPcClaimFacts>) -> Result<Self, WireError> {
        let facts = facts.ok_or(WireError::InvalidBodyValue)?;
        let claims = facts.observed_claims.ok_or(WireError::InvalidBodyValue)?;
        if facts.observed_perks != Some((2, false))
            || !facts.current_scope.valid()
            || claims.scope != facts.current_scope
        {
            return Err(WireError::InvalidBodyValue);
        }
        // For explicitly observed Legacy room2, HasRewardGrade and Epic
        // are true. The original flags therefore reflect each separate
        // effective account-day/role-day receipt; Epic is not a claim.
        Ok(Self {
            login1505: [0, 0, 0, 0, u8::from(claims.account_login_claimed)],
            rentalbox1627: [u8::from(claims.selected_role_effectively_rented)],
            rental1740: [1],
        })
    }

    pub fn login1505(&self) -> &[u8; 5] {
        &self.login1505
    }

    pub fn rentalbox1627(&self) -> &[u8; 1] {
        &self.rentalbox1627
    }

    pub fn rental1740(&self) -> &[u8; 1] {
        &self.rental1740
    }
}
