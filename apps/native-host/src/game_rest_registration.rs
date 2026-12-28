//! Owner-bound selection for the existing local rest cleanup.
use crate::online_delivery::PeerEndpoint;
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex},
};

pub(super) fn owned_ids(
    online: &Mutex<BTreeMap<u16, u32>>,
    endpoints: &Mutex<BTreeMap<u32, Arc<PeerEndpoint>>>,
    peer: u32,
    endpoint: &Arc<PeerEndpoint>,
) -> io::Result<Vec<u16>> {
    // Same order and object ownership check as PeerOwnership::retire.
    let online = online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?;
    let endpoints = endpoints
        .lock()
        .map_err(|_| io::Error::other("peer registry lock"))?;
    if !endpoints
        .get(&peer)
        .is_some_and(|current| Arc::ptr_eq(current, endpoint))
    {
        return Ok(Vec::new());
    }
    // A retired transport may still own its registration during normal
    // disconnect cleanup. Do not require an active selected-role binding.
    Ok(online
        .iter()
        .filter_map(|(&id, &owner)| (owner == peer).then_some(id))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    fn endpoint() -> (Arc<PeerEndpoint>, TcpStream) {
        // Synthetic local transport; no service, messages or application protocol.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let other = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        (Arc::new(PeerEndpoint::new(stream).unwrap()), other)
    }

    #[test]
    fn only_own_current_registration_selects_rest_ids() {
        let (owner, _owner_transport) = endpoint();
        let (other, _other_transport) = endpoint();
        let online = Mutex::new(BTreeMap::from([(1, 10), (2, 11), (3, 10)]));
        let endpoints = Mutex::new(BTreeMap::from([
            (10, Arc::clone(&owner)),
            (11, Arc::clone(&other)),
        ]));
        assert_eq!(
            owned_ids(&online, &endpoints, 10, &owner).unwrap(),
            vec![1, 3]
        );
        assert_eq!(owned_ids(&online, &endpoints, 11, &other).unwrap(), vec![2]);
        assert_eq!(online.lock().unwrap().len(), 3);
        assert_eq!(endpoints.lock().unwrap().len(), 2);
    }

    #[test]
    fn stale_or_missing_endpoint_does_not_select_other_owner_ids() {
        let (old, _old_transport) = endpoint();
        let (current, _current_transport) = endpoint();
        let online = Mutex::new(BTreeMap::from([(1, 10), (2, 11)]));
        let endpoints = Mutex::new(BTreeMap::from([(10, Arc::clone(&current))]));
        assert!(owned_ids(&online, &endpoints, 10, &old).unwrap().is_empty());
        assert!(owned_ids(&online, &endpoints, 11, &old).unwrap().is_empty());
        assert_eq!(
            owned_ids(&online, &endpoints, 10, &current).unwrap(),
            vec![1]
        );
        assert_eq!(online.lock().unwrap().len(), 2);
        assert!(Arc::ptr_eq(
            endpoints.lock().unwrap().get(&10).unwrap(),
            &current
        ));
    }

    #[test]
    fn retirement_and_deselection_can_still_clean_their_own_registration() {
        let (owner, _owner_transport) = endpoint();
        let online = Mutex::new(BTreeMap::from([(1, 10)]));
        let endpoints = Mutex::new(BTreeMap::from([(10, Arc::clone(&owner))]));
        owner.bind(Some(("synthetic-owner", 1))).unwrap();
        owner.bind(None).unwrap();
        assert_eq!(owned_ids(&online, &endpoints, 10, &owner).unwrap(), vec![1]);
        owner.retire();
        assert_eq!(owned_ids(&online, &endpoints, 10, &owner).unwrap(), vec![1]);
        endpoints.lock().unwrap().remove(&10);
        assert!(
            owned_ids(&online, &endpoints, 10, &owner)
                .unwrap()
                .is_empty()
        );
        assert_eq!(online.lock().unwrap().len(), 1);
    }
}
