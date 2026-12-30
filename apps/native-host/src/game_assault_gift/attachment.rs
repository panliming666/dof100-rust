//! Detached A026 current first-owner attachment wrapper. Future private
//! child of game_assault_gift; no registration, shared dispatcher changes
//! or generic mail permission here. Binding derives only from the actual
//! existing committed A027 gift and its successfully published own C96.
use super::{
    ExactProfile, Services, Session, SharedWriter, current, current_ready_seria_owner, db,
    equal_owner, trusted_seconds,
};
use crate::{
    assault_attachment_evidence::{
        AttachmentPreview, EarnedGiftCommit, ObservedVisibility, VisibleEarnedAttachment,
        observe_visible,
    },
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use dof100_wire::MessageKey;
use std::io;

const BOX: i64 = 490024725;
const CLAIM_REQUEST: [u8; 12] = [1, 0, 0, 0, 0xe9, 3, 0, 0, 0, 0, 0, 0];

enum Stage {
    Earned(EarnedGiftCommit),
    Visible(VisibleEarnedAttachment),
}
struct Bound {
    profile: ExactProfile,
    role: u16,
    owner: String,
    day: i32,
    stage: Stage,
}
#[derive(Default)]
pub(in crate::game) struct AttachmentState(Option<Bound>);

impl AttachmentState {
    // Only the parent existing A027 actual commit success-site may install
    // this, after the source ACK/mail/feedback were actually published and
    // the same current endpoint/profile/day confirmed.
    pub(super) fn record(
        &mut self,
        earned: EarnedGiftCommit,
        profile: ExactProfile,
        role: u16,
        owner: String,
        day: i32,
    ) {
        self.0 = Some(Bound {
            profile,
            role,
            owner,
            day,
            stage: Stage::Earned(earned),
        });
    }

    // Future caller clears on actual successful selection switch/C4/C7 and
    // transport retirement. Current checks also reject displacement or
    // any observed operator generation/day/profile change.
    pub(in crate::game) fn clear(&mut self) {
        self.0 = None;
    }
}

fn physical_current(
    session: &Session,
    snapshot: &NativeAccountSnapshot,
    role: u16,
    owner: &str,
) -> Result<bool, StoreError> {
    if snapshot.account.id != owner
        || snapshot.characters.len() != 2
        || snapshot.characters[0].id != role
        || snapshot.characters[0].slot != 0
    {
        return Ok(false);
    }
    let Some(selected) = session.selected.as_ref() else {
        return Ok(false);
    };
    let physical = &snapshot.characters[0];
    Ok(selected == physical
        || crate::selection_switch::source_selected_runtime(snapshot, physical)? == *selected)
}

// Known committed role state must be adopted for the still-authenticated
// exact old own endpoint even if only the event profile/day has changed.
// Never adopt into a displaced/deselected or physically different endpoint.
fn same_current_endpoint(
    session: &Session,
    services: &Services,
    before: &NativeAccountSnapshot,
    role: u16,
    owner: &str,
) -> io::Result<bool> {
    Ok(current_ready_seria_owner(session, services)?
        && physical_current(session, before, role, owner).map_err(db)?)
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn write_all(writer: &mut SharedWriter, packets: &[EntryPacket]) -> io::Result<()> {
    for p in packets {
        writer.write_packet(
            MessageKey {
                class: p.class,
                opcode: p.opcode,
            },
            &p.body,
            p.compressed,
        )?;
    }
    Ok(())
}

fn inbox_packets(
    opcode: u16,
    ack: Vec<u8>,
    document: &JourneyDocument,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let doc = document
        .document
        .as_ref()
        .ok_or(StoreError::InvalidRecord)?;
    let page = crate::mailbox_commands::inbox_page(doc, row, now)?;
    if page.outside != 0 {
        return Err(StoreError::InvalidRecord);
    }
    let unread = u16::try_from(page.unread).map_err(|_| StoreError::InvalidRecord)?;
    Ok(vec![
        packet(1, opcode, ack),
        packet(0, 97, page.body),
        packet(0, 99, unread.to_le_bytes().to_vec()),
    ])
}

/// Exact normal source response preflight derived from opaque plan preview.
/// No new general mail/grant path. The static fd72 source receipt name for
/// this one box is the verified PassGrantName fallback "物品 490024725":
/// neither AttendanceNamesCN nor GrowthNamesCN includes this ID, and the
/// FestivalName/PassItemName switch falls through. No C160 or N14 here.
fn positive_packets(
    preview: &AttachmentPreview<'_>,
    now: i64,
) -> Result<(CharacterRecord, Vec<EntryPacket>), StoreError> {
    let physical = preview
        .snapshot
        .characters
        .first()
        .ok_or(StoreError::InvalidRecord)?;
    let row = crate::selection_switch::source_selected_runtime(&preview.snapshot, physical)?;
    let old = preview.prior.state()?;
    let next = row.state()?;
    let old_bag = crate::tutorial_flags::inventory(&old, now);
    let new_bag = crate::tutorial_flags::inventory(&next, now);
    if old_bag.iter().any(|r| r.1 == BOX) {
        return Err(StoreError::InvalidRecord);
    }
    let boxes = new_bag.iter().filter(|r| r.1 == BOX).collect::<Vec<_>>();
    let [added] = boxes.as_slice() else {
        return Err(StoreError::InvalidRecord);
    };
    if added.2 != 1 {
        return Err(StoreError::InvalidRecord);
    }
    let tab = match added.0 {
        3..=8 => "快捷栏",
        65..=120 => "消耗品栏",
        _ => return Err(StoreError::InvalidRecord),
    };
    if ["equipment_lock", "sort_lock", "inventory_locks"]
        .iter()
        .any(|key| {
            !next[*key].is_null() && !next[*key].as_object().is_some_and(|map| map.is_empty())
        })
        || ["jade_inventory", "miang_compasses"].iter().any(|key| {
            !next[*key].is_null() && !next[*key].as_array().is_some_and(|items| items.is_empty())
        })
    {
        return Err(StoreError::InvalidRecord);
    }
    let mut packets = inbox_packets(95, preview.ack.to_vec(), preview.document, &row, now)?;
    if packets[2].body != [0, 0] {
        return Err(StoreError::InvalidRecord);
    }
    packets.push(packet(
        0,
        13,
        crate::inventory::main_bag_body(&preview.snapshot, &row, now)?,
    ));
    packets.push(packet(0, 13, vec![47, 0, 0]));
    packets.push(packet(0, 13, vec![48, 0, 0]));
    packets.push(packet(0, 13, crate::medal_rune::medal_inventory(&row)?));
    let cera = next["cera"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .map_or(0, |v| v.max(0) as u32);
    let mut wallet = vec![1];
    wallet.extend(cera.to_le_bytes());
    wallet.extend([0; 8]);
    packets.push(packet(0, 53, wallet));
    let receipt = format!("邮箱 · {} · 物品 {BOX} ×1 已放入{tab}", row.name);
    packets.push(packet(0, 488, activity_body(&receipt, false)?));
    packets.push(packet(0, 488, activity_body(&receipt, true)?));
    Ok((row, packets))
}

/// Future dedicated empty C96 ahead of the unchanged C96/C134 branch.
/// Outside actual current earned lineage, leave all old routing unchanged.
pub(in crate::game) fn try_open_attachment(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
) -> io::Result<bool> {
    if !body.is_empty() {
        return Ok(false);
    }
    let Some(bound) = session.assault_attachment.0.take() else {
        return Ok(false);
    };
    if !current(
        session,
        services,
        &bound.profile,
        bound.role,
        &bound.owner,
        bound.day,
    )? {
        return Ok(false);
    }
    let Bound {
        profile: initial,
        role,
        owner,
        day,
        stage,
    } = bound;
    let Stage::Earned(earned) = stage else {
        session.assault_attachment.0 = Some(Bound {
            profile: initial,
            role,
            owner,
            day,
            stage,
        });
        return Ok(false);
    };
    let shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() {
        return Ok(true);
    }
    let before = services
        .store
        .assault_gift_owner_snapshot(&owner)
        .map_err(db)?;
    let document = services.store.load_journey_document().map_err(db)?;
    if shared.as_ref() != Some(&document)
        || !physical_current(session, &before, role, &owner).map_err(db)?
        || !current(session, services, &initial, role, &owner, day)?
    {
        return Ok(true);
    }
    let now = trusted_seconds(services)?;
    if crate::journey::service_day(now).map_err(db)? != day {
        return Ok(true);
    }
    let row = &before.characters[0];
    let packets = inbox_packets(96, vec![1, 0, 0], &document, row, now).map_err(db)?;
    // Validate shape before emission, but comparison alone confers no right.
    let candidate = ObservedVisibility {
        before_open: &before,
        after_open: &before,
        before_doc: &document,
        after_doc: &document,
        selected: row,
        all_roles: &before.characters,
        now,
        c96_ack: &packets[0].body,
        n97_body: &packets[1].body,
    };
    if observe_visible(candidate).map_err(db)?.is_none()
        || packets[2].body != [1, 0]
        || !current(session, services, &initial, role, &owner, day)?
    {
        return Ok(true);
    }
    write_all(writer, &packets)?;
    // Only after exact packets were actually sent and physical no-write
    // rechecked, consume actual earned proof into the visibility witness.
    if !current(session, services, &initial, role, &owner, day)? {
        return Ok(true);
    }
    let fresh = services
        .store
        .assault_gift_owner_snapshot(&owner)
        .map_err(db)?;
    let fresh_document = services.store.load_journey_document().map_err(db)?;
    if !equal_owner(&before, &fresh)
        || fresh_document != document
        || !physical_current(session, &fresh, role, &owner).map_err(db)?
        || !current(session, services, &initial, role, &owner, day)?
    {
        return Ok(true);
    }
    let observation = ObservedVisibility {
        before_open: &before,
        after_open: &fresh,
        before_doc: &document,
        after_doc: &fresh_document,
        selected: &fresh.characters[0],
        all_roles: &fresh.characters,
        now,
        c96_ack: &packets[0].body,
        n97_body: &packets[1].body,
    };
    if let Some(visible) = earned.observe(observation).map_err(db)? {
        session.assault_attachment.0 = Some(Bound {
            profile: initial,
            role,
            owner,
            day,
            stage: Stage::Visible(visible),
        });
    }
    Ok(true)
}

/// Future dedicated exact singleton visible C95 ahead of the unchanged
/// current Panda/generic mailbox branch. Wrong/mixed/whole requests do not
/// enter this path or consume the current witness; generic box grant stays
/// excluded. No pending/ambiguous prior can become a new grant.
pub(in crate::game) fn try_claim_attachment(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
) -> io::Result<bool> {
    if body != CLAIM_REQUEST {
        return Ok(false);
    }
    let Some(bound) = session.assault_attachment.0.take() else {
        return Ok(false);
    };
    if !current(
        session,
        services,
        &bound.profile,
        bound.role,
        &bound.owner,
        bound.day,
    )? {
        return Ok(false);
    }
    let Bound {
        profile: initial,
        role,
        owner,
        day,
        stage,
    } = bound;
    let Stage::Visible(visible) = stage else {
        session.assault_attachment.0 = Some(Bound {
            profile: initial,
            role,
            owner,
            day,
            stage,
        });
        return Ok(false);
    };
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() {
        return Ok(true);
    }
    let before = services
        .store
        .assault_gift_owner_snapshot(&owner)
        .map_err(db)?;
    let document = services.store.load_journey_document().map_err(db)?;
    if shared.as_ref() != Some(&document)
        || !physical_current(session, &before, role, &owner).map_err(db)?
        || !current(session, services, &initial, role, &owner, day)?
    {
        return Ok(true);
    }
    let now = trusted_seconds(services)?;
    if crate::journey::service_day(now).map_err(db)? != day {
        return Ok(true);
    }
    let Some(opaque) = visible.plan(&before, &document, body, now).map_err(db)? else {
        return Ok(true);
    };
    let preview = opaque.preview().map_err(db)?;
    // All response serialization/known current-role projection must be
    // feasible before touching SQL, never after a speculative credit.
    let (runtime, packets) = positive_packets(&preview, now).map_err(db)?;
    let expected_snapshot = preview.snapshot;
    let expected_doc = preview.document.clone();
    let expected_ack = preview.ack.to_vec();
    if !current(session, services, &initial, role, &owner, day)? {
        return Ok(true);
    }
    match services.store.commit_assault_attachment_current(opaque) {
        Ok(committed) => {
            *shared = Some(committed.document.clone());
            if !equal_owner(&committed.snapshot, &expected_snapshot)
                || committed.document != expected_doc
                || committed.ack != expected_ack
            {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            // Known successful durable role mutation is a separate concern
            // from the optional original positive response. Profile/day
            // change alone must not leave the still-current own session
            // with stale inventory; verify exact owner and read back before
            // adoption without requiring the old event generation.
            if !same_current_endpoint(session, services, &before, role, &owner)? {
                return Ok(true);
            }
            let fresh = services
                .store
                .assault_gift_owner_snapshot(&owner)
                .map_err(db)?;
            let fresh_document = services.store.load_journey_document().map_err(db)?;
            if !equal_owner(&fresh, &committed.snapshot)
                || fresh_document != committed.document
                || !same_current_endpoint(session, services, &before, role, &owner)?
            {
                return Ok(true);
            }
            session.selected = Some(runtime);
            session.owner_snapshot = Some(committed.snapshot.clone());
            session.adopt_roster_snapshot(&committed.snapshot);
            drop(pending);
            drop(shared);
            if current(session, services, &initial, role, &owner, day)? {
                write_all(writer, &packets)?;
            }
            // Binding already consumed on known committed state. A fresh
            // current ordinary C95 repeat observes source stale no credit.
        }
        Err(StoreError::CommitOutcomeUnknown) => return Err(db(StoreError::CommitOutcomeUnknown)),
        Err(_) => {
            // Only a definite exact unchanged native rollback may preserve
            // the same visible proof. Source partial header error/repair
            // remains unverified; no claim of its complete frame parity.
            if !current(session, services, &initial, role, &owner, day)? {
                return Ok(true);
            }
            let fresh = services
                .store
                .assault_gift_owner_snapshot(&owner)
                .map_err(db)?;
            let fresh_document = services.store.load_journey_document().map_err(db)?;
            if !equal_owner(&before, &fresh)
                || fresh_document != document
                || !physical_current(session, &fresh, role, &owner).map_err(db)?
                || !current(session, services, &initial, role, &owner, day)?
            {
                return Ok(true);
            }
            let failed = inbox_packets(
                95,
                vec![0, 20, 0],
                &fresh_document,
                &fresh.characters[0],
                now,
            )
            .map_err(db)?;
            drop(pending);
            drop(shared);
            if current(session, services, &initial, role, &owner, day)? {
                write_all(writer, &failed)?;
                session.assault_attachment.0 = Some(Bound {
                    profile: initial,
                    role,
                    owner,
                    day,
                    stage: Stage::Visible(visible),
                });
            }
        }
    }
    Ok(true)
}
