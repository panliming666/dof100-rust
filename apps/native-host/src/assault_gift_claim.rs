//! Exact fd72 first ordinary own-account assault gift path (event 320).
//! The live dispatcher must supply its actual current ready Town38/1 owner,
//! physical account/roster and validated exclusive operator profile.
//! This detached planner never publishes, creates a role, credits a bag,
//! grants a potion, claims an attachment or changes generic event admission.
use crate::{
    mailbox,
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use serde_json::{Value, json};

const EVENT: u32 = 320;
const GIFT: u32 = 490024725;
const SENDER: &str = "AT-SO步行者";
const TITLE: &str = "合金战士初上阵";
const MAIL_BODY: &str = "合金战士初上阵活动奖励已送达， 请注意查收。";
const EXPIRE: i64 = 30 * 86_400;
const CLAIMED: &str =
    "本账号今天已领过 AT-SO步行者的礼物，请查看领取角色的邮箱。每天早上 6 点刷新。";
const SENT: &str = "合金战士初上阵 · AT-SO步行者的礼物 ×1 已寄到当前角色的游戏邮箱。";
const INVALID: &str = "请重新与 AT-SO步行者对话。";
const FAILED: &str = "礼物未寄出，未记录领取。请稍后再试。";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn ordinary(row: &CharacterRecord, owner: &str, slot: u16) -> Result<bool, StoreError> {
    Ok(row.id != 0
        && row.account_id == owner
        && row.slot == slot
        && row.level == 1
        && row.job == 2
        && row.state()?.get("grow_type").and_then(Value::as_u64) == Some(1))
}

/// The tested actual original scope has precisely these two ordinary roles
/// on the genuine current account; no broad account eligibility expansion.
pub(crate) struct AssaultGiftScope<'a> {
    snapshot: &'a NativeAccountSnapshot,
    row: &'a CharacterRecord,
    day: i32,
    now: i64,
}
impl<'a> AssaultGiftScope<'a> {
    pub(crate) fn checked(
        snapshot: &'a NativeAccountSnapshot,
        row: &'a CharacterRecord,
        all_roles: &[CharacterRecord],
        now: i64,
        actual_ready_owner_at_seria: bool,
        validated_isolated_320: bool,
    ) -> Result<Option<Self>, StoreError> {
        if !actual_ready_owner_at_seria
            || !validated_isolated_320
            || snapshot.revision < 0
            || snapshot.account.id.is_empty()
            || snapshot.account.id != row.account_id
            || snapshot.characters.len() != 2
            || all_roles != snapshot.characters.as_slice()
            || snapshot.characters[0].id == snapshot.characters[1].id
            || !ordinary(&snapshot.characters[0], &row.account_id, 0)?
            || !ordinary(&snapshot.characters[1], &row.account_id, 1)?
            || !(1..=253_402_300_799).contains(&now)
        {
            return Ok(None);
        }
        let physical = snapshot
            .characters
            .iter()
            .find(|p| p.id == row.id && p.account_id == row.account_id);
        let Some(physical) = physical else {
            return Ok(None);
        };
        if physical != row
            && crate::selection_switch::source_selected_runtime(snapshot, physical)? != *row
        {
            return Ok(None);
        }
        let day = crate::journey::service_day(now)?;
        if day <= 0 {
            return Ok(None);
        }
        Ok(Some(Self {
            snapshot,
            row,
            day,
            now,
        }))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Native,
    Legacy,
    InvalidNative,
    InvalidLegacy,
}
impl Request {
    fn parse(opcode: u16, body: &[u8]) -> Option<Self> {
        match opcode {
            1405 if body.is_empty() => Some(Self::Native),
            1405 => Some(Self::InvalidNative),
            680 if body.get(..4) == Some(&EVENT.to_le_bytes()) => {
                if body.len() == 8 && body[4..] == [0; 4] {
                    Some(Self::Legacy)
                } else {
                    Some(Self::InvalidLegacy)
                }
            }
            _ => None,
        }
    }
    fn valid(self) -> bool {
        matches!(self, Self::Native | Self::Legacy)
    }
    fn opcode(self) -> u16 {
        if matches!(self, Self::Native | Self::InvalidNative) {
            1405
        } else {
            680
        }
    }
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn reply(
    request: Request,
    status: u8,
    message: &str,
    unread: Option<u16>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let success = unread.is_some();
    let ack = if request.opcode() == 1405 {
        if success { vec![1] } else { vec![0, 20, 0] }
    } else {
        if success {
            return Err(invalid());
        }
        let mut ack = vec![0, 19, 0];
        ack.extend(EVENT.to_le_bytes());
        ack
    };
    // Source ClaimAssaultGiftAsync: ACK, current own N1340, optional
    // actual recipient's N99, then original feedback detail + short.
    let mut result = vec![
        packet(1, request.opcode(), ack),
        packet(0, 1340, vec![status]),
    ];
    if let Some(unread) = unread {
        result.push(packet(0, 99, unread.to_le_bytes().to_vec()));
    }
    result.push(packet(0, 488, activity_body(message, false)?));
    result.push(packet(0, 488, activity_body(message, true)?));
    Ok(result)
}

fn gift_mail(id: u64, row: &CharacterRecord, now: i64) -> Result<Value, StoreError> {
    let expires = now.checked_add(EXPIRE).ok_or_else(invalid)?;
    Ok(json!({
        "Id":id,"ToCharId":row.id,"ToAccount":row.account_id,
        "Sender":SENDER,"Title":TITLE,"Body":MAIL_BODY,"Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":GIFT,"Count":1,"Claimed":false}],
        "CreatedAt":now,"ExpiresAt":expires,"Read":false,"Claimed":false,
        "GoldClaimed":false,"Saved":false
    }))
}

