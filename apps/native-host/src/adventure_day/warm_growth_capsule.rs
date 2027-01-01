//! Ordinary same-level growth-capsule redemption from earned account EXP.
use super::*;
use crate::adventure_session::{AdventureCommandContext, after_tutorial_command};
use dof100_domain::native_level_progression::level_for_experience;

const CAPSULE_UNIT: u64 = 11_691_495;
const CAPSULE_CAP: u64 = CAPSULE_UNIT * 10;
const CAPSULE_EXP: u64 = 1_000_000;

enum CapsulePlan {
    Redeem {
        row: CharacterRecord,
        data: Value,
        award: u64,
    },
    Rejected(&'static str),
}

fn plan(row: &CharacterRecord, data: &Value) -> Result<CapsulePlan, StoreError> {
    if !(50..=94).contains(&row.level) {
        return Ok(CapsulePlan::Rejected("成长胶囊仅供 50 至 94 级角色领取。"));
    }
    let capsule = data["Capsule"].as_u64().ok_or(StoreError::InvalidRecord)?;
    if capsule > CAPSULE_CAP {
        return Err(StoreError::InvalidRecord);
    }
    let units = (capsule / CAPSULE_UNIT).min(10);
    if units == 0 {
        return Ok(CapsulePlan::Rejected("还没有攒满一个成长胶囊。"));
    }
    let award = units * CAPSULE_EXP;
    if crate::premium_reconcile::stage86_xp(row, award)? != award {
        return Ok(CapsulePlan::Rejected(
            "将超出当前阶段等级上限，成长胶囊已保留。",
        ));
    }
    let current = row.effective_experience()?;
    let total = current
        .checked_add(award)
        .ok_or(StoreError::InvalidRecord)?;
    // This verified path does not open any level-crossing, new-story or
    // automatic skill awards. The capsule remains untouched in that case.
    if level_for_experience(current) != row.level || level_for_experience(total) != row.level {
        return Ok(CapsulePlan::Rejected(
            "本次未能领取成长胶囊，请重新打开冒险团。",
        ));
    }
    let redeemed = data["Redeemed"].as_u64().ok_or(StoreError::InvalidRecord)?;
    let mut next = data.clone();
    next["Capsule"] = json!(capsule - units * CAPSULE_UNIT);
    next["Redeemed"] = json!(redeemed.saturating_add(award));
    let next_row = crate::premium_reconcile::grant_growth_experience(row, total, row.level)?;
    Ok(CapsulePlan::Redeem {
        row: next_row,
        data: next,
        award,
    })
}

pub struct WarmCapsuleScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub now: i64,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub guild: (u32, u32),
}

pub struct PreparedWarmCapsule {
    pub saved: Option<(NativeAccountSnapshot, CharacterRecord, AdventureSession)>,
    pub packets: Vec<EntryPacket>,
}

fn declined(reason: &str) -> Result<PreparedWarmCapsule, StoreError> {
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 1491,
        body: vec![0, 1, 0],
        compressed: false,
    }];
    crate::mailbox_commands::activity(&mut packets, reason, true)?;
    Ok(PreparedWarmCapsule {
        saved: None,
        packets,
    })
}

