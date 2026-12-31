//! Held source #834 same-current normal returned 9503 reward sequence.
//! Child of game_acceleration9503. Held normal same-current branch; no fresh C4 behavior.
use super::*;

pub(in crate::game) struct Returned9503 {
    paid: crate::store::Verified9503Paid,
    settled: crate::store::Verified9503Settled,
    entered_ticks: i64,
    claimed: Option<crate::store::Verified9503Reward>,
}
impl Returned9503 {
    // The only intended constructor: after existing actual return_known_settled
    // has verified the complete original ledger and published all return frames.
    // Do not call from selection, stored level, a request or a synthetic prior.
    pub(super) fn after_actual_return(
        run: Run9503,
        entered_ticks: i64,
        s: &Session,
        v: &Services,
    ) -> io::Result<Option<Self>> {
        let Some(settled) = run.settled else {
            return Ok(None);
        };
        let marker = Self {
            paid: run.witness,
            settled,
            entered_ticks,
            claimed: None,
        };
        if marker.current_local(s, v)
            && v.store
                .verify_next9503_settled(&marker.paid, &marker.settled)
                .map_err(db)?
            && marker.current_local(s, v)
        {
            Ok(Some(marker))
        } else {
            Ok(None)
        }
    }

    fn current_local(&self, s: &Session, v: &Services) -> bool {
        let (Some(row), Some(snapshot)) = (s.selected.as_ref(), s.owner_snapshot.as_ref()) else {
            return false;
        };
        let physical = if let Some(claimed) = self.claimed.as_ref() {
            claimed.matches_current_row(snapshot, row)
        } else {
            self.settled
                .matches_current_row(snapshot, row, self.entered_ticks)
        };
        let r = &s.room_runtime;
        physical
            && r.phase == "Town"
            && r.town == 38
            && r.area == 1
            && r.dungeon_id == 9503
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
            && crate::game::ordinary_card_owner(s, v).unwrap_or(false)
            && crate::game::growth_roster_designation_delivery::capture_profile(v)
                .is_some_and(|profile| !profile.is_closed())
    }
}

pub(crate) struct RewardCurrent<'a> {
    marker: &'a Returned9503,
    s: &'a Session,
    v: &'a Services,
}
impl RewardCurrent<'_> {
    pub(crate) fn paid(&self) -> &crate::store::Verified9503Paid {
        &self.marker.paid
    }
    pub(crate) fn settled(&self) -> &crate::store::Verified9503Settled {
        &self.marker.settled
    }
    pub(crate) fn claimed(&self) -> Option<&crate::store::Verified9503Reward> {
        self.marker.claimed.as_ref()
    }
    pub(crate) fn snapshot(&self) -> &crate::store::NativeAccountSnapshot {
        self.s
            .owner_snapshot
            .as_ref()
            .expect("verified immutable current return")
    }
    pub(crate) fn still_current(&self) -> bool {
        self.marker.current_local(self.s, self.v)
    }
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

/// Pure source #834 result projection. No session, store, asset or writer input.
/// A tier here is an already observed transaction result, never eligibility.
fn source_reward_response(
    tier: u8,
) -> Result<Vec<crate::town_entry::EntryPacket>, crate::store::StoreError> {
    use crate::town_entry::EntryPacket;
    let mut frames = Vec::new();
    let text = match tier {
        10 | 20 => {
            frames.push(EntryPacket {
                class: 0,
                opcode: 99,
                body: vec![tier / 10 + 1, 0],
                compressed: false,
            });
            for mut packet in crate::growth_welcome_first::info_packets(false) {
                if packet.class == 0 && packet.opcode == 1589 && packet.body.len() == 43 {
                    packet.body[1] = tier;
                }
                frames.push(packet);
            }
            let mut ack = vec![0u8; 45];
            ack[0] = 1;
            ack[1..5].copy_from_slice(&368u32.to_le_bytes());
            frames.push(EntryPacket {
                class: 1,
                opcode: 680,
                body: ack,
                compressed: false,
            });
            if tier == 10 {
                "成长加速 · Lv.10 · Lv10达成礼盒 ×1 已寄到当前角色邮箱，请查收附件。"
            } else {
                "成长加速 · Lv.20 · Lv20达成礼盒 ×1 已寄到当前角色邮箱，请查收附件。"
            }
        }
        30 => {
            frames.push(EntryPacket {
                class: 1,
                opcode: 680,
                body: vec![0, 19, 0, 112, 1, 0, 0],
                compressed: false,
            });
            "成长加速 · 下一档为 Lv.30，达到等级后再领取。"
        }
        _ => return Err(crate::store::StoreError::InvalidRecord),
    };
    crate::ordinary3_entry::feedback(&mut frames, text)?;
    Ok(frames)
}

