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

#[cfg(test)]
mod tests {
    use super::assault_gift_body;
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
}
