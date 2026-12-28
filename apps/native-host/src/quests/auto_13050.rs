//! Native 13050/13053 district auto-accept and hunt planning.
use super::*;

// Only the currently verified ordinary Gate32 maps are admitted by the
// native host's 13053 helper. The wider source catalog is metadata, not
// authority to open a dungeon with an unverified entry or combat route.
fn verified_gate32(dungeon: u32) -> bool {
    matches!(dungeon, 190..=194)
}

// Only the frozen source's verified districts are planned here. The ordinary
// dungeon service remains responsible for real admission and once-only kills.
impl NativeQuestCatalog {
    /// A pure plan for an already admitted dungeon after native day migration.
    /// Manual acceptance is still closed for automatic daily missions.
    pub(crate) fn auto_entry_13050(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        self.auto_district_entry(row, dungeon, 13050, (3697, 3757))
    }

    /// Gate32 uses the same verified source entry semantics for 13053.
    /// Its live admission is still owned by the separate dungeon candidate.
    #[allow(dead_code)]
    pub(crate) fn auto_entry_13053(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        if !verified_gate32(dungeon) {
            return Ok(None);
        }
        self.auto_district_entry(row, dungeon, 13053, (3779, 3944))
    }

    fn auto_district_entry(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
        id: u32,
        late: (u32, u32),
    ) -> Result<Option<CharacterRecord>, StoreError> {
        if !dof100_domain::native_auto_quests::districts()
            .iter()
            .any(|d| u32::from(d.quest) == id && d.dungeons.contains(&dungeon))
        {
            return Ok(None);
        }
        let mut state = row.state()?;
        let mut active = accepted_ids(&state)?;
        let active_set = active.iter().copied().collect::<BTreeSet<_>>();
        let done_list = self.effective_completed(row)?;
        let done = done_list.iter().copied().collect::<BTreeSet<_>>();
        let q = self.rows.iter().find(|q| q.id == id).ok_or_else(invalid)?;
        let level = i32::from(row.level);
        if q.grade != "`[auto daily mission]`"
            || q.event != 0
            || q.event_only
            || q.book_item != 0
            || active_set.contains(&id)
            || done.contains(&id)
            || !self.step(id, &active_set, &done)
            || !faction_visible(&state, id, &active, &done_list)
            || !blade_allows(&state, row.level, id)
            || !self.character_eligible_state(row, &state, id, &active, &done)?
            || !self.requirements_state(id, &done)
            || q.excluded.iter().any(|q| active_set.contains(q))
            || self.daily.get(&id).is_some_and(|group| {
                group
                    .iter()
                    .any(|q| active_set.contains(q) || done.contains(q))
            })
            || level < q.min
            || (level > q.max && (!done.contains(&late.0) || done.contains(&late.1)))
        {
            return Ok(None);
        }
        active.push(id);
        state["accepted_quests"] = serde_json::json!(active);
        let mut next = row.clone();
        next.state_json = state.to_string();
        Ok(Some(next))
    }

    /// Plan a hunt increment for a new verified room enemy death. The caller
    /// owns the combat receipt, replay prevention, atomic save and N561 order.
    pub(crate) fn hunt_kill_13050(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
        difficulty: i32,
        monster: u32,
        enemy: bool,
        boss: bool,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        self.hunt_district(row, 13050, (dungeon, difficulty, monster, enemy, boss))
    }

    /// Gate32 verified source hunt targets, never a direct client credit.
    #[allow(dead_code)]
    pub(crate) fn hunt_kill_13053(
        &self,
        row: &CharacterRecord,
        dungeon: u32,
        difficulty: i32,
        monster: u32,
        enemy: bool,
        boss: bool,
    ) -> Result<Option<CharacterRecord>, StoreError> {
        if !verified_gate32(dungeon) {
            return Ok(None);
        }
        self.hunt_district(row, 13053, (dungeon, difficulty, monster, enemy, boss))
    }

