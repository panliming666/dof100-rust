//! Runtime activity observation at the existing native command/heartbeat
//! boundaries. The current owner retains the original activity windows.
use super::{Services, Session};
use crate::{live_activity_schedule::visibility_body, online_delivery::SharedWriter};
use dof100_wire::MessageKey;
use std::io;

pub(super) fn refresh(session: &mut Session, services: &Services) -> io::Result<()> {
    let view = services.journey_schedule.refresh()?;
    super::panda_delivery::observe_profile(session, &view.schedule);
    let tree_profile =
        if view.schedule.world_tree_isolated_active || view.schedule.world_tree_isolated_closed {
            super::world_tree_delivery::capture_profile(services)
                .filter(|profile| profile.matches_view(&view))
        } else {
            None
        };
    session.world_tree.observe_profile(tree_profile.as_ref());
    let pixel_profile =
        if view.schedule.pixel_isolated_active || view.schedule.pixel_isolated_closed {
            super::pixel_entry_delivery::profile(services)
                .ok()
                .flatten()
                .filter(|p| p.matches_view(&view))
        } else {
            None
        };
    super::pixel_entry_delivery::observe_profile(&mut session.pixel_entry, pixel_profile.as_ref());
    super::pixel_entry_delivery::observe_daily_owner(session, services);
    let jewel_profile = if view.schedule.jewel_refusal_profile
        != crate::jewel_wrong_town_refusal::JewelRefusalProfile::Unsupported
    {
        super::jewel_refusal_delivery::capture_profile(services).filter(|p| p.matches_view(&view))
    } else {
        None
    };
    session
        .jewel_refusal
        .observe_profile(jewel_profile.as_ref());
    let portal_profile =
        if view.schedule.portal_isolated_active || view.schedule.portal_isolated_closed {
            super::world_tree_portal_delivery::capture_profile(services)
                .filter(|p| p.matches_view(&view))
        } else {
            None
        };
    session
        .world_tree_portal
        .observe_profile(portal_profile.as_ref());
    let forest_profile = if session.forest_first_display.tracking() {
        super::forest_first_display_delivery::capture_profile(services)
            .filter(|p| p.matches_view(&view))
    } else {
        None
    };
    session
        .forest_first_display
        .observe_profile(forest_profile.as_ref());
    let honey_profile = if view.schedule.honey_first_profile
        != crate::honey_first_claim::HoneyProfileKind::Unsupported
    {
        super::honey_first_delivery::capture_profile(services).filter(|p| p.matches_view(&view))
    } else {
        None
    };
    session.honey_first.observe_profile(honey_profile.as_ref());
    if session.fruit_welfare.tracking() {
        let fruit_profile = super::fruit_welfare_first_delivery::capture_profile(services)
            .filter(|p| p.matches_view(&view));
        session
            .fruit_welfare
            .observe_profile(fruit_profile.as_ref());
    }
    let jar_quote_profile =
        if view.schedule.jar_shop_default_read_only || view.schedule.jar_shop_default_closed {
            super::jar_quote_delivery::capture_profile(services).filter(|p| p.matches_view(&view))
        } else {
            None
        };
    session
        .jar_quote
        .observe_profile(jar_quote_profile.as_ref());
    if session.jar_free_wood.tracking() {
        let wood_profile =
            if view.schedule.jar_shop_default_read_only || view.schedule.jar_shop_default_closed {
                super::jar_free_wood_delivery::capture_profile(services)
                    .filter(|p| p.matches_view(&view))
            } else {
                None
            };
        session.jar_free_wood.observe_profile(wood_profile.as_ref());
    }
    let miang_profile = if view.schedule.miang_refusal_profile
        != crate::miang_no_input_refusal::MiangRefusalProfile::Unsupported
    {
        super::miang_refusal_delivery::capture_profile(services).filter(|p| p.matches_view(&view))
    } else {
        None
    };
    session
        .miang_refusal
        .observe_profile(miang_profile.as_ref());
    let knight_profile = if view.schedule.knight_history_profile
        != crate::knight_history_denial::KnightHistoryProfile::Unsupported
    {
        super::knight_history_delivery::capture_profile(services).filter(|p| p.matches_view(&view))
    } else {
        None
    };
    session
        .knight_history
        .observe_profile(knight_profile.as_ref());
    if session.epic_choice_refusal.tracking() {
        let epic_profile = super::epic_choice_refusal_delivery::capture_profile(services)
            .filter(|p| p.matches_view(&view));
        session
            .epic_choice_refusal
            .observe_profile(epic_profile.as_ref());
    }
    let elf_song_profile = if view.schedule.elf_song_default_profile
        != crate::elf_song_default_display::ElfSongDefaultProfile::Unsupported
    {
        super::elf_song_default_delivery::capture_profile(services)
            .filter(|p| p.matches_view(&view))
    } else {
        None
    };
    session
        .elf_song_default
        .observe_profile(elf_song_profile.as_ref());
    if session.flower_default.tracking() {
        let flower_profile = super::flower_default_delivery::capture_profile(services)
            .filter(|p| p.matches_view(&view));
        session
            .flower_default
            .observe_profile(flower_profile.as_ref());
    }
    if session.airship_first_fleet.tracking() {
        let airship_profile = super::airship_first_fleet_delivery::capture_profile(services)
            .filter(|p| p.matches_view(&view));
        session
            .airship_first_fleet
            .observe_profile(airship_profile.as_ref());
    }
    if session.live_activity.observe(&view) {
        // Source FestivalSample is revision-scoped; never join intervals
        // across an operator switch, rollback or invalid profile.
        session.journey_sample = None;
    }
    session
        .weekly_mission_lifecycle
        .observe_config(view.schedule.weekly_mission_profile());
    if !view.schedule.enabled {
        session.journey_shown = None;
    }
    Ok(())
}

