//! Closed source-backed activity-off witness for the narrow original C26.
//! A descriptive realm config snapshot is not a selected-role/session lease
//! and does not authorize disassembly, any credit, write or wire response.
use crate::{NativeRealmKey, content_stage::ContentStage};
use std::collections::BTreeSet;

pub const DISASSEMBLY_BATTLE_PASS_EVENT: u16 = 2520;
pub const DISASSEMBLY_JOURNEY_EVENT: u16 = 389;

/// Authoritative realm/config revision, not an account, role or world counter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DisassemblyActivityStamp {
    pub realm: NativeRealmKey,
    pub stage: ContentStage,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActivitySnapshotCompleteness {
    Unknown,
    VerifiedComplete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalActivitySwitch {
    pub id: u16,
    pub enabled: bool,
}

/// The real caller must obtain a validated, complete realm config under
/// the same authority that owns activity changes. No missing file, default,
/// visibility output, client flag, timestamp, or absent DB row is equivalent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DisassemblyActivityObservation<'a> {
    pub stamp: DisassemblyActivityStamp,
    pub completeness: ActivitySnapshotCompleteness,
    pub master_enabled: bool,
    pub switches: &'a [OriginalActivitySwitch],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisassemblyActivityError {
    WrongRealm,
    UnsupportedStage,
    StaleRevision,
    UnknownConfig,
    InvalidConfig,
    MissingRequiredSwitch,
    ActiveEffectsUnsupported,
    ChangedSnapshot,
}

/// Only proves that the two original *activity effects* are effectively off
/// at one complete realm configuration revision. It is intentionally not a
/// proof of a current session, owned gear, material capacity or any commit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosedDisassemblyActivityWitness {
    stamp: DisassemblyActivityStamp,
    master_enabled: bool,
    switches: Vec<OriginalActivitySwitch>,
}

impl ClosedDisassemblyActivityWitness {
    pub fn stamp(&self) -> DisassemblyActivityStamp {
        self.stamp
    }

    /// Future real C26 must revalidate with the actual config authority under
    /// its commit lock and independently verify the current account-role
    /// owner lease, role/account versions, exact request and earned plan.
    pub fn revalidate(
        &self,
        current: DisassemblyActivityObservation<'_>,
        expected: DisassemblyActivityStamp,
    ) -> Result<(), DisassemblyActivityError> {
        use DisassemblyActivityError as E;
        if prove_closed_disassembly_activities(current, expected)? != *self {
            return Err(E::ChangedSnapshot);
        }
        Ok(())
    }
}

/// Original ActivityControl.Enabled(id) uses master && explicit flag only.
/// The dates describe windows/rotation; they do not imply a disabled event.
/// This narrow slice refuses both active effects until their original
/// transactional owners exist, and requires explicitly known flags.
pub fn prove_closed_disassembly_activities(
    current: DisassemblyActivityObservation<'_>,
    expected: DisassemblyActivityStamp,
) -> Result<ClosedDisassemblyActivityWitness, DisassemblyActivityError> {
    use DisassemblyActivityError as E;
    if current.stamp.realm != expected.realm {
        return Err(E::WrongRealm);
    }
    if current.stamp.stage != ContentStage::Level100 || expected.stage != ContentStage::Level100 {
        return Err(E::UnsupportedStage);
    }
    if current.stamp.revision != expected.revision {
        return Err(E::StaleRevision);
    }
    if current.completeness != ActivitySnapshotCompleteness::VerifiedComplete {
        return Err(E::UnknownConfig);
    }
    // Match original signed revision and max256 nonzero distinct event IDs.
    if current.stamp.revision > i64::MAX as u64 || current.switches.len() > 256 {
        return Err(E::InvalidConfig);
    }
    let mut seen = BTreeSet::new();
    let mut pass = None;
    let mut journey = None;
    for &switch in current.switches {
        if switch.id == 0 || !seen.insert(switch.id) {
            return Err(E::InvalidConfig);
        }
        match switch.id {
            DISASSEMBLY_BATTLE_PASS_EVENT => pass = Some(switch.enabled),
            DISASSEMBLY_JOURNEY_EVENT => journey = Some(switch.enabled),
            _ => {}
        }
    }
    let pass = pass.ok_or(E::MissingRequiredSwitch)?;
    let journey = journey.ok_or(E::MissingRequiredSwitch)?;
    if current.master_enabled && (pass || journey) {
        return Err(E::ActiveEffectsUnsupported);
    }
    // Config order has no meaning in the original lookup. Preserve the full
    // validated snapshot content, not just two flags, to detect a same-rev
    // inconsistent observation rather than silently accepting it.
    let mut switches = current.switches.to_vec();
    switches.sort_by_key(|switch| switch.id);
    Ok(ClosedDisassemblyActivityWitness {
        stamp: current.stamp,
        master_enabled: current.master_enabled,
        switches,
    })
}
