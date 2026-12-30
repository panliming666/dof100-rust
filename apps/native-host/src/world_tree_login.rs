//! A122 exact source first ordinary Tree login candidate, detached only.
//! Fixed fd72 GameServer.ElfTree.cs::RecordTreeFactAsync(login:true),
//! ElfProgress.cs::TreeFacts.At and WorldTreeDisplay.cs::PublishWorldTree03.
//! #604 actual source run52701452193/job163101592467 proved real prior
//! closed normal login, one real active C4 own document and two progress
//! rows, same-day reselect/relogin/close/reopen unchanged. No runtime
//! dispatch, write, eligibility, synthetic login, claim or reward here.
use crate::{
    festival::NativeFestivalCatalog,
    journey::{NativeJourneyCatalog, service_day},
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
};
use serde_json::{Value, json};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

pub(crate) struct WorldTreeScope<'a> {
    snapshot: &'a NativeAccountSnapshot,
    row: &'a CharacterRecord,
    day: i32,
    week: i32,
}

impl<'a> WorldTreeScope<'a> {
    /// Future caller must independently establish the existing actual
    /// current authenticated ordinary owner/endpoint and isolated validated
    /// 4182 source visibility (not just trust a client request). This
    /// detached scope never grants general event visibility or role access.
    pub(crate) fn checked(
        snapshot: &'a NativeAccountSnapshot,
        physical: &'a CharacterRecord,
        complete_roles: &[CharacterRecord],
        trusted_now: i64,
        actual_current_owner: bool,
        validated_isolated_4182: bool,
    ) -> Result<Option<Self>, StoreError> {
        if !actual_current_owner
            || !validated_isolated_4182
            || snapshot.revision <= 0
            || physical.id == 0
            || physical.account_id.is_empty()
            || physical.account_id != snapshot.account.id
            || snapshot.characters.as_slice() != std::slice::from_ref(physical)
            || complete_roles != snapshot.characters.as_slice()
            || physical.slot != 0
            || physical.level != 1
            || physical.job != 2
            || physical.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
            || !(1..=253_402_300_799).contains(&trusted_now)
        {
            return Ok(None);
        }
        let day = service_day(trusted_now)?;
        let Some(week) = day.checked_sub(3).map(|value| value / 7).filter(|v| *v > 0) else {
            return Ok(None);
        };
        // The source proof used a real prior closed ordinary login, which
        // legitimately set this independent Adventure account day. Neither
        // fake an Adventure login nor modify it from the Tree path.
        let Some(adventure) = snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(Value::as_object)
            .and_then(|owners| owners.get(&physical.account_id))
            .and_then(Value::as_object)
        else {
            return Ok(None);
        };
        if adventure.get("LoginDay").and_then(Value::as_i64) != Some(i64::from(day))
            || adventure
                .get("LoginDays")
                .and_then(Value::as_i64)
                .is_none_or(|n| n < 1)
        {
            return Ok(None);
        }
        Ok(Some(Self {
            snapshot,
            row: physical,
            day,
            week,
        }))
    }
}

enum Image {
    Fresh {
        document: Value,
        owner_festival: Value,
    },
    SameDay,
}

fn first_tree(default_tree: &Value, day: i32, week: i32) -> Value {
    let mut next = default_tree.clone();
    next["Day"] = json!(day);
    next["Week"] = json!(week);
    next["LastLogin"] = json!(day);
    next["LoginAll"] = json!(1);
    next["LoginWeek"] = json!(1);
    next
}

