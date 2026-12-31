//! Actual private same-session return receipt for the first known 9502.
//! Consumed only by fixed legitimate next 9503 source route planning.
//! No serialized restore, postclaim carry, or general eligibility.
use super::*;

pub(crate) struct Returned9502 {
    paid: Verified9502Paid,
    settled: crate::store::Verified9502Settled,
    original_entry_ticks: i64,
}
impl Returned9502 {
    // Invoked only by successful actual 9502 original C42 after all source
    // frames were written, never from a request, saved status, or raw row.
    pub(super) fn after_actual_return(
        run: Run9502,
        entry_ticks: i64,
        s: &Session,
        v: &Services,
    ) -> io::Result<Option<Self>> {
        let Some(settled) = run.settled else {
            return Ok(None);
        };
        let marker = Self {
            paid: run.witness,
            settled,
            original_entry_ticks: entry_ticks,
        };
        if marker.current_local(s, v)
            && v.store
                .verify_next9502_settled(&marker.paid, &marker.settled)
                .map_err(db)?
            && marker.current_local(s, v)
        {
            Ok(Some(marker))
        } else {
            Ok(None)
        }
    }
    fn current_local(&self, s: &Session, v: &Services) -> bool {
        let Some(row) = s.selected.as_ref() else {
            return false;
        };
        let Some(snapshot) = s.owner_snapshot.as_ref() else {
            return false;
        };
        let r = &s.room_runtime;
        let physical = self
            .settled
            .matches_current_row(snapshot, row, self.original_entry_ticks);
        physical
            && r.phase == "Town"
            && r.town == 38
            && r.area == 1
            && r.dungeon_id == 9502
            && r.map_id == 0
            && r.pending_room.is_none()
            && r.loaded_rooms.is_empty()
            && r.killed_by_map.is_empty()
            && r.room_kills.is_empty()
            && r.ground_drops.is_empty()
            && !r.settlement_started
            && !r.settlement_published
            && !r.op31_sent
            && !r.player_dead
            && r.active_dungeon_route.is_none()
            && r.siroco_chain_quest == 0
            && r.wisdom.is_none()
            && s.scene_guild == 0
            && s.scene_circle == 0
            && s.acceleration9501.is_none()
            && s.acceleration9507.is_none()
            && s.acceleration9502.is_none()
            && s.acceleration9503.is_none()
            && super::super::ordinary_card_owner(s, v).unwrap_or(false)
            && super::super::growth_roster_designation_delivery::capture_profile(v)
                .is_some_and(|p| !p.is_closed())
    }
}

// Separate same-session returned9502 read-only holder for fixed next 9503.
// The actual previous unclaimed registration remains part of the paid/settled
// physical proof; no reconstructing from a saved level or raw document.
pub(crate) struct Next9503ReturnedCurrent<'a> {
    marker: &'a Returned9502,
    s: &'a Session,
    v: &'a Services,
}
impl<'a> Next9503ReturnedCurrent<'a> {
    pub(in crate::game) fn observe(
        marker: &'a Returned9502,
        s: &'a Session,
        v: &'a Services,
    ) -> io::Result<Option<Self>> {
        if !marker.current_local(s, v)
            || !v
                .store
                .verify_next9502_settled(&marker.paid, &marker.settled)
                .map_err(db)?
            || !marker.current_local(s, v)
        {
            return Ok(None);
        }
        Ok(Some(Self { marker, s, v }))
    }
    pub(crate) fn paid9502(&self) -> &Verified9502Paid {
        &self.marker.paid
    }
    pub(crate) fn settled9502(&self) -> &crate::store::Verified9502Settled {
        &self.marker.settled
    }
    pub(crate) fn snapshot(&self) -> &crate::store::NativeAccountSnapshot {
        self.s
            .owner_snapshot
            .as_ref()
            .expect("verified immutable current return scope")
    }
    pub(crate) fn still_current(&self) -> bool {
        self.marker.current_local(self.s, self.v)
    }
}
