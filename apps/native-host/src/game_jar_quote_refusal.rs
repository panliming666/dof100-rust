//! A074 detached current-own negative quote observer. No registration,
//! generic C680 replacement, writer beyond ordinary private denial output,
//! or positive purchase / currency / reward path.
use super::{Services, Session};
use crate::{
    activity_control::ActivitySnapshot,
    jar_shop_quote_refusal::{CurrentDefault, QuoteProfile, QuoteState},
    journey_schedule::JourneySchedule,
    online_delivery::{OwnerBinding, SharedWriter},
    store::JarQuoteOwnerView,
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};

const CONFIG_LIMIT: u64 = 1_048_576;

pub(super) type State = QuoteState<OwnerBinding>;

pub(super) fn capture_profile(services: &Services) -> Option<QuoteProfile> {
    let live = services.journey_schedule.refresh().ok()?;
    if live.rejected {
        return None;
    }
    let file = File::open(services.activity_file.as_ref()?).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut text = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > CONFIG_LIMIT
        || JourneySchedule::from_shared_json(&text).ok()? != live.schedule
    {
        return None;
    }
    let profile = QuoteProfile::checked(ActivitySnapshot::parse(&text).ok()?, live.clone())?;
    if services.journey_schedule.refresh().ok()? != live {
        return None;
    }
    Some(profile)
}

fn owner(session: &Session, services: &Services) -> Option<(OwnerBinding, JarQuoteOwnerView)> {
    let row = session.selected.as_ref()?;
    let room = &session.room_runtime;
    if session.verified_mac.is_none()
        || session.entry_quest_pending
        || !room.backpack_init_sent
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || !room.in_login_room
        || room.channel_entry_area_pending
        || room.settlement_started
        || room.settlement_published
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.player_dead
        || room.room_load
        || room.pending_room.is_some()
        || room.wisdom.is_some()
        || room.pending_story_walk.is_some()
        || room.active_dungeon_route.is_some()
        || !super::current_town_owner(session, services).ok()?
    {
        return None;
    }
    let binding = super::sole_ordinary_hero_owner(session, services, None)?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    let view = services
        .store
        .jar_quote_owner_view(&row.account_id, row.id)
        .ok()?;
    if view.row != *row
        || row.account_id != binding.account
        || super::sole_ordinary_hero_owner(session, services, None)? != binding
    {
        return None;
    }
    Some((binding, view))
}

struct Context {
    binding: OwnerBinding,
    view: JarQuoteOwnerView,
    profile: QuoteProfile,
    day: i32,
    current: CurrentDefault<OwnerBinding>,
}
fn context(session: &Session, services: &Services) -> Option<Context> {
    let profile = capture_profile(services)?;
    let (binding, view) = owner(session, services)?;
    let now = i64::try_from(services.clock.unix_millis().ok()? / 1000).ok()?;
    let day = crate::journey::service_day(now).ok()?;
    // The dedicated indexed RR method only succeeds for exact absent/zero
    // own shared DanjinCoin, never arbitrary client or fixture input.
    let current =
        CurrentDefault::checked(binding.clone(), &view.row, 0, view.document.as_ref(), now)
            .ok()??;
    Some(Context {
        binding,
        view,
        profile,
        day,
        current,
    })
}

fn stable(initial: &Context, session: &Session, services: &Services) -> Option<Context> {
    let fresh = context(session, services)?;
    (fresh.binding == initial.binding
        && fresh.view == initial.view
        && fresh.profile == initial.profile
        && fresh.day == initial.day)
        .then_some(fresh)
}

/// Opaque candidate captured immediately before the real A071 publisher.
/// It contains only read-only facts for the actual own current actor.
pub(super) struct PanelObservation(Context);
pub(super) fn before_panel(session: &Session, services: &Services) -> Option<PanelObservation> {
    context(session, services).map(PanelObservation)
}

/// Future caller must invoke only AFTER actual N2134 is successfully sent
/// by existing A071. A mere active profile, skipped heartbeat, or failed
/// write is not a quote observation. Real default body must be exact.
pub(super) fn after_panel(
    state: &mut State,
    observation: Option<PanelObservation>,
    sent: &[u8],
    session: &Session,
    services: &Services,
) {
    let Some(observation) = observation else {
        state.retire();
        return;
    };
    let Some(current) = stable(&observation.0, session, services) else {
        state.retire();
        return;
    };
    if sent != [0u8; 28] {
        state.retire();
        return;
    }
    state.observed_panel(&current.profile, &current.current);
}

/// Future caller uses only the actual valid current owned closed C1715
/// A071 branch. Operator-only config close/reopen is NOT this callback.
pub(super) fn after_closed_ready(
    state: &mut State,
    observation: Option<PanelObservation>,
    session: &Session,
    services: &Services,
) {
    let Some(observation) = observation else {
        state.retire();
        return;
    };
    let Some(current) = stable(&observation.0, session, services) else {
        state.retire();
        return;
    };
    state.observed_closed_ready(&current.profile, &current.current);
}

/// Called only in the original already-refused C680 branch; caller must
/// retain existing generic denial and never consult this for admission.
pub(super) fn try_refusal(
    writer: &mut SharedWriter,
    state: &mut State,
    session: &mut Session,
    services: &Services,
    request: &[u8],
) -> io::Result<bool> {
    // Avoid any own store read for unrelated request shapes.
    if !crate::jar_shop_quote_refusal::requested(request) || !state.has_quote() {
        return Ok(false);
    }
    let _auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("jar quote auction read lock"))?;
    let headers = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("jar quote header read lock"))?;
    if !headers.is_empty() {
        state.retire();
        return Ok(false);
    }
    let Some(initial) = context(session, services) else {
        state.retire();
        return Ok(false);
    };
    let Ok(Some(response)) = state.plan(&initial.profile, &initial.current, request) else {
        return Ok(false);
    };
    let Some(fresh) = stable(&initial, session, services) else {
        state.retire();
        return Ok(false);
    };
    if super::sole_ordinary_hero_owner(session, services, None).as_ref() != Some(&fresh.binding)
        || services
            .town_presence
            .lock()
            .map_or(true, |p| p.current_party(&fresh.binding).is_some())
    {
        state.retire();
        return Ok(false);
    }
    let refreshed = response
        .packets()
        .iter()
        .any(|packet| packet.class == 0 && packet.opcode == 2134);
    for packet in response.packets() {
        if let Err(error) = writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        ) {
            state.retire();
            return Err(error);
        }
    }
    // The source observation only follows successfully emitted refusal.
    // The existing A071 display marker may only be updated by actual closed
    // or N2134 output in the future caller, never preemptively or implicitly.
    let Some(after) = stable(&fresh, session, services) else {
        state.retire();
        return Ok(true);
    };
    if state.confirm_refusal(response, &after.profile, &after.current) {
        if refreshed {
            session.live_activity.jar_shop_published(
                after.binding.character,
                after.day,
                after.profile.revision(),
            );
        } else {
            session
                .live_activity
                .jar_shop_observe_closed(after.binding.character);
        }
    }
    Ok(true)
}

/// Exact-only branch wrapper. Take private observation state separately so
/// the existing session owner can be rechecked at the actual command.
pub(super) fn handle_refusal(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    request: &[u8],
) -> io::Result<bool> {
    let mut state = std::mem::take(&mut session.jar_quote);
    let result = try_refusal(writer, &mut state, session, services, request);
    session.jar_quote = state;
    result
}