fn image(scope: &WorldTreeScope<'_>, saved: &JourneyDocument) -> Result<Option<Image>, StoreError> {
    if saved.revision < 0 || (saved.revision == 0) != saved.document.is_none() {
        return Ok(None);
    }
    let default_doc = NativeJourneyCatalog::pinned()?.document(None)?;
    let document = saved
        .document
        .clone()
        .unwrap_or_else(|| default_doc.clone());
    let mut unrelated_doc = document.clone();
    let Some(festivals) = unrelated_doc
        .as_object_mut()
        .and_then(|fields| fields.insert("Festivals".to_owned(), json!({})))
    else {
        return Ok(None);
    };
    // No hidden gifts, pending mail, changes to other activity books or
    // any other owners. Never rewrite a mixed persisted document to default.
    if unrelated_doc != default_doc {
        return Ok(None);
    }
    let Some(owners) = festivals.as_object() else {
        return Ok(None);
    };
    if owners.keys().any(|owner| owner != &scope.row.account_id) {
        return Ok(None);
    }
    let catalog = NativeFestivalCatalog::pinned()?;
    let default_festival = catalog.normalize_account(None)?;
    let default_tree = default_festival.get("Tree").ok_or_else(invalid)?;
    let owner_festival = owners
        .get(&scope.row.account_id)
        .cloned()
        .unwrap_or_else(|| default_festival.clone());
    let mut unrelated = owner_festival.clone();
    let Some(stored_tree) = unrelated
        .as_object_mut()
        .and_then(|m| m.insert("Tree".to_owned(), default_tree.clone()))
    else {
        return Ok(None);
    };
    // Preserve existing require_supported and exact complete unrelated
    // canonical source defaults. Tree counts use FoundSets and Forest.Cleared;
    // these and every other activity field remain source-default.
    catalog.require_supported(&unrelated)?;
    if unrelated != default_festival {
        return Ok(None);
    }
    if stored_tree == *default_tree {
        Ok(Some(Image::Fresh {
            document,
            owner_festival,
        }))
    } else if stored_tree == first_tree(default_tree, scope.day, scope.week) {
        Ok(Some(Image::SameDay))
    } else {
        // No stale/future day, Thursday rollover, other task, ring, forest,
        // claim, or nondefault counter admission is inferred.
        Ok(None)
    }
}

fn body(login: bool) -> [u8; 238] {
    let mut bytes = [0; 238];
    // Fixed source weekly login Id4 and challenge login Id0 (slot8).
    // All other eighteen 13-byte rows, flags and points remain unchanged.
    let count = i32::from(login).to_le_bytes();
    bytes[52..56].copy_from_slice(&count);
    bytes[104..108].copy_from_slice(&count);
    bytes
}

/// Opaque candidate only: future source-authorized current C4 executor
/// must recheck the exact physical world/account/role/document and current
/// owner, config/day, before committing a single document CAS.
pub(crate) struct WorldTreeLoginWrite {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    next: Value,
}

pub(crate) struct WorldTreeLoginParts {
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) expected: JourneyDocument,
    pub(crate) next: Value,
}

impl WorldTreeLoginWrite {
    pub(crate) fn into_parts(self) -> WorldTreeLoginParts {
        WorldTreeLoginParts {
            snapshot: self.snapshot,
            expected: self.expected,
            next: self.next,
        }
    }
}

pub(crate) struct WorldTreeLoginPlan {
    pub(crate) write: Option<WorldTreeLoginWrite>,
    pub(crate) owner: String,
    pub(crate) role: u16,
    pub(crate) day: i32,
    pub(crate) week: i32,
    /// Positive body is publishable only after exact successful durable
    /// commit (or exact same-day no-op), same current owner and config.
    pub(crate) body: [u8; 238],
}

/// Pure first actual successful C4 only. The authenticated current
/// ordinary source C4 admission must have completed; a heartbeat, packet
/// argument, failed selection or previously unverified actor is not a
/// source login fact. The caller must supply independent proof.
pub(crate) fn plan_login(
    scope: &WorldTreeScope<'_>,
    saved: &JourneyDocument,
    actual_completed_c4: bool,
) -> Result<Option<WorldTreeLoginPlan>, StoreError> {
    if !actual_completed_c4 {
        return Ok(None);
    }
    let Some(image) = image(scope, saved)? else {
        return Ok(None);
    };
    let write = match image {
        Image::SameDay => None,
        Image::Fresh {
            mut document,
            mut owner_festival,
        } => {
            let default_tree = owner_festival.get("Tree").ok_or_else(invalid)?;
            owner_festival["Tree"] = first_tree(default_tree, scope.day, scope.week);
            document["Festivals"]
                .as_object_mut()
                .ok_or_else(invalid)?
                .insert(scope.row.account_id.clone(), owner_festival);
            Some(WorldTreeLoginWrite {
                snapshot: scope.snapshot.clone(),
                expected: saved.clone(),
                next: document,
            })
        }
    };
    Ok(Some(WorldTreeLoginPlan {
        write,
        owner: scope.row.account_id.clone(),
        role: scope.row.id,
        day: scope.day,
        week: scope.week,
        body: body(true),
    }))
}

