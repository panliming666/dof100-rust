//! Runtime activity observation at the existing native command/heartbeat
//! boundaries. The current owner retains the original activity windows.
use super::{Services, Session};
use crate::{live_activity_schedule::visibility_body, online_delivery::SharedWriter};
use dof100_wire::MessageKey;
use std::io;

pub(super) fn refresh(session: &mut Session, services: &Services) -> io::Result<()> {
    let view = services.journey_schedule.refresh()?;
    if session.live_activity.observe(&view) {
        // Source FestivalSample is revision-scoped; never join intervals
        // across an operator switch, rollback or invalid profile.
        session.journey_sample = None;
    }
    if !view.schedule.enabled {
        session.journey_shown = None;
    }
    Ok(())
}

pub(super) fn publish_changed(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    let body = visibility_body(&services.journey_schedule.current())?;
    if session.live_activity.display_changed(&body) {
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 108,
            },
            &body,
            true,
        )?;
        session.live_activity.display_published(body);
    }
    Ok(())
}

/// F219 only: actual completed C4 has already published its selection ACK
/// and registered the selected current owner. No heartbeat, general event
/// visibility, room, allocation, material or reward operation is reachable.
pub(super) fn publish_destiny_default(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    let Some(id) = session.destiny_default_selection.take() else {
        return Ok(());
    };
    if !services
        .journey_schedule
        .current()
        .destiny_default_read_only
        || session.room_runtime.phase != "Town"
        || session.room_runtime.dungeon_id != 0
        || session.room_runtime.map_id != 0
        || session.room_runtime.active_dungeon_route.is_some()
        || session.room_runtime.pending_story_walk.is_some()
        || session.room_runtime.wisdom.is_some()
        || session.room_runtime.player_dead
        || !super::story3147_current_town_owner(session, services)?
    {
        return Ok(());
    }
    let Some(current) = session
        .selected
        .as_ref()
        .filter(|r| r.id == id && r.level >= 100)
    else {
        return Ok(());
    };
    let owner = current.account_id.clone();
    let Ok(snapshot) = services.store.account_snapshot(&owner) else {
        return Ok(());
    };
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == id && r.account_id == owner)
    else {
        return Ok(());
    };
    if snapshot.account.id != owner
        || physical.level < 100
        || (physical != current
            && crate::selection_switch::source_selected_runtime(&snapshot, physical)
                .ok()
                .as_ref()
                != Some(current))
    {
        return Ok(());
    }
    // Source ReadDestinyAsync reads the current auction image under its
    // existing lock. Keep the fresh read separate from the cache and never
    // save/create a Festival or inspect any unrelated owner.
    let body = {
        let _guard = services
            .auction
            .lock()
            .map_err(|_| io::Error::other("auction read lock"))?;
        let Ok(saved) = services.store.load_journey_document() else {
            return Ok(());
        };
        crate::destiny_default_read::default_body(
            services
                .journey_schedule
                .current()
                .destiny_default_read_only,
            &owner,
            physical.level,
            &snapshot.globals,
            saved.document.as_ref(),
            (services.clock.unix_millis()? / 1000) as i64,
        )
    };
    let Some(body) = body else {
        return Ok(());
    };
    if !services
        .journey_schedule
        .current()
        .destiny_default_read_only
        || session.room_runtime.phase != "Town"
        || !super::story3147_current_town_owner(session, services)?
        || !session
            .selected
            .as_ref()
            .is_some_and(|r| r.id == id && r.account_id == owner)
    {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2055,
        },
        &body,
        false,
    )?;
    Ok(())
}

/// Read only the selected account's source day receipt, with the original
/// absent dictionary/owner default. Malformed typed data is not unclaimed.
fn assault_gift_body(
    document: Option<&serde_json::Value>,
    owner: &str,
    day: i32,
) -> Option<[u8; 1]> {
    if owner.is_empty() {
        return None;
    }
    let Some(document) = document else {
        return Some([0]);
    };
    let Some(days) = document.as_object()?.get("AssaultGiftDays") else {
        return Some([0]);
    };
    let Some(receipt) = days.as_object()?.get(owner) else {
        return Some([0]);
    };
    let received = i32::try_from(receipt.as_i64()?).ok()? >= day;
    Some([u8::from(received)])
}

