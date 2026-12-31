//! Future child of game_acceleration9501; not registered until full 9507.
//! The only constructor consumes an actual known committed settled run after
//! successful original C42 return. No deserialization or raw fact mint.
use super::*;

pub(crate) struct Returned9501 {
    paid: VerifiedAcceleration9501Entry,
    settled: crate::store::Verified9501Settled,
    entry_ticks: i64,
}
impl Returned9501 {
    // Private to the originating 9501 host. Call only AFTER all original
    // successful C42 return packets were written and the actual run was
    // adopted into Town; capture its entry ticks before apply_exit clears.
    pub(super) fn after_actual_return(
        run: Run9501,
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
            entry_ticks,
        };
        if marker.current_local(s, v)
            && v.store
                .verify_first9501_settled(&marker.paid, &marker.settled)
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
        r.phase == "Town"
            && r.town == 38
            && r.area == 1
            && r.dungeon_id == 9501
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
            && self
                .settled
                .matches_current_row(snapshot, row, self.entry_ticks)
            && super::super::ordinary_card_owner(s, v).unwrap_or(false)
            && super::super::growth_roster_designation_delivery::capture_profile(v)
                .is_some_and(|p| !p.is_closed())
    }
}

/// A future 9507-specific fee can borrow this opaque current evidence only;
/// no generic source route authority is returned.
pub(crate) struct Next9507Current<'a> {
    marker: &'a Returned9501,
    s: &'a Session,
    v: &'a Services,
}
impl<'a> Next9507Current<'a> {
    pub(in crate::game) fn observe(
        marker: &'a Returned9501,
        s: &'a Session,
        v: &'a Services,
    ) -> io::Result<Option<Self>> {
        if !marker.current_local(s, v)
            || !v
                .store
                .verify_first9501_settled(&marker.paid, &marker.settled)
                .map_err(db)?
            || !marker.current_local(s, v)
        {
            return Ok(None);
        }
        Ok(Some(Self { marker, s, v }))
    }
    pub(crate) fn paid9501(&self) -> &VerifiedAcceleration9501Entry {
        &self.marker.paid
    }
    pub(crate) fn settled9501(&self) -> &crate::store::Verified9501Settled {
        &self.marker.settled
    }
    pub(crate) fn snapshot(&self) -> &crate::store::NativeAccountSnapshot {
        self.s
            .owner_snapshot
            .as_ref()
            .expect("actual immutable own scope")
    }
    pub(crate) fn still_current(&self) -> bool {
        self.marker.current_local(self.s, self.v)
    }
}
