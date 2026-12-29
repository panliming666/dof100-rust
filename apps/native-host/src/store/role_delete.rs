//! Ordinary, explicitly confirmed role removal. The caller holds the online
//! session registry while this world-locked transaction is performed.
use super::{AccountRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles};
use crate::{adventure_account, selection_session::RequestedRoster};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DeleteRequest {
    pub id: u16,
    pub name: String,
}
impl DeleteRequest {
    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let id = u16::from_le_bytes(body.get(..2)?.try_into().ok()?);
        let len = u32::from_le_bytes(body.get(2..6)?.try_into().ok()?) as usize;
        if id == 0
            || !(1..=12).contains(&len)
            || body.len() < 6 + len
            || body.len() > 6 + len + 15
            || body[6 + len..].iter().any(|b| *b != 0)
        {
            return None;
        }
        let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).ok()?;
        let name = profile.decode_nonblank_text(&body[6..6 + len], 12).ok()?;
        Some(Self { id, name })
    }
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn drop_key(value: &mut Value, key: &str, null_empty: bool) -> Result<(), StoreError> {
    if value.is_null() {
        return Ok(());
    }
    let map = value.as_object_mut().ok_or_else(invalid)?;
    let removed = map.remove(key).is_some();
    if removed && null_empty && map.is_empty() {
        *value = Value::Null;
    }
    Ok(())
}
#[cfg(test)]
pub(crate) fn plan_removal(
    snapshot: &NativeAccountSnapshot,
    request: &DeleteRequest,
    expected: &RequestedRoster,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    plan_removal_with_factory_growth_closed(snapshot, request, expected, now, false)
}
fn plan_removal_with_factory_growth_closed(
    snapshot: &NativeAccountSnapshot,
    request: &DeleteRequest,
    expected: &RequestedRoster,
    now: i64,
    factory_growth_closed: bool,
) -> Result<Option<Value>, StoreError> {
    let mut matches = snapshot.characters.iter().filter(|r| {
        r.id == request.id && r.account_id == snapshot.account.id && r.name == request.name
    });
    let Some(row) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Ok(None);
    }
    let live = RequestedRoster::from_physical(snapshot, row)?;
    if live.row != expected.row || live.fixed_revision != expected.fixed_revision {
        return Ok(None);
    }
    let owner = &snapshot.account.id;
    let raw = row.state()?;
    // Read an existing conversion or level exactly; removal never converts a
    // role. The supported host's absent operator activity file is a fixed
    // closed growth profile, so original C6 does not read/enforce the retained
    // enrollment there. Configured activity profiles keep their independent
    // registration guard; this never enables enrollment or an event.
    if crate::blade_delete::legacy_blocks_delete(row)
        || (!factory_growth_closed
            && snapshot.globals["BladeSong"]
                .get(owner)
                .is_some_and(|x| !x.is_null()))
        || snapshot.globals["AccountFixedMaterialBlocks"]
            .get(owner)
            .is_some()
    {
        return Ok(None);
    }
    let id = row.id.to_string();
    let mut globals = snapshot.globals.clone();
    if let Some(book) = globals.get_mut("Guilds").filter(|v| !v.is_null()) {
        let book = book.as_object_mut().ok_or_else(invalid)?;
        let people = book
            .get_mut("People")
            .ok_or_else(invalid)?
            .as_object_mut()
            .ok_or_else(invalid)?;
        if let Some(member) = people.get(&id) {
            if member
                .get("Guild")
                .map_or(Some(0), Value::as_i64)
                .ok_or_else(invalid)?
                != 0
            {
                return Ok(None);
            }
        }
        people.remove(&id);
        let applications = book.entry("Applications").or_insert(Value::Null);
        if applications.is_null() {
            *applications = json!({})
        }
        let applications = applications.as_object_mut().ok_or_else(invalid)?;
        if applications
            .values()
            .any(|v| v.get("Character").and_then(Value::as_u64).is_none())
        {
            return Err(invalid());
        }
        applications.retain(|_, v| v["Character"].as_u64() != Some(u64::from(row.id)));
    }
    // Source retains this account's adventure contribution, including prior
    // progress flags and references to other characters.
    let accounts = globals
        .as_object_mut()
        .ok_or_else(invalid)?
        .entry("AdventureAccounts")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?;
    let mut adventure = adventure_account::normalized_account(accounts.get(owner), now)?;
    let retired = adventure["Retired"]
        .as_u64()
        .ok_or_else(invalid)?
        .saturating_add(row.effective_experience()?);
    adventure["Retired"] = json!(retired);
    let completed = crate::quests::ids(&raw, "completed_quests")?;
    for (key, start, count) in [
        ("TreeQuests", 9758, 2),
        ("NeoQuests", 8891, 3),
        ("SanctuaryQuests", 17000, 5),
    ] {
        let old = adventure[key].as_i64().ok_or_else(invalid)?;
        let mask = completed
            .iter()
            .filter(|q| **q >= start && **q < start + count)
            .fold(old, |mask, q| mask | (1i64 << (q - start)));
        adventure[key] = json!(mask);
    }
    if !adventure["Display"].is_null() {
        let display = adventure["Display"].as_object_mut().ok_or_else(invalid)?;
        if display.values().any(|v| v.as_u64().is_none()) {
            return Err(invalid());
        }
        display.retain(|_, v| v.as_u64() != Some(u64::from(row.id)));
    }
    drop_key(&mut adventure["MasteryByCharacter"], &id, false)?;
    accounts.insert(owner.clone(), adventure);
    if let Some(options) = globals.get_mut("NativeOptions").filter(|v| !v.is_null()) {
        if let Some(owner_options) = options.as_object_mut().ok_or_else(invalid)?.get_mut(owner) {
            if let Some(characters) = owner_options
                .as_object_mut()
                .ok_or_else(invalid)?
                .get_mut("Characters")
            {
                drop_key(characters, &id, true)?;
            }
        }
    }
    crate::legacy_fixed::preserve_globals(&snapshot.globals, &globals)?;
    Ok(Some(globals))
}

