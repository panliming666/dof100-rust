//! Local named chat for server-owned, currently bound players. It does not
//! resolve or deliver messages outside this native server.
use crate::{store::StoreError, town_entry::EntryPacket};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::Value;

pub const ORDINARY_NOTICE: u16 = 12;
pub const NAMED_NOTICE: u16 = 65;
pub const ROLE_WHISPER: u8 = 1;
pub const ONE_TO_ONE: u8 = 38;
pub const ADVENTURE_WHISPER: u8 = 68;
const UNAVAILABLE: u8 = 21;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamedChat {
    pub mode: u8,
    pub text: String,
    pub target: String,
    pub group: u8,
}

fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)
}
pub fn is_named(body: &[u8]) -> bool {
    matches!(body.first(), Some(1 | 38 | 42 | 43 | 68 | 70))
}
fn read_text(
    codec: VerifiedNativeNameProfile,
    body: &[u8],
    at: &mut usize,
    limit: usize,
) -> Option<String> {
    let length = u32::from_le_bytes(body.get(*at..at.checked_add(4)?)?.try_into().ok()?);
    *at = at.checked_add(4)?;
    let length = usize::try_from(length).ok()?;
    if length > limit {
        return None;
    }
    let end = at.checked_add(length)?;
    let text = codec
        .decode_optional_text(body.get(*at..end)?, limit)
        .ok()?;
    *at = end;
    Some(text)
}
pub fn request(body: &[u8]) -> Result<Option<NamedChat>, StoreError> {
    if body.len() < 11 || !is_named(body) {
        return Ok(None);
    }
    let codec = codec()?;
    let mut at = 7;
    let Some(text) = read_text(codec, body, &mut at, 255) else {
        return Ok(None);
    };
    let Some(target) = read_text(codec, body, &mut at, 30) else {
        return Ok(None);
    };
    let Some(group) = body.get(at).copied() else {
        return Ok(None);
    };
    if text.trim().is_empty()
        || target.trim().is_empty()
        || body.len() - at > 16
        || body[at + 1..].iter().any(|&byte| byte != 0)
    {
        return Ok(None);
    }
    let mode = match body[0] {
        42 => ONE_TO_ONE,
        70 => ADVENTURE_WHISPER,
        mode => mode,
    };
    Ok(Some(NamedChat {
        mode,
        text,
        target,
        group,
    }))
}
fn text(out: &mut Vec<u8>, value: &str, limit: usize) -> Result<bool, StoreError> {
    if value.chars().any(char::is_control) {
        return Ok(false);
    }
    let Ok(bytes) = codec()?.encode_text(value) else {
        return Ok(false);
    };
    if bytes.len() > limit {
        return Ok(false);
    }
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(true)
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
fn private(
    mode: u8,
    status: u8,
    group: u8,
    origin: &str,
    message: &str,
    adventure: &str,
    peer: Option<&str>,
) -> Result<Option<EntryPacket>, StoreError> {
    let mut out = vec![mode, status];
    if !text(&mut out, origin, 30)? {
        return Ok(None);
    }
    out.push(group);
    if !text(&mut out, message, 255)?
        || !text(&mut out, adventure, 16)?
        || mode == ONE_TO_ONE && !text(&mut out, peer.unwrap_or(origin), 30)?
    {
        return Ok(None);
    }
    Ok(Some(packet(NAMED_NOTICE, out)))
}
fn ordinary(
    actor: u16,
    group: u8,
    origin: &str,
    message: &str,
) -> Result<Option<EntryPacket>, StoreError> {
    let mut out = vec![3];
    out.extend(actor.to_le_bytes());
    out.push(group);
    if !text(&mut out, message, 255)? || !text(&mut out, origin, 30)? {
        return Ok(None);
    }
    Ok(Some(packet(ORDINARY_NOTICE, out)))
}
pub fn adventure_group<'a>(globals: &'a Value, account: &str) -> Result<&'a str, StoreError> {
    match globals.get("AdventureGroups") {
        Some(groups) => match groups
            .as_object()
            .ok_or(StoreError::InvalidRecord)?
            .get(account)
        {
            Some(v) if !v.is_null() => v.as_str().ok_or(StoreError::InvalidRecord),
            _ => Ok(""),
        },
        None => Ok(""),
    }
}
// Mirror the source's byte-length clipping without ever sending a malformed
// native string. A UTF-16 truncation which leaves an invalid low boundary
// cannot pass its strict message writer.
fn clipped(value: &str, limit: usize) -> Result<Option<String>, StoreError> {
    let codec = codec()?;
    let mut units: Vec<u16> = value.encode_utf16().collect();
    loop {
        match String::from_utf16(&units) {
            Ok(value) => {
                if codec
                    .encode_text(&value)
                    .map_err(|_| StoreError::InvalidRecord)?
                    .len()
                    <= limit
                {
                    return Ok(Some(value));
                }
            }
            Err(_) => {
                let replacement = String::from_utf16_lossy(&units);
                if codec
                    .encode_text(&replacement)
                    .map_err(|_| StoreError::InvalidRecord)?
                    .len()
                    <= limit
                {
                    return Ok(None);
                }
            }
        }
        units.pop();
    }
}
pub fn recipient_packet(
    request: &NamedChat,
    group: u8,
    origin: &str,
    adventure: &str,
) -> Result<Option<EntryPacket>, StoreError> {
    let Some(adventure) = clipped(adventure, 16)? else {
        return Ok(None);
    };
    private(
        request.mode,
        0,
        group,
        origin,
        &request.text,
        &adventure,
        None,
    )
}
pub fn sender_echo(
    request: &NamedChat,
    actor: u16,
    group: u8,
    origin: &str,
    adventure: &str,
    recipient_name: &str,
) -> Result<Option<EntryPacket>, StoreError> {
    if matches!(request.mode, ROLE_WHISPER | 43) {
        let Some(message) = clipped(
            &format!("悄悄话给 {}：{}", request.target, request.text),
            255,
        )?
        else {
            return Ok(None);
        };
        ordinary(actor, group, origin, &message)
    } else {
        let Some(adventure) = clipped(adventure, 16)? else {
            return Ok(None);
        };
        private(
            request.mode,
            0,
            group,
            origin,
            &request.text,
            &adventure,
            Some(recipient_name),
        )
    }
}
pub fn unavailable(request: &NamedChat, group: u8) -> Result<Option<EntryPacket>, StoreError> {
    let mode = if request.mode == 43 {
        ROLE_WHISPER
    } else {
        request.mode
    };
    private(mode, UNAVAILABLE, group, &request.target, "", "", None)
}
/// The sender's delay is measured only by the host's own monotonic clock.
pub fn rate_allowed(last: &mut Option<i64>, now: i64) -> bool {
    if now < 0 || last.is_some_and(|old| now.saturating_sub(old) < 250) {
        return false;
    }
    *last = Some(now);
    true
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublicChat {
    pub mode: u8,
    pub text: String,
    pub reserved_command: bool,
    pub guild_message: Option<String>,
}
pub(crate) fn is_public(body: &[u8]) -> bool {
    matches!(body.first(), Some(0 | 2 | 3 | 6))
}
pub(crate) fn public_request(body: &[u8]) -> Result<Option<PublicChat>, StoreError> {
    if body.len() < 11 || !is_public(body) {
        return Ok(None);
    }
    let mut at = 7;
    let Some(message) = read_text(codec()?, body, &mut at, 255) else {
        return Ok(None);
    };
    if message.trim().is_empty() || body.len() - at > 16 || body[at..].iter().any(|&b| b != 0) {
        return Ok(None);
    }
    let command = message
        .trim()
        .split(' ')
        .find(|word| !word.is_empty())
        .unwrap_or_default();
    // Unimplemented source-local commands must never be sent to nearby players.
    // Existing supported guild commands are handled before this ordinary route.
    let reserved_command = if body[0] == 0 {
        matches!(command, "循环商店" | "兑换" | "回收")
    } else {
        matches!(body[0], 2 | 3)
            && (matches!(command, "公会成员" | "公会信息")
                || (at == body.len()
                    && at - 11 <= 154
                    && matches!(
                        command,
                        "公会帮助"
                            | "创建公会"
                            | "取消建会"
                            | "确认建会"
                            | "解散公会"
                            | "退出公会"
                            | "确认解散"
                            | "确认退会"
                            | "公会商店"
                            | "公会加入"
                            | "公会公告"
                            | "公会留言"
                            | "公会发言"
                            | "公会转让"
                            | "公会移除"
                            | "公会捐款"
                            | "公会晋阶"
                            | "公会协作"
                            | "公会领奖"
                    )))
    };
    let guild_message =
        if matches!(body[0], 2 | 3) && at == body.len() && at - 11 <= 154 && command == "公会发言"
        {
            Some(
                message
                    .trim()
                    .split_once(' ')
                    .map(|(_, value)| value)
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            )
        } else {
            None
        };
    Ok(Some(PublicChat {
        mode: body[0],
        text: message,
        reserved_command,
        guild_message,
    }))
}
pub(crate) fn public_packet(
    request: &PublicChat,
    actor: u16,
    group: u8,
    origin: &str,
) -> Result<Option<EntryPacket>, StoreError> {
    if !matches!(request.mode, 0 | 2 | 3 | 6) {
        return Ok(None);
    }
    let mut out = vec![request.mode];
    out.extend(actor.to_le_bytes());
    out.push(group);
    if !text(&mut out, &request.text, 255)? || !text(&mut out, origin, 30)? {
        return Ok(None);
    }
    Ok(Some(packet(ORDINARY_NOTICE, out)))
}