/// Same already-ready current owner only, future dedicated read-only path.
/// The exact default can be displayed for genuine closed-ready source scope;
/// exact same-day persisted first-login state returns the nonzero panel.
/// No source login record or eligibility is created by this read.
pub(crate) fn read_body(
    scope: &WorldTreeScope<'_>,
    saved: &JourneyDocument,
    actual_ready_read: bool,
    genuine_closed_ready_default: bool,
) -> Result<Option<[u8; 238]>, StoreError> {
    if !actual_ready_read {
        return Ok(None);
    }
    Ok(match image(scope, saved)? {
        Some(Image::SameDay) => Some(body(true)),
        Some(Image::Fresh { .. }) if genuine_closed_ready_default => Some(body(false)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use sha2::{Digest, Sha256};
    use std::collections::BTreeMap;
    // Synthetic pure unit fixture only, never persisted or used as source
    // authority. Actual source #604 independently proved natural real day.
    const NOW: i64 = 1_798_598_400;

    fn fixture() -> NativeAccountSnapshot {
        let day = service_day(NOW).unwrap();
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"inventory":[]}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        NativeAccountSnapshot {
            revision: 3,
            globals: json!({"AdventureAccounts":{"fixture_owner":{"LoginDay":day,"LoginDays":1}}}),
            account: AccountRecord {
                id: "fixture_owner".into(),
                created: NOW,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row],
        }
    }
    fn scope(snapshot: &NativeAccountSnapshot) -> WorldTreeScope<'_> {
        WorldTreeScope::checked(
            snapshot,
            &snapshot.characters[0],
            &snapshot.characters,
            NOW,
            true,
            true,
        )
        .unwrap()
        .unwrap()
    }
    fn empty() -> JourneyDocument {
        JourneyDocument {
            revision: 0,
            document: None,
        }
    }

    #[test]
    fn exact_first_owned_tree_login_document_and_same_day_readback() {
        let s = fixture();
        let actor = scope(&s);
        let first = plan_login(&actor, &empty(), true).unwrap().unwrap();
        assert_eq!(first.owner, s.account.id);
        assert_eq!(
            (first.role, first.day, first.week),
            (s.characters[0].id, actor.day, actor.week)
        );
        assert_eq!(
            format!("{:x}", Sha256::digest(first.body)),
            "ffeadcb26f068d1c1653616b054fa23231f887ad3ae32f4b20684495ac2dc1fb"
        );
        let parts = first.write.unwrap().into_parts();
        assert_eq!(parts.snapshot.revision, s.revision);
        assert_eq!(parts.snapshot.globals, s.globals);
        assert_eq!(parts.snapshot.account.id, s.account.id);
        assert_eq!(parts.snapshot.characters, s.characters);
        assert_eq!(parts.expected, empty());
        let mut expected = NativeJourneyCatalog::pinned()
            .unwrap()
            .document(None)
            .unwrap();
        let mut f = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        let mut expected_tree = f["Tree"].clone();
        expected_tree["Day"] = json!(actor.day);
        expected_tree["Week"] = json!(actor.week);
        expected_tree["LastLogin"] = json!(actor.day);
        expected_tree["LoginAll"] = json!(1);
        expected_tree["LoginWeek"] = json!(1);
        f["Tree"] = expected_tree;
        expected["Festivals"][&s.account.id] = f;
        assert_eq!(parts.next, expected);
        let saved = JourneyDocument {
            revision: 1,
            document: Some(parts.next),
        };
        let duplicate = plan_login(&actor, &saved, true).unwrap().unwrap();
        assert!(duplicate.write.is_none());
        assert_eq!(duplicate.body, first.body);
        assert_eq!(
            read_body(&actor, &saved, true, false).unwrap(),
            Some(first.body)
        );
        assert_eq!(
            read_body(&actor, &empty(), true, true).unwrap(),
            Some([0; 238])
        );
        assert_eq!(read_body(&actor, &empty(), true, false).unwrap(), None);
        assert!(plan_login(&actor, &empty(), false).unwrap().is_none());
        assert_eq!(read_body(&actor, &saved, false, true).unwrap(), None);
    }

    #[test]
    fn unsupported_tree_or_other_owner_state_never_becomes_first_login() {
        let s = fixture();
        let actor = scope(&s);
        let p = plan_login(&actor, &empty(), true)
            .unwrap()
            .unwrap()
            .write
            .unwrap()
            .into_parts()
            .next;
        for (field, value) in [
            ("Day", json!(actor.day - 1)),
            ("Day", json!(actor.day + 1)),
            ("Week", json!(actor.week + 1)),
            ("LastLogin", json!(-1)),
            ("LoginAll", json!(2)),
            ("LoginWeek", json!(2)),
            ("DailyMask", json!(1)),
            ("Points", json!(10)),
            ("ForestToday", json!(1)),
            ("Unknown", json!(true)),
            ("LoginAll", json!("1")),
        ] {
            let mut doc = p.clone();
            doc["Festivals"]["fixture_owner"]["Tree"][field] = value;
            let prior = JourneyDocument {
                revision: 1,
                document: Some(doc),
            };
            let before = prior.clone();
            assert!(plan_login(&actor, &prior, true).unwrap().is_none());
            assert_eq!(read_body(&actor, &prior, true, true).unwrap(), None);
            assert_eq!(prior, before);
        }
        for (key, value) in [
            ("FoundSets", json!(1)),
            ("Forest", json!({"Cleared":1})),
            ("ActiveRing", json!({})),
        ] {
            let mut doc = p.clone();
            doc["Festivals"]["fixture_owner"][key] = value;
            let prior = JourneyDocument {
                revision: 1,
                document: Some(doc),
            };
            assert!(matches!(
                plan_login(&actor, &prior, true),
                Ok(None) | Err(StoreError::InvalidRecord)
            ));
        }
        let mut other = p.clone();
        other["Festivals"]["peer"] = json!({});
        assert!(
            plan_login(
                &actor,
                &JourneyDocument {
                    revision: 1,
                    document: Some(other)
                },
                true
            )
            .unwrap()
            .is_none()
        );
        let mut unrelated = p.clone();
        unrelated["Mails"] = json!([{"unknown":true}]);
        assert!(
            plan_login(
                &actor,
                &JourneyDocument {
                    revision: 1,
                    document: Some(unrelated)
                },
                true
            )
            .unwrap()
            .is_none()
        );
        let mut invalid_owner = s.clone();
        invalid_owner.account.id = "peer".into();
        assert!(
            WorldTreeScope::checked(
                &invalid_owner,
                &invalid_owner.characters[0],
                &invalid_owner.characters,
                NOW,
                true,
                true
            )
            .unwrap()
            .is_none()
        );
        assert!(
            WorldTreeScope::checked(&s, &s.characters[0], &[], NOW, true, true)
                .unwrap()
                .is_none()
        );
        assert!(
            WorldTreeScope::checked(&s, &s.characters[0], &s.characters, NOW, false, true)
                .unwrap()
                .is_none()
        );
        assert!(
            WorldTreeScope::checked(&s, &s.characters[0], &s.characters, NOW, true, false)
                .unwrap()
                .is_none()
        );
        let mut stale = s.clone();
        stale.globals["AdventureAccounts"]["fixture_owner"]["LoginDay"] = json!(actor.day - 1);
        assert!(
            WorldTreeScope::checked(
                &stale,
                &stale.characters[0],
                &stale.characters,
                NOW,
                true,
                true
            )
            .unwrap()
            .is_none()
        );
    }
}