// A139: one actual original ordinary same-day owner scope, never general
// visibility/admission/claims or unrelated weekly attendance (event2208).
fn weekly_mission_owner(
    session: &Session,
    services: &Services,
    require_login_marker: bool,
) -> io::Result<
    Option<(
        crate::store::NativeAccountSnapshot,
        crate::store::CharacterRecord,
    )>,
> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    if session.verified_mac.is_none()
        || (require_login_marker && session.town_login_ready_since.is_none())
        || !session.room_runtime.backpack_init_sent
        || session.room_runtime.phase != "Town"
        || session.room_runtime.dungeon_id != 0
        || session.room_runtime.map_id != 0
        || session.room_runtime.town != 38
        || session.room_runtime.area != 1
        || !session.room_runtime.in_login_room
        || session.room_runtime.player_dead
        || session.room_runtime.room_load
        || session.room_runtime.pending_room.is_some()
        || session.room_runtime.wisdom.is_some()
        || session.room_runtime.pending_story_walk.is_some()
        || !super::current_town_owner(session, services)?
    {
        return Ok(None);
    }
    let Ok(snapshot) = services.store.account_snapshot(&row.account_id) else {
        return Ok(None);
    };
    if super::sole_ordinary_hero_owner(session, services, Some(&snapshot)).is_none()
        || snapshot.characters.as_slice() != std::slice::from_ref(row)
    {
        return Ok(None);
    }
    let physical = snapshot.characters[0].clone();
    Ok(Some((snapshot, physical)))
}

fn weekly_mission_send(writer: &mut SharedWriter, body: &[u8; 225]) -> io::Result<()> {
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 2110,
        },
        body,
        false,
    )
}

