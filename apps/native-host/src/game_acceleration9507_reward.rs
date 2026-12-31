//! Actual private same-session return receipt for the first known 9507.
//! Consumed by exact earned first Level10 source reward or future separate
//! source route planning. No serialized restore or general eligibility.
use super::*;

pub(crate) struct Returned9507 {
    paid: Verified9507Paid,
    settled: crate::store::Verified9507Settled,
    original_entry_ticks: i64,
    claimed: Option<crate::store::VerifiedLevel10Claim>,
}
impl Returned9507 {
    // Invoked only by successful actual 9507 original C42 after all source
    // frames were written, never from a request, saved status, or raw row.
    pub(super) fn after_actual_return(
        run: Run9507,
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
            claimed: None,
        };
        if marker.current_local(s, v)
            && v.store
                .verify_next9507_settled(&marker.paid, &marker.settled)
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
        let physical = if let Some(claimed) = self.claimed.as_ref() {
            claimed.matches_current_row(snapshot, row)
        } else {
            self.settled
                .matches_current_row(snapshot, row, self.original_entry_ticks)
        };
        physical
            && r.phase == "Town"
            && r.town == 38
            && r.area == 1
            && r.dungeon_id == 9507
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
            && super::super::ordinary_card_owner(s, v).unwrap_or(false)
            && super::super::growth_roster_designation_delivery::capture_profile(v)
                .is_some_and(|p| !p.is_closed())
    }
}