enum Image {
    Fresh(Value),
    Claimed,
}
/// The only admitted stored positive image is this exact first own-account
/// daily mail and receipt. Old days, unknown/claimed attachments, mixed
/// mailboxes, malformed/future receipts and unrelated state stay out of
/// this deliberately narrow scope; they cannot become a fresh daily grant.
fn checked_image(
    scope: &AssaultGiftScope<'_>,
    expected: &JourneyDocument,
) -> Result<Option<Image>, StoreError> {
    if expected.revision < 0 || (expected.revision == 0) != expected.document.is_none() {
        return Ok(None);
    }
    let default = mailbox::default_document();
    let Some(saved) = expected.document.as_ref() else {
        return Ok(Some(Image::Fresh(default)));
    };
    if *saved == default {
        return Ok(Some(Image::Fresh(default)));
    }
    let Some(days) = saved.get("AssaultGiftDays").and_then(Value::as_object) else {
        return Ok(None);
    };
    if days.len() != 1
        || days.get(&scope.row.account_id).and_then(Value::as_i64) != Some(i64::from(scope.day))
    {
        return Ok(None);
    }
    let Some(mails) = saved.get("Mails").and_then(Value::as_array) else {
        return Ok(None);
    };
    let [mail] = mails.as_slice() else {
        return Ok(None);
    };
    let Some(created) = mail.get("CreatedAt").and_then(Value::as_i64) else {
        return Ok(None);
    };
    if created <= 0 || created > scope.now || crate::journey::service_day(created)? != scope.day {
        return Ok(None);
    }
    let mut exact = default;
    exact["AssaultGiftDays"][&scope.row.account_id] = json!(scope.day);
    exact["NextId"] = json!(2);
    exact["Mails"] = json!([gift_mail(1, &scope.snapshot.characters[0], created)?]);
    if *saved != exact {
        return Ok(None);
    }
    Ok(Some(Image::Claimed))
}

