//! Offline original N1850/N1851 body projection from a genuine ordinary committed receipt.
use crate::CommittedBattlePass;
use dof100_domain::{
    AccountId,
    battle_pass::{MissionCategory, ORDINARY_BATTLE_PASS_BODY_BYTES},
};
use dof100_storage::{BattlePassVersion, CharacterVersion};
use dof100_wire::{BattlePass1851Row, OrdinaryBattlePass1850, OrdinaryBattlePass1851, WireError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePassProjectionError {
    WrongOwnerOrCharacter,
    StaleVersion,
    UnavailableState,
    Wire(WireError),
}

/// The known two bodies only. No N1852 reward bitmap, ACK, frame or network send.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrdinaryBattlePassProjection {
    status: OrdinaryBattlePass1850,
    missions: OrdinaryBattlePass1851,
}
impl OrdinaryBattlePassProjection {
    pub fn status(&self) -> OrdinaryBattlePass1850 {
        self.status
    }
    pub fn missions(&self) -> &OrdinaryBattlePass1851 {
        &self.missions
    }
}

impl CommittedBattlePass {
    /// Independent trusted host must provide the *current*, committed selected-role and account
    /// versions; these are not old request or client-provided versions. The receipt cannot by itself
    /// prove current session identity or detect a later save. This does not read/write a repository.
    pub fn plan_ordinary_projection(
        &self,
        caller: AccountId,
        selected: CharacterVersion,
        account: BattlePassVersion,
    ) -> Result<OrdinaryBattlePassProjection, BattlePassProjectionError> {
        use BattlePassProjectionError as E;
        let receipt = self.receipt();
        if caller != selected.owner
            || caller != account.owner
            || receipt.character.state.owner() != caller
            || receipt.character.state.id() != selected.id
            || receipt.pass.state.owner() != caller
        {
            return Err(E::WrongOwnerOrCharacter);
        }
        if receipt.character.revision != selected.revision
            || receipt.pass.revision != account.revision
        {
            return Err(E::StaleVersion);
        }
        let state = &receipt.pass.state;
        // Reuse the verified strict ordinary state contract; no premium, empty or partial data.
        if receipt.pass.revision == 0
            || state
                .encode_ordinary_body()
                .map_err(|_| E::UnavailableState)?
                .len()
                != ORDINARY_BATTLE_PASS_BODY_BYTES
        {
            return Err(E::UnavailableState);
        }
        let status =
            OrdinaryBattlePass1850::new(state.level(), state.experience()).map_err(E::Wire)?;
        let mut rows = Vec::with_capacity(44);
        for (category, count) in [
            (MissionCategory::Daily, 6),
            (MissionCategory::Weekly, 6),
            (MissionCategory::Seasonal, 32),
        ] {
            let actual = state.missions(category);
            if actual.len() != count {
                return Err(E::UnavailableState);
            }
            rows.extend(actual.iter().map(|r| BattlePass1851Row {
                id: r.id,
                count: r.count,
                ready: r.ready,
                claimed: r.claimed,
            }));
        }
        let rows = rows.try_into().map_err(|_| E::UnavailableState)?;
        let missions = OrdinaryBattlePass1851::new(rows).map_err(E::Wire)?;
        Ok(OrdinaryBattlePassProjection { status, missions })
    }
}
