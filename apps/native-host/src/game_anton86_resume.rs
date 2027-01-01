//! In-process grace period for a paid solo run. No game principal, socket,
//! old party binding or map from the disconnected peer survives the move.
use super::*;
use crate::online_delivery::OwnerBinding;

#[derive(Default)]
pub(in crate::game) struct Resumes(Mutex<BTreeMap<u16, (String, Trial)>>);

impl Resumes {
    fn stash(&self, row: &CharacterRecord, mut t: Trial, now: u64) {
        if !t.paid || t.owner != row.id || t.raid.is_luke() || t.team.is_none() {
            return;
        }
        t.raid.tick(now);
        if matches!(t.raid.state(), AntonState::Failed | AntonState::Finished)
            || t.raid
                .visit()
                .is_some_and(|v| t.raid.abort(v, now).is_err())
            || t.raid.disconnect(now).is_err()
        {
            return;
        }
        t.party = Default::default();
        t.map = None;
        t.selecting = false;
        t.gate_pending = false;
        t.defeat_until = None;
        if let Ok(mut map) = self.0.lock() {
            map.retain(|_, (_, trial)| {
                trial.raid.tick(now);
                trial.raid.state() != AntonState::Failed
            });
            map.insert(row.id, (row.account_id.clone(), t));
        }
    }

    fn take(&self, row: &CharacterRecord, now: u64, requested: Option<u32>) -> Option<Trial> {
        let mut map = self.0.lock().ok()?;
        let (account, t) = map.get(&row.id)?;
        if account != &row.account_id
            || requested.is_some_and(|id| t.team.as_ref().is_none_or(|r| r.id != id))
            || row.state().ok()?["anton86_round"]["receipt"] != serde_json::json!(t.raid.receipt()?)
        {
            return None;
        }
        let (_, mut t) = map.remove(&row.id)?;
        t.raid.reconnect(now).ok()?;
        Some(t)
    }
}

pub(in crate::game) fn suspend(s: &mut Session, svc: &Services, now: u64) {
    if let (Some(row), Some(t)) = (&s.selected, s.anton86.take()) {
        svc.anton_resumes.stash(row, t, now);
    }
}

pub(super) fn resume(
    s: &mut Session,
    svc: &Services,
    row: &CharacterRecord,
    binding: &OwnerBinding,
    now: u64,
    requested: Option<u32>,
) -> io::Result<Option<Vec<EntryPacket>>> {
    let Some(mut t) = svc.anton_resumes.take(row, now, requested) else {
        return Ok(None);
    };
    let id = row.id;
    let state = t.raid.state();
    let tickets = inspect(row, now).map_err(db)?.tickets;
    let mut items = t.team.as_ref().unwrap().created();
    if requested.is_some() {
        items.push(wire::ack(660));
    }
    items.extend(t.refresh(now, tickets));
    if let Some(party) = t.party.create(binding) {
        items.push(roster(
            &party,
            crate::daily_session::fatigue_body(row, now as i64),
            true,
        )?);
    }
    if state == AntonState::Reward {
        items.push(wire::result(
            t.raid.phase(),
            t.raid.clear_seconds(),
            t.raid.deaths(),
        ));
        if t.movie_completed {
            let awards = crate::store::anton86::rewards(row).map_err(db)?;
            let team = t.team.as_ref().unwrap();
            for kind in [0, 1] {
                let selected = t.raid.selected_card(kind);
                let prize = awards
                    .iter()
                    .find(|v| v.kind == kind && Some(v.card) == selected);
                items.push(team.reward(kind, selected.unwrap_or(0), prize.and_then(card_payload)));
            }
        }
    }
    s.anton86 = Some(t);
    items.extend(staging(s, id, state == AntonState::Fighting));
    Ok(Some(items))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn paid_grace_is_bound_to_receipt_owner_and_original_timer() {
        let cache = Resumes::default();
        let mut row = CharacterRecord {
            id: 7,
            account_id: "owner".into(),
            slot: 0,
            name: "测试".into(),
            level: 86,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: "{}".into(),
        };
        let receipt = [1u8; 16];
        let ready = || {
            let mut t = Trial::lobby(7, false);
            let member = wire::Member::new(7, "测试", 0, 1).unwrap();
            let mut team = wire::Raid::new(GROUP, LINE, b"raid".to_vec(), 7, member).unwrap();
            team.assign(7, 1, 0).unwrap();
            t.team = Some(team);
            t.raid.prepare_paid(10, receipt).unwrap();
            t.paid = true;
            t.raid.enter(210, 14).unwrap();
            t
        };
        cache.stash(&row, ready(), 15);
        assert!(cache.take(&row, 16, None).is_none());
        row.state_json = json!({"anton86_round":{"receipt":receipt}}).to_string();
        row.account_id = "other".into();
        assert!(cache.take(&row, 16, None).is_none());
        row.account_id = "owner".into();
        assert!(cache.take(&row, 16, Some(99)).is_none());
        let restored = cache.take(&row, 314, None).unwrap();
        assert!(restored.raid.visit().is_none());
        assert_eq!(restored.raid.deadline(), 2413);
        assert!(cache.take(&row, 314, None).is_none());
        cache.stash(&row, ready(), 15);
        assert!(cache.take(&row, 315, None).is_none());
    }
}