/// Opaque plan minted solely by legal own role zero and the exact original
/// empty account/day/mailbox. No arbitrary amount, item, owner or JSON
/// setter is exposed by this type.
pub(crate) struct AssaultGiftWrite {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    next: Value,
}
pub(crate) struct AssaultGiftParts {
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) expected: JourneyDocument,
    pub(crate) next: Value,
}
impl AssaultGiftWrite {
    pub(crate) fn into_parts(self) -> AssaultGiftParts {
        AssaultGiftParts {
            snapshot: self.snapshot,
            expected: self.expected,
            next: self.next,
        }
    }
}
pub(crate) struct AssaultGiftPlan {
    pub(crate) write: Option<AssaultGiftWrite>,
    /// Never publish positive packets unless the opaque write committed
    /// and the same actual owner/config is still current.
    pub(crate) packets: Vec<EntryPacket>,
}
pub(crate) fn plan(
    scope: &AssaultGiftScope<'_>,
    expected: &JourneyDocument,
    opcode: u16,
    body: &[u8],
) -> Result<Option<AssaultGiftPlan>, StoreError> {
    let Some(request) = Request::parse(opcode, body) else {
        return Ok(None);
    };
    let Some(image) = checked_image(scope, expected)? else {
        return Ok(None);
    };
    let claimed = matches!(image, Image::Claimed);
    if !request.valid() || claimed {
        return Ok(Some(AssaultGiftPlan {
            write: None,
            packets: reply(
                request,
                u8::from(claimed),
                if request.valid() { CLAIMED } else { INVALID },
                None,
            )?,
        }));
    }
    // Source #602 actually proves the native first role request only.
    // Legacy first claim, other role first claim and other role profiles
    // are independent unverified positive paths, intentionally held.
    if request != Request::Native || scope.row.id != scope.snapshot.characters[0].id {
        return Ok(None);
    }
    let Image::Fresh(mut doc) = image else {
        return Ok(None);
    };
    doc["AssaultGiftDays"][&scope.row.account_id] = json!(scope.day);
    doc["NextId"] = json!(2);
    doc["Mails"] = json!([gift_mail(1, scope.row, scope.now)?]);
    let unread = mailbox::unread(&doc, scope.row, scope.now)?;
    if unread != 1 {
        return Err(invalid());
    }
    Ok(Some(AssaultGiftPlan {
        write: Some(AssaultGiftWrite {
            snapshot: scope.snapshot.clone(),
            expected: expected.clone(),
            next: doc,
        }),
        packets: reply(request, 1, SENT, Some(unread))?,
    }))
}

