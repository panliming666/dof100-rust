//! CN100 Anton raid logical bodies. The host owns admission, rollbacks and
//! scene transitions. The client supplies neither the leader nor the raid ID.
//! Normal recruitment (Gitee LocalRaidPackets.Multiplayer) uses N578 kinds
//! 2/3; both that directory and C1353 use the same fixed-size seat prefix.
use crate::town_entry::EntryPacket;
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};

const MAX_TITLE: usize = 64;
const MAX_NAME: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Cost(u8),
    Movie(u8),
    Card {
        kind: u8,
        card: u8,
    },
    Behavior([u8; 6]),
    Symbol {
        value: u32,
        op: u8,
    },
    Message(Vec<u8>),
    Create {
        kind: u8,
        title: Vec<u8>,
        filter: u8,
    },
    Leave(u16),
    Start,
    Waiting(bool),
    Rejoin(u32),
    Manager {
        action: u32,
        target: u32,
        party: u32,
    },
    Rename(Vec<u8>),
    Info {
        part: u8,
        id: u32,
    },
}

fn text_valid(bytes: &[u8], max: usize) -> Option<()> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .ok()?
        .decode_nonblank_text(bytes, max)
        .ok()
        .map(|_| ())
}

fn title_and_options(body: &[u8]) -> Option<(&[u8], &[u8])> {
    let len = u32::from_le_bytes(body.get(1..5)?.try_into().ok()?) as usize;
    let (title, options) = body.get(5..)?.split_at_checked(len)?;
    text_valid(title, MAX_TITLE)?;
    Some((title, options))
}

