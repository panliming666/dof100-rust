//! The two character profiles are separate from account N173.
use crate::store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use base64::{Engine, engine::general_purpose::STANDARD};

/// The source applies the same main-quality validation when displaying and
/// handling an existing ordinary native-options profile.
pub(crate) fn valid_main_values(data: &[u8]) -> bool {
    data.len() == 394
        && matches!(u16::from_le_bytes([data[82], data[83]]), 0..=2 | 0x7fff)
        && matches!(u16::from_le_bytes([data[6], data[7]]), 0..=3 | 0x7fff)
}

/// Canonicalize the original five fixed-length phrase slots. Every slot
/// must contain a NUL; bytes after its first NUL are zero in the projection.
pub(crate) fn normalized_phrase_page(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() != 300 {
        return None;
    }
    let mut page = vec![0; 300];
    for (source, dest) in data.chunks_exact(60).zip(page.chunks_exact_mut(60)) {
        let end = source.iter().position(|&b| b == 0)?;
        dest[..end].copy_from_slice(&source[..end]);
    }
    Some(page)
}

fn profile_object(
    value: Option<&serde_json::Value>,
) -> Result<Option<&serde_json::Map<String, serde_json::Value>>, StoreError> {
    value
        .filter(|value| !value.is_null())
        .map(|value| value.as_object().ok_or(StoreError::InvalidRecord))
        .transpose()
}

/// SendAsync's native story digest uses the current store profile, independent
/// of Selected's cached character state. Hidden stories use the actual level
/// without reading an older story receipt at all.
pub fn story_level(
    globals: &serde_json::Value,
    row: &CharacterRecord,
    hide_story: bool,
) -> Result<u32, StoreError> {
    if hide_story {
        return Ok(u32::from(row.level));
    }
    let options = profile_object(globals.get("NativeOptions"))?;
    let account = profile_object(options.and_then(|options| options.get(&row.account_id)))?;
    let characters = profile_object(account.and_then(|account| account.get("Characters")))?;
    let profile =
        profile_object(characters.and_then(|characters| characters.get(&row.id.to_string())))?;
    let saved = profile
        .and_then(|profile| profile.get("StoryLevel"))
        .map_or(Some(0), serde_json::Value::as_u64)
        .and_then(|level| u32::try_from(level).ok())
        .ok_or(StoreError::InvalidRecord)?;
    Ok(u32::from(row.level).min(saved))
}

pub fn project_story_packet(
    globals: &serde_json::Value,
    selected: Option<&CharacterRecord>,
    hide_story: bool,
    packet: &mut crate::town_entry::EntryPacket,
) -> Result<(), StoreError> {
    if packet.class == 0
        && packet.opcode == 1370
        && let Some(row) = selected
    {
        packet.body = story_level(globals, row, hide_story)?
            .to_le_bytes()
            .to_vec();
    }
    Ok(())
}