/// The narrowly isolated status window uses the same ready, selected, live
/// owner as the original source. No N108 addition, claim, gift, potion,
/// entitlement or mailbox write is reachable through this publisher.
pub(super) fn publish_assault_gift(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if !services.journey_schedule.current().assault_gift_read_only
        || session.entry_quest_pending
        || session.room_runtime.phase != "Town"
        || !super::current_town_owner(session, services)?
    {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let id = row.id;
    let owner = row.account_id.clone();
    let Ok(day) = crate::journey::service_day((now / 1000) as i64) else {
        return Ok(());
    };
    if !session.live_activity.assault_gift_pending(id, day) {
        return Ok(());
    }
    // Authoritative durable image, not a previously displayed or client
    // supplied value. Failed reads remain closed and do not create a receipt.
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    let Some(body) = assault_gift_body(saved.document.as_ref(), &owner, day) else {
        return Ok(());
    };
    if session.entry_quest_pending
        || session.room_runtime.phase != "Town"
        || !services.journey_schedule.current().assault_gift_read_only
        || !super::current_town_owner(session, services)?
        || !session
            .selected
            .as_ref()
            .is_some_and(|row| row.id == id && row.account_id == owner)
    {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 1340,
        },
        &body,
        false,
    )?;
    session.live_activity.assault_gift_published(id, day);
    Ok(())
}

/// The fixed source default is a real typed owner-book state. Preserve
/// existing unsupported-account/DustCN refusal instead of manufacturing a
/// counter for a nondefault, malformed, or unavailable book.
fn golden_dust_body(document: Option<&serde_json::Value>, owner: &str) -> Option<[u8; 8]> {
    if owner.is_empty() {
        return None;
    }
    let saved = match document {
        Some(document) => match document.as_object()?.get("Festivals") {
            Some(festivals) => festivals.as_object()?.get(owner),
            None => None,
        },
        None => None,
    };
    let catalog = crate::festival::NativeFestivalCatalog::pinned().ok()?;
    let account = catalog.normalize_account(saved).ok()?;
    // The existing support guard still rejects changed unsupported festival
    // fields. Never relax it for display or convert the stored owner book.
    catalog.require_supported(&account).ok()?;
    let default = catalog.normalize_account(None).ok()?;
    let dust = account.get("DustCN")?;
    if default.get("DustCN") != Some(dust) {
        return None;
    }
    let prayers = i32::try_from(dust.get("Prayers")?.as_i64()?).ok()?;
    let mut body = [0; 8];
    body[..4].copy_from_slice(&prayers.to_le_bytes());
    Some(body)
}

