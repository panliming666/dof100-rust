//! The two character profiles are separate from account N173.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use base64::{Engine, engine::general_purpose::STANDARD};

pub fn character_options(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(StoreError::InvalidRecord);
    }
    let saved = snapshot
        .globals
        .get("NativeOptions")
        .and_then(|v| v.get(&row.account_id))
        .and_then(|v| v.get("Characters"))
        .and_then(|v| v.get(row.id.to_string()));
    let bytes = |key: &str| -> Result<Option<Vec<u8>>, StoreError> {
        saved
            .and_then(|v| v.get(key))
            .filter(|v| !v.is_null())
            .map(|v| {
                STANDARD
                    .decode(v.as_str().ok_or(StoreError::InvalidRecord)?)
                    .map_err(|_| StoreError::InvalidRecord)
            })
            .transpose()
    };
    let values = bytes("Values")?;
    let options = if let Some(v) = values.filter(|v| v.len() == 512) {
        let mut out = 512u32.to_le_bytes().to_vec();
        out.extend(v);
        out
    } else {
        include_bytes!("../resources/native-entry/Select376.bin").to_vec()
    };
    let bindings = bytes("Bindings")?;
    let mut keys =
        if let Some(v) = bindings.filter(|v| !v.is_empty() && v.len() < 1400 && !v.contains(&0)) {
            let mut out = vec![0];
            out.extend((v.len() as u32).to_le_bytes());
            out.extend(v);
            out
        } else {
            include_bytes!("../resources/native-entry/Select440.bin").to_vec()
        };
    keys[0] = u8::from(row.job == 10);
    Ok((options, keys))
}

