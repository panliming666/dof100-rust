//! Native 13050 district auto-accept and hunt planning.
use super::*;

// Only the frozen source's 13050 district is opened here. The ordinary
// dungeon service remains responsible for real admission and once-only kills.
impl NativeQuestCatalog {
    /// A pure plan for an already admitted dungeon after native day migration.
    /// Manual acceptance is still closed for automatic daily missions.
    // The combat host is integrated by its own focused candidate.
    #[allow(dead_code)]
    pub(crate) fn auto_entry_13050(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        const ID: u32 = 13050;
        if !dof100_domain::native_auto_quests::districts()
            .iter()
            .any(|d| u32::from(d.quest) == ID && d.dungeons.contains(&dungeon))
        {
            return Ok(None);
        }
        let mut state = row.state()?;
        let mut active = accepted_ids(&state)?;
        let active_set = active.iter().copied().collect::<BTreeSet<_>>();
        let done_list = self.effective_completed(row)?;
        let done = done_list.iter().copied().collect::<BTreeSet<_>>();
        let q = self.rows.iter().find(|q| q.id == ID).ok_or_else(invalid)?;
        let level = i32::from(row.level);
        if q.grade != "`[auto daily mission]`"
            || q.event != 0
            || q.event_only
            || q.book_item != 0
            || active_set.contains(&ID)
            || done.contains(&ID)
            || !self.step(ID, &active_set, &done)
            || !faction_visible(&state, ID, &active, &done_list)
            || !blade_allows(&state, row.level, ID)
            || !self.character_eligible_state(row, &state, ID, &active, &done)?
            || !self.requirements_state(ID, &done)
            || q.excluded.iter().any(|q| active_set.contains(q))
            || self.daily.get(&ID).is_some_and(|group| {
                group
                    .iter()
                    .any(|q| active_set.contains(q) || done.contains(q))
            })
            || level < q.min
            || (level > q.max && (!done.contains(&3697) || done.contains(&3757)))
        {
            return Ok(None);
        }
        active.push(ID);
        state["accepted_quests"] = serde_json::json!(active);
        let mut next = row.clone();
        next.state_json = state.to_string();
        Ok(Some(next))
    }

    /// Plan a hunt increment for a new verified room enemy death. The caller
    /// owns the combat receipt, replay prevention, atomic save and N561 order.
    // Removed when the ordinary combat host consumes this candidate.
    #[allow(dead_code)]
    pub(crate) fn hunt_kill_13050(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
        difficulty: i32,
        monster: u32,
        enemy: bool,
        boss: bool,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        use dof100_domain::native_hunts::{
            HuntEligibility, HuntKind, VerifiedHuntCredit, plan_credit,
        };
        const ID: u32 = 13050;
        if !enemy {
            return Ok(None);
        }
        let mut state = row.state()?;
        let active = accepted_ids(&state)?;
        let active_set = active.iter().copied().collect::<BTreeSet<_>>();
        let done = ids(&state, "completed_quests")?
            .into_iter()
            .collect::<BTreeSet<_>>();
        if !active_set.contains(&ID)
            || done.contains(&ID)
            || !self.step(ID, &active_set, &done)
            || !self.character_eligible_state(row, &state, ID, &active, &done)?
        {
            return Ok(None);
        }
        let mut counts = [0; 2];
        if let Some(saved) = state["epic_hunt_counts"]["13050"].as_array() {
            // The source keeps previously read counters if an old row contains
            // a malformed counter, and interprets negative/null as zero.
            for (count, value) in counts.iter_mut().zip(saved) {
                if value.is_null() {
                    continue;
                }
                let Some(value) = value.as_i64().and_then(|n| i32::try_from(n).ok()) else {
                    break;
                };
                *count = value.max(0);
            }
        }
        let Some(updated) = plan_credit(
            ID as u16,
            &counts,
            HuntEligibility {
                accepted: true,
                completed: false,
                step_eligible: true,
                character_eligible: true,
            },
            VerifiedHuntCredit {
                dungeon,
                monster,
                kind: HuntKind::Enemy,
                difficulty,
                boss,
                unconsumed: true,
            },
        )
        .map_err(|_| invalid())?
        else {
            return Ok(None);
        };
        if !state["epic_hunt_counts"].is_object() {
            state["epic_hunt_counts"] = serde_json::json!({});
        }
        state["epic_hunt_counts"]["13050"] = serde_json::json!(updated);
        let mut next = row.clone();
        next.state_json = state.to_string();
        Ok(Some(next))
    }
}

#[cfg(test)]
mod auto_13050_tests {
    use super::*;
    use serde_json::json;