pub fn warm_growth_capsule(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmCapsuleScope<'_>,
) -> Result<Option<PreparedWarmCapsule>, StoreError> {
    let WarmCapsuleScope {
        row,
        cache,
        now,
        runtime,
        guild,
    } = scope;
    if warm_owner_overview(snapshot, row, cache, now)?.is_none() {
        return Ok(None);
    }
    let Some(physical) = snapshot.characters.iter().find(|r| *r == row) else {
        return Ok(None);
    };
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let (candidate, next_data, award) = match plan(physical, &data)? {
        CapsulePlan::Redeem { row, data, award } => (row, data, award),
        CapsulePlan::Rejected(reason) => return Ok(Some(declined(reason)?)),
    };
    let candidate =
        crate::selection_switch::commit_projection(snapshot, physical, &candidate, now)?;
    let next_data = account_challenges(Some(previous), &next_data, now)?;
    if ChallengeCatalog::pinned()?.has_unclaimed_completed(&next_data)? {
        return Ok(None);
    }
    let next = globals(snapshot, next_data);
    let mut planned = snapshot.clone();
    planned.globals = next.clone();
    let role = planned
        .characters
        .iter_mut()
        .find(|r| r.id == row.id)
        .ok_or(StoreError::InvalidRecord)?;
    *role = candidate.clone();
    let post = after_tutorial_command(
        &planned,
        &candidate,
        &AdventureCommandContext {
            before: row,
            runtime,
            cache,
            now,
            guild,
        },
    )?;
    let mut expected_progress = cache.progress.clone();
    expected_progress.capsule = expected_progress
        .capsule
        .checked_sub(award / CAPSULE_EXP * CAPSULE_UNIT)
        .ok_or(StoreError::InvalidRecord)?;
    // The account's previously earned team EXP must not be counted twice,
    // and this small scope admits no new challenge grants or roster change.
    if post.globals != next || post.cache.progress != expected_progress {
        return Ok(None);
    }
    let premium = crate::premium_state::PremiumView::read(&planned.globals, &candidate.account_id)?;
    let mut packets = vec![
        crate::tutorial_combat::experience_packet(&candidate, &planned.globals)?,
        packet(
            19,
            crate::skills::skill19_body(
                &candidate,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(now),
            )?,
        ),
    ];
    packets.extend(
        crate::quest_accept::snapshot_packets(&planned, &candidate, now)?
            .into_iter()
            .filter(|p| matches!(p.opcode, 561 | 342 | 21)),
    );
    let mut notices = Vec::new();
    let mut progress_count = 0;
    // Source SendAdventureLevel and UpdateAdventureProgress publish N1337
    // before ACK/activity. The unchanged-level source challenge delta is
    // then the distinct post-command publication, not part of the award.
    for p in post.packets {
        match p.opcode {
            1337 => {
                progress_count += 1;
                packets.push(p);
            }
            1765 => notices.push(p),
            _ => return Ok(None),
        }
    }
    if progress_count != 1 {
        return Ok(None);
    }
    packets.push(EntryPacket {
        class: 1,
        opcode: 1491,
        body: vec![1],
        compressed: false,
    });
    crate::mailbox_commands::activity(
        &mut packets,
        &format!(
            "已领取冒险团成长胶囊，当前角色获得 {},000,000 点经验。",
            award / CAPSULE_EXP
        ),
        false,
    )?;
    packets.extend(notices);
    let saved = match store.save_native_world_stage(snapshot, &candidate, &next, true) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(Some(declined("本次未能领取成长胶囊，请重新打开冒险团。")?));
        }
        Err(error) => return Err(error),
    };
    Ok(Some(PreparedWarmCapsule {
        saved: Some((saved.snapshot, saved.character, post.cache)),
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dof100_domain::native_level_progression::experience_for_level;

    fn role(level: u8) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "owner".into(),
            slot: 0,
            name: "member".into(),
            level,
            job: 0,
            state_json: json!({
                "level":level,
                "exp":experience_for_level(level).unwrap(),
                "grow_type":0
            })
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }

    #[test]
    fn stage86_xp_warm_capsule_keeps_balance_at_limit() {
        let data = json!({"Capsule":CAPSULE_UNIT,"Redeemed":0});
        let result = plan(&role(86), &data).unwrap();
        assert_eq!(
            matches!(result, CapsulePlan::Rejected(_)),
            crate::campaign86::configured().unwrap().is_some()
        );
    }

    #[test]
    fn same_level_capsule_has_exact_earned_debit_and_redeemed_receipt() {
        let row = role(80);
        let data = json!({"Capsule":CAPSULE_UNIT+9,"Redeemed":0,"Extra":CAPSULE_UNIT+9});
        let CapsulePlan::Redeem {
            row: next,
            data: earned,
            award,
        } = plan(&row, &data).unwrap()
        else {
            panic!("ordinary same-level redemption");
        };
        assert_eq!(next.level, row.level);
        assert_eq!(
            next.effective_experience().unwrap() - row.effective_experience().unwrap(),
            CAPSULE_EXP
        );
        assert_eq!(award, CAPSULE_EXP);
        assert_eq!(earned["Capsule"], 9);
        assert_eq!(earned["Redeemed"], CAPSULE_EXP);
        assert_eq!(earned["Extra"], data["Extra"]);
        assert!(matches!(
            plan(&next, &earned).unwrap(),
            CapsulePlan::Rejected(_)
        ));
        assert!(matches!(
            plan(&role(49), &data).unwrap(),
            CapsulePlan::Rejected(_)
        ));
        assert!(matches!(
            plan(&role(95), &data).unwrap(),
            CapsulePlan::Rejected(_)
        ));
        let mut near = row;
        let mut state = near.state().unwrap();
        state["exp"] = json!(experience_for_level(81).unwrap() - 1);
        near.state_json = state.to_string();
        assert!(matches!(
            plan(&near, &data).unwrap(),
            CapsulePlan::Rejected(_)
        ));
    }
}