/// Accept complete logical bodies only. 8 is the observed unbound type from
/// ordinary-channel Hiram. Only the host can bind it to a verified Anton map.
pub fn parse(op: u16, body: &[u8]) -> Option<Request> {
    let number = |offset: usize| {
        Some(u32::from_le_bytes(
            body.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    Some(match (op, body) {
        (650, [stage @ 0..=1]) => Request::Cost(*stage),
        (651, [action @ 0..=1, tail @ ..]) if tail.len() < 16 && tail.iter().all(|x| *x == 0) => {
            Request::Movie(*action)
        }
        (652, [kind @ 0..=1, card @ 0..=3]) => Request::Card {
            kind: *kind,
            card: *card,
        },
        (653, _) => Request::Behavior(body.try_into().ok()?),
        (654, [110, 0, 0, 0, _, _, _, _, op @ 0..=2]) if number(4)? <= 10_000 => Request::Symbol {
            value: number(4)?,
            op: *op,
        },
        (655, [_, .., _]) if body.len() <= 257 => Request::Message(body[..body.len() - 1].to_vec()),
        (656, [kind @ (0 | 1 | 8), ..]) => {
            let (title, tail) = title_and_options(body)?;
            let filter = match tail {
                [] => 7, // legacy no-options create
                [0, 0, 0, filter @ 1..=7] | [0, 0, 0, filter @ 1..=7, 0] => *filter,
                _ => return None,
            };
            Request::Create {
                kind: *kind,
                title: title.to_vec(),
                filter,
            }
        }
        (657, [lo, hi]) => Request::Leave(u16::from_le_bytes([*lo, *hi])),
        (658, []) => Request::Start,
        (659, [flag @ 0..=1, 0]) => Request::Waiting(*flag != 0),
        (660, [_, _, _, _]) if number(0)? != 0 => Request::Rejoin(number(0)?),
        (661, _) if body.len() == 12 => Request::Manager {
            action: number(0)?,
            target: number(4)?,
            party: number(8)?,
        },
        (662, [0, ..]) => {
            let (name, tail) = title_and_options(body)?;
            if !matches!(tail, [] | [0..=7]) {
                return None;
            }
            Request::Rename(name.to_vec())
        }
        (1353, [part @ 0..=2, _, _, _, _]) => Request::Info {
            part: *part,
            id: number(1)?,
        },
        _ => return None,
    })
}

fn command(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 1,
        opcode,
        body,
        compressed: false,
    }
}
pub fn notice(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
/// CN100 auto party after N581, not an ordinary create request.
pub fn confirms_solo(body: &[u8]) -> bool {
    body == b"\0\0\x09\0\0\0Party : 1\x04\xff\xff\xff\xff\x05\0\0\0\0\0\0\x07"
}
pub fn selector(raid: &dof100_domain::anton86::AntonRaid) -> Vec<EntryPacket> {
    let mut permissions = vec![0, 0];
    let mut count = 0u16;
    for (id, state) in raid.dungeons() {
        if state == 0 {
            permissions.extend(u32::from(id).to_le_bytes());
            permissions.push(1);
            count += 1;
        }
    }
    permissions[..2].copy_from_slice(&count.to_le_bytes());
    vec![
        command(15, vec![1, 0]),
        notice(5, permissions),
        notice(27, vec![0; 47]),
    ]
}
pub fn ack(op: u16) -> EntryPacket {
    command(op, if op == 657 { vec![1, 0] } else { vec![1] })
}
pub fn fail(op: u16) -> EntryPacket {
    if op == 16 {
        command(16, vec![0, 4, 0, 0])
    } else if op == 1353 {
        info(None, 0, 0)
    } else {
        command(op, vec![0, 20, 0])
    }
}
fn put_text(body: &mut Vec<u8>, text: &[u8]) {
    body.extend((text.len() as u32).to_le_bytes());
    body.extend(text);
}

#[derive(Clone, Debug)]
pub struct Member {
    id: u16,
    name: Vec<u8>,
    job: u8,
    grow: u8,
    squad: u8,
    slot: u8,
    clears: u8,
}
impl Member {
    pub fn new(id: u16, name: &str, job: u8, grow: u8) -> Option<Self> {
        if id == 0 {
            return None;
        }
        let name = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
            .ok()?
            .encode_text(name)
            .ok()?;
        text_valid(&name, MAX_NAME)?;
        Some(Self {
            id,
            name,
            job,
            grow,
            squad: 0,
            slot: 0,
            clears: 0,
        })
    }

    fn seat(&self, body: &mut Vec<u8>) {
        let begin = body.len();
        body.extend(self.id.to_le_bytes());
        body.push(0);
        put_text(body, &self.name);
        body.extend([self.job, self.grow, self.squad, self.slot]);
        body.extend([0; 6]);
        body.push(self.clears);
        body.extend([0; 6]);
        // Membership of an attack force does not imply squad assignment.
        body.extend(u32::from(self.squad != 0 && self.slot == 0).to_le_bytes());
        body.extend([0; 42]);
        debug_assert_eq!(body.len() - begin, 70 + self.name.len());
    }
}

#[derive(Clone, Debug)]
pub struct Raid {
    pub luke: bool,
    anton_revival: bool,
    pub id: u32,
    pub state: u8,
    pub phase: u8,
    title: Vec<u8>,
    filter: u8,
    members: Vec<Member>,
}

impl Raid {
    /// N1 group / line bytes, followed by the selected actor's local number.
    pub fn new(group: u8, line: u8, title: Vec<u8>, filter: u8, leader: Member) -> Option<Self> {
        if !(1..=7).contains(&filter) {
            return None;
        }
        text_valid(&title, MAX_TITLE)?;
        let id = u32::from(group) << 24 | u32::from(line) << 16 | u32::from(leader.id);
        Some(Self {
            id,
            luke: false,
            anton_revival: false,
            state: 0,
            phase: 0,
            title,
            filter,
            members: vec![leader],
        })
    }

    /// CN100's ordinary-line Anton NPC sends CREATE_RAID type 8. Like
    /// FreshRoot, retain it for the UI on every listing/refresh. The server
    /// lobby remains authoritative; a Luke NPC may also submit type zero.
    pub fn bind_lobby(&mut self, luke: bool, requested: u8) {
        self.luke = luke;
        self.anton_revival = !luke && requested == 8;
    }

    pub fn rename(&mut self, title: Vec<u8>) -> Option<()> {
        text_valid(&title, MAX_TITLE)?;
        self.title = title;
        Some(())
    }

    /// Project only a host-confirmed roster, always led by the founder.
    pub fn set_members(&mut self, members: Vec<Member>) -> Option<()> {
        if members.len() > 20
            || members.first()?.id != self.members[0].id
            || members
                .iter()
                .enumerate()
                .any(|(i, m)| members[..i].iter().any(|n| n.id == m.id))
        {
            return None;
        }
        self.members = members;
        Some(())
    }

    pub fn assign(&mut self, id: u16, squad: u8, slot: u8) -> Option<()> {
        if squad > 5
            || slot > 3
            || (squad == 0 && slot != 0)
            || (squad != 0
                && self
                    .members
                    .iter()
                    .any(|m| m.id != id && m.squad == squad && m.slot == slot))
        {
            return None;
        }
        let m = self.members.iter_mut().find(|m| m.id == id)?;
        m.squad = squad;
        m.slot = slot;
        Some(())
    }

    pub fn solo_leader(&self, id: u16) -> bool {
        matches!(self.members.as_slice(), [m] if m.id == id && m.squad == 1 && m.slot == 0)
    }
    pub fn set_clears(&mut self, id: u16, clears: u8) -> Option<()> {
        self.members.iter_mut().find(|m| m.id == id)?.clears = clears;
        Some(())
    }

    fn listing(&self, body: &mut Vec<u8>) {
        body.extend(self.id.to_le_bytes());
        put_text(body, &self.title);
        // Bind the type to the admitted lobby, never to the requested title.
        let phase = if self.state == 0 { u8::MAX } else { self.phase };
        let kind = if self.anton_revival {
            8
        } else {
            u8::from(self.luke)
        };
        body.extend([kind, self.state, phase]);
        body.extend([0; 4]);
        let mut flags = [0; 12];
        flags[8] = self.filter;
        body.extend(flags);
        self.members[0].seat(body);
    }

    fn seats(&self, body: &mut Vec<u8>) {
        body.push(self.members.len() as u8);
        for member in &self.members {
            member.seat(body);
        }
    }

    fn change(&self, kind: u32) -> EntryPacket {
        let mut body = self.id.to_le_bytes().to_vec();
        body.extend(kind.to_le_bytes());
        if kind == 0 || kind == 2 {
            self.listing(&mut body);
        }
        if kind == 0 || kind == 3 {
            self.seats(&mut body);
        }
        notice(578, body)
    }

    pub fn modify(&self, create: bool) -> EntryPacket {
        self.change(if create { 0 } else { 2 })
    }
    pub fn removed(&self) -> EntryPacket {
        self.change(1)
    }
    pub fn roster(&self) -> EntryPacket {
        self.change(3)
    }
    pub fn state_packet(&self) -> EntryPacket {
        notice(574, vec![self.state, self.phase])
    }
    pub fn created(&self) -> Vec<EntryPacket> {
        let mut body = vec![1];
        body.extend(self.id.to_le_bytes());
        vec![
            directory(Some(self)),
            self.modify(false),
            self.roster(),
            command(656, body),
        ]
    }

    pub fn entry_cost(&self, ready: bool, tickets: u16) -> EntryPacket {
        let mut body = 1u32.to_le_bytes().to_vec();
        body.extend(self.members[0].id.to_le_bytes());
        body.push(u8::from(ready));
        body.extend(tickets.to_le_bytes());
        notice(585, body)
    }

    /// One player's confirmed award. No draw or inventory mutation here.
    pub fn reward(&self, kind: u8, card: u8, loot: Option<(u8, u32, u16)>) -> EntryPacket {
        let member = &self.members[0];
        let mut body = vec![kind, 1];
        body.extend(member.id.to_le_bytes());
        body.push(card);
        put_text(&mut body, &member.name);
        body.push(member.job);
        if let Some((flags, item, count)) = loot.filter(|&(_, item, count)| item != 0 && count != 0)
        {
            body.extend([1, flags]);
            body.extend(item.to_le_bytes());
            body.extend(count.to_le_bytes());
            body.extend([0; 9]);
        } else {
            body.push(0);
        }
        notice(587, body)
    }
}

/// Visibility is decided by the caller before serializing any roster.
pub fn directory(raid: Option<&Raid>) -> EntryPacket {
    let mut body = u32::from(raid.is_some()).to_le_bytes().to_vec();
    if let Some(r) = raid {
        r.listing(&mut body);
        body.push(0);
    }
    notice(577, body)
}

pub fn info(raid: Option<&Raid>, part: u8, id: u32) -> EntryPacket {
    let found = raid.filter(|r| part <= 2 && id != 0 && id == r.id);
    let mut body = if found.is_some() {
        vec![1]
    } else {
        vec![0, 21, 0]
    };
    body.push(part);
    body.extend(id.to_le_bytes());
    if let Some(r) = found {
        if part != 1 {
            r.listing(&mut body);
        }
        if part != 0 {
            r.seats(&mut body);
        }
    }
    command(1353, body)
}

pub fn participation(dungeon: u32, entered: bool, id: u16) -> EntryPacket {
    let mut body = vec![1];
    body.extend(dungeon.to_le_bytes());
    body.extend([u8::from(entered), 1]);
    body.extend(id.to_le_bytes());
    notice(571, body)
}

pub fn symbols(values: &[(u32, u32)]) -> EntryPacket {
    let mut rows = values.to_vec();
    rows.sort_unstable_by_key(|r| r.0);
    let mut body = vec![u8::try_from(rows.len()).expect("Anton domain symbols fit a byte")];
    for (k, v) in rows {
        body.extend(k.to_le_bytes());
        body.extend(v.to_le_bytes());
    }
    notice(570, body)
}

pub fn dungeons(values: &[(u32, u8)], hatchery: u32) -> EntryPacket {
    let mut rows = values.to_vec();
    rows.sort_unstable_by_key(|r| r.0);
    let mut body = vec![
        0,
        u8::try_from(rows.len()).expect("Anton domain has fourteen dungeons"),
    ];
    for (k, v) in rows {
        body.extend(k.to_le_bytes());
        body.push(v);
    }
    body.extend(hatchery.to_le_bytes());
    notice(572, body)
}

pub fn timer(kind: u8, dungeon: u32, due: u32, now: u32) -> EntryPacket {
    let mut body = vec![kind];
    body.extend(dungeon.to_le_bytes());
    body.extend(due.to_le_bytes());
    body.extend(due.saturating_sub(now).to_le_bytes());
    notice(583, body)
}
pub fn remaining(kind: u8, seconds: u32) -> EntryPacket {
    let mut body = vec![kind];
    body.extend(seconds.to_le_bytes());
    notice(584, body)
}
pub fn result(phase: u8, seconds: u32, deaths: u16) -> EntryPacket {
    let mut body = vec![0, phase];
    body.extend(seconds.to_le_bytes());
    body.extend(deaths.to_le_bytes());
    body.extend([
        match deaths {
            0..=1 => 2,
            2..=5 => 3,
            6..=9 => 4,
            _ => 5,
        },
        0,
    ]);
    notice(588, body)
}

impl Raid {
    /// Project the current server-owned run. Only report settled rewards after
    /// movie acknowledgement, separately via result() and reward().
    pub fn project(
        &mut self,
        run: &dof100_domain::anton86::AntonRaid,
        now: u64,
        tickets: u16,
        paid: bool,
    ) -> Vec<EntryPacket> {
        use dof100_domain::anton86::AntonState;
        self.state = run.state() as u8;
        self.phase = run.phase();
        self.members[0].clears = u8::try_from(run.phase_clears()).unwrap_or(u8::MAX);
        let entries: Vec<_> = run
            .symbols()
            .map(|(k, v)| (u32::from(k), u32::from(v)))
            .collect();
        let rooms: Vec<_> = run.dungeons().map(|(k, v)| (u32::from(k), v)).collect();
        let hatchery = if run.symbol(7) > 0 {
            u32::from(run.symbol(8))
        } else {
            0
        };
        let mut packets = vec![
            self.modify(false),
            self.state_packet(),
            symbols(&entries),
            dungeons(&rooms, hatchery),
            self.entry_cost(paid || tickets > 0, tickets),
        ];
        if matches!(
            run.state(),
            AntonState::Preparing | AntonState::Fighting | AntonState::Intermission
        ) {
            let seconds = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
            let due = seconds(run.deadline());
            let now = seconds(now);
            packets.push(timer(0, 0, due, now));
            packets.push(remaining(0, due.saturating_sub(now)));
            for (kind, dungeon, end) in run.timers().filter(|(k, _, _)| *k != 4) {
                packets.push(timer(kind, u32::from(dungeon), seconds(end), now));
            }
        }
        packets
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn auto_party_confirmation_and_movie_actions() {
        let mut req = *b"\0\0\x09\0\0\0Party : 1\x04\xff\xff\xff\xff\x05\0\0\0\0\0\0\x07";
        assert!(super::confirms_solo(&req));
        assert!(!super::confirms_solo(&req[..27]));
        req[14] = b'2';
        assert!(!super::confirms_solo(&req));
        assert_eq!(super::parse(651, &[0; 16]), Some(super::Request::Movie(0)));
        assert_eq!(super::parse(651, &[1, 0]), Some(super::Request::Movie(1)));
        for b in [&[1, 2][..], &[2], &[0; 17], &[]] {
            assert!(super::parse(651, b).is_none());
        }
    }
    #[test]
    fn selector_respects_open_state_and_aborted_visit() {
        let mut raid = dof100_domain::anton86::AntonRaid::default();
        raid.prepare(0).unwrap();
        raid.tick(3);
        assert!(raid.enter(219, 3).is_err());
        let visit = raid.enter(210, 3).unwrap();
        assert!(raid.enter(210, 4).is_err());
        raid.abort(visit, 4).unwrap();
        assert!(raid.enter(210, 5).is_ok());
    }
    #[test]
    fn selector_reports_only_current_open_maps() {
        let mut raid = dof100_domain::anton86::AntonRaid::default();
        raid.prepare(0).unwrap();
        assert!(raid.tick(3));
        let frames = super::selector(&raid);
        assert_eq!(
            frames
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(1, 15), (0, 5), (0, 27)]
        );
        assert_eq!(frames[0].body, [1, 0]);
        assert_eq!(frames[1].body, [1, 0, 210, 0, 0, 0, 1]);
        assert_eq!(frames[2].body, [0; 47]);
    }
    use super::*;

    fn raid() -> Raid {
        let leader = Member::new(1, "山脉回归", 0, 3).unwrap();
        Raid::new(99, 12, b"8601".to_vec(), 7, leader).unwrap()
    }

    #[test]
    fn parsed_create_preserves_context_and_checks_boundaries() {
        let mut body = vec![8, 4, 0, 0, 0, b'8', b'6', b'0', b'1', 0, 0, 0, 7];
        assert_eq!(
            parse(656, &body),
            Some(Request::Create {
                kind: 8,
                title: b"8601".to_vec(),
                filter: 7
            })
        );
        assert!(parse(656, &body[..9]).is_some());
        for len in (0..9).chain(10..13) {
            assert_eq!(parse(656, &body[..len]), None);
        }
        body[0] = 1;
        assert!(matches!(
            parse(656, &body),
            Some(Request::Create { kind: 1, .. })
        ));
        body[0] = 2;
        assert!(parse(656, &body).is_none());
        body[0] = 0;
        assert!(parse(656, &body).is_some());
        for idx in 9..12 {
            body[idx] = 1;
            assert!(parse(656, &body).is_none());
            body[idx] = 0;
        }
        body[12] = 8;
        assert!(parse(656, &body).is_none());
        body[12] = 7;
        body[1..5].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(656, &body).is_none());
        assert!(parse(656, &[0, 1, 0, 0, 0, 0xff]).is_none());
        assert!(parse(656, &[0, 1, 0, 0, 0, b' ']).is_none());
        assert!(Member::new(0, "Zero", 0, 0).is_none());
        assert!(Member::new(1, &"安".repeat(16), 0, 0).is_none());
    }

    #[test]
    fn starter86_recruiting_and_refresh_retain_anton_revival_kind() {
        for (luke, requested, expected) in
            [(false, 8, 8), (false, 0, 0), (true, 0, 1), (true, 8, 1)]
        {
            let mut r = raid();
            r.bind_lobby(luke, requested);
            let frames = r.created();
            assert_eq!(frames[0].body[16], expected);
            assert_eq!(frames[1].body[20], expected);
            assert_eq!(r.modify(false).body[20], expected);
        }
    }

    #[test]
    fn roster_is_consistent_between_directory_changes_and_inspect() {
        let r = raid();
        let frames = r.created();
        assert_eq!(
            frames
                .iter()
                .map(|p| (p.class, p.opcode, p.body.len()))
                .collect::<Vec<_>>(),
            [(0, 577, 114), (0, 578, 117), (0, 578, 87), (1, 656, 5)]
        );
        assert_eq!(frames[3].body, [1, 1, 0, 12, 99]);
        assert_eq!(&frames[1].body[..8], &[1, 0, 12, 99, 2, 0, 0, 0]);
        assert_eq!(&frames[2].body[..9], &[1, 0, 12, 99, 3, 0, 0, 0, 1]);
        let listing = &frames[0].body[4..113];
        assert_eq!(frames[0].body[113], 0);
        assert_eq!(&listing[12..15], &[0, 0, 255]);
        assert_eq!(&listing[19..31], &[0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0]);
        assert_eq!(&frames[1].body[8..], listing);
        assert_eq!(&frames[2].body[9..], &listing[31..]);
        let seat = &listing[31..];
        assert_eq!(&seat[..7], &[1, 0, 0, 8, 0, 0, 0]);
        assert_eq!(
            &seat[7..15],
            &[0xc9, 0xbd, 0xc2, 0xf6, 0xbb, 0xd8, 0xb9, 0xe9]
        );
        assert_eq!(&seat[15..19], &[0, 3, 0, 0]);
        assert!(seat[19..].iter().all(|v| *v == 0));
        assert_eq!(r.modify(true).body.len(), 196);
        for (part, n) in [(0, 115), (1, 85), (2, 194)] {
            let response = info(Some(&r), part, r.id);
            assert_eq!(response.body.len(), n);
            assert_eq!(&response.body[..6], &[1, part, 1, 0, 12, 99]);
            if part != 1 {
                assert_eq!(&response.body[6..115], listing);
            }
            if part != 0 {
                assert_eq!(&response.body[n - 79..], &frames[2].body[8..]);
            }
        }
        assert_eq!(info(Some(&r), 1, 123).body, [0, 21, 0, 1, 123, 0, 0, 0]);
        assert_eq!(info(None, 2, r.id).body, [0, 21, 0, 2, 1, 0, 12, 99]);
        assert_eq!(directory(None).body, [0; 4]);
        assert_eq!(r.removed().body, [1, 0, 12, 99, 1, 0, 0, 0]);
    }

    #[test]
    fn leader_slot_is_independent_of_membership() {
        let mut r = raid();
        let first = r.members[0].clone();
        let second = Member::new(2, "B", 0, 1).unwrap();
        assert!(r.set_members(vec![second.clone(), first.clone()]).is_none());
        assert!(r.set_members(vec![first.clone(), first.clone()]).is_none());
        r.set_members(vec![first, second]).unwrap();
        r.assign(1, 1, 0).unwrap();
        assert!(r.assign(2, 1, 0).is_none());
        r.assign(2, 1, 1).unwrap();
        r.set_clears(1, 3).unwrap();
        let roster = r.roster().body;
        assert_eq!(roster[8], 2);
        let lead = &roster[9..87];
        assert_eq!(&lead[17..19], &[1, 0]);
        assert_eq!(lead[25], 3);
        assert_eq!(&lead[32..36], &[1, 0, 0, 0]);
        let other = &roster[87..];
        assert_eq!(&other[10..12], &[1, 1]);
        assert_eq!(&other[25..29], &[0, 0, 0, 0]);
    }

    #[test]
    fn strict_commands_have_no_unsolicited_tail() {
        assert_eq!(parse(658, &[]), Some(Request::Start));
        assert_eq!(parse(658, &[0]), None);
        assert_eq!(parse(657, &[0x34, 0x12]), Some(Request::Leave(0x1234)));
        assert_eq!(
            parse(652, &[1, 3]),
            Some(Request::Card { kind: 1, card: 3 })
        );
        assert_eq!(parse(652, &[0, 4]), None);
        assert_eq!(
            parse(654, &[110, 0, 0, 0, 16, 39, 0, 0, 2]),
            Some(Request::Symbol {
                value: 10000,
                op: 2
            })
        );
        assert_eq!(parse(654, &[110, 0, 0, 0, 17, 39, 0, 0, 2]), None);
        assert_eq!(parse(654, &[110, 0, 0, 0, 12, 0, 0, 0, 3]), None);
        assert_eq!(
            parse(1353, &[1, 1, 0, 12, 99]),
            Some(Request::Info {
                part: 1,
                id: 0x630c_0001
            })
        );
        assert_eq!(parse(1353, &[3, 1, 0, 12, 99]), None);
        assert_eq!(parse(1353, &[1, 1, 0, 12]), None);
        assert_eq!(parse(1353, &[1, 1, 0, 12, 99, 1]), None);
        assert_eq!(ack(657).body, [1, 0]);
        assert_eq!(fail(658).body, [0, 20, 0]);
    }

    #[test]
    fn project_uses_server_clock_and_raid_state() {
        let mut r = raid();
        let mut run = dof100_domain::anton86::AntonRaid::default();
        run.prepare(1000).unwrap();
        let prep = r.project(&run, 1001, 0, true);
        assert_eq!(
            prep.iter().map(|p| p.opcode).collect::<Vec<_>>(),
            [578, 574, 570, 572, 585, 583, 584]
        );
        assert_eq!(prep[1].body, [1, 0]);
        assert_eq!(prep[4].body, [1, 0, 0, 0, 1, 0, 1, 0, 0]);
        assert_eq!(prep[6].body, [0, 2, 0, 0, 0]);
        run.tick(1003);
        let combat = r.project(&run, 1003, 0, true);
        assert_eq!(combat[1].body, [2, 0]);
        assert_eq!(&combat[3].body[..7], &[0, 14, 210, 0, 0, 0, 0]);
        assert_eq!(combat[3].body.len(), 76);
        assert_eq!(timer(1, 210, 99, 100).body[9..], [0; 4]);
        assert_eq!(
            participation(210, true, 1).body,
            [1, 210, 0, 0, 0, 1, 1, 1, 0]
        );
        assert_eq!(r.reward(0, 0, None).body.len(), 19);
        let loot = r.reward(1, 2, Some((0, 123, 6)));
        assert_eq!(loot.body.len(), 35);
        assert_eq!(&loot.body[18..26], &[1, 0, 123, 0, 0, 0, 6, 0]);
        assert_eq!(result(1, 90, 6).body, [0, 1, 90, 0, 0, 0, 6, 0, 4, 0]);
    }
}
