//! The remote process supplies TLS and expiring grants. Only this module can
//! enqueue a stream, after checking the credential against this host's store.
use super::*;
use crate::store::AccountRepository;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

pub(super) enum Source {
    Local(TcpListener),
    Gateway(Receiver<(TcpStream, String)>),
}

impl Source {
    pub(super) fn prepare(&self, config: &NativeGameConfig) -> io::Result<()> {
        match self {
            Self::Local(listener) => {
                validate_startup_config(listener.local_addr()?, config)?;
                listener.set_nonblocking(true)
            }
            Self::Gateway(_) => validate_startup_config((Ipv4Addr::LOCALHOST, 0).into(), config),
        }
    }

    pub(super) fn accept(&self) -> io::Result<(TcpStream, Option<String>)> {
        match self {
            Self::Local(listener) => {
                let (socket, addr) = listener.accept()?;
                if !addr.ip().is_loopback() {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
                Ok((socket, None))
            }
            Self::Gateway(rx) => match rx.try_recv() {
                Ok((stream, owner)) => Ok((stream, Some(owner))),
                Err(TryRecvError::Empty) => Err(io::ErrorKind::WouldBlock.into()),
                Err(TryRecvError::Disconnected) => Err(io::ErrorKind::BrokenPipe.into()),
            },
        }
    }
}

pub struct GatewayHost {
    _server: NativeGameServer,
    store: Arc<NativeMysqlStore>,
    sender: SyncSender<(TcpStream, String)>,
}

pub struct VerifiedPlayer {
    services: std::sync::Weak<Services>,
    account: String,
    sender: SyncSender<(TcpStream, String)>,
}

impl GatewayHost {
    pub fn start(store: Arc<NativeMysqlStore>, config: NativeGameConfig) -> io::Result<Self> {
        let (sender, receiver) = sync_channel(64);
        let server = NativeGameServer::start_with_counter(
            Source::Gateway(receiver),
            Arc::clone(&store),
            Arc::new(PendingLogins::default()),
            config,
            Arc::new(crate::auth_http::SystemHostClock),
            Arc::new(AtomicU32::new(0)),
            NativeActivityInput {
                file: None,
                journey: None,
                arad_entropy: None,
                gift_entropy: None,
            },
        )?;
        Ok(Self {
            _server: server,
            store,
            sender,
        })
    }

    pub fn verify(&self, body: &[u8]) -> Result<Option<VerifiedPlayer>, StoreError> {
        let Ok(request) = crate::auth::parse_credentials(body) else {
            return Ok(None);
        };
        let Some(record) = self.store.account(&request.account)? else {
            return Ok(None);
        };
        if !request.matches_password(record.password_hash.as_deref())? {
            return Ok(None);
        }
        Ok(Some(VerifiedPlayer {
            services: self._server.live_services.clone(),
            account: request.account,
            sender: self.sender.clone(),
        }))
    }
}

impl VerifiedPlayer {
    /// A private, single-use connected pair. No native game listener is
    /// published and no client-provided destination is ever dialled.
    pub fn open(&self) -> io::Result<TcpStream> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let source = TcpStream::connect_timeout(&listener.local_addr()?, Duration::from_secs(2))?;
        let (game, addr) = listener.accept()?;
        if addr != source.local_addr()? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        source.set_nodelay(true)?;
        self.sender
            .try_send((game, self.account.clone()))
            .map_err(|_| io::Error::other("game unavailable"))?;
        // The listener may reject the connection after queueing (e.g. full).
        // Require an actual native welcome, leaving all its bytes for the client.
        source.set_read_timeout(Some(Duration::from_secs(5)))?;
        if source.peek(&mut [0u8; 1])? == 0 {
            return Err(io::Error::other("game admission rejected"));
        }
        source.set_read_timeout(None)?;
        Ok(source)
    }
}
impl GatewayHost {
    pub fn online_count(&self) -> u32 {
        self._server
            .live_services
            .upgrade()
            .and_then(|s| s.online.lock().ok().map(|v| v.len() as u32))
            .unwrap_or_default()
    }
}

#[derive(Clone)]
pub struct RelayMember {
    services: std::sync::Weak<Services>,
    owner: crate::online_delivery::OwnerBinding,
    peer: u32,
}
fn current_owner(services: &Services, peer: u32) -> Option<crate::online_delivery::OwnerBinding> {
    let endpoint = services.peer_endpoints.lock().ok()?.get(&peer)?.clone();
    let owner = endpoint.binding().ok()??;
    (services.online.lock().ok()?.get(&owner.character) == Some(&peer)).then_some(owner)
}
impl VerifiedPlayer {
    pub fn relay_member(&self, peer: u32) -> Option<RelayMember> {
        let s = self.services.upgrade()?;
        let owner = current_owner(&s, peer)?;
        (owner.account == self.account).then(|| RelayMember {
            services: self.services.clone(),
            peer,
            owner,
        })
    }
}
impl RelayMember {
    pub fn current(&self) -> bool {
        self.services
            .upgrade()
            .is_some_and(|s| current_owner(&s, self.peer).as_ref() == Some(&self.owner))
    }
    pub fn can_relay_to(&self, other: &Self) -> bool {
        self.peer != other.peer
            && self.services.ptr_eq(&other.services)
            && self.current()
            && other.current()
            && self.services.upgrade().is_some_and(|s| {
                s.party_sessions.together(self.peer, other.peer)
                    && s.town_presence.lock().is_ok_and(|presence| {
                        presence
                            .party_chat_bindings(&self.owner)
                            .contains(&other.owner)
                    })
            })
    }
}
