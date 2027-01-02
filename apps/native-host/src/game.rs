#[cfg(test)]
use crate::roster::roster_body;
use crate::{
    adventure::NativeAdventureProfile,
    auth::{ChannelHandoff, PendingLogins, normalize_mac},
    auth_http::{HostClock, SystemHostClock},
    online_delivery::{PeerEndpoint, SharedWriter},
    store::{CharacterRecord, NativeMysqlStore, StoreError},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_wire::{
    MessageKey, NativeCreation5Accepted, NativeCreation5Reply, NativeCreation5Request,
    NativeLogin1Layout, NativeLogin585Layout, NativeSelection4Request, read_native_client_packet,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[path = "game_account_cargo_delivery.rs"]
mod account_cargo_delivery;
#[path = "game_adventure_warm_peer.rs"]
mod adventure_warm_peer;
#[path = "game_airship_first_fleet.rs"]
mod airship_first_fleet_delivery;
#[path = "game_anton86.rs"]
mod anton86;
#[path = "game_hope86.rs"]
mod hope86;
pub(crate) use airship_first_fleet_delivery::{
    FormationWrite, NavigationWrite, RumorWrite, TradeWrite,
};
#[path = "game_acceleration9501.rs"]
pub(crate) mod acceleration9501_delivery;
#[path = "game_acceleration9502.rs"]
pub(crate) mod acceleration9502_delivery;
#[path = "game_acceleration9503.rs"]
pub(crate) mod acceleration9503_delivery;
#[path = "game_acceleration9507.rs"]
pub(crate) mod acceleration9507_delivery;
#[path = "game_arad_conquest_no_run_refusal.rs"]
mod arad_conquest_no_run_refusal_delivery;
#[path = "game_assault_gift.rs"]
mod assault_gift_delivery;
#[path = "game_awakening_ticket.rs"]
mod awakening_ticket_delivery;
#[path = "game_battlepass_first_page.rs"]
pub(crate) mod battlepass_first_page_delivery;
#[path = "game_classic_jar.rs"]
mod classic_jar_delivery;
#[path = "game_dark_remodel.rs"]
mod dark_remodel_delivery;
#[path = "game_elf_song_default.rs"]
mod elf_song_default_delivery;
#[path = "game_epic_choice_refusal.rs"]
mod epic_choice_refusal_delivery;
#[path = "game_expert_shop.rs"]
mod expert_shop_delivery;
#[path = "game_flower_default.rs"]
mod flower_default_delivery;
#[path = "game_forest_first_display.rs"]
pub(crate) mod forest_first_display_delivery;
#[path = "game_forest_title.rs"]
mod forest_title_delivery;
#[path = "game_fruit_welfare_first.rs"]
pub(crate) mod fruit_welfare_first_delivery;
#[path = "game_golden_capsule.rs"]
mod golden_capsule_delivery;
#[path = "game_growth_equip_ticket.rs"]
mod growth_equip_ticket_delivery;
#[path = "game_growth_gate_denial.rs"]
mod growth_gate_denial_delivery;
#[path = "game_growth_roster_designation.rs"]
pub(crate) mod growth_roster_designation_delivery;
#[path = "game_growth_welcome_first.rs"]
pub(crate) mod growth_welcome_delivery;
pub(crate) use growth_roster_designation_delivery::VerifiedPriorZeroDesignation;
#[path = "game_guild_application.rs"]
mod guild_application_delivery;
#[path = "game_guild_creation.rs"]
mod guild_creation_delivery;
#[path = "game_guild_hall.rs"]
mod guild_hall_delivery;
#[path = "game_honey_first.rs"]
mod honey_first_delivery;
#[path = "game_jar_contract.rs"]
mod jar_contract_delivery;
#[path = "game_jar_free_wood.rs"]
mod jar_free_wood_delivery;
#[path = "game_jar_gifts.rs"]
mod jar_gifts_delivery;
#[path = "game_jar_quote_refusal.rs"]
mod jar_quote_delivery;
#[path = "game_jewel_refusal.rs"]
mod jewel_refusal_delivery;
#[path = "game_knight_history_denial.rs"]
mod knight_history_delivery;
#[path = "game_live_activity.rs"]
mod live_activity_delivery;
#[path = "game_mia_boarding.rs"]
pub(crate) mod mia_boarding_delivery;
#[path = "game_miang_refusal.rs"]
mod miang_refusal_delivery;
#[path = "game_nested_selection_gift.rs"]
mod nested_selection_gift_delivery;
#[path = "game_ordinary_horn.rs"]
mod ordinary_horn_delivery;
#[path = "ordinary_quality_window.rs"]
mod ordinary_quality_window;
#[path = "game_panda.rs"]
mod panda_delivery;
#[path = "game_pixel_entry.rs"]
pub(crate) mod pixel_entry_delivery;
pub(crate) use pixel_entry_delivery::TripWrite;
#[path = "game_collection95.rs"]
pub(crate) mod collection95;
pub(crate) mod item_categories {
    pub(crate) use super::collection95::{custody_contains, story86_category};
}
#[path = "game_private_chat.rs"]
mod private_chat_delivery;
#[path = "game_random_gift.rs"]
mod random_gift_delivery;
#[path = "game_rest_registration.rs"]
mod rest_registration;
#[path = "game_role_friends.rs"]
mod role_friend_delivery;
#[path = "game_selection_gift.rs"]
mod selection_gift_delivery;
#[path = "game_title_bead.rs"]
mod title_bead_delivery;
#[path = "game_unique_avatar.rs"]
mod unique_avatar_delivery;
#[path = "game_wisdom.rs"]
mod wisdom_delivery;
#[path = "game_world_tree.rs"]
pub(crate) mod world_tree_delivery;
#[path = "game_world_tree_portal.rs"]
mod world_tree_portal_delivery;

#[derive(Clone)]
pub struct NativeGameConfig {
    pub public_address: Ipv4Addr,
    pub relay_port: u16,
    pub roster_slots: u16,
}

/// Fixed diagnostic categories for the explicit local startup preflight.
/// No underlying source/configuration error contents are reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeGamePreflightError {
    Configuration,
    StageLaunch,
    Activity,
    Operating,
    Resource,
}
impl std::fmt::Display for NativeGamePreflightError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Configuration => "native preflight: invalid game configuration",
            Self::StageLaunch => "native preflight: stage launch configuration or realm not ready",
            Self::Activity => "native preflight: invalid activity configuration",
            Self::Operating => {
                "native preflight: unsupported or unavailable operating configuration"
            }
            Self::Resource => "native preflight: required game resources unavailable",
        })
    }
}
impl std::error::Error for NativeGamePreflightError {}

fn startup_activity_schedule(
    activity_file: Option<PathBuf>,
    journey_schedule_override: Option<crate::journey_schedule::JourneySchedule>,
) -> io::Result<crate::live_activity_schedule::LiveActivitySchedule> {
    crate::skin_slot_unlock::visible_coupon_events(activity_file.as_deref()).map_err(db)?;
    let schedule = classic_jar_delivery::startup_schedule(
        crate::campaign86::k_profile(),
        activity_file.as_deref(),
        journey_schedule_override,
    );
    crate::live_activity_schedule::LiveActivitySchedule::new(activity_file, schedule)
}

fn validate_startup_config(address: SocketAddr, config: &NativeGameConfig) -> io::Result<()> {
    if !address.ip().is_loopback() || config.relay_port == 0 || config.roster_slots > 50 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "native local listener configuration",
        ));
    }
    Ok(())
}

fn validate_startup_operating(store: &NativeMysqlStore) -> io::Result<Value> {
    let operating = store.native_document("operating-settings-v1").map_err(db)?;
    let pickup_rules =
        crate::ordinary3_session::factory_pickup_rules(operating.as_ref()).map_err(db)?;
    if !pickup_rules.as_array().is_some_and(Vec::is_empty) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "native factory profile requires empty pickup rules",
        ));
    }
    Ok(pickup_rules)
}

/// Host-supplied random observations are validated by the selection engine.
/// Native client requests have no access to this dependency.
pub trait NativeAradCampaignEntropy: Send + Sync {
    fn observe(
        &self,
        snapshot: &crate::store::NativeAccountSnapshot,
        now: i64,
    ) -> Result<Option<crate::arad_progress::ObservedAradCampaignEntropy>, StoreError>;
}

/// Trusted host entropy for the original finite ordinary gift pool.
/// Client packets never contain these primitive tickets.
pub trait NativeRandomGiftEntropy: Send + Sync {
    fn observe(
        &self,
        selected: &CharacterRecord,
        body: &[u8],
        opcode: u16,
    ) -> Result<Option<Vec<i64>>, StoreError>;
}

struct NativeActivityInput {
    file: Option<PathBuf>,
    journey: Option<crate::journey_schedule::JourneySchedule>,
    arad_entropy: Option<Arc<dyn NativeAradCampaignEntropy>>,
    gift_entropy: Option<Arc<dyn NativeRandomGiftEntropy>>,
}

#[path = "game_gateway.rs"]
pub mod gateway;

pub struct NativeGameServer {
    live_services: std::sync::Weak<Services>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    peer_counter: Arc<AtomicU32>,
    activity_file: Option<PathBuf>,
    journey_schedule_override: Option<crate::journey_schedule::JourneySchedule>,
    arad_entropy: Option<Arc<dyn NativeAradCampaignEntropy>>,
    gift_entropy: Option<Arc<dyn NativeRandomGiftEntropy>>,
    peer_delivery_failures: Arc<AtomicU32>,
    #[cfg(test)]
    test_services: Arc<Services>,
}
struct Services {
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    handoff: ChannelHandoff,
    clock: Arc<dyn HostClock>,
    arad_entropy: Option<Arc<dyn NativeAradCampaignEntropy>>,
    gift_entropy: Option<Arc<dyn NativeRandomGiftEntropy>>,
    config: NativeGameConfig,
    activity_file: Option<PathBuf>,
    stop: Arc<AtomicBool>,
    online: Mutex<BTreeMap<u16, u32>>,
    peer_endpoints: Mutex<BTreeMap<u32, Arc<PeerEndpoint>>>,
    town_presence: Mutex<crate::town_presence::TownPresence>,
    guild_invitations: Mutex<guild_application_delivery::Invitations>,
    guild_circle_attempts: Mutex<guild_application_delivery::CircleAttempts>,
    peer_delivery_failures: Arc<AtomicU32>,
    /// The original dispatcher serializes commands across all game sessions.
    command_gate: Mutex<()>,
    party_sessions: party_dungeon::Sessions,
    anton_resumes: anton86::Resumes,
    /// One source GameServer owns one auction cache across every connection.
    auction: Mutex<Option<crate::store::JourneyDocument>>,
    pending_mail_headers: Mutex<BTreeSet<(u16, String)>>,
    /// Fixed factory profile, validated before the listener accepts clients.
    pickup_rules: Value,
    journey_schedule: crate::live_activity_schedule::LiveActivitySchedule,
    /// The native listener currently admits only the ordinary channel.
    town_resume: &'static crate::town_movement::resume::TownResumeCatalog,
}
struct PeerOwnership<'a> {
    services: &'a Services,
    endpoint: Arc<PeerEndpoint>,
    peer: u32,
}
impl PeerOwnership<'_> {
    fn retire(&self) {
        self.endpoint.retire();
        // Match recipient lookup lock order; startup failures can retire
        // before ever taking the global command gate.
        if let Ok(mut online) = self.services.online.lock()
            && let Ok(mut endpoints) = self.services.peer_endpoints.lock()
            && endpoints
                .get(&self.peer)
                .is_some_and(|current| Arc::ptr_eq(current, &self.endpoint))
        {
            endpoints.remove(&self.peer);
            online.retain(|_, peer| *peer != self.peer);
        }
    }
}
impl Drop for PeerOwnership<'_> {
    fn drop(&mut self) {
        self.retire();
    }
}
impl NativeGameServer {
    /// Run the same local game configuration and resource checks as
    /// startup, without accepting connections or starting services.
    pub fn preflight_local_startup(
        store: &NativeMysqlStore,
        address: SocketAddr,
        config: &NativeGameConfig,
        activity_file: Option<PathBuf>,
    ) -> Result<(), NativeGamePreflightError> {
        store
            .launch_config()
            .require_live_startup_ready()
            .map_err(|_| NativeGamePreflightError::StageLaunch)?;
        store
            .check_launch_realm_consistency()
            .map_err(|_| NativeGamePreflightError::StageLaunch)?;
        startup_activity_schedule(activity_file, None)
            .map_err(|_| NativeGamePreflightError::Activity)?;
        validate_startup_config(address, config)
            .map_err(|_| NativeGamePreflightError::Configuration)?;
        validate_startup_operating(store).map_err(|_| NativeGamePreflightError::Operating)?;
        crate::town_movement::resume::TownResumeCatalog::pinned()
            .map_err(|_| NativeGamePreflightError::Resource)?;
        Ok(())
    }

    pub fn peer_delivery_failures(&self) -> u32 {
        self.peer_delivery_failures.load(Ordering::Acquire)
    }
    /// Observe original online ownership without changing login or selection.
    pub fn is_online(&self, character: u16) -> Result<bool, StoreError> {
        let Some(services) = self.live_services.upgrade() else {
            return Ok(false);
        };
        let online = services
            .online
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        Ok(online.contains_key(&character))
    }
    pub fn start(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
    ) -> io::Result<Self> {
        Self::start_with_clock(listener, store, pending, config, Arc::new(SystemHostClock))
    }
    pub fn start_with_clock(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
    ) -> io::Result<Self> {
        Self::start_with_clock_and_activity_file(listener, store, pending, config, clock, None)
    }

    /// Supply trusted random primitives while retaining the ordinary engine.
    /// Other constructors keep the existing system-random behavior.
    pub fn start_with_clock_and_arad_entropy(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
        entropy: Arc<dyn NativeAradCampaignEntropy>,
    ) -> io::Result<Self> {
        Self::start_with_counter(
            gateway::Source::Local(listener),
            store,
            pending,
            config,
            clock,
            Arc::new(AtomicU32::new(0)),
            NativeActivityInput {
                file: None,
                journey: None,
                arad_entropy: Some(entropy),
                gift_entropy: None,
            },
        )
    }

    /// Optional trusted gift ticket provider, alongside the existing campaign
    /// source. Other constructors retain system random gifts.
    pub fn start_with_clock_and_gift_entropy(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
        arad: Option<Arc<dyn NativeAradCampaignEntropy>>,
        gift: Arc<dyn NativeRandomGiftEntropy>,
    ) -> io::Result<Self> {
        Self::start_with_counter(
            gateway::Source::Local(listener),
            store,
            pending,
            config,
            clock,
            Arc::new(AtomicU32::new(0)),
            NativeActivityInput {
                file: None,
                journey: None,
                arad_entropy: arad,
                gift_entropy: Some(gift),
            },
        )
    }

    /// Combine trusted time, activity configuration and random primitives.
    pub fn start_with_clock_and_activity_file_and_arad_entropy(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
        activity_file: Option<PathBuf>,
        entropy: Arc<dyn NativeAradCampaignEntropy>,
    ) -> io::Result<Self> {
        Self::start_with_counter(
            gateway::Source::Local(listener),
            store,
            pending,
            config,
            clock,
            Arc::new(AtomicU32::new(0)),
            NativeActivityInput {
                file: activity_file,
                journey: None,
                arad_entropy: Some(entropy),
                gift_entropy: None,
            },
        )
    }

    /// Explicit source-compatible activity switch file; absence is disabled.
    pub fn start_with_clock_and_activity_file(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
        activity_file: Option<PathBuf>,
    ) -> io::Result<Self> {
        Self::start_with_counter(
            gateway::Source::Local(listener),
            store,
            pending,
            config,
            clock,
            Arc::new(AtomicU32::new(0)),
            NativeActivityInput {
                file: activity_file,
                journey: None,
                arad_entropy: None,
                gift_entropy: None,
            },
        )
    }

    pub fn start_with_journey_schedule(
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
        schedule: crate::journey_schedule::JourneySchedule,
    ) -> io::Result<Self> {
        Self::start_with_counter(
            gateway::Source::Local(listener),
            store,
            pending,
            config,
            clock,
            Arc::new(AtomicU32::new(0)),
            NativeActivityInput {
                file: None,
                journey: Some(schedule),
                arad_entropy: None,
                gift_entropy: None,
            },
        )
    }

    /// Restart the same logical instance with its peer cursor and activity configuration.
    pub fn restart_with_clock(
        mut self,
        listener: TcpListener,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
    ) -> io::Result<Self> {
        self.shutdown();
        Self::start_with_counter(
            gateway::Source::Local(listener),
            store,
            pending,
            config,
            clock,
            Arc::clone(&self.peer_counter),
            NativeActivityInput {
                file: self.activity_file.clone(),
                journey: self.journey_schedule_override.clone(),
                arad_entropy: self.arad_entropy.clone(),
                gift_entropy: self.gift_entropy.clone(),
            },
        )
    }

    fn start_with_counter(
        listener: gateway::Source,
        store: Arc<NativeMysqlStore>,
        pending: Arc<PendingLogins>,
        config: NativeGameConfig,
        clock: Arc<dyn HostClock>,
        peer_counter: Arc<AtomicU32>,
        activity: NativeActivityInput,
    ) -> io::Result<Self> {
        store
            .launch_config()
            .require_live_startup_ready()
            .map_err(|_| io::Error::other("native staged launch runtime not yet ready"))?;
        store.check_launch_realm_consistency().map_err(|_| {
            io::Error::other("native stage launch realm inconsistent or unavailable")
        })?;
        let NativeActivityInput {
            file: activity_file,
            journey: journey_schedule_override,
            arad_entropy,
            gift_entropy,
        } = activity;
        let journey_schedule =
            startup_activity_schedule(activity_file.clone(), journey_schedule_override.clone())?;
        listener.prepare(&config)?;
        let pickup_rules = validate_startup_operating(&store)?;
        let town_resume = crate::town_movement::resume::TownResumeCatalog::pinned().map_err(db)?;
        let stop = Arc::new(AtomicBool::new(false));
        let peer_delivery_failures = Arc::new(AtomicU32::new(0));
        let services = Arc::new(Services {
            store,
            pending,
            handoff: ChannelHandoff::default(),
            clock,
            arad_entropy: arad_entropy.clone(),
            gift_entropy: gift_entropy.clone(),
            config,
            activity_file: activity_file.clone(),
            stop: Arc::clone(&stop),
            online: Mutex::new(BTreeMap::new()),
            peer_endpoints: Mutex::new(BTreeMap::new()),
            town_presence: Mutex::new(crate::town_presence::TownPresence::default()),
            guild_invitations: Mutex::new(guild_application_delivery::Invitations::default()),
            guild_circle_attempts: Mutex::new(guild_application_delivery::CircleAttempts::default()),
            peer_delivery_failures: Arc::clone(&peer_delivery_failures),
            command_gate: Mutex::new(()),
            party_sessions: Default::default(),
            anton_resumes: Default::default(),
            auction: Mutex::new(None),
            pending_mail_headers: Mutex::new(BTreeSet::new()),
            pickup_rules,
            journey_schedule,
            town_resume,
        });
        #[cfg(test)]
        let test_services = Arc::clone(&services);
        let live_services = Arc::downgrade(&services);
        let peers = Arc::clone(&peer_counter);
        let handle = thread::spawn(move || {
            let mut clients = Vec::new();
            while !services.stop.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, authenticated)) => {
                        clients.retain(|h: &JoinHandle<()>| !h.is_finished());
                        if clients.len() >= 64 {
                            continue;
                        }
                        let peer = peers.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
                        let shared = Arc::clone(&services);
                        clients.push(thread::spawn(move || {
                            let _ = connection(stream, peer, &shared, authenticated);
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
            for client in clients {
                let _ = client.join();
            }
        });
        Ok(Self {
            live_services,
            stop,
            thread: Some(handle),
            peer_counter,
            activity_file,
            journey_schedule_override,
            arad_entropy,
            gift_entropy,
            peer_delivery_failures,
            #[cfg(test)]
            test_services,
        })
    }
    pub fn stop(mut self) {
        self.shutdown();
    }
    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
impl Drop for NativeGameServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[path = "game_party_dungeon.rs"]
mod party_dungeon;

struct Session {
    ordinary_run: Option<Arc<party_dungeon::Run>>,
    solo_death: Option<crate::tutorial_life::SoloDeath>,
    anton86: Option<anton86::Trial>,
    hope86: Option<hope86::Run>,
    anton_channel: bool,
    peer: u32,
    account: Option<String>,
    verified_mac: Option<String>,
    channel_reconnect: bool,
    rejected: bool,
    list_due: Option<u64>,
    options_sent: bool,
    adventure_sent: bool,
    adventure_group: String,
    pending_adventure_name: Option<crate::adventure_name::Intent>,
    roster: Vec<CharacterRecord>,
    roster_authority: BTreeMap<u16, crate::selection_session::RequestedRoster>,
    selected: Option<CharacterRecord>,
    selected_resume_view: Option<crate::town_movement::resume::SelectedResumeView>,
    journey_shown: Option<crate::journey::JourneyView>,
    weekly_clock: Option<crate::weekly_attendance::WeekClock>,
    live_activity: crate::live_activity_schedule::ActivitySession,
    panda: panda_delivery::State,
    assault_attachment: assault_gift_delivery::AttachmentState,
    weekly_mission_lifecycle: crate::weekly_mission_default_lifecycle::WeeklyDefaultLifecycle,
    weekly_mission_selection: Option<(u16, crate::journey_schedule::JourneySchedule)>,
    world_tree: world_tree_delivery::State,
    pixel_entry: pixel_entry_delivery::State,
    miang_refusal: miang_refusal_delivery::State,
    epic_choice_refusal: epic_choice_refusal_delivery::State,
    knight_history: knight_history_delivery::State,
    elf_song_default: elf_song_default_delivery::State,
    airship_first_fleet: airship_first_fleet_delivery::State,
    jewel_refusal: jewel_refusal_delivery::State,
    world_tree_portal: world_tree_portal_delivery::State,
    forest_first_display: forest_first_display_delivery::State,
    battlepass_first_page: battlepass_first_page_delivery::State,
    jar_quote: jar_quote_delivery::State,
    honey_first: honey_first_delivery::State,
    fruit_welfare: fruit_welfare_first_delivery::State,
    flower_default: flower_default_delivery::State,
    jar_free_wood: jar_free_wood_delivery::State,
    growth_roster_designation: growth_roster_designation_delivery::State,
    growth_welcome_pending: Option<crate::growth_welcome_first::admission::Admission>,
    growth_lv2_confirmation: Option<growth_welcome_delivery::ConfirmationOrigin>,
    acceleration9501: Option<acceleration9501_delivery::Run9501>,
    returned9501: Option<acceleration9501_delivery::Returned9501>,
    acceleration9507: Option<acceleration9507_delivery::Run9507>,
    acceleration9502: Option<acceleration9502_delivery::Run9502>,
    returned9502: Option<acceleration9502_delivery::Returned9502>,
    acceleration9503: Option<acceleration9503_delivery::Run9503>,
    returned9503: Option<acceleration9503_delivery::reward::Returned9503>,
    returned9507: Option<acceleration9507_delivery::Returned9507>,
    growth_welcome_return_pending: Option<growth_roster_designation_delivery::ReturnedWelcome>,
    // Delivery marker from a genuinely completed staged C4, not an
    // activity entry permission. Consumed before this dispatch ends.
    destiny_default_selection: Option<u16>,
    journey_sample: Option<(u16, i64, i64)>,
    title_stay: Option<TownTitleStay>,
    arad_refresh_at: i64,
    arad_region: u8,
    entry_quest_pending: bool,
    /// Source sets this only after the real TownBurst switch replay succeeds.
    town_login_ready_since: Option<i64>,
    guild_circles: Value,
    guild_creation: crate::guild::create::Intent,
    guild_grade_receipts: guild_application_delivery::GradeReceipts,
    guild_paid_envelope: Option<crate::guild::envelope_send::PaidEnvelope>,
    guild_hall_trip: Option<guild_hall_delivery::Trip>,
    room_runtime: crate::room_loading::RoomRuntime,
    scene_guild: u32,
    scene_circle: u32,
    completion_projection_character: Option<u16>,
    endpoint: Arc<PeerEndpoint>,
    owner_snapshot: Option<crate::store::NativeAccountSnapshot>,
    rest_cache: Option<crate::town_rest::TownRestCache>,
    purify_ready_at: BTreeMap<i64, i64>,
    ordinary_recovery_ready: BTreeMap<i64, i64>,
    paid_skill_cubes: Option<crate::event_skill::Receipt>,
    previous_event_skill: Option<crate::event_skill::Previous>,
    recent_emotes: Vec<i32>,
    last_chat_tick: Option<i64>,
    last_ordinary_horn: Option<(u16, i32, String, i64)>,
    friend_presence: Option<u16>,
    rename_replay: Option<crate::character_rename::Replay>,
    order_replay: Option<crate::character_order::Replay>,
    terranium_window: Option<crate::terranium_sale::Window>,
    epic_catalog_receipts: crate::epic_catalog::Receipts,
    epic_liquid_receipts: crate::epic_catalog::Receipts,
    epic_target_receipts: crate::epic_catalog::Receipts,
    classic_clock: crate::classic_jar::transport::Clock,
    last_ticket_use_millis: Option<i64>,
    last_airship_use: Option<(u16, i64)>,
    growth_ticket_post: Option<(CharacterRecord, u16)>,
    battle_pass_view: Option<crate::growth_equip_ticket::pass::ViewMarker>,
}
impl Session {
    /// Retain the source's logical fixed-material view alongside the physical
    /// rows used by existing native storage entry points. Invalid/unverified
    /// views retain the legacy admission guard instead of inventing a token.
    fn adopt_roster_snapshot(&mut self, snapshot: &crate::store::NativeAccountSnapshot) {
        self.roster = snapshot.characters.clone();
        self.roster_authority = self
            .roster
            .iter()
            .filter_map(|row| {
                crate::selection_session::RequestedRoster::from_physical(snapshot, row)
                    .ok()
                    .map(|view| (row.id, view))
            })
            .collect();
    }
}
/// A connection owns this monotonic sample; no disconnected duration or persisted
/// wall-clock timestamps can earn the title objective.
struct TownTitleStay {
    character: u16,
    account: String,
    started: i64,
    credited: bool,
}

struct DispatchPost {
    opcode: u16,
    body: Vec<u8>,
    now: u64,
    fatigue_before: Option<CharacterRecord>,
    adventure_before: Option<u16>,
}

fn registered_rest_ids(session: &Session, services: &Services) -> io::Result<Vec<u16>> {
    rest_registration::owned_ids(
        &services.online,
        &services.peer_endpoints,
        session.peer,
        &session.endpoint,
    )
}

fn leave_rest_ids(session: &mut Session, services: &Services, ids: &[u16]) -> io::Result<()> {
    leave_rest_ids_with_revision(session, services, ids, true)
}

fn leave_rest_ids_with_revision(
    session: &mut Session,
    services: &Services,
    ids: &[u16],
    selected_revision_current: bool,
) -> io::Result<()> {
    let Some(owner) = session.account.clone() else {
        return Ok(());
    };
    for &id in ids {
        let tick = services.clock.monotonic_millis()?;
        let context = crate::town_rest::TownRestContext {
            phase: &session.room_runtime.phase,
            current_owner: true,
            clock: crate::town_rest::TownRestClock {
                current_tick: tick,
                reset_tick: tick,
            },
            now: (services.clock.unix_millis()? / 1000) as i64,
            store_ok: true,
        };
        if let Some(step) = crate::town_rest_session::leave_registered_with_revision(
            &services.store,
            &owner,
            id,
            &mut session.selected,
            &mut session.rest_cache,
            &context,
            selected_revision_current,
        )
        .map_err(db)?
            && let Some(snapshot) = step.snapshot
        {
            session.adopt_roster_snapshot(&snapshot);
            session.owner_snapshot = Some(snapshot);
        }
    }
    Ok(())
}

fn observe_full_rest_profile(
    session: &mut Session,
    services: &Services,
    packet: &crate::town_entry::EntryPacket,
) -> io::Result<()> {
    if packet.class == 0 && packet.opcode == 2 && packet.body.first() == Some(&1) {
        session.rest_cache = crate::town_rest_session::profile(
            session.selected.as_ref(),
            &session.room_runtime.phase,
            session.rest_cache.as_ref(),
            services.clock.monotonic_millis()?,
            true,
        )
        .map_err(db)?;
    }
    Ok(())
}
fn observe_peer_rest_profile(session: &mut Session, services: &Services) -> io::Result<()> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    if let Some(group) = session
        .endpoint
        .take_adventure_group(&row.account_id, row.id)
        .map_err(db)?
    {
        session.adventure_group = group;
    }
    if current_town_owner(session, services)?
        && let Some(tick) = session
            .endpoint
            .take_rest_profile(&row.account_id, row.id)
            .map_err(db)?
    {
        session.rest_cache = crate::town_rest_session::profile(
            Some(row),
            &session.room_runtime.phase,
            session.rest_cache.as_ref(),
            tick,
            true,
        )
        .map_err(db)?;
    }
    Ok(())
}

fn run_town_rest(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    operation: crate::store::TownRestOperation<'_>,
    now: u64,
) -> io::Result<()> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let current_owner = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?
        .get(&row.id)
        == Some(&session.peer);
    if !current_owner {
        return Ok(());
    }
    let snapshot = session
        .owner_snapshot
        .as_ref()
        .ok_or_else(|| io::Error::other("missing selected owner snapshot"))?;
    let tick = services.clock.monotonic_millis()?;
    let context = crate::town_rest::TownRestContext {
        phase: &session.room_runtime.phase,
        current_owner,
        clock: crate::town_rest::TownRestClock {
            current_tick: tick,
            reset_tick: tick,
        },
        now: (now / 1000) as i64,
        store_ok: true,
    };
    let mut step = crate::town_rest_session::prepare_step(
        &services.store,
        snapshot,
        row,
        session.rest_cache.as_ref(),
        operation,
        &context,
    )
    .map_err(db)?;
    step.before_publish(services.clock.monotonic_millis()?);
    let publication_cache = step
        .cache_at_send(row, session.rest_cache.as_ref(), operation, &context)
        .map_err(db)?;
    session.selected = Some(step.character.clone());
    if let Some(snapshot) = step.snapshot.take() {
        session.adopt_roster_snapshot(&snapshot);
        session.owner_snapshot = Some(snapshot);
    }
    session.rest_cache = publication_cache;
    for packet in std::mem::take(&mut step.packets) {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    step.after_publish(services.clock.monotonic_millis()?);
    session.rest_cache = step.cache;
    Ok(())
}

fn refresh_completion_projection(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    now: i64,
) -> io::Result<()> {
    if !matches!(opcode, 1715 | 485 | 29 | 31) || session.room_runtime.phase != "Town" {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref().filter(|row| {
        session.account.as_deref() == Some(row.account_id.as_str())
            && session.completion_projection_character != Some(row.id)
    }) else {
        return Ok(());
    };
    let id = row.id;
    let guild = (session.scene_guild, session.scene_circle);
    let result = services
        .store
        .prepare_completion_projection(row, now, guild);
    let result = match result {
        Err(StoreError::RevisionConflict) => {
            let fresh = services
                .store
                .characters(&row.account_id)
                .map_err(db)?
                .into_iter()
                .find(|current| current.id == id);
            let Some(fresh) = fresh else {
                return Ok(());
            };
            services
                .store
                .prepare_completion_projection(&fresh, now, guild)
        }
        other => other,
    };
    match result {
        Ok(prepared) if prepared.packets.is_empty() => {
            // Source stage-zero/no-slot-events path marks only the character.
            // It must not refresh a stale selected fixed view.
            session.completion_projection_character = Some(id);
        }
        Ok(prepared) => {
            session.room_runtime.accepted_quests =
                crate::quests::accepted_ids(&prepared.character.state().map_err(db)?)
                    .map_err(db)?;
            session.selected = Some(prepared.character);
            session.owner_snapshot = Some(prepared.snapshot.clone());
            session.adopt_roster_snapshot(&prepared.snapshot);
            for packet in prepared.packets {
                observe_full_rest_profile(session, services, &packet)?;
                writer.write_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )?;
            }
            session.completion_projection_character = Some(id);
        }
        // Source leaves the projection pending when its character commit
        // fails; the incoming command still receives its ordinary response.
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {}
        Err(error) => return Err(db(error)),
    }
    Ok(())
}
fn db(error: StoreError) -> io::Error {
    io::Error::other(error)
}
fn profile() -> io::Result<VerifiedNativeNameProfile> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "national text profile"))
}
fn send(writer: &mut SharedWriter, class: u8, opcode: u16, body: &[u8]) -> io::Result<()> {
    writer.write_packet(MessageKey { class, opcode }, body, false)
}
fn send_c1(writer: &mut SharedWriter, class: u8, opcode: u16, body: &[u8]) -> io::Result<()> {
    writer.write_c1_packet(MessageKey { class, opcode }, body, false)
}
pub fn login_body(peer: u32, config: &NativeGameConfig) -> Vec<u8> {
    let mut body = vec![1, 1, 1, 22, 1];
    body.extend(peer.to_le_bytes());
    let address = config.public_address.to_string();
    body.extend((address.len() as u32).to_le_bytes());
    body.extend(address.as_bytes());
    body.extend(u32::from(config.relay_port).to_le_bytes());
    body.extend(0u32.to_le_bytes());
    body.extend([0, 0, 1, 1]);
    body.extend([0; 20]);
    body
}
fn complete_entry_quest_sync(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if session.entry_quest_pending
        && session.room_runtime.phase == "Town"
        && let Some(row) = session.selected.as_ref()
    {
        let catalog = crate::quests::NativeQuestCatalog::pinned().map_err(db)?;
        let events = BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        let snapshot = services
            .store
            .account_snapshot(&row.account_id)
            .map_err(db)?;
        let quest_row =
            crate::inventory::runtime_row(&snapshot, row, (now / 1000) as i64).map_err(db)?;
        let view = catalog.entry_view(&quest_row, &environment).map_err(db)?;
        let progress = crate::quest_progress::NativeQuestProgressView::new(
            &quest_row,
            catalog,
            crate::quest_progress::NativeQuestProgressCatalog::pinned().map_err(db)?,
            (now / 1000) as i64,
        )
        .map_err(db)?;
        send(writer, 0, 561, &progress.active561().map_err(db)?)?;
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 342,
            },
            &catalog.completed342_body(row).map_err(db)?,
            true,
        )?;
        send(writer, 0, 21, view.available_quest21())?;
        let mut story = crate::town_entry::EntryPacket {
            class: 0,
            opcode: 1370,
            body: u32::from(row.level).to_le_bytes().to_vec(),
            compressed: false,
        };
        crate::character_options::project_stored_story_packet(
            &services.store,
            Some(row),
            &mut story,
        )
        .map_err(db)?;
        send(writer, 0, 1370, &story.body)?;
        session.entry_quest_pending = false;
        // Restore all twelve source views, selected theme last.
        if let Some(view) = crate::collect_box::BoxView::read(row, &snapshot.globals).map_err(db)? {
            for body in view.restore() {
                send(writer, 0, 1018, &body)?;
            }
        } else {
            for short in [false, true] {
                send(
                    writer,
                    0,
                    488,
                    &crate::town_entry::activity_body("收集箱记录需要核对，已保留原物品。", short)
                        .map_err(db)?,
                )?;
            }
        }
        classic_jar_delivery::remind(writer, session, services)?;
        live_activity_delivery::publish_golden_dust(writer, session, services, now)?;
        live_activity_delivery::publish_assault_gift(writer, session, services, now)?;
    }
    Ok(())
}

fn send_points_wallet(writer: &mut SharedWriter, row: Option<&CharacterRecord>) -> io::Result<()> {
    if crate::campaign86::s_profile() {
        let points = match row {
            Some(r) => crate::growth_points::balance(&r.state().map_err(db)?).map_err(db)?,
            None => 0,
        };
        writer.set_growth_points(points);
    }
    send(writer, 0, 53, &close_shop_cera(row))
}
fn close_shop_cera(row: Option<&CharacterRecord>) -> [u8; 13] {
    let amount = row
        .and_then(|row| row.state().ok())
        .and_then(|state| state.get("cera").and_then(Value::as_i64))
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
        .max(0) as u32;
    let mut body = [0u8; 13];
    body[0] = 1;
    body[1..5].copy_from_slice(&amount.to_le_bytes());
    body
}

fn retry(writer: &mut SharedWriter, session: &mut Session) -> io::Result<()> {
    session.list_due = Some(0);
    send(writer, 1, 8, &[0, 1, 0])?;
    let text = profile()?
        .encode_text("未能确认本次登录，请退出游戏后在启动器重新点击“开始游戏”。")
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "login message"))?;
    for kind in [2, 3] {
        let mut body = vec![kind];
        body.extend((text.len() as u32).to_le_bytes());
        body.extend(&text);
        send(writer, 0, 488, &body)?;
    }
    Ok(())
}
fn finish_town_appearance(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if crate::town_login_ready::begin(
        &mut session.town_login_ready_since,
        session.selected.is_some(),
        &session.room_runtime.phase,
        session.room_runtime.town_avatar_refresh_pending,
        opcode,
    ) {
        // Source clears the marker before every lazy getter and send. Do not
        // require CurrentPlayer, infer a marker, or normalize Selected here.
        let row = session.selected.clone().expect("eligible first TownReady");
        let current = (services.clock.unix_millis()? / 1000) as i64;
        return crate::town_login_ready::publish(
            &row,
            current,
            |detail| initial_town_ready_actor(session, services, &row, detail),
            || {
                let now = (services
                    .clock
                    .unix_millis()
                    .map_err(|_| StoreError::Unavailable)?
                    / 1000) as i64;
                let globals = services.store.world_globals()?;
                let growth = crate::premium_state::PremiumView::read(&globals, &row.account_id)?
                    .active(22, now);
                crate::skill_switch_projection::active_switch(&row, now, growth)
            },
            |packet| {
                writer
                    .write_c1_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)
            },
        )
        .map_err(db);
    }
    poll_town_door(writer, session, services, now)?;
    if !crate::town_return_ready::begin(
        &mut session.town_login_ready_since,
        session.selected.is_some(),
        &session.room_runtime.phase,
        session.room_runtime.town_avatar_refresh_pending,
        session.room_runtime.need_town_avatar_resend,
        opcode,
        body,
    ) {
        return Ok(());
    }
    let row = session.selected.clone().expect("eligible return TownReady");
    let current = (services.clock.unix_millis()? / 1000) as i64;
    crate::town_return_ready::publish(
        &row,
        current,
        |detail| initial_town_ready_actor(session, services, &row, detail),
        || crate::town_return_ready::gauge(&services.store.world_globals()?, &row.account_id),
        || {
            let now = (services
                .clock
                .unix_millis()
                .map_err(|_| StoreError::Unavailable)?
                / 1000) as i64;
            let globals = services.store.world_globals()?;
            let growth =
                crate::premium_state::PremiumView::read(&globals, &row.account_id)?.active(22, now);
            crate::skill_switch_projection::active_switch(&row, now, growth)
        },
        |packet| {
            writer
                .write_c1_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
                .map_err(|_| StoreError::Unavailable)
        },
    )
    .map_err(db)?;
    session.room_runtime.town_avatar_refresh_pending = false;
    session.room_runtime.need_town_avatar_resend = false;
    Ok(())
}

fn initial_town_ready_actor(
    session: &mut Session,
    services: &Services,
    row: &CharacterRecord,
    detail: bool,
) -> Result<Vec<u8>, StoreError> {
    let now = (services
        .clock
        .unix_millis()
        .map_err(|_| StoreError::Unavailable)?
        / 1000) as i64;
    let snapshot = services.store.account_snapshot(&row.account_id)?;
    let adventure = NativeAdventureProfile::from_snapshot(&snapshot, now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let context = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &session.adventure_group,
        adventure_level: if session.account.as_deref() == Some(row.account_id.as_str()) {
            adventure.level
        } else {
            0
        },
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: session.scene_guild,
        guild_group: session.scene_circle,
    };
    let mut body = if detail {
        crate::entry_actor::detailed_actor(row, &context, true, now)?
    } else {
        crate::entry_actor::scene_actor(row, &context, now)?
    };
    if detail {
        session.rest_cache = crate::town_rest_session::profile(
            Some(row),
            &session.room_runtime.phase,
            session.rest_cache.as_ref(),
            services
                .clock
                .monotonic_millis()
                .map_err(|_| StoreError::Unavailable)?,
            !body.is_empty(),
        )?;
    } else if let Some(binding) = session.endpoint.binding()? {
        let (action, kind) = session.endpoint.beast_appearance(&binding, row, now)?;
        body[136] = action;
        body[137] = kind;
    }
    crate::craft::NativeCraftView::read(&row.state()?)?.project_packet(0, 2, &mut body)?;
    Ok(body)
}

fn town_switch_boundary(packet: &crate::town_entry::EntryPacket) -> bool {
    packet.class == 0 && packet.opcode == 183 && packet.body == [1, 0]
}

fn cached_adventure_group(
    snapshot: &crate::store::NativeAccountSnapshot,
) -> Result<String, StoreError> {
    snapshot
        .globals
        .get("AdventureGroups")
        .and_then(|names| names.get(&snapshot.account.id))
        .map_or(Some(""), Value::as_str)
        .map(str::to_owned)
        .ok_or(StoreError::InvalidRecord)
}

fn publish_town_login_switch(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    session.room_runtime.phase = "Town".to_owned();
    let row = session
        .selected
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let now = (services.clock.unix_millis()? / 1000) as i64;
    let globals = services.store.world_globals().map_err(db)?;
    let growth = crate::premium_state::PremiumView::read(&globals, &row.account_id)
        .map_err(db)?
        .active(22, now);
    let active = crate::skill_switch_projection::active_switch(row, now, growth).map_err(db)?;
    for packet in crate::skill_switch_c1::inventory_packets(&active) {
        writer.write_c1_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    let mut send_failure = None;
    let replay = crate::bag_protection_replay::replay::<StoreError>(&row.state_json, |packet| {
        writer
            .write_c1_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
            .map_err(|error| {
                send_failure = Some(error);
                StoreError::Unavailable
            })
    });
    if let Some(error) = send_failure {
        return Err(error);
    }
    replay.map_err(db)?;
    for pin in crate::bag_protection::cargo_pins(row, now)
        .map_err(db)?
        .into_iter()
        .chain(crate::avatar_sort::pins(row).map_err(db)?)
    {
        writer.write_c1_packet(
            MessageKey {
                class: pin.class,
                opcode: pin.opcode,
            },
            &pin.body,
            pin.compressed,
        )?;
    }
    session.room_runtime.town_avatar_refresh_pending = false;
    session.town_login_ready_since = Some(services.clock.monotonic_millis()?);
    Ok(())
}

fn current_town_owner(session: &Session, services: &Services) -> io::Result<bool> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    Ok(session.account.as_deref() == Some(row.account_id.as_str())
        && services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?
            .get(&row.id)
            == Some(&session.peer))
}

// F127: a C19 failure plus a prepared row on these deposit routes is the
// existing count-mismatch read-only resync, not a committed transfer. Use
// the original list-36/37 normalization, never a withdrawal/swap or another
// command's prepared result. The planner remains the sole admission source.
fn rejected_deposit_resync_destination(
    body: &[u8],
    prepared: bool,
    packets: &[crate::town_entry::EntryPacket],
) -> Option<u8> {
    if !prepared
        || body.len() != 28
        || !matches!(body[0], 0 | 36 | 37)
        || !matches!(body[11], 2 | 12)
        || !packets
            .first()
            .is_some_and(|p| p.class == 1 && p.opcode == 19 && p.body.first() == Some(&0))
    {
        return None;
    }
    Some(body[11])
}

fn resync_selected_matches(
    phase: &str,
    owner: Option<&str>,
    selected: Option<&CharacterRecord>,
    fresh: &CharacterRecord,
    exact: bool,
) -> bool {
    phase == "Town"
        && owner == Some(fresh.account_id.as_str())
        && selected.is_some_and(|row| {
            row.id == fresh.id && row.account_id == fresh.account_id && (!exact || row == fresh)
        })
}

fn resync_same_durable_row(
    before: &crate::store::NativeAccountSnapshot,
    fresh: &CharacterRecord,
    latest: &crate::store::NativeAccountSnapshot,
) -> bool {
    if before.account.id != fresh.account_id
        || latest.account.id != fresh.account_id
        || !before.characters.iter().any(|row| row == fresh)
        || !latest.characters.iter().any(|row| row == fresh)
    {
        return false;
    }
    // C# FindCharacter also includes the source's logical fixed-material
    // view/token. Compare that view without requiring unrelated world or
    // sibling revisions to remain unchanged.
    let Ok(old) = crate::selection_session::RequestedRoster::from_physical(before, fresh) else {
        return false;
    };
    let Ok(new) = crate::selection_session::RequestedRoster::from_physical(latest, fresh) else {
        return false;
    };
    old.row == new.row && old.fixed_revision == new.fixed_revision
}

fn fresh_resync_snapshot(
    session: &Session,
    services: &Services,
    saved: &crate::store::PreparedSessionCommand,
    exact: bool,
) -> io::Result<Option<crate::store::NativeAccountSnapshot>> {
    let selected_matches = || {
        resync_selected_matches(
            &session.room_runtime.phase,
            session.account.as_deref(),
            session.selected.as_ref(),
            &saved.character,
            exact,
        )
    };
    if !selected_matches() || !current_town_owner(session, services)? {
        return Ok(None);
    }
    let Ok(latest) = services.store.account_snapshot(&saved.character.account_id) else {
        // A fresh read failure is not permission to publish a stale view.
        return Ok(None);
    };
    if !resync_same_durable_row(&saved.snapshot, &saved.character, &latest)
        || !selected_matches()
        || !current_town_owner(session, services)?
    {
        return Ok(None);
    }
    Ok(Some(latest))
}

struct RejectedCargoPublication<'a> {
    body: &'a [u8],
    saved: Option<&'a crate::store::PreparedSessionCommand>,
    packets: &'a [crate::town_entry::EntryPacket],
    source_aware: bool,
    publication_failure: Option<StoreError>,
    now: i64,
}

/// The existing planner proved a read-only oversized deposit mismatch.
/// Source publishes the failure ACK first, adopts the fresh same-owner row
/// only while current, sends main N13 (and its existing protection replay),
/// then revalidates before personal/account cargo N13. No transaction,
/// retry, shared broadcast, eligibility change or asset permission here.
fn publish_rejected_deposit_resync(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    publication: RejectedCargoPublication<'_>,
) -> io::Result<bool> {
    let RejectedCargoPublication {
        body,
        saved,
        packets,
        source_aware,
        publication_failure,
        now,
    } = publication;
    let Some(destination) = rejected_deposit_resync_destination(body, saved.is_some(), packets)
    else {
        return Ok(false);
    };
    let saved = saved.expect("prepared mismatch view");
    let first = &packets[0];
    writer.write_packet(
        MessageKey {
            class: first.class,
            opcode: first.opcode,
        },
        &first.body,
        first.compressed,
    )?;
    if fresh_resync_snapshot(session, services, saved, false)?.is_none() {
        return Ok(true);
    }
    if source_aware {
        crate::gold_contract_purchase::adopt_current_cache(
            &saved.snapshot,
            &saved.character,
            &mut session.roster,
            &mut session.roster_authority,
        )
        .map_err(db)?;
        session.room_runtime.accepted_quests =
            crate::quests::accepted_ids(&saved.character.state().map_err(db)?).map_err(db)?;
    } else {
        session.adopt_roster_snapshot(&saved.snapshot);
    }
    session.selected = Some(saved.character.clone());
    session.owner_snapshot = Some(saved.snapshot.clone());

    // The planner may have a valid main-only prefix if its later getter
    // failed; preserve that original prefix and error for a current owner.
    if let Some(main) = packets.get(1) {
        if !(main.class == 0 && main.opcode == 13 && main.body.first() == Some(&0)) {
            return Ok(true);
        }
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 13,
            },
            &main.body,
            main.compressed,
        )?;
        if source_aware {
            replay_custody_main(
                writer,
                session,
                crate::custody_replay::Route::Storage,
                false,
                main,
            )?;
        }
        let Some(latest) = fresh_resync_snapshot(session, services, saved, true)? else {
            return Ok(true);
        };
        if let Some(cargo) = packets.get(2) {
            if !(cargo.class == 0 && cargo.opcode == 13 && cargo.body.first() == Some(&destination))
            {
                return Ok(true);
            }
            if destination == 12 {
                // Original AccountCargo13 reads the current actor's shared
                // warehouse at this boundary. Never reuse a stale prebuilt
                // account view if another legitimate same-account write
                // happened while the selected role itself stayed unchanged.
                let fresh =
                    crate::account_cargo::account_cargo_body(&latest, &saved.character, now)
                        .map_err(db)?;
                writer.write_packet(
                    MessageKey {
                        class: 0,
                        opcode: 13,
                    },
                    &fresh,
                    cargo.compressed,
                )?;
            } else {
                writer.write_packet(
                    MessageKey {
                        class: 0,
                        opcode: 13,
                    },
                    &cargo.body,
                    cargo.compressed,
                )?;
            }
        }
    }
    if let Some(error) = publication_failure {
        return Err(db(error));
    }
    Ok(true)
}

#[cfg(test)]
mod rejected_deposit_resync_tests {
    use super::*;
    use crate::{
        store::{AccountRecord, NativeAccountSnapshot},
        town_entry::EntryPacket,
    };
    use serde_json::json;

    fn row(id: u16, owner: &str) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: owner.into(),
            slot: id,
            name: format!("role-{id}"),
            level: 1,
            job: 0,
            state_json: json!({"inventory":[]}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    fn snapshot(fresh: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 1,
            globals: json!({
                "AccountFixedMaterials":{
                    (fresh.account_id.clone()):{"Version":1,"Revision":3,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
                }
            }),
            account: AccountRecord {
                id: fresh.account_id.clone(),
                created: 1,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![fresh.clone(), row(2, &fresh.account_id)],
        }
    }

    #[test]
    fn only_prepared_deposit_count_failure_uses_resync_boundary() {
        let mut body = [0; 28];
        let fail = EntryPacket {
            class: 1,
            opcode: 19,
            body: vec![0, 2, 0, 12],
            compressed: false,
        };
        let success = EntryPacket {
            class: 1,
            opcode: 19,
            body: vec![1],
            compressed: false,
        };
        for (from, to) in [(0, 2), (0, 12), (36, 2), (37, 12)] {
            body[0] = from;
            body[11] = to;
            assert_eq!(
                rejected_deposit_resync_destination(&body, true, std::slice::from_ref(&fail)),
                Some(to)
            );
            assert_eq!(
                rejected_deposit_resync_destination(&body, false, std::slice::from_ref(&fail)),
                None
            );
            assert_eq!(
                rejected_deposit_resync_destination(&body, true, std::slice::from_ref(&success)),
                None
            );
            assert_eq!(rejected_deposit_resync_destination(&body, true, &[]), None);
        }
        for (from, to) in [(2, 0), (12, 0), (2, 2), (12, 12), (0, 0), (7, 2)] {
            body[0] = from;
            body[11] = to;
            assert_eq!(
                rejected_deposit_resync_destination(&body, true, std::slice::from_ref(&fail)),
                None
            );
        }
        assert_eq!(
            rejected_deposit_resync_destination(&body[..27], true, &[fail]),
            None
        );
    }

    #[test]
    fn resync_first_identity_and_second_exact_durable_view_are_distinct() {
        let fresh = row(1, "local-owner");
        let before = snapshot(&fresh);
        let mut old_selected = fresh.clone();
        old_selected.state_json = json!({"inventory":[],"gold":7}).to_string();
        // Stale same-role identity may adopt a fresh row at the first
        // publication boundary. The second requires that exact selection.
        assert!(resync_selected_matches(
            "Town",
            Some("local-owner"),
            Some(&old_selected),
            &fresh,
            false
        ));
        assert!(!resync_selected_matches(
            "Town",
            Some("local-owner"),
            Some(&old_selected),
            &fresh,
            true
        ));
        assert!(resync_selected_matches(
            "Town",
            Some("local-owner"),
            Some(&fresh),
            &fresh,
            true
        ));
        assert!(!resync_selected_matches(
            "Dungeon",
            Some("local-owner"),
            Some(&fresh),
            &fresh,
            true
        ));
        assert!(!resync_selected_matches(
            "Town",
            Some("another-owner"),
            Some(&fresh),
            &fresh,
            true
        ));
        assert!(!resync_selected_matches(
            "Town",
            Some("local-owner"),
            Some(&row(2, "local-owner")),
            &fresh,
            false
        ));
        assert!(!resync_selected_matches(
            "Town",
            Some("local-owner"),
            None,
            &fresh,
            false
        ));

        assert!(resync_same_durable_row(&before, &fresh, &before));
        let mut unrelated = before.clone();
        unrelated.revision += 1;
        unrelated.characters[1].state_json = json!({"inventory":[],"gold":11}).to_string();
        // A legitimate unchanged role must not be suppressed just because
        // another same-account role or unrelated world revision advanced.
        assert!(resync_same_durable_row(&before, &fresh, &unrelated));
        let mut changed = before.clone();
        changed.characters[0] = old_selected;
        assert!(!resync_same_durable_row(&before, &fresh, &changed));
        let mut hidden = before.clone();
        hidden.globals["AccountFixedMaterials"]["local-owner"]["Revision"] = json!(4);
        assert!(!resync_same_durable_row(&before, &fresh, &hidden));
        let mut wrong = before.clone();
        wrong.account.id = "another-owner".into();
        assert!(!resync_same_durable_row(&before, &fresh, &wrong));
        let mut absent = before.clone();
        absent.characters.remove(0);
        assert!(!resync_same_durable_row(&before, &fresh, &absent));
    }
}

/// These source services take the logical Selected view, while the native
/// host keeps its exact physical SQL row. Use only the old session snapshot;
/// projecting a fresh database view would erase a stale hidden-version fence.
fn replay_custody_main(
    writer: &mut SharedWriter,
    session: &Session,
    route: crate::custody_replay::Route,
    accepted: bool,
    packet: &crate::town_entry::EntryPacket,
) -> io::Result<()> {
    crate::custody_replay::after_main(
        route,
        accepted,
        packet,
        || command_selected_view(session)?.ok_or(StoreError::InvalidRecord),
        |reply| {
            writer
                .write_packet(
                    MessageKey {
                        class: reply.class,
                        opcode: reply.opcode,
                    },
                    &reply.body,
                    reply.compressed,
                )
                .map_err(|_| StoreError::Unavailable)
        },
    )
    .map_err(db)
}
fn command_selected_view(session: &Session) -> Result<Option<CharacterRecord>, StoreError> {
    session
        .selected
        .as_ref()
        .map(|selected| {
            if let Some(previous) = session.owner_snapshot.as_ref()
                && previous.account.id == selected.account_id
                && previous.characters.iter().any(|physical| {
                    physical.id == selected.id
                        && physical.account_id == selected.account_id
                        && physical.state_json == selected.state_json
                })
            {
                crate::selection_switch::source_selected_runtime(previous, selected)
            } else {
                // An already logical or genuinely stale raw row is preserved.
                Ok(selected.clone())
            }
        })
        .transpose()
}

// C64's four ordinary gold contract services own only the current actor's
// cache entry. Retain the old logical Selected and hidden material credential
// until the original purchase commits; siblings remain their old roster view.
fn run_gold_contract_purchase(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
) -> io::Result<bool> {
    use crate::gold_contract_purchase::{self, Context, Perks};
    let Some(request) = gold_contract_purchase::parse_request(body) else {
        return Ok(false);
    };
    let logical = command_selected_view(session).map_err(db)?;
    let requested = session
        .selected
        .as_ref()
        .and_then(|row| session.roster_authority.get(&row.id))
        .cloned();
    let outcome = gold_contract_purchase::execute_with_clock(
        &services.store,
        logical.as_ref(),
        request,
        Context {
            current_owner: current_town_owner(session, services)?,
            requested: requested.as_ref(),
            // This ordinary host advertises the same SoloPerks.Legacy used
            // throughout selection, daily claims and ordinary room entry.
            perks: Perks {
                room_type: Some(128),
                black_diamond: false,
                reward_grade: true,
                epic: true,
            },
        },
        || {
            services
                .clock
                .unix_millis()
                .map(|now| (now / 1000) as i64)
                .map_err(|_| StoreError::Unavailable)
        },
    )
    .map_err(db)?;
    if let Some(saved) = outcome.prepared {
        let row = saved.character;
        gold_contract_purchase::adopt_current_cache(
            &saved.snapshot,
            &row,
            &mut session.roster,
            &mut session.roster_authority,
        )
        .map_err(db)?;
        session.room_runtime.accepted_quests =
            crate::quests::accepted_ids(&row.state().map_err(db)?).map_err(db)?;
        session.selected = Some(row);
        session.owner_snapshot = Some(saved.snapshot);
    }
    for packet in outcome.packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    if let Some(error) = outcome.publication_failure {
        return Err(db(error));
    }
    Ok(true)
}

// The narrow third story uses the current authenticated selected endpoint,
// not only a cached row, before the original remember/entry transaction.
fn story3147_current_town_owner(session: &Session, services: &Services) -> io::Result<bool> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return Ok(false);
    };
    if session.account.as_deref() != Some(row.account_id.as_str())
        || binding.account != row.account_id
        || binding.character != row.id
    {
        return Ok(false);
    }
    let online = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?;
    let endpoints = services
        .peer_endpoints
        .lock()
        .map_err(|_| io::Error::other("peer endpoint lock"))?;
    Ok(online.get(&row.id) == Some(&session.peer)
        && endpoints
            .get(&session.peer)
            .is_some_and(|endpoint| Arc::ptr_eq(endpoint, &session.endpoint)))
}

/// Actual current owner only. The global command gate is held by each caller
/// (C3 handoff, C7 or end-of-connection). Source cancels an ordinary visit at
/// the active player's unregister, or when the final owner session leaves.
/// No persisted ordinary result, reward or invented connection is produced.
fn retire_first_floor_owner(
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if !story3147_current_town_owner(session, services)? {
        return Ok(());
    }
    let Some(selected) = session.selected.as_ref() else {
        return Ok(());
    };
    let snapshot = services
        .store
        .account_snapshot(&selected.account_id)
        .map_err(db)?;
    let Some(active) = crate::adventure_day::pending_first_floor_owner(&snapshot) else {
        return Ok(());
    };
    let last_owner = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        snapshot
            .characters
            .iter()
            .all(|row| online.get(&row.id).is_none_or(|p| *p == session.peer))
    };
    if active != selected.id && !last_owner {
        return Ok(());
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let plan = crate::adventure_day::prepare_first_floor_connection_cleanup(
        &snapshot,
        physical,
        (now / 1000) as i64,
        false,
    )
    .map_err(db)?
    .ok_or_else(|| db(StoreError::InvalidRecord))?;
    // Source MarkAradConnection is one account save. A failed write does not
    // grant or mark the run settled. A subsequent real first C4 can recover
    // a retained visit after its normal admission checks.
    let saved = services
        .store
        .save_ordinary3_adventure(&snapshot, physical, &plan.globals)
        .map_err(db)?;
    session.adopt_roster_snapshot(&saved.snapshot);
    session.owner_snapshot = Some(saved.snapshot);
    Ok(())
}

/// The actual native source owner path for one ordinary Arad floor. Shared
/// account peers, unrelated regions and any clear report stay unsupported.
fn first_floor_command(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let page_revision = if opcode == 1793 { 1 } else { 2 };
    let source_no_gift = session.arad_region == 0
        && battlepass_first_page_delivery::current_source_arad_page(
            session,
            services,
            page_revision,
        );
    if (!source_no_gift && session.arad_region != 1)
        || !session.room_runtime.backpack_init_sent
        || session.entry_quest_pending
        || session.arad_refresh_at != 0
        || !story3147_current_town_owner(session, services)?
    {
        return send(writer, 1, opcode, &[0, 1, 0]);
    }
    let (Some(row), Some(cache)) = (
        session.selected.as_ref(),
        session.endpoint.adventure().map_err(db)?,
    ) else {
        return send(writer, 1, opcode, &[0, 1, 0]);
    };
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let solitary = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        snapshot
            .characters
            .iter()
            .all(|r| online.get(&r.id).is_none_or(|p| *p == session.peer))
    };
    if !solitary {
        return send(writer, 1, opcode, &[0, 1, 0]);
    }
    let scope = crate::adventure_day::FirstFloorScope {
        row,
        cache: &cache,
        runtime: &session.room_runtime,
        region: session.arad_region,
        now: (now / 1000) as i64,
        activity_file: services.activity_file.as_deref(),
    };
    let plan = match (source_no_gift, opcode) {
        (true, 1793) => {
            crate::adventure_day::prepare_no_gift_first_floor_fact(&snapshot, &scope, body)
        }
        (true, 1794) => {
            crate::adventure_day::prepare_no_gift_first_floor_stop(&snapshot, &scope, body)
        }
        (false, 1793) => crate::adventure_day::prepare_first_floor_start(&snapshot, &scope, body),
        (false, 1794) => crate::adventure_day::prepare_first_floor_stop(&snapshot, &scope, body),
        _ => return send(writer, 1, opcode, &[0, 1, 0]),
    }
    .map_err(db)?;
    let Some(plan) = plan else {
        return send(writer, 1, opcode, &[0, 1, 0]);
    };
    let physical = snapshot
        .characters
        .iter()
        .find(|p| p.id == row.id && p.account_id == row.account_id)
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    if source_no_gift
        && !battlepass_first_page_delivery::current_source_arad_page(
            session,
            services,
            page_revision,
        )
    {
        return send(writer, 1, opcode, &[0, 1, 0]);
    }
    let saved = match services
        .store
        .save_ordinary3_adventure(&snapshot, physical, &plan.globals)
    {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict) => return send(writer, 1, opcode, &[0, 1, 0]),
        Err(error) => return Err(db(error)),
    };
    session.adopt_roster_snapshot(&saved.snapshot);
    session.owner_snapshot = Some(saved.snapshot);
    if source_no_gift
        && !battlepass_first_page_delivery::current_source_arad_page(
            session,
            services,
            page_revision,
        )
    {
        // Actual known durable business state remains adopted. Don't publish
        // any new activity packets after current source ownership changes.
        return Ok(());
    }
    // No material, level, challenge or coin change in this scoped path.
    // Keep the existing warm owner AdventureSession cache intact.
    crate::town_title::publish(&plan.packets, |packet| {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    })?;
    if source_no_gift && opcode == 1793 {
        if let Some(marker) = session.battle_pass_view.as_mut() {
            marker.revision = 2;
        }
    }
    Ok(())
}

// The C19 hero suffix is deliberately limited to one currently registered
// ordinary owner, with no other bound same-account peer. The source's shared
// owner notifications and non-default regions are outside this narrow path.
fn sole_ordinary_hero_owner(
    session: &Session,
    services: &Services,
    snapshot: Option<&crate::store::NativeAccountSnapshot>,
) -> Option<crate::online_delivery::OwnerBinding> {
    if session.room_runtime.phase != "Town"
        || session.arad_region != 0
        || session.arad_refresh_at != 0
        || session.room_runtime.active_dungeon_route.is_some()
        || session.room_runtime.siroco_chain_quest != 0
    {
        return None;
    }
    sole_bound_adventure_owner(session, services, snapshot)
}

// Keep the shared ordinary suffix closed to retained story routes. The
// one actual earned-coat C19 has a distinct historical 3145 archive scope;
// its old layout is not a live dungeon, and cannot admit another command.
fn sole_equipment_hero_owner(
    session: &Session,
    services: &Services,
    snapshot: Option<&crate::store::NativeAccountSnapshot>,
    earned_coat: bool,
) -> Option<crate::online_delivery::OwnerBinding> {
    if let Some(binding) = sole_ordinary_hero_owner(session, services, snapshot) {
        return Some(binding);
    }
    if !earned_coat
        || session.arad_region != 0
        || session.arad_refresh_at != 0
        || !crate::story3145_combat::earned_coat_hero_route_is_inactive(&session.room_runtime)
            .ok()?
    {
        return None;
    }
    let selected = session.selected.as_ref()?;
    let row = if let Some(snapshot) = snapshot {
        let physical = snapshot
            .characters
            .iter()
            .find(|row| row.id == selected.id && row.account_id == selected.account_id)?;
        if selected != physical
            && crate::selection_switch::source_selected_physical(snapshot, selected)
                .ok()
                .as_ref()
                != Some(physical)
        {
            return None;
        }
        physical
    } else {
        selected
    };
    if crate::story3145_exit::validate_reselect_archive(row).is_err()
        || !crate::ordinary_gear_wear::earned_coat_scope(row, &row.state().ok()?).ok()?
    {
        return None;
    }
    sole_bound_adventure_owner(session, services, snapshot)
}

// Only registry identity and same-account peer isolation are shared by the
// two read-side suffixes. Their route-specific scope remains separate.
fn sole_bound_adventure_owner(
    session: &Session,
    services: &Services,
    snapshot: Option<&crate::store::NativeAccountSnapshot>,
) -> Option<crate::online_delivery::OwnerBinding> {
    let row = session.selected.as_ref()?;
    let binding = session.endpoint.binding().ok()??;
    if session.account.as_deref() != Some(row.account_id.as_str())
        || binding.account != row.account_id
        || binding.character != row.id
    {
        return None;
    }
    // Match the registry's established lock order.
    let online = services.online.lock().ok()?;
    let endpoints = services.peer_endpoints.lock().ok()?;
    if online.get(&binding.character) != Some(&session.peer)
        || !endpoints
            .get(&session.peer)
            .is_some_and(|registered| Arc::ptr_eq(registered, &session.endpoint))
    {
        return None;
    }
    if let Some(snapshot) = snapshot
        && (snapshot.account.id != binding.account
            || snapshot
                .characters
                .iter()
                .any(|other| other.id != binding.character && online.contains_key(&other.id)))
    {
        return None;
    }
    for (peer, endpoint) in endpoints.iter() {
        if *peer != session.peer
            && endpoint
                .binding()
                .ok()?
                .is_some_and(|other| other.account == binding.account)
        {
            return None;
        }
    }
    Some(binding)
}

/// Called under the established global command gate, only after the original
/// committed C19 reply burst has been sent. Selection/binding changes use the
/// same gate. Concurrent retirement can remove a binding, never authorize a
/// replacement command; the post-save registry fence suppresses stale notices.
/// A rejected projection or stale revision never retries the equipment
/// operation and never publishes speculative hero state.
fn post_ordinary_gear_hero(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    before: &crate::store::NativeAccountSnapshot,
    after: &crate::store::NativeAccountSnapshot,
    scope: (&crate::online_delivery::OwnerBinding, bool),
    now: i64,
) -> io::Result<()> {
    let (binding, earned_coat) = scope;
    if sole_equipment_hero_owner(session, services, Some(after), earned_coat).as_ref()
        != Some(binding)
    {
        return Ok(());
    }
    let Ok(Some(cache)) = session.endpoint.adventure() else {
        return Ok(());
    };
    let Ok(Some(globals)) =
        crate::adventure_day::warm_owned_hero_power_change(before, after, &cache, now)
    else {
        return Ok(());
    };
    let row = after
        .characters
        .iter()
        .find(|row| row.id == binding.character && row.account_id == binding.account)
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let mut projected = after.clone();
    projected.globals = globals;
    let data = projected
        .globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&binding.account))
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let state =
        crate::arad_state::AradAccountState::read_native(data["AradState"].as_str()).map_err(db)?;
    let progress =
        crate::adventure_session::AdventureProgress::read(&projected, now).map_err(db)?;
    let view = crate::arad_packets::AradOverview {
        state: &state,
        characters: &projected.characters,
        team_level: i32::from(progress.level),
        team_coins: progress.coins,
        today: crate::journey::service_day(now).map_err(db)?,
        region: 0,
    };
    let catalog = crate::arad_catalog::AradCatalog::pinned().map_err(db)?;
    let members = view.members(catalog, true, false).map_err(db)?;
    let presets = view.presets().map_err(db)?;
    if sole_equipment_hero_owner(session, services, Some(after), earned_coat).as_ref()
        != Some(binding)
    {
        return Ok(());
    }
    let saved = match services
        .store
        .save_ordinary3_adventure(after, row, &projected.globals)
    {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict) => return Ok(()),
        Err(error) => return Err(db(error)),
    };
    session.owner_snapshot = Some(saved.snapshot.clone());
    session.adopt_roster_snapshot(&saved.snapshot);
    if sole_equipment_hero_owner(session, services, Some(&saved.snapshot), earned_coat).as_ref()
        != Some(binding)
    {
        return Ok(());
    }
    send(writer, 0, 1880, &members)?;
    send(writer, 0, 1879, &presets)
}

struct VisibleAdventureProfile {
    challenges: Vec<u8>,
    profile: Vec<u8>,
}

/// Read only a server-published, same-town subject's public Adventure view.
/// Both transport generations must still be current after the snapshot read.
fn visible_adventure_profile(
    session: &Session,
    services: &Services,
    target: u16,
    now: i64,
) -> io::Result<Option<VisibleAdventureProfile>> {
    if session.room_runtime.phase != "Town"
        || !session.room_runtime.backpack_init_sent
        || session.entry_quest_pending
        || !current_town_owner(session, services)?
    {
        return Ok(None);
    }
    let Some(viewer) = session.endpoint.binding().map_err(db)? else {
        return Ok(None);
    };
    if session
        .selected
        .as_ref()
        .is_none_or(|row| row.id != viewer.character || row.account_id != viewer.account)
    {
        return Ok(None);
    }
    let resolve = || -> io::Result<Option<(u32, crate::online_delivery::OwnerBinding)>> {
        let subject = {
            let presence = services
                .town_presence
                .lock()
                .map_err(|_| io::Error::other("town presence lock"))?;
            presence
                .public_subject(session.peer, &viewer, target)
                .or_else(|| presence.party_public_subject(session.peer, &viewer, target))
        };
        let Some((peer, binding)) = subject else {
            return Ok(None);
        };
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        if online.get(&viewer.character) != Some(&session.peer)
            || online.get(&binding.character) != Some(&peer)
        {
            return Ok(None);
        }
        Ok(Some((peer, binding)))
    };
    let Some((peer, subject)) = resolve()? else {
        return Ok(None);
    };
    let Ok(snapshot) = services.store.account_snapshot(&subject.account) else {
        return Ok(None);
    };
    if snapshot.account.id != subject.account
        || !snapshot
            .characters
            .iter()
            .any(|row| row.id == subject.character && row.account_id == subject.account)
    {
        return Ok(None);
    }
    let Some(data) = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&subject.account))
    else {
        return Ok(None);
    };
    let public = NativeAdventureProfile::from_snapshot(&snapshot, now)
        .and_then(|profile| profile.public_reply_body(subject.character))
        .map_err(db)?;
    let challenge = crate::challenges::ChallengeCatalog::pinned()
        .and_then(|catalog| catalog.notification1763(data, true))
        .map_err(db)?;
    if resolve()? != Some((peer, subject)) {
        return Ok(None);
    }
    Ok(Some(VisibleAdventureProfile {
        challenges: challenge,
        profile: public,
    }))
}

/// Authenticated ordinary character-list name preview and one matching confirm.
fn adventure_name_request(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> io::Result<()> {
    let pending = session.pending_adventure_name.take();
    let fail = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 1, 0]);
    let Some(owner) = session.account.as_deref() else {
        return fail(writer);
    };
    if session.rejected
        || session.verified_mac.is_none()
        || !session.options_sent
        || session.selected.is_some()
        || !matches!(
            session.room_runtime.phase.as_str(),
            "Connected" | "Roster" | "CharacterList"
        )
    {
        return fail(writer);
    }
    let Some(request) = crate::adventure_name::parse(body) else {
        return fail(writer);
    };
    if !crate::store::AccountRepository::account(services.store.as_ref(), owner)
        .is_ok_and(|account| account.is_some_and(|record| record.id == owner))
    {
        return fail(writer);
    }
    if opcode == 1436 {
        if !services
            .store
            .adventure_name(owner, &request.name, true, now)
            .unwrap_or(false)
        {
            return fail(writer);
        }
        session.pending_adventure_name = Some(crate::adventure_name::Intent {
            owner: owner.to_owned(),
            name: request.name.clone(),
        });
    } else if pending
        .as_ref()
        .is_some_and(|intent| intent.matches(owner, &request))
    {
        let Ok(snapshot) = services.store.account_snapshot(owner) else {
            return fail(writer);
        };
        let solitary = {
            let online = services
                .online
                .lock()
                .map_err(|_| io::Error::other("online session lock"))?;
            snapshot.account.id == owner
                && snapshot
                    .characters
                    .iter()
                    .all(|row| !online.contains_key(&row.id))
        };
        if !solitary
            || !services
                .store
                .adventure_name(owner, &request.name, false, now)
                .map_err(db)?
        {
            return fail(writer);
        }
    }
    // The source echo is not a new registration or rename authority.
    send(writer, 1, opcode, &request.ack)
}

/// Career preview is an original outer route, before ordinary selected-owner
/// dispatch, quest/title observers and fatigue/reward hooks.
fn run_career_preview(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    use crate::career_preview::{self as preview, Action};
    // Production exposes only ordinary solo sessions; no packet-supplied party
    // or special-run flags are accepted as admission authority.
    if !preview::in_scope(&session.room_runtime, opcode, body) {
        return Ok(false);
    }
    let current = current_town_owner(session, services)?;
    let action = preview::route(&session.room_runtime, current, 0, false, opcode, body);
    if action != Action::Pass && matches!(opcode, 4 | 42) {
        session.room_runtime.room_load = false;
    }
    let send_packet = |writer: &mut SharedWriter, packet: crate::town_entry::EntryPacket| {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    };
    match action {
        Action::Pass => return Ok(false),
        Action::Silent => {}
        Action::Reject => send_packet(writer, preview::rejection(opcode))?,
        Action::Selector => {
            for packet in preview::selector() {
                send_packet(writer, packet)?;
            }
        }
        Action::Load => {
            preview::publish_load(&mut session.room_runtime, |_, packet| {
                send_packet(writer, packet)
            })?;
        }
        Action::State => {
            let row = session
                .selected
                .as_ref()
                .ok_or_else(|| db(StoreError::InvalidRecord))?;
            send_packet(writer, preview::actor_state(row.id, body))?;
        }
        Action::Enter => {
            remember_public_town(session, services, now)?;
            preview::enter(&mut session.room_runtime);
            let row = session
                .selected
                .as_ref()
                .ok_or_else(|| db(StoreError::InvalidRecord))?;
            for packet in preview::entry_head(row.id) {
                send_packet(writer, packet)?;
            }
            let snapshot = services
                .store
                .account_snapshot(&row.account_id)
                .map_err(db)?;
            let seconds = (now / 1000) as i64;
            let adventure =
                NativeAdventureProfile::from_snapshot(&snapshot, seconds).map_err(db)?;
            let actor = crate::ordinary3_exit_session::actor(
                &snapshot,
                row,
                &adventure.name,
                adventure.level,
                seconds,
                (session.scene_guild, session.scene_circle),
            )
            .map_err(db)?;
            preview::publish_entry_after_head(
                &mut session.room_runtime,
                &snapshot,
                row,
                &actor,
                seconds,
                preview::random_seed,
                |_, packet| send_packet(writer, packet),
            )?;
        }
        Action::Exit => {
            // Source permits a local return even after its selected owner was
            // retired. Only the authenticated cached role is readable; the
            // remember helper independently requires live ownership.
            if session
                .selected
                .as_ref()
                .is_none_or(|row| session.account.as_deref() != Some(row.account_id.as_str()))
            {
                send(writer, 1, 42, &[0, 20, 0])?;
                return Ok(true);
            }
            preview::exit(&mut session.room_runtime);
            remember_public_town(session, services, now)?;
            let row = session
                .selected
                .as_ref()
                .ok_or_else(|| db(StoreError::InvalidRecord))?;
            preview::publish_return_location(&mut session.room_runtime, row, |_, packet| {
                send_packet(writer, packet)
            })?;
            let snapshot = services
                .store
                .account_snapshot(&row.account_id)
                .map_err(db)?;
            let seconds = (now / 1000) as i64;
            let adventure =
                NativeAdventureProfile::from_snapshot(&snapshot, seconds).map_err(db)?;
            let actor = crate::ordinary3_exit_session::actor(
                &snapshot,
                row,
                &adventure.name,
                adventure.level,
                seconds,
                (session.scene_guild, session.scene_circle),
            )
            .map_err(db)?;
            preview::publish_exit_profile(
                &snapshot,
                row,
                &actor,
                seconds,
                || {
                    session.rest_cache = crate::town_rest_session::profile(
                        session.selected.as_ref(),
                        &session.room_runtime.phase,
                        session.rest_cache.as_ref(),
                        services.clock.monotonic_millis()?,
                        true,
                    )
                    .map_err(db)?;
                    Ok(())
                },
                |packet| send_packet(writer, packet),
            )?;
        }
    }
    Ok(true)
}

fn town_resume_authority(services: &Services) -> crate::town_movement::ResumeAuthority<'_> {
    // This native transport has the original ordinary-channel route only.
    // A future special-channel admission must provide its own policy.
    crate::town_movement::ResumeAuthority {
        catalog: services.town_resume,
        policy: crate::town_movement::resume::Policy {
            channel_type: 22,
            special_run_kind: 0,
            blade_restricted: false,
        },
    }
}

fn cache_selected_resume_view(
    session: &mut Session,
    snapshot: &crate::store::NativeAccountSnapshot,
) {
    session.selected_resume_view = session.selected.as_ref().and_then(|row| {
        crate::town_movement::resume::SelectedResumeView::capture(snapshot, row)
            .ok()
            .flatten()
    });
}
fn adopt_town_resume(session: &mut Session, state: &crate::town_movement::resume::State) {
    session.room_runtime.in_login_room = state.runtime.in_login_room;
    session.room_runtime.seria_entry_town = state.runtime.seria_entry_town;
    let unchanged_logical = session
        .selected
        .as_ref()
        .zip(state.selected.as_ref())
        .is_some_and(|(selected, logical)| {
            session
                .selected_resume_view
                .as_ref()
                .is_some_and(|view| view.unchanged_logical(selected, logical))
        });
    if session.selected != state.selected && !unchanged_logical {
        session.selected = state.selected.clone();
        if let Some(row) = state.selected.as_ref()
            && let Some(roster) = session
                .roster
                .iter_mut()
                .find(|r| r.id == row.id && r.account_id == row.account_id)
        {
            if let Some(physical) = state
                .snapshot
                .characters
                .iter()
                .find(|current| current.id == row.id && current.account_id == row.account_id)
                && let Ok(view) = crate::selection_session::RequestedRoster::from_physical(
                    &state.snapshot,
                    physical,
                )
                && view.row == *row
            {
                session.selected = Some(physical.clone());
                *roster = physical.clone();
                session.roster_authority.insert(row.id, view);
            } else {
                *roster = row.clone();
            }
        }
        session.owner_snapshot = Some(state.snapshot.clone());
        cache_selected_resume_view(session, &state.snapshot);
    }
}

/// Source RememberPublicTown calls at C7, disconnect, and permitted dungeon
/// admission happen while Selected and its online registration still exist.
fn remember_public_town(session: &mut Session, services: &Services, now: u64) -> io::Result<()> {
    if session.room_runtime.town != 38 || session.room_runtime.area != 1 {
        session.room_runtime.in_login_room = false;
    }
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let authority = town_resume_authority(services);
    if !authority
        .catalog
        .can_use(authority.policy, session.room_runtime.town)
    {
        return Ok(());
    }
    let snapshot = match services.store.account_snapshot(&row.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::CommitOutcomeUnknown) => return Err(db(StoreError::CommitOutcomeUnknown)),
        // A failed Source remember does not suppress the surrounding command.
        // Never replace Selected with a different character just to retry it.
        Err(_) => return Ok(()),
    };
    let logical = crate::town_movement::resume::host_selected(
        &snapshot,
        row,
        session.selected_resume_view.as_ref(),
    )
    .ok()
    .flatten();
    let current_owner = logical.is_some();
    let mut state = crate::town_movement::resume::State {
        snapshot,
        selected: logical.or_else(|| session.selected.clone()),
        runtime: crate::town_movement::resume_view(&session.room_runtime.movement_view()),
    };
    let outcome = crate::town_movement::resume::remember(
        &services.store,
        authority.catalog,
        &mut state,
        authority.policy,
        current_owner,
        (now / 1000) as i64,
    )
    .map_err(db)?;
    adopt_town_resume(session, &state);
    if outcome == crate::town_movement::resume::RememberOutcome::CommitOutcomeUnknown {
        return Err(db(StoreError::CommitOutcomeUnknown));
    }
    Ok(())
}

/// Adopt the Source intermediate physical/logical state before each scene
/// write, so a failed transport keeps precisely the successful prefix.
fn publish_town_movement(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    plan: crate::town_movement::ResumeMovementPlan,
    current_owner: bool,
    now: u64,
) -> io::Result<()> {
    if plan.remember.is_none() {
        session.room_runtime.apply_movement(plan.movement.runtime);
        for packet in plan.movement.packets {
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )?;
        }
        return Ok(());
    }
    let row = session
        .selected
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    // Fresh physical snapshot under command gate; Selected remains the
    // session's logical Source row and may intentionally have a stale raw CAS.
    let (snapshot, current_owner) = match services.store.account_snapshot(&row.account_id) {
        Ok(snapshot) => (snapshot, current_owner),
        Err(StoreError::CommitOutcomeUnknown) => return Err(db(StoreError::CommitOutcomeUnknown)),
        // Preserve scene publication but suppress the remember write when
        // fresh physical authority is unavailable.
        Err(error) => (
            session.owner_snapshot.clone().ok_or_else(|| db(error))?,
            false,
        ),
    };
    let logical = crate::town_movement::resume::host_selected(
        &snapshot,
        row,
        session.selected_resume_view.as_ref(),
    )
    .ok()
    .flatten();
    let current_owner = current_owner && logical.is_some();
    let state = crate::town_movement::resume::State {
        snapshot,
        selected: logical.or_else(|| session.selected.clone()),
        runtime: crate::town_movement::resume_view(&session.room_runtime.movement_view()),
    };
    let execution = crate::town_movement::execute_with_resume(
        &services.store,
        town_resume_authority(services),
        state,
        plan,
        current_owner,
        (now / 1000) as i64,
        |packet, scene, state| {
            adopt_town_resume(session, state);
            session.room_runtime.apply_movement(scene.clone());
            observe_full_rest_profile(session, services, packet)?;
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
        },
    )
    .map_err(db)?;
    adopt_town_resume(session, &execution.state);
    session.room_runtime.apply_movement(execution.runtime);
    if let Some(error) = execution.storage_error {
        return Err(db(error));
    }
    if let Some(error) = execution.publish_error {
        return Err(error);
    }
    if execution.remember_outcome
        == Some(crate::town_movement::resume::RememberOutcome::CommitOutcomeUnknown)
    {
        return Err(db(StoreError::CommitOutcomeUnknown));
    }
    Ok(())
}

fn poll_town_door(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    let view = session.room_runtime.movement_view();
    let current_owner = current_town_owner(session, services)?;
    let plan = crate::town_movement::poll_held_with_resume(
        session.selected.as_ref(),
        &crate::town_movement::TownMovementContext {
            current_owner,
            now: (now / 1000) as i64,
            tick: services.clock.monotonic_millis()?,
            runtime: &view,
        },
        town_resume_authority(services),
    )
    .map_err(db)?;
    publish_town_movement(writer, session, services, plan, current_owner, now)
}

fn adopt_selection(
    session: &mut Session,
    state: &crate::selection_session::SelectionSessionState,
) -> Result<(), StoreError> {
    session.selected = state.selected.clone();
    session.adopt_roster_snapshot(&state.snapshot);
    session.owner_snapshot = Some(state.snapshot.clone());
    session.room_runtime = state.runtime.clone();
    session.endpoint.set_adventure(state.adventure.clone())?;
    session.entry_quest_pending = state.entry_quest_sync_pending;
    session.guild_circles = state.guild_circles.clone();
    session.arad_refresh_at = state.arad_refresh_at;
    session.scene_guild = state.scene_guild;
    session.scene_circle = state.scene_circle;
    Ok(())
}

/// Refresh the town display without selecting or registering another role.
fn adopt_repeat_town(
    session: &mut Session,
    state: &crate::selection_session::SelectionSessionState,
) -> Result<(), StoreError> {
    let logical = state.selected.as_ref().ok_or(StoreError::InvalidRecord)?;
    let physical = crate::selection_switch::source_selected_physical(&state.snapshot, logical)?;
    session.selected = Some(physical.clone());
    if let Some(row) = session
        .roster
        .iter_mut()
        .find(|r| r.id == physical.id && r.account_id == physical.account_id)
    {
        *row = physical.clone();
        session.roster_authority.insert(
            row.id,
            crate::selection_session::RequestedRoster::from_physical(&state.snapshot, row)?,
        );
    }
    session.owner_snapshot = Some(state.snapshot.clone());
    session.room_runtime = state.runtime.clone();
    session.endpoint.set_adventure(state.adventure.clone())?;
    session.entry_quest_pending = state.entry_quest_sync_pending;
    session.guild_circles = state.guild_circles.clone();
    session.arad_refresh_at = state.arad_refresh_at;
    session.scene_guild = state.scene_guild;
    session.scene_circle = state.scene_circle;
    cache_selected_resume_view(session, &state.snapshot);
    Ok(())
}
fn aura_denial(writer: &mut SharedWriter, reason: &str, feedback: bool) -> io::Result<()> {
    send(writer, 1, 462, &crate::aura_travel::denial())?;
    if feedback {
        for short in [false, true] {
            send(
                writer,
                0,
                488,
                &crate::town_entry::activity_body(reason, short).map_err(db)?,
            )?;
        }
    }
    Ok(())
}
fn aura_travel(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    use crate::selection_session::{
        SelectionContext, SelectionServiceStage, SelectionSessionState,
    };
    let owner = current_town_owner(session, services)? && session.room_runtime.phase == "Town";
    if !owner {
        return aura_denial(writer, crate::aura_travel::INVALID, false);
    }
    let Some(row) = session.selected.clone() else {
        return aura_denial(writer, crate::aura_travel::INVALID, false);
    };
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return aura_denial(writer, crate::aura_travel::INVALID, true);
    };
    // Party occupancy is true server-owned, online-generation authority.
    // Even a one-member created party has different source TownBurst
    // party notifications; defer that whole path until independently proven.
    if services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town-view lock"))?
        .current_party(&binding)
        .is_some()
    {
        return aura_denial(writer, crate::aura_travel::INVALID, true);
    }
    let Some(expected) = session.owner_snapshot.as_ref() else {
        return aura_denial(writer, crate::aura_travel::INVALID, true);
    };
    let (snapshot, all_characters) = match services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
    {
        Ok(data) => data,
        Err(_) => return aura_denial(writer, crate::aura_travel::INVALID, true),
    };
    let physical = match crate::quest_shared_cube::physical_selected(expected, &snapshot, &row) {
        Ok(row) => row,
        Err(_) => return aura_denial(writer, crate::aura_travel::INVALID, true),
    };
    let position = match crate::aura_travel::plan(&physical, body, (now / 1000) as i64) {
        Ok(Ok(position)) => position,
        Ok(Err(reason)) => return aura_denial(writer, &reason, true),
        Err(_) => return aura_denial(writer, crate::aura_travel::INVALID, true),
    };
    // Current native factory supports only the normal solo town lifecycle.
    // Party state is not reconstructed from the client payload.
    let guild_runtime = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        crate::guild::GuildRuntime {
            online: online
                .iter()
                .filter_map(|(&id, &peer)| (peer != session.peer).then_some(id))
                .collect(),
            circles: session.guild_circles.clone(),
        }
    };
    let context = SelectionContext {
        target: physical.id,
        legacy_room: true,
        black_diamond: false,
        account_options_due: false,
        channel_reconnect: false,
        room_type: 128,
        all_characters: &all_characters,
        guild_runtime: &guild_runtime,
    };
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let mut state = SelectionSessionState {
        selected: Some(
            crate::selection_switch::source_selected_runtime(&snapshot, &physical).map_err(db)?,
        ),
        snapshot,
        runtime: session.room_runtime.clone(),
        adventure: session.endpoint.adventure().map_err(db)?,
        auction: auction.clone(),
        guild_circles: session.guild_circles.clone(),
        arad_refresh_at: session.arad_refresh_at,
        entry_quest_sync_pending: session.entry_quest_pending,
        scene_guild: session.scene_guild,
        scene_circle: session.scene_circle,
    };
    if crate::town_entry::validate_ordinary_entry_character_with_switch(&physical).is_err()
        || crate::town_entry::pristine_account(&state.snapshot).is_err()
        || crate::selection_session::validate_admission(
            &state,
            &physical,
            &context,
            (now / 1000) as i64,
        )
        .is_err()
        || crate::ordinary3_session::initialize_shared_auction_cache(
            &services.store,
            &state.snapshot,
            &mut auction,
        )
        .is_err()
    {
        return aura_denial(writer, crate::aura_travel::INVALID, true);
    }
    state.auction = auction.clone();
    session.room_runtime.town = position.town;
    session.room_runtime.area = position.area;
    session.room_runtime.x = position.x;
    session.room_runtime.y = position.y;
    session.room_runtime.dir = position.dir;
    // Match Source: remember before ACK. For the supported town38 areas
    // the original catalog intentionally skips durable public landing.
    remember_public_town(session, services, now)?;
    state.runtime = session.room_runtime.clone();
    send(writer, 1, 462, &[1])?;
    let result = crate::selection_session::execute_repeat_town(
        &services.store,
        state,
        &context,
        || (services.clock.unix_millis().unwrap_or(now) / 1000) as i64,
        |publication, current| {
            adopt_repeat_town(session, &publication.state)?;
            *auction = publication.state.auction;
            for mut packet in publication.packets {
                if packet.class == 0 && packet.opcode == 1361 {
                    continue;
                }
                crate::character_options::project_stored_story_packet(
                    &services.store,
                    session.selected.as_ref(),
                    &mut packet,
                )?;
                if packet.class == 0
                    && packet.opcode == 1605
                    && services.journey_schedule.current().weekly_enabled
                {
                    let outcome =
                        weekly_publish_locked(writer, session, services, &mut auction, true)
                            .map_err(|_| StoreError::Unavailable);
                    current.auction = auction.clone();
                    outcome?;
                    session.live_activity.weekly_published();
                }
                if packet.class == 0 && packet.opcode == 108 {
                    packet.body = crate::live_activity_schedule::visibility_body(
                        &services.journey_schedule.current(),
                    )
                    .map_err(|_| StoreError::Unavailable)?;
                }
                if crate::town_rest_session::selection_full_profile(publication.stage, &packet) {
                    session.rest_cache = crate::town_rest_session::profile(
                        session.selected.as_ref(),
                        &session.room_runtime.phase,
                        session.rest_cache.as_ref(),
                        services
                            .clock
                            .monotonic_millis()
                            .map_err(|_| StoreError::Unavailable)?,
                        true,
                    )?;
                }
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
                if publication.stage == SelectionServiceStage::AradPublish
                    && town_switch_boundary(&packet)
                {
                    publish_town_login_switch(writer, session, services)
                        .map_err(|_| StoreError::Unavailable)?;
                    current.runtime.phase = session.room_runtime.phase.clone();
                    current.runtime.town_avatar_refresh_pending = false;
                }
                if packet.class == 0 && packet.opcode == 108 {
                    session.live_activity.display_published(packet.body.clone());
                }
                if publication.stage == SelectionServiceStage::AdventurePublish
                    && packet.class == 0
                    && packet.opcode == 1331
                {
                    share_account_profile(
                        session,
                        services,
                        &publication.state.snapshot,
                        (now / 1000) as i64,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
                }
            }
            Ok(())
        },
    );
    adopt_repeat_town(session, &result.state).map_err(db)?;
    *auction = result.state.auction;
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |f| f.error)));
    }
    if result.completed && services.journey_schedule.current().enabled {
        drop(auction);
        journey_login(session, services, now)?;
        journey_publish(writer, session, services, now)?;
        journey_time(session, services, now, false, false)?;
    }
    sync_town_presence(session, services, 36, &[], now, false)
}

// Private tuple alias for the same fourteen optional source observation profiles.
type SelectionActivityProfiles<'a> = (
    &'a Option<world_tree_delivery::Profile>,
    &'a Option<pixel_entry_delivery::ExactProfile>,
    &'a Option<world_tree_portal_delivery::Profile>,
    &'a Option<jewel_refusal_delivery::Profile>,
    &'a Option<miang_refusal_delivery::Profile>,
    &'a Option<knight_history_delivery::Profile>,
    &'a Option<elf_song_default_delivery::Profile>,
    &'a Option<epic_choice_refusal_delivery::Profile>,
    &'a Option<honey_first_delivery::Profile>,
    &'a Option<flower_default_delivery::Profile>,
    &'a Option<airship_first_fleet_delivery::SelectionProfile>,
    &'a Option<jar_free_wood_delivery::Profile>,
    &'a Option<forest_first_display_delivery::Profile>,
    &'a Option<fruit_welfare_first_delivery::Profile>,
    &'a Option<battlepass_first_page_delivery::Profile>,
    Option<crate::growth_welcome_first::admission::Admission>,
);

/// The legacy entry transaction remains available for archive shapes whose
/// additional source mutations have not yet entered the staged service.
fn try_staged_selection(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    target: u16,
    now: u64,
    jar_progress_selection_schedule: &crate::journey_schedule::JourneySchedule,
    activity_profiles: SelectionActivityProfiles<'_>,
) -> io::Result<bool> {
    let (
        world_tree_profile,
        pixel_profile,
        portal_profile,
        jewel_profile,
        miang_profile,
        knight_profile,
        elf_song_profile,
        epic_choice_profile,
        honey_profile,
        flower_profile,
        airship_profile,
        wood_profile,
        forest_display_profile,
        fruit_profile,
        battlepass_profile,
        growth_welcome,
    ) = activity_profiles;
    use crate::selection_session::{
        SelectionContext, SelectionServiceStage, SelectionSessionState,
    };
    let account = session
        .account
        .as_deref()
        .ok_or_else(|| io::Error::other("selection owner"))?;
    let (mut snapshot, all_characters) = services
        .store
        .account_snapshot_with_all_characters(account)
        .map_err(db)?;
    let retained_first_floor = crate::adventure_day::pending_first_floor_owner(&snapshot).is_some();
    let Some(requested) = session.roster_authority.get(&target).cloned() else {
        if retained_first_floor {
            send(writer, 1, 4, &[0, 20, 0])?;
            return Ok(true);
        }
        return Ok(false);
    };
    if requested.row.account_id != account {
        if retained_first_floor {
            send(writer, 1, 4, &[0, 20, 0])?;
            return Ok(true);
        }
        return Ok(false);
    }
    let Some(row) = snapshot
        .characters
        .iter()
        .find(|row| row.id == target)
        .cloned()
    else {
        if retained_first_floor {
            send(writer, 1, 4, &[0, 20, 0])?;
            return Ok(true);
        }
        return Ok(false);
    };
    let current_requested =
        crate::selection_session::RequestedRoster::from_physical(&snapshot, &row).map_err(db)?;
    let authority_current = requested.fixed_revision == current_requested.fixed_revision
        && requested.row.state_json == current_requested.row.state_json;
    let (old_ids, guild_runtime, other_account_online) = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        if online
            .get(&target)
            .is_some_and(|owner| *owner != session.peer)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "character already online",
            ));
        }
        (
            online
                .iter()
                .filter_map(|(&id, &peer)| (peer == session.peer).then_some(id))
                .collect::<Vec<_>>(),
            crate::guild::GuildRuntime {
                online: online
                    .iter()
                    .filter_map(|(&id, &peer)| (peer != session.peer).then_some(id))
                    .collect(),
                circles: session.guild_circles.clone(),
            },
            snapshot
                .characters
                .iter()
                .any(|r| online.get(&r.id).is_some_and(|p| *p != session.peer)),
        )
    };
    // First real account/role admission after an interrupted ordinary visit.
    // Simulate its source connection cleanup *before* admission and commit
    // only after every existing staged admission check passes. Never use an
    // invalid target, stale cached authority or another online peer to clear
    // an active visit, and never fall back to a legacy active-run admission.
    let recovery_before = if retained_first_floor {
        if !authority_current
            || requested.row != current_requested.row
            || other_account_online
            || !old_ids.is_empty()
            || session.selected.is_some()
        {
            send(writer, 1, 4, &[0, 20, 0])?;
            return Ok(true);
        }
        let Some(plan) = crate::adventure_day::prepare_first_floor_connection_cleanup(
            &snapshot,
            &row,
            (now / 1000) as i64,
            true,
        )
        .map_err(db)?
        else {
            send(writer, 1, 4, &[0, 20, 0])?;
            return Ok(true);
        };
        let before = snapshot.clone();
        snapshot.globals = plan.globals;
        Some(before)
    } else {
        None
    };
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let mut state = SelectionSessionState {
        snapshot,
        selected: session.selected.clone(),
        runtime: session.room_runtime.clone(),
        adventure: session.endpoint.adventure().map_err(db)?,
        auction: auction.clone(),
        guild_circles: session.guild_circles.clone(),
        arad_refresh_at: session.arad_refresh_at,
        entry_quest_sync_pending: session.entry_quest_pending,
        scene_guild: session.scene_guild,
        scene_circle: session.scene_circle,
    };
    let context = SelectionContext {
        target,
        legacy_room: true,
        black_diamond: false,
        account_options_due: !session.options_sent,
        channel_reconnect: session.channel_reconnect,
        room_type: 128,
        all_characters: &all_characters,
        guild_runtime: &guild_runtime,
    };
    let retained_closed_pass =
        crate::skin_slot_unlock::visible_configured_events(services.activity_file.as_deref())
            .map_err(db)?
            .is_empty()
            && state
                .snapshot
                .globals
                .get("BattlePass")
                .and_then(|book| book.get(&state.snapshot.account.id))
                .is_some_and(|value| !value.is_null());
    let account_admission = if let Some(ref growth) = growth_welcome {
        growth.validate_snapshot(&state.snapshot, &row, (now / 1000) as i64)
    } else if retained_closed_pass {
        crate::town_entry::retained_closed_pass_account(&state.snapshot)
    } else {
        crate::town_entry::pristine_account(&state.snapshot)
    };
    if crate::town_entry::validate_ordinary_entry_character_with_switch(&row).is_err()
        || account_admission.is_err()
        || crate::selection_session::validate_admission(&state, &row, &context, (now / 1000) as i64)
            .is_err()
    {
        if recovery_before.is_some() {
            send(writer, 1, 4, &[0, 20, 0])?;
            return Ok(true);
        }
        return Ok(false);
    }
    if let Some(before) = recovery_before {
        let saved =
            match services
                .store
                .save_ordinary3_adventure(&before, &row, &state.snapshot.globals)
            {
                Ok(saved) => saved,
                Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                    send(writer, 1, 4, &[0, 20, 0])?;
                    return Ok(true);
                }
                Err(error) => return Err(db(error)),
            };
        state.snapshot = saved.snapshot;
        session.adopt_roster_snapshot(&state.snapshot);
        session.owner_snapshot = Some(state.snapshot.clone());
    }
    let entropy = services
        .arad_entropy
        .as_ref()
        .map(|provider| provider.observe(&state.snapshot, (now / 1000) as i64))
        .transpose()
        .map_err(db)?
        .flatten();
    let publisher =
        |publication: crate::selection_session::SelectionPublication,
         current: &mut crate::selection_session::SelectionSessionState| {
            adopt_selection(session, &publication.state)?;
            *auction = publication.state.auction;
            if publication.stage == SelectionServiceStage::Selected {
                session.adventure_group = cached_adventure_group(&publication.state.snapshot)?;
            }
            if publication.stage == SelectionServiceStage::Unregister {
                session.rename_replay = None;
                // Source UnregisterOnline clears PotionReadyAt even for a same-ID C4.
                session.purify_ready_at.clear();
                session.ordinary_recovery_ready.clear();
                guild_application_delivery::clear_invites(services, session)
                    .map_err(|_| StoreError::Unavailable)?;
                session.endpoint.bind(None)?;
                let logical = session.selected.clone();
                let physical = if authority_current {
                    // The raw logical view and transient revision matched.
                    // Reuse the actual physical bytes while preserving the
                    // old requested Name/Level/Job used by source CAS.
                    logical.as_ref().map(|cached| {
                        let mut physical = cached.clone();
                        physical.state_json = row.state_json.clone();
                        physical
                    })
                } else {
                    // Stale logical rows only reach the null-save CAS path.
                    // Do not inverse-project them through the current pool.
                    logical.clone()
                };
                session.selected = physical.clone();
                services
                    .online
                    .lock()
                    .map_err(|_| StoreError::Unavailable)?
                    .retain(|_, owner| *owner != session.peer);
                leave_rest_ids_with_revision(session, services, &old_ids, authority_current)
                    .map_err(|_| StoreError::Unavailable)?;
                let snapshot = session
                    .owner_snapshot
                    .as_ref()
                    .ok_or(StoreError::InvalidRecord)?;
                session.selected = if session.selected == physical {
                    logical
                } else {
                    session
                        .selected
                        .as_ref()
                        .map(|row| crate::selection_switch::source_selected_runtime(snapshot, row))
                        .transpose()?
                };
                current.snapshot = snapshot.clone();
                current.selected = session.selected.clone();
                services
                    .online
                    .lock()
                    .map_err(|_| StoreError::Unavailable)?
                    .insert(target, session.peer);
            }
            for mut packet in publication.packets {
                if packet.class == 0 && packet.opcode == 1361 {
                    continue;
                }
                crate::character_options::project_stored_story_packet(
                    &services.store,
                    session.selected.as_ref(),
                    &mut packet,
                )?;
                if packet.class == 0
                    && packet.opcode == 1605
                    && let Some(body) = growth_welcome
                        .as_ref()
                        .and_then(|growth| growth.registered_growth_prompt())
                {
                    packet.body = body;
                }
                if packet.class == 0
                    && packet.opcode == 2
                    && packet.body.len() >= 99
                    && packet.body[0] == 0
                    && packet.body[95..99] == [0; 4]
                    && growth_welcome
                        .as_ref()
                        .is_some_and(|growth| growth.confirmed_display())
                {
                    packet.body[95..99].copy_from_slice(&100i32.to_le_bytes());
                }
                if packet.class == 0
                    && packet.opcode == 1605
                    && services.journey_schedule.current().weekly_enabled
                {
                    let outcome =
                        weekly_publish_locked(writer, session, services, &mut auction, true)
                            .map_err(|_| StoreError::Unavailable);
                    current.auction = auction.clone();
                    outcome?;
                    session.live_activity.weekly_published();
                }
                if packet.class == 0 && packet.opcode == 108 {
                    packet.body = match pixel_entry_delivery::selection_visibility(
                        session,
                        services,
                        pixel_profile.as_ref(),
                        &publication.state.snapshot,
                    )
                    .or_else(|| {
                        forest_first_display_delivery::selection_visibility(
                            session,
                            services,
                            forest_display_profile.as_ref(),
                            &publication.state.snapshot,
                        )
                    })
                    .or_else(|| {
                        battlepass_first_page_delivery::selection_visibility(
                            session,
                            services,
                            battlepass_profile.as_ref(),
                            &publication.state.snapshot,
                        )
                    }) {
                        Some(body) => body,
                        None => crate::live_activity_schedule::visibility_body(
                            &services.journey_schedule.current(),
                        )
                        .map_err(|_| StoreError::Unavailable)?,
                    };
                }
                if packet.class == 0 && packet.opcode == 273 {
                    packet.body = role_friend_delivery::selected_body(session, services, now)?;
                }
                if crate::town_rest_session::selection_full_profile(publication.stage, &packet) {
                    session.rest_cache = crate::town_rest_session::profile(
                        session.selected.as_ref(),
                        &session.room_runtime.phase,
                        session.rest_cache.as_ref(),
                        services
                            .clock
                            .monotonic_millis()
                            .map_err(|_| StoreError::Unavailable)?,
                        true,
                    )?;
                }
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
                if publication.stage == SelectionServiceStage::AradPublish
                    && town_switch_boundary(&packet)
                {
                    publish_town_login_switch(writer, session, services)
                        .map_err(|_| StoreError::Unavailable)?;
                    current.runtime.phase = session.room_runtime.phase.clone();
                    current.runtime.town_avatar_refresh_pending = false;
                }
                if packet.class == 0 && packet.opcode == 108 {
                    session.live_activity.display_published(packet.body.clone());
                }
                if publication.stage == SelectionServiceStage::AdventurePublish
                    && packet.class == 0
                    && packet.opcode == 1331
                {
                    share_account_profile(
                        session,
                        services,
                        &publication.state.snapshot,
                        (now / 1000) as i64,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
                }
            }
            Ok(())
        };
    let result = if let Some(ref growth) = growth_welcome {
        crate::selection_session::execute_growth_welcome_requested(
            &services.store,
            state,
            &context,
            &requested,
            (entropy.as_ref(), growth),
            || (services.clock.unix_millis().unwrap_or(now) / 1000) as i64,
            publisher,
        )
    } else if retained_closed_pass {
        crate::selection_session::execute_retained_closed_pass_requested(
            &services.store,
            state,
            &context,
            &requested,
            entropy.as_ref(),
            || (services.clock.unix_millis().unwrap_or(now) / 1000) as i64,
            publisher,
        )
    } else if let Some(entropy) = entropy.as_ref() {
        crate::selection_session::execute_observed_requested(
            &services.store,
            state,
            &context,
            &requested,
            entropy,
            || (services.clock.unix_millis().unwrap_or(now) / 1000) as i64,
            publisher,
        )
    } else {
        crate::selection_session::execute_requested(
            &services.store,
            state,
            &context,
            &requested,
            || (services.clock.unix_millis().unwrap_or(now) / 1000) as i64,
            publisher,
        )
    };
    adopt_selection(session, &result.state).map_err(db)?;
    *auction = result.state.auction;
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |failure| failure.error)));
    }
    if result.completed {
        session.growth_welcome_pending = growth_welcome;
        panda_delivery::clear_selection(session);
        session.assault_attachment.clear();
        session.channel_reconnect = false;
        session.selected = result
            .state
            .selected
            .as_ref()
            .map(|row| {
                crate::selection_switch::source_selected_physical(&result.state.snapshot, row)
            })
            .transpose()
            .map_err(db)?;
        if crate::campaign86::s_profile()
            && let Some(r) = session.selected.as_ref()
        {
            writer.set_growth_points(
                crate::growth_points::balance(&r.state().map_err(db)?).map_err(db)?,
            );
        }
        // Only an actual completed C4 can retire a previous role marker.
        // Source initial active entry may persist Jar03.Day before C1715,
        // even when the operator closes before the first ready heartbeat.
        session.live_activity.clear_jar_progress();
        if !jar_progress_selection_schedule.jar_progress_default_closed
            || services.journey_schedule.current() != *jar_progress_selection_schedule
        {
            if let Some(row) = session.selected.as_ref() {
                session
                    .live_activity
                    .jar_progress_mark_unverified_selection(row.id);
            }
        }
        if let Some(row) = session.selected.as_ref() {
            session.weekly_mission_selection =
                Some((row.id, jar_progress_selection_schedule.clone()));
            session
                .world_tree
                .completed_selection(row.id, world_tree_profile.as_ref().cloned());
            session
                .pixel_entry
                .completed_selection(row.id, pixel_profile.as_ref().cloned());
            session
                .miang_refusal
                .completed_selection(row.id, miang_profile.as_ref().cloned());
            session
                .epic_choice_refusal
                .completed_selection(row.id, epic_choice_profile.as_ref().cloned());
            session
                .knight_history
                .completed_selection(row.id, knight_profile.as_ref().cloned());
            session
                .elf_song_default
                .completed_selection(row.id, elf_song_profile.as_ref().cloned());
            session
                .jewel_refusal
                .completed_selection(row.id, jewel_profile.as_ref().cloned());
            session
                .world_tree_portal
                .completed_selection(row.id, portal_profile.as_ref().cloned());
            session
                .forest_first_display
                .completed_selection(row.id, forest_display_profile.as_ref().cloned());
            session
                .battlepass_first_page
                .completed_selection(row.id, battlepass_profile.as_ref().cloned());
            session.jar_quote.retire();
            session
                .honey_first
                .completed_selection(row.id, honey_profile.as_ref().cloned());
            session.flower_default.completed_selection(
                &row.account_id,
                row.id,
                flower_profile.as_ref().cloned(),
            );
            session
                .airship_first_fleet
                .completed_selection(row.id, airship_profile.as_ref().cloned());
            session
                .jar_free_wood
                .completed_selection(row.id, wood_profile.as_ref().cloned());
            session
                .fruit_welfare
                .completed_selection(row.id, fruit_profile.as_ref().cloned());
        }
        cache_selected_resume_view(session, &result.state.snapshot);
        session.options_sent = true;
        session.completion_projection_character = None;
        if services
            .journey_schedule
            .current()
            .destiny_default_read_only
            && session.room_runtime.phase == "Town"
        {
            session.destiny_default_selection = session.selected.as_ref().map(|row| row.id);
        }
        if services.journey_schedule.current().enabled {
            drop(auction);
            journey_login(session, services, now)?;
            journey_publish(writer, session, services, now)?;
            journey_time(session, services, now, false, false)?;
        }
    } else if let Some(row) = session.selected.as_ref() {
        // A partially adopted but incomplete selection is not a verified
        // closed C4. Never erase the previous role's denial on failure.
        session
            .live_activity
            .jar_progress_mark_unverified_selection(row.id);
        session.weekly_mission_lifecycle.selected(
            row.id,
            crate::weekly_mission_default_lifecycle::WeeklyDefaultProfile::Unsupported,
            false,
        );
    }
    Ok(true)
}

fn adopt_ordinary(
    session: &mut Session,
    state: &crate::ordinary3_session::OrdinarySessionState,
) -> Result<(), StoreError> {
    session.recent_emotes.clear();
    let current = state
        .snapshot
        .characters
        .iter()
        .find(|row| row.id == state.character.id && row.account_id == state.character.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let logical = crate::selection_switch::source_selected_runtime(&state.snapshot, current)?;
    let fixed_revision = crate::selection_session::fixed_view_revision(
        &state.snapshot,
        &state.character.account_id,
    )?;
    let retain_old_token = session
        .roster_authority
        .get(&current.id)
        .is_some_and(|old| old.fixed_revision != fixed_revision && old.row == state.character);
    if !retain_old_token {
        // The ordinary core uses the original positive fixed-material view.
        // The socket's other handlers use the physical SQL row. Convert only
        // its exact current forward projection; a stale logical Selected must
        // not be silently replaced with a new physical row or pool token.
        session.selected = Some(if state.character == logical {
            current.clone()
        } else {
            state.character.clone()
        });
        session.adopt_roster_snapshot(&state.snapshot);
        session.owner_snapshot = Some(state.snapshot.clone());
    }
    session.room_runtime = state.runtime.clone();
    session
        .endpoint
        .set_adventure(Some(state.adventure.clone()))?;
    session.journey_shown = state.journey_shown.clone();
    Ok(())
}

fn adopt_daily(
    session: &mut Session,
    state: &crate::daily_session::DailySessionState,
    saved: bool,
) -> Result<(), StoreError> {
    session.owner_snapshot = Some(state.snapshot.clone());
    session.room_runtime = state.runtime.clone();
    if saved && let Some(selected) = state.selected.as_ref() {
        let physical =
            crate::selection_switch::source_selected_physical(&state.snapshot, selected)?;
        session.selected = Some(physical.clone());
        if let Some(rostered) = session
            .roster
            .iter_mut()
            .find(|row| row.id == selected.id && row.account_id == selected.account_id)
        {
            *rostered = physical;
            session.roster_authority.insert(
                selected.id,
                crate::selection_session::RequestedRoster {
                    row: selected.clone(),
                    fixed_revision: crate::selection_session::fixed_view_revision(
                        &state.snapshot,
                        &selected.account_id,
                    )?,
                },
            );
        }
    }
    Ok(())
}

/// Source refreshes the old Selected before resolving any command, including
/// invalid C4 indices. Current-day commands retain the zero-SQL fast path.
fn refresh_daily_before_command(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: i64,
) -> io::Result<()> {
    let (Some(account), Some(selected)) = (session.account.as_ref(), session.selected.as_ref())
    else {
        return Ok(());
    };
    if selected.account_id != *account {
        return Ok(());
    }
    let before = selected.state().map_err(db)?;
    if crate::daily_fatigue::normalize_fatigue(&before, now).map_err(db)? == before {
        return Ok(());
    }
    let account = account.clone();
    let snapshot = match services.store.account_snapshot(&account) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(()),
        Err(error) => return Err(db(error)),
    };
    // RefreshDailyFatigue commits the old Selected's native raw view. An
    // unchanged public role can have a stale hidden token after account
    // credit/debit; reject that attempted CAS without mutating either row.
    let fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &account).map_err(db)?;
    let requested_revision = session
        .roster_authority
        .get(&selected.id)
        .and_then(|view| view.fixed_revision);
    if requested_revision != fixed_revision {
        return Ok(());
    }
    let selected = if let Some(previous) = session.owner_snapshot.as_ref() {
        crate::selection_switch::source_selected_runtime(previous, selected).map_err(db)?
    } else {
        selected.clone()
    };
    let initial = crate::daily_session::DailySessionState {
        snapshot,
        selected: Some(selected),
        runtime: session.room_runtime.clone(),
    };
    let result = crate::daily_session::execute(
        &services.store,
        initial,
        &crate::daily_session::DailyContext {
            account: &account,
            now,
            room_type: 128,
            has_reward_grade: true,
            epic: true,
        },
        |publication| {
            adopt_daily(session, &publication.state, publication.wrote)?;
            for packet in publication.packets {
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
            }
            Ok(())
        },
    );
    adopt_daily(session, &result.state, result.wrote).map_err(db)?;
    if let Some((_, error)) = result.failure {
        return Err(db(error));
    }
    Ok(())
}

/// The existing native ordinary listener models only the source Legacy Epic
/// room identity. Reward claims do not grant or switch entitlement tiers.
fn handle_pc_reward(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    now: u64,
) -> io::Result<()> {
    use crate::pc_rewards;
    let grade = pc_rewards::FACTORY_REWARD_GRADE;
    let packets = if !current_town_owner(session, services)? {
        pc_rewards::rejected_unowned(opcode)
    } else {
        let selected = session
            .selected
            .as_ref()
            .ok_or_else(|| db(StoreError::InvalidRecord))?
            .clone();
        let owner = selected.account_id.clone();
        let snapshot = services.store.account_snapshot(&owner).map_err(db)?;
        let previous = session
            .owner_snapshot
            .as_ref()
            .ok_or_else(|| db(StoreError::InvalidRecord))?;
        let requested = crate::selection_session::RequestedRoster {
            row: crate::selection_switch::source_selected_runtime(previous, &selected)
                .map_err(db)?,
            fixed_revision: session
                .roster_authority
                .get(&selected.id)
                .and_then(|view| view.fixed_revision),
        };
        let request_now = (now / 1000) as i64;
        let stamp_now = (services.clock.unix_millis()? / 1000) as i64;
        let candidate =
            pc_rewards::plan(&snapshot, &requested, grade, opcode, request_now, stamp_now)
                .map_err(db)?;
        let mut committed = None;
        if let Some(grant) = candidate
            && crate::period_inventory::calendar(request_now).day
                == crate::period_inventory::calendar((services.clock.unix_millis()? / 1000) as i64)
                    .day
        {
            match services.store.save_native_world_stage(
                &snapshot,
                &grant.character,
                &grant.globals,
                true,
            ) {
                Ok(prepared) => {
                    let packets = pc_rewards::accepted(
                        &prepared.snapshot,
                        &grant,
                        grade,
                        opcode,
                        request_now,
                    )
                    .map_err(db)?;
                    session.selected = Some(prepared.character);
                    session.adopt_roster_snapshot(&prepared.snapshot);
                    session.owner_snapshot = Some(prepared.snapshot);
                    committed = Some(packets);
                }
                Err(
                    StoreError::Unavailable
                    | StoreError::RevisionConflict
                    | StoreError::InvalidRecord,
                ) => {}
                Err(error) => return Err(db(error)),
            }
        }
        if let Some(packets) = committed {
            packets
        } else {
            let latest = services.store.account_snapshot(&owner).map_err(db)?;
            pc_rewards::rejected(&latest, selected.id, grade, opcode, request_now).map_err(db)?
        }
    };
    for packet in packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(())
}

/// The only currently implemented story passive-object route is the original
/// dungeon3/3146 Toby gate. C39 before C37 records a session report, while C37
/// must emit its ready prefix before the pending object may write authority.
fn run_ordinary_toby_object(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: Option<&[u8]>,
    now: i64,
) -> io::Result<bool> {
    if session.room_runtime.dungeon_id != 3
        || match body {
            Some(body) => body.get(..4) != Some(13099u32.to_le_bytes().as_slice()),
            None => session.room_runtime.pending_story_object.is_none(),
        }
    {
        return Ok(false);
    }
    let Some(selected) = session.selected.as_ref() else {
        return Ok(false);
    };
    let selected = selected.clone();
    let snapshot = services
        .store
        .account_snapshot(&selected.account_id)
        .map_err(db)?;
    let previous = session
        .owner_snapshot
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    // The selected physical SQL row deliberately omits the transient fixed
    // material cells. Project only its retained previous authority, never a
    // newer pool that could make the old raw Selected look current.
    let logical =
        crate::selection_switch::source_selected_runtime(previous, &selected).map_err(db)?;
    let row = crate::selection_switch::source_selected_physical(previous, &logical).map_err(db)?;
    let current_owner = ordinary_card_owner(session, services)?;
    let fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)
            .map_err(db)?;
    let current = session
        .roster_authority
        .get(&selected.id)
        .is_some_and(|view| view.fixed_revision == fixed_revision)
        && crate::ordinary3_card_session::selected_matches_current(&snapshot, &logical)
            .map_err(db)?;
    let context = crate::ordinary3_object::Ordinary3ObjectContext {
        selected: true,
        current_owner,
        now,
        siroco_chain_quest: session.room_runtime.siroco_chain_quest,
        store_ok: current,
        runtime: &session.room_runtime,
    };
    let plan = |context: &crate::ordinary3_object::Ordinary3ObjectContext<'_>| match body {
        Some(body) => crate::ordinary3_object::plan39(&snapshot, &row, body, context),
        None => crate::ordinary3_object::resume(&snapshot, &row, context),
    };
    let mut result = plan(&context).map_err(db)?;
    if !result.handled {
        return Ok(false);
    }
    if current && let Some(candidate) = result.candidate.as_ref() {
        match services
            .store
            .save_native_world_stage(&snapshot, candidate, &snapshot.globals, true)
        {
            Ok(saved) => {
                session.selected = Some(saved.character);
                session.adopt_roster_snapshot(&saved.snapshot);
                session.owner_snapshot = Some(saved.snapshot);
            }
            Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                // Original failed CommitCharacterState reports neither object
                // completion nor XP and leaves the explicit retry available.
                result = plan(&crate::ordinary3_object::Ordinary3ObjectContext {
                    store_ok: false,
                    ..context
                })
                .map_err(db)?;
            }
            Err(error) => return Err(db(error)),
        }
    }
    session.room_runtime = result.runtime;
    for packet in result.packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(true)
}

/// The dedicated object path consumes the valid source placement before
/// attempting a material save, including a miss or a failed asset save.
fn run_gate19_power_object(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: i64,
) -> io::Result<bool> {
    if !crate::ordinary3_pickup::is_gate19_power_report(&session.room_runtime, body).map_err(db)? {
        return Ok(false);
    }
    let Some(selected) = session.selected.clone() else {
        return Ok(true);
    };
    let snapshot = services
        .store
        .account_snapshot(&selected.account_id)
        .map_err(db)?;
    let previous = session
        .owner_snapshot
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let logical =
        crate::selection_switch::source_selected_runtime(previous, &selected).map_err(db)?;
    let row = crate::selection_switch::source_selected_physical(previous, &logical).map_err(db)?;
    let owner = ordinary_card_owner(session, services)?;
    let fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)
            .map_err(db)?;
    let current = session
        .roster_authority
        .get(&selected.id)
        .is_some_and(|view| view.fixed_revision == fixed_revision)
        && crate::ordinary3_card_session::selected_matches_current(&snapshot, &logical)
            .map_err(db)?;
    let context = crate::ordinary3_pickup::Gate19PowerContext {
        runtime: &session.room_runtime,
        current_owner: owner,
        store_ok: current,
        now,
    };
    let Some(mut plan) = crate::ordinary3_pickup::plan_gate19_power(
        &snapshot,
        &row,
        body,
        &context,
        &mut crate::ordinary3_combat::TrustedLootRandom,
    )
    .map_err(db)?
    else {
        return Ok(false);
    };
    if let Some(candidate) = plan.candidate.as_ref() {
        match services
            .store
            .save_native_world_stage(&snapshot, candidate, &snapshot.globals, true)
        {
            Ok(saved) => {
                session.selected = Some(saved.character);
                session.adopt_roster_snapshot(&saved.snapshot);
                session.owner_snapshot = Some(saved.snapshot);
            }
            Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                // Do not reroll or restore the consumed source object count.
                plan.packets = plan.failed_packets;
            }
            Err(error) => return Err(db(error)),
        }
    }
    session.room_runtime = plan.runtime;
    for packet in plan.packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(true)
}

/// Called only while command_gate is held. Refresh the shared world revision,
/// retaining the source Selected row and the process-wide auction cache.
fn run_ordinary_three(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    if !crate::ordinary_catalog::native_ordinary(session.room_runtime.dungeon_id) {
        return Ok(false);
    }
    let Some(row) = session.selected.clone() else {
        return Ok(false);
    };
    let story3150 = crate::story3150_entry::first_slice_active(&session.room_runtime);
    let current_owner = if (!session.room_runtime.campaign86
        && matches!(session.room_runtime.siroco_chain_quest, 3147..=3149))
        || story3150
    {
        story3147_current_town_owner(session, services)?
    } else {
        services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?
            .get(&row.id)
            == Some(&session.peer)
    };
    // This independent host currently exposes the original factory-default
    // activity/rate profile: date activity master off and GM rates at 100.
    let mut context = crate::ordinary3_session::OrdinaryCommandContext::source_factory_default(
        opcode,
        body,
        current_owner,
        &services.pickup_rules,
        (session.scene_guild, session.scene_circle),
        session.arad_refresh_at,
    );
    context.journey_visible = services.journey_schedule.current().enabled;
    if session.room_runtime.phase != "Dungeon" {
        let snapshot = session
            .owner_snapshot
            .as_ref()
            .ok_or_else(|| io::Error::other("missing ordinary guard snapshot"))?;
        let packets = crate::ordinary3_session::guard_only(
            snapshot,
            &row,
            &session.room_runtime,
            &context,
            (now / 1000) as i64,
        )
        .map_err(db)?
        .ok_or_else(|| io::Error::other("missing ordinary phase guard"))?;
        for packet in packets {
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )?;
        }
        return Ok(true);
    }
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let state = crate::ordinary3_session::OrdinarySessionState {
        snapshot,
        character: row,
        runtime: session.room_runtime.clone(),
        adventure: session
            .endpoint
            .adventure()
            .map_err(db)?
            .ok_or_else(|| io::Error::other("missing ordinary adventure cache"))?,
        auction: auction.clone(),
        journey_shown: session.journey_shown.clone(),
    };
    let execute = if story3150 {
        crate::ordinary3_session::execute_core
    } else {
        crate::ordinary3_session::execute
    };
    let result = execute(
        &services.store,
        state,
        &context,
        || (services.clock.unix_millis().unwrap_or(now) / 1000) as i64,
        |publication: crate::ordinary3_session::OrdinaryPublication| {
            adopt_ordinary(session, &publication.state)?;
            if let crate::ordinary3_session::OrdinaryStage::AdventureDay(stage) = publication.stage
            {
                share_adventure_day_stage(
                    session,
                    services,
                    stage,
                    &publication.state.snapshot,
                    &publication.state.adventure,
                    (now / 1000) as i64,
                )
                .map_err(|_| StoreError::Unavailable)?;
            }
            *auction = publication.state.auction;
            for packet in publication.packets {
                observe_full_rest_profile(session, services, &packet)
                    .map_err(|_| StoreError::Unavailable)?;
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
            }
            Ok(())
        },
    );
    adopt_ordinary(session, &result.state).map_err(db)?;
    *auction = result.state.auction;
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |failure| failure.error)));
    }
    Ok(true)
}

/// Source C40 is runtime-only. C41 commits one canonical coin deduction,
/// then adopts the saved role and the life flag before any publication.
/// Admit only explicitly supported ordinary base maps; party/special routes
/// need their own target membership and allowance authorities.
fn run_ordinary_life(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> io::Result<bool> {
    if !ordinary_card_scope(session) {
        return Ok(false);
    }
    let selected = session
        .selected
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let current_owner = ordinary_card_owner(session, services)?;
    let result = if opcode == 40 {
        crate::tutorial_life::plan40(selected, &session.room_runtime, current_owner, body)
            .map_err(db)?
    } else {
        let previous = session
            .owner_snapshot
            .as_ref()
            .ok_or_else(|| db(StoreError::InvalidRecord))?;
        let logical = if previous.characters.iter().any(|row| row == selected) {
            crate::selection_switch::source_selected_runtime(previous, selected).map_err(db)?
        } else {
            selected.clone()
        };
        let result =
            crate::tutorial_life::plan41(&logical, &session.room_runtime, current_owner, body, now)
                .map_err(db)?;
        if result.character.state_json != logical.state_json {
            // The source raw C41 commit sees its retained logical row and
            // hidden pool token; never reproject an old selection with a new pool.
            let snapshot = services
                .store
                .account_snapshot(&selected.account_id)
                .map_err(db)?;
            let fixed_revision =
                crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)
                    .map_err(db)?;
            let current = session
                .roster_authority
                .get(&selected.id)
                .is_some_and(|view| view.fixed_revision == fixed_revision)
                && crate::ordinary3_card_session::selected_matches_current(&snapshot, &logical)
                    .map_err(db)?;
            if !current {
                send(writer, 1, 41, &[0, 0, 0])?;
                return Ok(true);
            }
            let physical = crate::selection_switch::source_selected_physical(previous, &logical)
                .map_err(db)?;
            let candidate = crate::ordinary3_pickup::commit_candidate(
                &snapshot,
                &physical,
                result.character.state().map_err(db)?,
                now,
            )
            .map_err(db)?;
            match services.store.save_native_world_stage(
                &snapshot,
                &candidate,
                &snapshot.globals,
                true,
            ) {
                Ok(saved) => {
                    session.selected = Some(saved.character);
                    session.adopt_roster_snapshot(&saved.snapshot);
                    session.owner_snapshot = Some(saved.snapshot);
                }
                Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                    // Original CommitCharacterState catches this failure;
                    // the dead flag and the unspent coins remain retryable.
                    send(writer, 1, 41, &[0, 0, 0])?;
                    return Ok(true);
                }
                Err(error) => return Err(db(error)),
            }
        }
        result
    };
    if current_owner && crate::campaign86::k_profile() && !result.packets.is_empty() {
        session.solo_death = crate::tutorial_life::SoloDeath::observe(
            session.solo_death,
            result.character.id,
            &result.runtime,
            session.ordinary_run.is_none(),
            services.clock.monotonic_millis()?,
        );
    }
    session.room_runtime = result.runtime;
    for packet in result.packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(true)
}

// Called under the command gate and the player's session lock, on both idle
// wakeups and incoming frames. A busy client must not starve the deadline.
fn poll_solo_death(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<bool> {
    if session.solo_death.is_none()
        || !crate::tutorial_life::SoloDeath::poll(
            &mut session.solo_death,
            session.selected.as_ref().map(|row| row.id),
            &session.room_runtime,
            session.ordinary_run.is_none(),
            services.clock.monotonic_millis()?,
        )
        || !ordinary_card_owner(session, services)?
    {
        return Ok(false);
    }
    let now = services.clock.unix_millis()?;
    if !run_ordinary_card_dispatch(writer, session, services, 42, &[], now)?
        || session.room_runtime.phase != "Town"
    {
        return Ok(false);
    }
    observe_town_title(writer, session, services)?;
    sync_peer_binding(session, services)?;
    sync_town_presence(session, services, 42, &[], now, false)?;
    Ok(true)
}

// Only independently implemented ordinary base routes enter the card planner.
// Quest mazes and special runs keep their own dispatch paths.
fn ordinary_card_scope(session: &Session) -> bool {
    session.selected.is_some()
        && crate::ordinary_catalog::native_ordinary(session.room_runtime.dungeon_id)
        && session.room_runtime.active_dungeon_route.is_none()
        && session.room_runtime.siroco_chain_quest == 0
}

fn ordinary_card_clock(
    services: &Services,
) -> io::Result<crate::ordinary3_card_dispatch::CardDispatchClock> {
    Ok(crate::ordinary3_card_dispatch::CardDispatchClock {
        card: crate::ordinary3_card_session::CardClock::from_unix_millis(
            services.clock.unix_millis()?,
        )
        .map_err(db)?,
        monotonic: services.clock.monotonic_millis()?,
    })
}

fn ordinary_card_state(
    session: &Session,
    services: &Services,
    auction: Option<crate::store::JourneyDocument>,
) -> io::Result<crate::ordinary3_session::OrdinarySessionState> {
    let selected = session
        .selected
        .as_ref()
        .ok_or_else(|| io::Error::other("missing ordinary card selected row"))?;
    // Recover the source logical projection using the retained authority,
    // never a freshly fetched pool which could mask an obsolete raw Selected.
    let row = if let Some(previous) = session.owner_snapshot.as_ref()
        && previous.characters.iter().any(|row| row == selected)
    {
        crate::selection_switch::source_selected_runtime(previous, selected).map_err(db)?
    } else {
        selected.clone()
    };
    Ok(crate::ordinary3_session::OrdinarySessionState {
        snapshot: services
            .store
            .account_snapshot(&row.account_id)
            .map_err(db)?,
        character: row,
        runtime: session.room_runtime.clone(),
        adventure: session
            .endpoint
            .adventure()
            .map_err(db)?
            .ok_or_else(|| io::Error::other("missing ordinary adventure cache"))?,
        auction,
        journey_shown: session.journey_shown.clone(),
    })
}

fn ordinary_card_owner(session: &Session, services: &Services) -> io::Result<bool> {
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    Ok(services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?
        .get(&row.id)
        == Some(&session.peer))
}

fn ordinary_card_settlement_inputs(
    state: &crate::ordinary3_session::OrdinarySessionState,
    now: u64,
    guild_present: bool,
) -> io::Result<crate::ordinary3_card_dispatch::CardSettlementInputs> {
    let row = state.character.state().map_err(db)?;
    let fatigue = crate::daily_fatigue::normalize_fatigue(&row, (now / 1000) as i64).map_err(db)?;
    let limit = row["fatigue_limit"].as_i64().unwrap_or(156);
    let remaining = fatigue["fatigue"]
        .as_i64()
        .map_or(156, |value| value.clamp(0, limit.max(0)));
    // The existing independent host advertises SoloPerks.Legacy (QQ grade S,
    // no black diamond). No activity master or event-bound ring is loaded.
    let fruit = row["fruit_clear_exp_until_ms"]
        .as_i64()
        .is_some_and(|until| until > 0 && until as u64 > now);
    Ok(crate::ordinary3_card_dispatch::CardSettlementInputs {
        boosts: crate::ordinary3_settlement::ClearBoosts {
            reward_grade: true,
            fruit,
            ..Default::default()
        },
        activities_master_enabled: false,
        guild_present,
        guild_solo: false,
        opal_active: false,
        remaining_fatigue: remaining.clamp(0, i64::from(u16::MAX)) as u16,
        fatigue_limit: limit.clamp(0, i64::from(u16::MAX)) as u16,
    })
}

/// The caller holds command_gate. This complete wrapper owns both auto ticks,
/// core, the ordinary rest/recovery hooks, the common adventure suffix and
/// readiness. The socket must not repeat its legacy post_dispatch for it.
fn run_ordinary_card_dispatch(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    // This is a separately admitted source story settlement/return, not
    // an expansion of the ordinary base card scope or other story commands.
    let story3145 = session.selected.is_some()
        && session.room_runtime.legacy_story(3145)
        && session.room_runtime.active_dungeon_route.is_some()
        && session.room_runtime.phase == "Dungeon"
        && (opcode == 46 || opcode == 42 && session.room_runtime.settlement_started);
    let story3146 = session.selected.is_some()
        && session.room_runtime.legacy_story(3146)
        && session.room_runtime.story3146_terminal.is_some()
        && session.room_runtime.phase == "Dungeon"
        && (opcode == 46 || opcode == 42 && session.room_runtime.story3146_settled.is_some());
    let story3147 = session.selected.is_some()
        && session.room_runtime.legacy_story(3147)
        && session.room_runtime.dungeon_id == 6
        && ((session.room_runtime.story3147_terminal.is_some()
            && session.room_runtime.phase == "Dungeon"
            && (opcode == 46
                || opcode == 42
                    && (session.room_runtime.story3147_settled.is_some()
                        || session.room_runtime.settlement_started
                            && !session.room_runtime.settlement_published
                            && session.room_runtime.op31_sent)))
            || (opcode == 42
                && body.is_empty()
                && session.room_runtime.story3147_entry.is_some()
                && session.room_runtime.story3147_terminal.is_none()
                && session.room_runtime.story3147_settled.is_none()
                && matches!(
                    session.room_runtime.phase.as_str(),
                    "DungeonSelect" | "Dungeon"
                )
                && !session.room_runtime.settlement_started
                && !session.room_runtime.settlement_published
                && !session.room_runtime.op31_sent));
    let story3148 = session.selected.is_some()
        && session.room_runtime.legacy_story(3148)
        && session.room_runtime.dungeon_id == 9
        && session.room_runtime.story3148_terminal.is_some()
        && session.room_runtime.phase == "Dungeon"
        && (opcode == 46 || opcode == 42 && session.room_runtime.story3148_settled.is_some());
    let story3149 = session.selected.is_some()
        && session.room_runtime.legacy_story(3149)
        && session.room_runtime.dungeon_id == 7
        && session.room_runtime.story3149_terminal.is_some()
        && session.room_runtime.phase == "Dungeon"
        && (opcode == 46 || opcode == 42 && session.room_runtime.story3149_settled.is_some());
    let story3150 = session.selected.is_some()
        && session.room_runtime.legacy_story(3150)
        && session.room_runtime.dungeon_id == 8
        && session.room_runtime.story3150_terminal.is_some()
        && session.room_runtime.phase == "Dungeon"
        && matches!(opcode, 46 | 42);
    let campaign = session.room_runtime.campaign86
        && matches!(opcode, 46 | 69..=72 | 42)
        && session.room_runtime.settlement_started;
    if (!ordinary_card_scope(session)
        && !campaign
        && !story3145
        && !story3146
        && !story3147
        && !story3148
        && !story3149
        && !story3150)
        || !matches!(opcode, 39 | 42 | 43 | 46 | 69 | 70 | 71 | 72 | 1715)
        || matches!(opcode, 39 | 43) && session.room_runtime.phase != "Dungeon"
        || opcode == 1715 && !body.is_empty()
        || opcode == 42
            && !matches!(
                session.room_runtime.phase.as_str(),
                "Town" | "DungeonSelect" | "Dungeon"
            )
    {
        return Ok(false);
    }
    let owner = if story3147 || story3148 || story3149 || story3150 {
        story3147_current_town_owner(session, services)?
    } else {
        ordinary_card_owner(session, services)?
    };
    if !owner {
        // Retired peers retain the common guard and heartbeat behavior.
        return Ok(false);
    }
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let state = ordinary_card_state(session, services, auction.clone())?;
    let settlement = (opcode == 46
        || (campaign && matches!(opcode, 42 | 72) && !session.room_runtime.settlement_published)
        || (story3150 && opcode == 42 && !session.room_runtime.settlement_published)
        || (story3147
            && opcode == 42
            && session.room_runtime.story3147_settled.is_none()
            && session.room_runtime.story3147_terminal.is_some()
            && session.room_runtime.settlement_started
            && !session.room_runtime.settlement_published))
        .then(|| ordinary_card_settlement_inputs(&state, now, session.scene_guild != 0))
        .transpose()?;
    let mut command = crate::ordinary3_session::OrdinaryCommandContext::source_factory_default(
        opcode,
        body,
        owner,
        &services.pickup_rules,
        (session.scene_guild, session.scene_circle),
        session.arad_refresh_at,
    );
    // The full ordinary card dispatcher owns the real C43 route. It must
    // receive the same active Journey authority as the narrow core route.
    command.journey_visible = services.journey_schedule.current().enabled;
    command.fd72_stale_ground_feedback = true;
    if opcode == 39
        && crate::ordinary3_pickup::is_gate19_power_report(&session.room_runtime, body)
            .map_err(db)?
    {
        command.scene_power_authority =
            session
                .roster_authority
                .get(&state.character.id)
                .map(|view| crate::ordinary3_session::ScenePowerAuthority {
                    fixed_revision: view.fixed_revision,
                });
    }
    let context = crate::ordinary3_card_dispatch::CardDispatchContext {
        command,
        free_fatigue: false,
        settlement,
    };
    let initial_clock = ordinary_card_clock(services)?;
    let dispatch_state = crate::ordinary3_card_dispatch::CardDispatchState {
        ordinary: state,
        rest: session.rest_cache.clone(),
    };
    let clock = || ordinary_card_clock(services).unwrap_or(initial_clock);
    let publish = |publication: crate::ordinary3_card_dispatch::CardDispatchPublication| {
        adopt_ordinary(session, &publication.state.ordinary)?;
        if matches!(opcode, 42 | 72)
            && publication.stage == crate::ordinary3_card_dispatch::CardDispatchStage::Exit
        {
            crate::ordinary_recovery::clear_after_ordinary_exit(
                &mut session.ordinary_recovery_ready,
                &publication.state.ordinary.runtime.phase,
                &publication.packets,
            );
        }
        session.rest_cache = publication.state.rest;
        if let crate::ordinary3_card_dispatch::CardDispatchStage::Common(
            crate::ordinary3_session::OrdinaryStage::AdventureDay(stage),
        ) = publication.stage
        {
            share_adventure_day_stage(
                session,
                services,
                stage,
                &publication.state.ordinary.snapshot,
                &publication.state.ordinary.adventure,
                (now / 1000) as i64,
            )
            .map_err(|_| StoreError::Unavailable)?;
        }
        *auction = publication.state.ordinary.auction;
        for packet in publication.packets {
            writer
                .write_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
                .map_err(|_| StoreError::Unavailable)?;
        }
        Ok(())
    };
    let result = if story3150 {
        crate::ordinary3_card_dispatch::execute_story3150(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else if story3149 {
        crate::ordinary3_card_dispatch::execute_story3149(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else if story3148 {
        crate::ordinary3_card_dispatch::execute_story3148(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else if story3147 {
        crate::ordinary3_card_dispatch::execute_story3147(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else if story3146 {
        crate::ordinary3_card_dispatch::execute_story3146(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else if story3145 {
        crate::ordinary3_card_dispatch::execute_story3145(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else if opcode == 1715 {
        crate::ordinary3_card_dispatch::execute_without_appearance(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    } else {
        crate::ordinary3_card_dispatch::execute(
            &services.store,
            dispatch_state,
            &context,
            clock,
            publish,
        )
    };
    adopt_ordinary(session, &result.state.ordinary).map_err(db)?;
    session.rest_cache = result.state.rest;
    *auction = result.state.ordinary.auction;
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |failure| failure.error)));
    }
    if opcode == 1715 {
        finish_town_appearance(writer, session, services, opcode, body, now)?;
    }
    Ok(true)
}

/// The actual Source idle/pre/post hook, not a synthetic heartbeat. Its caller
/// holds the same command gate used by manual claims. No rest, adventure or
/// appearance suffix runs as a side effect of an idle automatic grant.
fn poll_ordinary_card_locked(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    if !(ordinary_card_scope(session)
        || session.room_runtime.campaign86 && session.room_runtime.settlement_published)
        || !ordinary_card_owner(session, services)?
    {
        return Ok(());
    }
    let at = ordinary_card_clock(services)?;
    if crate::ordinary3_cards::next_automatic_wait_millis(
        &session.room_runtime,
        &session.room_runtime.cards,
        at.card.ticks,
    ) != Some(0)
    {
        return Ok(());
    }
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let state = ordinary_card_state(session, services, auction.clone())?;
    let result = crate::ordinary3_card_session::execute(
        &services.store,
        state,
        &crate::ordinary3_card_session::CardCommandContext {
            action: crate::ordinary3_card_session::CardCommandAction::Automatic {
                poll_ticks: at.card.ticks,
            },
            body: &[],
            current_owner: true,
        },
        || ordinary_card_clock(services).unwrap_or(at).card,
        |publication| {
            adopt_ordinary(session, &publication.state)?;
            *auction = publication.state.auction;
            for packet in publication.packets {
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
            }
            Ok(())
        },
    );
    adopt_ordinary(session, &result.state).map_err(db)?;
    *auction = result.state.auction;
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |failure| failure.error)));
    }
    Ok(())
}

/// ObserveTownTitleAsync's two actual dispatch boundaries. Save the durable
/// objective before sending any quest projection or activity notification.
fn observe_town_title(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    if session.room_runtime.phase != "Town"
        || session.channel_reconnect
        || session.selected.as_ref().is_none_or(|r| r.level < 10)
        || !current_town_owner(session, services)?
    {
        session.title_stay = None;
        return Ok(());
    }
    let row = session.selected.as_ref().expect("town owner").clone();
    let tick = services.clock.monotonic_millis()?;
    if session
        .title_stay
        .as_ref()
        .is_none_or(|stay| stay.character != row.id || stay.account != row.account_id)
    {
        session.title_stay = Some(TownTitleStay {
            character: row.id,
            account: row.account_id.clone(),
            started: tick,
            credited: false,
        });
        return Ok(());
    }
    let stay = session.title_stay.as_mut().expect("sample");
    if stay.credited || tick.saturating_sub(stay.started) < 18_000_000 {
        return Ok(());
    }
    let now = (services.clock.unix_millis()? / 1000) as i64;
    let saved = match crate::town_title::record(&services.store, &row, now).map_err(db)? {
        crate::town_title::Outcome::Already => {
            stay.credited = true;
            return Ok(());
        }
        crate::town_title::Outcome::Deferred => return Ok(()),
        crate::town_title::Outcome::Saved(saved) => saved,
    };
    stay.credited = true;
    session.selected = Some(saved.character.clone());
    session.owner_snapshot = Some(saved.snapshot.clone());
    session.adopt_roster_snapshot(&saved.snapshot);
    let packets = crate::town_title::notifications(&saved, now).map_err(db)?;
    crate::town_title::publish(&packets, |packet| {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    })?;
    Ok(())
}

// Journey uses the existing process-wide auction cache, never a second
// authoritative document. All calls run under the existing command gate.
fn journey_time(
    session: &mut Session,
    services: &Services,
    now: u64,
    leaving: bool,
    flush: bool,
) -> io::Result<()> {
    if !services.journey_schedule.current().enabled
        || !current_town_owner(session, services)?
        || !matches!(
            session.room_runtime.phase.as_str(),
            "Town" | "Dungeon" | "DungeonSelect"
        )
    {
        session.journey_sample = None;
        return Ok(());
    }
    let row = session.selected.as_ref().expect("current owner");
    let tick = services.clock.monotonic_millis()?;
    let at = i64::try_from(now).map_err(io::Error::other)?;
    let next = (row.id, tick, at);
    let Some((id, prior_tick, prior_at)) = session.journey_sample else {
        session.journey_sample = (!leaving).then_some(next);
        return Ok(());
    };
    if id != row.id || tick < prior_tick || at < prior_at {
        session.journey_sample = (!leaving).then_some(next);
        return Ok(());
    }
    if tick == prior_tick || at == prior_at || !leaving && !flush && tick - prior_tick < 60_000 {
        if leaving {
            session.journey_sample = None;
        }
        return Ok(());
    }
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut cache,
    )
    .map_err(db)?;
    let cached = cache
        .as_ref()
        .ok_or_else(|| io::Error::other("missing auction cache"))?;
    let (document, due) = crate::journey::NativeJourneyCatalog::pinned()
        .map_err(db)?
        .plan_explore_time(
            cached.document.as_ref(),
            &row.account_id,
            prior_at.max(at - (tick - prior_tick)),
            at,
        )
        .map_err(db)?;
    if let Ok(saved) = services.store.commit_auction_document(cached, document) {
        *cache = Some(saved);
        session.journey_sample = (!leaving).then_some(next);
        if due
            && !leaving
            && let Some(shown) = session.journey_shown.as_mut()
            && shown.character == row.id
        {
            shown.refresh = true;
        }
    }
    Ok(())
}
fn journey_login(session: &mut Session, services: &Services, now: u64) -> io::Result<()> {
    if !services.journey_schedule.current().enabled || !current_town_owner(session, services)? {
        return Ok(());
    }
    let row = session.selected.as_ref().expect("current owner");
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut cache,
    )
    .map_err(db)?;
    let cached = cache
        .as_ref()
        .ok_or_else(|| io::Error::other("missing auction cache"))?;
    let context = crate::journey::JourneyContext {
        owner: &row.account_id,
        selected: true,
        current_owner: true,
        visible389: true,
        entered: false,
        forest: false,
        count: 1,
        shown: session.journey_shown.as_ref(),
    };
    let catalog = crate::journey::NativeJourneyCatalog::pinned().map_err(db)?;
    if let Some(change) = catalog
        .plan_fact(
            cached.document.as_ref(),
            row,
            &context,
            crate::journey::JourneyFact::Login,
            (now / 1000) as i64,
        )
        .map_err(db)?
        && let Ok(saved) = services.store.commit_journey(cached, change)
    {
        *cache = Some(saved.document);
        session.journey_shown = saved.shown;
    }
    Ok(())
}
/// EventFatigueAsync runs after a successful ordinary core publication and
/// the common automatic-card hook. Its independent document save cannot
/// undo the already paid fatigue or cause an entry ACK to be replayed.
fn journey_fatigue(
    session: &mut Session,
    services: &Services,
    before: &CharacterRecord,
    now: u64,
) -> io::Result<()> {
    if !services.journey_schedule.current().enabled
        || !crate::ordinary_catalog::native_ordinary(session.room_runtime.dungeon_id)
        || !current_town_owner(session, services)?
    {
        return Ok(());
    }
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == before.id && r.account_id == before.account_id)
    else {
        return Ok(());
    };
    // Exact Source GetFatigueAt fallback for unreadable legacy values.
    let at = (now / 1000) as i64;
    let remaining = |row: &CharacterRecord| -> i32 {
        let Ok(state) = row.state() else {
            return 156;
        };
        let limit = state["fatigue_limit"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(156)
            .max(0);
        crate::daily_fatigue::normalize_fatigue(&state, at)
            .ok()
            .and_then(|s| s["fatigue"].as_i64().and_then(|n| i32::try_from(n).ok()))
            .map_or(156, |n| n.clamp(0, limit))
    };
    let used = remaining(before) - remaining(row);
    if used <= 0 {
        return Ok(());
    }
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut cache,
    )
    .map_err(db)?;
    let cached = cache
        .as_ref()
        .ok_or_else(|| io::Error::other("missing auction cache"))?;
    let context = crate::journey::JourneyContext {
        owner: &row.account_id,
        selected: true,
        current_owner: true,
        visible389: true,
        entered: false,
        forest: false,
        count: used,
        shown: session.journey_shown.as_ref(),
    };
    let catalog = crate::journey::NativeJourneyCatalog::pinned().map_err(db)?;
    if let Some(change) = catalog
        .plan_fact(
            cached.document.as_ref(),
            row,
            &context,
            crate::journey::JourneyFact::Fatigue,
            at,
        )
        .map_err(db)?
        && let Ok(saved) = services.store.commit_journey(cached, change)
    {
        *cache = Some(saved.document);
        session.journey_shown = saved.shown;
    }
    Ok(())
}

/// Shared account book, source TownBurst and 1715 week-rollover only.
fn weekly_publish(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    entering: bool,
) -> io::Result<()> {
    if !services.journey_schedule.current().weekly_enabled {
        return Ok(());
    }
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    weekly_publish_locked(writer, session, services, &mut cache, entering)
}
fn weekly_publish_locked(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    cache: &mut Option<crate::store::JourneyDocument>,
    entering: bool,
) -> io::Result<()> {
    if !services.journey_schedule.current().weekly_enabled
        || !current_town_owner(session, services)?
        || session.room_runtime.phase != "Town"
    {
        return Ok(());
    }
    let row = session.selected.as_ref().expect("current selected owner");
    if row.level < 1 {
        return Ok(());
    }
    let now = (services.clock.unix_millis()? / 1000) as i64;
    let day = crate::journey::service_day(now).map_err(db)?;
    if session
        .weekly_clock
        .as_ref()
        .is_none_or(|c| c.character != row.id)
    {
        if !entering {
            return Ok(());
        }
        session.weekly_clock = Some(crate::weekly_attendance::WeekClock::new(row.id));
    }
    let clock = session.weekly_clock.as_mut().expect("weekly clock");
    if !entering
        && (clock.town_day < 0
            || day <= clock.town_day
            || ((day - 3) / 7) <= ((clock.town_day - 3) / 7))
    {
        if day > clock.town_day {
            clock.town_day = day;
        }
        return Ok(());
    }
    // Source TownBurst samples before publishing, but heartbeat rollover
    // advances TownDay only after its publication returns normally.
    if entering {
        clock.town_day = day;
    }
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    crate::ordinary3_session::initialize_shared_auction_cache(&services.store, &snapshot, cache)
        .map_err(db)?;
    let saved = cache
        .as_mut()
        .ok_or_else(|| io::Error::other("missing shared auction cache"))?;
    let Some(projection) = crate::weekly_attendance::plan(
        saved.document.as_ref(),
        row,
        &session.roster,
        day,
        services.journey_schedule.current().weekly_start_day,
        clock.stamp_week,
    )
    .map_err(db)?
    else {
        clock.town_day = day;
        return Ok(());
    };
    let Ok(projection) =
        crate::weekly_attendance::commit_projection(&services.store, saved, projection)
    else {
        clock.town_day = day;
        return Ok(());
    };
    crate::weekly_attendance::publish(projection, clock, |packet| {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    })?;
    clock.town_day = day;
    Ok(())
}
fn weekly_claim(
    opcode: u16,
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    use crate::weekly_attendance::{self, StampResult};
    let current = current_town_owner(session, services)?;
    let enabled = services.journey_schedule.current().weekly_enabled;
    let mut send_packet = |packet: &crate::town_entry::EntryPacket| {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    };
    if !current {
        if opcode == 681 {
            return StampResult::rejected("").publish_finish_for(opcode, body, false, send_packet);
        }
        return Ok(());
    }
    let valid = if opcode == 1107 {
        body.len() == 13
    } else {
        body.len() == 16 && body[4..].iter().all(|b| *b == 0)
    };
    let initial_reason = if !valid {
        "请重新打开签到窗口。"
    } else if !enabled {
        "活动未开启。"
    } else {
        "请回到城镇后再领。"
    };
    if !enabled {
        return StampResult::rejected(initial_reason).publish_finish_for(
            opcode,
            body,
            true,
            send_packet,
        );
    }
    let row = session.selected.as_ref().expect("current selected owner");
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut auction,
    )
    .map_err(db)?;
    let cache = auction
        .as_mut()
        .ok_or_else(|| io::Error::other("missing shared auction cache"))?;
    let now = (now / 1000) as i64;
    let day = crate::journey::service_day(now).map_err(db)?;
    let stamp = if valid && session.room_runtime.phase == "Town" {
        let planner = if opcode == 1107 {
            weekly_attendance::plan_stamp
        } else {
            weekly_attendance::plan_total
        };
        let plan = planner(
            cache.document.as_ref(),
            row,
            &session.roster,
            day,
            services.journey_schedule.current().weekly_start_day,
            now,
        )
        .map_err(db)?;
        weekly_attendance::commit_stamp(&services.store, cache, plan, row, now).map_err(db)?
    } else {
        StampResult::rejected(initial_reason)
    };
    let current = stamp.publish_prefix(&mut send_packet)?;
    if current {
        if session
            .weekly_clock
            .as_ref()
            .is_none_or(|c| c.character != row.id)
        {
            session.weekly_clock = Some(weekly_attendance::WeekClock::new(row.id));
        }
        let clock = session.weekly_clock.as_mut().expect("weekly clock");
        if let Some(projection) = weekly_attendance::plan(
            cache.document.as_ref(),
            row,
            &session.roster,
            day,
            services.journey_schedule.current().weekly_start_day,
            clock.stamp_week,
        )
        .map_err(db)?
            && let Ok(projection) =
                weekly_attendance::commit_projection(&services.store, cache, projection)
        {
            weekly_attendance::publish(projection, clock, &mut send_packet)?;
        }
    }
    stamp.publish_finish_for(opcode, body, current, send_packet)
}
fn journey_publish(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    session.journey_shown = None;
    if !services.journey_schedule.current().enabled
        || !current_town_owner(session, services)?
        || session.room_runtime.phase != "Town"
    {
        return Ok(());
    }
    let row = session.selected.as_ref().expect("current owner");
    if row.level < 1 {
        return Ok(());
    }
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let dismantled = snapshot.globals["AdventureAccounts"][&row.account_id]["JourneyDismantled"]
        .as_i64()
        .unwrap_or(0);
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut cache,
    )
    .map_err(db)?;
    let cached = cache
        .as_ref()
        .ok_or_else(|| io::Error::other("missing auction cache"))?;
    let projection = crate::journey::NativeJourneyCatalog::pinned()
        .map_err(db)?
        .projection(
            cached.document.as_ref(),
            row,
            (now / 1000) as i64,
            services.journey_schedule.current().revision,
            dismantled,
        )
        .map_err(db)?;
    if let Ok(saved) = services.store.commit_journey_projection(cached, projection) {
        saved.publish(&mut cache, &mut session.journey_shown, |packet| {
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
        })?;
    }
    Ok(())
}
fn journey_rollover(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    if !services.journey_schedule.current().enabled {
        return Ok(());
    }
    journey_time(session, services, now, false, false)?;
    let current = current_town_owner(session, services)?;
    let dismantled = if let Some(row) = session
        .selected
        .as_ref()
        .filter(|_| current && session.room_runtime.phase == "Town")
    {
        services
            .store
            .account_snapshot(&row.account_id)
            .map_err(db)?
            .globals["AdventureAccounts"][&row.account_id]["JourneyDismantled"]
            .as_i64()
            .unwrap_or(0)
    } else {
        0
    };
    let decision = crate::journey::publish_decision(
        session.selected.as_ref(),
        &crate::journey::JourneyPublishContext {
            phase: &session.room_runtime.phase,
            current_owner: current,
            visible312_389: true,
            shown: session.journey_shown.as_ref(),
            schedule: services.journey_schedule.current().revision,
            dismantled,
            rollover: true,
        },
        (now / 1000) as i64,
    )
    .map_err(db)?;
    match decision {
        crate::journey::PublishDecision::Clear => session.journey_shown = None,
        crate::journey::PublishDecision::Unchanged => {}
        crate::journey::PublishDecision::Refresh { login } => {
            if login {
                journey_login(session, services, now)?;
            }
            journey_publish(writer, session, services, now)?;
        }
    }
    Ok(())
}
fn journey_request(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let current = current_town_owner(session, services)?;
    let open = current
        && session.room_runtime.phase == "Town"
        && services.journey_schedule.current().enabled;
    let valid = open && body.len() == 4;
    if valid {
        journey_time(session, services, now, false, true)?;
        journey_login(session, services, now)?;
    }
    let mut reply = vec![0; if valid { 45 } else { 47 }];
    if valid {
        reply[0] = 1;
        reply[1..5].copy_from_slice(&body[..4]);
    } else {
        reply[1..3].copy_from_slice(&19u16.to_le_bytes());
        reply[3..7].copy_from_slice(&body[..4]);
        if !current && (8..=44).contains(&body.len()) && body.len().is_multiple_of(4) {
            reply[7..7 + body.len() - 4].copy_from_slice(&body[4..]);
        }
    }
    send(writer, 1, 681, &reply)?;
    if open {
        journey_publish(writer, session, services, now)?;
    }
    Ok(())
}

fn journey_claim(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let current = current_town_owner(session, services)?;
    let open = current
        && session.room_runtime.phase == "Town"
        && services.journey_schedule.current().enabled;
    let mut ok = false;
    let mut notifications = Vec::new();
    if open && body.len() == 8 {
        journey_time(session, services, now, false, true)?;
        journey_login(session, services, now)?;
        if let Some(shown) = session.journey_shown.as_ref() {
            let row = session.selected.as_ref().expect("current owner");
            let snapshot = services
                .store
                .account_snapshot(&row.account_id)
                .map_err(db)?;
            let mut cache = services
                .auction
                .lock()
                .map_err(|_| io::Error::other("shared auction cache"))?;
            crate::ordinary3_session::initialize_shared_auction_cache(
                &services.store,
                &snapshot,
                &mut cache,
            )
            .map_err(db)?;
            let cached = cache
                .as_ref()
                .ok_or_else(|| io::Error::other("missing auction cache"))?;
            let result = crate::journey::NativeJourneyCatalog::pinned()
                .map_err(db)?
                .plan_claim(
                    cached.document.as_ref(),
                    row,
                    &crate::journey::JourneyClaimContext {
                        shown,
                        schedule: services.journey_schedule.current().revision,
                        event: u32::from_le_bytes(body[..4].try_into().expect("event")),
                        slot: i32::from_le_bytes(body[4..].try_into().expect("slot")),
                        now: (now / 1000) as i64,
                    },
                )
                .map_err(db)?;
            let reason = match result {
                crate::journey::JourneyClaim::Reject(reason) => Some(reason),
                crate::journey::JourneyClaim::Commit(plan) => {
                    match services
                        .store
                        .commit_auction_document(cached, plan.document)
                    {
                        Ok(saved) => {
                            // Commit and adopt before any alarm, receipt or ACK.
                            // Source leaves its previous view until the final window.
                            *cache = Some(saved);
                            notifications = crate::journey_rewards::committed_notifications(
                                cache
                                    .as_ref()
                                    .and_then(|d| d.document.as_ref())
                                    .ok_or_else(|| {
                                        io::Error::other("committed auction document")
                                    })?,
                                row,
                                (now / 1000) as i64,
                                plan.points,
                                plan.total,
                                &plan.letters,
                            )
                            .map_err(db)?;
                            ok = true;
                            None
                        }
                        Err(_) => Some("奖励未保存，请刷新后重试。".into()),
                    }
                }
            };
            if let Some(reason) = reason {
                crate::mailbox_commands::activity(
                    &mut notifications,
                    &format!("阿拉德流浪之旅 · {reason}"),
                    true,
                )
                .map_err(db)?;
            }
        } else {
            crate::mailbox_commands::activity(
                &mut notifications,
                "阿拉德流浪之旅 · 请按刷新后的任务列表领取。",
                true,
            )
            .map_err(db)?;
        }
    } else if current {
        let reason = if services.journey_schedule.current().enabled {
            "请在城镇重新打开流浪之旅，选择已完成的任务。"
        } else {
            "阿拉德流浪之旅当前未开启。"
        };
        crate::mailbox_commands::activity(&mut notifications, reason, true).map_err(db)?;
    }
    crate::journey_rewards::publish_claim_prefix(notifications, body, ok, |packet| {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    })?;
    if open {
        journey_publish(writer, session, services, now)?;
    }
    Ok(())
}

fn bind_channel_handoff(
    session: &mut Session,
    services: &Services,
    report: &str,
    ip: std::net::IpAddr,
    now: u64,
) -> io::Result<bool> {
    if session.account.is_some() || session.rejected || session.selected.is_some() {
        return Ok(false);
    }
    let Some(owner) = services.handoff.take(report, ip, now).map_err(db)? else {
        return Ok(false);
    };
    let snapshot = services.store.account_snapshot(&owner).map_err(db)?;
    session.account = Some(owner);
    session.verified_mac = Some(normalize_mac(report));
    session.channel_reconnect = true;
    session.adopt_roster_snapshot(&snapshot);
    session.owner_snapshot = Some(snapshot);
    Ok(true)
}

fn sync_peer_binding(session: &mut Session, services: &Services) -> io::Result<()> {
    let previous = session.friend_presence;
    let owned = session
        .selected
        .as_ref()
        .filter(|r| session.account.as_deref() == Some(r.account_id.as_str()));
    let online = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?;
    let binding = owned
        .filter(|r| online.get(&r.id) == Some(&session.peer))
        .map(|r| (r.account_id.as_str(), r.id));
    session.endpoint.bind(binding).map_err(db)?;
    drop(online);
    let view = command_selected_view(session).map_err(db)?.map(|selected| {
        crate::online_delivery::AdventureActorView {
            selected,
            phase: session.room_runtime.phase.clone(),
            guild: (session.scene_guild, session.scene_circle),
            group: session.adventure_group.clone(),
        }
    });
    session.endpoint.publish_adventure_actor(view).map_err(db)?;
    session
        .endpoint
        .set_chat_ready(matches!(
            session.room_runtime.phase.as_str(),
            "Town" | "Dungeon"
        ))
        .map_err(db)?;
    let current = session
        .endpoint
        .chat_binding()
        .map_err(db)?
        .map(|binding| binding.character);
    session.friend_presence = current;
    if previous != current {
        role_friend_delivery::refresh_changed(
            services,
            previous,
            current,
            services.clock.unix_millis()?,
        )?;
    }
    Ok(())
}

fn crafting_in_town(s: &Session) -> bool {
    s.room_runtime.phase == "Town"
        && !s.anton_channel
        && s.anton86.is_none()
        && s.ordinary_run.is_none()
        && s.room_runtime.active_dungeon_route.is_none()
        && s.room_runtime.siroco_chain_quest == 0
}

fn sync_town_presence(
    session: &Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
    disconnected: bool,
) -> io::Result<()> {
    let runtime = &session.room_runtime;
    let member = if !disconnected && runtime.phase == "Town" {
        session
            .endpoint
            .binding()
            .map_err(db)?
            .map(|binding| crate::town_presence::Member {
                binding,
                endpoint: Arc::clone(&session.endpoint),
                town: runtime.town,
                area: runtime.area,
                x: runtime.x,
                y: runtime.y,
                dir: runtime.dir,
                guild: (session.scene_guild, session.scene_circle),
                door_sent: runtime.seria_door_sent_until,
            })
    } else {
        None
    };
    let online = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?;
    let mut presence = services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town-view lock"))?;
    presence.retain_online(&online);
    let warm_adventure = session.selected.as_ref().filter(|row| {
        !disconnected
            && !session.rejected
            && session.verified_mac.is_some()
            && runtime.phase == "Town"
            && runtime.backpack_init_sent
            && !session.entry_quest_pending
            && session.arad_refresh_at == 0
            && session.arad_region == 0
            && session.account.as_deref() == Some(row.account_id.as_str())
            && online.get(&row.id) == Some(&session.peer)
    });
    drop(online);
    let failed = presence.sync(
        &services.store,
        (session.peer, &session.endpoint),
        member,
        opcode,
        body,
        ((now / 1000) as i64, services.clock.monotonic_millis()?),
    )?;
    drop(presence);
    session
        .endpoint
        .publish_warm_adventure_selection(warm_adventure)
        .map_err(db)?;
    services
        .peer_delivery_failures
        .fetch_add(failed, Ordering::AcqRel);
    Ok(())
}

/// Source OtherAdventureMembers and ShareAdventureProfile for unchanged-level
/// entry and coin material publication only. Command serialization makes validation and
/// delivery atomic with respect to online selection/retirement.
fn share_account_profile(
    session: &Session,
    services: &Services,
    snapshot: &crate::store::NativeAccountSnapshot,
    now: i64,
) -> io::Result<()> {
    let peers = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        let endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        snapshot
            .characters
            .iter()
            .filter_map(|row| {
                if row.account_id != snapshot.account.id {
                    return None;
                }
                let peer = *online.get(&row.id)?;
                if peer == session.peer {
                    return None;
                }
                Some((row.id, Arc::clone(endpoints.get(&peer)?)))
            })
            .collect::<Vec<_>>()
    };
    for (id, endpoint) in peers {
        let Some(binding) = endpoint.binding().map_err(db)? else {
            continue;
        };
        if binding.account != snapshot.account.id || binding.character != id {
            continue;
        }
        if let Err(error) =
            endpoint.share_profile(&binding, snapshot, now, services.clock.monotonic_millis()?)
        {
            // A failed target socket cannot unwind the origin's committed
            // wallet grant. Only that transport is closed; its own handler
            // still owns town/rest/festival cleanup and online removal.
            if endpoint.writer.retired() {
                services
                    .peer_delivery_failures
                    .fetch_add(1, Ordering::AcqRel);
                endpoint.retire();
            } else {
                return Err(error);
            }
        }
    }
    Ok(())
}

fn share_adventure_day_stage(
    session: &Session,
    services: &Services,
    stage: crate::adventure_day::Stage,
    snapshot: &crate::store::NativeAccountSnapshot,
    cache: &crate::adventure_session::AdventureSession,
    now: i64,
) -> io::Result<()> {
    use crate::adventure_day::Stage;
    if stage == Stage::ShareProfile {
        return share_account_profile(session, services, snapshot, now);
    }
    if stage != Stage::ShareChallenges {
        return Ok(());
    }
    let peers = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        let endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        snapshot
            .characters
            .iter()
            .filter_map(|r| {
                if r.account_id != snapshot.account.id {
                    return None;
                }
                let peer = *online.get(&r.id)?;
                if peer == session.peer {
                    return None;
                }
                Some((r.id, Arc::clone(endpoints.get(&peer)?)))
            })
            .collect::<Vec<_>>()
    };
    for (id, endpoint) in peers {
        let Some(binding) = endpoint.binding().map_err(db)? else {
            continue;
        };
        if binding.account != snapshot.account.id || binding.character != id {
            continue;
        }
        if let Err(error) = endpoint.share_day_challenges(&binding, &cache.challenges) {
            if endpoint.writer.retired() {
                services
                    .peer_delivery_failures
                    .fetch_add(1, Ordering::AcqRel);
                endpoint.retire();
            } else {
                return Err(error);
            }
        }
    }
    Ok(())
}
fn refresh_adventure_day(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    before: Option<u16>,
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        return Ok(());
    }
    let Some(row) = session.selected.clone().filter(|r| Some(r.id) == before) else {
        return Ok(());
    };
    let Some(cache) = session
        .endpoint
        .adventure()
        .map_err(db)?
        .filter(|a| a.owner == row.id)
    else {
        return Ok(());
    };
    let now = (now / 1000) as i64;
    if cache.day >= crate::journey::service_day(now).map_err(db)? {
        return Ok(());
    }
    // Original time/expedition refresh has a separate active-run domain.
    // Keep it fail-closed rather than processing a partial day refresh.
    if session.arad_refresh_at > 0 && now >= session.arad_refresh_at {
        return Err(db(StoreError::InvalidRecord));
    }
    let mut state = crate::adventure_day::DayState {
        snapshot: services
            .store
            .account_snapshot(&row.account_id)
            .map_err(db)?,
        cache,
    };
    let outcome = crate::adventure_day::refresh(
        &services.store,
        &mut state,
        &row,
        now,
        |stage, view, packets| {
            session.owner_snapshot = Some(view.snapshot.clone());
            session.endpoint.set_adventure(Some(view.cache.clone()))?;
            share_adventure_day_stage(session, services, stage, &view.snapshot, &view.cache, now)
                .map_err(|_| StoreError::Unavailable)?;
            for p in packets {
                writer
                    .write_packet(
                        MessageKey {
                            class: p.class,
                            opcode: p.opcode,
                        },
                        &p.body,
                        p.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
            }
            Ok(())
        },
    );
    session.owner_snapshot = Some(state.snapshot);
    session
        .endpoint
        .set_adventure(Some(state.cache))
        .map_err(db)?;
    outcome.map_err(|e| db(e.error))?;
    Ok(())
}

fn connection(
    mut stream: TcpStream,
    peer: u32,
    services: &Services,
    authenticated: Option<String>,
) -> io::Result<()> {
    let remote_ip = stream.peer_addr()?.ip();
    // The listener polls, but each accepted stream uses blocking, timed reads.
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let endpoint = Arc::new(PeerEndpoint::new(stream.try_clone()?)?);
    {
        let mut endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        if endpoints.contains_key(&peer) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "native peer already registered",
            ));
        }
        endpoints.insert(peer, Arc::clone(&endpoint));
    }
    let ownership = PeerOwnership {
        services,
        endpoint: Arc::clone(&endpoint),
        peer,
    };
    let mut writer = endpoint.writer.clone();
    let remote = authenticated.is_some();
    let remote_anton = remote && crate::campaign86::anton_enabled();
    let local_anton = !remote
        && std::env::var("DNF100_ANTON86_LOCAL").as_deref() == Ok("1")
        && remote_ip.is_loopback()
        && services.config.public_address.is_loopback();
    #[cfg(test)]
    let gateway_principal = crate::anton_flow_test::authenticate_qa_gateway(&mut stream)?;
    let mut welcome = login_body(peer, &services.config);
    if local_anton && std::env::var("DNF100_ANTON86_CHANNEL").as_deref() == Ok("23") {
        welcome[3] = 23;
    }
    send(&mut writer, 1, 1, &welcome)?;
    let session = Session {
        ordinary_run: None,
        solo_death: None,
        anton86: None,
        hope86: None,
        anton_channel: local_anton && welcome[3] == 23,
        peer,
        account: authenticated,
        verified_mac: None,
        channel_reconnect: false,
        rejected: false,
        list_due: None,
        options_sent: false,
        adventure_sent: false,
        adventure_group: String::new(),
        pending_adventure_name: None,
        roster: Vec::new(),
        roster_authority: BTreeMap::new(),
        selected: None,
        selected_resume_view: None,
        journey_shown: None,
        weekly_clock: None,
        live_activity: crate::live_activity_schedule::ActivitySession::default(),
        panda: panda_delivery::State::default(),
        assault_attachment: Default::default(),
        weekly_mission_lifecycle: Default::default(),
        weekly_mission_selection: None,
        world_tree: Default::default(),
        pixel_entry: Default::default(),
        miang_refusal: Default::default(),
        epic_choice_refusal: Default::default(),
        knight_history: Default::default(),
        elf_song_default: Default::default(),
        airship_first_fleet: Default::default(),
        jewel_refusal: Default::default(),
        world_tree_portal: Default::default(),
        forest_first_display: Default::default(),
        battlepass_first_page: Default::default(),
        jar_quote: Default::default(),
        honey_first: Default::default(),
        fruit_welfare: Default::default(),
        flower_default: Default::default(),
        jar_free_wood: Default::default(),
        growth_roster_designation: Default::default(),
        growth_welcome_pending: None,
        growth_lv2_confirmation: None,
        acceleration9501: None,
        returned9501: None,
        acceleration9507: None,
        acceleration9502: None,
        returned9502: None,
        acceleration9503: None,
        returned9503: None,
        returned9507: None,
        growth_welcome_return_pending: None,
        destiny_default_selection: None,
        journey_sample: None,
        title_stay: None,
        arad_refresh_at: 0,
        arad_region: 0,
        entry_quest_pending: false,
        town_login_ready_since: None,
        guild_circles: Value::Null,
        guild_creation: crate::guild::create::Intent::default(),
        guild_grade_receipts: guild_application_delivery::GradeReceipts::new()?,
        guild_paid_envelope: None,
        guild_hall_trip: None,
        room_runtime: crate::room_loading::RoomRuntime {
            phase: "Connected".to_owned(),
            ..Default::default()
        },
        scene_guild: 0,
        scene_circle: 0,
        completion_projection_character: None,
        endpoint,
        owner_snapshot: None,
        rest_cache: None,
        purify_ready_at: BTreeMap::new(),
        ordinary_recovery_ready: BTreeMap::new(),
        paid_skill_cubes: None,
        previous_event_skill: None,
        recent_emotes: Vec::new(),
        last_chat_tick: None,
        last_ordinary_horn: None,
        friend_presence: None,
        rename_replay: None,
        order_replay: None,
        terranium_window: None,
        epic_catalog_receipts: Default::default(),
        epic_liquid_receipts: Default::default(),
        epic_target_receipts: Default::default(),
        classic_clock: Default::default(),
        last_ticket_use_millis: None,
        last_airship_use: None,
        growth_ticket_post: None,
        battle_pass_view: None,
    };
    #[cfg(test)]
    let mut session = session;
    #[cfg(test)]
    if let Some(authenticated) = gateway_principal {
        session.account = Some(authenticated);
    }
    let shared_session = Arc::new(Mutex::new(session));
    let _registration = services.party_sessions.register(peer, &shared_session)?;
    let mut command_guard = None;
    // Keep explicit per-handler reborrows while this loop temporarily lends the
    // session between frames. A reference here also permits split field borrows
    // that a MutexGuard's DerefMut does not.
    #[expect(
        clippy::needless_borrow,
        reason = "preserve each command's existing session borrow boundary"
    )]
    let result = (|| -> io::Result<()> {
        let mut held_session = party_dungeon::lock(&shared_session)?;
        let mut post_dispatch: Option<DispatchPost> = None;
        loop {
            let mut session = &mut *held_session;
            if let Some(post) = post_dispatch.take() {
                observe_town_title(&mut writer, &mut session, services)?;
                if post.fatigue_before.is_none() {
                    journey_time(&mut session, services, post.now, false, false)?;
                }
                run_town_rest(
                    &mut writer,
                    &mut session,
                    services,
                    crate::store::TownRestOperation::Update,
                    post.now,
                )?;
                poll_ordinary_card_locked(&mut writer, &mut session, services)?;
                wisdom_delivery::after_entry_core(
                    &mut session,
                    services,
                    post.fatigue_before.as_ref(),
                )?;
                if let Some(before) = post.fatigue_before.as_ref() {
                    journey_fatigue(
                        &mut session,
                        services,
                        before,
                        services.clock.unix_millis()?,
                    )?;
                    journey_time(&mut session, services, post.now, false, false)?;
                }
                refresh_adventure_day(
                    &mut writer,
                    &mut session,
                    services,
                    post.adventure_before,
                    post.now,
                )?;
                finish_town_appearance(
                    &mut writer,
                    &mut session,
                    services,
                    post.opcode,
                    &post.body,
                    post.now,
                )?;
                growth_equip_ticket_delivery::post(&mut writer, &mut session, services)?;
                sync_peer_binding(&mut session, services)?;
                if post.opcode == 7
                    && let Some(marker) = session.growth_welcome_return_pending.take()
                {
                    let mut growth = std::mem::take(&mut session.growth_roster_designation);
                    growth.finish_retained_return(&session, services, marker);
                    session.growth_roster_designation = growth;
                }
                if post.opcode == 4 {
                    if let Some(growth) = session.growth_welcome_pending.take() {
                        growth_welcome_delivery::publish_actual(
                            &mut writer,
                            &mut session,
                            services,
                            growth,
                        )?;
                    }
                    let mut honey = std::mem::take(&mut session.honey_first);
                    honey_first_delivery::publish_selection(&session, services, &mut honey);
                    session.honey_first = honey;
                    let mut fruit = std::mem::take(&mut session.fruit_welfare);
                    fruit_welfare_first_delivery::publish_selection(&session, services, &mut fruit);
                    session.fruit_welfare = fruit;
                    let mut wood = std::mem::take(&mut session.jar_free_wood);
                    jar_free_wood_delivery::publish_selection(&session, services, &mut wood);
                    session.jar_free_wood = wood;
                    let mut portal = std::mem::take(&mut session.world_tree_portal);
                    world_tree_portal_delivery::publish_selection(&session, services, &mut portal);
                    session.world_tree_portal = portal;
                    let mut forest = std::mem::take(&mut session.forest_first_display);
                    let result = forest_first_display_delivery::publish_selection(
                        &mut writer,
                        &session,
                        services,
                        &mut forest,
                    );
                    session.forest_first_display = forest;
                    result?;
                    let mut page = std::mem::take(&mut session.battlepass_first_page);
                    let result = battlepass_first_page_delivery::publish_selection(
                        &mut writer,
                        &mut session,
                        services,
                        &mut page,
                    );
                    session.battlepass_first_page = page;
                    result?;
                    // Preserve actual post-binding C4 readiness before A139 observes it.
                    let mut jewel = std::mem::take(&mut session.jewel_refusal);
                    jewel_refusal_delivery::publish_selection(&session, services, &mut jewel);
                    session.jewel_refusal = jewel;
                    // Observe successful selected binding before any existing readiness marker consumption.
                    let mut miang = std::mem::take(&mut session.miang_refusal);
                    miang_refusal_delivery::publish_selection(&session, services, &mut miang);
                    session.miang_refusal = miang;
                    let mut epic = std::mem::take(&mut session.epic_choice_refusal);
                    epic_choice_refusal_delivery::publish_selection(&session, services, &mut epic);
                    session.epic_choice_refusal = epic;
                    let mut knight = std::mem::take(&mut session.knight_history);
                    knight_history_delivery::publish_selection(&session, services, &mut knight);
                    session.knight_history = knight;
                    let mut song = std::mem::take(&mut session.elf_song_default);
                    elf_song_default_delivery::publish_selection(&session, services, &mut song);
                    session.elf_song_default = song;
                    let mut flower = std::mem::take(&mut session.flower_default);
                    flower_default_delivery::publish_selection(&session, services, &mut flower);
                    session.flower_default = flower;
                    // Only an actual completed C4 with the prior own Adventure fact may publish.
                    let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                    let result = airship_first_fleet_delivery::publish_selection(
                        &mut writer,
                        &session,
                        services,
                        &mut fleet,
                    );
                    session.airship_first_fleet = fleet;
                    result?;
                    live_activity_delivery::publish_weekly_mission_selection(
                        &mut writer,
                        &mut session,
                        services,
                        post.now,
                    )?;
                    live_activity_delivery::publish_destiny_default(
                        &mut writer,
                        &mut session,
                        services,
                    )?;
                    let mut tree = std::mem::take(&mut session.world_tree);
                    let result = world_tree_delivery::publish_selection(
                        &mut writer,
                        &session,
                        services,
                        &mut tree,
                    );
                    session.world_tree = tree;
                    result?;
                    let mut pixel = std::mem::take(&mut session.pixel_entry);
                    let result = pixel_entry_delivery::publish_selection(
                        &mut writer,
                        &mut session,
                        services,
                        &mut pixel,
                    );
                    session.pixel_entry = pixel;
                    result?;
                }
                let mut honey = std::mem::take(&mut session.honey_first);
                honey_first_delivery::observe_current_owner(&session, services, &mut honey);
                session.honey_first = honey;
                let mut fruit = std::mem::take(&mut session.fruit_welfare);
                fruit_welfare_first_delivery::observe_current_owner(&session, services, &mut fruit);
                session.fruit_welfare = fruit;
                let mut wood = std::mem::take(&mut session.jar_free_wood);
                jar_free_wood_delivery::observe_current_owner(&session, services, &mut wood);
                session.jar_free_wood = wood;
                let mut tree = std::mem::take(&mut session.world_tree);
                world_tree_delivery::observe_closed_refusal_owner(&session, services, &mut tree);
                session.world_tree = tree;
                sync_town_presence(&session, services, post.opcode, &post.body, post.now, false)?;
                drop(command_guard.take());
            }
            if services.stop.load(Ordering::Acquire) {
                break;
            }
            let now = services.clock.unix_millis()?;
            if session.room_runtime.seria_motion.is_some() {
                // Idle held-door writes serialize with all actual game commands.
                let _idle_gate = services
                    .command_gate
                    .lock()
                    .map_err(|_| io::Error::other("native command gate"))?;
                live_activity_delivery::refresh(&mut session, services)?;
                poll_town_door(&mut writer, &mut session, services, now)?;
                sync_peer_binding(&mut session, services)?;
                let mut honey = std::mem::take(&mut session.honey_first);
                honey_first_delivery::observe_current_owner(&session, services, &mut honey);
                session.honey_first = honey;
                let mut fruit = std::mem::take(&mut session.fruit_welfare);
                fruit_welfare_first_delivery::observe_current_owner(&session, services, &mut fruit);
                session.fruit_welfare = fruit;
                let mut wood = std::mem::take(&mut session.jar_free_wood);
                jar_free_wood_delivery::observe_current_owner(&session, services, &mut wood);
                session.jar_free_wood = wood;
                let mut tree = std::mem::take(&mut session.world_tree);
                world_tree_delivery::observe_closed_refusal_owner(&session, services, &mut tree);
                session.world_tree = tree;
                sync_town_presence(&session, services, 0, &[], now, false)?;
            }
            let wait = crate::town_movement::held_wait_millis(
                session.selected.as_ref(),
                &session.room_runtime.movement_view(),
                services.clock.monotonic_millis()?,
            )
            .map_err(db)?;
            stream.set_read_timeout(Some(Duration::from_millis(wait)))?;
            if session.account.is_none()
                && session.list_due.is_some_and(|due| due > 0 && now >= due)
            {
                retry(&mut writer, &mut session)?;
            }
            // Only an idle peek may time out and retry. Once even one frame byte
            // is consumed, any short read closes the connection instead of losing
            // framing and treating the remainder as a fresh packet header.
            // Remote party actions may use this player's own session while
            // its reader waits. Never hold a session lock across socket reads.
            services.party_sessions.observe(session)?;
            drop(held_session);
            match stream.peek(&mut [0]) {
                Ok(0) => break,
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    // Use the same lock order for an idle tick as for a
                    // command. A slow turn must not block party delivery.
                    let _idle_guard = services
                        .command_gate
                        .lock()
                        .map_err(|_| io::Error::other("native command gate"))?;
                    held_session = party_dungeon::lock(&shared_session)?;
                    let mut session = &mut *held_session;
                    if writer.retired() {
                        break;
                    }
                    services.party_sessions.start_room(session)?;
                    if poll_solo_death(&mut writer, session, services)? {
                        continue;
                    }
                    if (remote_anton || local_anton) && session.anton86.is_some() {
                        anton86::poll(
                            &mut writer,
                            &mut session,
                            services,
                            services.clock.unix_millis()? / 1000,
                        )?;
                    }
                    if ordinary_card_scope(&session)
                        || session.room_runtime.campaign86
                            && session.room_runtime.settlement_published
                    {
                        live_activity_delivery::refresh(&mut session, services)?;
                        poll_ordinary_card_locked(&mut writer, &mut session, services)?;
                    }
                    continue;
                }
                Err(error) => return Err(error),
            }
            stream.set_read_timeout(Some(Duration::from_secs(5)))?;
            let Some(packet) = read_native_client_packet(&mut stream)? else {
                break;
            };
            stream.set_read_timeout(Some(Duration::from_millis(500)))?;
            let now = services.clock.unix_millis()?;
            command_guard = Some(
                services
                    .command_gate
                    .lock()
                    .map_err(|_| io::Error::other("native command gate"))?,
            );
            held_session = party_dungeon::lock(&shared_session)?;
            let mut session = &mut *held_session;
            if local_anton {
                eprintln!(
                    "anton-local C{} len={} area={}/{} phase={}",
                    packet.key.opcode,
                    packet.body.len(),
                    session.room_runtime.town,
                    session.room_runtime.area,
                    session.room_runtime.phase
                );
            }
            if session.classic_clock.character.is_some() {
                session
                    .classic_clock
                    .begin_frame(packet.key.opcode, 13 + packet.body.len())?;
            }
            session
                .airship_first_fleet
                .observe_trade_frame(13 + packet.body.len())?;
            if writer.retired() {
                // A peer send failure can retire this socket while its read
                // thread is waiting for the serialized command gate.
                break;
            }
            let death_returned = poll_solo_death(&mut writer, session, services)?;
            session.guild_grade_receipts.observe(packet.sequence)?;
            session.epic_catalog_receipts.observe().map_err(db)?;
            session.epic_liquid_receipts.observe().map_err(db)?;
            session.epic_target_receipts.observe().map_err(db)?;
            if death_returned && packet.key.class == 1 && matches!(packet.key.opcode, 40..=42) {
                // The timeout has already completed C42. Do not charge a late
                // coin or dispatch the same exit twice in this turn.
                if packet.key.opcode == 41 {
                    send(&mut writer, 1, 41, &[0, 0, 0])?;
                }
                drop(command_guard.take());
                continue;
            }
            if packet.key.class == 1
                && crate::campaign86::j_profile()
                && hope86::dispatch(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                )?
            {
                drop(command_guard.take());
                continue;
            }
            if (remote_anton || local_anton)
                && packet.key.class == 1
                && anton86::dispatch(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                    remote_anton,
                )?
            {
                // This early handler runs before DispatchPost is installed.
                // Release the gate here so the next command and idle tick can proceed.
                drop(command_guard.take());
                continue;
            }
            // A032 requires the actual explicit C1/C8 CharacterList lifecycle.
            // A character selection/roster mutation/retirement cannot carry
            // the old closed-origin witness into a new context.
            let mut growth_welcome_c4 =
                if packet.key.class == 1 && packet.key.opcode == 4 && packet.body == [0, 0] {
                    let mut growth = std::mem::take(&mut session.growth_roster_designation);
                    let captured =
                        growth.capture_welcome_selection(&session, services, &packet.body);
                    session.growth_roster_designation = growth;
                    captured
                } else {
                    None
                };
            if matches!(packet.key.opcode, 1..=7) {
                session.growth_welcome_pending = None;
                session.growth_lv2_confirmation = None;
                session.acceleration9501 = None;
                session.returned9501 = None;
                session.acceleration9507 = None;
                session.acceleration9502 = None;
                session.returned9502 = None;
                session.acceleration9503 = None;
                session.returned9503 = None;
                session.returned9507 = None;
                session.growth_welcome_return_pending = None;
                session.growth_roster_designation.retire();
            } else {
                let mut growth = std::mem::take(&mut session.growth_roster_designation);
                growth.observe_current(&session, services);
                session.growth_roster_designation = growth;
            }
            if packet.key.class == 1
                && packet.key.opcode == 681
                && matches!(
                    crate::growth_roster_designation::exact_request(&packet.body),
                    Some(0 | 1 | u32::MAX)
                )
            {
                let mut growth = std::mem::take(&mut session.growth_roster_designation);
                let result = growth_roster_designation_delivery::try_request(
                    &mut writer,
                    &mut session,
                    services,
                    &mut growth,
                    &packet.body,
                );
                session.growth_roster_designation = growth;
                if result? {
                    drop(command_guard.take());
                    continue;
                }
            }
            // A057 exact current ordinary owner no-qualification refusal only.
            if packet.key.class == 1
                && packet.key.opcode == 681
                && packet.body.as_slice() == 2370u32.to_le_bytes()
                && flower_default_delivery::try_default_daily_refusal(
                    &mut writer,
                    &session,
                    services,
                    &session.flower_default,
                    packet.key,
                    &packet.body,
                )?
            {
                drop(command_guard.take());
                continue;
            }
            // Exact A096 source current-own same-live repeat/recall or
            // actual fresh projected V3 next entry only, before old routes.
            if packet.key.class == 1
                && packet.key.opcode == 681
                && pixel_entry_delivery::manual_recall_exact_request(&packet.body)
            {
                let mut pixel = std::mem::take(&mut session.pixel_entry);
                let result = pixel_entry_delivery::try_manual_recall(
                    &mut writer,
                    &session,
                    services,
                    &mut pixel,
                    &packet.body,
                );
                session.pixel_entry = pixel;
                if result? {
                    drop(command_guard.take());
                    continue;
                }
            }
            // Exact source paid decoration placement/removal for the current owner only.
            // Before generic mutation/post hooks; otherwise the old unsupported path remains.
            if packet.key.class == 1
                && packet.key.opcode == 681
                && crate::pixel_entry::decoration::exact_request(&packet.body)
            {
                let mut pixel = std::mem::take(&mut session.pixel_entry);
                let result = pixel_entry_delivery::try_decoration(
                    &mut writer,
                    &session,
                    services,
                    &mut pixel,
                    &packet.body,
                );
                session.pixel_entry = pixel;
                if result? {
                    drop(command_guard.take());
                    continue;
                }
            }
            // Exact current-own Lv1 C1287 denial before generic post hooks;
            // no history/race lookup, activity visibility or physical write.
            if packet.key.class == 1 && packet.key.opcode == 1287 {
                let mut knight = std::mem::take(&mut session.knight_history);
                let result = knight_history_delivery::try_history_refusal(
                    &mut writer,
                    &session,
                    services,
                    &mut knight,
                    &packet.body,
                );
                session.knight_history = knight;
                if result? {
                    drop(command_guard.take());
                    continue;
                }
            }
            // Exact current-own F187 default closed Gabriel refusal.
            // Never open a quote, purchase, roll or add any asset.
            if packet.key.class == 1
                && crate::arad_gabriel_closed_refusal::exact_request(
                    packet.key.opcode,
                    &packet.body,
                )
                && arad_conquest_no_run_refusal_delivery::try_gabriel_closed_refusal(
                    &mut writer,
                    &session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                )?
            {
                drop(command_guard.take());
                continue;
            }
            // Exact current-own F189 no-team/no-run source refusal.
            // Never enter, cancel or settle a run. No generic post hooks.
            if packet.key.class == 1
                && crate::arad_conquest_no_run_refusal::exact_request(
                    packet.key.opcode,
                    &packet.body,
                )
                && arad_conquest_no_run_refusal_delivery::try_refusal(
                    &mut writer,
                    &session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                )?
            {
                drop(command_guard.take());
                continue;
            }
            if session.room_runtime.campaign86
                && (matches!(packet.key.opcode, 39 | 43 | 45)
                    || matches!(session.room_runtime.dungeon_id, 123 | 124)
                        && matches!(packet.key.opcode, 449 | 450))
            {
                let op = packet.key.opcode;
                if !story3147_current_town_owner(&session, services)? {
                    send(&mut writer, 1, op, &[0, 20, 0])?;
                    continue;
                }
                let row = session
                    .selected
                    .as_ref()
                    .ok_or_else(|| db(StoreError::InvalidRecord))?;
                let mut next = session.room_runtime.clone();
                let result = services
                    .store
                    .prepare_session_command(row, |snapshot, row| {
                        let book =
                            crate::campaign86::configured()?.ok_or(StoreError::InvalidRecord)?;
                        if op == 43 {
                            let plan = book.pickup_story(
                                snapshot,
                                row,
                                &next,
                                &packet.body,
                                (now / 1000) as i64,
                                &services.pickup_rules,
                            )?;
                            next = plan.runtime;
                            return Ok((plan.globals, plan.character, plan.packets));
                        }
                        let (updated, items) = book.command(
                            &mut next,
                            snapshot,
                            row,
                            op,
                            &packet.body,
                            (now / 1000) as i64,
                        )?;
                        Ok((snapshot.globals.clone(), updated, items))
                    });
                match result {
                    Ok(saved) => {
                        session.room_runtime = next;
                        session.selected = Some(saved.character);
                        session.adopt_roster_snapshot(&saved.snapshot);
                        session.owner_snapshot = Some(saved.snapshot);
                        for item in saved.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: item.class,
                                    opcode: item.opcode,
                                },
                                &item.body,
                                item.compressed,
                            )?;
                        }
                    }
                    Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                        send(&mut writer, 1, op, &[0, 20, 0])?
                    }
                    Err(e) => return Err(db(e)),
                }
                drop(command_guard.take());
                continue;
            }
            // Actual original 3151 north edge only, with the same paid
            // selected owner and physical row. No generic refresh, mutation,
            // route fallback, activity or post-command processing for C45.
            if crate::story3151_entry::first_slice_active(&session.room_runtime)
                && packet.key.opcode == 45
            {
                if packet.key.class == 1
                    && story3147_current_town_owner(&session, services)?
                    && session.scene_guild == 0
                    && session.scene_circle == 0
                    && let Some(row) = session.selected.as_ref()
                {
                    let physical = services
                        .store
                        .account_snapshot(&row.account_id)
                        .map_err(db)?;
                    let plan = crate::story3151_entry::plan_move(
                        &physical,
                        row,
                        &packet.body,
                        &session.room_runtime,
                        (now / 1000) as i64,
                        true,
                    )
                    .map_err(db)?;
                    if plan.character != *row {
                        return Err(db(StoreError::InvalidRecord));
                    }
                    session.room_runtime = plan.runtime;
                    for output in plan.packets {
                        writer.write_packet(
                            MessageKey {
                                class: output.class,
                                opcode: output.opcode,
                            },
                            &output.body,
                            output.compressed,
                        )?;
                    }
                } else {
                    send(&mut writer, 1, 45, &[0, 20, 0])?;
                }
                drop(command_guard.take());
                continue;
            }
            // The proven C45 one-edge move has no durable writes. Handle
            // it before generic refresh/journey/post hooks, including day
            // rollover; only current physical state and runtime are read.
            if crate::story3150_entry::first_slice_active(&session.room_runtime)
                && packet.key.opcode == 45
            {
                if story3147_current_town_owner(&session, services)?
                    && session.scene_guild == 0
                    && session.scene_circle == 0
                    && let Some(row) = session.selected.as_ref()
                {
                    let physical = services
                        .store
                        .account_snapshot(&row.account_id)
                        .map_err(db)?;
                    let plan = crate::story3150_entry::plan_move(
                        &physical,
                        row,
                        &packet.body,
                        &session.room_runtime,
                        (now / 1000) as i64,
                        true,
                    )
                    .map_err(db)?;
                    if plan.character != *row {
                        return Err(db(StoreError::InvalidRecord));
                    }
                    session.room_runtime = plan.runtime;
                    for output in plan.packets {
                        writer.write_packet(
                            MessageKey {
                                class: output.class,
                                opcode: output.opcode,
                            },
                            &output.body,
                            output.compressed,
                        )?;
                    }
                } else {
                    send(&mut writer, 1, 45, &[0, 20, 0])?;
                }
                drop(command_guard.take());
                continue;
            }
            // Only current second-room original events, exact duplicate
            // observations, adjacent movement and safe retreat.
            // Do not run generic daily/activity or post-dispatch writes.
            if crate::story3150_entry::first_slice_active(&session.room_runtime)
                && packet.key.opcode == 39
            {
                let closed_modifiers = services.activity_file.as_ref().is_none_or(|path| {
                    crate::activity_control::ActivityControl::new(path)
                        .read()
                        .is_ok_and(|activity| !activity.master_enabled)
                }) && !services.journey_schedule.current().enabled;
                let authorized = if story3147_current_town_owner(&session, services)?
                    && session.scene_guild == 0
                    && session.scene_circle == 0
                    && let Some(row) = session.selected.as_ref()
                {
                    let physical = services
                        .store
                        .account_snapshot(&row.account_id)
                        .map_err(db)?;
                    let duplicate = crate::story3150_entry::observed_duplicate(
                        &physical,
                        row,
                        &session.room_runtime,
                        &packet.body,
                        (now / 1000) as i64,
                        true,
                    )
                    .map_err(db)?;
                    let isolated_owner = duplicate || {
                        let online = services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?;
                        !physical
                            .characters
                            .iter()
                            .any(|other| other.id != row.id && online.contains_key(&other.id))
                    };
                    isolated_owner
                        && (duplicate || closed_modifiers)
                        && crate::story3150_entry::event_request_scope(
                            &physical,
                            row,
                            &session.room_runtime,
                            &packet.body,
                            (now / 1000) as i64,
                            true,
                        )
                        .map_err(db)?
                } else {
                    false
                };
                if authorized {
                    if !run_ordinary_three(
                        &mut writer,
                        &mut session,
                        services,
                        39,
                        &packet.body,
                        now,
                    )? {
                        return Err(db(StoreError::InvalidRecord));
                    }
                } else {
                    send(&mut writer, 1, 39, &[0, 20, 0])?;
                }
                drop(command_guard.take());
                continue;
            }
            // Current genuine terminal owns exactly ordinary clear and return;
            // no other settlement/card op reaches generic or unrelated hooks.
            if crate::story3150_entry::first_slice_active(&session.room_runtime)
                && session.room_runtime.story3150_terminal.is_some()
                && matches!(packet.key.opcode, 46 | 42)
            {
                if run_ordinary_card_dispatch(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                )? {
                    observe_town_title(&mut writer, &mut session, services)?;
                } else if packet.key.opcode == 42 {
                    send(&mut writer, 1, 42, &[0, 20, 0])?;
                }
                drop(command_guard.take());
                continue;
            }
            // A live 3150 slice has no other supported downstream cube
            // payment, event skill, combat, card or settlement.
            // Preserve connection-local receipt rollover above, then fence
            // before generic handlers and business/post-command effects.
            if (crate::story3150_entry::first_slice_active(&session.room_runtime)
                && crate::story3150_entry::downstream_blocked(packet.key.opcode))
                || (crate::story3151_entry::first_slice_active(&session.room_runtime)
                    && crate::story3151_entry::downstream_blocked(packet.key.opcode))
            {
                match packet.key.opcode {
                    40 | 46 | 117 => {}
                    71 | 72 => {
                        for denied in crate::ordinary3_cards::unselected_packets(packet.key.opcode)
                            .map_err(db)?
                        {
                            writer.write_packet(
                                MessageKey {
                                    class: denied.class,
                                    opcode: denied.opcode,
                                },
                                &denied.body,
                                denied.compressed,
                            )?;
                        }
                    }
                    _ => send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?,
                }
                drop(command_guard.take());
                continue;
            }
            guild_application_delivery::adopt_pending(&mut session)?;
            live_activity_delivery::refresh(&mut session, services)?;
            if matches!(packet.key.opcode, 4 | 6 | 7 | 13 | 30) {
                session.guild_creation.clear();
                session.guild_paid_envelope = None;
                // A rejected roster/selection operation while inside must
                // not strand the real owner. Binding generation still fences
                // a successful role switch; normal C4 returns to Seria.
                if matches!(
                    session.guild_hall_trip,
                    Some(guild_hall_delivery::Trip::Prechecked(_))
                ) {
                    session.guild_hall_trip = None;
                }
            }
            if run_career_preview(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
                now,
            )? {
                finish_town_appearance(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                )?;
                sync_peer_binding(&mut session, services)?;
                sync_town_presence(
                    &session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                    false,
                )?;
                drop(command_guard.take());
                continue;
            }
            observe_peer_rest_profile(&mut session, services)?;
            observe_town_title(&mut writer, &mut session, services)?;
            post_dispatch = Some(DispatchPost {
                opcode: packet.key.opcode,
                body: packet.body.clone(),
                now,
                fatigue_before: None,
                adventure_before: session.selected.as_ref().map(|r| r.id),
            });
            refresh_daily_before_command(&mut writer, &mut session, services, (now / 1000) as i64)?;
            refresh_completion_projection(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                (now / 1000) as i64,
            )?;
            if (services.journey_schedule.current().enabled
                || session.room_runtime.dungeon_id == crate::wisdom_pillar::DUNGEON
                || packet.key.opcode == 16
                    && packet.body.get(..4).is_some_and(|bytes| {
                        u32::from_le_bytes(bytes.try_into().expect("four dungeon bytes"))
                            == crate::wisdom_pillar::DUNGEON
                    }))
                && matches!(packet.key.opcode, 16 | 45)
                && let Some(post) = post_dispatch.as_mut()
            {
                post.fatigue_before = session.selected.clone();
            }
            if let Some(row) = session.selected.as_ref()
                && !matches!(packet.key.opcode, 1 | 4 | 7 | 8 | 469 | 1542 | 1629 | 1715)
                && services
                    .online
                    .lock()
                    .map_err(|_| io::Error::other("online session lock"))?
                    .get(&row.id)
                    != Some(&peer)
            {
                // The source outer dispatch rejects a retired selected owner
                // before C393 and skin handlers. Their unselected shapes
                // remain the responsibility of the command handlers.
                if matches!(packet.key.opcode, 118 | 119 | 1530 | 592)
                    || (packet.key.opcode == 17 && crate::private_chat::is_named(&packet.body))
                {
                    // Account privacy edits are authorized only for the active
                    // owner. A retired selected socket receives no edit result.
                    continue;
                }
                let denial = if packet.key.opcode == 462 {
                    crate::aura_travel::denial()
                } else if packet.key.opcode == 251 {
                    vec![0, 22, 0]
                } else if matches!(packet.key.opcode, 290 | 291) {
                    vec![0, 21, 0]
                } else if packet.key.opcode == 485 && packet.body.first() == Some(&1) {
                    vec![0, 1, 0]
                } else if packet.key.opcode == 44 {
                    crate::pet_rename::item_use_rejection(&packet.body)
                } else if packet.key.opcode == 510 {
                    vec![0, 4, 0]
                } else if packet.key.opcode == 20
                    && crate::main_bag_sort::request(&packet.body).is_some()
                {
                    crate::main_bag_sort::ack(false).body
                } else {
                    vec![0, 20, 0]
                };
                send(&mut writer, 1, packet.key.opcode, &denial)?;
                continue;
            }
            if packet.key.opcode == 65
                && let Some(reply) = crate::native_payment::unavailable(&packet.body)
            {
                send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                continue;
            }
            // A roster socket has released its selected character. The
            // source trade pre-dispatch still rejects these requests with
            // their own wire failures; it must never touch the new owner.
            // This is only the unselected rejection path, not a trade
            // admission or implementation of positive trade operations.
            let unselected_trade_rejection = if session.selected.is_none() {
                match (packet.key.opcode, packet.body.as_slice()) {
                    (10, [_, _, 1, ..]) => Some(vec![0, 19, 0]),
                    (11, [_, _, 1, ..]) => Some(vec![0, 19, 0, 1]),
                    (19, body) if body.len() >= 12 && (body[0] == 4 || body[11] == 4) => {
                        Some(vec![0, 4, 0, body[0], body[11], 0, 0, 0, 0])
                    }
                    (24, _) => Some(vec![0, 1, 0]),
                    _ => None,
                }
            } else {
                None
            };
            if let Some(body) = unselected_trade_rejection {
                send(&mut writer, 1, packet.key.opcode, &body)?;
                continue;
            }
            // Source handles these character-only preferences before its
            // automatic card and ordinary command routes. They are silent on
            // success/invalid input and cannot save roster-account settings.
            if matches!(packet.key.opcode, 498 | 1417) {
                if current_town_owner(&session, services)? {
                    save_native_settings(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                    )?;
                }
                continue;
            }
            if packet.key.opcode == 1418 {
                let view = session.room_runtime.movement_view();
                let current_owner = current_town_owner(&session, services)?;
                let plan = crate::town_movement::room_exit::plan(
                    session.selected.as_ref(),
                    &packet.body,
                    &crate::town_movement::TownMovementContext {
                        current_owner,
                        now: (now / 1000) as i64,
                        tick: services.clock.monotonic_millis()?,
                        runtime: &view,
                    },
                    town_resume_authority(services),
                )
                .map_err(db)?;
                publish_town_movement(
                    &mut writer,
                    &mut session,
                    services,
                    plan,
                    current_owner,
                    now,
                )?;
                continue;
            }
            if matches!(packet.key.opcode, 267 | 268 | 705 | 706) {
                let current_player = current_town_owner(&session, services)?;
                let outcome = crate::bag_protection::execute(
                    &services.store,
                    crate::bag_protection::Scope {
                        selected: session.selected.as_ref(),
                        account: session.account.as_deref(),
                        current_player,
                        phase: &session.room_runtime.phase,
                        opcode: packet.key.opcode,
                        body: &packet.body,
                        now: (now / 1000) as i64,
                        cached: session.owner_snapshot.as_ref(),
                    },
                )
                .map_err(db)?;
                // Publication retains the Source logical view in its roster
                // authority. The legacy host keeps Selected physical for its
                // common rest suffix; recover only an exact retained physical
                // row, never a fresh SQL projection or a refreshed stale token.
                let physical_selected = outcome
                    .saved
                    .as_ref()
                    .map(|saved| saved.character.clone())
                    .or_else(|| {
                        session
                            .selected
                            .as_ref()
                            .filter(|selected| {
                                session.owner_snapshot.as_ref().is_some_and(|snapshot| {
                                    snapshot.characters.iter().any(|row| row == *selected)
                                })
                            })
                            .cloned()
                    });
                let publication = outcome.publish(
                    crate::bag_protection::Publication {
                        selected: &mut session.selected,
                        cached: &mut session.owner_snapshot,
                        roster: &mut session.roster,
                        authority: &mut session.roster_authority,
                        accepted: &mut session.room_runtime.accepted_quests,
                    },
                    |packet| send(&mut writer, packet.class, packet.opcode, &packet.body),
                );
                if let Some(physical) = physical_selected {
                    session.selected = Some(physical);
                }
                publication?;
                continue;
            }
            if packet.key.opcode == 1438
                && packet.body.len() <= 32
                && current_town_owner(&session, services)?
            {
                save_story_level(&mut session, services)?;
                continue;
            }
            if packet.key.opcode == 778 {
                sort_skill_hotkeys(&mut writer, &mut session, services, &packet.body, now)?;
                continue;
            }
            // Source clears the trading window before C4/C36/C37. This is
            // connection-local authority, never reconstructed from client IDs.
            if matches!(packet.key.opcode, 4 | 36 | 37) {
                session.terranium_window = None;
            }
            if matches!(packet.key.opcode, 707 | 885) {
                let owner = current_town_owner(&session, services)?;
                let context = crate::terranium_sale::Context {
                    selected: session.selected.as_ref(),
                    owner,
                    runtime: &session.room_runtime,
                    window: None,
                    now: (now / 1000) as i64,
                };
                if let Some(reply) = crate::terranium_sale::query(
                    &services.store,
                    &context,
                    &mut session.terranium_window,
                    packet.key.opcode,
                    &packet.body,
                )
                .map_err(db)?
                {
                    send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                }
                continue;
            }
            if packet.key.opcode == 21 && crate::terranium_sale::purchase_request(&packet.body) {
                let owner = current_town_owner(&session, services)?;
                let context = crate::terranium_sale::Context {
                    selected: session.selected.as_ref(),
                    owner,
                    runtime: &session.room_runtime,
                    window: session.terranium_window.as_ref(),
                    now: (now / 1000) as i64,
                };
                let fixed = session
                    .selected
                    .as_ref()
                    .and_then(|row| session.roster_authority.get(&row.id))
                    .and_then(|view| view.fixed_revision);
                let outcome = crate::terranium_purchase::execute(
                    &services.store,
                    &context,
                    &packet.body,
                    fixed,
                )
                .map_err(db)?;
                if let Some(saved) = outcome.saved.as_ref() {
                    session.selected = Some(saved.character.clone());
                    session.owner_snapshot = Some(saved.snapshot.clone());
                    session.room_runtime.accepted_quests =
                        crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                            .map_err(db)?;
                    if let Some(row) = session
                        .roster
                        .iter_mut()
                        .find(|r| r.id == saved.character.id)
                    {
                        *row = saved.character.clone();
                        session.roster_authority.insert(
                            row.id,
                            crate::selection_session::RequestedRoster::from_physical(
                                &saved.snapshot,
                                row,
                            )
                            .map_err(db)?,
                        );
                    }
                }
                crate::terranium_purchase::publish(outcome, (now / 1000) as i64, |p| {
                    writer
                        .write_packet(
                            MessageKey {
                                class: p.class,
                                opcode: p.opcode,
                            },
                            &p.body,
                            p.compressed,
                        )
                        .map_err(|_| StoreError::Unavailable)
                })
                .map_err(db)?;
                continue;
            }
            // Source RouteFestivalShop/HandleDaphneBuy require exact 17-byte
            // mode 0 for any ordinary positive purchase. Recognized Terranium
            // and career-preview dispatch already ran above; leave every
            // legally shaped ordinary purchase for its own original handler.
            if packet.key.opcode == 21 && (packet.body.len() != 17 || packet.body[16] != 0) {
                send(&mut writer, 1, 21, &[0, 4, 0])?;
                continue;
            }
            if crate::campaign86::p_profile()
                && matches!(packet.key.opcode, 27 | 64 | 237)
                && collection95::growth::handle(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                )?
            {
                continue;
            }
            if (matches!(packet.key.opcode, 21 | 160)
                || packet.key.opcode == 510 && crate::campaign86::p_profile())
                && crate::campaign86::single_awakening()
                && collection95::apply(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now as i64,
                )?
            {
                continue;
            }
            if packet.key.opcode == 21 && crate::seria_gold_shop::request(&packet.body) {
                let cubes = crate::seria_gold_shop::cube(&packet.body);
                let owner = current_town_owner(&session, services)?
                    && !session.anton_channel
                    && session.anton86.is_none()
                    && session.ordinary_run.is_none();
                let context = crate::terranium_sale::Context {
                    selected: session.selected.as_ref(),
                    owner,
                    runtime: &session.room_runtime,
                    window: None,
                    now: (now / 1000) as i64,
                };
                let fixed = session
                    .selected
                    .as_ref()
                    .and_then(|row| session.roster_authority.get(&row.id))
                    .and_then(|view| view.fixed_revision);
                let outcome = if cubes {
                    crate::seria_gold_shop::exchange(
                        &services.store,
                        &context,
                        &packet.body,
                        fixed,
                        session.owner_snapshot.as_ref(),
                        session.peer,
                    )
                } else {
                    crate::seria_gold_shop::execute(&services.store, &context, &packet.body, fixed)
                }
                .map_err(db)?;
                if let Some(saved) = outcome.saved.as_ref() {
                    session.selected = Some(saved.character.clone());
                    session.owner_snapshot = Some(saved.snapshot.clone());
                    session.room_runtime.accepted_quests =
                        crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                            .map_err(db)?;
                    if cubes {
                        session.adopt_roster_snapshot(&saved.snapshot);
                    } else if let Some(row) = session
                        .roster
                        .iter_mut()
                        .find(|r| r.id == saved.character.id)
                    {
                        *row = saved.character.clone();
                        session.roster_authority.insert(
                            row.id,
                            crate::selection_session::RequestedRoster::from_physical(
                                &saved.snapshot,
                                row,
                            )
                            .map_err(db)?,
                        );
                    }
                }
                crate::seria_gold_shop::publish(outcome, (now / 1000) as i64, |p| {
                    writer
                        .write_packet(
                            MessageKey {
                                class: p.class,
                                opcode: p.opcode,
                            },
                            &p.body,
                            p.compressed,
                        )
                        .map_err(|_| StoreError::Unavailable)
                })
                .map_err(db)?;
                continue;
            }
            if packet.key.opcode == 21 && crate::level_gold_shop::request(&packet.body) {
                let owner = current_town_owner(&session, services)?;
                let context = crate::terranium_sale::Context {
                    selected: session.selected.as_ref(),
                    owner,
                    runtime: &session.room_runtime,
                    window: None,
                    now: (now / 1000) as i64,
                };
                let fixed = session
                    .selected
                    .as_ref()
                    .and_then(|row| session.roster_authority.get(&row.id))
                    .and_then(|view| view.fixed_revision);
                let outcome =
                    crate::level_gold_shop::execute(&services.store, &context, &packet.body, fixed)
                        .map_err(db)?;
                if let Some(saved) = outcome.saved.as_ref() {
                    session.selected = Some(saved.character.clone());
                    session.owner_snapshot = Some(saved.snapshot.clone());
                    session.room_runtime.accepted_quests =
                        crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                            .map_err(db)?;
                    if let Some(row) = session
                        .roster
                        .iter_mut()
                        .find(|r| r.id == saved.character.id)
                    {
                        *row = saved.character.clone();
                        session.roster_authority.insert(
                            row.id,
                            crate::selection_session::RequestedRoster::from_physical(
                                &saved.snapshot,
                                row,
                            )
                            .map_err(db)?,
                        );
                    }
                }
                crate::level_gold_shop::publish(outcome, (now / 1000) as i64, |p| {
                    writer
                        .write_packet(
                            MessageKey {
                                class: p.class,
                                opcode: p.opcode,
                            },
                            &p.body,
                            p.compressed,
                        )
                        .map_err(|_| StoreError::Unavailable)
                })
                .map_err(db)?;
                continue;
            }
            if party_dungeon::dispatch(
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
                now,
            )? {
                post_dispatch = None;
                drop(command_guard.take());
                continue;
            }
            if run_ordinary_card_dispatch(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
                now,
            )? {
                observe_town_title(&mut writer, &mut session, services)?;
                post_dispatch = None;
                drop(command_guard.take());
                continue;
            }
            poll_ordinary_card_locked(&mut writer, &mut session, services)?;
            if packet.key.opcode == 102 {
                hatch_creature(&mut writer, &mut session, services, &packet.body, now)?;
                continue;
            }
            if packet.key.opcode == 1787 {
                unique_avatar_delivery::execute(
                    &mut writer,
                    &mut session,
                    services,
                    &packet.body,
                    now,
                )?;
                continue;
            }
            if let Some(reply) = crate::activity_routes::unhandled_activity(
                packet.key.opcode,
                &packet.body,
                session.selected.is_some(),
            ) {
                send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                continue;
            }
            if session.room_runtime.phase != "Town" {
                session.purify_ready_at.clear();
            }
            if dark_remodel_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if mia_boarding_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if awakening_ticket_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if growth_equip_ticket_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if selection_gift_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if packet.key.opcode == 160
                && crate::campaign86::k_profile()
                && jar_contract_delivery::apply(
                    &mut writer,
                    &mut session,
                    services,
                    packet.key.opcode,
                    &packet.body,
                    now,
                )?
            {
                continue;
            }
            if jar_gifts_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if random_gift_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            if nested_selection_gift_delivery::apply(
                &mut writer,
                &mut session,
                services,
                packet.key.opcode,
                &packet.body,
            )? {
                continue;
            }
            match packet.key.opcode {
                // The native activity profile does not offer level acceleration.
                // Existing ordinary owners receive only the original unavailable
                // response. No registration, conversion or preference is handled.
                1593 | 1594 => {
                    if packet.key.class == 1
                        && packet.key.opcode == 1593
                        && growth_welcome_delivery::try_confirm_natural_lv2(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                        )?
                    {
                        continue;
                    }
                    if session.room_runtime.phase == "Town"
                        && current_town_owner(&session, services)?
                        && let Some(row) = session.selected.as_ref()
                        && row
                            .state()
                            .map_err(db)?
                            .get("blade_song")
                            .is_none_or(serde_json::Value::is_null)
                    {
                        send(&mut writer, 1, packet.key.opcode, &[0, 1, 0])?;
                    }
                }
                166 if session.room_runtime.phase == "Town" => {
                    if let Some(binding) = session.endpoint.chat_binding().map_err(db)?
                        && session.selected.as_ref().is_some_and(|row| {
                            row.id == binding.character && row.account_id == binding.account
                        })
                    {
                        let body = services
                            .town_presence
                            .lock()
                            .map_err(|_| io::Error::other("town-view lock"))?
                            .party_realtime(&binding, session.peer, &session.endpoint);
                        if let Some(body) = body {
                            send(&mut writer, 0, 153, &body)?;
                        }
                    }
                }
                166 => {}
                14 | 121
                    if crate::campaign86::single_awakening()
                        && (session.room_runtime.phase != "Town"
                            || session.anton_channel
                            || session.anton86.is_some()
                            || session.ordinary_run.is_some()) =>
                {
                    send(&mut writer, 1, packet.key.opcode, &[0, 19, 0])?;
                }
                10 | 11 | 12 | 13 | 14 | 105 | 121
                    if match packet.key.opcode {
                        14 | 121 => crate::campaign86::single_awakening(),
                        10 => packet.body.get(2).is_none_or(|kind| matches!(kind, 0 | 15)),
                        11 => packet.body.get(2).is_none_or(|kind| *kind == 0),
                        _ => true,
                    } =>
                {
                    let online = services
                        .online
                        .lock()
                        .map_err(|_| io::Error::other("online session lock"))?;
                    let mut presence = services
                        .town_presence
                        .lock()
                        .map_err(|_| io::Error::other("town-view lock"))?;
                    presence.retain_online(&online);
                    drop(online);
                    let pruned = presence.prune_parties(&services.store, (now / 1000) as i64)?;
                    let command = crate::town_presence::PartyInvitationCommand {
                        peer: session.peer,
                        selected: session.selected.as_ref(),
                        endpoint: &session.endpoint,
                        opcode: packet.key.opcode,
                        body: &packet.body,
                        now: now as i64,
                        tick: services.clock.monotonic_millis()?,
                    };
                    let failed = if matches!(packet.key.opcode, 10 | 11) {
                        presence.party_invitation(&services.store, command)?
                    } else {
                        presence.party_command(&services.store, command)?
                    } + pruned;
                    services
                        .peer_delivery_failures
                        .fetch_add(failed, Ordering::AcqRel);
                }
                182..=190 | 334 if !crate::closed_market::MARKET_ENABLED => {
                    // The standalone host has no active auction-query session
                    // cache to invalidate. Do not load, edit or save the shared
                    // mailbox when the market is closed.
                    crate::closed_market::publish(packet.key.opcode, &packet.body, |body| {
                        send(&mut writer, 1, packet.key.opcode, body)
                    })?;
                }
                1795 | 1798 | 1799 | 1805 | 1406 | 1491 | 1469 | 1470 | 783
                    if session.arad_region != 0 =>
                {
                    // Nondefault display selection is not authority for
                    // additional Arad or adventure account mutations.
                    send(&mut writer, 1, packet.key.opcode, &[0, 1, 0])?;
                }
                1795 | 1798 | 1799 => {
                    adventure_warm_peer::edit(
                        &mut session,
                        services,
                        &mut writer,
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                    )?;
                }
                1800 if session.arad_region != 0
                    || packet.body.first().is_some_and(|region| *region != 0) =>
                {
                    let packets = if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let ([region], Some(row), Ok(Some(cache))) = (
                            packet.body.as_slice(),
                            session.selected.as_ref(),
                            session.endpoint.adventure(),
                        )
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_region_switch(
                                &snapshot,
                                row,
                                &cache,
                                (now / 1000) as i64,
                                *region,
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(packets) = packets {
                        session.arad_region = packet.body[0];
                        crate::town_title::publish(&packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, 1800, &[0, 1, 0])?;
                    }
                }
                1793 | 1794 => {
                    first_floor_command(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                1801 => {
                    // Single ordinary ticket recruit, under the existing warm
                    // owner, solitary current-account and default-region gate.
                    let opcode = packet.key.opcode;
                    let change = if session.arad_region == 0
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_arad_recruit(
                                &services.store,
                                &snapshot,
                                crate::adventure_day::WarmAradRecruitScope {
                                    row,
                                    cache: &cache,
                                    body: &packet.body,
                                    now: (now / 1000) as i64,
                                    runtime: &session.room_runtime,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        if let Some((snapshot, cache)) = change.saved {
                            session.owner_snapshot = Some(snapshot.clone());
                            session.adopt_roster_snapshot(&snapshot);
                            session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                        }
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                1802 => {
                    // Ordinary first-grade mercenary capsule upgrade. The
                    // verified warm owner/solitary/default-region gate
                    // matches the preceding genuine paid recruit path.
                    let opcode = packet.key.opcode;
                    let change = if packet.body.len() == 13
                        && session.arad_region == 0
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_arad_upgrade(
                                &services.store,
                                &snapshot,
                                crate::adventure_day::WarmAradUpgradeScope {
                                    row,
                                    cache: &cache,
                                    body: &packet.body,
                                    now: (now / 1000) as i64,
                                    runtime: &session.room_runtime,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        if let Some((snapshot, cache)) = change.saved {
                            session.owner_snapshot = Some(snapshot.clone());
                            session.adopt_roster_snapshot(&snapshot);
                            session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                        }
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                1800 | 1805 => {
                    // The introductory and daily login receipts belong only
                    // to this verified warm account and its default UI region.
                    let opcode = packet.key.opcode;
                    let change = if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_arad_reward(
                                &services.store,
                                &snapshot,
                                crate::adventure_day::WarmAradRewardScope {
                                    row,
                                    cache: &cache,
                                    opcode,
                                    body: &packet.body,
                                    now: (now / 1000) as i64,
                                    runtime: &session.room_runtime,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        session.owner_snapshot = Some(change.snapshot.clone());
                        session.adopt_roster_snapshot(&change.snapshot);
                        session
                            .endpoint
                            .set_adventure(Some(change.cache))
                            .map_err(db)?;
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                1406 if crate::adventure_day::ordinary_gem_request(&packet.body) => {
                    // The verified account gem purchase spends only already
                    // available in-game coins. Other shop offers remain closed.
                    let opcode = packet.key.opcode;
                    let change = if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_gem_shop(
                                &services.store,
                                &snapshot,
                                crate::adventure_day::WarmGemShopScope {
                                    row,
                                    cache: &cache,
                                    body: &packet.body,
                                    now: (now / 1000) as i64,
                                    runtime: &session.room_runtime,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        if let Some((snapshot, cache)) = change.saved {
                            session.owner_snapshot = Some(snapshot.clone());
                            session.adopt_roster_snapshot(&snapshot);
                            session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                        }
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                1406 if crate::adventure_day::ordinary_box_request(&packet.body) => {
                    // A single fixed sealed item purchased with already earned
                    // coins. No opening, random draw or other shop is added.
                    let opcode = packet.key.opcode;
                    let change = if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_box_shop(
                                &services.store,
                                &snapshot,
                                crate::adventure_day::WarmBoxShopScope {
                                    row,
                                    cache: &cache,
                                    body: &packet.body,
                                    now: (now / 1000) as i64,
                                    runtime: &session.room_runtime,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        if let Some((snapshot, character, cache)) = change.saved {
                            session.selected = Some(character);
                            session.owner_snapshot = Some(snapshot.clone());
                            session.adopt_roster_snapshot(&snapshot);
                            session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                        }
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                1491 => {
                    // Earned account growth capsule can be redeemed only
                    // by the current verified eligible same-level owner.
                    let opcode = packet.key.opcode;
                    let change = if packet.body.is_empty()
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            crate::adventure_day::warm_growth_capsule(
                                &services.store,
                                &snapshot,
                                crate::adventure_day::WarmCapsuleScope {
                                    row,
                                    cache: &cache,
                                    now: (now / 1000) as i64,
                                    runtime: &session.room_runtime,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        if let Some((snapshot, character, cache)) = change.saved {
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(character);
                            session.owner_snapshot = Some(snapshot.clone());
                            session.adopt_roster_snapshot(&snapshot);
                            session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                        }
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                1395 => {
                    let target =
                        <[u8; 2]>::try_from(packet.body.as_slice()).map(u16::from_le_bytes);
                    if let Ok(target) = target
                        && !matches!(target, 0 | u16::MAX)
                        && session.selected.as_ref().is_none_or(|row| row.id != target)
                    {
                        if let Some(public) = visible_adventure_profile(
                            &session,
                            services,
                            target,
                            (now / 1000) as i64,
                        )? {
                            send(&mut writer, 0, 1773, &public.challenges)?;
                            send(&mut writer, 1, 1395, &public.profile)?;
                        } else {
                            send(&mut writer, 1, 1395, &[0, 1, 0])?;
                        }
                        continue;
                    }
                    if target.is_err() {
                        send(&mut writer, 1, 1395, &[0, 1, 0])?;
                        continue;
                    }
                    // Ordinary C4-initialized warm owner overview. Unknown
                    // owner initialization remains closed; visiting uses the
                    // separate, read-only public projection above.
                    if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache)), Ok(target)) = (
                            session.selected.as_ref(),
                            session.endpoint.adventure(),
                            <[u8; 2]>::try_from(packet.body.as_slice()),
                        )
                        && (u16::from_le_bytes(target) == row.id
                            || matches!(u16::from_le_bytes(target), 0 | u16::MAX))
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        if let Some(packets) = adventure_warm_peer::overview(
                            &session,
                            services,
                            &snapshot,
                            row,
                            &cache,
                            (now / 1000) as i64,
                        )? {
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
                            continue;
                        }
                    }
                    // The strict warm path needs a fully unchanged account for writes.
                    // The owner's overview is still readable on an earned milestone.
                    if crate::campaign86::p_profile() {
                        if session.room_runtime.phase == "Town"
                            && session.room_runtime.backpack_init_sent
                            && session.room_runtime.dungeon_id == 0
                            && current_town_owner(&session, services)?
                            && let Some(row) = session.selected.as_ref()
                            && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                            && let Ok(packets) = crate::adventure_day::growth_owner_overview(
                                &snapshot,
                                row,
                                (now / 1000) as i64,
                            )
                        {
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
                        } else {
                            send(&mut writer, 1, 1395, &[0, 1, 0])?;
                        }
                    }
                }
                781 => {
                    // CurrentPlayer is the original C781 guard. No selected
                    // owner means silence, not a generic success response.
                    if !current_town_owner(&session, services)? {
                        continue;
                    }
                    let selected = session
                        .selected
                        .as_ref()
                        .ok_or_else(|| db(StoreError::InvalidRecord))?;
                    let response = if let [region] = packet.body.as_slice() {
                        let rows = services
                            .store
                            .adventure_candidate_roles(&selected.account_id)
                            .map_err(db)?;
                        match crate::adventure::weekly_roster_body(&rows, selected, *region) {
                            Ok(body) => Some(body),
                            Err(StoreError::InvalidRecord) => None,
                            Err(error) => return Err(db(error)),
                        }
                    } else {
                        None
                    };
                    if let Some(body) = response {
                        crate::adventure::publish_weekly_roster(Some(&body), |body| {
                            send(&mut writer, 0, 705, body)
                        })?;
                    } else {
                        crate::adventure::publish_weekly_roster(Some(&[0, 1, 0]), |body| {
                            send(&mut writer, 1, 781, body)
                        })?;
                    }
                }
                782 => {
                    // Source CurrentPlayer guard is silent without a current owner.
                    if !current_town_owner(&session, services)? {
                        continue;
                    }
                    let counts = if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                    {
                        let row = session
                            .selected
                            .as_ref()
                            .ok_or_else(|| db(StoreError::InvalidRecord))?;
                        let rows = services
                            .store
                            .adventure_candidate_roles(&row.account_id)
                            .map_err(db)?;
                        match crate::weekly_display::low_level_counts(&rows, row, &packet.body) {
                            Ok(body) => Some(body),
                            Err(StoreError::InvalidRecord) => None,
                            Err(error) => return Err(db(error)),
                        }
                    } else {
                        None
                    };
                    if let Some(counts) = counts {
                        send(&mut writer, 1, 782, &[1])?;
                        send(&mut writer, 0, 706, &counts)?;
                    } else {
                        send(
                            &mut writer,
                            1,
                            782,
                            &crate::weekly_display::counts_failure(&packet.body),
                        )?;
                    }
                }
                783 => {
                    adventure_warm_peer::weekly(
                        &mut session,
                        services,
                        &mut writer,
                        &packet.body,
                        (now / 1000) as i64,
                    )?;
                }
                1468 => {
                    // Original C1468 is an owner-only display query, not the
                    // display edit or shop paths. The request carries no ID.
                    let body = if current_town_owner(&session, services)?
                        && crate::adventure::candidate_request(&packet.body)
                    {
                        let owner = session
                            .account
                            .as_deref()
                            .ok_or_else(|| db(StoreError::InvalidRecord))?;
                        let rows = services
                            .store
                            .adventure_candidate_roles(owner)
                            .map_err(db)?;
                        // Current native ordinary N1 uses group 99/channel 14.
                        let group = crate::entry_static::channel1_body(99, 14, (now / 1000) as i64)
                            .map_err(db)?[7];
                        crate::adventure::candidates_body(
                            &rows,
                            owner,
                            group,
                            &packet.body,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    } else {
                        vec![0, 1, 0]
                    };
                    crate::adventure::publish_candidates(&body, |body| {
                        send(&mut writer, 1, packet.key.opcode, body)
                    })?;
                }
                1469 | 1470 => {
                    // The collection selection can only name a valid member
                    // of this already initialized current owner's roster.
                    let opcode = packet.key.opcode;
                    let change = if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && !session.entry_quest_pending
                        && session.arad_refresh_at == 0
                        && current_town_owner(&session, services)?
                        && let (Some(row), Ok(Some(cache))) =
                            (session.selected.as_ref(), session.endpoint.adventure())
                        && let Ok(snapshot) = services.store.account_snapshot(&row.account_id)
                    {
                        let solitary = {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            snapshot
                                .characters
                                .iter()
                                .all(|r| online.get(&r.id).is_none_or(|peer| *peer == session.peer))
                        };
                        if solitary {
                            let group =
                                crate::entry_static::channel1_body(99, 14, (now / 1000) as i64)
                                    .map_err(db)?[7];
                            crate::adventure::warm_display_edit(
                                &services.store,
                                &snapshot,
                                crate::adventure::DisplayScope {
                                    row,
                                    cache: &cache,
                                    opcode,
                                    body: &packet.body,
                                    group,
                                    now: (now / 1000) as i64,
                                },
                            )
                            .map_err(db)?
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(change) = change {
                        session.owner_snapshot = Some(change.snapshot.clone());
                        session.adopt_roster_snapshot(&change.snapshot);
                        crate::town_title::publish(&change.packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    } else {
                        send(&mut writer, 1, opcode, &[0, 1, 0])?;
                    }
                }
                409 => {
                    let body = crate::title_return_query::response(
                        session.selected.as_ref(),
                        current_town_owner(&session, services)?,
                        &session.room_runtime.phase,
                        &packet.body,
                    )
                    .map_err(db)?;
                    crate::title_return_query::publish(&body, |body| {
                        send(&mut writer, 1, packet.key.opcode, body)
                    })?;
                }
                433 => {
                    // Native host's authenticated Connected/Roster marker
                    // represents source's default CharacterList phase.
                    let character_list = session.selected.is_none()
                        && matches!(
                            session.room_runtime.phase.as_str(),
                            "Connected" | "Roster" | "CharacterList"
                        );
                    let admitted = session.account.as_ref().is_some_and(|a| !a.is_empty())
                        && (character_list
                            || session.room_runtime.phase == "Town"
                                && current_town_owner(&session, services)?);
                    crate::legacy_expedition::publish(admitted, &packet.body, |body| {
                        send(&mut writer, 1, packet.key.opcode, body)
                    })?;
                }
                1498 | 1499 => {
                    let current = session.room_runtime.phase == "Town"
                        && current_town_owner(&session, services)?;
                    let snapshot = if current {
                        Some(
                            services
                                .store
                                .account_snapshot_with_all_characters(
                                    session.account.as_deref().expect("current account"),
                                )
                                .map_err(db)?,
                        )
                    } else {
                        None
                    };
                    let (globals, roster) = snapshot
                        .as_ref()
                        .map_or((&Value::Null, &[][..]), |(snapshot, roster)| {
                            (&snapshot.globals, roster.as_slice())
                        });
                    crate::guild::publish_ranking(
                        crate::guild::RankingRequest {
                            globals,
                            roster,
                            row: session.selected.as_ref(),
                            now: (now / 1000) as i64,
                            current_town_owner: current,
                            opcode: packet.key.opcode,
                            body: &packet.body,
                        },
                        |body| send(&mut writer, 1, packet.key.opcode, body),
                    )?;
                }
                1107 => {
                    weekly_claim(1107, &mut writer, &mut session, services, &packet.body, now)?;
                }
                681 if packet
                    .body
                    .get(..4)
                    .is_some_and(|v| v == 2208u32.to_le_bytes()) =>
                {
                    weekly_claim(681, &mut writer, &mut session, services, &packet.body, now)?;
                }
                18 => {
                    let switch_before = session
                        .selected
                        .as_ref()
                        .map(|row| {
                            session
                                .roster_authority
                                .get(&row.id)
                                .map_or(row, |view| &view.row)
                        })
                        .filter(|row| row.state_json.contains("\"skill_switch_cn\""))
                        .cloned();
                    session.paid_skill_cubes = None;
                    let context = crate::bag_delete::Context {
                        current_owner: current_town_owner(&session, services)?,
                        active_skill_payment_context: session.room_runtime.phase == "Dungeon"
                            && session.room_runtime.dungeon_id != 0
                            && session.room_runtime.map_id != 0
                            && !session.room_runtime.player_dead
                            && !session.room_runtime.settlement_started,
                        now: (now / 1000) as i64,
                    };
                    let result = crate::bag_delete::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        &context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved {
                        if let Some(count) = result.paid_skill_cubes {
                            session.paid_skill_cubes = Some(crate::event_skill::Receipt {
                                character: saved.character.id,
                                dungeon: session.room_runtime.dungeon_id,
                                map: session.room_runtime.map_id,
                                tick: services.clock.monotonic_millis()?,
                                count,
                            });
                        }
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    crate::bag_delete::publish(&result.packets, |packet| {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                    })?;
                    let switch_after = session.selected.as_ref().map(|row| {
                        session
                            .roster_authority
                            .get(&row.id)
                            .map_or(row, |view| &view.row)
                    });
                    crate::switch_commands::publish_skill_change_c1(
                        &services.store,
                        switch_before.as_ref(),
                        switch_after,
                        &session.room_runtime.phase,
                        (now / 1000) as i64,
                        |class, opcode, body| send_c1(&mut writer, class, opcode, body),
                    )?;
                }
                38 => {
                    let context = crate::event_skill::Context {
                        current_owner: current_town_owner(&session, services)?,
                        phase: &session.room_runtime.phase,
                        dungeon: session.room_runtime.dungeon_id,
                        map: session.room_runtime.map_id,
                        player_dead: session.room_runtime.player_dead,
                        settlement_started: session.room_runtime.settlement_started,
                        tick: services.clock.monotonic_millis()?,
                        now: (now / 1000) as i64,
                        battle_pass_open: crate::skin_slot_unlock::visible_configured_events(
                            services.activity_file.as_deref(),
                        )
                        .map_err(db)?
                        .contains(&2520),
                        accepted: &session.room_runtime.accepted_quests,
                    };
                    let result = crate::event_skill::execute(
                        &services.store,
                        session.selected.as_ref(),
                        session.owner_snapshot.as_ref(),
                        &packet.body,
                        &mut session.paid_skill_cubes,
                        &mut session.previous_event_skill,
                        &context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    crate::event_skill::publish(&result.packets, |packet| {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                    })?;
                }
                // Only the exact isolated active owner gift scope is consumed.
                // Outside it keep the original closed arm and all other C680
                // routes verbatim; the wrapper never claims an attachment.
                1405 | 680
                    if (packet.key.opcode == 1405
                        || packet.body.get(..4) == Some(&320u32.to_le_bytes()))
                        && assault_gift_delivery::try_claim(
                            &mut writer,
                            &mut session,
                            services,
                            packet.key.opcode,
                            &packet.body,
                        )? => {}
                // The original closed event 320 replies without entering
                // any gift/receipt service. Only its two exact ordinary forms
                // are scoped here; an open, invalid or unknown operator file
                // does not enter this closed-default compatibility path.
                1405 | 680
                    if (packet.key.opcode == 1405 && packet.body.is_empty())
                        || (packet.key.opcode == 680
                            && packet.body.as_slice() == [64, 1, 0, 0, 0, 0, 0, 0]) =>
                {
                    if session.room_runtime.phase == "Town"
                        && current_town_owner(&session, services)?
                        && services.activity_file.as_ref().is_none_or(|path| {
                            crate::activity_control::ActivityControl::new(path)
                                .read()
                                .is_ok_and(|activity| !activity.master_enabled)
                        })
                    {
                        let rejection = if packet.key.opcode == 1405 {
                            vec![0, 20, 0]
                        } else {
                            let mut body = vec![0, 19, 0];
                            body.extend(320u32.to_le_bytes());
                            body
                        };
                        send(&mut writer, 1, packet.key.opcode, &rejection)?;
                        for short in [false, true] {
                            send(
                                &mut writer,
                                0,
                                488,
                                &crate::town_entry::activity_body(
                                    "合金战士初上阵当前未开启。",
                                    short,
                                )
                                .map_err(db)?,
                            )?;
                        }
                    }
                }
                // A144 only fixed current-own first daily source claim/refusal.
                680 if packet.key.class == 1
                    && session.returned9507.is_some()
                    && acceleration9507_delivery::exact_reward_request(&packet.body) =>
                {
                    if !acceleration9507_delivery::try_level10_reward(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        (now / 1000) as i64,
                    )? {
                        send(&mut writer, 1, 680, &[0, 19, 0, 112, 1, 0, 0])?;
                    }
                }
                680 if packet.key.class == 1
                    && session.returned9503.is_some()
                    && acceleration9507_delivery::exact_reward_request(&packet.body) =>
                {
                    let mut marker = session.returned9503.take().expect("checked returned9503");
                    let handled = acceleration9503_delivery::reward::try_next_reward(
                        &mut marker,
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        (now / 1000) as i64,
                    )?;
                    if handled {
                        session.returned9503 = Some(marker);
                    } else {
                        send(&mut writer, 1, 680, &[0, 19, 0, 112, 1, 0, 0])?;
                    }
                }
                680 if packet.key.class == 1
                    && crate::pixel_daily_side_claim::exact_request(&packet.body)
                    && {
                        let mut pixel = std::mem::take(&mut session.pixel_entry);
                        let result = pixel_entry_delivery::try_daily_claim(
                            &mut writer,
                            &session,
                            services,
                            &mut pixel,
                            &packet.body,
                        );
                        session.pixel_entry = pixel;
                        result?
                    } => {}
                // A097 source exact current own first boss-unqualified refusal only.
                680 if packet.key.class == 1
                    && crate::pixel_boss_refusal::exact_request(&packet.body)
                    && pixel_entry_delivery::try_boss_refusal(
                        &mut writer,
                        &session,
                        services,
                        &session.pixel_entry,
                        &packet.body,
                    )? => {}
                // A074 exact current-owner nonfree zero-coin refusal only.
                // No generic C680 route or positive jar purchase is added.
                680 if crate::jar_shop_quote_refusal::requested(&packet.body)
                    && jar_quote_delivery::handle_refusal(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                    )? => {}
                // A072 source-proven isolated first free wood slot0, current own quote only.
                // The existing A074 paid slot1 refusal stays independent.
                680 if packet.key.class == 1
                    && crate::jar_free_wood::exact_request(&packet.body)
                    && {
                        let mut wood = std::mem::take(&mut session.jar_free_wood);
                        let result = jar_free_wood_delivery::try_request(
                            &mut writer,
                            &session,
                            services,
                            &mut wood,
                            &packet.body,
                        );
                        session.jar_free_wood = wood;
                        result?
                    } => {}
                // A040 isolated first-tier current-owner real elapsed only.
                680 if crate::honey_first_claim::exact_request(&packet.body) && {
                    let mut honey = std::mem::take(&mut session.honey_first);
                    let result = honey_first_delivery::try_request(
                        &mut writer,
                        &session,
                        services,
                        &mut honey,
                        &packet.body,
                    );
                    session.honey_first = honey;
                    result?
                } => {}
                // fd72 HoneyTime: only the trusted default-closed ordinary
                // current-owner refusal, before any time/book/claim service.
                680 if crate::activity_routes::is_honey_time_request(
                    packet.key.opcode,
                    &packet.body,
                ) =>
                {
                    if session.room_runtime.phase == "Town"
                        && current_town_owner(&session, services)?
                        && let Some(feedback) = crate::activity_routes::closed_honey_time_reply(
                            packet.key.opcode,
                            &packet.body,
                            true,
                            &session.room_runtime.phase,
                            services.activity_file.as_ref().is_none_or(|path| {
                                crate::activity_control::ActivityControl::new(path)
                                    .read()
                                    .is_ok_and(|activity| !activity.master_enabled)
                            }),
                        )
                    {
                        send(
                            &mut writer,
                            1,
                            680,
                            &crate::activity_routes::HONEY_TIME_CLOSED_ACK,
                        )?;
                        if feedback {
                            for short in [false, true] {
                                send(
                                    &mut writer,
                                    0,
                                    488,
                                    &crate::town_entry::activity_body(
                                        crate::activity_routes::HONEY_TIME_CLOSED_TEXT,
                                        short,
                                    )
                                    .map_err(db)?,
                                )?;
                            }
                        }
                    }
                }
                // fd72 SummerJuice03: the separate default master-off
                // failure branch never calls inventory or fruit exchange.
                680 if crate::activity_routes::is_summer_juice_request(
                    packet.key.opcode,
                    &packet.body,
                ) =>
                {
                    if session.room_runtime.phase == "Town"
                        && current_town_owner(&session, services)?
                        && crate::activity_routes::closed_summer_juice_reply(
                            packet.key.opcode,
                            &packet.body,
                            true,
                            &session.room_runtime.phase,
                            services.activity_file.as_ref().is_none_or(|path| {
                                crate::activity_control::ActivityControl::new(path)
                                    .read()
                                    .is_ok_and(|activity| !activity.master_enabled)
                            }),
                        )
                    {
                        send(
                            &mut writer,
                            1,
                            680,
                            &crate::activity_routes::SUMMER_JUICE_CLOSED_ACK,
                        )?;
                        for short in [false, true] {
                            send(
                                &mut writer,
                                0,
                                488,
                                &crate::town_entry::activity_body(
                                    crate::activity_routes::SUMMER_JUICE_CLOSED_TEXT,
                                    short,
                                )
                                .map_err(db)?,
                            )?;
                        }
                    }
                }
                680 if packet.body.get(..4).is_some_and(|v| {
                    matches!(
                        u32::from_le_bytes(v.try_into().expect("four bytes")),
                        312 | 389
                    )
                }) =>
                {
                    journey_claim(&mut writer, &mut session, services, &packet.body, now)?;
                }
                1937 if packet.key.class == 1
                    && crate::epic_choice_refusal::exact_request(1937, &packet.body) =>
                {
                    // Existing unsupported C1937 remains silent unless the exact current-own
                    // missing-transformer refusal is proven. No transformation or mutation.
                    let mut epic = std::mem::take(&mut session.epic_choice_refusal);
                    let result = epic_choice_refusal_delivery::try_missing_transformer_refusal(
                        &mut writer,
                        &session,
                        services,
                        &mut epic,
                        1937,
                        &packet.body,
                    );
                    session.epic_choice_refusal = epic;
                    let _ = result?;
                }
                opcode @ (1782 | 1783 | 1784 | 1822 | 1823 | 1891)
                    if packet.key.class == 1
                        && crate::miang_no_input_refusal::exact_request(opcode, &packet.body) =>
                {
                    // Old unsupported requests remain unsupported. Only fixed current-own
                    // empty-input denials and already-empty preview removal.
                    let mut miang = std::mem::take(&mut session.miang_refusal);
                    let result = miang_refusal_delivery::try_no_input_refusal(
                        &mut writer,
                        &session,
                        services,
                        &mut miang,
                        opcode,
                        &packet.body,
                    );
                    session.miang_refusal = miang;
                    let _ = result?;
                }
                681 if crate::jewel_wrong_town_refusal::exact_request(&packet.body) => {
                    // Existing recognized 4179 outside this exact current-owner
                    // denial remains unsupported; no generic action/fallback opens.
                    let mut jewel = std::mem::take(&mut session.jewel_refusal);
                    let result = jewel_refusal_delivery::try_wrong_town_refusal(
                        &mut writer,
                        &session,
                        services,
                        &mut jewel,
                        &packet.body,
                    );
                    session.jewel_refusal = jewel;
                    let _ = result?;
                }
                // A126 two exact original closed own Tree rejection replies; no active claim.
                681 if packet.key.class == 1
                    && crate::world_tree_closed_refusal::exact_request(&packet.body)
                    && {
                        let mut tree = std::mem::take(&mut session.world_tree);
                        let result = world_tree_delivery::try_closed_refusal(
                            &mut writer,
                            &session,
                            services,
                            &mut tree,
                            &packet.body,
                        );
                        session.world_tree = tree;
                        result?
                    } => {}
                // A111 exact first ordinary owner rumor only.
                681 if packet.key.class == 1
                    && airship_first_fleet_delivery::rumor_exact_request(&packet.body)
                    && {
                        let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                        let result = airship_first_fleet_delivery::try_first_rumor(
                            &mut writer,
                            &session,
                            services,
                            &mut fleet,
                            &packet.body,
                        );
                        session.airship_first_fleet = fleet;
                        result?
                    } => {}
                // A109/A110 only exact first current source item1 buy and one fresh slot0 sale.
                681 if packet.key.class == 1
                    && airship_first_fleet_delivery::trade_exact_request(&packet.body)
                    && {
                        let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                        let result = airship_first_fleet_delivery::try_first_trade(
                            &mut writer,
                            &session,
                            services,
                            &mut fleet,
                            &packet.body,
                            || crate::classic_jar::transport::available(&stream),
                        );
                        session.airship_first_fleet = fleet;
                        result?
                    } => {}
                // A106/A108 only three source current-session first navigation choices.
                681 if packet.key.class == 1
                    && airship_first_fleet_delivery::navigation_exact_request(&packet.body)
                    && {
                        let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                        let result = airship_first_fleet_delivery::try_navigation(
                            &mut writer,
                            &session,
                            services,
                            &mut fleet,
                            &packet.body,
                        );
                        session.airship_first_fleet = fleet;
                        result?
                    } => {}
                // A104 only the four proven first formation choices on
                // an actual current A103 published-and-ready own fleet.
                681 if packet.key.class == 1
                    && crate::airship_first_fleet::formation::exact_request(&packet.body)
                    && {
                        let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                        let result = airship_first_fleet_delivery::try_formation(
                            &mut writer,
                            &session,
                            services,
                            &mut fleet,
                            &packet.body,
                        );
                        session.airship_first_fleet = fleet;
                        result?
                    } => {}
                // A092 exact original current owner first free placement only.
                681 if packet.key.class == 1
                    && crate::pixel_entry::free_shop::exact_free_shop_request(&packet.body)
                    && {
                        let mut pixel = std::mem::take(&mut session.pixel_entry);
                        let result = pixel_entry_delivery::try_free_shop(
                            &mut writer,
                            &session,
                            services,
                            &mut pixel,
                            &packet.body,
                        );
                        session.pixel_entry = pixel;
                        result?
                    } => {}
                // A093 exact source current first held recipe or insufficient10 only.
                681 if packet.key.class == 1
                    && (crate::pixel_free_shop_model::product_body_matches(&packet.body)
                        || crate::pixel_free_shop_model::insufficient_product_request(
                            &packet.body,
                        ))
                    && {
                        let mut pixel = std::mem::take(&mut session.pixel_entry);
                        let result = pixel_entry_delivery::try_held_product(
                            &mut writer,
                            &session,
                            services,
                            &mut pixel,
                            &packet.body,
                        );
                        session.pixel_entry = pixel;
                        result?
                    } => {}
                // A099/A101 only the two exact source current own refusal requests.
                681 if packet.key.class == 1
                    && crate::pixel_jar_down_refusal::exact_request(&packet.body).is_some()
                    && pixel_entry_delivery::try_jar_down_refusal(
                        &mut writer,
                        &session,
                        services,
                        &session.pixel_entry,
                        &packet.body,
                    )? => {}
                // A098 fixed current own missing gear/unearned point refusal only.
                681 if packet.key.class == 1
                    && crate::pixel_gear_point_refusal::exact_request(&packet.body).is_some()
                    && pixel_entry_delivery::try_gear_point_refusal(
                        &mut writer,
                        &session,
                        services,
                        &session.pixel_entry,
                        &packet.body,
                    )? => {}
                // A092/A093 exact original current owner no-write refusals only.
                681 if packet.key.class == 1
                    && crate::pixel_default_refusal::exact_request(&packet.body)
                    && pixel_entry_delivery::try_default_refusal(
                        &mut writer,
                        &session,
                        services,
                        &session.pixel_entry,
                        &packet.body,
                    )? => {}
                681 if crate::pixel_entry::dispatch::exact_dispatch_request(&packet.body)
                    || crate::pixel_entry::dispatch::exact_projected_return_request(
                        &packet.body,
                    ) =>
                {
                    let mut pixel = std::mem::take(&mut session.pixel_entry);
                    let result = pixel_entry_delivery::apply_dispatch(
                        &mut writer,
                        &session,
                        services,
                        &mut pixel,
                        &packet.body,
                        packet.key.class == 1,
                    );
                    session.pixel_entry = pixel;
                    result?;
                }
                681 if crate::pixel_entry::exact_entry_request(&packet.body) => {
                    let mut pixel = std::mem::take(&mut session.pixel_entry);
                    let result = pixel_entry_delivery::apply_entry(
                        &mut writer,
                        &session,
                        services,
                        &mut pixel,
                        &packet.body,
                        packet.key.class == 1,
                    );
                    session.pixel_entry = pixel;
                    result?;
                }
                681 if packet.body.get(..4) == Some(&2637u32.to_le_bytes()) => {
                    panda_delivery::publish_or_action(
                        &mut writer,
                        &mut session,
                        services,
                        now,
                        Some(&packet.body),
                    )?;
                }
                681 if packet.body.get(..4).is_some_and(|v| {
                    matches!(
                        u32::from_le_bytes(v.try_into().expect("four bytes")),
                        312 | 389
                    )
                }) =>
                {
                    journey_request(&mut writer, &mut session, services, &packet.body, now)?;
                }
                2 => {
                    // Legacy native report only. An acknowledged report by itself
                    // grants no account/roster authority: the previous verified
                    // session must have issued and retired its one-use handoff.
                    if packet.body.len() == 31 {
                        let valid_report =
                            i32::from_le_bytes(packet.body[15..19].try_into().unwrap()) == 12;
                        if valid_report
                            && session.account.is_none()
                            && !session.rejected
                            && let Ok(report) = std::str::from_utf8(&packet.body[19..31])
                            && bind_channel_handoff(&mut session, services, report, remote_ip, now)?
                            && session.list_due.is_some()
                        {
                            session.list_due = None;
                            publish_roster(&mut writer, &mut session, services, now)?;
                        }
                        send(&mut writer, 1, 2, &[1])?;
                    }
                }
                3 => {
                    if packet.key.class == 1 && packet.body == [0] {
                        let mut honey = std::mem::take(&mut session.honey_first);
                        let result = honey_first_delivery::record_current(
                            &session, services, &mut honey, true, true,
                        );
                        session.honey_first = honey;
                        result?;
                    }
                    session.assault_attachment.clear();
                    session.epic_choice_refusal.retire();
                    if !remote
                        && packet.body.first() == Some(&1)
                        && session.account.is_some()
                        && session.verified_mac.is_some()
                    {
                        journey_time(&mut session, services, now, true, true)?;
                        remember_public_town(&mut session, services, now)?;
                        let old_ids = registered_rest_ids(&session, services)?;
                        leave_rest_ids(&mut session, services, &old_ids)?;
                        retire_first_floor_owner(&mut session, services, now)?;
                        services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?
                            .retain(|_, owner| *owner != peer);
                        session.live_activity.clear_golden_dust();
                        session.live_activity.clear_assault_gift();
                        session.live_activity.clear_jar_shop();
                        session.live_activity.clear_jar_progress();
                        session.weekly_mission_lifecycle.clear();
                        session.weekly_mission_selection = None;
                        session.world_tree.retire();
                        session.pixel_entry.retire();
                        session.miang_refusal.retire();
                        session.knight_history.retire();
                        session.elf_song_default.retire();
                        session.airship_first_fleet.retire();
                        session.world_tree_portal.retire();
                        session.forest_first_display.retire();
                        session.battlepass_first_page.retire();
                        session.jar_quote.retire();
                        session.jewel_refusal.retire();
                        session.honey_first.retire();
                        session.fruit_welfare.retire();
                        session.flower_default.retire();
                        session.jar_free_wood.retire();
                        session.returned9503 = None;
                        session.selected = None;
                        writer.set_growth_points(0);
                        session.rename_replay = None;
                        session.room_runtime.phase = "CharacterList".to_owned();
                        services
                            .handoff
                            .grant(
                                session.account.as_deref().unwrap(),
                                session.verified_mac.as_deref().unwrap(),
                                remote_ip,
                                now,
                            )
                            .map_err(db)?;
                    }
                    send(&mut writer, 1, 3, &[1, 0, 0, 0, 0])?;
                    break;
                }
                1542 | 1629 => {
                    handle_pc_reward(&mut writer, &mut session, services, packet.key.opcode, now)?
                }
                469 => send(&mut writer, 0, 402, &[0])?,
                495 => {
                    let ordinary = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && !session.room_runtime.player_dead;
                    if let Some(outcome) = crate::second_notice::execute(
                        &services.store,
                        session.selected.as_ref(),
                        session.owner_snapshot.as_ref(),
                        ordinary,
                        &packet.body,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        if let Some(saved) = outcome.saved {
                            session.selected = Some(saved.character.clone());
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        send(&mut writer, 0, 426, &outcome.body)?;
                    }
                }
                20 => {
                    let main_sort = crate::main_bag_sort::request(&packet.body).is_some();
                    let result = if let Some(request) = crate::main_bag_sort::request(&packet.body)
                    {
                        let selected = if matches!(request, Some((1, _)))
                            && !story3147_current_town_owner(&session, services)?
                        {
                            None
                        } else {
                            session.selected.as_ref()
                        };
                        crate::main_bag_sort::execute(
                            &services.store,
                            selected,
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        )
                        .map_err(db)?
                    } else if let Some(order) = crate::avatar_sort::request(&packet.body) {
                        let current = current_town_owner(&session, services)?
                            && session.room_runtime.phase == "Town";
                        crate::avatar_sort::execute(
                            &services.store,
                            session.selected.as_ref().filter(|_| current),
                            order,
                            (now / 1000) as i64,
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|v| v.fixed_revision),
                        )
                        .map_err(db)?
                    } else if let Some(order) = crate::rune_moves::sort_request(&packet.body) {
                        let context = crate::rune_moves::Context {
                            current: current_town_owner(&session, services)?,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        };
                        crate::rune_moves::execute_sort(
                            &services.store,
                            session.selected.as_ref(),
                            order,
                            context,
                        )
                        .map_err(db)?
                    } else if let Some(order) = crate::personal_cargo_sort::request(&packet.body) {
                        crate::personal_cargo_sort::execute(
                            &services.store,
                            session.selected.as_ref(),
                            &session.room_runtime.phase,
                            order,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    } else {
                        None
                    };
                    if let Some(result) = result {
                        if let Some(saved) = result.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for response in result.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )?;
                            // C20 differs from C19: restore only after the main
                            // sort's successful ACK, before any merged quest561.
                            let mut send_failure = None;
                            let replay = crate::bag_sort_replay::after_ack::<StoreError>(
                                main_sort,
                                &response,
                                || {
                                    command_selected_view(&session)?
                                        .ok_or(StoreError::InvalidRecord)
                                },
                                |restored| {
                                    writer
                                        .write_packet(
                                            MessageKey {
                                                class: restored.class,
                                                opcode: restored.opcode,
                                            },
                                            &restored.body,
                                            restored.compressed,
                                        )
                                        .map_err(|error| {
                                            send_failure = Some(error);
                                            StoreError::Unavailable
                                        })
                                },
                            );
                            if let Some(error) = send_failure {
                                return Err(error);
                            }
                            replay.map_err(db)?;
                        }
                    }
                }
                // A fresh/cleared session has no ordinary dispatch scope.
                // Source C69/C70 still send inactive UI failures after C4/C7,
                // rather than silently dropping the stale result-window request.
                69 | 70
                    if session.room_runtime.dungeon_id == 0
                        && session.room_runtime.phase != "Dungeon" =>
                {
                    send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                }
                // C4/C7 retain card round identity but C7 clears the active
                // dungeon. The original generic card selector still emits
                // its full inactive C71 rejection; C72 remains silent. Never
                // run the previous grant through a newly selected role.
                71 | 72
                    if session.selected.is_none() || session.room_runtime.phase != "Dungeon" =>
                {
                    for packet in
                        crate::ordinary3_cards::unselected_packets(packet.key.opcode).map_err(db)?
                    {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                95 if assault_gift_delivery::try_claim_attachment(
                    &mut writer,
                    &mut session,
                    services,
                    &packet.body,
                )? => {}
                95 => {
                    let mut auction = services
                        .auction
                        .lock()
                        .map_err(|_| io::Error::other("shared auction cache"))?;
                    let mut headers = services
                        .pending_mail_headers
                        .lock()
                        .map_err(|_| io::Error::other("mail header cache"))?;
                    let panda_owner = panda_delivery::current_owner(&session, services)?;
                    if let Some(result) = crate::mailbox_commands::claim_mail_current_panda(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        (now / 1000) as i64,
                        &mut auction,
                        &mut headers,
                        panda_owner,
                    )
                    .map_err(db)?
                    {
                        let coin_snapshot = if result.coin_credited {
                            result.prepared.as_ref().map(|s| s.snapshot.clone())
                        } else {
                            None
                        };
                        if let Some(saved) = result.prepared {
                            if result.coin_credited {
                                session
                                    .endpoint
                                    .set_adventure(Some(
                                        crate::adventure_session::AdventureSession::from_snapshot(
                                            &saved.snapshot,
                                            saved.character.id,
                                            (now / 1000) as i64,
                                        )
                                        .map_err(db)?,
                                    ))
                                    .map_err(db)?;
                            }
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for response in result.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )?;
                            if response.class == 0
                                && response.opcode == 1331
                                && let Some(snapshot) = coin_snapshot.as_ref()
                            {
                                share_account_profile(
                                    &session,
                                    services,
                                    snapshot,
                                    (now / 1000) as i64,
                                )?;
                            }
                        }
                    }
                }
                96 if assault_gift_delivery::try_open_attachment(
                    &mut writer,
                    &mut session,
                    services,
                    &packet.body,
                )? => {}
                96 | 134 => {
                    let mut auction = services
                        .auction
                        .lock()
                        .map_err(|_| io::Error::other("shared auction cache"))?;
                    let mut headers = services
                        .pending_mail_headers
                        .lock()
                        .map_err(|_| io::Error::other("mail header cache"))?;
                    for response in crate::mailbox_commands::execute_shared(
                        &services.store,
                        session.selected.as_ref(),
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                        &mut auction,
                        &mut headers,
                    )
                    .map_err(db)?
                    {
                        writer.write_packet(
                            MessageKey {
                                class: response.class,
                                opcode: response.opcode,
                            },
                            &response.body,
                            response.compressed,
                        )?;
                    }
                }
                305 | 306 => {
                    let result = crate::account_cargo::execute_capacity(
                        &services.store,
                        session.selected.as_ref(),
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id)),
                        &session.room_runtime.phase,
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?;
                    crate::account_cargo::publish_capacity(
                        result,
                        |saved| {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        },
                        |response| {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )
                        },
                    )?;
                }
                1632 | 1633 | 1769 => {
                    // The existing contract projection is read-only. These
                    // selected service actions remain explicitly closed.
                    let reply = crate::privilege_view::denial(packet.key.opcode)
                        .expect("closed privilege action");
                    send(&mut writer, 1, packet.key.opcode, &reply)?;
                }
                64 if crate::privilege_view::protected_product(&packet.body) => {
                    let reply =
                        crate::privilege_view::denial(64).expect("closed privilege purchase");
                    send(&mut writer, 1, 64, &reply)?;
                }
                64 => {
                    if crate::ordinary_horn::purchase(&packet.body) {
                        ordinary_horn_delivery::buy(&mut writer, &mut session, services, now)?;
                        continue;
                    }
                    if guild_application_delivery::first_envelope_purchase(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    // Exact #511 paid ordinary grade-one avatar; the existing
                    // generic family deliberately continues to reject SKU120038.
                    if let Some(request) =
                        crate::avatar_cash_purchase::grade_one::parse_request(&packet.body)
                    {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let original_town = session.room_runtime.phase == "Town"
                            && session.room_runtime.town == 38
                            && session.room_runtime.area == 1
                            && session.room_runtime.backpack_init_sent
                            && !session.entry_quest_pending
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.pending_story_walk.is_none()
                            && session.room_runtime.siroco_chain_quest == 0
                            && session.room_runtime.dungeon_id == 0
                            && !session.room_runtime.player_dead;
                        let outcome = crate::avatar_cash_purchase::grade_one::execute(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id)),
                            story3147_current_town_owner(&session, services)?,
                            original_town,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for packet in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    // This exact single-style path is only for the normal
                    // already initialized Town selection. Source C64's lazy
                    // backpack prefix is outside this candidate; keep cold
                    // requests with the prior dispatcher, without faking it.
                    if session.room_runtime.phase == "Town"
                        && session.room_runtime.backpack_init_sent
                        && let Some(request) =
                            crate::avatar_cash_purchase::parse_request(&packet.body)
                    {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let outcome = crate::avatar_cash_purchase::execute(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for packet in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    if let Some(request) = crate::stack_cash_purchase::parse_request(&packet.body)
                        .filter(|request| {
                            !request.needs_warm_town()
                                || (session.room_runtime.phase == "Town"
                                    && session.room_runtime.backpack_init_sent)
                        })
                    {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let outcome = crate::stack_cash_purchase::execute(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for packet in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    if let Some(request) = crate::coin_cash_purchase::parse_request(&packet.body) {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let outcome = crate::coin_cash_purchase::execute(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for packet in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    if let Some(request) = crate::avatar_cash_expansion::parse_request(&packet.body)
                    {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let outcome = crate::avatar_cash_expansion::execute(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for packet in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    if let Some(request) = crate::bag_cash_expansion::parse_request(&packet.body) {
                        let selected_view = command_selected_view(&session).map_err(db)?;
                        let outcome = crate::bag_cash_expansion::execute(
                            &services.store,
                            selected_view.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::bag_cash_expansion::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for response in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )?;
                        }
                        continue;
                    }
                    if run_gold_contract_purchase(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                    )? {
                        continue;
                    }
                    let purchase = crate::account_cargo_purchase::parse_request(&packet.body);
                    let purchase_route = purchase.is_some();
                    let result = if let Some(request) = purchase {
                        let selected_view = command_selected_view(&session).map_err(db)?;
                        Some(
                            crate::account_cargo_purchase::execute(
                                &services.store,
                                selected_view.as_ref(),
                                session
                                    .selected
                                    .as_ref()
                                    .and_then(|row| session.roster_authority.get(&row.id)),
                                &session.room_runtime.phase,
                                current_town_owner(&session, services)?,
                                request,
                                (now / 1000) as i64,
                            )
                            .map_err(db)?,
                        )
                    } else {
                        crate::personal_cargo_expansion::execute_requested(
                            &services.store,
                            command_selected_view(&session).map_err(db)?.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            &packet.body,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    };
                    if let Some(result) = result {
                        if let Some(saved) = result.prepared {
                            if purchase_route {
                                session.roster_authority.insert(
                                    saved.character.id,
                                    crate::selection_session::RequestedRoster::from_physical(
                                        &saved.snapshot,
                                        &saved.character,
                                    )
                                    .map_err(db)?,
                                );
                                if let Some(row) = session
                                    .roster
                                    .iter_mut()
                                    .find(|row| row.id == saved.character.id)
                                {
                                    *row = saved.character.clone();
                                }
                                session.room_runtime.accepted_quests = crate::quests::accepted_ids(
                                    &saved.character.state().map_err(db)?,
                                )
                                .map_err(db)?;
                            } else {
                                crate::gold_contract_purchase::adopt_current_cache(
                                    &saved.snapshot,
                                    &saved.character,
                                    &mut session.roster,
                                    &mut session.roster_authority,
                                )
                                .map_err(db)?;
                                session.room_runtime.accepted_quests = crate::quests::accepted_ids(
                                    &saved.character.state().map_err(db)?,
                                )
                                .map_err(db)?;
                            }
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                        }
                        for response in result.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )?;
                        }
                    } else if crate::campaign86::p_profile()
                        && current_town_owner(&session, services)?
                    {
                        collection95::growth::reject_purchase(&mut writer, &session, &packet.body)?;
                    }
                }
                19 => {
                    if let Some(request) = crate::medal_moves_ordinary::parse(&packet.body) {
                        let context = crate::medal_moves_ordinary::Context {
                            current: current_town_owner(&session, services)?
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.siroco_chain_quest == 0,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            guild: (session.scene_guild, session.scene_circle),
                        };
                        let outcome = crate::medal_moves_ordinary::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::rune_moves::parse_move(&packet.body) {
                        let context = crate::rune_moves::Context {
                            current: session.selected.as_ref().is_some_and(|row| {
                                session.account.as_deref() == Some(row.account_id.as_str())
                            }),
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        };
                        let outcome = crate::rune_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            19,
                            Some(request),
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::pet_food_moves::parse(&packet.body) {
                        let context = crate::pet_food_moves::Context {
                            current: current_town_owner(&session, services)?
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.siroco_chain_quest == 0,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            guild: (session.scene_guild, session.scene_circle),
                        };
                        let outcome = crate::pet_food_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::pet_artifact_moves::parse(&packet.body) {
                        let events = crate::skin_slot_unlock::visible_configured_events(
                            services.activity_file.as_deref(),
                        )
                        .map_err(db)?;
                        let environment = crate::quests::QuestEnvironment {
                            visible_events: &events,
                            sanctuary_week: -1,
                        };
                        let context = crate::pet_artifact_moves::Context {
                            current: current_town_owner(&session, services)?
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.siroco_chain_quest == 0,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            guild: (session.scene_guild, session.scene_circle),
                            environment: &environment,
                        };
                        let outcome = crate::pet_artifact_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::pet_moves::parse(&packet.body) {
                        let events = crate::skin_slot_unlock::visible_configured_events(
                            services.activity_file.as_deref(),
                        )
                        .map_err(db)?;
                        let environment = crate::quests::QuestEnvironment {
                            visible_events: &events,
                            sanctuary_week: -1,
                        };
                        let context = crate::pet_moves::Context {
                            current: session.selected.as_ref().is_some_and(|row| {
                                session.account.as_deref() == Some(row.account_id.as_str())
                            }),
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            guild: (session.scene_guild, session.scene_circle),
                            environment: &environment,
                        };
                        let outcome = crate::pet_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        if outcome.worn {
                            let failures = services
                                .town_presence
                                .lock()
                                .map_err(|_| io::Error::other("town presence lock"))?
                                .refresh_actor(
                                    &services.store,
                                    peer,
                                    ((now / 1000) as i64, services.clock.monotonic_millis()?),
                                )?;
                            services
                                .peer_delivery_failures
                                .fetch_add(failures, Ordering::AcqRel);
                        }
                        continue;
                    }
                    if let Some(request) = crate::avatar_moves::parse(&packet.body) {
                        let hero_binding = sole_ordinary_hero_owner(&session, services, None);
                        let current = current_town_owner(&session, services)?;
                        let loaded_ordinary_dungeon = current
                            && session.ordinary_run.is_none()
                            && session.anton86.is_none()
                            && crate::avatar_moves::loaded_ordinary_dungeon(&session.room_runtime);
                        let context = crate::avatar_moves::Context {
                            current,
                            phase: &session.room_runtime.phase,
                            loaded_ordinary_dungeon,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            guild: (session.scene_guild, session.scene_circle),
                        };
                        let outcome = crate::avatar_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        let mut hero_after = None;
                        if let Some(saved) = outcome.prepared {
                            if outcome.committed_before.is_some() {
                                hero_after = Some(saved.snapshot.clone());
                            }
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                        }
                        let beast = if let Some((row, binding)) = session
                            .selected
                            .as_ref()
                            .zip(session.endpoint.binding().map_err(db)?)
                        {
                            session
                                .endpoint
                                .beast_appearance(&binding, row, (now / 1000) as i64)
                                .map_err(db)?
                        } else {
                            (0, u8::MAX)
                        };
                        for mut reply in outcome.packets {
                            // The mode-zero summary has a fixed leading appearance
                            // segment, before the variable encoded role name.
                            if reply.class == 0
                                && reply.opcode == 2
                                && reply.body.len() > 137
                                && reply.body[0] == 0
                            {
                                reply.body[136] = beast.0;
                                reply.body[137] = beast.1;
                            }
                            writer.write_packet(
                                MessageKey {
                                    class: reply.class,
                                    opcode: reply.opcode,
                                },
                                &reply.body,
                                reply.compressed,
                            )?;
                        }
                        if outcome.worn && session.room_runtime.phase == "Town" {
                            let failures = services
                                .town_presence
                                .lock()
                                .map_err(|_| io::Error::other("town presence lock"))?
                                .refresh_actor(
                                    &services.store,
                                    peer,
                                    ((now / 1000) as i64, services.clock.monotonic_millis()?),
                                )?;
                            services
                                .peer_delivery_failures
                                .fetch_add(failures, Ordering::AcqRel);
                        }
                        if let (Some(before), Some(after), Some(binding)) =
                            (outcome.committed_before, hero_after, hero_binding)
                        {
                            post_ordinary_gear_hero(
                                &mut writer,
                                &mut session,
                                services,
                                &before,
                                &after,
                                (&binding, false),
                                (now / 1000) as i64,
                            )?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_gear_wear::parse(&packet.body) {
                        let earned_coat = crate::ordinary_gear_wear::earned_coat_request(request);
                        let hero_binding =
                            sole_equipment_hero_owner(&session, services, None, earned_coat);
                        let context = crate::ordinary_gear_wear::Context {
                            current: session.selected.as_ref().is_some_and(|row| {
                                session.account.as_deref() == Some(row.account_id.as_str())
                            }),
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            guild: (session.scene_guild, session.scene_circle),
                        };
                        let outcome = crate::ordinary_gear_wear::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        let mut hero_after = None;
                        if let Some(saved) = outcome.prepared {
                            if outcome.committed_before.is_some() {
                                hero_after = Some(saved.snapshot.clone());
                            }
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: reply.class,
                                    opcode: reply.opcode,
                                },
                                &reply.body,
                                reply.compressed,
                            )?;
                        }
                        if let (Some(before), Some(after), Some(binding)) =
                            (outcome.committed_before, hero_after, hero_binding)
                        {
                            post_ordinary_gear_hero(
                                &mut writer,
                                &mut session,
                                services,
                                &before,
                                &after,
                                (&binding, earned_coat),
                                (now / 1000) as i64,
                            )?;
                        }
                        continue;
                    }
                    if crate::account_cargo_moves::confirmed_box_request(&packet.body) {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let request = crate::account_cargo_moves::parse_request(&packet.body)
                            .expect("confirmed box request");
                        let outcome = crate::account_cargo_moves::execute_confirmed_boxes(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                        .expect("confirmed box scope");
                        if publish_rejected_deposit_resync(
                            &mut writer,
                            &mut session,
                            services,
                            RejectedCargoPublication {
                                body: &packet.body,
                                saved: outcome.prepared.as_ref(),
                                packets: &outcome.packets,
                                source_aware: true,
                                publication_failure: outcome.publication_failure,
                                now: (now / 1000) as i64,
                            },
                        )? {
                            continue;
                        }
                        let committed = outcome.packets.first().is_some_and(|packet| {
                            packet.class == 1
                                && packet.opcode == 19
                                && packet.body.first() == Some(&1)
                        });
                        let mut shared = None;
                        if let Some(saved) = outcome.prepared {
                            if committed {
                                shared = Some(saved.snapshot.clone());
                            }
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for response in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )?;
                            replay_custody_main(
                                &mut writer,
                                &session,
                                crate::custody_replay::Route::Storage,
                                true,
                                &response,
                            )?;
                            if response.class == 0
                                && response.opcode == 13
                                && response.body.first() == Some(&12)
                                && let Some(snapshot) = shared.take()
                            {
                                account_cargo_delivery::publish(
                                    &session,
                                    services,
                                    &snapshot,
                                    (now / 1000) as i64,
                                )?;
                            }
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    if crate::myth_light_fd72::request_for(
                        &packet.body,
                        session.selected.as_ref(),
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let owner = current_town_owner(&session, services)?;
                        let selected = logical.as_ref().filter(|_| owner);
                        let requested = session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id));
                        let account = crate::account_cargo_moves::parse_request(&packet.body);
                        let result = if let Some(request) = account {
                            crate::account_cargo_moves::execute_requested(
                                &services.store,
                                selected,
                                requested,
                                &session.room_runtime.phase,
                                request,
                                (now / 1000) as i64,
                            )
                        } else if let Some(request) =
                            crate::personal_cargo::parse_personal_request(&packet.body)
                        {
                            crate::personal_cargo::execute_requested(
                                &services.store,
                                selected,
                                requested,
                                &session.room_runtime.phase,
                                request,
                                (now / 1000) as i64,
                            )
                        } else if let Some(request) =
                            crate::main_bag_moves::parse_request(&packet.body)
                        {
                            crate::main_bag_moves::execute_requested(
                                &services.store,
                                selected,
                                requested,
                                &session.room_runtime.phase,
                                request,
                                (now / 1000) as i64,
                            )
                        } else {
                            Ok(None)
                        }
                        .map_err(db)?;
                        if let Some(result) = result {
                            if publish_rejected_deposit_resync(
                                &mut writer,
                                &mut session,
                                services,
                                RejectedCargoPublication {
                                    body: &packet.body,
                                    saved: result.prepared.as_ref(),
                                    packets: &result.packets,
                                    source_aware: true,
                                    publication_failure: result.publication_failure,
                                    now: (now / 1000) as i64,
                                },
                            )? {
                                continue;
                            }
                            let accepted = result.packets.first().is_some_and(|p| {
                                p.class == 1 && p.opcode == 19 && p.body.first() == Some(&1)
                            });
                            let route = if account.is_some()
                                || crate::personal_cargo::parse_personal_request(&packet.body)
                                    .is_some()
                            {
                                crate::custody_replay::Route::Storage
                            } else {
                                crate::custody_replay::Route::Main
                            };
                            let committed = account.is_some()
                                && result.packets.first().is_some_and(|reply| {
                                    reply.class == 1
                                        && reply.opcode == 19
                                        && reply.body.first() == Some(&1)
                                });
                            let mut shared = None;
                            if let Some(saved) = result.prepared {
                                if committed {
                                    shared = Some(saved.snapshot.clone());
                                }
                                crate::gold_contract_purchase::adopt_current_cache(
                                    &saved.snapshot,
                                    &saved.character,
                                    &mut session.roster,
                                    &mut session.roster_authority,
                                )
                                .map_err(db)?;
                                session.room_runtime.accepted_quests = crate::quests::accepted_ids(
                                    &saved.character.state().map_err(db)?,
                                )
                                .map_err(db)?;
                                session.selected = Some(saved.character);
                                session.owner_snapshot = Some(saved.snapshot);
                            }
                            for response in result.packets {
                                writer.write_packet(
                                    MessageKey {
                                        class: response.class,
                                        opcode: response.opcode,
                                    },
                                    &response.body,
                                    response.compressed,
                                )?;
                                replay_custody_main(
                                    &mut writer,
                                    &session,
                                    route,
                                    accepted,
                                    &response,
                                )?;
                                if response.class == 0
                                    && response.opcode == 13
                                    && response.body.first() == Some(&12)
                                    && let Some(snapshot) = shared.take()
                                {
                                    account_cargo_delivery::publish(
                                        &session,
                                        services,
                                        &snapshot,
                                        (now / 1000) as i64,
                                    )?;
                                }
                            }
                            if let Some(error) = result.publication_failure {
                                return Err(db(error));
                            }
                            continue;
                        }
                    }
                    let account_request = crate::account_cargo_moves::parse_request(&packet.body);
                    let account_route = account_request.is_some();
                    let swap_request = crate::personal_cargo_swap::parse_request(&packet.body);
                    let swap_route = !account_route && swap_request.is_some();
                    let result = if let Some(request) = account_request {
                        crate::account_cargo_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    } else if let Some(request) = swap_request {
                        let selected_view = command_selected_view(&session).map_err(db)?;
                        Some(
                            crate::personal_cargo_swap::execute(
                                &services.store,
                                selected_view.as_ref(),
                                session
                                    .selected
                                    .as_ref()
                                    .and_then(|row| session.roster_authority.get(&row.id)),
                                &session.room_runtime.phase,
                                current_town_owner(&session, services)?,
                                request,
                                (now / 1000) as i64,
                            )
                            .map_err(db)?,
                        )
                    } else if let Some(request) =
                        crate::personal_cargo::parse_personal_request(&packet.body)
                    {
                        crate::personal_cargo::execute_plain_move(
                            &services.store,
                            session.selected.as_ref(),
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    } else if let Some(request) = crate::main_bag_moves::parse_request(&packet.body)
                    {
                        crate::main_bag_moves::execute(
                            &services.store,
                            session.selected.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            &session.room_runtime.phase,
                            request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    } else {
                        None
                    };
                    if let Some(result) = result {
                        if publish_rejected_deposit_resync(
                            &mut writer,
                            &mut session,
                            services,
                            RejectedCargoPublication {
                                body: &packet.body,
                                saved: result.prepared.as_ref(),
                                packets: &result.packets,
                                source_aware: false,
                                publication_failure: None,
                                now: (now / 1000) as i64,
                            },
                        )? {
                            continue;
                        }
                        let ordinary_main =
                            crate::main_bag_moves::parse_request(&packet.body).is_some();
                        let accepted = result.packets.first().is_some_and(|p| {
                            p.class == 1 && p.opcode == 19 && p.body.first() == Some(&1)
                        });
                        // Only a newly committed positive account move may publish a
                        // shared view. A rejection/resync never fans out.
                        let shared_commit = account_route
                            && result.packets.first().is_some_and(|p| {
                                p.class == 1 && p.opcode == 19 && p.body.first() == Some(&1)
                            });
                        let mut shared_snapshot = None;
                        if let Some(saved) = result.prepared {
                            if shared_commit {
                                shared_snapshot = Some(saved.snapshot.clone());
                            }
                            if swap_route {
                                // Source ApplyTicketRow changes this actor only;
                                // cached siblings retain their original authority.
                                session.roster_authority.insert(
                                    saved.character.id,
                                    crate::selection_session::RequestedRoster::from_physical(
                                        &saved.snapshot,
                                        &saved.character,
                                    )
                                    .map_err(db)?,
                                );
                                if let Some(row) = session
                                    .roster
                                    .iter_mut()
                                    .find(|row| row.id == saved.character.id)
                                {
                                    *row = saved.character.clone();
                                }
                                session.room_runtime.accepted_quests = crate::quests::accepted_ids(
                                    &saved.character.state().map_err(db)?,
                                )
                                .map_err(db)?;
                            } else {
                                session.adopt_roster_snapshot(&saved.snapshot);
                            }
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                        }
                        for response in result.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )?;
                            if ordinary_main {
                                replay_custody_main(
                                    &mut writer,
                                    &session,
                                    crate::custody_replay::Route::Main,
                                    accepted,
                                    &response,
                                )?;
                            }
                            if response.class == 0
                                && response.opcode == 13
                                && response.body.first() == Some(&12)
                                && let Some(snapshot) = shared_snapshot.take()
                            {
                                account_cargo_delivery::publish(
                                    &session,
                                    services,
                                    &snapshot,
                                    (now / 1000) as i64,
                                )?;
                            }
                        }
                    } else if session.selected.is_some()
                        && let Some(reply) =
                            crate::ordinary_gear_wear::unhandled_wear_reply(&packet.body)
                    {
                        send(&mut writer, 1, 19, &reply)?;
                    }
                }
                9 => {
                    if session.selected.is_none() {
                        send(&mut writer, 1, 9, &[0, 18, 0])?;
                    } else {
                        run_town_rest(
                            &mut writer,
                            &mut session,
                            services,
                            crate::store::TownRestOperation::Recover(&packet.body),
                            now,
                        )?;
                    }
                }
                16 => {
                    session.returned9503 = None;
                    if packet.body.len() < 5 || packet.body[4] > 4 {
                        send(&mut writer, 1, 16, &[0, 0, 0])?;
                        continue;
                    }
                    if session.selected.is_none() {
                        if session.room_runtime.phase == "Town" {
                            send(&mut writer, 1, 16, &[0, 20, 0])?;
                        }
                        continue;
                    }
                    let dungeon =
                        u32::from_le_bytes(packet.body[..4].try_into().expect("checked C16"));
                    if !crate::campaign86::allows_dungeon(dungeon).map_err(db)? {
                        send(&mut writer, 1, 16, &[0, 20, 0])?;
                        continue;
                    }
                    if wisdom_delivery::enter(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    if dungeon != 9507 {
                        session.returned9501 = None;
                    }
                    if dungeon == 9503
                        && acceleration9503_delivery::enter(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        continue;
                    }
                    if dungeon == 9502
                        && acceleration9502_delivery::enter(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        continue;
                    }
                    if dungeon == 9507
                        && acceleration9507_delivery::enter(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        continue;
                    }
                    if dungeon == 9501
                        && acceleration9501_delivery::enter(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        continue;
                    }
                    let campaign = if let Some(row) = session.selected.as_ref() {
                        crate::campaign86::requested(row, &session.room_runtime, dungeon)
                            .map_err(db)?
                    } else {
                        false
                    };
                    if !campaign && !crate::ordinary_catalog::native_ordinary(dungeon) {
                        // Exact source owner refusal only; no special admission.
                        if growth_gate_denial_delivery::try_denial(
                            &mut writer,
                            &session,
                            services,
                            &packet.body,
                        )? {
                            continue;
                        }
                        send(&mut writer, 1, 16, &[0, 20, 0])?;
                        continue;
                    }
                    if party_dungeon::enter(&mut session, services, &packet.body, now)? {
                        continue;
                    }
                    // Only an admitted, supported ordinary route reaches the
                    // Source remember boundary before pre-dungeon state and fatigue.
                    let story3147 = if let Some(row) = session.selected.as_ref() {
                        crate::story3147_entry::requested(row, &session.room_runtime, dungeon)
                            .map_err(db)?
                    } else {
                        false
                    };
                    let story3148 = if let Some(row) = session.selected.as_ref() {
                        crate::story3148_entry::requested(row, &session.room_runtime, dungeon)
                            .map_err(db)?
                    } else {
                        false
                    };
                    let story3149 = if let Some(row) = session.selected.as_ref() {
                        crate::story3149_entry::requested(row, &session.room_runtime, dungeon)
                            .map_err(db)?
                    } else {
                        false
                    };
                    let story3150 = if let Some(row) = session.selected.as_ref() {
                        crate::story3150_entry::requested(row, &session.room_runtime, dungeon)
                            .map_err(db)?
                    } else {
                        false
                    };
                    // Preserve the existing ordinary wrong-gate rejection;
                    // only the original 38/2 gate invokes the exact story preflight.
                    let story3151 = if let Some(row) = session.selected.as_ref() {
                        session.room_runtime.town == 38
                            && session.room_runtime.area == 2
                            && crate::story3151_entry::requested(
                                row,
                                &session.room_runtime,
                                dungeon,
                            )
                            .map_err(db)?
                    } else {
                        false
                    };
                    let story_entered_ticks =
                        if story3147 || story3148 || story3149 || story3150 || story3151 {
                            Some(crate::room_session::entered_at_ticks(now).map_err(db)?)
                        } else {
                            None
                        };
                    let remember_admitted = if campaign {
                        if !story3147_current_town_owner(&session, services)?
                            || session.scene_guild != 0
                            || session.scene_circle != 0
                        {
                            send(&mut writer, 1, 16, &[0, 20, 0])?;
                            continue;
                        }
                        false
                    } else if let Some(row) = session.selected.as_ref() {
                        if let Some(entered_ticks) = story_entered_ticks {
                            if !story3147_current_town_owner(&session, services)?
                                || session.scene_guild != 0
                                || session.scene_circle != 0
                            {
                                send(&mut writer, 1, 16, &[0, 20, 0])?;
                                continue;
                            }
                            let snapshot = services
                                .store
                                .account_snapshot(&row.account_id)
                                .map_err(db)?;
                            let supported = if story3151 {
                                crate::story3151_entry::preflight(
                                    &snapshot,
                                    row,
                                    &session.room_runtime,
                                    true,
                                    packet.body[4],
                                    (now / 1000) as i64,
                                    entered_ticks,
                                )
                                .map_err(db)?
                                .is_some()
                            } else if story3150 {
                                crate::story3150_entry::preflight(
                                    &snapshot,
                                    row,
                                    &session.room_runtime,
                                    true,
                                    packet.body[4],
                                    (now / 1000) as i64,
                                    entered_ticks,
                                )
                                .map_err(db)?
                                .is_some()
                            } else if story3149 {
                                crate::story3149_entry::preflight(
                                    &snapshot,
                                    row,
                                    &session.room_runtime,
                                    true,
                                    packet.body[4],
                                    (now / 1000) as i64,
                                    entered_ticks,
                                )
                                .map_err(db)?
                                .is_some()
                            } else if story3148 {
                                crate::story3148_entry::preflight(
                                    &snapshot,
                                    row,
                                    &session.room_runtime,
                                    true,
                                    packet.body[4],
                                    (now / 1000) as i64,
                                    entered_ticks,
                                )
                                .map_err(db)?
                                .is_some()
                            } else {
                                crate::story3147_entry::preflight(
                                    &snapshot,
                                    row,
                                    &session.room_runtime,
                                    true,
                                    packet.body[4],
                                    (now / 1000) as i64,
                                    entered_ticks,
                                )
                                .map_err(db)?
                                .is_some()
                            };
                            if !supported {
                                send(&mut writer, 1, 16, &[0, 20, 0])?;
                                continue;
                            }
                            true
                        } else {
                            crate::ordinary_catalog::anton_progress::blocked(
                                row,
                                dungeon,
                                (now / 1000) as i64,
                            )
                            .map_err(db)?
                            .is_none()
                                && crate::ordinary3_entry::remember_admitted(
                                    row,
                                    &session.room_runtime,
                                    dungeon,
                                    packet.body[4],
                                )
                                .map_err(db)?
                        }
                    } else {
                        false
                    };
                    if remember_admitted {
                        remember_public_town(&mut session, services, now)?;
                    }
                    if (story3147 || story3148 || story3149 || story3150 || story3151)
                        && !story3147_current_town_owner(&session, services)?
                    {
                        send(&mut writer, 1, 16, &[0, 20, 0])?;
                        continue;
                    }
                    let row = session
                        .selected
                        .as_ref()
                        .ok_or_else(|| db(StoreError::InvalidRecord))?;
                    let result = services.store.prepare_ordinary3_entry(
                        row,
                        &session.room_runtime,
                        &packet.body,
                        (now / 1000) as i64,
                        match story_entered_ticks {
                            Some(ticks) => ticks,
                            None => crate::room_session::entered_at_ticks(now).map_err(db)?,
                        },
                        (session.scene_guild, session.scene_circle),
                    );
                    let packets = match result {
                        Ok((prepared, runtime)) => {
                            session.room_runtime = runtime;
                            session.selected = Some(prepared.character);
                            session.owner_snapshot = Some(prepared.snapshot.clone());
                            session.adopt_roster_snapshot(&prepared.snapshot);
                            prepared.packets
                        }
                        Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                            let failed = crate::ordinary3_entry::save_failed_for_request(
                                row,
                                &session.room_runtime,
                                dungeon,
                                packet.body[4],
                            )
                            .map_err(db)?;
                            session.room_runtime = failed.runtime;
                            failed.packets
                        }
                        Err(error) => return Err(db(error)),
                    };
                    for packet in packets {
                        observe_full_rest_profile(&mut session, services, &packet)?;
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                462 => aura_travel(&mut writer, &mut session, services, &packet.body, now)?,
                745 => {
                    if !guild_hall_delivery::precheck(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? {
                        let owner = current_town_owner(&session, services)?;
                        crate::town_movement::precheck_area(
                            session.selected.as_ref(),
                            owner,
                            &mut session.room_runtime,
                            &packet.body,
                            |response| {
                                writer.write_packet(
                                    MessageKey {
                                        class: response.class,
                                        opcode: response.opcode,
                                    },
                                    &response.body,
                                    response.compressed,
                                )
                            },
                        )?;
                    }
                }
                132 => {
                    let owner = current_town_owner(&session, services)?;
                    crate::town_movement::resend_area(
                        session.selected.as_ref(),
                        &mut session.room_runtime,
                        owner,
                        |response| {
                            writer.write_packet(
                                MessageKey {
                                    class: response.class,
                                    opcode: response.opcode,
                                },
                                &response.body,
                                response.compressed,
                            )
                        },
                    )?;
                }
                863 if crate::campaign86::t_profile() => {
                    if let Some(row) = session.selected.as_ref()
                        && let Some(bytes) = packet.body.first_chunk::<4>()
                        && let Some(info) = crate::ordinary_catalog::anton_progress::info(
                            row,
                            u32::from_le_bytes(*bytes),
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    {
                        send(&mut writer, 0, 589, &info)?;
                    }
                }
                35 | 36 | 623 | 15 => {
                    if packet.key.opcode == 15
                        && acceleration9503_delivery::selector(
                            &mut writer,
                            &session,
                            services,
                            &packet.body,
                        )?
                    {
                        continue;
                    }
                    if packet.key.opcode == 15
                        && acceleration9502_delivery::selector(
                            &mut writer,
                            &session,
                            services,
                            &packet.body,
                        )?
                    {
                        continue;
                    }
                    if packet.key.opcode == 15
                        && acceleration9507_delivery::selector(
                            &mut writer,
                            &session,
                            services,
                            &packet.body,
                        )?
                    {
                        continue;
                    }
                    if packet.key.opcode == 15
                        && acceleration9501_delivery::selector(
                            &mut writer,
                            &session,
                            services,
                            &packet.body,
                        )?
                    {
                        continue;
                    }
                    if !guild_hall_delivery::movement(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )? {
                        let view = session.room_runtime.movement_view();
                        let current_owner = current_town_owner(&session, services)?;
                        let context = crate::town_movement::TownMovementContext {
                            current_owner,
                            now: (now / 1000) as i64,
                            tick: services.clock.monotonic_millis()?,
                            runtime: &view,
                        };
                        // C15 needs the fresh snapshot; movement itself does not.
                        let snapshot = if packet.key.opcode == 15 {
                            session
                                .selected
                                .as_ref()
                                .map(|row| services.store.account_snapshot(&row.account_id))
                                .transpose()
                                .map_err(db)?
                        } else {
                            None
                        };
                        let plan = crate::town_movement::plan_with_resume(
                            snapshot.as_ref(),
                            session.selected.as_ref(),
                            packet.key.opcode,
                            &packet.body,
                            &context,
                            town_resume_authority(services),
                        )
                        .map_err(db)?;
                        publish_town_movement(
                            &mut writer,
                            &mut session,
                            services,
                            plan,
                            current_owner,
                            now,
                        )?;
                    }
                }
                585 => {
                    if remote {
                        // This report can populate device state, never change the TLS owner.
                        if session.verified_mac.is_none()
                            && let Some(report) = NativeLogin585Layout::decode(&packet.body)
                                .ok()
                                .and_then(|v| v.report_observation())
                        {
                            let mac = normalize_mac(&report);
                            if !mac.is_empty() {
                                session.verified_mac = Some(mac);
                            }
                        }
                        continue;
                    }
                    if session.account.is_some() || session.rejected {
                        continue;
                    }
                    let report = NativeLogin585Layout::decode(&packet.body)
                        .ok()
                        .and_then(|v| v.report_observation());
                    if let Some(report) = report
                        && !bind_channel_handoff(&mut session, services, &report, remote_ip, now)?
                    {
                        session.account = services.pending.take(&report, None, now).map_err(db)?;
                        if session.account.is_some() {
                            session.verified_mac = Some(normalize_mac(&report));
                        }
                    }
                    if session.account.is_none() {
                        session.rejected = true;
                        retry(&mut writer, &mut session)?;
                    } else if session.list_due.is_some() {
                        session.list_due = None;
                        publish_roster(&mut writer, &mut session, services, now)?;
                    }
                }
                1 => {
                    let Ok(login) = NativeLogin1Layout::decode(&packet.body) else {
                        send(&mut writer, 1, 1, &[0, 1, 0])?;
                        continue;
                    };
                    if session.account.as_deref() != Some(login.account_observation().as_str()) {
                        send(&mut writer, 1, 1, &[0, 1, 0])?;
                        retry(&mut writer, &mut session)?;
                        break;
                    }
                    send(&mut writer, 1, 1, &welcome)?;
                    if packet.key.class == 1 {
                        let mut growth = std::mem::take(&mut session.growth_roster_designation);
                        growth.observe_actual_login(&session, services);
                        session.growth_roster_designation = growth;
                    }
                    let mut pixel = std::mem::take(&mut session.pixel_entry);
                    pixel_entry_delivery::observe_authenticated(
                        &session,
                        &mut pixel,
                        packet.key.class == 1,
                    );
                    session.pixel_entry = pixel;
                    let mut forest = std::mem::take(&mut session.forest_first_display);
                    forest.observe_authenticated(&session);
                    if packet.key.class == 1 {
                        let mut page = std::mem::take(&mut session.battlepass_first_page);
                        page.observe_authenticated(&session);
                        session.battlepass_first_page = page;
                    }
                    session.forest_first_display = forest;
                    if packet.key.class == 1 {
                        let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                        fleet.observe_authenticated_for_trade(&session);
                        session.airship_first_fleet = fleet;
                    }
                    if session.list_due.is_some() {
                        session.list_due = None;
                        publish_roster(&mut writer, &mut session, services, now)?;
                    }
                }
                8 => {
                    if session.account.is_some() {
                        session.list_due = None;
                        publish_roster(&mut writer, &mut session, services, now)?;
                        if packet.key.class == 1 && packet.body.is_empty() {
                            let mut growth = std::mem::take(&mut session.growth_roster_designation);
                            growth.observe_actual_roster(&session, services);
                            session.growth_roster_designation = growth;
                        }
                    } else if session.list_due == Some(0) {
                        send(&mut writer, 1, 8, &[0, 1, 0])?;
                    } else if session.rejected {
                        retry(&mut writer, &mut session)?;
                    } else if session.list_due.is_none() {
                        session.list_due = Some(now.saturating_add(1500));
                    }
                }
                5 => {
                    let Some(account) = session.account.as_deref() else {
                        send(&mut writer, 1, 5, &[0, 1, 0])?;
                        retry(&mut writer, &mut session)?;
                        continue;
                    };
                    let request = NativeCreation5Request::decode(&packet.body).ok();
                    let encoded = request
                        .as_ref()
                        .and_then(|r| NativeEncodedRoleName::new(profile().ok()?, r.name()).ok());
                    let row = if let (Some(request), Some(name)) = (&request, &encoded) {
                        services
                            .store
                            .create_character(
                                account,
                                name,
                                request.job(),
                                request.raw_branch(),
                                services.config.roster_slots,
                                i64::try_from(now / 1000).map_err(io::Error::other)?,
                            )
                            .map_err(db)?
                    } else {
                        None
                    };
                    if let Some(row) = row {
                        // The successful C5 index and the immediately
                        // following N2 must describe the same real roster.
                        // Never read a newer list after constructing the ACK.
                        let snapshot = services.store.account_snapshot(account).map_err(db)?;
                        let index = snapshot.characters.iter().position(|r| {
                            r.id == row.id && r.account_id == account && r.name == row.name
                        });
                        if let Some(index) = index {
                            let ack = NativeCreation5Reply::Accepted(
                                NativeCreation5Accepted::new(
                                    index as u16,
                                    encoded.as_ref().expect("created name").raw(),
                                )
                                .map_err(io::Error::other)?,
                            )
                            .encode();
                            send(&mut writer, 1, 5, &ack)?;
                        } else {
                            send(&mut writer, 1, 5, &[0, 1, 0])?;
                        }
                        publish_roster_snapshot(
                            &mut writer,
                            &mut session,
                            services,
                            now,
                            snapshot,
                        )?;
                    } else {
                        send(&mut writer, 1, 5, &[0, 20, 0])?;
                    }
                }
                6 => {
                    let Some(account) = session.account.as_deref() else {
                        continue;
                    };
                    let Some(request) = crate::store::DeleteRequest::parse(&packet.body) else {
                        send(&mut writer, 1, 6, &[0, 20, 0])?;
                        continue;
                    };
                    let removed = if session.selected.is_none() {
                        let online = services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?;
                        if online.contains_key(&request.id) {
                            false
                        } else if let Some(expected) = session.roster_authority.get(&request.id) {
                            match services.store.remove_character_confirmed(
                                account,
                                &request,
                                expected,
                                (now / 1000) as i64,
                                // No operator file means the supported fixed
                                // factory activity profile; growth is closed.
                                services.activity_file.is_none(),
                            ) {
                                Ok(removed) => removed,
                                Err(crate::store::StoreError::CommitOutcomeUnknown) => {
                                    return Err(io::Error::other(
                                        "role removal commit outcome unknown",
                                    ));
                                }
                                // DeleteCharacterByIdentity/SaveRosterRemoval
                                // does not catch SaveFile failures. Preserve
                                // the original zero-ACK transport close and
                                // transaction rollback; only a declined bool
                                // is the normal fail-delete response.
                                Err(error) => return Err(db(error)),
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if removed {
                        let mut body = vec![1];
                        body.extend(request.id.to_le_bytes());
                        send(&mut writer, 1, 6, &body)?;
                    } else {
                        send(&mut writer, 1, 6, &[0, 20, 0])?;
                    }
                    publish_roster(&mut writer, &mut session, services, now)?;
                }
                4 => {
                    pixel_entry_delivery::observe_manual_selection_attempt(
                        &mut session.pixel_entry,
                        packet.key.class == 1 && packet.body == [0, 0],
                    );
                    session.destiny_default_selection = None;
                    session.weekly_mission_selection = None;
                    let Some(account) = session.account.as_deref() else {
                        send(&mut writer, 1, 4, &[0, 1, 0])?;
                        retry(&mut writer, &mut session)?;
                        continue;
                    };
                    let selected = NativeSelection4Request::decode(&packet.body)
                        .ok()
                        .and_then(|r| session.roster.get(usize::from(r.roster_index())))
                        .filter(|row| row.account_id == account)
                        .cloned();
                    let Some(selected) = selected else {
                        send(&mut writer, 1, 4, &[0, 20, 0])?;
                        continue;
                    };
                    session.live_activity.clear_jar_shop();
                    let jar_progress_selection_schedule = services.journey_schedule.current();
                    let world_tree_profile = world_tree_delivery::capture_profile(services);
                    let pixel_profile = pixel_entry_delivery::profile(services)?;
                    let miang_profile = miang_refusal_delivery::capture_profile(services);
                    let epic_choice_profile =
                        epic_choice_refusal_delivery::capture_profile(services);
                    let knight_profile = knight_history_delivery::capture_profile(services);
                    let elf_song_profile = elf_song_default_delivery::capture_profile(services);
                    let jewel_profile = jewel_refusal_delivery::capture_profile(services);
                    let portal_profile = world_tree_portal_delivery::capture_profile(services);
                    let forest_display_profile =
                        session.forest_first_display.capture_selection(services);
                    let honey_profile = honey_first_delivery::capture_profile(services);
                    let flower_profile = flower_default_delivery::capture_profile(services);
                    let airship_profile = airship_first_fleet_delivery::capture_selection(
                        &session,
                        services,
                        &selected,
                        packet.key.class == 1 && packet.body == [0, 0],
                    );
                    let wood_profile = jar_free_wood_delivery::capture_profile(services);
                    let fruit_profile = fruit_welfare_first_delivery::capture_profile(services);
                    let battlepass_profile = session.battlepass_first_page.capture_selection(
                        services,
                        packet.key.class == 1 && packet.body == [0, 0],
                    );
                    if try_staged_selection(
                        &mut writer,
                        &mut session,
                        services,
                        selected.id,
                        now,
                        &jar_progress_selection_schedule,
                        (
                            &world_tree_profile,
                            &pixel_profile,
                            &portal_profile,
                            &jewel_profile,
                            &miang_profile,
                            &knight_profile,
                            &elf_song_profile,
                            &epic_choice_profile,
                            &honey_profile,
                            &flower_profile,
                            &airship_profile,
                            &wood_profile,
                            &forest_display_profile,
                            &fruit_profile,
                            &battlepass_profile,
                            growth_welcome_c4.take(),
                        ),
                    )? {
                        continue;
                    }
                    let mut online = services
                        .online
                        .lock()
                        .map_err(|_| io::Error::other("online session lock"))?;
                    if online.get(&selected.id).is_some_and(|owner| *owner != peer) {
                        return Err(io::Error::new(
                            io::ErrorKind::AlreadyExists,
                            "character already online",
                        ));
                    }
                    let old_ids: Vec<u16> = online
                        .iter()
                        .filter_map(|(&id, &owner)| (owner == peer).then_some(id))
                        .collect();
                    // C4 assigns the new Selected before unregistering old IDs.
                    // LeaveRest uses that row only for a same-ID reselection.
                    let previous_selected = session.selected.as_ref().map(|row| row.id);
                    session
                        .room_runtime
                        .cards
                        .selection_changed(previous_selected, Some(selected.id))
                        .map_err(db)?;
                    session.recent_emotes.clear();
                    session.rename_replay = None;
                    if crate::campaign86::s_profile() {
                        let state = selected.state().map_err(db)?;
                        writer
                            .set_growth_points(crate::growth_points::balance(&state).map_err(db)?);
                    }
                    session.selected = Some(selected);
                    session.purify_ready_at.clear();
                    session.ordinary_recovery_ready.clear();
                    leave_rest_ids(&mut session, services, &old_ids)?;
                    let selected = session.selected.as_ref().expect("selected C4 row");
                    let guild_runtime = crate::guild::GuildRuntime {
                        online: online
                            .keys()
                            .copied()
                            .filter(|id| online[id] != peer)
                            .collect(),
                        circles: session.guild_circles.clone(),
                    };
                    let prepared = match services.store.prepare_ordinary_town_entry_with_guild(
                        selected,
                        (now / 1000) as i64,
                        true,
                        !session.options_sent,
                        &guild_runtime,
                    ) {
                        Ok(prepared) => prepared,
                        Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => {
                            send(&mut writer, 1, 4, &[0, 20, 0])?;
                            continue;
                        }
                        Err(error) => return Err(db(error)),
                    };
                    guild_application_delivery::clear_invites(services, &session)?;
                    session.endpoint.bind(None).map_err(db)?;
                    online.retain(|_, owner| *owner != peer);
                    online.insert(selected.id, peer);
                    drop(online);
                    session
                        .endpoint
                        .set_adventure(Some(
                            crate::adventure_session::AdventureSession::from_snapshot(
                                &prepared.snapshot,
                                prepared.character.id,
                                (now / 1000) as i64,
                            )
                            .map_err(db)?,
                        ))
                        .map_err(db)?;
                    session
                        .room_runtime
                        .apply_ordinary_selection(
                            previous_selected,
                            &prepared.character,
                            session.channel_reconnect,
                            128,
                        )
                        .map_err(db)?;
                    session.channel_reconnect = false;
                    session.arad_refresh_at = crate::ordinary3_session::plan_arad_refresh(
                        &prepared.snapshot,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?;
                    session.selected = Some(prepared.character);
                    panda_delivery::clear_selection(&mut session);
                    session.assault_attachment.clear();
                    if let Some(row) = session.selected.as_ref() {
                        session.weekly_mission_selection =
                            Some((row.id, jar_progress_selection_schedule.clone()));
                        session
                            .world_tree
                            .completed_selection(row.id, world_tree_profile);
                        session
                            .pixel_entry
                            .completed_selection(row.id, pixel_profile.as_ref().cloned());
                        session
                            .miang_refusal
                            .completed_selection(row.id, miang_profile);
                        session
                            .epic_choice_refusal
                            .completed_selection(row.id, epic_choice_profile);
                        session
                            .knight_history
                            .completed_selection(row.id, knight_profile);
                        session
                            .elf_song_default
                            .completed_selection(row.id, elf_song_profile);
                        session
                            .jewel_refusal
                            .completed_selection(row.id, jewel_profile);
                        session
                            .world_tree_portal
                            .completed_selection(row.id, portal_profile);
                        session
                            .forest_first_display
                            .completed_selection(row.id, forest_display_profile.as_ref().cloned());
                        session
                            .battlepass_first_page
                            .completed_selection(row.id, battlepass_profile.as_ref().cloned());
                        session.jar_quote.retire();
                        session
                            .honey_first
                            .completed_selection(row.id, honey_profile);
                        session.flower_default.completed_selection(
                            &row.account_id,
                            row.id,
                            flower_profile,
                        );
                        session
                            .airship_first_fleet
                            .completed_selection(row.id, airship_profile);
                        session
                            .jar_free_wood
                            .completed_selection(row.id, wood_profile);
                        session
                            .fruit_welfare
                            .completed_selection(row.id, fruit_profile);
                    }
                    session.live_activity.clear_jar_progress();
                    if !jar_progress_selection_schedule.jar_progress_default_closed
                        || services.journey_schedule.current() != jar_progress_selection_schedule
                    {
                        if let Some(row) = session.selected.as_ref() {
                            session
                                .live_activity
                                .jar_progress_mark_unverified_selection(row.id);
                        }
                    }
                    session.adventure_group =
                        cached_adventure_group(&prepared.snapshot).map_err(db)?;
                    session.owner_snapshot = Some(prepared.snapshot.clone());
                    session.adopt_roster_snapshot(&prepared.snapshot);
                    cache_selected_resume_view(&mut session, &prepared.snapshot);
                    session.options_sent = true;
                    session.entry_quest_pending = true;
                    session.guild_circles = prepared.guild_circles;
                    session.scene_guild = prepared.scene_guild;
                    session.scene_circle = prepared.scene_circle;
                    session.completion_projection_character = None;
                    let mut town_burst = false;
                    for mut packet in prepared.packets {
                        if packet.class == 0 && packet.opcode == 1361 {
                            continue;
                        }
                        crate::character_options::project_stored_story_packet(
                            &services.store,
                            session.selected.as_ref(),
                            &mut packet,
                        )
                        .map_err(db)?;
                        if packet.class == 0
                            && packet.opcode == 1605
                            && services.journey_schedule.current().weekly_enabled
                        {
                            weekly_publish(&mut writer, &mut session, services, true)?;
                            session.live_activity.weekly_published();
                        }
                        if packet.class == 0 && packet.opcode == 23 {
                            town_burst = true;
                        }
                        if town_burst {
                            observe_full_rest_profile(&mut session, services, &packet)?;
                        }
                        if packet.class == 0 && packet.opcode == 108 {
                            packet.body = match pixel_entry_delivery::selection_visibility(
                                &session,
                                services,
                                pixel_profile.as_ref(),
                                &prepared.snapshot,
                            )
                            .or_else(|| {
                                forest_first_display_delivery::selection_visibility(
                                    &session,
                                    services,
                                    forest_display_profile.as_ref(),
                                    &prepared.snapshot,
                                )
                            })
                            .or_else(|| {
                                battlepass_first_page_delivery::selection_visibility(
                                    &session,
                                    services,
                                    battlepass_profile.as_ref(),
                                    &prepared.snapshot,
                                )
                            }) {
                                Some(body) => body,
                                None => crate::live_activity_schedule::visibility_body(
                                    &services.journey_schedule.current(),
                                )?,
                            };
                        }
                        if packet.class == 0 && packet.opcode == 273 {
                            packet.body =
                                role_friend_delivery::selected_body(&session, services, now)
                                    .map_err(db)?;
                        }
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                        if town_burst && town_switch_boundary(&packet) {
                            publish_town_login_switch(&mut writer, &mut session, services)?;
                        }
                        if packet.class == 0 && packet.opcode == 108 {
                            session.live_activity.display_published(packet.body.clone());
                        }
                        if packet.class == 0 && packet.opcode == 1331 {
                            share_account_profile(
                                &session,
                                services,
                                &prepared.snapshot,
                                (now / 1000) as i64,
                            )?;
                        }
                    }
                    if services.journey_schedule.current().enabled {
                        journey_login(&mut session, services, now)?;
                        journey_publish(&mut writer, &mut session, services, now)?;
                        journey_time(&mut session, services, now, false, false)?;
                    }
                }
                39 | 43 => {
                    if session.acceleration9503.is_some() {
                        if packet.key.opcode == 39 {
                            let _ = acceleration9503_delivery::report_known_death(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                            )?;
                        }
                        continue;
                    }
                    if session.acceleration9502.is_some() {
                        if packet.key.opcode == 39 {
                            let _ = acceleration9502_delivery::report_known_death(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                            )?;
                        }
                        continue;
                    }
                    if session.acceleration9507.is_some() {
                        if packet.key.opcode == 39 {
                            let _ = acceleration9507_delivery::report_known_death(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                            )?;
                        }
                        continue;
                    }
                    if session.acceleration9501.is_some() {
                        if packet.key.opcode == 39 {
                            let _ = acceleration9501_delivery::report_known_death(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                            )?;
                        }
                        continue;
                    }
                    if packet.key.opcode == 43
                        && wisdom_delivery::pickup(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        post_dispatch = None;
                        drop(command_guard.take());
                        continue;
                    }
                    if packet.key.opcode == 39
                        && wisdom_delivery::combat(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        post_dispatch = None;
                        drop(command_guard.take());
                        continue;
                    }
                    if packet.key.opcode == 43
                        && session.selected.is_some()
                        && !current_town_owner(&session, services)?
                    {
                        send(&mut writer, 1, 43, &[0, 20, 0])?;
                        continue;
                    }
                    if packet.key.opcode == 43
                        && let Some(rejection) = crate::stale_ground_pickup::rejected(
                            &session.room_runtime,
                            session.selected.as_ref(),
                            session.account.as_deref(),
                            &packet.body,
                        )
                    {
                        send(
                            &mut writer,
                            rejection.class,
                            rejection.opcode,
                            &rejection.body,
                        )?;
                        continue;
                    }
                    if packet.key.opcode == 39
                        && run_gate19_power_object(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            (now / 1000) as i64,
                        )?
                    {
                        continue;
                    }
                    if packet.key.opcode == 39
                        && run_ordinary_toby_object(
                            &mut writer,
                            &mut session,
                            services,
                            Some(&packet.body),
                            (now / 1000) as i64,
                        )?
                    {
                        continue;
                    }
                    if run_ordinary_three(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    let cache = session.endpoint.adventure().map_err(db)?;
                    let (Some(row), Some(cache)) = (session.selected.as_ref(), cache.as_ref())
                    else {
                        send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                        continue;
                    };
                    let context = crate::adventure_session::AdventureCommandContext {
                        before: row,
                        runtime: &session.room_runtime,
                        cache,
                        now: (now / 1000) as i64,
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let result = match services.store.prepare_tutorial_command(
                        &context,
                        packet.key.opcode,
                        &packet.body,
                    ) {
                        Ok(prepared) => prepared,
                        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                            send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                            continue;
                        }
                        Err(error) => return Err(db(error)),
                    };
                    let terminal = result.terminal;
                    let prepared = result.prepared;
                    session.selected = Some(prepared.character);
                    session.owner_snapshot = Some(prepared.snapshot.clone());
                    session.adopt_roster_snapshot(&prepared.snapshot);
                    session.room_runtime = result.runtime;
                    session
                        .endpoint
                        .set_adventure(Some(result.adventure))
                        .map_err(db)?;
                    for packet in prepared.packets {
                        observe_full_rest_profile(&mut session, services, &packet)?;
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                    if let Some(mut terminal) = terminal {
                        // Source optional first-room wear runs only after the
                        // actual XP commit and its original N37/skill prefix.
                        if terminal.requires_wear() {
                            if !current_town_owner(&session, services)? {
                                return Err(io::Error::other("tutorial wear owner changed"));
                            }
                            let expected = session
                                .selected
                                .as_ref()
                                .ok_or_else(|| io::Error::other("missing current tutorial role"))?;
                            if let Some(wear) = services
                                .store
                                .prepare_tutorial_wear(expected, &mut terminal)
                                .map_err(db)?
                            {
                                session.selected = Some(wear.character);
                                session.owner_snapshot = Some(wear.snapshot.clone());
                                session.adopt_roster_snapshot(&wear.snapshot);
                                if !current_town_owner(&session, services)? {
                                    return Err(io::Error::other("tutorial wear owner changed"));
                                }
                                for packet in wear.packets {
                                    observe_full_rest_profile(&mut session, services, &packet)?;
                                    writer.write_packet(
                                        MessageKey {
                                            class: packet.class,
                                            opcode: packet.opcode,
                                        },
                                        &packet.body,
                                        packet.compressed,
                                    )?;
                                }
                            }
                        }
                        if terminal.requires_completion() {
                            // Original terminal completion is a separate
                            // current-owner save after XP and optional wear.
                            // A failing save closes without N31.
                            if !current_town_owner(&session, services)? {
                                return Err(io::Error::other("tutorial completion owner changed"));
                            }
                            session.room_runtime = terminal.runtime().clone();
                            let expected = session
                                .selected
                                .as_ref()
                                .ok_or_else(|| io::Error::other("missing current tutorial role"))?;
                            let completed = services
                                .store
                                .prepare_tutorial_terminal(expected, &mut terminal)
                                .map_err(db)?;
                            session.selected = Some(completed.character);
                            session.owner_snapshot = Some(completed.snapshot.clone());
                            session.adopt_roster_snapshot(&completed.snapshot);
                            if !current_town_owner(&session, services)? {
                                return Err(io::Error::other("tutorial completion owner changed"));
                            }
                            for packet in completed.packets {
                                observe_full_rest_profile(&mut session, services, &packet)?;
                                writer.write_packet(
                                    MessageKey {
                                        class: packet.class,
                                        opcode: packet.opcode,
                                    },
                                    &packet.body,
                                    packet.compressed,
                                )?;
                            }
                        }
                        if !current_town_owner(&session, services)? {
                            return Err(io::Error::other("tutorial completion owner changed"));
                        }
                        let expected = session
                            .selected
                            .as_ref()
                            .ok_or_else(|| io::Error::other("missing current tutorial role"))?;
                        let after = services
                            .store
                            .prepare_tutorial_terminal_post(expected, &terminal)
                            .map_err(db)?;
                        session.selected = Some(after.prepared.character);
                        session.owner_snapshot = Some(after.prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&after.prepared.snapshot);
                        session.room_runtime = after.runtime;
                        session
                            .endpoint
                            .set_adventure(Some(after.adventure))
                            .map_err(db)?;
                        for packet in after.prepared.packets {
                            observe_full_rest_profile(&mut session, services, &packet)?;
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                    }
                }
                40 | 41 => {
                    if wisdom_delivery::life_command(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    if run_ordinary_life(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                    )? {
                        continue;
                    }
                    let Some(row) = session.selected.as_ref().filter(|_| {
                        crate::tutorial_flags::TUTORIAL_DUNGEONS
                            .contains(&session.room_runtime.dungeon_id)
                    }) else {
                        if packet.key.opcode == 41 {
                            send(&mut writer, 1, 41, &[0, 0, 0])?;
                        }
                        continue;
                    };
                    let result = services.store.prepare_tutorial_life(
                        row,
                        &session.room_runtime,
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                    );
                    let (prepared, runtime) = match result {
                        Ok(prepared) => prepared,
                        Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                            if packet.key.opcode == 41 {
                                send(&mut writer, 1, 41, &[0, 0, 0])?;
                            }
                            continue;
                        }
                        Err(error) => return Err(db(error)),
                    };
                    session.selected = Some(prepared.character);
                    session.owner_snapshot = Some(prepared.snapshot.clone());
                    session.adopt_roster_snapshot(&prepared.snapshot);
                    session.room_runtime = runtime;
                    for packet in prepared.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                46 | 117 => {
                    if session.acceleration9503.is_some() {
                        if packet.key.opcode == 46 {
                            let _ = acceleration9503_delivery::settle_known_clear(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                                now,
                            )?;
                        }
                        continue;
                    }
                    if session.acceleration9502.is_some() {
                        if packet.key.opcode == 46 {
                            let _ = acceleration9502_delivery::settle_known_clear(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                                now,
                            )?;
                        }
                        continue;
                    }
                    if session.acceleration9507.is_some() {
                        if packet.key.opcode == 46 {
                            let _ = acceleration9507_delivery::settle_known_clear(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                                now,
                            )?;
                        }
                        continue;
                    }
                    if session.acceleration9501.is_some() {
                        if packet.key.opcode == 46 {
                            let _ = acceleration9501_delivery::settle_known_clear(
                                &mut writer,
                                &mut session,
                                services,
                                &packet.body,
                                now,
                            )?;
                        }
                        continue;
                    }
                    if packet.key.opcode == 46
                        && wisdom_delivery::settle(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        post_dispatch = None;
                        drop(command_guard.take());
                        continue;
                    }
                    let tutorial = crate::tutorial_flags::TUTORIAL_DUNGEONS
                        .contains(&session.room_runtime.dungeon_id);
                    if session.selected.is_none() || !tutorial {
                        if packet.key.opcode == 117 {
                            let actor = packet.body.get(2..4).map_or([0, 0], |v| [v[0], v[1]]);
                            send(&mut writer, 0, 115, &[1, 1, actor[0], actor[1]])?;
                        }
                        continue;
                    }
                    let row = session.selected.as_ref().expect("selected tutorial");
                    let (prepared, runtime) = services
                        .store
                        .prepare_tutorial_finish(
                            row,
                            &session.room_runtime,
                            packet.key.opcode,
                            &packet.body,
                        )
                        .map_err(db)?;
                    session.selected = Some(prepared.character);
                    session.owner_snapshot = Some(prepared.snapshot.clone());
                    session.adopt_roster_snapshot(&prepared.snapshot);
                    session.room_runtime = runtime;
                    for packet in prepared.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                37 | 42 | 45 => {
                    if session.acceleration9503.is_some() {
                        match packet.key.opcode {
                            37 => {
                                let _ = acceleration9503_delivery::first_load(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            42 => {
                                if !acceleration9503_delivery::return_known_settled(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                    (now / 1000) as i64,
                                )? {
                                    let _ = acceleration9503_delivery::return_first(
                                        &mut writer,
                                        &mut session,
                                        services,
                                        &packet.body,
                                        (now / 1000) as i64,
                                    )?;
                                }
                            }
                            45 => {
                                let _ = acceleration9503_delivery::move_forward(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if session.acceleration9502.is_some() {
                        match packet.key.opcode {
                            37 => {
                                let _ = acceleration9502_delivery::first_load(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            42 => {
                                if !acceleration9502_delivery::return_known_settled(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                    (now / 1000) as i64,
                                )? {
                                    let _ = acceleration9502_delivery::return_first(
                                        &mut writer,
                                        &mut session,
                                        services,
                                        &packet.body,
                                        (now / 1000) as i64,
                                    )?;
                                }
                            }
                            45 => {
                                let _ = acceleration9502_delivery::move_forward(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if session.acceleration9507.is_some() {
                        match packet.key.opcode {
                            37 => {
                                let _ = acceleration9507_delivery::first_load(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            42 => {
                                if !acceleration9507_delivery::return_known_settled(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                    (now / 1000) as i64,
                                )? {
                                    let _ = acceleration9507_delivery::return_first(
                                        &mut writer,
                                        &mut session,
                                        services,
                                        &packet.body,
                                        (now / 1000) as i64,
                                    )?;
                                }
                            }
                            45 => {
                                let _ = acceleration9507_delivery::move_forward(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if session.acceleration9501.is_some() {
                        match packet.key.opcode {
                            37 => {
                                let _ = acceleration9501_delivery::first_load(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            42 => {
                                if !acceleration9501_delivery::return_known_settled(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                    (now / 1000) as i64,
                                )? {
                                    let _ = acceleration9501_delivery::return_first(
                                        &mut writer,
                                        &mut session,
                                        services,
                                        &packet.body,
                                        (now / 1000) as i64,
                                    )?;
                                }
                            }
                            45 => {
                                let _ = acceleration9501_delivery::move_forward(
                                    &mut writer,
                                    &mut session,
                                    services,
                                    &packet.body,
                                )?;
                            }
                            _ => {}
                        }
                        continue;
                    }
                    let story3150 =
                        crate::story3150_entry::first_slice_active(&session.room_runtime);
                    let story3151 =
                        crate::story3151_entry::first_slice_active(&session.room_runtime);
                    // Exact source current-owner room and incomplete return
                    // only, checked against physical state.
                    let first3150_snapshot = if story3150 || story3151 {
                        let Some(row) = session.selected.as_ref() else {
                            send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                            continue;
                        };
                        if !story3147_current_town_owner(&session, services)?
                            || session.scene_guild != 0
                            || session.scene_circle != 0
                        {
                            send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                            continue;
                        }
                        let physical = services
                            .store
                            .account_snapshot(&row.account_id)
                            .map_err(db)?;
                        let current = if story3151 {
                            match packet.key.opcode {
                                37 | 42 => crate::story3151_entry::loading_scope(
                                    &physical,
                                    row,
                                    &session.room_runtime,
                                    true,
                                    (now / 1000) as i64,
                                    packet.key.opcode == 42,
                                ),
                                _ => Ok(false),
                            }
                        } else if packet.key.opcode == 42 {
                            crate::story3150_entry::retreat_scope(
                                &physical,
                                row,
                                &session.room_runtime,
                                (now / 1000) as i64,
                                true,
                            )
                        } else if packet.key.opcode == 37 {
                            crate::story3150_entry::loading_scope(
                                &physical,
                                row,
                                &session.room_runtime,
                                true,
                                (now / 1000) as i64,
                                false,
                            )
                        } else {
                            Ok(false)
                        };
                        if !current.map_err(db)? {
                            send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                            continue;
                        }
                        Some(physical)
                    } else {
                        None
                    };
                    if packet.key.opcode == 42
                        && wisdom_delivery::return_to_town(
                            &mut writer,
                            &mut session,
                            services,
                            &packet.body,
                            now,
                        )?
                    {
                        continue;
                    }
                    if wisdom_delivery::room_command(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    // An active third story must not fall through to the
                    // base exit with its unpaid/unknown reservation. The
                    // real settled C42 is handled by the dedicated dispatch
                    // above. Ordinary early retreat/auto-clear exit for
                    // this route is not yet admitted by this narrow path.
                    let active_story3147 = (!session.room_runtime.campaign86
                        && matches!(session.room_runtime.siroco_chain_quest, 3147..=3149))
                        && matches!(
                            session.room_runtime.phase.as_str(),
                            "DungeonSelect" | "Dungeon"
                        );
                    if active_story3147
                        && (packet.key.opcode == 42
                            || !story3147_current_town_owner(&session, services)?)
                    {
                        send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                        continue;
                    }
                    let Some(row) = session.selected.as_ref() else {
                        send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                        continue;
                    };
                    if packet.key.opcode == 42
                        && (session.room_runtime.campaign86
                            || crate::ordinary_catalog::native_ordinary(
                                session.room_runtime.dungeon_id,
                            ))
                    {
                        let snapshot = first3150_snapshot
                            .as_ref()
                            .or(session.owner_snapshot.as_ref())
                            .ok_or_else(|| io::Error::other("missing ordinary exit snapshot"))?;
                        let adventure = crate::adventure::NativeAdventureProfile::from_snapshot(
                            snapshot,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        let actor = crate::ordinary3_exit_session::actor(
                            snapshot,
                            row,
                            &adventure.name,
                            adventure.level,
                            (now / 1000) as i64,
                            (session.scene_guild, session.scene_circle),
                        )
                        .map_err(db)?;
                        let context = crate::ordinary3_exit::Ordinary3ExitContext {
                            selected: true,
                            current_owner: true,
                            now: (now / 1000) as i64,
                            now_millis: i64::try_from(now).map_err(io::Error::other)?,
                            runtime: &session.room_runtime,
                            actor: &actor,
                            rest_store_ok: true,
                            title_store_ok: true,
                            pending_clear: false,
                            unclaimed_free_card: false,
                        };
                        if story3150 || story3151 {
                            let preview =
                                crate::ordinary3_exit::plan(snapshot, row, &packet.body, &context)
                                    .map_err(db)?;
                            if !crate::story3150_entry::retreat_plan_matches(
                                row,
                                &session.room_runtime,
                                &preview,
                            )
                            .map_err(db)?
                            {
                                send(&mut writer, 1, 42, &[0, 20, 0])?;
                                continue;
                            }
                        }
                        let step = crate::ordinary3_exit_session::prepare_exit(
                            &services.store,
                            snapshot,
                            row,
                            &packet.body,
                            &context,
                            session.rest_cache.as_ref(),
                            || {
                                services
                                    .clock
                                    .monotonic_millis()
                                    .map_err(|_| StoreError::Unavailable)
                            },
                        )
                        .map_err(db)?;
                        if current_town_owner(&session, services)? {
                            crate::ordinary_recovery::clear_after_ordinary_exit(
                                &mut session.ordinary_recovery_ready,
                                &step.runtime.phase,
                                &step.packets,
                            );
                        }
                        session.room_runtime = step.runtime;
                        if story3151 && session.room_runtime.phase == "Town" {
                            session.room_runtime.story3151_entry = None;
                        }
                        session.selected = Some(step.character);
                        session.adopt_roster_snapshot(&step.snapshot);
                        session.owner_snapshot = Some(step.snapshot);
                        session.rest_cache = step.rest_cache;
                        for packet in step.packets {
                            // The fixed fd72 C42 publishes N1734 followed by
                            // the quest snapshot; only the historical town
                            // exit publisher retains legacy N345. Keep that
                            // publisher unchanged outside this proven route.
                            if (story3150 || story3151) && packet.class == 0 && packet.opcode == 345
                            {
                                continue;
                            }
                            observe_full_rest_profile(&mut session, services, &packet)?;
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        continue;
                    }
                    let prepared = if packet.key.opcode == 37 {
                        services.store.prepare_room_loading(
                            row,
                            &session.room_runtime,
                            (now / 1000) as i64,
                        )
                    } else if packet.key.opcode == 45 {
                        services.store.prepare_room_transition(
                            row,
                            &session.room_runtime,
                            &packet.body,
                            (now / 1000) as i64,
                        )
                    } else {
                        services.store.prepare_town_exit_command(
                            row,
                            &session.room_runtime,
                            42,
                            &packet.body,
                            (now / 1000) as i64,
                            (session.scene_guild, session.scene_circle),
                        )
                    };
                    let (prepared, runtime) = match prepared {
                        Ok(prepared) => prepared,
                        Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                            send(&mut writer, 1, packet.key.opcode, &[0, 20, 0])?;
                            continue;
                        }
                        Err(error) => return Err(db(error)),
                    };
                    // Source ordinary Toby loading publishes READY but does
                    // not refresh Selected or its hidden fixed-material token
                    // before the pending object resumes. A read-only C37
                    // must not rebind this old session to a newer pool.
                    let toby_read_only = packet.key.opcode == 37
                        && session.room_runtime.dungeon_id == 3
                        && session.room_runtime.legacy_story(3146)
                        && prepared.character == *row;
                    session.room_runtime = runtime;
                    if !toby_read_only {
                        session.selected = Some(prepared.character);
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                    }
                    for packet in prepared.packets {
                        if packet.class == 0
                            && packet.opcode == 30
                            && session.ordinary_run.is_some()
                            && ordinary_card_scope(session)
                        {
                            services.party_sessions.loaded(session, packet)?;
                            continue;
                        }
                        observe_full_rest_profile(&mut session, services, &packet)?;
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                    if packet.key.opcode == 37
                        && session.room_runtime.phase == "Dungeon"
                        && !story3151
                    {
                        run_ordinary_toby_object(
                            &mut writer,
                            &mut session,
                            services,
                            None,
                            (now / 1000) as i64,
                        )?;
                    }
                }
                777 => {
                    let current = if let Some(row) = session.selected.as_ref() {
                        services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?
                            .get(&row.id)
                            == Some(&peer)
                    } else {
                        false
                    };
                    let at = (now / 1000) as i64;
                    let result = crate::career_change::execute(
                        &services.store,
                        crate::career_change::Scope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            current,
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: at,
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved {
                        let before = session
                            .selected
                            .clone()
                            .ok_or_else(|| db(StoreError::InvalidRecord))?;
                        let adventure = NativeAdventureProfile::from_snapshot(&saved.snapshot, at)
                            .map_err(db)?;
                        let actor = crate::ordinary3_exit_session::actor(
                            &saved.snapshot,
                            &saved.character,
                            &adventure.name,
                            adventure.level,
                            at,
                            (session.scene_guild, session.scene_circle),
                        )
                        .map_err(db)?;
                        let packets = crate::career_change::success_packets(
                            &saved.snapshot,
                            &before,
                            &saved.character,
                            &actor,
                            at,
                        )
                        .map_err(db)?;
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                .map_err(db)?;
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                        let mut summary_sent = false;
                        for p in packets {
                            if p.class == 0 && p.opcode == 2 {
                                if summary_sent {
                                    session.rest_cache = crate::town_rest_session::profile(
                                        session.selected.as_ref(),
                                        &session.room_runtime.phase,
                                        session.rest_cache.as_ref(),
                                        services.clock.monotonic_millis()?,
                                        true,
                                    )
                                    .map_err(db)?;
                                }
                                summary_sent = true;
                            }
                            writer.write_packet(
                                MessageKey {
                                    class: p.class,
                                    opcode: p.opcode,
                                },
                                &p.body,
                                p.compressed,
                            )?;
                        }
                        let row = session.selected.as_ref().expect("saved career owner");
                        if let Some(cache) = session
                            .endpoint
                            .adventure()
                            .map_err(db)?
                            .filter(|cache| cache.owner == row.id)
                            && cache.day == crate::journey::service_day(at).map_err(db)?
                        {
                            let (hero_globals, hero_packets) =
                                crate::career_change::refresh_arad_heroes(&saved.snapshot, at)
                                    .map_err(db)?;
                            let physical = saved
                                .snapshot
                                .characters
                                .iter()
                                .find(|physical| physical.id == row.id)
                                .ok_or_else(|| db(StoreError::InvalidRecord))?;
                            let hero_saved = services
                                .store
                                .save_ordinary3_adventure(&saved.snapshot, physical, &hero_globals)
                                .map_err(db)?;
                            session.owner_snapshot = Some(hero_saved.snapshot.clone());
                            session.adopt_roster_snapshot(&hero_saved.snapshot);
                            for p in hero_packets {
                                writer.write_packet(
                                    MessageKey {
                                        class: p.class,
                                        opcode: p.opcode,
                                    },
                                    &p.body,
                                    p.compressed,
                                )?;
                            }
                            let row = session.selected.as_ref().expect("saved career owner");
                            let post = crate::career_change::after_career_command(
                                &hero_saved.snapshot,
                                row,
                                &crate::adventure_session::AdventureCommandContext {
                                    before: &before,
                                    runtime: &session.room_runtime,
                                    cache: &cache,
                                    now: at,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?;
                            let physical = hero_saved
                                .snapshot
                                .characters
                                .iter()
                                .find(|physical| physical.id == row.id)
                                .ok_or_else(|| db(StoreError::InvalidRecord))?;
                            let synced = services
                                .store
                                .save_ordinary3_adventure(
                                    &hero_saved.snapshot,
                                    physical,
                                    &post.globals,
                                )
                                .map_err(db)?;
                            session.owner_snapshot = Some(synced.snapshot.clone());
                            session.adopt_roster_snapshot(&synced.snapshot);
                            session
                                .endpoint
                                .set_adventure(Some(post.cache))
                                .map_err(db)?;
                            for p in post.packets {
                                writer.write_packet(
                                    MessageKey {
                                        class: p.class,
                                        opcode: p.opcode,
                                    },
                                    &p.body,
                                    p.compressed,
                                )?;
                            }
                            share_account_profile(&session, services, &synced.snapshot, at)?;
                        }
                    } else {
                        for p in result.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: p.class,
                                    opcode: p.opcode,
                                },
                                &p.body,
                                p.compressed,
                            )?;
                        }
                    }
                }
                1880 => {
                    let current = if let Some(row) = session.selected.as_ref() {
                        services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?
                            .get(&row.id)
                            == Some(&peer)
                    } else {
                        false
                    };
                    let at = (now / 1000) as i64;
                    let result = crate::branch_select::execute(
                        &services.store,
                        crate::branch_select::Scope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            current,
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result {
                        let changed = saved.changed;
                        let before = session
                            .selected
                            .clone()
                            .ok_or_else(|| db(StoreError::InvalidRecord))?;
                        let adventure = NativeAdventureProfile::from_snapshot(&saved.snapshot, at)
                            .map_err(db)?;
                        let actor = crate::ordinary3_exit_session::actor(
                            &saved.snapshot,
                            &saved.character,
                            &adventure.name,
                            adventure.level,
                            at,
                            (session.scene_guild, session.scene_circle),
                        )
                        .map_err(db)?;
                        let packets = crate::branch_select::success_packets(
                            &saved.snapshot,
                            &saved.character,
                            &actor,
                            at,
                        )
                        .map_err(db)?;
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                .map_err(db)?;
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                        let mut summary_sent = false;
                        for p in packets {
                            if p.class == 0 && p.opcode == 2 {
                                if summary_sent {
                                    session.rest_cache = crate::town_rest_session::profile(
                                        session.selected.as_ref(),
                                        &session.room_runtime.phase,
                                        session.rest_cache.as_ref(),
                                        services.clock.monotonic_millis()?,
                                        true,
                                    )
                                    .map_err(db)?;
                                }
                                summary_sent = true;
                            }
                            writer.write_packet(
                                MessageKey {
                                    class: p.class,
                                    opcode: p.opcode,
                                },
                                &p.body,
                                p.compressed,
                            )?;
                        }
                        let row = session.selected.as_ref().expect("saved branch owner");
                        if let Some(cache) = session
                            .endpoint
                            .adventure()
                            .map_err(db)?
                            .filter(|cache| changed && cache.owner == row.id)
                            && cache.day == crate::journey::service_day(at).map_err(db)?
                        {
                            let (hero_globals, hero_packets) =
                                crate::career_change::refresh_arad_heroes(&saved.snapshot, at)
                                    .map_err(db)?;
                            let physical = saved
                                .snapshot
                                .characters
                                .iter()
                                .find(|physical| physical.id == row.id)
                                .ok_or_else(|| db(StoreError::InvalidRecord))?;
                            let hero_saved = services
                                .store
                                .save_ordinary3_adventure(&saved.snapshot, physical, &hero_globals)
                                .map_err(db)?;
                            session.owner_snapshot = Some(hero_saved.snapshot.clone());
                            session.adopt_roster_snapshot(&hero_saved.snapshot);
                            for p in hero_packets {
                                writer.write_packet(
                                    MessageKey {
                                        class: p.class,
                                        opcode: p.opcode,
                                    },
                                    &p.body,
                                    p.compressed,
                                )?;
                            }
                            let row = session.selected.as_ref().expect("saved career owner");
                            let post = crate::career_change::after_career_command(
                                &hero_saved.snapshot,
                                row,
                                &crate::adventure_session::AdventureCommandContext {
                                    before: &before,
                                    runtime: &session.room_runtime,
                                    cache: &cache,
                                    now: at,
                                    guild: (session.scene_guild, session.scene_circle),
                                },
                            )
                            .map_err(db)?;
                            let physical = hero_saved
                                .snapshot
                                .characters
                                .iter()
                                .find(|physical| physical.id == row.id)
                                .ok_or_else(|| db(StoreError::InvalidRecord))?;
                            let synced = services
                                .store
                                .save_ordinary3_adventure(
                                    &hero_saved.snapshot,
                                    physical,
                                    &post.globals,
                                )
                                .map_err(db)?;
                            session.owner_snapshot = Some(synced.snapshot.clone());
                            session.adopt_roster_snapshot(&synced.snapshot);
                            session
                                .endpoint
                                .set_adventure(Some(post.cache))
                                .map_err(db)?;
                            for p in post.packets {
                                writer.write_packet(
                                    MessageKey {
                                        class: p.class,
                                        opcode: p.opcode,
                                    },
                                    &p.body,
                                    p.compressed,
                                )?;
                            }
                            share_account_profile(&session, services, &synced.snapshot, at)?;
                        }
                    } else {
                        send(&mut writer, 1, 1880, &[0, 7, 0])?;
                    }
                }
                1449 => {
                    let current = session.room_runtime.phase == "Town"
                        && story3147_current_town_owner(&session, services)?;
                    let outcome = crate::manual_past_skip::execute(
                        &services.store,
                        crate::manual_past_skip::Scope {
                            row: session.selected.as_ref(),
                            expected: session.owner_snapshot.as_ref(),
                            current,
                            warm_ordinary: crate::ordinary_kept_potion::legal_room(
                                &session.room_runtime,
                                session.entry_quest_pending,
                            ) && !session.room_runtime.channel_entry_area_pending
                                && session.room_runtime.dungeon_id == 0
                                && session.room_runtime.wisdom.is_none(),
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    if let Some(accepted) = outcome.accepted {
                        session.room_runtime.accepted_quests = accepted;
                    }
                    for packet in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                1422 => {
                    // Source manual preview is read-only; C1449 separately validates
                    // the current original ordinary owner and actual source plan.
                    let current = session.room_runtime.phase == "Town"
                        && current_town_owner(&session, services)?;
                    let logical = if current {
                        command_selected_view(&session).map_err(db)?
                    } else {
                        None
                    };
                    send(
                        &mut writer,
                        1,
                        1422,
                        crate::manual_past_preview::preview(
                            logical.as_ref(),
                            current,
                            &session.room_runtime.phase,
                            &packet.body,
                        ),
                    )?;
                }
                1421 => {
                    let authority = session
                        .selected
                        .as_ref()
                        .and_then(|row| session.roster_authority.get(&row.id));
                    let current = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    let result = crate::switch_commands::execute_c1(
                        &services.store,
                        crate::switch_commands::SwitchScope {
                            selected: session.selected.as_ref(),
                            authority,
                            account: session.account.as_deref(),
                            current,
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved.as_ref() {
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    result.publish(
                        &mut session.selected,
                        &mut session.owner_snapshot,
                        &mut session.roster,
                        |class, opcode, body| send_c1(&mut writer, class, opcode, body),
                    )?;
                }
                483 => {
                    let authority = session
                        .selected
                        .as_ref()
                        .and_then(|row| session.roster_authority.get(&row.id));
                    let switch_before = authority
                        .map(|view| &view.row)
                        .or(session.selected.as_ref())
                        .filter(|row| row.state_json.contains("\"skill_switch_cn\""))
                        .cloned();
                    let result = crate::skill_training::execute_reset_scoped(
                        &services.store,
                        crate::skill_training::ResetScope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                            authority,
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved.as_ref() {
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    result.publish_reset(
                        &services.store,
                        &mut session.selected,
                        &mut session.owner_snapshot,
                        &mut session.roster,
                        (now / 1000) as i64,
                        |class, opcode, body| send(&mut writer, class, opcode, body),
                    )?;
                    let switch_after = session.selected.as_ref().map(|row| {
                        session
                            .roster_authority
                            .get(&row.id)
                            .map_or(row, |view| &view.row)
                    });
                    crate::switch_commands::publish_skill_change_c1(
                        &services.store,
                        switch_before.as_ref(),
                        switch_after,
                        &session.room_runtime.phase,
                        (now / 1000) as i64,
                        |class, opcode, body| send_c1(&mut writer, class, opcode, body),
                    )?;
                }
                29 => {
                    let authority = session
                        .selected
                        .as_ref()
                        .and_then(|row| session.roster_authority.get(&row.id));
                    let switch_before = authority
                        .map(|view| &view.row)
                        .or(session.selected.as_ref())
                        .filter(|row| row.state_json.contains("\"skill_switch_cn\""))
                        .cloned();
                    let result = crate::skill_training::execute_scoped(
                        &services.store,
                        crate::skill_training::TrainingScope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                            authority,
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved.as_ref() {
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    result.publish_training(
                        crate::skill_training::TrainingPublication {
                            store: &services.store,
                            selected: &mut session.selected,
                            owner_snapshot: &mut session.owner_snapshot,
                            roster: &mut session.roster,
                            account: session.account.as_deref(),
                            now: (now / 1000) as i64,
                        },
                        |class, opcode, body| send(&mut writer, class, opcode, body),
                    )?;
                    let switch_after = session.selected.as_ref().map(|row| {
                        session
                            .roster_authority
                            .get(&row.id)
                            .map_or(row, |view| &view.row)
                    });
                    crate::switch_commands::publish_skill_change_c1(
                        &services.store,
                        switch_before.as_ref(),
                        switch_after,
                        &session.room_runtime.phase,
                        (now / 1000) as i64,
                        |class, opcode, body| send_c1(&mut writer, class, opcode, body),
                    )?;
                }
                34 => {
                    let current = if let Some(row) = session.selected.as_ref() {
                        services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?
                            .get(&row.id)
                            == Some(&peer)
                    } else {
                        false
                    };
                    let current = if crate::mia_faction_prereq::targets(&packet.body) {
                        if !crate::mia_faction_prereq::warm_location(
                            &session.room_runtime,
                            session.entry_quest_pending,
                        ) {
                            send(&mut writer, 1, 34, &[0, 7, 0])?;
                            continue;
                        }
                        current && story3147_current_town_owner(&session, services)?
                    } else {
                        current
                    };
                    let result = crate::quest_complete::execute_scoped(
                        &services.store,
                        crate::quest_complete::FinishScope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            current,
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                            selected_snapshot: session.owner_snapshot.as_ref(),
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved {
                        let before = session.selected.as_ref().expect("completed selected owner");
                        let story3150_before =
                            (result.quest == 3150 && before.job == 9).then(|| before.clone());
                        let adventure_before =
                            matches!(result.quest, 13050 | 13053).then(|| before.clone());
                        let mut packets =
                            if let Some((prior, physical)) = result.shared_before.as_ref() {
                                crate::quest_complete::packets_with_pool(
                                    physical,
                                    &saved.snapshot,
                                    &saved.character,
                                    result.quest,
                                    result.exp,
                                    (now / 1000) as i64,
                                    Some(prior),
                                )
                            } else {
                                crate::quest_complete::packets(
                                    before,
                                    &saved.snapshot,
                                    &saved.character,
                                    result.quest,
                                    result.exp,
                                    (now / 1000) as i64,
                                )
                            }
                            .map_err(db)?;
                        if (result.quest == 6170 && crate::campaign86::j_profile())
                            || (crate::quests::northmyre(result.quest)
                                && crate::completion_projection::grow(before).map_err(db)?
                                    != crate::completion_projection::grow(&saved.character)
                                        .map_err(db)?)
                        {
                            let seconds = (now / 1000) as i64;
                            let appearance =
                                if let Some(binding) = session.endpoint.binding().map_err(db)? {
                                    session
                                        .endpoint
                                        .beast_appearance(&binding, &saved.character, seconds)
                                        .map_err(db)?
                                } else {
                                    (0, 0)
                                };
                            let (scene, detail) = crate::town_beast::actor_views(
                                &saved.snapshot,
                                &saved.character,
                                appearance,
                                seconds,
                                (session.scene_guild, session.scene_circle),
                                true,
                            )
                            .map_err(db)?;
                            let at = packets
                                .iter()
                                .position(|p| p.opcode == 19)
                                .unwrap_or(packets.len());
                            packets.splice(
                                at..at,
                                std::iter::once(scene).chain(detail).map(|body| {
                                    crate::town_entry::EntryPacket {
                                        class: 0,
                                        opcode: 2,
                                        body,
                                        compressed: false,
                                    }
                                }),
                            );
                        }
                        session
                            .room_runtime
                            .adopt_quest_handin(result.quest, &saved.character)
                            .map_err(db)?;
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                        crate::town_title::publish(&packets, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                        // Source C34 for this verified completed 3150 route
                        // emits only the current owner's changed adventure
                        // progress after the committed hand-in frames. Never
                        // run a mutable generic adventure suffix here.
                        if let Some(before) = story3150_before
                            && current
                            && session.arad_region == 0
                            && session.arad_refresh_at == 0
                            && crate::story3150_entry::handin_progress_town_scope(
                                &session.room_runtime,
                            )
                            .map_err(db)?
                            && sole_bound_adventure_owner(&session, services, Some(&saved.snapshot))
                                .is_some()
                            && let Some(row) = session.selected.as_ref()
                            && saved
                                .snapshot
                                .characters
                                .iter()
                                .any(|physical| physical == row)
                            && let Some(mut cache) = session.endpoint.adventure().map_err(db)?
                        {
                            let at = (now / 1000) as i64;
                            let context =
                                crate::ordinary3_session::OrdinaryCommandContext::source_factory_default(
                                    34,
                                    &packet.body,
                                    current,
                                    &services.pickup_rules,
                                    (session.scene_guild, session.scene_circle),
                                    session.arad_refresh_at,
                                );
                            // The C39 source proof already restricts this
                            // helper to a purely local progress change with
                            // no additional globals/challenges/other HUD data.
                            // Unsupported suffixes do not repeat a committed
                            // hand-in or publish a speculative packet.
                            if let Ok((progress, packets)) =
                                crate::ordinary3_session::story3150_progress_only(
                                    &saved.snapshot,
                                    row,
                                    &before,
                                    &session.room_runtime,
                                    &cache,
                                    &context,
                                    at,
                                )
                                && !packets.is_empty()
                            {
                                crate::town_title::publish(&packets, |p| {
                                    writer.write_packet(
                                        MessageKey {
                                            class: p.class,
                                            opcode: p.opcode,
                                        },
                                        &p.body,
                                        p.compressed,
                                    )
                                })?;
                                cache.progress = progress;
                                session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                            }
                        }
                        // The original C34 dispatch refreshes the owner's
                        // adventure progress after the saved hand-in frames.
                        // Only the verified district daily paths are opened here.
                        if let Some(before) = adventure_before {
                            let row = session.selected.as_ref().expect("completed selected owner");
                            let at = (now / 1000) as i64;
                            if let Some(mut cache) = session
                                .endpoint
                                .adventure()
                                .map_err(db)?
                                .filter(|cache| current && cache.owner == row.id)
                                && cache.day == crate::journey::service_day(at).map_err(db)?
                            {
                                // A pre-existing Lv100 character earns
                                // mastery only after the successful daily
                                // hand-in. The ordinary C34 EXP field is 0.
                                if row.level == 100 {
                                    let total = crate::tutorial_combat::character_mastery(
                                        &saved.snapshot.globals,
                                        row,
                                    )
                                    .map_err(db)?;
                                    if total != cache.last_mastery_experience {
                                        let p = crate::tutorial_combat::experience_packet(
                                            row,
                                            &saved.snapshot.globals,
                                        )
                                        .map_err(db)?;
                                        cache.last_mastery_experience = total;
                                        session
                                            .endpoint
                                            .set_adventure(Some(cache.clone()))
                                            .map_err(db)?;
                                        writer.write_packet(
                                            MessageKey {
                                                class: p.class,
                                                opcode: p.opcode,
                                            },
                                            &p.body,
                                            p.compressed,
                                        )?;
                                    }
                                }
                                let post = crate::adventure_session::after_tutorial_command(
                                    &saved.snapshot,
                                    row,
                                    &crate::adventure_session::AdventureCommandContext {
                                        before: &before,
                                        runtime: &session.room_runtime,
                                        cache: &cache,
                                        now: at,
                                        guild: (session.scene_guild, session.scene_circle),
                                    },
                                )
                                .map_err(db)?;
                                let physical = saved
                                    .snapshot
                                    .characters
                                    .iter()
                                    .find(|physical| physical.id == row.id)
                                    .ok_or_else(|| db(StoreError::InvalidRecord))?;
                                let synced = services
                                    .store
                                    .save_ordinary3_adventure(
                                        &saved.snapshot,
                                        physical,
                                        &post.globals,
                                    )
                                    .map_err(db)?;
                                session.owner_snapshot = Some(synced.snapshot.clone());
                                session.adopt_roster_snapshot(&synced.snapshot);
                                crate::town_title::publish(&post.packets, |packet| {
                                    writer.write_packet(
                                        MessageKey {
                                            class: packet.class,
                                            opcode: packet.opcode,
                                        },
                                        &packet.body,
                                        packet.compressed,
                                    )
                                })?;
                                session
                                    .endpoint
                                    .set_adventure(Some(post.cache))
                                    .map_err(db)?;
                            }
                        }
                    } else {
                        for packet in crate::quest_complete::failure_packets(&result).map_err(db)? {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                    }
                }
                33 if crate::quest_arrival::request(&packet.body) => {
                    let mia = crate::mia_faction_prereq::targets(&packet.body);
                    let scope = crate::quest_arrival::Scope {
                        row: session.selected.as_ref(),
                        account: session.account.as_deref(),
                        current: if mia {
                            story3147_current_town_owner(&session, services)?
                        } else {
                            current_town_owner(&session, services)?
                        },
                        authority: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id)),
                        runtime: &session.room_runtime,
                        body: &packet.body,
                        now: (now / 1000) as i64,
                    };
                    let result = if mia {
                        crate::quest_arrival::execute_mia(
                            &services.store,
                            scope,
                            session.owner_snapshot.as_ref(),
                            session.entry_quest_pending,
                        )
                    } else {
                        crate::quest_arrival::execute(&services.store, scope)
                    }
                    .map_err(db)?;
                    if let Some(mut saved) = result {
                        let story_packets = std::mem::take(&mut saved.packets);
                        crate::quest_abandon::adopt_saved(
                            saved,
                            crate::quest_abandon::AbandonCache {
                                selected: &mut session.selected,
                                owner_snapshot: &mut session.owner_snapshot,
                                roster: &mut session.roster,
                                authority: &mut session.roster_authority,
                                accepted: &mut session.room_runtime.accepted_quests,
                            },
                        )
                        .map_err(db)?;
                        let ack = crate::quest_arrival::ack(
                            &packet.body,
                            session
                                .owner_snapshot
                                .as_ref()
                                .expect("C33 committed snapshot"),
                            session.selected.as_ref().expect("C33 committed role"),
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        send(&mut writer, 1, 33, &ack)?;
                        for item in story_packets {
                            writer.write_packet(
                                MessageKey {
                                    class: item.class,
                                    opcode: item.opcode,
                                },
                                &item.body,
                                item.compressed,
                            )?;
                        }
                        let active = crate::quest_arrival::active(
                            session
                                .owner_snapshot
                                .as_ref()
                                .expect("C33 committed snapshot"),
                            session.selected.as_ref().expect("C33 committed role"),
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        send(&mut writer, 0, 561, &active)?;
                        if session.room_runtime.campaign86
                            && !session.room_runtime.settlement_started
                            && let Some(book) = crate::campaign86::configured().map_err(db)?
                            && let Some(l) = book.current(&session.room_runtime)
                            && matches!(l.quest, 3272 | 3599 | 3858)
                            && u32::from(u16::from_le_bytes([ack[1], ack[2]])) == l.quest
                            && book.cinematic_clear(&session.room_runtime)
                        {
                            session.room_runtime.settlement_started = true;
                            session.room_runtime.op31_sent = true;
                            send(&mut writer, 0, 31, &[0])?;
                        }
                    } else {
                        send(&mut writer, 1, 33, &[0, 7, 0])?;
                    }
                }
                33 if crate::quest_arrival::collection_progress_target(&packet.body).is_some() => {
                    let quest = crate::quest_arrival::collection_progress_target(&packet.body)
                        .expect("scoped ordinary collection progress");
                    let current = session.room_runtime.phase == "Town"
                        && story3147_current_town_owner(&session, services)?;
                    let response = if current {
                        let row = session.selected.as_ref().expect("current collection owner");
                        let snapshot = services
                            .store
                            .account_snapshot(&row.account_id)
                            .map_err(db)?;
                        crate::quest_arrival::collection_progress_response(
                            &snapshot,
                            row,
                            &session.room_runtime,
                            current,
                            quest,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    } else {
                        crate::quest_arrival::collection_progress_rejected()
                    };
                    send(&mut writer, 1, 33, &response)?;
                }
                31 => {
                    let current = if let Some(row) = session.selected.as_ref() {
                        services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?
                            .get(&row.id)
                            == Some(&peer)
                    } else {
                        false
                    };
                    // Original C31 replays the returning owner's detailed
                    // town appearance once, before any quest result. It is
                    // independent of accepted/completed task state.
                    if let (Some(row), Some(snapshot)) =
                        (session.selected.as_ref(), session.owner_snapshot.as_ref())
                        && current
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.need_town_avatar_resend
                        && packet.body.len() >= 4
                        && story3147_current_town_owner(&session, services)?
                        && let Some(appearance) =
                            crate::town_exit::take_quest_accept_avatar_fallback(
                                snapshot,
                                row,
                                &mut session.room_runtime,
                                current,
                                packet.body.len(),
                                (now / 1000) as i64,
                                (session.scene_guild, session.scene_circle),
                            )
                            .map_err(db)?
                    {
                        observe_full_rest_profile(&mut session, services, &appearance)?;
                        writer.write_packet(
                            MessageKey {
                                class: appearance.class,
                                opcode: appearance.opcode,
                            },
                            &appearance.body,
                            appearance.compressed,
                        )?;
                    }
                    let events = BTreeSet::new();
                    let environment = crate::quests::QuestEnvironment {
                        visible_events: &events,
                        sanctuary_week: -1,
                    };
                    let result = crate::quest_accept::execute_scoped(
                        &services.store,
                        crate::quest_accept::AcceptScope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            current,
                            phase: &session.room_runtime.phase,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                            authority: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            session_accepted: Some(&session.room_runtime.accepted_quests),
                            environment: &environment,
                        },
                    )
                    .map_err(db)?;
                    result.publish(
                        crate::quest_accept::AcceptPublication {
                            selected: &mut session.selected,
                            owner_snapshot: &mut session.owner_snapshot,
                            roster: &mut session.roster,
                            authority: &mut session.roster_authority,
                            accepted: &mut session.room_runtime.accepted_quests,
                            now: (now / 1000) as i64,
                            environment: &environment,
                        },
                        |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        },
                    )?;
                }
                28 | 331 => {
                    let result = crate::skill_edit::execute_scoped(
                        &services.store,
                        crate::skill_edit::SkillEditScope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            phase: &session.room_runtime.phase,
                            opcode: packet.key.opcode,
                            body: &packet.body,
                            now: (now / 1000) as i64,
                            selected_snapshot: session.owner_snapshot.as_ref(),
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = result.saved.as_ref() {
                        session.roster_authority.insert(
                            saved.character.id,
                            crate::selection_session::RequestedRoster::from_physical(
                                &saved.snapshot,
                                &saved.character,
                            )
                            .map_err(db)?,
                        );
                    }
                    result.publish(
                        &mut session.selected,
                        &mut session.owner_snapshot,
                        &mut session.roster,
                        |ack| send(&mut writer, 1, packet.key.opcode, ack),
                    )?;
                }
                485 if packet.body.first() == Some(&1) => {
                    let outcome = crate::pc_weapon::execute(
                        &services.store,
                        crate::pc_weapon::Scope {
                            selected: session.selected.as_ref(),
                            expected: session.owner_snapshot.as_ref(),
                            current_owner: current_town_owner(&session, services)?,
                            phase: &session.room_runtime.phase,
                            grade: crate::pc_rewards::FACTORY_REWARD_GRADE,
                            now: (now / 1000) as i64,
                        },
                        &packet.body,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                .map_err(db)?;
                        if let Some(row) = session
                            .roster
                            .iter_mut()
                            .find(|r| r.id == saved.character.id)
                        {
                            *row = saved.character;
                            session.roster_authority.insert(
                                row.id,
                                crate::selection_session::RequestedRoster::from_physical(
                                    &saved.snapshot,
                                    row,
                                )
                                .map_err(db)?,
                            );
                        }
                    }
                    for packet in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                485 if packet.body.first() != Some(&1) && session.selected.is_some() => {
                    let row = session.selected.as_ref().expect("selected skill panel");
                    let snapshot = services
                        .store
                        .account_snapshot(&row.account_id)
                        .map_err(db)?;
                    let premium =
                        crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)
                            .map_err(db)?;
                    let body = crate::skills::skill19_body(
                        row,
                        crate::skills::NativeTpCatalog::pinned().map_err(db)?,
                        premium.skill_contract((now / 1000) as i64),
                    )
                    .map_err(db)?;
                    send(&mut writer, 0, 19, &body)?;
                }
                32 => {
                    let result = crate::quest_abandon::execute_scoped(
                        &services.store,
                        crate::quest_abandon::AbandonScope {
                            row: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            body: &packet.body,
                            now: (now / 1000) as i64,
                            authority: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                        },
                    )
                    .map_err(db)?;
                    if let Some(error) = result.failure {
                        send(&mut writer, 1, 32, &[0, error, 0])?;
                        continue;
                    }
                    let before = session.selected.clone().expect("selected C32");
                    let saved = result.saved.expect("saved C32");
                    let quest = result.quest.expect("accepted C32");
                    crate::quest_abandon::adopt_saved(
                        saved,
                        crate::quest_abandon::AbandonCache {
                            selected: &mut session.selected,
                            owner_snapshot: &mut session.owner_snapshot,
                            roster: &mut session.roster,
                            authority: &mut session.roster_authority,
                            accepted: &mut session.room_runtime.accepted_quests,
                        },
                    )
                    .map_err(db)?;
                    let activity = crate::quest_abandon::configured_quest_activity(
                        services.activity_file.as_deref(),
                    )
                    .map_err(db)?;
                    let environment = activity.view();
                    crate::quest_abandon::publish_session(
                        crate::quest_abandon::AbandonPublication {
                            before: &before,
                            snapshot: session.owner_snapshot.as_ref().expect("C32 owner snapshot"),
                            row: session.selected.as_ref().expect("C32 saved row"),
                            quest,
                            now: (now / 1000) as i64,
                            environment: &environment,
                            pending: &mut session.room_runtime.pending_story_walk,
                        },
                        |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        },
                    )?;
                }
                475 => {
                    // Source acknowledges the HUD confirmation before AddExp.
                    // A subsequent SQL exception must not invent an XP reply.
                    send(&mut writer, 1, 475, &[1])?;
                    let result = crate::tutorial_level::execute(
                        &services.store,
                        session.selected.as_ref(),
                        session.account.as_deref(),
                        session.room_runtime.dungeon_id,
                    )
                    .map_err(db)?;
                    if let Some(row) = result.selected.as_ref() {
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&row.state().map_err(db)?).map_err(db)?;
                        session.selected = Some(row.clone());
                    }
                    if let Some(snapshot) = result.snapshot.as_ref() {
                        session.owner_snapshot = Some(snapshot.clone());
                        session.adopt_roster_snapshot(snapshot);
                    }
                    let (exp, mastery) = crate::tutorial_level::exp_body(&result).map_err(db)?;
                    if let (Some(total), Some(mut cache)) =
                        (mastery, session.endpoint.adventure().map_err(db)?)
                    {
                        cache.last_mastery_experience = total;
                        session.endpoint.set_adventure(Some(cache)).map_err(db)?;
                    }
                    send(&mut writer, 0, 37, &exp)?;
                    if result.level > result.previous_level
                        && let (Some(row), Some(snapshot)) = (&result.selected, &result.snapshot)
                    {
                        let premium = crate::premium_state::PremiumView::read(
                            &snapshot.globals,
                            &row.account_id,
                        )
                        .map_err(db)?;
                        let skills = crate::skills::skill19_body(
                            row,
                            crate::skills::NativeTpCatalog::pinned().map_err(db)?,
                            premium.skill_contract((now / 1000) as i64),
                        )
                        .map_err(db)?;
                        send(&mut writer, 0, 19, &skills)?;
                    }
                    let events = BTreeSet::new();
                    let env = crate::quests::QuestEnvironment {
                        visible_events: &events,
                        sanctuary_week: -1,
                    };
                    if let Some(quests) =
                        crate::tutorial_level::offer_body(&result, &env).map_err(db)?
                    {
                        send(&mut writer, 0, 21, &quests)?;
                    }
                }
                143 => {
                    let valid_flag = packet.body.len() == 6 && packet.body[5] == 1 && {
                        let flag = u32::from_le_bytes(
                            packet.body[1..5].try_into().expect("four flag bytes"),
                        );
                        (packet.body[0] == 0 && flag <= 102) || (packet.body[0] == 1 && flag < 16)
                    };
                    if !valid_flag {
                        send(&mut writer, 1, 143, &[1, 0])?;
                        continue;
                    }
                    if let Some(row) = session.selected.as_ref() {
                        let context = crate::tutorial_flags::TutorialContext {
                            phase: &session.room_runtime.phase,
                            current_player: true,
                            dungeon: session.room_runtime.dungeon_id,
                            room: session.room_runtime.room,
                        };
                        if packet.body[0] == 0 {
                            let flag = packet.body[1];
                            let potion = context.phase == "Dungeon"
                                && flag == 38
                                && crate::tutorial_flags::TUTORIAL_DUNGEONS
                                    .contains(&context.dungeon)
                                && (context.dungeon != 7115 || context.room == 2);
                            if crate::tutorial_flags::watched_cutscenes(row)
                                .map_err(db)?
                                .contains(&flag)
                                || (potion && row.state().map_err(db)?["tutorial_finished"] == true)
                            {
                                send(&mut writer, 1, 143, &[1, 0])?;
                                continue;
                            }
                        }
                        let prepared = match services.store.prepare_tutorial_flags(
                            row,
                            &packet.body,
                            (now / 1000) as i64,
                            &context,
                        ) {
                            Ok(prepared) => prepared,
                            Err(StoreError::RevisionConflict) => {
                                // Account flags do not depend on a character-state
                                // compare-and-swap. Retry against the current owner
                                // row without replacing this session's selected row.
                                if packet.body.len() == 6
                                    && packet.body[0] == 1
                                    && packet.body[5] == 1
                                    && u32::from_le_bytes(
                                        packet.body[1..5].try_into().expect("four flag bytes"),
                                    ) < 16
                                {
                                    let fresh = services
                                        .store
                                        .characters(&row.account_id)
                                        .map_err(db)?
                                        .into_iter()
                                        .find(|r| r.id == row.id)
                                        .ok_or_else(|| db(StoreError::InvalidRecord))?;
                                    let retry = services
                                        .store
                                        .prepare_tutorial_flags(
                                            &fresh,
                                            &packet.body,
                                            (now / 1000) as i64,
                                            &context,
                                        )
                                        .map_err(db)?;
                                    for packet in retry.packets {
                                        writer.write_packet(
                                            MessageKey {
                                                class: packet.class,
                                                opcode: packet.opcode,
                                            },
                                            &packet.body,
                                            packet.compressed,
                                        )?;
                                    }
                                } else {
                                    let potion = context.phase == "Dungeon"
                                        && packet.body.as_slice() == [0, 38, 0, 0, 0, 1]
                                        && crate::tutorial_flags::TUTORIAL_DUNGEONS
                                            .contains(&context.dungeon)
                                        && (context.dungeon != 7115 || context.room == 2);
                                    send(
                                        &mut writer,
                                        1,
                                        143,
                                        if potion { &[0, 20, 0] } else { &[1, 0] },
                                    )?;
                                }
                                continue;
                            }
                            Err(StoreError::Unavailable) if packet.body[0] == 0 => {
                                let potion = context.phase == "Dungeon"
                                    && packet.body.as_slice() == [0, 38, 0, 0, 0, 1]
                                    && crate::tutorial_flags::TUTORIAL_DUNGEONS
                                        .contains(&context.dungeon)
                                    && (context.dungeon != 7115 || context.room == 2);
                                send(
                                    &mut writer,
                                    1,
                                    143,
                                    if potion { &[0, 20, 0] } else { &[1, 0] },
                                )?;
                                continue;
                            }
                            Err(error) => return Err(db(error)),
                        };
                        session.selected = Some(prepared.character);
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                        for packet in prepared.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                    } else {
                        send(&mut writer, 1, 143, &[1, 0])?;
                    }
                }
                393 => {
                    if let Some(row) = session.selected.as_ref()
                        && session.account.as_deref() == Some(row.account_id.as_str())
                        && let Some(prepared) = crate::unseal::execute(
                            &services.store,
                            row,
                            &packet.body,
                            (now / 1000) as i64,
                            session
                                .roster_authority
                                .get(&row.id)
                                .and_then(|view| view.fixed_revision),
                        )
                        .map_err(db)?
                    {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                        crate::unseal::publish(&prepared, |packet| {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                        })?;
                    }
                }
                1015..=1018 => {
                    let current = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    let context = crate::collect_box::Context {
                        current,
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|r| session.roster_authority.get(&r.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::collect_box::execute(
                        &services.store,
                        session.selected.as_ref(),
                        packet.key.opcode,
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(prepared) = &outcome.prepared {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                    }
                    crate::collect_box::publish(
                        outcome,
                        packet.key.opcode,
                        (now / 1000) as i64,
                        |class, opcode, body| {
                            send(&mut writer, class, opcode, body)
                                .map_err(|_| StoreError::Unavailable)
                        },
                    )
                    .map_err(db)?;
                }
                507 if crate::avatar_clone_one::is_request(&packet.body) => {
                    let current = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && services.activity_file.is_none();
                    let outcome = crate::avatar_clone_one::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        current,
                        (now / 1000) as i64,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.replies {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                507 if crate::instant_emotes::is_voucher_request(&packet.body) => {
                    if let Some(row) = session
                        .selected
                        .as_ref()
                        .filter(|row| session.account.as_deref() == Some(row.account_id.as_str()))
                        && let Some(outcome) = crate::instant_emotes::execute(
                            &services.store,
                            row,
                            &packet.body,
                            &session.room_runtime.phase,
                            (now / 1000) as i64,
                            session
                                .roster_authority
                                .get(&row.id)
                                .and_then(|v| v.fixed_revision),
                        )
                        .map_err(db)?
                    {
                        if let Some(saved) = outcome.prepared.as_ref() {
                            session.selected = Some(saved.character.clone());
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        send(&mut writer, 1, 507, &outcome.ack())?;
                        if outcome.prepared.is_some() {
                            send(&mut writer, 0, 14, &outcome.inventory_packet().map_err(db)?)?;
                        }
                        let voucher = crate::skins::vouchers::find(outcome.item);
                        let kind = voucher.map_or(3, |r| r.1);
                        for view in crate::skins::skin_packets_for(
                            &outcome.row,
                            crate::arad_catalog::AradCatalog::pinned().map_err(db)?,
                            outcome.emotes.as_ref(),
                            kind..=kind,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                        {
                            send(&mut writer, 0, view.opcode, &view.body)?;
                        }
                        if outcome.prepared.is_some() {
                            let ids = voucher.map(|v| v.4.clone()).unwrap_or_else(|| {
                                crate::instant_emotes::face(outcome.item)
                                    .into_iter()
                                    .collect()
                            });
                            let mut recent = vec![ids.len() as u8];
                            for face in ids {
                                recent.push(kind);
                                recent.extend(face.to_le_bytes());
                                if kind != 3 {
                                    continue;
                                }
                                if !session.recent_emotes.contains(&face) {
                                    session.recent_emotes.push(face);
                                }
                                if session.recent_emotes.len() > 255 {
                                    session.recent_emotes.remove(0);
                                }
                            }
                            if kind == 3 {
                                recent = vec![session.recent_emotes.len() as u8];
                                for id in &session.recent_emotes {
                                    recent.push(3);
                                    recent.extend(id.to_le_bytes());
                                }
                            }
                            send(&mut writer, 0, 1547, &recent)?;
                        }
                        let text = format!("{}。", outcome.reason);
                        for short in [false, true] {
                            send(
                                &mut writer,
                                0,
                                488,
                                &crate::town_entry::activity_body(&text, short).map_err(db)?,
                            )?;
                        }
                    }
                }
                507 if crate::starter86::enabled()
                    && golden_capsule_delivery::starter_action(&packet.body) =>
                {
                    golden_capsule_delivery::apply_action(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                    )?;
                }
                // Unhandled item actions must release the native inventory UI.
                // Known packages, selections and actions run before this fallback.
                160 | 507 if crate::campaign86::k_profile() => {
                    let reason = if packet.key.opcode == 160 { 4 } else { 19 };
                    send(&mut writer, 1, packet.key.opcode, &[0, reason, 0])?;
                }
                1565 => {
                    if current_town_owner(&session, services)?
                        && let Some(row) = session.selected.as_ref()
                    {
                        let (ok, prepared, view) = crate::instant_emotes::select(
                            &services.store,
                            row,
                            crate::skins::ordinary_town(
                                &session.room_runtime.phase,
                                session.room_runtime.active_dungeon_route.is_some(),
                            ),
                            &packet.body,
                            (now / 1000) as i64,
                            session
                                .roster_authority
                                .get(&row.id)
                                .and_then(|v| v.fixed_revision),
                        )
                        .map_err(db)?;
                        if let Some(saved) = prepared {
                            session.selected = Some(saved.character.clone());
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        let ack = if ok {
                            let mut b = vec![1];
                            b.extend(&packet.body);
                            b
                        } else {
                            vec![0, 20, 0]
                        };
                        send(&mut writer, 1, 1565, &ack)?;
                        if let Some(view) = view {
                            send(&mut writer, 0, 1546, &view)?;
                        }
                        if ok && crate::skins::request_kind(&packet.body) == Some(4) {
                            let row = session
                                .selected
                                .as_ref()
                                .ok_or_else(|| db(StoreError::InvalidRecord))?;
                            let snapshot = services
                                .store
                                .account_snapshot(&row.account_id)
                                .map_err(db)?;
                            let mut scene = crate::skins::weapon_scene(
                                &snapshot,
                                row,
                                (now / 1000) as i64,
                                (session.scene_guild, session.scene_circle),
                            )
                            .map_err(db)?;
                            // This is the same current actor's mode-zero
                            // summary; a skin change does not discard an
                            // eligible, already-active visual beast action.
                            if let Some(binding) = session.endpoint.binding().map_err(db)? {
                                let (action, kind) = session
                                    .endpoint
                                    .beast_appearance(&binding, row, (now / 1000) as i64)
                                    .map_err(db)?;
                                scene[136] = action;
                                scene[137] = kind;
                            }
                            send(&mut writer, 0, 2, &scene)?;
                        }
                        if !ok {
                            for short in [false, true] {
                                send(
                                    &mut writer,
                                    0,
                                    488,
                                    &crate::town_entry::activity_body(
                                        "皮肤选择未保存，请回到城镇检查职业、栏位和可用外观。",
                                        short,
                                    )
                                    .map_err(db)?,
                                )?;
                            }
                        }
                    }
                }
                251 => {
                    let effect = crate::town_effect::execute(
                        &services.store,
                        crate::town_effect::Scope {
                            selected: session.selected.as_ref(),
                            expected: session.owner_snapshot.as_ref(),
                            owner: current_town_owner(&session, services)?,
                            alive: !session.room_runtime.player_dead,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            tick: services.clock.monotonic_millis()?,
                            timers: &session.purify_ready_at,
                        },
                        &packet.body,
                    )
                    .map_err(db)?;
                    if let Some(saved) = effect.saved {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                .map_err(db)?;
                        if let Some(row) = session
                            .roster
                            .iter_mut()
                            .find(|r| r.id == saved.character.id)
                        {
                            *row = saved.character;
                            session.roster_authority.insert(
                                row.id,
                                crate::selection_session::RequestedRoster::from_physical(
                                    &saved.snapshot,
                                    row,
                                )
                                .map_err(db)?,
                            );
                        }
                    }
                    if let Some((key, ready)) = effect.timer {
                        session.purify_ready_at.insert(key, ready);
                    }
                    for packet in effect.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                        if packet.class == 0 && packet.opcode == 219 {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            let mut presence = services
                                .town_presence
                                .lock()
                                .map_err(|_| io::Error::other("town-view lock"))?;
                            presence.retain_online(&online);
                            drop(online);
                            let failures = presence.town_effect(session.peer, &packet.body)?;
                            services
                                .peer_delivery_failures
                                .fetch_add(failures, Ordering::AcqRel);
                        }
                    }
                }
                1551 => {
                    if let Some(row) = session
                        .selected
                        .as_ref()
                        .filter(|r| session.account.as_deref() == Some(r.account_id.as_str()))
                        && let Some(body) = crate::instant_emotes::playback(
                            &services.store,
                            row,
                            &session.room_runtime.phase,
                            &packet.body,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    {
                        send(&mut writer, 0, 1523, &body)?;
                        if session.room_runtime.phase == "Town" {
                            let online = services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?;
                            let mut presence = services
                                .town_presence
                                .lock()
                                .map_err(|_| io::Error::other("town-view lock"))?;
                            presence.retain_online(&online);
                            drop(online);
                            let failed = presence.emote(session.peer, &body)?;
                            services
                                .peer_delivery_failures
                                .fetch_add(failed, Ordering::AcqRel);
                        }
                    }
                }
                806 if matches!(packet.body.first(), Some(1 | 2)) => {
                    let owner = current_town_owner(&session, services)?;
                    let result = if packet.body.first() == Some(&1) {
                        Some(
                            crate::npc_favor::appearance(
                                &services.store,
                                session.selected.as_ref(),
                                owner,
                                &session.room_runtime.phase,
                                (session.room_runtime.town, session.room_runtime.area),
                                &packet.body,
                                (now / 1000) as i64,
                            )
                            .map_err(db)?,
                        )
                    } else {
                        crate::npc_favor::gift(
                            &services.store,
                            session.selected.as_ref(),
                            owner,
                            &session.room_runtime.phase,
                            (session.room_runtime.town, session.room_runtime.area),
                            &packet.body,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?
                    };
                    let Some(result) = result else { continue };
                    if let Some(saved) = result.saved {
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                .map_err(db)?;
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for response in result.packets {
                        writer.write_packet(
                            MessageKey {
                                class: response.class,
                                opcode: response.opcode,
                            },
                            &response.body,
                            response.compressed,
                        )?;
                    }
                }
                op if crate::skin_slot_unlock::matches(op, &packet.body) => {
                    let owner = if let Some(row) = session.selected.as_ref() {
                        session.account.as_deref() == Some(row.account_id.as_str())
                            && services
                                .online
                                .lock()
                                .map_err(|_| io::Error::other("online session lock"))?
                                .get(&row.id)
                                == Some(&peer)
                    } else {
                        false
                    };
                    let events = crate::skin_slot_unlock::visible_coupon_events(
                        services.activity_file.as_deref(),
                    )
                    .map_err(db)?;
                    let phase = session.room_runtime.phase.clone();
                    let context = crate::skin_slot_unlock::Context {
                        current_owner: owner,
                        phase: &phase,
                        // This native host currently serves only ordinary game channels.
                        ordinary_channel: true,
                        now: (now / 1000) as i64,
                        visible_events: &events,
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = crate::skin_slot_unlock::execute(
                        &services.store,
                        session.selected.as_ref(),
                        op,
                        &packet.body,
                        &context,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    // Source adopts Selected before ACK, so a send failure
                    // cannot undo the durable unlock or coupon consumption.
                    if let Some(prepared) = outcome.prepared.as_ref() {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                    }
                    crate::skin_slot_unlock::publish_outcome(outcome, &context, |packet| {
                        if packet.class == 0
                            && packet.opcode == 2
                            && packet.body.first() == Some(&1)
                        {
                            session.rest_cache = crate::town_rest_session::profile(
                                session.selected.as_ref(),
                                context.phase,
                                session.rest_cache.as_ref(),
                                services
                                    .clock
                                    .monotonic_millis()
                                    .map_err(|_| StoreError::Unavailable)?,
                                true,
                            )?;
                        }
                        writer
                            .write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                            .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                151 => {
                    guild_application_delivery::invite(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                152 => {
                    guild_application_delivery::answer(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                153 => {
                    guild_application_delivery::membership_native(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                1761 => {
                    guild_application_delivery::hall_readonly(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                1762 => {
                    guild_application_delivery::first_contract(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                1774 => {
                    guild_application_delivery::circle(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                1297 => {
                    guild_application_delivery::first_envelope_send(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                1298 => {
                    guild_application_delivery::first_envelope_claim(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                1294 | 1296 | 1775 => {
                    guild_application_delivery::extension_readonly(
                        &mut writer,
                        &session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                126 | 740 | 741 => {
                    guild_application_delivery::grade(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                67 | 74 | 139 | 140 | 141 | 339 | 1447 | 1448 => {
                    guild_application_delivery::member_panel(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                154 | 155 | 224 | 303 => {
                    guild_application_delivery::management_native(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                347 | 348 | 349 | 350 | 351 | 352 | 365 | 737 => {
                    guild_application_delivery::dispatch(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                156 | 158 | 733 | 735 | 68 => {
                    guild_creation_delivery::native(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                17 if current_town_owner(&session, services)?
                    && crate::guild::create::chat(&packet.body)
                        .map_err(db)?
                        .is_some() =>
                {
                    let command = crate::guild::create::chat(&packet.body)
                        .map_err(db)?
                        .expect("checked guild creation command");
                    guild_creation_delivery::chat(
                        &mut writer,
                        &mut session,
                        services,
                        command,
                        now,
                    )?;
                }
                17 if current_town_owner(&session, services)?
                    && crate::guild::application::membership_chat(&packet.body)
                        .map_err(db)?
                        .is_some() =>
                {
                    let command = crate::guild::application::membership_chat(&packet.body)
                        .map_err(db)?
                        .expect("checked guild membership command");
                    guild_application_delivery::membership_chat(
                        &mut writer,
                        &mut session,
                        services,
                        command,
                        now,
                    )?;
                }
                17 if current_town_owner(&session, services)?
                    && crate::guild::application::management_chat(&packet.body)
                        .map_err(db)?
                        .is_some() =>
                {
                    let command = crate::guild::application::management_chat(&packet.body)
                        .map_err(db)?
                        .expect("checked guild management command");
                    guild_application_delivery::management_chat(
                        &mut writer,
                        &mut session,
                        services,
                        command,
                        now,
                    )?;
                }
                17 if session.room_runtime.phase == "Town"
                    && current_town_owner(&session, services)?
                    && crate::guild::application::first_contract_donation_chat(&packet.body)
                        .map_err(db)?
                        .is_some() =>
                {
                    let amount =
                        crate::guild::application::first_contract_donation_chat(&packet.body)
                            .map_err(db)?
                            .expect("checked ordinary guild donation command");
                    guild_application_delivery::first_contract_donation(
                        &mut writer,
                        &mut session,
                        services,
                        amount,
                        now,
                    )?;
                }
                17 if crate::guild::application::account_join_chat(&packet.body)
                    .map_err(db)?
                    .is_some() =>
                {
                    let name = crate::guild::application::account_join_chat(&packet.body)
                        .map_err(db)?
                        .expect("checked same-account guild join command");
                    guild_application_delivery::account_join_chat(
                        &mut writer,
                        &mut session,
                        services,
                        &name,
                        now,
                    )?;
                }
                17 if crate::guild::application::readonly_chat(&packet.body)
                    .map_err(db)?
                    .is_some() =>
                {
                    let command = crate::guild::application::readonly_chat(&packet.body)
                        .map_err(db)?
                        .expect("checked guild read-only command");
                    guild_application_delivery::readonly_chat(
                        &mut writer,
                        &mut session,
                        services,
                        command,
                        now,
                    )?;
                }
                17 | 416 if packet.body.first() == Some(&crate::ordinary_horn::KIND) => {
                    ordinary_horn_delivery::speech(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                17 if crate::private_chat::is_named(&packet.body) => {
                    private_chat_delivery::run(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                17 if crate::private_chat::is_public(&packet.body) => {
                    private_chat_delivery::public(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )?;
                }
                290 | 291 => {
                    role_friend_delivery::change(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )?;
                }
                118 | 119 | 1530 if current_town_owner(&session, services)? => {
                    let owner = session.selected.as_ref().expect("current owner");
                    let outcome = crate::social_state::execute_block_edit(
                        &services.store,
                        owner,
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for packet in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                120 if session.account.is_some() => {
                    if let Some(row) = session.selected.as_ref() {
                        let context = crate::tutorial_bootstrap::TutorialBootstrapContext {
                            phase: &session.room_runtime.phase,
                            current_owner: true,
                            now: (now / 1000) as i64,
                            location: crate::tutorial_bootstrap::TutorialLocation {
                                town: 38,
                                area: 1,
                                x: 450,
                                y: 234,
                                direction: 5,
                            },
                            region: 99,
                            channel: 14,
                            legacy_room: true,
                        };
                        let (prepared, runtime) = services
                            .store
                            .prepare_social_blocks(
                                row,
                                &context,
                                (session.scene_guild, session.scene_circle),
                            )
                            .map_err(db)?;
                        session.selected = Some(prepared.character);
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                        if let Some(runtime) = runtime {
                            session
                                .room_runtime
                                .apply_bootstrap(
                                    &runtime,
                                    session.selected.as_ref().expect("selected tutorial row"),
                                    crate::room_session::entered_at_ticks(now).map_err(db)?,
                                )
                                .map_err(db)?;
                        }
                        for packet in prepared.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                    } else if let Some(owner) = session.account.as_deref().filter(|v| !v.is_empty())
                    {
                        let snapshot = services.store.account_snapshot(owner).map_err(db)?;
                        send(
                            &mut writer,
                            1,
                            120,
                            &crate::social_state::block_list_body(&snapshot.globals, owner)
                                .map_err(db)?,
                        )?;
                    }
                }
                63 => {
                    send(&mut writer, 1, 63, &[1])?;
                    send_points_wallet(&mut writer, session.selected.as_ref())?;
                    complete_entry_quest_sync(&mut writer, &mut session, services, now)?;
                }
                1715 if packet.body.len() >= 16 => {
                    let heartbeat_ack = [1, packet.body[13], packet.body[14], packet.body[15], 0];
                    send(&mut writer, 1, 1715, &heartbeat_ack)?;
                    complete_entry_quest_sync(&mut writer, &mut session, services, now)?;
                    if packet.key.class == 1 && packet.body == [0; 16] {
                        growth_welcome_delivery::observe_confirmation_ready(&mut session, services);
                    }
                    let activity_current = current_town_owner(&session, services)?
                        && matches!(
                            session.room_runtime.phase.as_str(),
                            "Town" | "Dungeon" | "DungeonSelect"
                        );
                    if activity_current {
                        panda_delivery::publish_or_action(
                            &mut writer,
                            &mut session,
                            services,
                            now,
                            None,
                        )?;
                    }
                    let pixel_handled = if activity_current {
                        let mut pixel = std::mem::take(&mut session.pixel_entry);
                        let result = pixel_entry_delivery::publish_ready(
                            &mut writer,
                            &mut session,
                            services,
                            &mut pixel,
                            packet.key.class == 1 && packet.body == [0; 16],
                        );
                        session.pixel_entry = pixel;
                        result?
                    } else {
                        false
                    };
                    let forest_handled =
                        if activity_current && !panda_delivery::shown(&session) && !pixel_handled {
                            let mut forest = std::mem::take(&mut session.forest_first_display);
                            let result = forest_first_display_delivery::publish_ready(
                                &mut writer,
                                &mut session,
                                services,
                                &mut forest,
                            );
                            session.forest_first_display = forest;
                            result?
                        } else {
                            false
                        };
                    let fruit_handled = if packet.key.class == 1
                        && packet.body == [0u8; 16]
                        && activity_current
                        && !panda_delivery::shown(&session)
                        && !pixel_handled
                        && !forest_handled
                        && session.fruit_welfare.tracking()
                    {
                        let mut fruit = std::mem::take(&mut session.fruit_welfare);
                        let result = fruit_welfare_first_delivery::publish_actual_pulse(
                            &mut writer,
                            &mut session,
                            services,
                            &mut fruit,
                            &packet.body,
                            &heartbeat_ack,
                        );
                        session.fruit_welfare = fruit;
                        result?
                    } else {
                        false
                    };
                    let portal_handled = if activity_current
                        && !panda_delivery::shown(&session)
                        && !pixel_handled
                        && !forest_handled
                        && !fruit_handled
                    {
                        let mut portal = std::mem::take(&mut session.world_tree_portal);
                        let result = world_tree_portal_delivery::publish_ready(
                            &mut writer,
                            &mut session,
                            services,
                            &mut portal,
                        );
                        session.world_tree_portal = portal;
                        result?
                    } else {
                        false
                    };
                    let battlepass_handled = if activity_current
                        && !panda_delivery::shown(&session)
                        && !pixel_handled
                        && !forest_handled
                        && !fruit_handled
                        && !portal_handled
                    {
                        let mut page = std::mem::take(&mut session.battlepass_first_page);
                        let result = battlepass_first_page_delivery::already_published_ready(
                            &session,
                            services,
                            &mut page,
                            packet.key.class == 1 && packet.body == [0; 16],
                        );
                        session.battlepass_first_page = page;
                        result
                    } else {
                        false
                    };
                    if activity_current
                        && !panda_delivery::shown(&session)
                        && !pixel_handled
                        && !forest_handled
                        && !fruit_handled
                        && !portal_handled
                        && !battlepass_handled
                    {
                        live_activity_delivery::publish_changed(
                            &mut writer,
                            &mut session,
                            services,
                        )?;
                    }
                    let weekly_added = activity_current
                        && session.room_runtime.phase == "Town"
                        && session.live_activity.weekly_pending()
                        && services.journey_schedule.current().weekly_enabled;
                    weekly_publish(&mut writer, &mut session, services, weekly_added)?;
                    if weekly_added {
                        session.live_activity.weekly_published();
                    }
                    journey_rollover(&mut writer, &mut session, services, now)?;
                    live_activity_delivery::publish_golden_dust(
                        &mut writer,
                        &mut session,
                        services,
                        now,
                    )?;
                    live_activity_delivery::publish_assault_gift(
                        &mut writer,
                        &mut session,
                        services,
                        now,
                    )?;
                    live_activity_delivery::publish_jar_shop_default(
                        &mut writer,
                        &mut session,
                        services,
                        now,
                    )?;
                    let mut wood = std::mem::take(&mut session.jar_free_wood);
                    let result = jar_free_wood_delivery::publish_used_panel(
                        &mut writer,
                        &session,
                        services,
                        &mut wood,
                    );
                    session.jar_free_wood = wood;
                    result?;
                    live_activity_delivery::publish_jar_progress_default(
                        &mut writer,
                        &mut session,
                        services,
                        now,
                    )?;
                    live_activity_delivery::publish_weekly_mission_ready(
                        &mut writer,
                        &mut session,
                        services,
                        now,
                    )?;
                    let mut tree = std::mem::take(&mut session.world_tree);
                    let result = world_tree_delivery::publish_ready(
                        &mut writer,
                        &session,
                        services,
                        &mut tree,
                    );
                    if result.is_ok() {
                        world_tree_delivery::observe_closed_refusal_ready(
                            &session,
                            services,
                            &mut tree,
                            packet.key.class == 1,
                            &packet.body,
                            &heartbeat_ack,
                        );
                    }
                    session.world_tree = tree;
                    result?;
                    // A085 current closed-ready default panel only. No generic
                    // N108 replacement and no positive Jewel action or mutation.
                    let mut jewel = std::mem::take(&mut session.jewel_refusal);
                    let result = jewel_refusal_delivery::publish_ready(
                        &mut writer,
                        &session,
                        services,
                        &mut jewel,
                    );
                    session.jewel_refusal = jewel;
                    result?;
                    // Actual ready observation only; no packet or generic N108 change.
                    let mut miang = std::mem::take(&mut session.miang_refusal);
                    miang_refusal_delivery::observe_ready(&session, services, &mut miang);
                    session.miang_refusal = miang;
                    let mut epic = std::mem::take(&mut session.epic_choice_refusal);
                    epic_choice_refusal_delivery::observe_ready(&session, services, &mut epic);
                    session.epic_choice_refusal = epic;
                    // Observe only real closed C4/C1715 readiness; no active pulse output.
                    let mut knight = std::mem::take(&mut session.knight_history);
                    knight_history_delivery::observe_ready(&session, services, &mut knight);
                    session.knight_history = knight;
                    // A115 current closed-ready default panel only, no generic visibility or mutation.
                    let mut song = std::mem::take(&mut session.elf_song_default);
                    let result = elf_song_default_delivery::publish_ready(
                        &mut writer,
                        &session,
                        services,
                        &mut song,
                    );
                    session.elf_song_default = song;
                    result?;
                    let mut honey = std::mem::take(&mut session.honey_first);
                    let result = honey_first_delivery::observe_ready(
                        &session,
                        services,
                        &mut honey,
                        packet.key.class == 1
                            && packet.body == [0u8; 16]
                            && heartbeat_ack == [1u8, 0, 0, 0, 0],
                    );
                    session.honey_first = honey;
                    result?;
                    if packet.key.class == 1
                        && packet.body == [0u8; 16]
                        && heartbeat_ack == [1u8, 0, 0, 0, 0]
                    {
                        let mut fruit = std::mem::take(&mut session.fruit_welfare);
                        fruit_welfare_first_delivery::observe_closed_ready(
                            &session, services, &mut fruit,
                        );
                        session.fruit_welfare = fruit;
                    }
                    let mut flower = std::mem::take(&mut session.flower_default);
                    let result = flower_default_delivery::publish_ready(
                        &mut writer,
                        &session,
                        services,
                        &mut flower,
                    );
                    session.flower_default = flower;
                    result?;
                    // A103/A142 same-day observed reopen only after actual verified first C4.
                    let mut fleet = std::mem::take(&mut session.airship_first_fleet);
                    let result = airship_first_fleet_delivery::publish_ready(
                        &mut writer,
                        &session,
                        services,
                        &mut fleet,
                        packet.key.class == 1 && packet.body == [0; 16],
                        packet.key.class == 1
                            && packet.body == [0; 16]
                            && heartbeat_ack == [1u8, 0, 0, 0, 0],
                    );
                    session.airship_first_fleet = fleet;
                    result?;
                }
                7 if session.account.is_some() => {
                    let growth_retained_return =
                        growth_roster_designation_delivery::capture_retained_return(
                            &session,
                            services,
                            packet.key.class == 1 && packet.body.is_empty(),
                        );
                    session.assault_attachment.clear();
                    remember_public_town(&mut session, services, now)?;
                    journey_time(&mut session, services, now, true, true)?;
                    retire_first_floor_owner(&mut session, services, now)?;
                    session.battle_pass_view = None;
                    session.growth_ticket_post = None;
                    let old_ids = registered_rest_ids(&session, services)?;
                    let previous_selected = session.selected.as_ref().map(|row| row.id);
                    session.rename_replay = None;
                    session.purify_ready_at.clear();
                    session.ordinary_recovery_ready.clear();
                    session.live_activity.clear_golden_dust();
                    session.live_activity.clear_assault_gift();
                    session.live_activity.clear_jar_shop();
                    session.live_activity.clear_jar_progress();
                    session.weekly_mission_lifecycle.clear();
                    session.weekly_mission_selection = None;
                    session.world_tree.retire();
                    session.pixel_entry.retire();
                    session.miang_refusal.retire();
                    session.epic_choice_refusal.retire();
                    session.knight_history.retire();
                    session.elf_song_default.retire();
                    session.airship_first_fleet.retire();
                    session.world_tree_portal.retire();
                    session.forest_first_display.retire();
                    session.battlepass_first_page.retire();
                    session.jar_quote.retire();
                    session.jewel_refusal.retire();
                    session.honey_first.retire();
                    session.fruit_welfare.retire();
                    session.flower_default.retire();
                    session.jar_free_wood.retire();
                    panda_delivery::clear_selection(&mut session);
                    session.returned9503 = None;
                    session.selected = None;
                    writer.set_growth_points(0);
                    session.selected_resume_view = None;
                    session
                        .room_runtime
                        .apply_ordinary_deselection(previous_selected)
                        .map_err(db)?;
                    leave_rest_ids(&mut session, services, &old_ids)?;
                    services
                        .online
                        .lock()
                        .map_err(|_| io::Error::other("online session lock"))?
                        .retain(|_, owner| *owner != peer);
                    session.purify_ready_at.clear();
                    session.returned9503 = None;
                    session.selected = None;
                    guild_application_delivery::clear_invites(services, &session)?;
                    session.endpoint.bind(None).map_err(db)?;
                    session.endpoint.set_adventure(None).map_err(db)?;
                    session.journey_shown = None;
                    session.arad_refresh_at = 0;
                    session.arad_region = 0;
                    session.completion_projection_character = None;
                    session.entry_quest_pending = false;
                    send(&mut writer, 1, 7, &[1, 0, 0, 0, 0])?;
                    publish_roster(&mut writer, &mut session, services, now)?;
                    session.growth_welcome_return_pending = growth_retained_return;
                }
                1724 => {
                    select_roster_image(&mut writer, &session, services, &packet.body, now)?;
                }
                197 | 198 | 368 | 439 | 1932 => {
                    save_native_settings(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                    )?;
                }
                295 => {
                    let mut success = false;
                    if session.selected.is_none()
                        && matches!(
                            session.room_runtime.phase.as_str(),
                            "Connected" | "Roster" | "CharacterList"
                        )
                        && let Some(owner) = session.account.clone()
                        && let Some(request) =
                            crate::character_order::OrderRequest::read(&packet.body)
                    {
                        if let Some(replay) = &session.order_replay
                            && replay.sequence == packet.sequence
                            && replay.account == owner
                            && replay.request == request
                        {
                            success = replay.success;
                        } else {
                            let mut cache = true;
                            match services.store.change_character_order(
                                &owner,
                                &session.roster,
                                &session.roster_authority,
                                &request,
                            ) {
                                Ok(Some(snapshot)) => {
                                    session.adopt_roster_snapshot(&snapshot);
                                    session.owner_snapshot = Some(snapshot);
                                    success = true;
                                }
                                Ok(None) => {}
                                Err(
                                    StoreError::Unavailable
                                    | StoreError::RevisionConflict
                                    | StoreError::InvalidRecord,
                                ) => cache = false,
                                Err(error) => return Err(db(error)),
                            }
                            if cache {
                                session.order_replay = Some(crate::character_order::Replay {
                                    sequence: packet.sequence,
                                    account: owner,
                                    request,
                                    success,
                                });
                            }
                        }
                    }
                    send(
                        &mut writer,
                        1,
                        295,
                        if success {
                            &[1, 0, 0, 0, 0, 0, 0, 0]
                        } else {
                            &[0, 19, 0, 0, 0, 0, 0, 0]
                        },
                    )?;
                }
                501 => {
                    let now_seconds = (now / 1000) as i64;
                    let result = crate::character_rename::activate_ticket(
                        &services.store,
                        crate::character_rename::ActivationScope {
                            selected: session.selected.as_ref(),
                            account: session.account.as_deref(),
                            current_owner: current_town_owner(&session, services)?,
                            phase: &session.room_runtime.phase,
                            expected: session.owner_snapshot.as_ref(),
                            now: now_seconds,
                        },
                        &packet.body,
                    )
                    .map_err(db)?;
                    if let Some(saved) = result {
                        session.selected = Some(saved.prepared.character.clone());
                        session.owner_snapshot = Some(saved.prepared.snapshot.clone());
                        session.room_runtime.accepted_quests = crate::quests::accepted_ids(
                            &saved.prepared.character.state().map_err(db)?,
                        )
                        .map_err(db)?;
                        if let Some(row) = session
                            .roster
                            .iter_mut()
                            .find(|row| row.id == saved.prepared.character.id)
                        {
                            *row = saved.prepared.character.clone();
                            session.roster_authority.insert(
                                row.id,
                                crate::selection_session::RequestedRoster::from_physical(
                                    &saved.prepared.snapshot,
                                    row,
                                )
                                .map_err(db)?,
                            );
                        }
                        for body in saved.item_diffs(now_seconds).map_err(db)? {
                            send(&mut writer, 0, 14, &body)?;
                        }
                        send(&mut writer, 1, 501, &[1])?;
                    } else {
                        send(&mut writer, 1, 501, &[0, 20, 0])?;
                    }
                }
                135 => {
                    let mut success = false;
                    if session.selected.is_none()
                        && session.options_sent
                        && matches!(
                            session.room_runtime.phase.as_str(),
                            "Connected" | "CharacterList"
                        )
                        && let Some(owner) = session.account.clone()
                        && let Some(request) =
                            crate::character_rename::RenameRequest::read(&packet.body)
                        && let Some(row) = session.roster.get(usize::from(request.index))
                    {
                        let inactive = !services
                            .online
                            .lock()
                            .map_err(|_| io::Error::other("online session lock"))?
                            .contains_key(&row.id);
                        if inactive {
                            if session.rename_replay.as_ref().is_some_and(|previous| {
                                previous.owner == owner
                                    && previous.request == request
                                    && row.name == request.new.decoded()
                            }) {
                                success = true;
                            } else {
                                match services.store.rename_character(
                                    &owner,
                                    &session.roster,
                                    &request,
                                    (now / 1000) as i64,
                                ) {
                                    Ok(Some(snapshot)) => {
                                        session.adopt_roster_snapshot(&snapshot);
                                        session.owner_snapshot = Some(snapshot);
                                        session.rename_replay =
                                            Some(crate::character_rename::Replay {
                                                owner,
                                                request,
                                            });
                                        success = true;
                                    }
                                    Ok(None)
                                    | Err(
                                        StoreError::Unavailable
                                        | StoreError::RevisionConflict
                                        | StoreError::InvalidRecord,
                                    ) => {}
                                    Err(error) => return Err(db(error)),
                                }
                            }
                        }
                    }
                    send(
                        &mut writer,
                        1,
                        135,
                        if success { &[1] } else { &[0, 19, 0] },
                    )?;
                }
                191 => {
                    let runtime = &session.room_runtime;
                    // C42 retains the last ordinary dungeon/map in Town.
                    // Only the same verified base route may accompany that return.
                    let ordinary_base = runtime.active_dungeon_route.is_none()
                        && crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
                        && crate::ordinary_catalog::base_map(runtime.dungeon_id, runtime.map_id)
                            .map_err(db)?;
                    let ordinary_phase = runtime.phase == "Town"
                        && (runtime.dungeon_id == 0 || ordinary_base)
                        || matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
                            && ordinary_base;
                    if ordinary_phase
                        && packet.body.len() >= 2
                        && current_town_owner(&session, services)?
                        && let Some(row) = session.selected.as_ref()
                    {
                        let id = row.id.to_le_bytes();
                        send(
                            &mut writer,
                            0,
                            170,
                            &[id[0], id[1], packet.body[0], packet.body[1]],
                        )?;
                        if packet.body[0] == 1 {
                            send(&mut writer, 0, 3, &[1, id[0], id[1], 1])?;
                        }
                    }
                }
                1430 | 1436 => {
                    adventure_name_request(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        (now / 1000) as i64,
                    )?;
                }
                684 => {
                    let name = packet
                        .body
                        .get(..4)
                        .and_then(|v| <[u8; 4]>::try_from(v).ok())
                        .and_then(|v| {
                            packet
                                .body
                                .get(4..4usize.checked_add(u32::from_le_bytes(v) as usize)?)
                        })
                        .and_then(|raw| NativeEncodedRoleName::new(profile().ok()?, raw).ok());
                    let allowed = if session.account.is_some() {
                        if let Some(name) = name {
                            // Availability is advisory and read-only. A read
                            // failure must never report a name as free or expose
                            // any persisted role, even to an authenticated user.
                            services
                                .store
                                .character_name_available(&name, (now / 1000) as i64)
                                .unwrap_or(false)
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    send(&mut writer, 1, 684, if allowed { &[1] } else { &[0, 1, 0] })?;
                }
                30 => {
                    let owner = current_town_owner(&session, services)?;
                    let outcome = crate::revival_refill::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        &crate::revival_refill::Context {
                            current_owner: owner,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            retained_snapshot: session.owner_snapshot.as_ref(),
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        },
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.adopt_roster_snapshot(&saved.snapshot);
                        session.owner_snapshot = Some(saved.snapshot);
                    }
                    for reply in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: reply.class,
                                opcode: reply.opcode,
                            },
                            &reply.body,
                            reply.compressed,
                        )?;
                    }
                }
                1956 => {
                    classic_jar_delivery::apply(
                        &mut writer,
                        &mut session,
                        services,
                        &stream,
                        &packet.body,
                    )?;
                }
                44 => {
                    if ordinary_horn_delivery::wrong_use(
                        &mut writer,
                        &session,
                        services,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    if golden_capsule_delivery::apply(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                    )? {
                        continue;
                    }
                    if jar_contract_delivery::apply(
                        &mut writer,
                        &mut session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                        now,
                    )? {
                        continue;
                    }
                    if let Some(packets) = crate::monthly_capsule_feedback::rejected(
                        command_selected_view(&session).map_err(db)?.as_ref(),
                        &packet.body,
                        &crate::monthly_capsule_feedback::Context {
                            current_owner: current_town_owner(&session, services)?,
                            phase: &session.room_runtime.phase,
                            town: session.room_runtime.town,
                            area: session.room_runtime.area,
                            now: (now / 1000) as i64,
                        },
                    )
                    .map_err(db)?
                    {
                        for packet in packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::avatar_expansion_coupon::recognize(
                        command_selected_view(&session).map_err(db)?.as_ref(),
                        &packet.body,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        let logical = command_selected_view(&session).map_err(db)?;
                        let outcome = crate::avatar_expansion_coupon::execute(
                            &services.store,
                            logical.as_ref(),
                            session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id)),
                            current_town_owner(&session, services)?,
                            &session.room_runtime.phase,
                            &request,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            crate::gold_contract_purchase::adopt_current_cache(
                                &saved.snapshot,
                                &saved.character,
                                &mut session.roster,
                                &mut session.roster_authority,
                            )
                            .map_err(db)?;
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot);
                        }
                        for packet in outcome.packets {
                            writer.write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )?;
                        }
                        if let Some(error) = outcome.publication_failure {
                            return Err(db(error));
                        }
                        continue;
                    }
                    if let Some(request) =
                        ordinary_quality_window::recognize(session.selected.as_ref(), &packet.body)
                            .or_else(|| {
                                ordinary_quality_window::recognize_extractor(
                                    session.selected.as_ref(),
                                    &packet.body,
                                )
                            })
                    {
                        let context = ordinary_quality_window::Context {
                            current: story3147_current_town_owner(&session, services)?,
                            ordinary: session.room_runtime.phase == "Town"
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.pending_story_walk.is_none()
                                && session.room_runtime.siroco_chain_quest == 0
                                && !session.room_runtime.player_dead,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        };
                        let replies = ordinary_quality_window::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            &packet.body,
                            context,
                        )
                        .map_err(db)?;
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_kept_potion::parse(&packet.body) {
                        let context = crate::ordinary_kept_potion::Context {
                            current: story3147_current_town_owner(&session, services)?,
                            legal: crate::ordinary_kept_potion::legal_room(
                                &session.room_runtime,
                                session.entry_quest_pending,
                            ),
                            now_ms: now,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id))
                                .and_then(|v| v.fixed_revision),
                        };
                        let outcome = crate::ordinary_kept_potion::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for packet in outcome.packets {
                            send(&mut writer, packet.class, packet.opcode, &packet.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_session_potion::parse(&packet.body) {
                        let context = crate::ordinary_session_potion::Context {
                            current: story3147_current_town_owner(&session, services)?,
                            legal: crate::ordinary_kept_potion::legal_room(
                                &session.room_runtime,
                                session.entry_quest_pending,
                            ),
                            now_ms: now,
                            tick: services.clock.monotonic_millis()?,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id))
                                .and_then(|v| v.fixed_revision),
                        };
                        let outcome = crate::ordinary_session_potion::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                            &mut session.ordinary_recovery_ready,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for packet in outcome.packets {
                            send(&mut writer, packet.class, packet.opcode, &packet.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_fatigue_416::parse(&packet.body) {
                        let context = crate::ordinary_fatigue_416::Context {
                            current: story3147_current_town_owner(&session, services)?,
                            legal: session.room_runtime.phase == "Town"
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.pending_story_walk.is_none()
                                && session.room_runtime.siroco_chain_quest == 0
                                && !session.room_runtime.player_dead,
                            // The already-read trustworthy host clock is used
                            // once for the original day and cooldown receipt.
                            now_ms: now,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id))
                                .and_then(|v| v.fixed_revision),
                        };
                        let outcome = crate::ordinary_fatigue_416::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_cargo_tool::parse(&packet.body) {
                        // Reuse the established current endpoint/Arc ownership
                        // check before this ordinary owner-bound source save.
                        let context = crate::ordinary_cargo_tool::Context {
                            current: story3147_current_town_owner(&session, services)?,
                            legal: session.room_runtime.phase == "Town"
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.pending_story_walk.is_none()
                                && session.room_runtime.siroco_chain_quest == 0
                                && !session.room_runtime.player_dead,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id))
                                .and_then(|v| v.fixed_revision),
                        };
                        let outcome = crate::ordinary_cargo_tool::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_recovery::parse_perfume(&packet.body) {
                        let runtime = &session.room_runtime;
                        let binding = session.endpoint.binding().map_err(db)?;
                        let mut dungeon = binding.is_some()
                            && runtime.phase == "Dungeon"
                            && crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
                            && crate::ordinary_catalog::base_map(
                                runtime.dungeon_id,
                                runtime.map_id,
                            )
                            .map_err(db)?
                            && runtime.material_run_paid
                            && runtime.active_dungeon_route.is_none()
                            && runtime.pending_story_walk.is_none()
                            && runtime.siroco_chain_quest == 0;
                        if dungeon
                            && let Some(binding) = binding.as_ref()
                            && services
                                .town_presence
                                .lock()
                                .map_err(|_| io::Error::other("town-view lock"))?
                                .has_multiple_current(binding)
                        {
                            dungeon = false;
                        }
                        let context = crate::ordinary_recovery::PerfumeContext {
                            current: current_town_owner(&session, services)?,
                            dungeon_role: binding.as_ref().map(|b| {
                                dof100_domain::native_alice_perfume_rule::PerfumeRole {
                                    account: b.account.as_str(),
                                    character: b.character,
                                }
                            }),
                            ordinary_dungeon: dungeon,
                            alive: !runtime.player_dead,
                            settlement_started: runtime.settlement_started
                                || runtime.settlement_published,
                            now: (now / 1000) as i64,
                            tick: services.clock.monotonic_millis()?,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id))
                                .and_then(|v| v.fixed_revision),
                        };
                        let outcome = crate::ordinary_recovery::execute_perfume(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                            &mut session.ordinary_recovery_ready,
                        )
                        .map_err(db)?;
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::ordinary_recovery::parse(&packet.body) {
                        let context = crate::ordinary_recovery::Context {
                            current: current_town_owner(&session, services)?,
                            legal: session.room_runtime.phase == "Town"
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.pending_story_walk.is_none()
                                && !session.room_runtime.player_dead,
                            now: (now / 1000) as i64,
                            tick: services.clock.monotonic_millis()?,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|r| session.roster_authority.get(&r.id))
                                .and_then(|v| v.fixed_revision),
                        };
                        let outcome = crate::ordinary_recovery::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                            &mut session.ordinary_recovery_ready,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    let owner = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    if let Some(replies) = crate::revival_refill::wrong_action(
                        session.selected.as_ref(),
                        &packet.body,
                        owner,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            writer.write_packet(
                                MessageKey {
                                    class: reply.class,
                                    opcode: reply.opcode,
                                },
                                &reply.body,
                                reply.compressed,
                            )?;
                        }
                        continue;
                    }
                    if crate::campaign86::single_awakening()
                        && let Some(replies) = crate::forge_zero::open_tool(
                            session.selected.as_ref(),
                            &packet.body,
                            owner
                                && current_town_owner(&session, services)?
                                && crafting_in_town(&session),
                            (now / 1000) as i64,
                            services.activity_file.as_deref(),
                            services.journey_schedule.current().classic_enabled
                                && session.hope86.is_none(),
                        )
                        .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(replies) = crate::reinforce_fixed::open(
                        session.selected.as_ref(),
                        &packet.body,
                        owner,
                        &session.room_runtime.phase,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::pet_feed::parse(
                        session.selected.as_ref(),
                        &packet.body,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        let runtime = &session.room_runtime;
                        let mut dungeon = runtime.phase == "Dungeon"
                            && crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
                            && runtime.active_dungeon_route.is_none()
                            && runtime.siroco_chain_quest == 0
                            && !runtime.player_dead
                            && !runtime.settlement_started;
                        if dungeon
                            && let Some(binding) = session.endpoint.binding().map_err(db)?
                            && services
                                .town_presence
                                .lock()
                                .map_err(|_| io::Error::other("town-view lock"))?
                                .has_multiple_current(&binding)
                        {
                            dungeon = false;
                        }
                        let context = crate::pet_feed::Context {
                            current: owner,
                            legal_phase: runtime.phase == "Town" || dungeon,
                            now_ms: i64::try_from(now)
                                .map_err(|_| db(StoreError::InvalidRecord))?,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        };
                        let outcome = crate::pet_feed::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            &packet.body,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::pet_hatch::parse(&packet.body).map_err(db)? {
                        let context = crate::pet_hatch::Context {
                            current: owner,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        };
                        let outcome = crate::pet_hatch::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            &packet.body,
                            context,
                        )
                        .map_err(db)?;
                        if let Some(saved) = outcome.prepared {
                            session.selected = Some(saved.character);
                            session.owner_snapshot = Some(saved.snapshot.clone());
                            session.adopt_roster_snapshot(&saved.snapshot);
                        }
                        for reply in outcome.packets {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(request) = crate::expert_recipe::parse(&packet.body) {
                        let context = crate::expert_recipe::Context {
                            current: owner,
                            phase: &session.room_runtime.phase,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                        };
                        if let Some(outcome) = crate::expert_recipe::execute(
                            &services.store,
                            session.selected.as_ref(),
                            request,
                            context,
                        )
                        .map_err(db)?
                        {
                            if let Some(saved) = outcome.prepared {
                                session.selected = Some(saved.character);
                                session.owner_snapshot = Some(saved.snapshot.clone());
                                session.adopt_roster_snapshot(&saved.snapshot);
                            }
                            for reply in outcome.packets {
                                send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                            }
                            continue;
                        }
                    }
                    if let Some(replies) = crate::avatar_clone_one::open_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        owner
                            && session.room_runtime.phase == "Town"
                            && session.room_runtime.active_dungeon_route.is_none()
                            && services.activity_file.is_none(),
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(replies) = crate::avatar_c99::open_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        owner
                            && session.room_runtime.phase == "Town"
                            && session.room_runtime.active_dungeon_route.is_none()
                            && services.activity_file.is_none(),
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(replies) = crate::absolute_avatar_four::open_dream_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        owner
                            && session.room_runtime.phase == "Town"
                            && session.room_runtime.active_dungeon_route.is_none()
                            && services.activity_file.is_none(),
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(replies) = crate::absolute_avatar_four::open_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        owner
                            && session.room_runtime.phase == "Town"
                            && session.room_runtime.active_dungeon_route.is_none()
                            && services.activity_file.is_none(),
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(replies) = crate::avatar_option_change::open_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        owner
                            && session.room_runtime.phase == "Town"
                            && session.room_runtime.active_dungeon_route.is_none(),
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    if let Some(replies) = crate::avatar_dye::open_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        owner,
                        &session.room_runtime.phase,
                        (now / 1000) as i64,
                    )
                    .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                        continue;
                    }
                    let dialog_phase = session.room_runtime.phase.clone();
                    let rename = crate::pet_rename::Context {
                        current_owner: owner,
                        phase: &dialog_phase,
                        now_ms: now as i64,
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let bead = crate::pet_bead::Context {
                        current_owner: owner,
                        phase: &dialog_phase,
                        now_ms: now as i64,
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    if forest_title_delivery::open(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? || title_bead_delivery::open(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? {
                        // Source adjustment=true opens the title window with
                        // the same Selected and does not spend or store it.
                    } else if let Some(reply) = crate::pet_rename::open_dialog(
                        session.selected.as_ref(),
                        &packet.body,
                        &rename,
                    )
                    .map_err(db)?
                    {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    } else if let Some(replies) =
                        crate::pet_bead::open_dialog(session.selected.as_ref(), &packet.body, &bead)
                            .map_err(db)?
                    {
                        for reply in replies {
                            send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                        }
                    } else {
                        let events =
                            crate::purify::visible_purify_events(services.activity_file.as_deref())
                                .map_err(db)?;
                        let ready = session.purify_ready_at.clone();
                        let phase = session.room_runtime.phase.clone();
                        let context = crate::purify::Context {
                            current_owner: owner,
                            phase: &phase,
                            now: (now / 1000) as i64,
                            tick: services.clock.monotonic_millis()?,
                            ordinary_channel: true,
                            visible_events: &events,
                            portable_ready_at: &ready,
                        };
                        if let Some(replies) = crate::purify::open_dialog(
                            session.selected.as_ref(),
                            &packet.body,
                            &context,
                        )
                        .map_err(db)?
                        {
                            for reply in replies {
                                send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                            }
                        } else {
                            let events = crate::amplify::visible_book_events(
                                services.activity_file.as_deref(),
                            )
                            .map_err(db)?;
                            let context = crate::amplify::Context {
                                current_owner: owner,
                                phase: &session.room_runtime.phase,
                                now: (now / 1000) as i64,
                                ordinary_channel: true,
                                visible_events: &events,
                            };
                            if let Some(replies) = crate::amplify::open_dialog(
                                session.selected.as_ref(),
                                &packet.body,
                                &context,
                            )
                            .map_err(db)?
                            {
                                for reply in replies {
                                    send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                                }
                            } else if crate::campaign86::k_profile() {
                                send(
                                    &mut writer,
                                    1,
                                    44,
                                    &crate::pet_rename::item_use_rejection(&packet.body),
                                )?;
                            }
                        }
                    }
                }
                100 => {
                    let owner = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    // Retired owners already take the original generic Fail20 above.
                    let phase = session.room_runtime.phase.clone();
                    let context = crate::pet_rename::Context {
                        current_owner: owner,
                        phase: &phase,
                        now_ms: now as i64,
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = crate::pet_rename::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        &context,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(prepared) = outcome.prepared.as_ref() {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                    }
                    crate::pet_rename::publish(outcome, &context, |packet| {
                        writer
                            .write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                            .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                26 => {
                    let current = story3147_current_town_owner(&session, services)?;
                    let activities = crate::skin_slot_unlock::visible_configured_events(
                        services.activity_file.as_deref(),
                    )
                    .map_err(db)?;
                    let scope = crate::ordinary_starter_disassembly::Context {
                        current,
                        original_town: session.room_runtime.phase == "Town"
                            && ((session.room_runtime.town == 40
                                && session.room_runtime.area == 1)
                                || crate::campaign86::configured().map_err(db)?.is_some())
                            && session.room_runtime.backpack_init_sent
                            && !session.room_runtime.in_login_room
                            && !session.entry_quest_pending
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.dungeon_id == 0
                            && !session.room_runtime.player_dead,
                        activities_closed: !activities.contains(&2520)
                            && !activities.contains(&389)
                            && !services.journey_schedule.current().enabled,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::ordinary_starter_disassembly::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        scope,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for packet in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                202 => {
                    let current = story3147_current_town_owner(&session, services)?;
                    // Exact #511/#516 ordinary current paid-avatar context;
                    // do not enter activity/raid or other town scopes.
                    let activities_closed = services.activity_file.as_ref().is_none_or(|path| {
                        crate::activity_control::ActivityControl::new(path)
                            .read()
                            .is_ok_and(|a| !a.master_enabled)
                    }) && !services.journey_schedule.current().enabled;
                    let context = crate::ordinary_grade_one_avatar_disjoint::Context {
                        current,
                        original_town: session.room_runtime.phase == "Town"
                            && session.room_runtime.town == 38
                            && session.room_runtime.area == 1
                            && session.room_runtime.backpack_init_sent
                            && !session.entry_quest_pending
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.pending_story_walk.is_none()
                            && session.room_runtime.siroco_chain_quest == 0
                            && session.room_runtime.dungeon_id == 0
                            && !session.room_runtime.player_dead,
                        activities_closed,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|r| session.roster_authority.get(&r.id))
                            .and_then(|v| v.fixed_revision),
                    };
                    let outcome = crate::ordinary_grade_one_avatar_disjoint::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for packet in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                81 => {
                    let context = crate::ordinary_quality81::Context {
                        current: story3147_current_town_owner(&session, services)?,
                        // C81 is a town action in the independent campaign.
                        original_town: session.room_runtime.phase == "Town"
                            && ((session.room_runtime.town == 38
                                && session.room_runtime.area == 1)
                                || crate::campaign86::configured().map_err(db)?.is_some())
                            && session.room_runtime.backpack_init_sent
                            && !session.entry_quest_pending
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.pending_story_walk.is_none()
                            && session.room_runtime.siroco_chain_quest == 0
                            && session.room_runtime.dungeon_id == 0
                            && !session.room_runtime.player_dead,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|r| session.roster_authority.get(&r.id))
                            .and_then(|v| v.fixed_revision),
                    };
                    let outcome = crate::ordinary_quality81::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for packet in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )?;
                    }
                }
                23 => {
                    let current = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    let context = crate::equipment_repair::Context {
                        current,
                        phase: &session.room_runtime.phase,
                        dungeon: session.room_runtime.dungeon_id,
                        map: session.room_runtime.map_id,
                        alive: !session.room_runtime.player_dead,
                        settled: session.room_runtime.settlement_published,
                        battle_pass_open: current
                            && crate::skin_slot_unlock::visible_configured_events(
                                services.activity_file.as_deref(),
                            )
                            .map_err(db)?
                            .contains(&2520),
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::equipment_repair::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = &outcome.prepared {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    crate::equipment_repair::publish(outcome, |class, opcode, body| {
                        send(&mut writer, class, opcode, body).map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                1766 => {
                    let current = story3147_current_town_owner(&session, services)?;
                    let ordinary = session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && session.room_runtime.pending_story_walk.is_none()
                        && !session.room_runtime.player_dead
                        && session.room_runtime.siroco_chain_quest == 0
                        && services.activity_file.is_none();
                    let now_ms = i64::try_from(services.clock.unix_millis()?)
                        .map_err(|_| io::Error::other("reforge clock"))?;
                    let tick = services.clock.monotonic_millis()?;
                    let context = crate::rune_moves::Context {
                        current,
                        phase: &session.room_runtime.phase,
                        now: now_ms / 1000,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::rune_moves::execute_reforge(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                        ordinary,
                        crate::rune_moves::reforge_ready(&session.ordinary_recovery_ready, tick),
                    )
                    .map_err(db)?;
                    let mut committed_tick = None;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                        let stamp = services.clock.monotonic_millis().unwrap_or(tick).max(tick);
                        committed_tick = Some(stamp);
                        crate::rune_moves::mark_reforge_ready(
                            &mut session.ordinary_recovery_ready,
                            stamp,
                        );
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                    if let Some(first) = committed_tick {
                        let stamp = services
                            .clock
                            .monotonic_millis()
                            .unwrap_or(first)
                            .max(first);
                        crate::rune_moves::mark_reforge_ready(
                            &mut session.ordinary_recovery_ready,
                            stamp,
                        );
                    }
                }
                1818 => {
                    let current = current_town_owner(&session, services)?;
                    let ordinary = session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && session.room_runtime.siroco_chain_quest == 0
                        && services.activity_file.is_none();
                    let now_ms = i64::try_from(services.clock.unix_millis()?)
                        .map_err(|_| io::Error::other("retune clock"))?;
                    let tick = services.clock.monotonic_millis()?;
                    let context = crate::rune_moves::Context {
                        current,
                        phase: &session.room_runtime.phase,
                        now: now_ms / 1000,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::rune_moves::execute_retune(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                        ordinary,
                        crate::rune_moves::retune_ready(&session.ordinary_recovery_ready, tick),
                    )
                    .map_err(db)?;
                    let mut committed_tick = None;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                        let stamp = services.clock.monotonic_millis().unwrap_or(tick).max(tick);
                        committed_tick = Some(stamp);
                        crate::rune_moves::mark_retune_ready(
                            &mut session.ordinary_recovery_ready,
                            stamp,
                        );
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                    if let Some(first) = committed_tick {
                        let stamp = services
                            .clock
                            .monotonic_millis()
                            .unwrap_or(first)
                            .max(first);
                        crate::rune_moves::mark_retune_ready(
                            &mut session.ordinary_recovery_ready,
                            stamp,
                        );
                    }
                }
                op @ (1651 | 1652) => {
                    let context = crate::rune_moves::Context {
                        current: session.selected.as_ref().is_some_and(|row| {
                            session.account.as_deref() == Some(row.account_id.as_str())
                        }),
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::rune_moves::execute(
                        &services.store,
                        session.selected.as_ref(),
                        op,
                        crate::rune_moves::parse_socket(op, &packet.body),
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                593 => {
                    let context = crate::expert_enchant::Context {
                        current: session.selected.as_ref().is_some_and(|row| {
                            session.account.as_deref() == Some(row.account_id.as_str())
                        }),
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = crate::expert_enchant::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                239 => {
                    let events = crate::skin_slot_unlock::visible_configured_events(
                        services.activity_file.as_deref(),
                    )
                    .map_err(db)?;
                    let environment = crate::quests::QuestEnvironment {
                        visible_events: &events,
                        sanctuary_week: -1,
                    };
                    let context = crate::expert_giveup::Context {
                        current: session.selected.as_ref().is_some_and(|row| {
                            session.account.as_deref() == Some(row.account_id.as_str())
                        }),
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                        guild: (session.scene_guild, session.scene_circle),
                        environment: &environment,
                    };
                    let outcome = crate::expert_giveup::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                .map_err(db)?;
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        writer.write_packet(
                            MessageKey {
                                class: reply.class,
                                opcode: reply.opcode,
                            },
                            &reply.body,
                            reply.compressed,
                        )?;
                    }
                }
                238 => {
                    let context = crate::expert_production::Context {
                        current: session.selected.as_ref().is_some_and(|row| {
                            session.account.as_deref() == Some(row.account_id.as_str())
                        }),
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = crate::expert_production::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                590..=592 => {
                    expert_shop_delivery::handle(
                        &mut writer,
                        &session,
                        services,
                        packet.key.opcode,
                        &packet.body,
                    )?;
                }
                236 | 240 | 603 => {
                    let context = crate::expert_machine::Context {
                        current: session.selected.as_ref().is_some_and(|row| {
                            session.account.as_deref() == Some(row.account_id.as_str())
                        }),
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::expert_machine::execute(
                        &services.store,
                        session.selected.as_ref(),
                        packet.key.opcode,
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                99 => {
                    let current = current_town_owner(&session, services)?;
                    let ordinary_no_activity = session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && services.activity_file.is_none();
                    let outcome = crate::avatar_c99::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        current,
                        ordinary_no_activity,
                        (now / 1000) as i64,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.replies {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1113 => {
                    let current = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && services.activity_file.is_none();
                    let outcome = crate::absolute_avatar_four::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        current,
                        (now / 1000) as i64,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.replies {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                451 => {
                    let current = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none();
                    let outcome = crate::avatar_option_change::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        current,
                        (now / 1000) as i64,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.replies {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                490 => {
                    let current = current_town_owner(&session, services)?;
                    let fixed_revision = session
                        .selected
                        .as_ref()
                        .and_then(|row| session.roster_authority.get(&row.id))
                        .and_then(|view| view.fixed_revision);
                    let outcome = crate::avatar_dye::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        current,
                        &session.room_runtime.phase,
                        (now / 1000) as i64,
                        fixed_revision,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared.as_ref() {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.replies {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                780 => {
                    let owner = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && !session.room_runtime.player_dead;
                    let outcome = crate::epic_catalog::execute(
                        &services.store,
                        crate::epic_catalog::Scope {
                            selected: session.selected.as_ref(),
                            expected: session.owner_snapshot.as_ref(),
                            ordinary_owner: owner,
                            now: (now / 1000) as i64,
                            sequence: packet.sequence,
                        },
                        &mut session.epic_catalog_receipts,
                        &packet.body,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved.as_ref() {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1409 => {
                    let owner = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && !session.room_runtime.player_dead;
                    let outcome = crate::epic_liquid::execute_target(
                        &services.store,
                        crate::epic_catalog::Scope {
                            selected: session.selected.as_ref(),
                            expected: session.owner_snapshot.as_ref(),
                            ordinary_owner: owner,
                            now: (now / 1000) as i64,
                            sequence: packet.sequence,
                        },
                        &mut session.epic_target_receipts,
                        &packet.body,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved.as_ref() {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1412 => {
                    let owner = current_town_owner(&session, services)?
                        && session.room_runtime.phase == "Town"
                        && session.room_runtime.active_dungeon_route.is_none()
                        && !session.room_runtime.player_dead;
                    let outcome = crate::epic_liquid::execute(
                        &services.store,
                        crate::epic_catalog::Scope {
                            selected: session.selected.as_ref(),
                            expected: session.owner_snapshot.as_ref(),
                            ordinary_owner: owner,
                            now: (now / 1000) as i64,
                            sequence: packet.sequence,
                        },
                        &mut session.epic_liquid_receipts,
                        &packet.body,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved.as_ref() {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1786 => {
                    use crate::town_beast::Transition;
                    let action = (packet.body.len() == 20)
                        .then(|| {
                            i32::from_le_bytes(
                                packet.body[16..20].try_into().expect("checked action"),
                            )
                        })
                        .filter(|action| (1..=3).contains(action))
                        .map(|action| action as u8);
                    let valid = session.room_runtime.phase == "Town"
                        && !session.room_runtime.player_dead
                        && current_town_owner(&session, services)?;
                    let Some((action, selected, binding)) = action
                        .zip(session.selected.as_ref())
                        .zip(session.endpoint.binding().map_err(db)?)
                        .map(|((action, selected), binding)| (action, selected, binding))
                        .filter(|_| valid)
                    else {
                        send(&mut writer, 1, 1786, &[0, 19, 0])?;
                        continue;
                    };
                    let snapshot = match services.store.account_snapshot(&selected.account_id) {
                        Ok(snapshot) => snapshot,
                        Err(_) => {
                            send(&mut writer, 1, 1786, &[0, 19, 0])?;
                            continue;
                        }
                    };
                    let Some(row) = snapshot.characters.iter().find(|row| {
                        row.id == selected.id
                            && row.account_id == selected.account_id
                            && (*row == selected
                                || crate::selection_switch::source_selected_runtime(&snapshot, row)
                                    .is_ok_and(|runtime| runtime == *selected))
                    }) else {
                        send(&mut writer, 1, 1786, &[0, 19, 0])?;
                        continue;
                    };
                    let seconds = (now / 1000) as i64;
                    let tick = services.clock.monotonic_millis()?;
                    let transition = session
                        .endpoint
                        .beast_action(&binding, row, action, seconds, tick)
                        .unwrap_or(Transition::Rejected);
                    match transition {
                        Transition::Rejected => {
                            send(&mut writer, 1, 1786, &[0, 19, 0])?;
                            continue;
                        }
                        Transition::Missing { .. } => send(&mut writer, 1, 1786, &[0, 19, 0])?,
                        Transition::Unchanged | Transition::Changed => {
                            send(&mut writer, 1, 1786, &[1])?
                        }
                    }
                    let appearance = session
                        .endpoint
                        .beast_appearance(&binding, row, seconds)
                        .map_err(db)?;
                    let (summary, detail) = crate::town_beast::actor_views(
                        &snapshot,
                        row,
                        appearance,
                        seconds,
                        (session.scene_guild, session.scene_circle),
                        transition == Transition::Changed,
                    )
                    .map_err(db)?;
                    send(&mut writer, 0, 2, &summary)?;
                    if let Some(detail) = detail {
                        send(&mut writer, 0, 2, &detail)?;
                    }
                    if matches!(
                        transition,
                        Transition::Changed | Transition::Missing { changed: true }
                    ) {
                        let failures = services
                            .town_presence
                            .lock()
                            .map_err(|_| io::Error::other("town presence lock"))?
                            .refresh_actor(&services.store, peer, (seconds, tick))?;
                        services
                            .peer_delivery_failures
                            .fetch_add(failures, Ordering::AcqRel);
                    }
                }
                254 => {
                    let current = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    let fixed_revision = session
                        .selected
                        .as_ref()
                        .and_then(|row| session.roster_authority.get(&row.id))
                        .and_then(|view| view.fixed_revision);
                    if let Some(outcome) = crate::mood::execute(
                        &services.store,
                        session.selected.as_ref(),
                        current,
                        &session.room_runtime.phase,
                        &packet.body,
                        (now / 1000) as i64,
                        fixed_revision,
                    )
                    .map_err(db)?
                    {
                        if outcome.saved {
                            session.selected = Some(outcome.row.clone());
                            session.owner_snapshot = Some(outcome.snapshot.clone());
                            session.adopt_roster_snapshot(&outcome.snapshot);
                        }
                        let mut ack = vec![1];
                        ack.extend(outcome.id.to_le_bytes());
                        send(&mut writer, 1, 254, &ack)?;
                        for mut body in crate::mood::actor_views(
                            &outcome,
                            (now / 1000) as i64,
                            (session.scene_guild, session.scene_circle),
                        )
                        .map_err(db)?
                        {
                            if body.len() > 137
                                && body[0] == 0
                                && let Some(binding) = session.endpoint.binding().map_err(db)?
                            {
                                let (action, kind) = session
                                    .endpoint
                                    .beast_appearance(&binding, &outcome.row, (now / 1000) as i64)
                                    .map_err(db)?;
                                body[136] = action;
                                body[137] = kind;
                            }
                            send(&mut writer, 0, 2, &body)?;
                        }
                        let failures = services
                            .town_presence
                            .lock()
                            .map_err(|_| io::Error::other("town presence lock"))?
                            .refresh_actor(
                                &services.store,
                                peer,
                                ((now / 1000) as i64, services.clock.monotonic_millis()?),
                            )?;
                        services
                            .peer_delivery_failures
                            .fetch_add(failures, Ordering::AcqRel);
                    }
                }
                272 => {
                    if !forest_title_delivery::apply(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? && !title_bead_delivery::apply(
                        &mut writer,
                        &mut session,
                        services,
                        &packet.body,
                        now,
                    )? {
                        let owner = session.selected.as_ref().is_some_and(|row| {
                            session.account.as_deref() == Some(row.account_id.as_str())
                        });
                        // Retired owners already take the original generic Fail20 above.
                        let phase = session.room_runtime.phase.clone();
                        let context = crate::pet_bead::Context {
                            current_owner: owner,
                            phase: &phase,
                            now_ms: now as i64,
                            guild: (session.scene_guild, session.scene_circle),
                        };
                        let outcome = crate::pet_bead::execute(
                            &services.store,
                            session.selected.as_ref(),
                            &packet.body,
                            &context,
                        )
                        .map_err(db)?;
                        if let Some(prepared) = outcome.prepared.as_ref() {
                            session.selected = Some(prepared.character.clone());
                            session.owner_snapshot = Some(prepared.snapshot.clone());
                            session.adopt_roster_snapshot(&prepared.snapshot);
                        }
                        crate::pet_bead::publish(outcome, &context, |packet| {
                            observe_full_rest_profile(&mut session, services, &packet)
                                .map_err(|_| StoreError::Unavailable)?;
                            writer
                                .write_packet(
                                    MessageKey {
                                        class: packet.class,
                                        opcode: packet.opcode,
                                    },
                                    &packet.body,
                                    packet.compressed,
                                )
                                .map_err(|_| StoreError::Unavailable)
                        })
                        .map_err(db)?;
                    }
                }
                204 => {
                    let owner = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    // Retired owners already take the original generic Fail20 above.
                    let events =
                        crate::purify::visible_purify_events(services.activity_file.as_deref())
                            .map_err(db)?;
                    let portable_ready_at = session.purify_ready_at.clone();
                    let phase = session.room_runtime.phase.clone();
                    let context = crate::purify::Context {
                        current_owner: owner,
                        phase: &phase,
                        now: (now / 1000) as i64,
                        tick: services.clock.monotonic_millis()?,
                        ordinary_channel: true,
                        visible_events: &events,
                        portable_ready_at: &portable_ready_at,
                    };
                    let outcome = crate::purify::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        &context,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(prepared) = outcome.prepared.as_ref() {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.adopt_roster_snapshot(&prepared.snapshot);
                    }
                    if let Some(item) = outcome.cooldown_item {
                        session.purify_ready_at.insert(
                            item,
                            services
                                .clock
                                .monotonic_millis()?
                                .checked_add(1000)
                                .ok_or_else(|| io::Error::other("purify timer overflow"))?,
                        );
                    }
                    crate::purify::publish(outcome, &context, |packet| {
                        writer
                            .write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                            .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                80 if crate::campaign86::single_awakening()
                    || crate::reinforce_fixed::handles(
                        session.selected.as_ref(),
                        &packet.body,
                        (now / 1000) as i64,
                    )
                    .map_err(db)? =>
                {
                    let staged = crate::campaign86::single_awakening();
                    let paid = staged
                        && !crate::reinforce_fixed::handles(
                            session.selected.as_ref(),
                            &packet.body,
                            (now / 1000) as i64,
                        )
                        .map_err(db)?;
                    let context = crate::reinforce_fixed::Context {
                        current: if staged {
                            current_town_owner(&session, services)? && crafting_in_town(&session)
                        } else {
                            session.selected.as_ref().is_some_and(|row| {
                                session.account.as_deref() == Some(row.account_id.as_str())
                            })
                        },
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = if paid {
                        let rt = &session.room_runtime;
                        crate::reinforce_fixed::paid::execute(
                            &services.store,
                            session.selected.as_ref(),
                            &packet.body,
                            context,
                            (rt.town, rt.area, rt.x, rt.y),
                            now as i64,
                            services.journey_schedule.current().classic_enabled
                                && session.hope86.is_none(),
                        )
                    } else {
                        crate::reinforce_fixed::execute(
                            &services.store,
                            session.selected.as_ref(),
                            &packet.body,
                            context,
                        )
                    }
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                    if outcome.worn {
                        let failures = services
                            .town_presence
                            .lock()
                            .map_err(|_| io::Error::other("town presence lock"))?
                            .refresh_actor(
                                &services.store,
                                peer,
                                ((now / 1000) as i64, services.clock.monotonic_millis()?),
                            )?;
                        services
                            .peer_delivery_failures
                            .fetch_add(failures, Ordering::AcqRel);
                    }
                }
                823 => {
                    let context = crate::medal_gem_ordinary::Context {
                        current: current_town_owner(&session, services)?
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = crate::medal_gem_ordinary::handle(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                907 => {
                    let context = crate::emblem_ordinary::Context {
                        current: current_town_owner(&session, services)?
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::emblem_ordinary::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                25 => {
                    let outcome = if packet.body.get(4) == Some(&1) {
                        let runtime = &session.room_runtime;
                        let context = crate::roger_ordinary::Context {
                            current: current_town_owner(&session, services)?,
                            ordinary_town: runtime.phase == "Town"
                                && runtime.backpack_init_sent
                                && !session.entry_quest_pending
                                && !runtime.in_login_room
                                && !runtime.player_dead
                                && runtime.active_dungeon_route.is_none()
                                && runtime.siroco_chain_quest == 0,
                            town: runtime.town,
                            area: runtime.area,
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            publish_quests: !runtime.accepted_quests.is_empty(),
                        };
                        crate::roger_ordinary::handle(
                            &services.store,
                            session.selected.as_ref(),
                            &packet.body,
                            context,
                        )
                        .map_err(db)?
                    } else {
                        let context = crate::land_assembly_ordinary::Context {
                            current: current_town_owner(&session, services)?
                                && session.room_runtime.active_dungeon_route.is_none()
                                && session.room_runtime.siroco_chain_quest == 0,
                            town: session.room_runtime.phase == "Town",
                            now: (now / 1000) as i64,
                            fixed_revision: session
                                .selected
                                .as_ref()
                                .and_then(|row| session.roster_authority.get(&row.id))
                                .and_then(|view| view.fixed_revision),
                            publish_quests: !session.room_runtime.accepted_quests.is_empty(),
                        };
                        crate::land_assembly_ordinary::handle(
                            &services.store,
                            session.selected.as_ref(),
                            &packet.body,
                            context,
                        )
                        .map_err(db)?
                    };
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1538 => {
                    let runtime = &session.room_runtime;
                    let context = crate::texture_ordinary::Context {
                        current: current_town_owner(&session, services)?,
                        ordinary_town: runtime.phase == "Town"
                            && runtime.backpack_init_sent
                            && !session.entry_quest_pending
                            && !runtime.in_login_room
                            && !runtime.player_dead
                            && runtime.active_dungeon_route.is_none()
                            && runtime.siroco_chain_quest == 0,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::texture_ordinary::handle(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1923 => {
                    let context = crate::purgatory_select::Context {
                        current: current_town_owner(&session, services)?
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::purgatory_select::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1924 => {
                    let context = crate::purgatory_transfer::Context {
                        current: current_town_owner(&session, services)?
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::purgatory_transfer::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1721 => {
                    let context = crate::carve_ordinary::Context {
                        current: current_town_owner(&session, services)?
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        position: crate::town_movement::resume::Position {
                            town: session.room_runtime.town,
                            area: session.room_runtime.area,
                            x: session.room_runtime.x,
                            y: session.room_runtime.y,
                            dir: session.room_runtime.dir,
                        },
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::carve_ordinary::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                1722 => {
                    let context = crate::inherit_ordinary::Context {
                        current: current_town_owner(&session, services)?
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        position: crate::town_movement::resume::Position {
                            town: session.room_runtime.town,
                            area: session.room_runtime.area,
                            x: session.room_runtime.x,
                            y: session.room_runtime.y,
                            dir: session.room_runtime.dir,
                        },
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    };
                    let outcome = crate::inherit_ordinary::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                }
                430 => {
                    let context = crate::forge_zero::Context {
                        activity_file: services.activity_file.as_deref(),
                        current: current_town_owner(&session, services)?
                            && (!crate::campaign86::single_awakening()
                                || crafting_in_town(&session))
                            && session.room_runtime.active_dungeon_route.is_none()
                            && session.room_runtime.siroco_chain_quest == 0,
                        phase: &session.room_runtime.phase,
                        position: crate::town_movement::resume::Position {
                            town: session.room_runtime.town,
                            area: session.room_runtime.area,
                            x: session.room_runtime.x,
                            y: session.room_runtime.y,
                            dir: session.room_runtime.dir,
                        },
                        now: (now / 1000) as i64,
                        fixed_revision: session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                        guild: (session.scene_guild, session.scene_circle),
                    };
                    let outcome = crate::forge_zero::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        context,
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.prepared {
                        session.selected = Some(saved.character);
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        session.adopt_roster_snapshot(&saved.snapshot);
                    }
                    for reply in outcome.packets {
                        send(&mut writer, reply.class, reply.opcode, &reply.body)?;
                    }
                    if outcome.worn {
                        let failures = services
                            .town_presence
                            .lock()
                            .map_err(|_| io::Error::other("town presence lock"))?
                            .refresh_actor(
                                &services.store,
                                peer,
                                ((now / 1000) as i64, services.clock.monotonic_millis()?),
                            )?;
                        services
                            .peer_delivery_failures
                            .fetch_add(failures, Ordering::AcqRel);
                    }
                }
                205 => {
                    let owner = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    // Retired owners already take the original generic Fail20 above.
                    let events = if packet.body.get(9..13).is_some_and(|bytes| {
                        u32::from_le_bytes(bytes.try_into().expect("four-byte book id"))
                            == 490025095
                    }) {
                        BTreeSet::new()
                    } else {
                        crate::amplify::visible_book_events(services.activity_file.as_deref())
                            .map_err(db)?
                    };
                    let phase = session.room_runtime.phase.clone();
                    let context = crate::amplify::Context {
                        current_owner: owner,
                        phase: &phase,
                        now: (now / 1000) as i64,
                        ordinary_channel: true,
                        visible_events: &events,
                    };
                    let outcome = crate::amplify::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        &context,
                        session
                            .selected
                            .as_ref()
                            .and_then(|row| session.roster_authority.get(&row.id))
                            .and_then(|view| view.fixed_revision),
                    )
                    .map_err(db)?;
                    if let Some(prepared) = outcome.prepared.as_ref() {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.roster_authority.insert(
                            prepared.character.id,
                            crate::selection_session::RequestedRoster::from_physical(
                                &prepared.snapshot,
                                &prepared.character,
                            )
                            .map_err(db)?,
                        );
                        if let Some(row) = session
                            .roster
                            .iter_mut()
                            .find(|row| row.id == prepared.character.id)
                        {
                            *row = prepared.character.clone();
                        }
                        session.room_runtime.accepted_quests =
                            crate::quests::accepted_ids(&prepared.character.state().map_err(db)?)
                                .map_err(db)?;
                    }
                    crate::amplify::publish(outcome, &context, |packet| {
                        writer
                            .write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                            .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                22 => {
                    let owner = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    let context = crate::terranium_sale::Context {
                        selected: session.selected.as_ref(),
                        owner,
                        runtime: &session.room_runtime,
                        window: session.terranium_window.as_ref(),
                        now: (now / 1000) as i64,
                    };
                    let outcome = crate::sale::execute_fd72_with_terranium(
                        &services.store,
                        session.selected.as_ref(),
                        owner,
                        &packet.body,
                        (now / 1000) as i64,
                        Some(&context),
                    )
                    .map_err(db)?;
                    if let Some(saved) = outcome.saved.as_ref() {
                        session.selected = Some(saved.character.clone());
                        session.owner_snapshot = Some(saved.snapshot.clone());
                        // Source special sale uses ApplyTicketRow (selected roster
                        // slot), while ordinary C22 updates Selected only.
                        if outcome.update_roster {
                            session.room_runtime.accepted_quests =
                                crate::quests::accepted_ids(&saved.character.state().map_err(db)?)
                                    .map_err(db)?;
                        }
                        if outcome.update_roster
                            && let Some(row) = session
                                .roster
                                .iter_mut()
                                .find(|r| r.id == saved.character.id)
                        {
                            *row = saved.character.clone();
                            session.roster_authority.insert(
                                row.id,
                                crate::selection_session::RequestedRoster::from_physical(
                                    &saved.snapshot,
                                    row,
                                )
                                .map_err(db)?,
                            );
                        }
                    }
                    crate::sale::publish_fd72(outcome, (now / 1000) as i64, |packet| {
                        writer
                            .write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                            .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                510 => {
                    let owner = session.selected.as_ref().is_some_and(|row| {
                        session.account.as_deref() == Some(row.account_id.as_str())
                    });
                    // Retired owners already take the original generic Fail20 above.
                    let context = crate::cera_package::Context {
                        current_owner: owner,
                        now: (now / 1000) as i64,
                    };
                    let outcome = crate::cera_package::execute(
                        &services.store,
                        session.selected.as_ref(),
                        &packet.body,
                        &context,
                    )
                    .map_err(db)?;
                    if let Some(prepared) = outcome.prepared.as_ref() {
                        session.selected = Some(prepared.character.clone());
                        session.owner_snapshot = Some(prepared.snapshot.clone());
                        session.roster = prepared.snapshot.characters.clone();
                    }
                    crate::cera_package::publish(outcome, &context, |packet| {
                        writer
                            .write_packet(
                                MessageKey {
                                    class: packet.class,
                                    opcode: packet.opcode,
                                },
                                &packet.body,
                                packet.compressed,
                            )
                            .map_err(|_| StoreError::Unavailable)
                    })
                    .map_err(db)?;
                }
                637 => {
                    send(
                        &mut writer,
                        1,
                        637,
                        if session.account.is_some()
                            && session.selected.is_none()
                            && matches!(
                                session.room_runtime.phase.as_str(),
                                "Connected" | "Roster" | "CharacterList"
                            )
                            && packet.body.is_empty()
                        {
                            &[1, 0]
                        } else {
                            &[0, 1, 0]
                        },
                    )?;
                }
                _ => {}
            }
        }
        Ok(())
    })();
    drop(command_guard);
    let _cleanup_guard = services
        .command_gate
        .lock()
        .map_err(|_| io::Error::other("native command cleanup gate"))?;
    let mut session = party_dungeon::lock(&shared_session)?;
    if remote_anton && let Ok(now) = services.clock.unix_millis() {
        anton86::suspend(&mut session, services, now / 1000);
    }
    session.honey_first.retire();
    session.fruit_welfare.retire();
    session.flower_default.retire();
    session.jar_free_wood.retire();
    session.growth_roster_designation.retire();
    let invitation_cleanup = guild_application_delivery::clear_invites(services, &session);
    let _ = live_activity_delivery::refresh(&mut session, services);
    let _ = services
        .clock
        .unix_millis()
        .and_then(|now| journey_time(&mut session, services, now, true, true));
    let remembered = services
        .clock
        .unix_millis()
        .and_then(|now| remember_public_town(&mut session, services, now));
    let cleanup = registered_rest_ids(&session, services)
        .and_then(|ids| leave_rest_ids(&mut session, services, &ids));
    let first_floor_cleanup = services
        .clock
        .unix_millis()
        .and_then(|now| retire_first_floor_owner(&mut session, services, now));
    let previous_friend_presence = session.friend_presence;
    ownership.retire();
    let friend_refresh = services.clock.unix_millis().and_then(|now| {
        role_friend_delivery::refresh_changed(services, previous_friend_presence, None, now)
    });
    let presence = services
        .clock
        .unix_millis()
        .and_then(|now| sync_town_presence(&session, services, 0, &[], now, true));
    result
        .and(remembered)
        .and(cleanup)
        .and(first_floor_cleanup)
        .and(friend_refresh)
        .and(invitation_cleanup)
        .and(presence)
}

/// C1438 records the selected level only when the real display policy permits.
fn save_story_level(session: &mut Session, services: &Services) -> io::Result<()> {
    let document = services
        .store
        .native_document("client-view-settings")
        .map_err(db)?;
    if crate::client_view_settings::hide_story(document.as_ref()).map_err(db)? {
        return Ok(());
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(());
    };
    let owner = row.account_id.as_str();
    let level = u32::from(row.level).to_le_bytes();
    let Some(edit) = crate::character_options::SettingsEdit::parse(1438, &level)
        .map_err(|_| db(StoreError::InvalidRecord))?
    else {
        return Ok(());
    };
    // Unlike SaveNativeOptionsAsync, this source pre-dispatch does not catch
    // a storage failure and turn it into activity feedback messages.
    let Some(saved) = services
        .store
        .save_native_options(owner, Some(row.id), &edit)
        .map_err(db)?
    else {
        return Ok(());
    };
    if let Some(snapshot) = &mut session.owner_snapshot
        && snapshot.account.id == owner
        && snapshot.revision == saved.before_revision
        && snapshot.globals == saved.before
    {
        snapshot.globals = saved.globals;
        snapshot.revision = saved.revision;
    }
    Ok(())
}

/// C778 replaces only the selected actor's complete shortcut permutation.
fn sort_skill_hotkeys(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let result = crate::skill_sort::execute_scoped(
        &services.store,
        crate::skill_edit::SkillEditScope {
            row: session.selected.as_ref(),
            account: session.account.as_deref(),
            phase: &session.room_runtime.phase,
            opcode: 778,
            body,
            now: (now / 1000) as i64,
            selected_snapshot: session.owner_snapshot.as_ref(),
        },
        current_town_owner(session, services)?,
    )
    .map_err(db)?;
    if let Some(saved) = result.edit.saved.as_ref() {
        session.roster_authority.insert(
            saved.character.id,
            crate::selection_session::RequestedRoster::from_physical(
                &saved.snapshot,
                &saved.character,
            )
            .map_err(db)?,
        );
    }
    if result.edit.ack == [1]
        && let Some(row) = result
            .edit
            .saved
            .as_ref()
            .map(|saved| &saved.character)
            .or(session.selected.as_ref())
    {
        session.room_runtime.accepted_quests =
            crate::quests::accepted_ids(&row.state().map_err(db)?).map_err(db)?;
    }
    // ApplyTicketRow updates this actor, preserving cached sibling entries.
    result.publish(
        crate::skill_training::TrainingPublication {
            store: &services.store,
            selected: &mut session.selected,
            owner_snapshot: &mut session.owner_snapshot,
            roster: &mut session.roster,
            account: session.account.as_deref(),
            now: (now / 1000) as i64,
        },
        |class, opcode, body| send(writer, class, opcode, body),
    )
}

fn hatch_creature(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    // Read the old session's logical fixed-material view without replacing
    // its hidden revision with a fresh database token.
    let selected = command_selected_view(session).map_err(db)?;
    let result = crate::creature_hatch::execute(
        &services.store,
        crate::creature_hatch::HatchScope {
            selected: selected.as_ref(),
            current_owner: current_town_owner(session, services)?,
            phase: &session.room_runtime.phase,
            now: (now / 1000) as i64,
            fixed_revision: session
                .selected
                .as_ref()
                .and_then(|row| session.roster_authority.get(&row.id))
                .and_then(|view| view.fixed_revision),
        },
        body,
    )
    .map_err(db)?;
    if let Some(saved) = result.saved.as_ref() {
        // ApplyTicketRow changes this actor only. A sibling's old fixed-pool
        // authority must survive both this save and a failed/repeated hatch.
        session.roster_authority.insert(
            saved.character.id,
            crate::selection_session::RequestedRoster::from_physical(
                &saved.snapshot,
                &saved.character,
            )
            .map_err(db)?,
        );
    }
    result.publish_native(
        crate::creature_hatch::HatchPublication {
            selected: &mut session.selected,
            owner_snapshot: &mut session.owner_snapshot,
            roster: &mut session.roster,
            accepted: &mut session.room_runtime.accepted_quests,
        },
        |class, opcode, body| send(writer, class, opcode, body),
    )
}

/// Native settings retain their original account and character scope.
fn save_native_settings(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<()> {
    use crate::character_options::SettingsEdit;
    let Some(owner) = session.account.as_deref().filter(|owner| !owner.is_empty()) else {
        return Ok(());
    };
    let current = current_town_owner(session, services)?;
    let role = session.selected.as_ref().map(|row| row.id);
    if role.is_some() {
        if !current {
            return Ok(());
        }
    } else if matches!(opcode, 198 | 439)
        || !session.options_sent
        || !matches!(
            session.room_runtime.phase.as_str(),
            "Connected" | "Roster" | "CharacterList"
        )
    {
        return Ok(());
    }
    let feedback = |writer: &mut SharedWriter, text: &str| -> io::Result<()> {
        for short in [false, true] {
            send(
                writer,
                0,
                488,
                &crate::town_entry::activity_body(text, short).map_err(db)?,
            )?;
        }
        Ok(())
    };
    let edit = match SettingsEdit::parse(opcode, body) {
        Ok(Some(edit)) => edit,
        Ok(None) => return Ok(()),
        Err(_) => return feedback(writer, "快捷键设置未完整收到，已保留上次设置。请重新保存。"),
    };
    let saved = match services.store.save_native_options(owner, role, &edit) {
        Ok(Some(saved)) => saved,
        Ok(None) => return Ok(()),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return if current {
                feedback(writer, "游戏设置未能保存，已保留上次设置，请稍后重新保存。")
            } else {
                Ok(())
            };
        }
        Err(error) => return Err(db(error)),
    };
    // Adopt only this exact committed settings revision. Do not refresh stale
    // selected or roster rows as a side effect of saving preferences.
    if let Some(snapshot) = &mut session.owner_snapshot
        && snapshot.account.id == owner
        && snapshot.revision == saved.before_revision
        && snapshot.globals == saved.before
    {
        snapshot.globals = saved.globals.clone();
        snapshot.revision = saved.revision;
    }
    if edit.binding_update()
        && let Some(row) = &session.selected
    {
        let profile = saved.globals["NativeOptions"][owner]["Characters"]
            [row.id.to_string().as_str()]["Bindings"]
            .as_str()
            .ok_or_else(|| db(StoreError::InvalidRecord))?;
        let raw = STANDARD.decode(profile).map_err(io::Error::other)?;
        let mut message = vec![u8::from(row.job == 10)];
        message.extend((raw.len() as u32).to_le_bytes());
        message.extend(raw);
        send(writer, 0, 440, &message)?;
    }
    Ok(())
}

fn publish_roster(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    let account = session
        .account
        .clone()
        .ok_or_else(|| io::Error::other("unbound roster"))?;
    let snapshot = services.store.account_snapshot(&account).map_err(db)?;
    publish_roster_snapshot(writer, session, services, now, snapshot)
}
/// The caller owns the selected account and actual roster snapshot. Keeping
/// it immutable through C5 ACK and N2 prevents a second read changing index.
fn publish_roster_snapshot(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
    snapshot: crate::store::NativeAccountSnapshot,
) -> io::Result<()> {
    let account = session
        .account
        .clone()
        .ok_or_else(|| io::Error::other("unbound roster"))?;
    if snapshot.account.id != account {
        return Err(db(StoreError::InvalidRecord));
    }
    // SendRosterAsync converts each already-capped legacy BladeSong row
    // before PrimeRosterAdventure and any N2 write. These are independent
    // CommitCharacterState saves, including when C6 itself was rejected.
    let converted = crate::blade_delete::convert_roster(&services.store, snapshot, || {
        services
            .clock
            .unix_millis()
            .map(|millis| (millis / 1000) as i64)
            .map_err(|_| StoreError::Unavailable)
    })
    .map_err(db)?;
    let snapshot = converted.snapshot;
    if let Some(selected) = session.selected.as_mut()
        && let Some(saved) = converted
            .changed
            .iter()
            .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    {
        *selected = saved.clone();
        session.owner_snapshot = Some(snapshot.clone());
    }
    let adventure =
        NativeAdventureProfile::from_snapshot(&snapshot, (now / 1000) as i64).map_err(db)?;
    let primed = !session.adventure_sent && !adventure.name.is_empty();
    if primed {
        send(writer, 0, 1363, &adventure.name_body().map_err(db)?)?;
        send(writer, 0, 1331, &adventure.info_body(0, false).map_err(db)?)?;
        session.adventure_sent = true;
    }
    if session.selected.is_none()
        || session
            .owner_snapshot
            .as_ref()
            .is_none_or(|cached| cached.account.id != account)
    {
        session.owner_snapshot = Some(snapshot.clone());
    }
    let body = crate::roster::roster_for_channel(
        &snapshot.characters,
        services.config.roster_slots,
        (now / 1000) as i64,
        session.anton_channel,
    )
    .map_err(db)?;
    send(writer, 0, 2, &body)?;
    session.adopt_roster_snapshot(&snapshot);
    let globals = &snapshot.globals;
    if !session.options_sent {
        send(
            writer,
            0,
            173,
            &account_options(globals.get("NativeOptions").and_then(|v| v.get(&account)))?,
        )?;
        session.options_sent = true;
    }
    // Invariant compressed VisibilityPacket when the original master is off:
    // permanent raid IDs 414,462,482,2449, enabled=1, three zero U32s each,
    // followed by zero U8 activity extras. This is one static protocol datum,
    // never a replay of an observed account response sequence.
    let schedule = services.journey_schedule.current();
    // Read the durable owner-scoped document, not a client GUI hint. Failed
    // or pending reads cannot advertise an entitlement. The existing mailbox
    // cache / roster image pipeline below remains unchanged.
    let privilege = if schedule.privilege_read_only && session.selected.is_none() {
        services
            .store
            .load_journey_document()
            .ok()
            .and_then(|saved| {
                crate::privilege_view::RosterPrivilege::read(
                    saved.document.as_ref(),
                    &snapshot,
                    true,
                    now,
                )
            })
    } else {
        None
    };
    let display =
        crate::live_activity_schedule::roster_visibility_body(&schedule, privilege.is_some())?;
    writer.write_packet(
        MessageKey {
            class: 0,
            opcode: 108,
        },
        &display,
        true,
    )?;
    session.live_activity.display_published(display);
    send(writer, 0, 1588, &[0, 0, 255, 255, 255, 255, 0, 0, 0])?;
    send(writer, 0, 1631, &crate::privilege_view::body(privilege))?;
    if !primed {
        send(writer, 0, 1363, &adventure.name_body().map_err(db)?)?;
    }
    // Source roster display itself loads the shared auction cache. Keep the
    // original version for subsequent preference edits and stale-write checks.
    let images = {
        let mut cache = services
            .auction
            .lock()
            .map_err(|_| io::Error::other("shared auction cache"))?;
        crate::classic_jar::session::initialize_auction_cache(
            &services.store,
            &snapshot,
            &mut cache,
        )
        .map_err(db)?;
        crate::roster_image::view(
            cache.as_ref().and_then(|saved| saved.document.as_ref()),
            &account,
            (now / 1000) as i64,
        )
        .map_err(db)?
    };
    send(writer, 0, 1767, &images)
}

/// The roster choice is not an unlock. On invalid, duplicate or failed
/// preference saves, publish the original cached view without a new grant.
fn select_roster_image(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let Some(owner) = session.account.as_deref().filter(|owner| !owner.is_empty()) else {
        return Ok(());
    };
    if body.len() != 3
        || session.selected.is_some()
        || !matches!(
            session.room_runtime.phase.as_str(),
            "Connected" | "Roster" | "CharacterList"
        )
    {
        return Ok(());
    }
    let snapshot = services.store.account_snapshot(owner).map_err(db)?;
    let now = (now / 1000) as i64;
    let images = {
        let mut cache = services
            .auction
            .lock()
            .map_err(|_| io::Error::other("shared auction cache"))?;
        crate::classic_jar::session::initialize_auction_cache(
            &services.store,
            &snapshot,
            &mut cache,
        )
        .map_err(db)?;
        let expected = cache
            .as_ref()
            .ok_or_else(|| db(StoreError::InvalidRecord))?;
        if let Some(change) =
            crate::roster_image::plan(expected.document.as_ref(), owner, body, now).map_err(db)?
        {
            match services.store.commit_auction_document(expected, change) {
                Ok(saved) => *cache = Some(saved),
                // The Source logs rejected writes and then reads the still
                // cached original record, not a newly loaded SQL version.
                Err(
                    StoreError::Unavailable
                    | StoreError::RevisionConflict
                    | StoreError::InvalidRecord,
                ) => {}
                Err(error) => return Err(db(error)),
            }
        }
        crate::roster_image::view(
            cache.as_ref().and_then(|saved| saved.document.as_ref()),
            owner,
            now,
        )
        .map_err(db)?
    };
    send(writer, 0, 1767, &images)
}

pub(crate) fn account_options(saved: Option<&Value>) -> io::Result<Vec<u8>> {
    let bytes = |name: &str| -> io::Result<Option<Vec<u8>>> {
        saved
            .and_then(|v| v.get(name))
            .filter(|v| !v.is_null())
            .map(|v| {
                STANDARD
                    .decode(
                        v.as_str()
                            .ok_or_else(|| io::Error::other("account options encoding"))?,
                    )
                    .map_err(io::Error::other)
            })
            .transpose()
    };
    let mut main = bytes("Main")?
        .filter(|v| crate::character_options::valid_main_values(v))
        .unwrap_or_else(|| [255, 127].repeat(197));
    let mut body = 394u32.to_le_bytes().to_vec();
    body.append(&mut main);
    for page in ["FirstPage", "SecondPage"] {
        let output = bytes(page)?
            .and_then(|page| crate::character_options::normalized_phrase_page(&page))
            .unwrap_or_else(|| vec![0; 300]);
        body.extend(300u32.to_le_bytes());
        body.extend(output);
    }
    let flags = saved
        .and_then(|v| v.get("Flags"))
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| io::Error::other("account options flags"))?;
    body.extend(flags.to_le_bytes());
    Ok(body)
}

#[cfg(test)]
#[path = "game_skill_owner_proof.rs"]
mod game_skill_owner_proof;

#[cfg(test)]
#[path = "game_skill_reset_owner_proof.rs"]
mod game_skill_reset_owner_proof;

#[cfg(test)]
#[path = "game_skill_training_owner_proof.rs"]
mod game_skill_training_owner_proof;

#[cfg(test)]
#[path = "game_economy_retired_proof.rs"]
mod game_economy_retired_proof;

#[cfg(test)]
#[path = "game_closed_market_proof.rs"]
mod game_closed_market_proof;

#[cfg(test)]
#[path = "game_legacy_expedition_proof.rs"]
mod game_legacy_expedition_proof;

#[cfg(test)]
#[path = "game_guild_ranking_proof.rs"]
mod game_guild_ranking_proof;

#[cfg(test)]
#[path = "game_guild_ranking_detail_proof.rs"]
mod game_guild_ranking_detail_proof;

#[cfg(test)]
#[path = "game_quest_abandon_owner_proof.rs"]
mod game_quest_abandon_owner_proof;

#[cfg(test)]
#[path = "game_quest_accept_owner_proof.rs"]
mod game_quest_accept_owner_proof;

#[cfg(test)]
#[path = "game_bag_delete_proof.rs"]
mod game_bag_delete_proof;

#[cfg(test)]
#[path = "game_event_skill_proof.rs"]
mod game_event_skill_proof;

#[cfg(test)]
#[path = "game_avatar_dye_proof.rs"]
mod game_avatar_dye_proof;
#[cfg(test)]
#[path = "game_avatar_moves_proof.rs"]
mod game_avatar_moves_proof;
#[cfg(test)]
#[path = "game_carve_ordinary_proof.rs"]
mod game_carve_ordinary_proof;
#[cfg(test)]
#[path = "game_collect_box_proof.rs"]
mod game_collect_box_proof;
#[cfg(test)]
#[path = "game_equipment_repair_proof.rs"]
mod game_equipment_repair_proof;
#[cfg(test)]
#[path = "game_expert_enchant_proof.rs"]
mod game_expert_enchant_proof;
#[cfg(test)]
#[path = "game_expert_giveup_proof.rs"]
mod game_expert_giveup_proof;
#[cfg(test)]
#[path = "game_expert_machine_proof.rs"]
mod game_expert_machine_proof;
#[cfg(test)]
#[path = "game_expert_production_proof.rs"]
mod game_expert_production_proof;
#[cfg(test)]
#[path = "game_expert_recipe_proof.rs"]
mod game_expert_recipe_proof;
#[cfg(test)]
#[path = "game_forge_zero_proof.rs"]
mod game_forge_zero_proof;
#[cfg(test)]
#[path = "game_inherit_ordinary_proof.rs"]
mod game_inherit_ordinary_proof;
#[cfg(test)]
#[path = "game_instant_emotes_proof.rs"]
mod game_instant_emotes_proof;
#[cfg(test)]
#[path = "game_pet_feed_proof.rs"]
mod game_pet_feed_proof;
#[cfg(test)]
#[path = "game_pet_hatch_proof.rs"]
mod game_pet_hatch_proof;
#[cfg(test)]
#[path = "game_pet_moves_proof.rs"]
mod game_pet_moves_proof;
#[cfg(test)]
#[path = "game_purgatory_select_proof.rs"]
mod game_purgatory_select_proof;
#[cfg(test)]
#[path = "game_purgatory_transfer_proof.rs"]
mod game_purgatory_transfer_proof;
#[cfg(test)]
#[path = "game_purify_ordinary_proof.rs"]
mod game_purify_ordinary_proof;
#[cfg(test)]
#[path = "game_reinforce_fixed_proof.rs"]
mod game_reinforce_fixed_proof;
#[cfg(test)]
#[path = "game_rune_moves_proof.rs"]
mod game_rune_moves_proof;
#[cfg(test)]
#[path = "game_town_mood_proof.rs"]
mod game_town_mood_proof;

#[cfg(test)]
#[path = "game_native_sale_proof.rs"]
mod game_native_sale_proof;

#[cfg(test)]
#[path = "game_terranium_sale_proof.rs"]
mod game_terranium_sale_proof;

#[cfg(test)]
#[path = "game_terranium_purchase_proof.rs"]
mod game_terranium_purchase_proof;

#[cfg(test)]
#[path = "game_career_preview_owner_proof.rs"]
pub(crate) mod game_career_preview_owner_proof;

#[cfg(test)]
#[path = "game_level_gold_shop_proof.rs"]
mod game_level_gold_shop_proof;

#[cfg(test)]
#[path = "game_seria_gold_proof.rs"]
mod game_seria_gold_proof;

#[cfg(test)]
#[path = "game_title_return_query_proof.rs"]
mod game_title_return_query_proof;

#[cfg(test)]
#[path = "game_adventure_candidates_proof.rs"]
mod game_adventure_candidates_proof;

#[cfg(test)]
#[path = "game_weekly_roster_proof.rs"]
mod game_weekly_roster_proof;

#[cfg(test)]
#[path = "game_character_settings_proof.rs"]
mod game_character_settings_proof;

#[cfg(test)]
#[path = "game_role_order_proof.rs"]
mod game_role_order_proof;

#[cfg(test)]
#[path = "game_rename_activation_proof.rs"]
mod game_rename_activation_proof;
#[cfg(test)]
#[path = "game_roster_image_proof.rs"]
mod game_roster_image_proof;

#[cfg(test)]
#[path = "game_role_delete_proof.rs"]
mod game_role_delete_proof;

#[cfg(test)]
#[path = "game_name_check_proof.rs"]
mod game_name_check_proof;

#[cfg(test)]
#[path = "game_pc_weapon_proof.rs"]
mod game_pc_weapon_proof;

#[cfg(test)]
#[path = "game_town_effect_proof.rs"]
mod game_town_effect_proof;

#[cfg(test)]
#[path = "game_aura_travel_proof.rs"]
mod game_aura_travel_proof;

#[cfg(test)]
#[path = "game_role_create_proof.rs"]
mod game_role_create_proof;

#[cfg(test)]
#[path = "game_privilege_view_proof.rs"]
mod game_privilege_view_proof;

#[cfg(test)]
#[path = "game_golden_peer_send_proof.rs"]
mod golden_peer_send_proof;