    fn hunt_district(
        &self,
        row: &CharacterRecord,
        id: u32,
        credit: (u32, i32, u32, bool, bool),
    ) -> Result<Option<CharacterRecord>, StoreError> {
        let (dungeon, difficulty, monster, enemy, boss) = credit;
        use dof100_domain::native_hunts::{
            HuntEligibility, HuntKind, VerifiedHuntCredit, plan_credit,
        };
        if !enemy {
            return Ok(None);
        }
        let mut state = row.state()?;
        let active = accepted_ids(&state)?;
        let active_set = active.iter().copied().collect::<BTreeSet<_>>();
        let done = ids(&state, "completed_quests")?
            .into_iter()
            .collect::<BTreeSet<_>>();
        if !active_set.contains(&id)
            || done.contains(&id)
            || !self.step(id, &active_set, &done)
            || !self.character_eligible_state(row, &state, id, &active, &done)?
        {
            return Ok(None);
        }
        let mut counts = [0; 2];
        let key = id.to_string();
        if let Some(saved) = state["epic_hunt_counts"][key.as_str()].as_array() {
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
            id as u16,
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
        state["epic_hunt_counts"][key.as_str()] = serde_json::json!(updated);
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
    #[test]
    fn source_auto_entry_13053_range_and_gate() {
        let q = NativeQuestCatalog::pinned().unwrap();
        // The frozen source metadata can include routes that are not yet
        // registered by this native host. Preserve it only as information.
        let original = dof100_domain::native_auto_quests::districts()
            .iter()
            .find(|d| d.quest == 13053)
            .unwrap();
        assert_eq!(
            original.dungeons,
            &[190, 191, 192, 193, 194, 195, 7533, 8012, 7154]
        );
        for dungeon in 190..=194 {
            for level in 85..=86 {
                let before = row(level, &[3145], &[13050]);
                let after = q.auto_entry_13053(&before, dungeon).unwrap().unwrap();
                assert_eq!(
                    after.state().unwrap()["accepted_quests"],
                    json!([3145, 13053])
                );
                assert_eq!(after.state().unwrap()["gold"], 100);
                assert!(q.auto_entry_13053(&after, dungeon).unwrap().is_none());
            }
        }
        for dungeon in [195, 7533, 8012, 7154] {
            let eligible = row(85, &[], &[]);
            let unverified = q.auto_entry_13053(&eligible, dungeon).unwrap();
            assert!(unverified.is_none());
            let late = row(90, &[], &[3779]);
            assert!(q.auto_entry_13053(&late, dungeon).unwrap().is_none());
        }
        for (level, d, done) in [
            (84, 190, vec![3779]),
            (86, 101, vec![]),
            (87, 190, vec![]),
            (88, 191, vec![3779, 3944]),
            (85, 192, vec![13053]),
        ] {
            let planned = q.auto_entry_13053(&row(level, &[], &done), d).unwrap();
            assert!(planned.is_none());
        }
        let late = q.auto_entry_13053(&row(90, &[], &[3779]), 190).unwrap();
        assert!(late.is_some());
        let mut blocked = row(85, &[], &[]);
        let mut state = blocked.state().unwrap();
        state["blade_song"] = json!({});
        blocked.state_json = state.to_string();
        assert!(q.auto_entry_13053(&blocked, 190).unwrap().is_none());
        let events = BTreeSet::new();
        let env = QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        assert!(
            !q.accept_conditions(&row(85, &[], &[]), 13053, &env)
                .unwrap()
        );
    }

    #[test]
    fn source_13053_daily_reset_keeps_story_history() {
        let q = NativeQuestCatalog::pinned().unwrap();
        let mut row = row(85, &[], &[13050, 13053, 3779]);
        let mut state = row.state().unwrap();
        state["quest_daily_day"] = json!("20260101");
        state["fatigue_day"] = json!("20260101");
        row.state_json = state.to_string();
        assert!(q.auto_entry_13053(&row, 190).unwrap().is_none());
        let state = crate::daily_fatigue::normalize_fatigue(&state, 1_800_000_000).unwrap();
        row.state_json = state.to_string();
        assert_eq!(state["completed_quests"], json!([3779]));
        assert!(q.auto_entry_13053(&row, 190).unwrap().is_some());
    }

    #[test]
    fn source_13053_hunt_counts_are_independent_of_13050() {
        let q = NativeQuestCatalog::pinned().unwrap();
        let before = row(86, &[13050, 13053], &[]);
        for dungeon in [101, 195, 7533, 8012, 7154] {
            let outside = q
                .hunt_kill_13053(&before, dungeon, 0, 1, true, true)
                .unwrap();
            assert!(outside.is_none());
        }
        let friend = q.hunt_kill_13053(&before, 190, 0, 1, false, true).unwrap();
        assert!(friend.is_none());
        let inactive = q
            .hunt_kill_13053(&row(86, &[13050], &[]), 190, 0, 1, true, true)
            .unwrap();
        assert!(inactive.is_none());
        let completed = q
            .hunt_kill_13053(&row(86, &[13053], &[13053]), 190, 0, 1, true, true)
            .unwrap();
        assert!(completed.is_none());
        let first = q
            .hunt_kill_13053(&before, 190, 0, 1, true, false)
            .unwrap()
            .unwrap();
        assert_eq!(
            first.state().unwrap()["epic_hunt_counts"]["13053"],
            json!([1, 0])
        );
        let second = q
            .hunt_kill_13053(&first, 194, 2, 2, true, true)
            .unwrap()
            .unwrap();
        assert_eq!(
            second.state().unwrap()["epic_hunt_counts"]["13053"],
            json!([2, 1])
        );
        let mut last = second;
        let mut state = last.state().unwrap();
        state["epic_hunt_counts"] = json!({"13050": [12, 1], "13053": [139, 2]});
        last.state_json = state.to_string();
        let ready = q
            .hunt_kill_13053(&last, 194, 0, 0, true, true)
            .unwrap()
            .unwrap();
        let state = ready.state().unwrap();
        assert_eq!(
            state["epic_hunt_counts"],
            json!({"13050": [12, 1], "13053": [140, 3]})
        );
        assert_eq!(state["accepted_quests"], json!([13050, 13053]));
        assert_eq!(state["completed_quests"], json!([]));
        assert_eq!(state["gold"], 100);
        let capped = q.hunt_kill_13053(&ready, 190, 0, 1, true, true).unwrap();
        assert!(capped.is_none());
    }
}