/// Match the Source SendAsync boundary, including configuration changes made
/// after C4. Read durable preferences here; the session's old account snapshot
/// is neither the client-view document nor the current options store.
pub fn project_stored_story_packet(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    packet: &mut crate::town_entry::EntryPacket,
) -> Result<(), StoreError> {
    if packet.class != 0 || packet.opcode != 1370 || selected.is_none() {
        return Ok(());
    }
    let document = store.native_document("client-view-settings")?;
    let hide = crate::client_view_settings::hide_story(document.as_ref())?;
    if hide {
        // StoryLevel does not consult NativeOptions on this branch.
        project_story_packet(&serde_json::Value::Null, selected, true, packet)
    } else {
        project_story_packet(&store.world_globals()?, selected, false, packet)
    }
}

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
    SkippedStory(u16),
    TrackedQuests(Vec<u32>),
    StoryLevel(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IncompleteBindings;

impl SettingsEdit {
    pub(crate) fn parse(opcode: u16, body: &[u8]) -> Result<Option<Self>, IncompleteBindings> {
        if opcode == 1417 {
            return Ok(match body {
                [low, high] => {
                    let story = u16::from_le_bytes([*low, *high]);
                    (story != u16::MAX).then_some(Self::SkippedStory(story))
                }
                _ => None,
            });
        }
        if opcode == 498 {
            let Some((&count, data)) = body.split_first() else {
                return Ok(None);
            };
            if count > 32 || data.len() != usize::from(count) * 4 {
                return Ok(None);
            }
            let mut quests = Vec::with_capacity(usize::from(count));
            for bytes in data.chunks_exact(4) {
                let quest = u32::from_le_bytes(bytes.try_into().expect("four-byte quest"));
                if matches!(quest, 0 | u32::MAX) || quests.contains(&quest) {
                    return Ok(None);
                }
                quests.push(quest);
            }
            return Ok(Some(Self::TrackedQuests(quests)));
        }
        if opcode == 1438 {
            return Ok(<[u8; 4]>::try_from(body)
                .ok()
                .map(u32::from_le_bytes)
                .map(Self::StoryLevel));
        }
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
            197 if valid_main_values(block) => Some(Self::Main(block.to_vec())),
            368 if body[0] <= 1 && block.len() == 300 => {
                let Some(page) = normalized_phrase_page(block) else {
                    return Ok(None);
                };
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
        matches!(
            self,
            Self::Values(_)
                | Self::Bindings(_)
                | Self::SkippedStory(_)
                | Self::TrackedQuests(_)
                | Self::StoryLevel(_)
        )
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
        SettingsEdit::Values(_)
        | SettingsEdit::Bindings(_)
        | SettingsEdit::SkippedStory(_)
        | SettingsEdit::TrackedQuests(_)
        | SettingsEdit::StoryLevel(_) => {
            let roles = profile.entry("Characters").or_insert(Value::Null);
            if roles.is_null() {
                *roles = json!({});
            }
            let slots = roles.as_object_mut().ok_or(StoreError::InvalidRecord)?;
            let key = role.ok_or(StoreError::InvalidRecord)?.to_string();
            let saved = slots
                .entry(key)
                .or_insert_with(|| json!({"Values":null,"Bindings":null,"StoryLevel":0,"SkippedStories":[],"TrackedQuests":[]}));
            let saved = saved.as_object_mut().ok_or(StoreError::InvalidRecord)?;
            match edit {
                SettingsEdit::Values(bytes) => set_bytes(saved, "Values", bytes)?,
                SettingsEdit::Bindings(bytes) => set_bytes(saved, "Bindings", bytes)?,
                SettingsEdit::SkippedStory(story) => {
                    let previous = saved
                        .get("SkippedStories")
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    let previous = previous.as_array().ok_or(StoreError::InvalidRecord)?;
                    let mut stories = previous
                        .iter()
                        .map(|value| {
                            value
                                .as_u64()
                                .and_then(|value| u16::try_from(value).ok())
                                .ok_or(StoreError::InvalidRecord)
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if stories.len() >= 4096 || stories.contains(story) {
                        false
                    } else {
                        stories.push(*story);
                        saved.insert("SkippedStories".to_owned(), json!(stories));
                        true
                    }
                }
                SettingsEdit::TrackedQuests(quests) => {
                    let previous = saved
                        .get("TrackedQuests")
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    let previous = previous.as_array().ok_or(StoreError::InvalidRecord)?;
                    let previous = previous
                        .iter()
                        .map(|value| {
                            value
                                .as_u64()
                                .and_then(|value| u32::try_from(value).ok())
                                .ok_or(StoreError::InvalidRecord)
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if previous == *quests {
                        false
                    } else {
                        saved.insert("TrackedQuests".to_owned(), json!(quests));
                        true
                    }
                }
                SettingsEdit::StoryLevel(level) => {
                    let previous = saved
                        .get("StoryLevel")
                        .map_or(Some(0), Value::as_u64)
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or(StoreError::InvalidRecord)?;
                    if *level <= previous || *level > 100 {
                        false
                    } else {
                        saved.insert("StoryLevel".to_owned(), json!(level));
                        true
                    }
                }
                _ => unreachable!("character edit"),
            }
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
    fn shared_source_preference_math_keeps_sentinel_and_nul_boundaries() {
        let mut main = vec![0; 394];
        for (texture, effects, valid) in [
            (2u16, 3u16, true),
            (0x7fff, 0x7fff, true),
            (3, 3, false),
            (2, 4, false),
            (u16::MAX, 0, false),
        ] {
            main[82..84].copy_from_slice(&texture.to_le_bytes());
            main[6..8].copy_from_slice(&effects.to_le_bytes());
            assert_eq!(valid_main_values(&main), valid);
        }
        assert!(!valid_main_values(&main[..393]));
        let mut page = vec![7; 300];
        for (slot, first_nul) in page.chunks_exact_mut(60).zip([0, 1, 29, 58, 59]) {
            slot[first_nul] = 0;
        }
        let normalized = normalized_phrase_page(&page).unwrap();
        for (slot, first_nul) in normalized.chunks_exact(60).zip([0, 1, 29, 58, 59]) {
            assert!(slot[..first_nul].iter().all(|&b| b == 7));
            assert!(slot[first_nul..].iter().all(|&b| b == 0));
        }
        assert_eq!(normalized_phrase_page(&normalized), Some(normalized));
        page[299] = 7;
        assert!(normalized_phrase_page(&page).is_none());
        assert!(normalized_phrase_page(&page[..299]).is_none());
    }

    #[test]
    fn account_options_existing_reader_keeps_source_render_and_fallback() {
        let mut main = vec![7u8; 394];
        main[82..84].copy_from_slice(&2u16.to_le_bytes());
        main[6..8].copy_from_slice(&0x7fffu16.to_le_bytes());
        let mut phrase = vec![9u8; 300];
        for (index, slot) in phrase.chunks_exact_mut(60).enumerate() {
            slot[..3].copy_from_slice(&[b'a' + u8::try_from(index).unwrap(), b'!', 0]);
        }
        let saved = json!({
            "Main": STANDARD.encode(&main),
            "FirstPage": STANDARD.encode(&phrase),
            "SecondPage": STANDARD.encode(vec![0u8; 300]),
            "Flags": 0x10003u32
        });
        // Exact source output, independent of the two shared helpers.
        let mut expected = vec![0u8; 1010];
        expected[..4].copy_from_slice(&394u32.to_le_bytes());
        expected[4..398].copy_from_slice(&main);
        expected[398..402].copy_from_slice(&300u32.to_le_bytes());
        for (index, slot) in expected[402..702].chunks_exact_mut(60).enumerate() {
            slot[..2].copy_from_slice(&[b'a' + u8::try_from(index).unwrap(), b'!']);
        }
        expected[702..706].copy_from_slice(&300u32.to_le_bytes());
        expected[1006..].copy_from_slice(&0x10003u32.to_le_bytes());
        assert_eq!(
            crate::game::account_options(Some(&saved)).unwrap(),
            expected
        );

        let mut no_nul = phrase.clone();
        no_nul[2] = 9;
        let invalid = json!({
            "Main": STANDARD.encode(&main[..393]),
            "FirstPage": STANDARD.encode(&phrase[..299]),
            "SecondPage": STANDARD.encode(no_nul),
            "Flags": 0x10003u32
        });
        expected[4..398].copy_from_slice(&[255, 127].repeat(197));
        expected[402..702].fill(0);
        assert_eq!(
            crate::game::account_options(Some(&invalid)).unwrap(),
            expected
        );
        expected[1006..].fill(0);
        assert_eq!(crate::game::account_options(None).unwrap(), expected);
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
mod c1_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn story_and_tracking_are_character_local_and_idempotent() {
        let initial =
            json!({"NativeOptions":{"owner":{"Characters":{"8":{"StoryLevel":90}}}},"Other":9});
        let skip = SettingsEdit::parse(1417, &[0, 0]).unwrap().unwrap();
        assert!(with_edit(&initial, "owner", None, &skip).unwrap().is_none());
        let next = with_edit(&initial, "owner", Some(7), &skip)
            .unwrap()
            .unwrap();
        assert_eq!(
            next["NativeOptions"]["owner"]["Characters"]["7"]["SkippedStories"],
            json!([0])
        );
        assert_eq!(
            next["NativeOptions"]["owner"]["Characters"]["8"],
            initial["NativeOptions"]["owner"]["Characters"]["8"]
        );
        assert_eq!(next["Other"], 9);
        assert!(with_edit(&next, "owner", Some(7), &skip).unwrap().is_none());
        let edit = SettingsEdit::parse(498, &[2, 2, 0, 0, 0, 1, 0, 0, 0])
            .unwrap()
            .unwrap();
        let next = with_edit(&next, "owner", Some(7), &edit).unwrap().unwrap();
        assert_eq!(
            next["NativeOptions"]["owner"]["Characters"]["7"]["TrackedQuests"],
            json!([2, 1])
        );
        assert!(with_edit(&next, "owner", Some(7), &edit).unwrap().is_none());
        let empty = SettingsEdit::parse(498, &[0]).unwrap().unwrap();
        let next = with_edit(&next, "owner", Some(7), &empty).unwrap().unwrap();
        assert!(
            with_edit(&next, "owner", Some(7), &empty)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn invalid_story_and_tracking_inputs_are_silent() {
        for (opcode, body) in [
            (1417, vec![]),
            (1417, vec![1]),
            (1417, vec![255, 255]),
            (1417, vec![1, 0, 0]),
            (498, vec![]),
            (498, vec![0, 0]),
            (498, vec![33]),
            (498, vec![1, 0, 0, 0, 0]),
            (498, vec![1, 255, 255, 255, 255]),
            (498, vec![2, 1, 0, 0, 0, 1, 0, 0, 0]),
        ] {
            assert!(SettingsEdit::parse(opcode, &body).unwrap().is_none());
        }
        let initial = json!({"NativeOptions":{"owner":{"Characters":{"7":{"StoryLevel":50,"SkippedStories":(0..4096).collect::<Vec<u16>>()}}}}});
        let skip = SettingsEdit::parse(1417, &5000u16.to_le_bytes())
            .unwrap()
            .unwrap();
        assert!(
            with_edit(&initial, "owner", Some(7), &skip)
                .unwrap()
                .is_none()
        );
        for level in [0u32, 50, 101, u32::MAX] {
            let edit = SettingsEdit::parse(1438, &level.to_le_bytes())
                .unwrap()
                .unwrap();
            assert!(
                with_edit(&initial, "owner", Some(7), &edit)
                    .unwrap()
                    .is_none()
            );
        }
        let edit = SettingsEdit::parse(1438, &100u32.to_le_bytes())
            .unwrap()
            .unwrap();
        let next = with_edit(&initial, "owner", Some(7), &edit)
            .unwrap()
            .unwrap();
        assert_eq!(
            next["NativeOptions"]["owner"]["Characters"]["7"]["StoryLevel"],
            100
        );
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::{Value, json};

    fn source() -> Value {
        let file = std::env::var("CSHARP_SETTINGS_JSON").unwrap();
        let source: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
        );
        source
    }

    #[test]
    #[ignore = "requires actual pinned C# settings planner output from Actions"]
    fn native_settings_source_parity() {
        let source = source();
        let rows = source["Cases"].as_array().unwrap();
        assert_eq!(rows.len(), 28);
        compare_cases(rows);
        println!(
            "NATIVE_SETTINGS_SOURCE_PASS cases={} account-and-character-displays=true",
            rows.len()
        );
    }

    #[test]
    #[ignore = "requires actual c1 C# settings planner output from Actions"]
    fn native_settings_c1_source_parity() {
        let source = source();
        let rows = source["ExtendedCases"].as_array().unwrap();
        assert_eq!(rows.len(), 32);
        compare_cases(rows);
        let limits = source["LimitCases"].as_array().unwrap();
        assert_eq!(limits.len(), 2);
        compare_cases(limits);
        println!("NATIVE_SETTINGS_C1_SOURCE_PASS cases=32 limits=2");
    }

    #[test]
    #[ignore = "requires actual C# DispatchCore and isolated MySQL output from Actions"]
    fn native_settings_dispatch_source_parity() {
        let file = std::env::var("CSHARP_SETTINGS_DISPATCH_JSON").unwrap();
        let source: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
        );
        let rows = source["Cases"].as_array().unwrap();
        assert_eq!(rows.len(), 16);
        let mut writes = 0;
        for case in rows {
            let opcode = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
            let selected = case["Selected"]
                .as_u64()
                .map(|id| u16::try_from(id).unwrap());
            let before = &case["Before"]["Globals"];
            let after = &case["After"]["Globals"];
            let mut body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let allowed = selected.is_some()
                && (opcode != 1438 || !case["HideStory"].as_bool().unwrap() && body.len() <= 32);
            if opcode == 1438 {
                body = u32::try_from(case["Level"].as_u64().unwrap())
                    .unwrap()
                    .to_le_bytes()
                    .to_vec();
            }
            let planned = allowed
                .then(|| {
                    SettingsEdit::parse(opcode, &body)
                        .unwrap()
                        .and_then(|edit| {
                            with_edit(before, "settings_dispatch", selected, &edit).unwrap()
                        })
                })
                .flatten();
            let fault = case["SaveFault"].as_bool().unwrap();
            let changed = planned.is_some() && !fault;
            assert_eq!(
                after,
                planned.as_ref().filter(|_| !fault).unwrap_or(before),
                "{}",
                case["Name"]
            );
            assert_eq!(
                case["After"]["Revision"].as_i64().unwrap()
                    - case["Before"]["Revision"].as_i64().unwrap(),
                i64::from(changed),
                "{}",
                case["Name"]
            );
            assert_eq!(case["Before"]["Characters"], case["After"]["Characters"]);
            writes += usize::from(changed);
            let frames = case["Frames"].as_array().unwrap();
            if fault && opcode != 1438 {
                assert_eq!(frames.len(), 2, "{}", case["Name"]);
                assert!(case["Error"].is_null());
                for frame in frames {
                    let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                    assert_eq!(&frame[..3], &[0, 232, 1]);
                }
            } else {
                assert!(frames.is_empty(), "{}", case["Name"]);
                assert_eq!(!case["Error"].is_null(), fault, "{}", case["Name"]);
            }
        }
        assert_eq!(writes, 5);
        println!(
            "NATIVE_SETTINGS_DISPATCH_SOURCE_PASS cases=16 writes=5 hidden=true visible=true failure=true"
        );
    }

    fn compare_cases(rows: &[Value]) {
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
    }
}