/// Runs only after actual completed C4, physical selected role adoption
/// and existing peer binding. First login is an isolated source event
/// fact, not an enrollment, claim or generic activity privilege.
pub(super) fn publish_weekly_mission_selection(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    use crate::{store::StoreError, weekly_mission_default_lifecycle::WeeklyDefaultProfile};
    let Some((id, selected_schedule)) = session.weekly_mission_selection.take() else {
        return Ok(());
    };
    let actual_schedule = services.journey_schedule.refresh()?.schedule;
    let profile = actual_schedule.weekly_mission_profile();
    let stable = actual_schedule == selected_schedule;
    session
        .weekly_mission_lifecycle
        .selected(id, profile, stable);
    if !stable || !matches!(profile, WeeklyDefaultProfile::Active { .. }) {
        return Ok(());
    }
    let Some((snapshot, row)) = weekly_mission_owner(session, services, true)? else {
        return Ok(());
    };
    if row.id != id {
        return Ok(());
    }
    let seconds = (now / 1000) as i64;
    let Ok(actual_day) = crate::journey::service_day((services.clock.unix_millis()? / 1000) as i64)
    else {
        return Ok(());
    };
    if crate::journey::service_day(seconds).ok() != Some(actual_day) {
        return Ok(());
    }
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("weekly mission auction cache"))?;
    let Ok(before) = services.store.load_journey_document() else {
        return Ok(());
    };
    if let Some(cached) = auction.as_ref() {
        // The existing source-equivalent C4 initializes the absent market
        // cache to the exact pinned empty default without a durable row.
        // Accept only this precise representation; never normalize a stale
        // or noncanonical existing document into a new task8 write.
        let absent_default = before.revision == 0
            && before.document.is_none()
            && cached.revision == 0
            && crate::journey::NativeJourneyCatalog::pinned()
                .and_then(|catalog| catalog.document(None))
                .ok()
                .as_ref()
                == cached.document.as_ref()
            && cached.document.is_some();
        if cached != &before && !absent_default {
            return Ok(());
        }
    }
    let Ok((week, prior)) =
        crate::weekly_mission_login::current_view(&snapshot, &row, &before, seconds)
    else {
        return Ok(());
    };
    if services.journey_schedule.refresh()?.schedule != actual_schedule
        || super::sole_ordinary_hero_owner(session, services, Some(&snapshot)).is_none()
    {
        return Ok(());
    }
    let result = services
        .store
        .commit_weekly_mission_login(&snapshot, &row, &before, seconds);
    let body = match result {
        Ok(saved) => {
            // Exact one original document boundary, or same-day no-op.
            if saved.wrote != (saved.document.revision != before.revision)
                || (saved.wrote && before.revision.checked_add(1) != Some(saved.document.revision))
                || saved.body[97] != 1
            {
                return Ok(());
            }
            *auction = Some(saved.document);
            saved.body
        }
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            // SQL failure is ancillary to C4. Only a confirmed unchanged
            // physical owner/document may publish the real prior count.
            // CommitOutcomeUnknown never retries or fabricates a zero result.
            let Ok(reloaded) = services.store.load_journey_document() else {
                return Ok(());
            };
            let Some((again, current)) = weekly_mission_owner(session, services, true)? else {
                return Ok(());
            };
            if again.revision != snapshot.revision
                || again.globals != snapshot.globals
                || again.account.id != snapshot.account.id
                || again.account.created != snapshot.account.created
                || again.account.password_hash != snapshot.account.password_hash
                || again.account.other != snapshot.account.other
                || current != row
                || reloaded != before
            {
                return Ok(());
            }
            // Source rejected SaveAuctionState keeps the current in-memory
            // market image. In particular the legitimate initialized
            // rev0/default cache must not become Some(rev0/None), which
            // would break ordinary C4 mailbox projection on next login.
            prior
        }
        Err(_) => return Ok(()),
    };
    // A confirmed actual C4 is not forgotten if the operator closes
    // before the source panel can be written. It is never shown until
    // the next actual source-eligible read.
    session
        .weekly_mission_lifecycle
        .selected_active_verified_unpublished(id);
    if services.journey_schedule.refresh()?.schedule != actual_schedule
        || crate::journey::service_day((services.clock.unix_millis()? / 1000) as i64).ok()
            != Some(actual_day)
        || super::sole_ordinary_hero_owner(session, services, Some(&snapshot)).is_none()
    {
        return Ok(());
    }
    weekly_mission_send(writer, &body)?;
    session
        .weekly_mission_lifecycle
        .selected_active_verified(id, week, profile);
    Ok(())
}

