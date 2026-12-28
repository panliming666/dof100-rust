//! Source C19 shared account cargo notification. The caller has a committed
//! account snapshot, and the same serialized command gate as selection and
//! town presence updates. This is read-only: no peer record is adopted or saved.
use super::*;

pub(super) fn publish(
    origin: &Session,
    services: &Services,
    snapshot: &crate::store::NativeAccountSnapshot,
    now: i64,
) -> io::Result<()> {
    if origin.room_runtime.phase != "Town"
        || origin.account.as_deref() != Some(snapshot.account.id.as_str())
        || !current_town_owner(origin, services)?
    {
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
            .filter_map(|row| {
                if row.account_id != snapshot.account.id {
                    return None;
                }
                let peer = *online.get(&row.id)?;
                if peer == origin.peer {
                    return None;
                }
                Some((row, Arc::clone(endpoints.get(&peer)?)))
            })
            .collect::<Vec<_>>()
    };
    for (row, endpoint) in peers {
        let Some(binding) = endpoint.binding().map_err(db)? else {
            continue;
        };
        if binding.account != snapshot.account.id || binding.character != row.id {
            continue;
        }
        if !services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town view lock"))?
            .current_town_binding(&binding)
        {
            continue;
        }
        // Read only the verified account cargo view, never a peer's personal bag.
        let Ok(body) = crate::account_cargo::account_cargo_body(snapshot, row, now) else {
            continue;
        };
        if endpoint.binding().map_err(db)?.as_ref() != Some(&binding) {
            continue;
        }
        if endpoint
            .writer
            .write_packet(
                MessageKey {
                    class: 0,
                    opcode: 13,
                },
                &body,
                false,
            )
            .is_err()
        {
            // Only that peer's transport is retired. The committed source
            // operation and its already-written response are not replayed.
            services
                .peer_delivery_failures
                .fetch_add(1, Ordering::AcqRel);
            endpoint.retire();
        }
    }
    Ok(())
}