fn claimed_frames(writer: &mut SharedWriter, tier: u8) -> io::Result<()> {
    for packet in source_reward_response(tier).map_err(db)? {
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

/// Future existing C680 dispatcher may take its private marker out of
/// Session, call here, then restore it. Error retires the marker.
/// Unknown outcome is not a retry; a committed archive remains authoritative.
pub(in crate::game) fn try_next_reward(
    marker: &mut Returned9503,
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    body: &[u8],
    now: i64,
) -> io::Result<bool> {
    if body != [112, 1, 0, 0, 1, 0, 0, 0] || !marker.current_local(s, v) {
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
        return Ok(false);
    }
    let document = if let Some(claimed) = marker.claimed.as_ref() {
        if !v.store.verify_returned9503_reward(claimed).map_err(db)? {
            return Ok(false);
        }
        claimed.document()
    } else {
        if !v
            .store
            .verify_next9503_settled(&marker.paid, &marker.settled)
            .map_err(db)?
        {
            return Ok(false);
        }
        // The verified9503 settled document accessor must be exposed only
        // to this existing private normal gameplay adapter during integration.
        marker.settled.document()
    };
    let expected = crate::journey::NativeJourneyCatalog::pinned()
        .and_then(|catalog| catalog.document(document.document.as_ref()))
        .map_err(db)?;
    if !auction
        .as_ref()
        .is_some_and(|d| d.revision == document.revision && d.document.as_ref() == Some(&expected))
        || !marker.current_local(s, v)
    {
        return Ok(false);
    }
    if marker
        .claimed
        .as_ref()
        .is_some_and(|claim| claim.tier() == 20)
    {
        // Exact same-current role and persisted tier20 receipt are already
        // checked above. This only verifies the source next-label display.
        let Some(row) = s.selected.as_ref() else {
            return Ok(false);
        };
        let labels =
            dof100_domain::native_blade_song_level_reward_observation::observe_growth_reward_labels(
                2,
                20,
                i32::from(row.level),
            );
        if labels.reached_next.is_some() || labels.remaining_next != Some(30) {
            return Ok(false);
        }
        claimed_frames(writer, 30)?;
        return Ok(true);
    }
    let current = RewardCurrent { marker, s, v };
    let known = match v.store.commit_returned9503_reward(&current, body, now) {
        Ok(known) => known,
        Err(crate::store::StoreError::CommitOutcomeUnknown) => {
            return Err(db(crate::store::StoreError::CommitOutcomeUnknown));
        }
        Err(_) => {
            send(writer, 1, 680, &[0, 19, 0, 112, 1, 0, 0])?;
            feedback(
                writer,
                "成长加速 · 等级奖励未能寄出。请确认活动和指定角色，重新打开窗口领取。",
            )?;
            return Ok(true);
        }
    };
    let (snapshot, claimed) = known.into_parts();
    let tier = claimed.tier();
    *auction = Some(claimed.document().clone());
    s.adopt_roster_snapshot(&snapshot);
    s.owner_snapshot = Some(snapshot);
    marker.claimed = Some(claimed);
    claimed_frames(writer, tier)?;
    Ok(true)
}

#[test]
fn held_source_reward_signature_linkage_only() {
    let _ = Returned9503::after_actual_return;
    let _ = try_next_reward;
}

#[test]
fn source_level20_reward_projection_exact_and_repeat_has_no_success_frames() {
    for tier in [10, 20, 30] {
        let text: &[u8] = match tier {
            10 => &[
                179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 76, 118, 46, 49, 48, 32,
                161, 164, 32, 76, 118, 49, 48, 180, 239, 179, 201, 192, 241, 186, 208, 32, 161,
                193, 49, 32, 210, 209, 188, 196, 181, 189, 181, 177, 199, 176, 189, 199, 201, 171,
                211, 202, 207, 228, 163, 172, 199, 235, 178, 233, 202, 213, 184, 189, 188, 254,
                161, 163,
            ],
            20 => &[
                179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 76, 118, 46, 50, 48, 32,
                161, 164, 32, 76, 118, 50, 48, 180, 239, 179, 201, 192, 241, 186, 208, 32, 161,
                193, 49, 32, 210, 209, 188, 196, 181, 189, 181, 177, 199, 176, 189, 199, 201, 171,
                211, 202, 207, 228, 163, 172, 199, 235, 178, 233, 202, 213, 184, 189, 188, 254,
                161, 163,
            ],
            30 => &[
                179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 207, 194, 210, 187, 181,
                181, 206, 170, 32, 76, 118, 46, 51, 48, 163, 172, 180, 239, 181, 189, 181, 200,
                188, 182, 186, 243, 212, 217, 193, 236, 200, 161, 161, 163,
            ],
            _ => unreachable!(),
        };

        let frames = source_reward_response(tier).unwrap();
        assert!(frames.iter().all(|packet| !packet.compressed));
        let keys = frames
            .iter()
            .map(|packet| (packet.class, packet.opcode))
            .collect::<Vec<_>>();
        let notice_at = if tier == 30 {
            assert_eq!(keys, [(1, 680), (0, 488), (0, 488)]);
            assert_eq!(frames[0].body, [0, 19, 0, 112, 1, 0, 0]);
            1
        } else {
            assert_eq!(
                keys,
                [(0, 99), (0, 1589), (0, 2085), (1, 680), (0, 488), (0, 488)]
            );
            assert_eq!(frames[0].body, [tier / 10 + 1, 0]);
            let mut info = [0u8; 43];
            info[0] = 1;
            info[1] = tier;
            info[4] = 1;
            assert_eq!(frames[1].body, info);
            assert_eq!(frames[2].body, [0u8; 808]);
            let mut ack = [0u8; 45];
            ack[0] = 1;
            ack[1..5].copy_from_slice(&368u32.to_le_bytes());
            assert_eq!(frames[3].body, ack);
            4
        };
        for (idx, kind) in [2u8, 3].into_iter().enumerate() {
            let mut expected = vec![kind];
            expected.extend((text.len() as u32).to_le_bytes());
            expected.extend(text);
            assert!(frames[notice_at + idx].body == expected);
        }
    }
    for unsupported in [0, 1, 9, 11, 19, 21, 29, 31, 50, 255] {
        assert!(source_reward_response(unsupported).is_err());
    }
}