/// Settings edits are applied to an authenticated owner, never a character ID
/// supplied by a settings request. Validate a complete input before staging a
/// change so malformed or duplicate saves cannot advance the world revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SettingsEdit {
    Main(Vec<u8>),
    Phrase { second: bool, page: Vec<u8> },
    Flag { choice: u8, enabled: bool },
    Values(Vec<u8>),
    Bindings(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IncompleteBindings;

impl SettingsEdit {
    pub(crate) fn parse(opcode: u16, body: &[u8]) -> Result<Option<Self>, IncompleteBindings> {
        if opcode == 1932 {
            return Ok(match body {
                [choice @ 0..=1, enabled @ 0..=1] => Some(Self::Flag {
                    choice: *choice,
                    enabled: *enabled == 1,
                }),
                _ => None,
            });
        }
        let offset = usize::from(opcode == 368);
        let block = body
            .get(offset..offset + 4)
            .and_then(|header| <[u8; 4]>::try_from(header).ok())
            .and_then(|header| {
                let block = body.get(offset + 4..)?;
                (usize::try_from(i32::from_le_bytes(header)).ok()? == block.len()).then_some(block)
            });
        if opcode == 198 {
            let text = block
                .and_then(|data| dof100_domain::native_binding_text::BindingText::parse(data).ok())
                .ok_or(IncompleteBindings)?;
            return Ok(Some(Self::Bindings(text.as_bytes().to_vec())));
        }
        let Some(block) = block else {
            return Ok(None);
        };
        Ok(match opcode {
            197 if block.len() == 394
                && matches!(u16::from_le_bytes([block[82], block[83]]), 0..=2 | 0x7fff)
                && matches!(u16::from_le_bytes([block[6], block[7]]), 0..=3 | 0x7fff) =>
            {
                Some(Self::Main(block.to_vec()))
            }
            368 if body[0] <= 1 && block.len() == 300 => {
                let mut page = vec![0; 300];
                for (source, dest) in block.chunks_exact(60).zip(page.chunks_exact_mut(60)) {
                    let Some(end) = source.iter().position(|&b| b == 0) else {
                        return Ok(None);
                    };
                    dest[..end].copy_from_slice(&source[..end]);
                }
                Some(Self::Phrase {
                    second: body[0] == 1,
                    page,
                })
            }
            439 if block.len() == 512 => Some(Self::Values(block.to_vec())),
            _ => None,
        })
    }

    pub(crate) fn character_only(&self) -> bool {
        matches!(self, Self::Values(_) | Self::Bindings(_))
    }

    pub(crate) fn binding_update(&self) -> bool {
        matches!(self, Self::Bindings(_))
    }
}

/// Plan one native settings save without touching unrelated globals, account
/// records or sibling characters. Preserve unknown existing profile fields.
pub(crate) fn with_edit(
    globals: &serde_json::Value,
    owner: &str,
    role: Option<u16>,
    edit: &SettingsEdit,
) -> Result<Option<serde_json::Value>, StoreError> {
    use serde_json::{Value, json};
    if owner.is_empty() || edit.character_only() && role.is_none() || !globals.is_object() {
        return Ok(None);
    }
    let options = globals.get("NativeOptions").filter(|v| !v.is_null());
    if options.is_some_and(|v| !v.is_object()) {
        return Err(StoreError::InvalidRecord);
    }
    let old = options.and_then(|v| v.get(owner));
    let mut account = old.cloned().unwrap_or_else(
        || json!({"Main":null,"FirstPage":null,"SecondPage":null,"Flags":0,"Characters":null}),
    );
    let profile = account.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    let set_bytes = |target: &mut serde_json::Map<String, Value>,
                     key: &str,
                     bytes: &[u8]|
     -> Result<bool, StoreError> {
        let previous = target
            .get(key)
            .filter(|v| !v.is_null())
            .map(|v| {
                STANDARD
                    .decode(v.as_str().ok_or(StoreError::InvalidRecord)?)
                    .map_err(|_| StoreError::InvalidRecord)
            })
            .transpose()?;
        if previous.as_deref() == Some(bytes) {
            return Ok(false);
        }
        target.insert(key.to_owned(), json!(STANDARD.encode(bytes)));
        Ok(true)
    };
    let changed = match edit {
        SettingsEdit::Main(bytes) => set_bytes(profile, "Main", bytes)?,
        SettingsEdit::Phrase { second, page } => set_bytes(
            profile,
            if *second { "SecondPage" } else { "FirstPage" },
            page,
        )?,
        SettingsEdit::Flag { choice, enabled } => {
            let flags = profile
                .get("Flags")
                .map_or(Some(0), Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .ok_or(StoreError::InvalidRecord)?;
            let bit = 1u32 << *choice;
            let updated = (flags & !bit) | (bit << 16) | if *enabled { bit } else { 0 };
            if updated == flags {
                false
            } else {
                profile.insert("Flags".to_owned(), json!(updated));
                true
            }
        }
        SettingsEdit::Values(bytes) | SettingsEdit::Bindings(bytes) => {
            let roles = profile.entry("Characters").or_insert(Value::Null);
            if roles.is_null() {
                *roles = json!({});
            }
            let slots = roles.as_object_mut().ok_or(StoreError::InvalidRecord)?;
            let key = role.ok_or(StoreError::InvalidRecord)?.to_string();
            let saved = slots
                .entry(key)
                .or_insert_with(|| json!({"Values":null,"Bindings":null,"StoryLevel":0}));
            set_bytes(
                saved.as_object_mut().ok_or(StoreError::InvalidRecord)?,
                if edit.binding_update() {
                    "Bindings"
                } else {
                    "Values"
                },
                bytes,
            )?
        }
    };
    if !changed {
        return Ok(None);
    }
    let mut result = globals.clone();
    let options = result
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .entry("NativeOptions")
        .or_insert(Value::Null);
    if options.is_null() {
        *options = json!({});
    }
    options
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), account);
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn counted(data: &[u8]) -> Vec<u8> {
        let mut result = (data.len() as u32).to_le_bytes().to_vec();
        result.extend(data);
        result
    }
    fn edit(opcode: u16, data: &[u8]) -> SettingsEdit {
        SettingsEdit::parse(opcode, data).unwrap().unwrap()
    }
    #[test]
    fn settings_main_and_flags_are_account_only() {
        let globals = json!({"Untouched":{"x":9},"NativeOptions":{"other":{"Flags":3}}});
        let main = vec![0; 394];
        let change = edit(197, &counted(&main));
        let saved = with_edit(&globals, "owner", None, &change)
            .unwrap()
            .unwrap();
        assert_eq!(saved["Untouched"], globals["Untouched"]);
        assert_eq!(
            saved["NativeOptions"]["other"],
            globals["NativeOptions"]["other"]
        );
        assert_eq!(
            saved["NativeOptions"]["owner"]["Main"],
            json!(STANDARD.encode(main))
        );
        assert!(
            with_edit(&saved, "owner", Some(7), &change)
                .unwrap()
                .is_none()
        );
        let flag = edit(1932, &[1, 1]);
        let saved = with_edit(&saved, "owner", None, &flag).unwrap().unwrap();
        assert_eq!(saved["NativeOptions"]["owner"]["Flags"], 0x20002);
        let off = edit(1932, &[1, 0]);
        let saved = with_edit(&saved, "owner", None, &off).unwrap().unwrap();
        assert_eq!(saved["NativeOptions"]["owner"]["Flags"], 0x20000);
        assert!(with_edit(&saved, "owner", None, &off).unwrap().is_none());
        assert!(SettingsEdit::parse(1932, &[2, 1]).unwrap().is_none());
        assert!(SettingsEdit::parse(197, &[0; 7]).unwrap().is_none());
        let mut invalid = vec![0; 394];
        invalid[82] = 3;
        assert!(
            SettingsEdit::parse(197, &counted(&invalid))
                .unwrap()
                .is_none()
        );
        invalid[82] = 2;
        invalid[6] = 4;
        assert!(
            SettingsEdit::parse(197, &counted(&invalid))
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn settings_phrase_normalizes_only_terminated_slots() {
        let mut page = vec![99; 300];
        for slot in page.chunks_exact_mut(60) {
            slot[..3].copy_from_slice(b"hi\0");
        }
        let mut data = vec![1];
        data.extend(counted(&page));
        let change = edit(368, &data);
        let saved = with_edit(&json!({}), "owner", None, &change)
            .unwrap()
            .unwrap();
        let body = STANDARD
            .decode(
                saved["NativeOptions"]["owner"]["SecondPage"]
                    .as_str()
                    .unwrap(),
            )
            .unwrap();
        for slot in body.chunks_exact(60) {
            assert_eq!(&slot[..3], b"hi\0");
            assert!(slot[3..].iter().all(|&b| b == 0));
        }
        assert!(with_edit(&saved, "owner", None, &change).unwrap().is_none());
        page[2] = 99;
        let mut invalid = vec![1];
        invalid.extend(counted(&page));
        assert!(SettingsEdit::parse(368, &invalid).unwrap().is_none());
    }
    #[test]
    fn settings_bindings_and_values_are_character_local() {
        let globals = json!({"NativeOptions":{"owner":{"Flags":9,"Characters":{"7":{"StoryLevel":50,"Extension":3},"9":{"Bindings":"old"}}},"other":{"Flags":2}}});
        let raw = b"test\t+003\r\nsecond\t-99999999999\n";
        let change = edit(198, &counted(raw));
        assert!(
            with_edit(&globals, "owner", None, &change)
                .unwrap()
                .is_none()
        );
        let saved = with_edit(&globals, "owner", Some(7), &change)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved["NativeOptions"]["owner"]["Characters"]["7"]["Bindings"],
            json!(STANDARD.encode(raw))
        );
        assert_eq!(
            saved["NativeOptions"]["owner"]["Characters"]["7"]["StoryLevel"],
            50
        );
        assert_eq!(
            saved["NativeOptions"]["owner"]["Characters"]["7"]["Extension"],
            3
        );
        assert_eq!(
            saved["NativeOptions"]["owner"]["Characters"]["9"],
            globals["NativeOptions"]["owner"]["Characters"]["9"]
        );
        assert_eq!(
            saved["NativeOptions"]["other"],
            globals["NativeOptions"]["other"]
        );
        assert!(
            with_edit(&saved, "owner", Some(7), &change)
                .unwrap()
                .is_none()
        );
        for invalid in [b"".as_slice(), b"a\t1", b"a\t\n", b"a\t1\t2\n", b"a\t1\0\n"] {
            assert_eq!(
                SettingsEdit::parse(198, &counted(invalid)),
                Err(IncompleteBindings)
            );
        }
        let mut corrupt = counted(raw);
        corrupt[0] = 0;
        assert_eq!(SettingsEdit::parse(198, &corrupt), Err(IncompleteBindings));
        let bytes = vec![9; 512];
        let change = edit(439, &counted(&bytes));
        let saved = with_edit(&saved, "owner", Some(7), &change)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved["NativeOptions"]["owner"]["Characters"]["7"]["Values"],
            json!(STANDARD.encode(bytes))
        );
        assert_eq!(
            saved["NativeOptions"]["owner"]["Characters"]["7"]["Bindings"],
            json!(STANDARD.encode(raw))
        );
        assert!(
            SettingsEdit::parse(439, &counted(&[0; 511]))
                .unwrap()
                .is_none()
        );
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::{Value, json};

    #[test]
    #[ignore = "requires actual pinned C# settings planner output from Actions"]
    fn native_settings_source_parity() {
        let file = std::env::var("CSHARP_SETTINGS_JSON").unwrap();
        let source: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        let rows = source["Cases"].as_array().unwrap();
        assert_eq!(rows.len(), 28);
        let raw = |v: &Value| STANDARD.decode(v.as_str().unwrap()).unwrap();
        for case in rows {
            let before = json!({"NativeOptions":{"owner":case["Before"].clone()}});
            let opcode = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
            let role = case["Role"].as_u64().map(|v| u16::try_from(v).unwrap());
            let change = SettingsEdit::parse(opcode, &raw(&case["Body"]))
                .ok()
                .flatten();
            let updated = change
                .as_ref()
                .and_then(|edit| with_edit(&before, "owner", role, edit).unwrap());
            assert_eq!(
                updated.is_some(),
                case["Changed"].as_bool().unwrap(),
                "{}",
                case["Name"]
            );
            let globals = updated.unwrap_or(before);
            let account = &globals["NativeOptions"]["owner"];
            assert_eq!(account, &case["After"], "{}", case["Name"]);
            assert_eq!(
                crate::game::account_options(Some(account)).unwrap(),
                raw(&case["AccountMessage"])
            );
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                globals,
                account: AccountRecord {
                    id: "owner".to_owned(),
                    created: 0,
                    password_hash: None,
                    other: Default::default(),
                },
                characters: Vec::new(),
            };
            for (id, job, prefix) in [(7, 0, "Ordinary"), (8, 10, "Creator")] {
                let row = CharacterRecord {
                    id,
                    account_id: "owner".to_owned(),
                    slot: 0,
                    name: String::new(),
                    level: 1,
                    job,
                    state_json: "{}".to_owned(),
                    favorite_slot: 0,
                    other: Default::default(),
                };
                let (values, keys) = character_options(&snapshot, &row).unwrap();
                assert_eq!(
                    values,
                    raw(&case[format!("{prefix}Values").as_str()]),
                    "{}",
                    case["Name"]
                );
                assert_eq!(
                    keys,
                    raw(&case[format!("{prefix}Bindings").as_str()]),
                    "{}",
                    case["Name"]
                );
            }
        }
        println!(
            "NATIVE_SETTINGS_SOURCE_PASS cases={} account-and-character-displays=true",
            rows.len()
        );
    }
}