impl NativeMysqlStore {
    pub(crate) fn remove_character_confirmed(
        &self,
        owner: &str,
        request: &DeleteRequest,
        expected: &RequestedRoster,
        now: i64,
        factory_growth_closed: bool,
    ) -> Result<bool, StoreError> {
        if owner.is_empty()
            || expected.row.account_id != owner
            || expected.row.id != request.id
            || expected.row.name != request.name
        {
            return Ok(false);
        }
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let Some(account): Option<String> = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE BINARY account_id=BINARY :owner",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?
        else {
            return Ok(false);
        };
        let account: AccountRecord = serde_json::from_str(&account).map_err(|_| invalid())?;
        if account.id != owner || revision < 0 {
            return Err(invalid());
        }
        let globals = serde_json::from_str(&raw).map_err(|_| invalid())?;
        let all_characters = roles::read_roles(&mut tx)?;
        let characters = all_characters
            .iter()
            .filter(|r| r.account_id == owner)
            .cloned()
            .collect();
        let snapshot = NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters,
        };
        let Some(mut globals) = plan_removal_with_factory_growth_closed(
            &snapshot,
            request,
            expected,
            now,
            factory_growth_closed,
        )?
        else {
            return Ok(false);
        };
        // Source SaveFile carries every baseline owner's established wallet
        // across deletion, including a foreign role created since its last
        // wallet-creating save. This shares the existing no-delta preparation
        // without introducing a debit, credit or extra transaction.
        super::selection::prepare_missing_account_cera(&mut globals, &all_characters)?;
        tx.exec_drop("DELETE FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner AND BINARY character_name=BINARY :name",
            params!{"id"=>request.id,"owner"=>owner,"name"=>&request.name}).map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let next = revision.checked_add(1).ok_or_else(invalid)?;
        tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
            params!{"next"=>next,"globals"=>globals.to_string(),"old"=>revision}).map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::CharacterRecord;

    fn body(id: u16, name: &str) -> Vec<u8> {
        let mut b = id.to_le_bytes().to_vec();
        b.extend((name.len() as u32).to_le_bytes());
        b.extend(name.as_bytes());
        b
    }
    #[test]
    fn exact_identity_input() {
        let raw = body(65, "DeleteA");
        assert_eq!(
            DeleteRequest::parse(&raw),
            Some(DeleteRequest {
                id: 65,
                name: "DeleteA".into()
            })
        );
        assert!(DeleteRequest::parse(&[raw.as_slice(), &[0; 15]].concat()).is_some());
        for bad in [
            vec![],
            body(0, "DeleteA"),
            body(65, ""),
            body(65, "TooLongNameHere"),
            raw[..raw.len() - 1].to_vec(),
            [raw.as_slice(), &[1]].concat(),
        ] {
            assert!(DeleteRequest::parse(&bad).is_none());
        }
    }
    #[test]
    fn source_removal_plan_guards() {
        let row=CharacterRecord{id:65,account_id:"owner".into(),slot:0,name:"DeleteA".into(),level:1,job:0,state_json:json!({"level":1,"exp":1234,"completed_quests":[9758,9758,8892,17000],"inventory":[]}).to_string(),favorite_slot:0,other:Default::default()};
        let sibling = CharacterRecord {
            id: 66,
            slot: 1,
            name: "KeepB".into(),
            ..row.clone()
        };
        let mut snapshot = NativeAccountSnapshot {
            revision: 3,
            globals: json!({"AdventureAccounts":{"owner":{"Retired":12,"Display":{"1":65,"2":66},"MasteryByCharacter":{"65":100,"66":200},"TreeQuests":2},"other":{"opaque":true}},"NativeOptions":{"owner":{"Main":"keep","Characters":{"65":{"Values":"old"},"66":{"Values":"kept"}}}},"Guilds":{"Groups":{},"People":{"65":{"Guild":0},"66":{"Guild":1}},"Applications":{"1":{"Character":65},"2":{"Character":66}}}}),
            account: AccountRecord {
                id: "owner".into(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone(), sibling],
        };
        let expected = RequestedRoster::from_physical(&snapshot, &row).unwrap();
        let req = DeleteRequest {
            id: 65,
            name: "DeleteA".into(),
        };
        let now = 1798300800;
        let plan = plan_removal(&snapshot, &req, &expected, now)
            .unwrap()
            .unwrap();
        assert_eq!(plan["AdventureAccounts"]["owner"]["Retired"], 1246);
        assert_eq!(plan["AdventureAccounts"]["owner"]["TreeQuests"], 3);
        assert_eq!(plan["AdventureAccounts"]["owner"]["NeoQuests"], 2);
        assert_eq!(plan["AdventureAccounts"]["owner"]["SanctuaryQuests"], 1);
        assert_eq!(
            plan["AdventureAccounts"]["owner"]["Display"],
            json!({"2":66})
        );
        assert_eq!(
            plan["AdventureAccounts"]["owner"]["MasteryByCharacter"],
            json!({"66":200})
        );
        assert_eq!(
            plan["AdventureAccounts"]["other"],
            snapshot.globals["AdventureAccounts"]["other"]
        );
        assert_eq!(
            plan["NativeOptions"]["owner"]["Characters"],
            json!({"66":{"Values":"kept"}})
        );
        assert_eq!(plan["Guilds"]["People"], json!({"66":{"Guild":1}}));
        assert_eq!(
            plan["Guilds"]["Applications"],
            json!({"2":{"Character":66}})
        );
        snapshot.globals["Guilds"]["People"]["65"]["Guild"] = json!(1);
        assert!(
            plan_removal(&snapshot, &req, &expected, now)
                .unwrap()
                .is_none()
        );
        snapshot.globals["Guilds"]["People"]["65"]["Guild"] = json!(0);
        snapshot.globals["BladeSong"] = json!({"owner":{"CharId":65}});
        assert!(
            plan_removal(&snapshot, &req, &expected, now)
                .unwrap()
                .is_none()
        );
        snapshot.globals["BladeSong"] = json!({});
        assert!(
            plan_removal(
                &snapshot,
                &DeleteRequest {
                    id: 65,
                    name: "deletea".into()
                },
                &expected,
                now
            )
            .unwrap()
            .is_none()
        );
        snapshot.characters[0].favorite_slot = 1;
        assert!(
            plan_removal(&snapshot, &req, &expected, now)
                .unwrap()
                .is_none()
        );
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use crate::store::CharacterRecord;
    #[test]
    #[ignore = "requires actual pinned C# source fixture output"]
    fn source_role_delete_parity() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ROLE_DELETE_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 5);
        let mut saved = 0;
        for case in cases {
            let owner = case["Owner"].as_str().unwrap();
            let before = &case["Before"];
            let after = &case["After"];
            let characters: Vec<CharacterRecord> =
                serde_json::from_value(before["Characters"].clone()).unwrap();
            let account: AccountRecord = before["Accounts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == owner)
                .map(|v| serde_json::from_value(v.clone()).unwrap())
                .unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: before["Revision"].as_i64().unwrap(),
                globals: before["Globals"].clone(),
                account,
                characters: characters
                    .iter()
                    .filter(|r| r.account_id == owner)
                    .cloned()
                    .collect(),
            };
            let request = DeleteRequest {
                id: case["Id"].as_u64().unwrap() as u16,
                name: case["Name"].as_str().unwrap().into(),
            };
            let expected = snapshot
                .characters
                .iter()
                .find(|r| r.id == request.id)
                .map(|r| RequestedRoster::from_physical(&snapshot, r).unwrap());
            let planned = expected.as_ref().and_then(|r| {
                plan_removal(&snapshot, &request, r, case["Now"].as_i64().unwrap()).unwrap()
            });
            assert_eq!(
                planned.is_some(),
                case["Saved"].as_bool().unwrap(),
                "{}",
                case["Label"]
            );
            if let Some(globals) = planned {
                saved += 1;
                assert_eq!(globals, after["Globals"], "{}", case["Label"]);
                let retained: Vec<CharacterRecord> = characters
                    .into_iter()
                    .filter(|r| r.id != request.id)
                    .collect();
                let source_rows: Vec<CharacterRecord> =
                    serde_json::from_value(after["Characters"].clone()).unwrap();
                assert_eq!(retained, source_rows);
                assert_eq!(after["Revision"], snapshot.revision + 1);
            } else {
                assert_eq!(before, after)
            }
        }
        assert_eq!(saved, 2);
        println!("NATIVE_ROLE_DELETE_SOURCE_PASS cases=5 commits=2");
    }
}
