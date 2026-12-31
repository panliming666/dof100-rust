//! Held normal Lv20 reward preimage observation; not registered in the live host.
//! Requires a real server-owned 9503 paid and settled pair. No write, route,
//! reconstructed entitlement, or fresh-selection authorization.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InitialTierObservation {
    ExactRetainedWelcome,
}

impl NativeMysqlStore {
    /// Only a future already-verified normal owner at the existing successful
    /// 9503 return boundary may call this. The observation is not authority
    /// to claim a reward, create mail, or restore a session from storage.
    pub(super) fn observe_level20_initial_tier(
        &self,
        paid: &Verified9503Paid,
        settled: &Verified9503Settled,
        snapshot: &NativeAccountSnapshot,
        selected: &CharacterRecord,
        entered_ticks: i64,
        now: i64,
    ) -> Result<Option<InitialTierObservation>, StoreError> {
        if !settled.matches_current_row(snapshot, selected, entered_ticks) {
            return Ok(None);
        }
        let prior = &settled.settled;
        let state = prior.row.state()?;
        if prior.row.level != 20
            || prior.row.job != 2
            || prior.row.slot != 0
            || state["exp"] != 1_219_958
            || state["fatigue"] != 144
            || prior.pending_roster_read.is_some()
            || prior.adventure_login_days != 1
            || now <= 0
            || prior.adventure_login_day != crate::journey::service_day(now)?
        {
            return Ok(None);
        }
        let view = crate::growth_welcome_first::OwnView {
            row: &prior.row,
            owner: &snapshot.account.id,
            world_revision: prior.world_revision,
            own_cera: prior.own_cera,
            registration: &prior.own_registration,
            document: &prior.document,
            // Local comparison input only: matches_current_row above is
            // bound to the actual sealed settlement. Caller must additionally
            // already hold the ordinary current owner/return context.
            current_owner_verified: true,
        };
        if crate::growth_welcome_first::classify(&view, now)?
            != Some(crate::growth_welcome_first::ArchiveKind::Retained)
            || !self.verify_next9503_settled(paid, settled)?
        {
            return Ok(None);
        }
        Ok(Some(InitialTierObservation::ExactRetainedWelcome))
    }
}

#[test]
fn held_preimage_signature_linkage_only() {
    let _ = NativeMysqlStore::observe_level20_initial_tier;
}