// Separate preclaim read-only holder, shared with the future exact 9502
// source chain. A new member/document revision after actual A022 invalidates
// this preclaim scope; it cannot be reconstructed or widened.
pub(crate) struct Next9507ReturnedCurrent<'a> {
    marker: &'a Returned9507,
    s: &'a Session,
    v: &'a Services,
}
impl<'a> Next9507ReturnedCurrent<'a> {
    pub(in crate::game) fn observe(
        marker: &'a Returned9507,
        s: &'a Session,
        v: &'a Services,
    ) -> io::Result<Option<Self>> {
        if marker.claimed.is_some()
            || !marker.current_local(s, v)
            || !v
                .store
                .verify_next9507_settled(&marker.paid, &marker.settled)
                .map_err(db)?
            || !marker.current_local(s, v)
        {
            return Ok(None);
        }
        Ok(Some(Self { marker, s, v }))
    }
    pub(crate) fn paid9507(&self) -> &Verified9507Paid {
        &self.marker.paid
    }
    pub(crate) fn settled9507(&self) -> &crate::store::Verified9507Settled {
        &self.marker.settled
    }
    pub(crate) fn snapshot(&self) -> &crate::store::NativeAccountSnapshot {
        self.s
            .owner_snapshot
            .as_ref()
            .expect("verified immutable current return scope")
    }
    pub(crate) fn still_current(&self) -> bool {
        self.marker.claimed.is_none() && self.marker.current_local(self.s, self.v)
    }
}
/// Exact first earned tier holder. The constructor is confined to the
/// original normal current owner operation below; never returned as entry.
pub(crate) struct RewardCurrent<'a>(Next9507ReturnedCurrent<'a>);
impl RewardCurrent<'_> {
    pub(crate) fn paid(&self) -> &Verified9507Paid {
        self.0.paid9507()
    }
    pub(crate) fn settled(&self) -> &crate::store::Verified9507Settled {
        self.0.settled9507()
    }
    pub(crate) fn snapshot(&self) -> &crate::store::NativeAccountSnapshot {
        self.0.snapshot()
    }
    pub(crate) fn still_current(&self) -> bool {
        self.0.still_current()
    }
}
pub(in crate::game) fn exact_reward_request(body: &[u8]) -> bool {
    body == [112, 1, 0, 0, 1, 0, 0, 0]
}
fn feedback(writer: &mut SharedWriter, text: &str) -> io::Result<()> {
    let mut frames = Vec::new();
    crate::ordinary3_entry::feedback(&mut frames, text).map_err(db)?;
    for packet in frames {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(())
}
fn claimed_frames(writer: &mut SharedWriter) -> io::Result<()> {
    send(writer, 0, 99, &[2, 0])?;
    for mut packet in crate::growth_welcome_first::info_packets(false) {
        if packet.class == 0 && packet.opcode == 1589 && packet.body.len() == 43 {
            packet.body[1] = 10;
        }
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    let mut ack = [0u8; 45];
    ack[0] = 1;
    ack[1..5].copy_from_slice(&368u32.to_le_bytes());
    send(writer, 1, 680, &ack)?;
    feedback(
        writer,
        "成长加速 · Lv.10 · Lv10达成礼盒 ×1 已寄到当前角色邮箱，请查收附件。",
    )
}
fn repeated_frames(writer: &mut SharedWriter) -> io::Result<()> {
    send(writer, 1, 680, &[0, 19, 0, 112, 1, 0, 0])?;
    feedback(writer, "成长加速 · 下一档为 Lv.20，达到等级后再领取。")
}

pub(in crate::game) fn try_level10_reward(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    body: &[u8],
    now: i64,
) -> io::Result<bool> {
    if !exact_reward_request(body) {
        return Ok(false);
    }
    let Some(mut marker) = s.returned9507.take() else {
        return Ok(false);
    };
    if !marker.current_local(s, v) {
        return Ok(false);
    }
    let mut auction = v
        .auction
        .lock()
        .map_err(|_| io::Error::other("growth level reward cache"))?;
    let pending = v
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("growth level reward headers"))?;
    if !pending.is_empty() {
        s.returned9507 = Some(marker);
        return Ok(false);
    }
    if let Some(claimed) = marker.claimed.as_ref() {
        let doc = claimed.document();
        let expected = crate::journey::NativeJourneyCatalog::pinned()
            .and_then(|catalog| catalog.document(doc.document.as_ref()))
            .map_err(db)?;
        if !auction
            .as_ref()
            .is_some_and(|d| d.revision == doc.revision && d.document.as_ref() == Some(&expected))
            || !v.store.verify_level10_growth_reward(claimed).map_err(db)?
            || !marker.current_local(s, v)
        {
            return Ok(false);
        }
        s.returned9507 = Some(marker);
        repeated_frames(writer)?;
        return Ok(true);
    }
    let Some(current) = Next9507ReturnedCurrent::observe(&marker, s, v)? else {
        return Ok(false);
    };
    let before = current.settled9507().document();
    let expected = crate::journey::NativeJourneyCatalog::pinned()
        .and_then(|catalog| catalog.document(before.document.as_ref()))
        .map_err(db)?;
    if !auction
        .as_ref()
        .is_some_and(|d| d.revision == before.revision && d.document.as_ref() == Some(&expected))
        || !current.still_current()
    {
        return Ok(false);
    }
    let known = match v
        .store
        .commit_level10_growth_reward(&RewardCurrent(current), body, now)
    {
        Ok(known) => known,
        Err(crate::store::StoreError::CommitOutcomeUnknown) => {
            return Err(db(crate::store::StoreError::CommitOutcomeUnknown));
        }
        Err(_) => {
            s.returned9507 = Some(marker);
            send(writer, 1, 680, &[0, 19, 0, 112, 1, 0, 0])?;
            feedback(
                writer,
                "成长加速 · 等级奖励未能寄出。请确认活动和指定角色，重新打开窗口领取。",
            )?;
            return Ok(true);
        }
    };
    let (snapshot, claimed) = known.into_parts();
    *auction = Some(claimed.document().clone());
    s.adopt_roster_snapshot(&snapshot);
    s.owner_snapshot = Some(snapshot);
    marker.claimed = Some(claimed);
    s.returned9507 = Some(marker);
    // Once actual durable state is adopted, a send failure cannot award again.
    claimed_frames(writer)?;
    Ok(true)
}