/// Only the already selected, current ready Town owner's default N1565
/// status. Source At(service_day) only clears Found in the transient view;
/// it cannot change Prayers, and we never write an owner book/day/drop.
pub(super) fn publish_golden_dust(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if !services.journey_schedule.current().golden_dust_read_only
        || session.entry_quest_pending
        || session.room_runtime.phase != "Town"
        || !super::current_town_owner(session, services)?
    {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let id = row.id;
    let owner = row.account_id.clone();
    let Ok(day) = crate::journey::service_day((now / 1000) as i64) else {
        return Ok(());
    };
    if !session.live_activity.golden_dust_pending(id, day) {
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    let Some(body) = golden_dust_body(saved.document.as_ref(), &owner) else {
        return Ok(());
    };
    if session.entry_quest_pending
        || session.room_runtime.phase != "Town"
        || !services.journey_schedule.current().golden_dust_read_only
        || !super::current_town_owner(session, services)?
        || !session
            .selected
            .as_ref()
            .is_some_and(|row| row.id == id && row.account_id == owner)
    {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 1565,
        },
        &body,
        false,
    )?;
    session.live_activity.golden_dust_published(id, day);
    Ok(())
}

/// A071 only: an actual already-ready current Town owner must first observe
/// the explicit valid closed profile; no initial active C4, JarsShown,
/// purchase admission, general activity visibility or owner-book write.
pub(super) fn publish_jar_shop_default(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if session.entry_quest_pending
        || !session.room_runtime.backpack_init_sent
        || session.room_runtime.phase != "Town"
        || !super::current_town_owner(session, services)?
    {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let id = row.id;
    let owner = row.account_id.clone();
    let schedule = services.journey_schedule.current();
    if schedule.jar_shop_default_closed {
        session.live_activity.jar_shop_observe_closed(id);
        return Ok(());
    }
    if !schedule.jar_shop_default_read_only {
        return Ok(());
    }
    let Ok(day) = crate::journey::service_day((now / 1000) as i64) else {
        return Ok(());
    };
    if !session
        .live_activity
        .jar_shop_pending(id, day, schedule.revision)
    {
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    let Some(body) = crate::jar_shop_display::default_body(saved.document.as_ref(), &owner, day)
    else {
        return Ok(());
    };
    if session.entry_quest_pending
        || !session.room_runtime.backpack_init_sent
        || session.room_runtime.phase != "Town"
        || services.journey_schedule.current() != schedule
        || !super::current_town_owner(session, services)?
        || !session
            .selected
            .as_ref()
            .is_some_and(|row| row.id == id && row.account_id == owner)
    {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2134,
        },
        &body,
        false,
    )?;
    session
        .live_activity
        .jar_shop_published(id, day, schedule.revision);
    Ok(())
}

/// A068 only: source default Jar03 for the same actual already-ready
/// ordinary selected owner after a genuine valid closed C1715. Initial
/// active selection can save source Day and is intentionally unsupported.
/// No progress/receipt/claim/fragment, general visibility or book write.
pub(super) fn publish_jar_progress_default(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if session.entry_quest_pending
        || !session.room_runtime.backpack_init_sent
        || session.room_runtime.phase != "Town"
        || !super::current_town_owner(session, services)?
    {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let id = row.id;
    let owner = row.account_id.clone();
    let level = i32::from(row.level);
    // Original Lv17+ default also emits a private fragment hint; only the
    // source-proven no-hint low-level projection is implemented here.
    if !(1..17).contains(&level) {
        return Ok(());
    }
    let schedule = services.journey_schedule.current();
    if schedule.jar_progress_default_closed {
        session.live_activity.jar_progress_observe_closed(id);
        return Ok(());
    }
    if !schedule.jar_progress_default_read_only {
        return Ok(());
    }
    session.live_activity.jar_progress_observe_active(id);
    let Some(period) = crate::jar_progress_panel::DefaultJarPeriod::from_validated_anchor(
        schedule.jar_progress_start,
        now,
    ) else {
        return Ok(());
    };
    let day = period.service_day();
    if !session.live_activity.jar_progress_pending(id, day) {
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    let Some(body) = crate::jar_progress_panel::default_owner_body(
        saved.document.as_ref(),
        &owner,
        level,
        period,
    ) else {
        return Ok(());
    };
    if session.entry_quest_pending
        || !session.room_runtime.backpack_init_sent
        || session.room_runtime.phase != "Town"
        || services.journey_schedule.current() != schedule
        || !super::current_town_owner(session, services)?
        || !session.selected.as_ref().is_some_and(|row| {
            row.id == id && row.account_id == owner && i32::from(row.level) == level
        })
    {
        return Ok(());
    }
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 538,
        },
        &body,
        false,
    )?;
    session.live_activity.jar_progress_published(id, day);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{assault_gift_body, golden_dust_body};
    use crate::{
        journey_schedule::JourneySchedule,
        live_activity_schedule::{ActivitySession, LiveActivityView, visibility_body},
    };
    use serde_json::json;

    #[test]
    fn assault_gift_owner_receipt_and_malformed_are_read_only() {
        let day = 740000;
        assert_eq!(assault_gift_body(None, "owner", day), Some([0]));
        for document in [
            json!({}),
            json!({"AssaultGiftDays":{"other":day+1}}),
            json!({"AssaultGiftDays":{"owner":day-1}}),
        ] {
            let original = document.clone();
            assert_eq!(assault_gift_body(Some(&document), "owner", day), Some([0]));
            assert_eq!(document, original);
        }
        for receipt in [day, day + 1] {
            let document = json!({"AssaultGiftDays":{"owner":receipt}});
            assert_eq!(assault_gift_body(Some(&document), "owner", day), Some([1]));
        }
        for document in [
            json!([]),
            json!({"AssaultGiftDays":null}),
            json!({"AssaultGiftDays":[]}),
            json!({"AssaultGiftDays":{"owner":"740000"}}),
            json!({"AssaultGiftDays":{"owner":null}}),
            json!({"AssaultGiftDays":{"owner":2147483648_i64}}),
        ] {
            assert_eq!(assault_gift_body(Some(&document), "owner", day), None);
        }
    }

    #[test]
    fn assault_gift_isolated_config_never_changes_general_visibility() {
        let closed = JourneySchedule::default();
        let make = |master, enabled, dust, other| {
            JourneySchedule::from_shared_json(
                &json!({"Revision":1,"MasterEnabled":master,"Events":[
                    {"Id":320,"Name":"Assault","Enabled":enabled},
                    {"Id":2403,"Name":"Dust","Enabled":dust},
                    {"Id":615,"Name":"Other","Enabled":other}
                ]})
                .to_string(),
            )
            .unwrap()
        };
        let enabled = make(true, true, false, false);
        assert!(enabled.assault_gift_read_only);
        assert_eq!(
            visibility_body(&enabled).unwrap(),
            visibility_body(&closed).unwrap()
        );
        for profile in [
            make(false, true, false, false),
            make(true, false, false, false),
            make(true, true, true, false),
            make(true, true, false, true),
            JourneySchedule::from_shared_json(
                r#"{"Revision":1,"MasterEnabled":true,"Events":[{"Id":320,"Name":"Assault","Enabled":true}]}"#,
            )
            .unwrap(),
        ] {
            assert!(!profile.assault_gift_read_only);
        }
        let mut actor = ActivitySession::default();
        actor.observe(&LiveActivityView {
            schedule: enabled.clone(),
            generation: 1,
            rejected: false,
        });
        assert!(actor.assault_gift_pending(7, 740000));
        actor.assault_gift_published(7, 740000);
        assert!(!actor.assault_gift_pending(7, 740000));
        assert!(!actor.assault_gift_pending(7, 739999));
        assert!(actor.assault_gift_pending(7, 740001));
        assert!(actor.assault_gift_pending(8, 740000));
        actor.observe(&LiveActivityView {
            schedule: closed,
            generation: 2,
            rejected: true,
        });
        assert!(actor.assault_gift_pending(7, 740000));
        actor.assault_gift_published(7, 740000);
        actor.clear_assault_gift();
        assert!(actor.assault_gift_pending(7, 740000));
    }

    #[test]
    fn golden_dust_default_owner_only_and_guard_preserved() {
        assert_eq!(golden_dust_body(None, "owner"), Some([0; 8]));
        for document in [
            json!({}),
            json!({"Festivals": {}}),
            json!({"Festivals": {"other": {"DustCN":{"Prayers":1}}}}),
            json!({"Festivals": {"owner": {"DustCN":{"Day":-1,"Found":[],"Prayers":0,"Shop":{}}}}}),
        ] {
            let original = document.clone();
            assert_eq!(golden_dust_body(Some(&document), "owner"), Some([0; 8]));
            assert_eq!(document, original);
        }
        for document in [
            json!([]),
            json!({"Festivals":null}),
            json!({"Festivals":[]}),
            json!({"Festivals":{"owner":null}}),
            json!({"Festivals":{"owner":{"DustCN":null}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Prayers":"0"}}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Prayers":1}}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Day":740000}}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Found":[{}]}}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Shop":{"1":{}}}}}}),
            json!({"Festivals":{"owner":{"Jars":{"Paid":1}}}}),
        ] {
            let original = document.clone();
            assert_eq!(golden_dust_body(Some(&document), "owner"), None);
            assert_eq!(document, original);
        }
    }

    #[test]
    fn golden_dust_isolated_profile_no_visibility_or_shared_gate_expansion() {
        let closed = JourneySchedule::default();
        let make = |master, dust, assault| {
            JourneySchedule::from_shared_json(
                &json!({"Revision":1,"MasterEnabled":master,"Events":[
                    {"Id":2403,"Name":"Dust","Enabled":dust},
                    {"Id":320,"Name":"Assault","Enabled":assault}
                ]})
                .to_string(),
            )
            .unwrap()
        };
        let enabled = make(true, true, false);
        assert!(enabled.golden_dust_read_only);
        assert!(!enabled.assault_gift_read_only);
        assert_eq!(
            visibility_body(&enabled).unwrap(),
            visibility_body(&closed).unwrap()
        );
        for profile in [
            make(false, true, false),
            make(true, false, false),
            make(true, true, true),
            JourneySchedule::from_shared_json(
                r#"{"Revision":1,"MasterEnabled":true,"Events":[{"Id":615,"Name":"Other","Enabled":false}]}"#,
            )
            .unwrap(),
        ] {
            assert!(!profile.golden_dust_read_only);
        }
        assert!(JourneySchedule::from_shared_json(
            r#"{"Revision":1,"MasterEnabled":true,"Events":[{"Id":389,"Name":"Journey","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":true}]}"#,
        ).is_err());
        let mut actor = ActivitySession::default();
        actor.observe(&LiveActivityView {
            schedule: enabled,
            generation: 1,
            rejected: false,
        });
        assert!(actor.golden_dust_pending(7, 740000));
        actor.golden_dust_published(7, 740000);
        assert!(!actor.golden_dust_pending(7, 740000));
        assert!(actor.golden_dust_pending(7, 740001));
        assert!(actor.golden_dust_pending(8, 740000));
        actor.observe(&LiveActivityView {
            schedule: closed,
            generation: 2,
            rejected: true,
        });
        assert!(actor.golden_dust_pending(7, 740000));
        actor.golden_dust_published(7, 740000);
        actor.clear_golden_dust();
        assert!(actor.golden_dust_pending(7, 740000));
    }
    #[test]
    fn jar_shop_isolated_ready_closed_revision_and_day_only() {
        let make = |revision, master, jar, dust, assault| {
            JourneySchedule::from_shared_json(
                &json!({"Revision":revision,"MasterEnabled":master,"Events":[
                    {"Id":615,"Name":"Jar","Enabled":jar},
                    {"Id":2403,"Name":"Dust","Enabled":dust},
                    {"Id":320,"Name":"Assault","Enabled":assault}
                ]})
                .to_string(),
            )
            .unwrap()
        };
        let closed = make(1, false, false, false, false);
        let enabled = make(2, true, true, false, false);
        assert!(closed.jar_shop_default_closed);
        assert!(!closed.jar_shop_default_read_only);
        assert!(enabled.jar_shop_default_read_only);
        assert!(!enabled.jar_shop_default_closed);
        assert!(
            !enabled.assault_gift_read_only
                && !enabled.golden_dust_read_only
                && !enabled.destiny_default_read_only
        );
        assert_eq!(
            visibility_body(&closed).unwrap(),
            visibility_body(&enabled).unwrap()
        );
        for mixed in [
            make(2, true, true, true, false),
            make(2, true, true, false, true),
            make(2, false, true, false, false),
        ] {
            assert!(!mixed.jar_shop_default_read_only && !mixed.jar_shop_default_closed);
        }
        let mut actor = ActivitySession::default();
        actor.observe(&LiveActivityView {
            schedule: closed.clone(),
            generation: 1,
            rejected: false,
        });
        assert!(!actor.jar_shop_pending(7, 740000, 2));
        actor.jar_shop_observe_closed(7);
        actor.observe(&LiveActivityView {
            schedule: enabled.clone(),
            generation: 2,
            rejected: false,
        });
        assert!(actor.jar_shop_pending(7, 740000, 2));
        actor.jar_shop_published(7, 740000, 2);
        assert!(!actor.jar_shop_pending(7, 740000, 2));
        assert!(!actor.jar_shop_pending(7, 739999, 3));
        assert!(!actor.jar_shop_pending(8, 740000, 3));
        assert!(actor.jar_shop_pending(7, 740000, 3));
        assert!(actor.jar_shop_pending(7, 740001, 2));
        actor.observe(&LiveActivityView {
            schedule: closed,
            generation: 3,
            rejected: true,
        });
        assert!(!actor.jar_shop_pending(7, 740000, 3));
        actor.jar_shop_observe_closed(7);
        actor.clear_jar_shop();
        assert!(!actor.jar_shop_pending(7, 740000, 3));
    }
    #[test]
    fn jar_progress_isolated_closed_ready_added_not_same_active_revision() {
        let make = |revision, master, jar, dust, shop| {
            JourneySchedule::from_shared_json(&json!({"Revision":revision,"MasterEnabled":master,"Events":[
                {"Id":143,"Name":"Jar progress","Enabled":jar,"StartUtc":"1970-01-01T00:00:00.1230000+00:00","EndUtc":"1970-01-02T00:00:00+00:00"},
                {"Id":2403,"Name":"Dust","Enabled":dust},
                {"Id":615,"Name":"Jar shop","Enabled":shop}
            ]}).to_string()).unwrap()
        };
        let closed = make(1, false, false, false, false);
        let enabled = make(2, true, true, false, false);
        let same_active = make(3, true, true, false, false);
        assert!(closed.jar_progress_default_closed && !closed.jar_progress_default_read_only);
        assert!(enabled.jar_progress_default_read_only && !enabled.jar_progress_default_closed);
        assert_eq!(enabled.jar_progress_start, Some((0, 1_230_000)));
        assert!(
            !enabled.assault_gift_read_only
                && !enabled.golden_dust_read_only
                && !enabled.destiny_default_read_only
                && !enabled.jar_shop_default_read_only
        );
        assert_eq!(
            visibility_body(&closed).unwrap(),
            visibility_body(&enabled).unwrap()
        );
        for mixed in [
            make(2,true,true,true,false),
            make(2,true,true,false,true),
            make(2,false,true,false,false),
            JourneySchedule::from_shared_json(r#"{"Revision":2,"MasterEnabled":true,"Events":[{"Id":143,"Name":"Jar progress","Enabled":true}]}"#).unwrap(),
        ] {
            assert!(!mixed.jar_progress_default_read_only&&!mixed.jar_progress_default_closed);
        }
        let view = |schedule, generation, rejected| LiveActivityView {
            schedule,
            generation,
            rejected,
        };
        let mut actor = ActivitySession::default();
        actor.observe(&view(closed.clone(), 1, false));
        actor.jar_progress_observe_closed(7);
        actor.observe(&view(enabled.clone(), 2, false));
        actor.jar_progress_observe_active(7);
        assert!(actor.jar_progress_pending(7, 740000));
        actor.jar_progress_published(7, 740000);
        actor.observe(&view(same_active, 3, false));
        actor.jar_progress_observe_active(7);
        assert!(!actor.jar_progress_pending(7, 740000));
        assert!(!actor.jar_progress_pending(7, 739999));
        assert!(!actor.jar_progress_pending(8, 740001));
        assert!(actor.jar_progress_pending(7, 740001));
        // A configuration closed/open transition without a real ready pulse
        // is not the original Added observation in the ready window.
        actor.observe(&view(closed.clone(), 4, false));
        actor.observe(&view(enabled.clone(), 5, false));
        assert!(!actor.jar_progress_pending(7, 740000));
        actor.observe(&view(closed.clone(), 6, false));
        actor.jar_progress_observe_closed(7);
        actor.observe(&view(enabled.clone(), 7, false));
        actor.jar_progress_observe_active(7);
        assert!(actor.jar_progress_pending(7, 740000));
        actor.jar_progress_published(7, 740000);
        actor.observe(&view(JourneySchedule::default(), 8, true));
        assert!(!actor.jar_progress_pending(7, 740001));
        actor.observe(&view(enabled.clone(), 9, false));
        actor.jar_progress_observe_active(7);
        actor.observe(&view(closed.clone(), 10, false));
        actor.jar_progress_observe_closed(7);
        actor.observe(&view(enabled.clone(), 11, false));
        assert!(!actor.jar_progress_pending(7, 740001));
        actor.clear_jar_progress();
        // An actual initial active selection is intentionally unsupported.
        // Successful active/mixed/unverified C4 records this marker even before readiness.
        actor.jar_progress_mark_unverified_selection(7);
        // A failed/incomplete staged selection cannot retire this marker.
        actor.jar_progress_mark_unverified_selection(7);
        actor.observe(&view(closed.clone(), 12, false));
        actor.jar_progress_observe_closed(7);
        actor.observe(&view(enabled.clone(), 13, false));
        actor.jar_progress_observe_active(7);
        assert!(!actor.jar_progress_pending(7, 740000));
        actor.clear_jar_progress();
        actor.jar_progress_observe_closed(8);
        actor.observe(&view(enabled, 14, false));
        actor.jar_progress_observe_active(8);
        assert!(actor.jar_progress_pending(8, 740000));
    }
}