/// Source revision/role/service-week window; no login mutation on heartbeat,
/// no changing a previously earned count on operator close/reopen.
pub(super) fn publish_weekly_mission_ready(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if session.entry_quest_pending {
        return Ok(());
    }
    let Some((snapshot, row)) = weekly_mission_owner(session, services, false)? else {
        return Ok(());
    };
    let schedule = services.journey_schedule.current();
    let profile = schedule.weekly_mission_profile();
    session.weekly_mission_lifecycle.ready(row.id, profile);
    let seconds = (now / 1000) as i64;
    let Ok(day) = crate::journey::service_day(seconds) else {
        return Ok(());
    };
    let Some(week) = day.checked_sub(3).map(|d| d / 7) else {
        return Ok(());
    };
    if !session
        .weekly_mission_lifecycle
        .pending(row.id, week, profile)
    {
        return Ok(());
    }
    let _auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("weekly mission auction cache"))?;
    let Some((current_snapshot, current_row)) = weekly_mission_owner(session, services, false)?
    else {
        return Ok(());
    };
    if current_row != row
        || current_snapshot.revision != snapshot.revision
        || current_snapshot.globals != snapshot.globals
        || services.journey_schedule.refresh()?.schedule != schedule
    {
        return Ok(());
    }
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(());
    };
    let Ok((actual_week, body)) =
        crate::weekly_mission_login::current_view(&snapshot, &row, &saved, seconds)
    else {
        return Ok(());
    };
    if actual_week != week
        || services.journey_schedule.refresh()?.schedule != schedule
        || crate::journey::service_day((services.clock.unix_millis()? / 1000) as i64).ok()
            != Some(day)
        || super::sole_ordinary_hero_owner(session, services, Some(&snapshot)).is_none()
    {
        return Ok(());
    }
    weekly_mission_send(writer, &body)?;
    session
        .weekly_mission_lifecycle
        .published(row.id, week, profile);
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
        let observation = super::jar_quote_delivery::before_panel(session, services);
        session.live_activity.jar_shop_observe_closed(id);
        let mut quote = std::mem::take(&mut session.jar_quote);
        super::jar_quote_delivery::after_closed_ready(&mut quote, observation, session, services);
        session.jar_quote = quote;
        let mut wood = std::mem::take(&mut session.jar_free_wood);
        let result =
            super::jar_free_wood_delivery::observe_closed_ready(session, services, &mut wood);
        session.jar_free_wood = wood;
        result?;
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
    let observation = super::jar_quote_delivery::before_panel(session, services);
    let wood_observation = super::jar_free_wood_delivery::before_default_panel(
        session,
        services,
        &session.jar_free_wood,
    );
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
    let mut quote = std::mem::take(&mut session.jar_quote);
    super::jar_quote_delivery::after_panel(&mut quote, observation, &body, session, services);
    session.jar_quote = quote;
    let mut wood = std::mem::take(&mut session.jar_free_wood);
    super::jar_free_wood_delivery::after_default_panel(
        &mut wood,
        wood_observation,
        &body,
        session,
        services,
    );
    session.jar_free_wood = wood;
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
        for receipt in [day, day + 1, i32::MAX] {
            let document = json!({"AssaultGiftDays":{"owner":receipt}});
            let original = document.clone();
            assert_eq!(assault_gift_body(Some(&document), "owner", day), Some([1]));
            assert_eq!(document, original);
        }
        let minimum = json!({"AssaultGiftDays":{"owner":i32::MIN}});
        let original = minimum.clone();
        assert_eq!(assault_gift_body(Some(&minimum), "owner", day), Some([0]));
        assert_eq!(minimum, original);
        for document in [
            json!([]),
            json!({"AssaultGiftDays":null}),
            json!({"AssaultGiftDays":[]}),
            json!({"AssaultGiftDays":{"owner":"740000"}}),
            json!({"AssaultGiftDays":{"owner":null}}),
            json!({"AssaultGiftDays":{"owner":2147483648_i64}}),
            json!({"AssaultGiftDays":{"owner":i64::from(i32::MIN) - 1}}),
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
