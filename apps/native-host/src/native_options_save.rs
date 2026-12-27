//! Ordinary native settings writes, matching the original typed account and
//! per-role options. Do not merge role key maps into the account profile.
use crate::store::StoreError;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "PascalCase")]
struct Character {
    #[serde(default)]
    values: Option<String>,
    #[serde(default)]
    bindings: Option<String>,
    #[serde(default)]
    story_level: u32,
    #[serde(flatten)]
    opaque: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "PascalCase")]
struct Account {
    #[serde(default)]
    main: Option<String>,
    #[serde(default)]
    first_page: Option<String>,
    #[serde(default)]
    second_page: Option<String>,
    #[serde(default)]
    flags: u32,
    #[serde(default)]
    characters: Option<BTreeMap<u16, Character>>,
    #[serde(flatten)]
    opaque: BTreeMap<String, Value>,
}
fn decoded(saved: Option<&String>) -> Result<Option<Vec<u8>>, StoreError> {
    saved
        .map(|s| STANDARD.decode(s).map_err(|_| StoreError::InvalidRecord))
        .transpose()
}
fn counted(body: &[u8], offset: usize) -> Option<&[u8]> {
    let count = i32::from_le_bytes(body.get(offset..offset + 4)?.try_into().ok()?);
    let block = body.get(offset + 4..)?;
    (usize::try_from(count).ok() == Some(block.len())).then_some(block)
}
fn valid_main(data: &[u8]) -> bool {
    data.len() == 394
        && matches!(
            u16::from_le_bytes(data[82..84].try_into().unwrap()),
            0..=2 | 0x7fff
        )
        && matches!(
            u16::from_le_bytes(data[6..8].try_into().unwrap()),
            0..=3 | 0x7fff
        )
}
fn phrase_page(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() != 300 {
        return None;
    }
    let mut canonical = vec![0; 300];
    for (i, slot) in bytes.chunks_exact(60).enumerate() {
        let end = slot.iter().position(|&byte| byte == 0)?;
        canonical[i * 60..i * 60 + end].copy_from_slice(&slot[..end]);
    }
    Some(canonical)
}
fn decimal_key(mut key: &[u8]) -> bool {
    let space = |b: u8| matches!(b, 32 | 13 | 11 | 12);
    while key.first().is_some_and(|&b| space(b)) {
        key = &key[1..];
    }
    while key.last().is_some_and(|&b| space(b)) {
        key = &key[..key.len() - 1];
    }
    if key.first().is_some_and(|&b| matches!(b, b'+' | b'-')) {
        key = &key[1..];
    }
    !key.is_empty() && key.iter().all(u8::is_ascii_digit)
}
fn complete_binding_text(mut text: &[u8]) -> bool {
    if text.is_empty() || text.len() >= 1400 || text.contains(&0) {
        return false;
    }
    while !text.is_empty() {
        let Some(end) = text.iter().position(|&b| b == b'\n') else {
            return false;
        };
        let line = &text[..end];
        let Some(tab) = line.iter().position(|&b| b == b'\t') else {
            return false;
        };
        if tab == 0
            || tab == line.len() - 1
            || line[tab + 1..].contains(&b'\t')
            || !decimal_key(&line[tab + 1..])
        {
            return false;
        }
        text = &text[end + 1..];
    }
    true
}
pub(crate) fn complete_binding_input(body: &[u8]) -> bool {
    counted(body, 0).is_some_and(complete_binding_text)
}
/// Only produce the canonical source account object after a valid changed
/// command. Invalid/repeated input does not invent an account/profile.
pub(crate) fn plan(
    saved: Option<&Value>,
    selected: Option<u16>,
    op: u16,
    body: &[u8],
) -> Result<Option<Value>, StoreError> {
    let mut account: Account = match saved.filter(|value| !value.is_null()) {
        Some(value) => {
            serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord)?
        }
        None => Account::default(),
    };
    // A typed original account reader would parse all stored byte arrays. Keep
    // malformed storage guarded, while retaining old valid but unsupported bytes.
    for field in [&account.main, &account.first_page, &account.second_page] {
        let _ = decoded(field.as_ref())?;
    }
    if let Some(characters) = account.characters.as_ref() {
        for character in characters.values() {
            let _ = decoded(character.values.as_ref())?;
            let _ = decoded(character.bindings.as_ref())?;
        }
    }
    if op == 1932 {
        if body.len() != 2 || body[0] > 1 || body[1] > 1 {
            return Ok(None);
        }
        let bit = 1u32 << body[0];
        let flags = (account.flags & !bit) | (bit << 16) | if body[1] == 1 { bit } else { 0 };
        if flags == account.flags {
            return Ok(None);
        }
        account.flags = flags;
    } else {
        let Some(block) = counted(body, usize::from(op == 368)) else {
            return Ok(None);
        };
        match op {
            197 => {
                if !valid_main(block) || decoded(account.main.as_ref())?.as_deref() == Some(block) {
                    return Ok(None);
                }
                account.main = Some(STANDARD.encode(block));
            }
            368 => {
                if body[0] > 1 {
                    return Ok(None);
                }
                let Some(page) = phrase_page(block) else {
                    return Ok(None);
                };
                let slot = if body[0] == 0 {
                    &mut account.first_page
                } else {
                    &mut account.second_page
                };
                if decoded(slot.as_ref())?.as_deref() == Some(page.as_slice()) {
                    return Ok(None);
                }
                *slot = Some(STANDARD.encode(page));
            }
            439 | 198 => {
                let Some(id) = selected else {
                    return Ok(None);
                };
                let mut character = account
                    .characters
                    .as_ref()
                    .and_then(|c| c.get(&id))
                    .cloned()
                    .unwrap_or_default();
                if op == 439 {
                    if block.len() != 512
                        || decoded(character.values.as_ref())?.as_deref() == Some(block)
                    {
                        return Ok(None);
                    }
                    character.values = Some(STANDARD.encode(block));
                } else {
                    if !complete_binding_text(block)
                        || decoded(character.bindings.as_ref())?.as_deref() == Some(block)
                    {
                        return Ok(None);
                    }
                    character.bindings = Some(STANDARD.encode(block));
                }
                account
                    .characters
                    .get_or_insert_with(BTreeMap::new)
                    .insert(id, character);
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(
        serde_json::to_value(account).map_err(|_| StoreError::InvalidRecord)?,
    ))
}
