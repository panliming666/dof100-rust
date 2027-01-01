//! Relay only between current, selected members of the same party.
use super::*;
use tokio::sync::mpsc;
struct Delivery {
    from: RelayMember,
    body: Vec<u8>,
}
type Sender = mpsc::Sender<Delivery>;
#[derive(Default)]
pub struct Peers(Mutex<HashMap<u32, (RelayMember, Sender)>>);
struct Registration<'a>(&'a Peers, u32, Sender);
impl Drop for Registration<'_> {
    fn drop(&mut self) {
        if let Ok(mut map) = self.0.0.lock()
            && map
                .get(&self.1)
                .is_some_and(|(_, tx)| tx.same_channel(&self.2))
        {
            map.remove(&self.1);
        }
    }
}
async fn frame(r: &mut (impl tokio::io::AsyncRead + Unpin)) -> io::Result<Vec<u8>> {
    let mut b = vec![0; 13];
    r.read_exact(&mut b).await?;
    let len = u16::from_le_bytes([b[2], b[3]]) as usize;
    if !(13..=8192).contains(&len) {
        return Err(invalid());
    }
    b.resize(len, 0);
    r.read_exact(&mut b[13..]).await?;
    Ok(b)
}
fn fields(b: &[u8]) -> (u16, u32, u32, u8) {
    (
        u16::from_le_bytes(b[0..2].try_into().unwrap()),
        u32::from_le_bytes(b[4..8].try_into().unwrap()),
        u32::from_le_bytes(b[8..12].try_into().unwrap()),
        b[12],
    )
}
pub async fn serve(s: &mut Stream, player: &VerifiedPlayer, peers: &Peers) -> io::Result<()> {
    let b = timeout(SETUP, frame(s)).await??;
    let (0, id, target, 0) = fields(&b) else {
        return Err(invalid());
    };
    if b.len() != 13 || id == 0 || id != target {
        return Err(invalid());
    }
    let owner = player.relay_member(id).ok_or_else(invalid)?;
    let (tx, mut rx) = mpsc::channel::<Delivery>(32);
    {
        let mut map = peers.0.lock().map_err(|_| invalid())?;
        if map.get(&id).is_some_and(|(v, _)| v.current()) {
            return Err(invalid());
        }
        map.insert(id, (owner.clone(), tx.clone()));
    }
    let _guard = Registration(peers, id, tx);
    let (mut r, mut w) = tokio::io::split(s);
    let receive = async {
        loop {
            let b = timeout(Duration::from_secs(90), frame(&mut r)).await??;
            if !owner.current() {
                return Err::<(), _>(invalid());
            }
            let (kind, src, dest, z) = fields(&b);
            if kind == 2 && b.len() == 13 && src == 0 && dest == 0 && z == 0 {
                continue;
            }
            if kind != 1 || b.len() == 13 || src != id || z > 1 {
                return Err(invalid());
            }
            let targets = peers
                .0
                .lock()
                .map_err(|_| invalid())?
                .iter()
                .filter(|(p, _)| **p != id && (dest == 0 || dest == **p))
                .map(|(&p, (v, tx))| (p, v.clone(), tx.clone()))
                .collect::<Vec<_>>();
            for (p, v, tx) in targets {
                if owner.can_relay_to(&v) {
                    let mut body = b.clone();
                    body[8..12].copy_from_slice(&p.to_le_bytes());
                    let _ = tx.try_send(Delivery {
                        from: owner.clone(),
                        body,
                    });
                }
            }
        }
    };
    let send = async {
        while let Some(d) = rx.recv().await {
            if d.from.can_relay_to(&owner) {
                timeout(Duration::from_secs(3), async {
                    w.write_all(&d.body).await?;
                    w.flush().await
                })
                .await??;
            }
        }
        Ok(())
    };
    tokio::select! {a=receive=>a,b=send=>b}
}