    fn row(level: u8, active: &[u32], done: &[u32]) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "own-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level,
            job: 0,
            state_json: json!({
                "accepted_quests": active,
                "completed_quests": done,
                "gold": 100,
                "grow_type": 0
            })
            .to_string(),
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn source_auto_entry_13050_range_and_gate() {
        let q = NativeQuestCatalog::pinned().unwrap();
        for dungeon in [
            101, 102, 103, 104, 522, 8010, 8011, 8004, 7530, 7153, 291100435,
        ] {
            for level in 81..=84 {
                let before = row(level, &[3145], &[]);
                let after = q.auto_entry_13050(&before, dungeon).unwrap().unwrap();
                assert_eq!(
                    after.state().unwrap()["accepted_quests"],
                    json!([3145, 13050])
                );
                assert_eq!(after.state().unwrap()["gold"], 100);
                assert!(q.auto_entry_13050(&after, dungeon).unwrap().is_none());
            }
        }
        for (level, d, done) in [
            (80, 101, vec![3697]),
            (84, 3, vec![]),
            (85, 101, vec![]),
            (85, 102, vec![3697, 3757]),
            (82, 101, vec![13050]),
        ] {
            let planned = q.auto_entry_13050(&row(level, &[], &done), d).unwrap();
            assert!(planned.is_none());
        }
        let late = q.auto_entry_13050(&row(89, &[], &[3697]), 101).unwrap();
        assert!(late.is_some());
        let mut blocked = row(81, &[], &[]);
        let mut state = blocked.state().unwrap();
        state["blade_song"] = json!({});
        blocked.state_json = state.to_string();
        assert!(q.auto_entry_13050(&blocked, 101).unwrap().is_none());
        let events = BTreeSet::new();
        let env = QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        assert!(
            !q.accept_conditions(&row(81, &[], &[]), 13050, &env)
                .unwrap()
        );
    }

    #[test]
    fn source_13050_daily_reset_allows_next_period_once() {
        let q = NativeQuestCatalog::pinned().unwrap();
        let mut row = row(82, &[], &[13050, 3697]);
        let mut state = row.state().unwrap();
        state["quest_daily_day"] = json!("20260101");
        state["fatigue_day"] = json!("20260101");
        row.state_json = state.to_string();
        assert!(q.auto_entry_13050(&row, 101).unwrap().is_none());
        let state = crate::daily_fatigue::normalize_fatigue(&state, 1_800_000_000).unwrap();
        row.state_json = state.to_string();
        assert_eq!(state["completed_quests"], json!([3697]));
        assert!(q.auto_entry_13050(&row, 101).unwrap().is_some());
    }

    #[test]
    fn source_13050_hunt_counts_preserve_and_cap() {
        let q = NativeQuestCatalog::pinned().unwrap();
        let before = row(81, &[3145, 13050], &[]);
        let planned = q.hunt_kill_13050(&before, 3, 0, 1, true, true).unwrap();
        assert!(planned.is_none());
        let planned = q.hunt_kill_13050(&before, 101, 0, 1, false, true).unwrap();
        assert!(planned.is_none());
        let planned = q
            .hunt_kill_13050(&row(81, &[], &[]), 101, 0, 1, true, true)
            .unwrap();
        assert!(planned.is_none());
        let planned = q
            .hunt_kill_13050(&row(81, &[13050], &[13050]), 101, 0, 1, true, true)
            .unwrap();
        assert!(planned.is_none());
        let first = q
            .hunt_kill_13050(&before, 101, 0, 1, true, false)
            .unwrap()
            .unwrap();
        assert_eq!(
            first.state().unwrap()["epic_hunt_counts"]["13050"],
            json!([1, 0])
        );
        let next = q
            .hunt_kill_13050(&first, 102, 3, 2, true, true)
            .unwrap()
            .unwrap();
        assert_eq!(
            next.state().unwrap()["epic_hunt_counts"]["13050"],
            json!([2, 1])
        );
        let mut last = next;
        let mut state = last.state().unwrap();
        state["epic_hunt_counts"] = json!({"13050": [129, 2], "99": [7]});
        last.state_json = state.to_string();
        let ready = q
            .hunt_kill_13050(&last, 522, 0, 0, true, true)
            .unwrap()
            .unwrap();
        let state = ready.state().unwrap();
        assert_eq!(
            state["epic_hunt_counts"],
            json!({"13050": [130, 3], "99": [7]})
        );
        assert_eq!(state["accepted_quests"], json!([3145, 13050]));
        assert_eq!(state["completed_quests"], json!([]));
        assert_eq!(state["gold"], 100);
        let planned = q.hunt_kill_13050(&ready, 101, 0, 1, true, true).unwrap();
        assert!(planned.is_none());
    }
}
