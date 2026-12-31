//! Solo progression from etc/raid/luke/luke.etc. Share party lifecycle,
//! payment receipts and verified visit ownership with the legacy raid.
use super::*;
pub(super) const IDS: [u16; 15] = [
    5054, 5055, 5056, 5057, 5058, 5059, 5060, 5061, 5062, 5063, 5064, 5065, 5066, 5311, 5313,
];
const HP: [u8; 15] = [67, 68, 69, 70, 71, 73, 74, 75, 76, 85, 86, 87, 88, 82, 84];
impl AntonRaid {
    pub(super) fn start_luke(&mut self, now: u64) {
        self.symbols.clear();
        for (d, key) in IDS.into_iter().zip(HP) {
            self.symbols.insert(key, if d <= 5056 { 3 } else { 1 });
        }
        if self.phase == 0 {
            self.deadline = now.saturating_add(2100);
            self.symbols.insert(107, 1);
            self.dungeons.insert(5054, OPEN);
        } else {
            self.symbols.insert(106, 1);
            self.dungeons.insert(5311, OPEN);
            self.dungeons.insert(5313, OPEN);
        }
    }
    pub(super) fn clear_luke(&mut self, id: u16, now: u64) {
        let key = HP[IDS
            .iter()
            .position(|&d| d == id)
            .expect("admitted Luke dungeon")];
        let left = self.symbol(key).saturating_sub(1);
        self.symbols.insert(key, left);
        if id == 5055 || id == 5056 {
            self.symbols.entry(108).or_insert(id - 5054);
        }
        if left > 0 {
            return;
        }
        self.dungeons.insert(id, CLEARED);
        match id {
            5054..=5056 => {
                if (67..=69).all(|k| self.symbol(k) == 0) {
                    self.complete(now);
                }
            }
            5311 | 5313 | 5059 | 5060 | 5064 | 5065 => {
                let (k, ids): (u8, &[u16]) = match id {
                    5311 | 5313 => (140, &[5057, 5058, 5063]),
                    5059 | 5060 => (124, &[5064, 5065]),
                    _ => (122, &[5061]),
                };
                let count = self.symbol(k) + 1;
                self.symbols.insert(k, count);
                if count == 2 {
                    if k == 124 {
                        self.dungeons.insert(5063, CLOSED);
                        self.symbols.insert(138, 0);
                    }
                    if k == 140 {
                        self.symbols.insert(138, 1);
                    }
                    for d in ids {
                        self.dungeons.insert(*d, OPEN);
                    }
                }
            }
            5057 | 5058 => {
                self.dungeons.insert(id + 2, OPEN);
            }
            5063 => {
                self.symbols.insert(138, 0);
            }
            5061 => {
                self.dungeons.insert(5062, OPEN);
            }
            5062 => self.complete(now),
            _ => unreachable!("no other solo objective"),
        }
    }
}

#[test]
fn luke_gates() {
    let mut r = AntonRaid::luke90();
    r.prepare(1).unwrap();
    assert!(r.tick(4));
    assert_eq!(r.deadline(), 2104);
    assert!(r.enter(210, 4).is_err());
    assert!(r.enter(5055, 4).is_err());
    let retry = r.enter(5054, 4).unwrap();
    r.abort(retry, 5).unwrap();
    assert!(r.clear(retry, 5).is_err());
    for i in [5054, 5055, 5056] {
        for _ in 0..3 {
            let v = r.enter(i, 6).unwrap();
            r.clear(v, 6).unwrap();
        }
        assert!(r.enter(i, 6).is_err());
    }
    assert_eq!(r.state(), AntonState::Reward);
    r.movie_done().unwrap();
    for k in [0, 1, 3] {
        r.reward_granted(k, 1).unwrap();
    }
    r.finish_rewards(7).unwrap();
    r.prepare(8).unwrap();
    r.tick(11);
    assert!(r.enter(5062, 11).is_err());
    for i in [5311, 5313, 5057, 5058, 5059, 5060, 5064, 5065, 5061, 5062] {
        let v = r.enter(i, 12).unwrap();
        r.clear(v, 12).unwrap();
    }
    assert_eq!(r.state(), AntonState::Reward);
}