/// A definite SQL failure may use the original active failure response
/// only after the live wrapper re-reads this exact pre-write durable image
/// and confirms the same current physical owner/config. Uncertain commit or
/// changed owner must not be represented as a normal rollback.
pub(crate) fn rollback_reply(
    scope: &AssaultGiftScope<'_>,
    exact_unchanged: &JourneyDocument,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if matches!(
        checked_image(scope, exact_unchanged)?,
        Some(Image::Fresh(_))
    ) {
        Ok(Some(reply(Request::Native, 0, FAILED, None)?))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use std::collections::BTreeMap;
    const NOW: i64 = 1_798_598_400;
    fn fixture() -> NativeAccountSnapshot {
        let role = |id: u16, slot: u16| CharacterRecord {
            id,
            account_id: "synthetic-own".into(),
            slot,
            name: format!("fixture{slot}"),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"inventory":[]}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        NativeAccountSnapshot {
            revision: 3,
            globals: json!({}),
            account: AccountRecord {
                id: "synthetic-own".into(),
                created: NOW,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![role(1, 0), role(2, 1)],
        }
    }
    fn scope(s: &NativeAccountSnapshot, slot: usize) -> AssaultGiftScope<'_> {
        AssaultGiftScope::checked(s, &s.characters[slot], &s.characters, NOW, true, true)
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
    fn first_original_opaque_plan_and_account_duplicate_no_second_grant() {
        let s = fixture();
        let first = scope(&s, 0);
        let p = plan(&first, &empty(), 1405, &[]).unwrap().unwrap();
        assert_eq!(
            p.packets
                .iter()
                .map(|x| (x.class, x.opcode))
                .collect::<Vec<_>>(),
            [(1, 1405), (0, 1340), (0, 99), (0, 488), (0, 488)]
        );
        assert_eq!(p.packets[0].body, [1]);
        assert_eq!(p.packets[1].body, [1]);
        assert_eq!(p.packets[2].body, [1, 0]);
        let w = p.write.unwrap().into_parts();
        assert_eq!(w.snapshot.characters, s.characters);
        assert_eq!(w.expected, empty());
        let mut expected = mailbox::default_document();
        expected["AssaultGiftDays"]["synthetic-own"] = json!(first.day);
        expected["NextId"] = json!(2);
        expected["Mails"] = json!([gift_mail(1, &s.characters[0], NOW).unwrap()]);
        assert_eq!(w.next, expected);
        let saved = JourneyDocument {
            revision: 1,
            document: Some(w.next),
        };
        let second = scope(&s, 1);
        for actor in [&first, &second] {
            for (op, body, ack) in [
                (1405, vec![], vec![0, 20, 0]),
                (
                    680,
                    vec![64, 1, 0, 0, 0, 0, 0, 0],
                    vec![0, 19, 0, 64, 1, 0, 0],
                ),
            ] {
                let deny = plan(actor, &saved, op, &body).unwrap().unwrap();
                assert!(deny.write.is_none());
                assert_eq!(deny.packets[0].body, ack);
                assert_eq!(deny.packets[1].body, [1]);
                assert!(deny.packets.iter().all(|p| p.opcode != 99));
            }
        }
        assert!(plan(&second, &empty(), 1405, &[]).unwrap().is_none());
        assert!(
            plan(&first, &empty(), 680, &[64, 1, 0, 0, 0, 0, 0, 0])
                .unwrap()
                .is_none()
        );
        assert!(rollback_reply(&first, &saved).unwrap().is_none());
        assert!(rollback_reply(&first, &empty()).unwrap().is_some());
        // A previously issued opaque plan can only produce the exact own
        // receipt/mail pair. An altered existing document is never considered
        // fresh (and must not cause another grant).
        let canonical = saved.document.as_ref().unwrap();
        for tamper in [
            ("ToAccount", json!("synthetic-other")),
            ("ToCharId", json!(s.characters[1].id)),
            ("Claimed", json!(true)),
        ] {
            let mut raw = canonical.clone();
            raw["Mails"][0][tamper.0] = tamper.1;
            let bad = JourneyDocument {
                revision: 1,
                document: Some(raw),
            };
            assert!(plan(&first, &bad, 1405, &[]).unwrap().is_none());
        }
        let mut raw = canonical.clone();
        let copied = raw["Mails"][0].clone();
        raw["Mails"].as_array_mut().unwrap().push(copied);
        assert!(
            plan(
                &first,
                &JourneyDocument {
                    revision: 1,
                    document: Some(raw)
                },
                1405,
                &[]
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    fn malformed_wrong_owner_or_prior_state_never_becomes_fresh_grant() {
        let s = fixture();
        for (ready, enabled) in [(false, true), (true, false)] {
            assert!(
                AssaultGiftScope::checked(&s, &s.characters[0], &s.characters, NOW, ready, enabled)
                    .unwrap()
                    .is_none()
            );
        }
        let actor = scope(&s, 0);
        let mut stale = s.characters[0].clone();
        stale.account_id = "synthetic-other".into();
        assert!(
            AssaultGiftScope::checked(&s, &stale, &s.characters, NOW, true, true)
                .unwrap()
                .is_none()
        );
        assert!(
            AssaultGiftScope::checked(&s, &s.characters[0], &s.characters[..1], NOW, true, true)
                .unwrap()
                .is_none()
        );
        let invalid = plan(&actor, &empty(), 1405, &[1]).unwrap().unwrap();
        assert!(invalid.write.is_none());
        assert_eq!(invalid.packets[0].body, [0, 20, 0]);
        assert_eq!(invalid.packets[1].body, [0]);
        for raw in [
            json!({"AssaultGiftDays":{"synthetic-own":actor.day}}),
            json!({"AssaultGiftDays":{"synthetic-own":"malformed"}}),
            json!({"AssaultGiftDays":{"synthetic-other":actor.day}}),
            json!({"AssaultGiftDays":{"synthetic-own":actor.day+1}}),
            json!({"AssaultGiftDays":null}),
            json!([]),
        ] {
            let doc = JourneyDocument {
                revision: 1,
                document: Some(raw),
            };
            assert!(plan(&actor, &doc, 1405, &[]).unwrap().is_none());
        }
    }
}
