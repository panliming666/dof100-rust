//! Fixed ordinary A105 owned ship route, no live authority or RNG.
//! Actual original #765, fixed fd72; current known A112 Won5 only.
use super::*;
#[derive(Clone, Copy)]
enum Step {
    Move(i32, i32),
    Fight(i32, i32),
    Dock(i32, i32, i32, i32),
    Reform,
    Depart,
    Cross,
    Buy,
}
const ROUTE: [Step; 23] = [
    Step::Move(19, 126),
    Step::Fight(19, 126),
    Step::Move(19, 377),
    Step::Fight(19, 377),
    Step::Move(19, 517),
    Step::Fight(19, 517),
    Step::Move(19, 257),
    Step::Dock(19, 257, 301, 328),
    Step::Reform,
    Step::Depart,
    Step::Move(19, 540),
    Step::Fight(19, 540),
    Step::Move(19, 17),
    Step::Cross,
    Step::Move(15, 163),
    Step::Fight(15, 163),
    Step::Move(15, 295),
    Step::Fight(15, 295),
    Step::Move(15, 712),
    Step::Fight(15, 712),
    Step::Move(15, 793),
    Step::Dock(15, 793, 302, 795),
    Step::Buy,
];
impl Step {
    fn metadata(self) -> (Vec<i32>, &'static [u16], Vec<i32>) {
        match self {
            Self::Move(_, cell) => (vec![2557, 21, cell % 35, cell / 35], &[2075], vec![]),
            Self::Fight(_, cell) => (
                vec![2557, 9, 108, cell % 35, cell / 35],
                &[2076, 2074],
                vec![1, 250, 0, 0],
            ),
            Self::Dock(_, cell, port, _) => (
                vec![2557, 16, port, cell % 35, cell / 35],
                &[2072],
                vec![port, 1],
            ),
            Self::Reform => (vec![2557, 4, 0, -1, -1, -1, -1], &[2075], vec![]),
            Self::Depart => (vec![2557, 13], &[2072], vec![0]),
            Self::Cross => (vec![2557, 14, 4, 2, 17, 23], &[2074], vec![]),
            Self::Buy => (vec![2557, 2, 202], &[2073], vec![]),
        }
    }
}
struct Image {
    doc: Value,
    panel: [u8; AIRSHIP_BODY_LEN],
    wins: i32,
    spent: i32,
}
impl Image {
    fn new(owner: &str, day: i32, market: i32, sites: &Sites) -> Result<Self, StoreError> {
        Ok(Self {
            doc: exact_document(owner, day, sites, BattleStage::Won5)?,
            panel: stage_panel(market, sites, BattleStage::Won5),
            wins: 1,
            spent: 3,
        })
    }
    fn fields(&self, owner: &str, key: &str) -> Result<i32, StoreError> {
        self.doc["Festivals"][owner]["Air2557"][key]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)
    }
    fn point(&mut self, map: i32, cell: i32) -> Result<(), StoreError> {
        let row = match map {
            19 => 3,
            15 => 2,
            _ => return Err(invalid()),
        };
        put(&mut self.panel, 0x10, 4);
        put(&mut self.panel, 0x14, row);
        put(&mut self.panel, 0x18, cell % 35);
        put(&mut self.panel, 0x1c, cell / 35);
        Ok(())
    }
    fn mission(&mut self, owner: &str, id: usize, n: i32, daily: bool, goal: i32) {
        self.doc["Festivals"][owner]["Ship"][if daily { "Today" } else { "Total" }]
            [id.to_string()] = json!(n);
        put(&mut self.panel, 0x4d0 + 15 * (id - 1) + 4, n);
        self.panel[0x4d0 + 15 * (id - 1) + 13] = u8::from(n >= goal);
    }
    fn side_rev(&mut self, owner: &str, n: i64) -> Result<(), StoreError> {
        let side = &mut self.doc["Festivals"][owner]["Ship"];
        let r = side["Revision"]
            .as_i64()
            .and_then(|v| v.checked_add(n))
            .ok_or_else(invalid)?;
        side["Revision"] = json!(r);
        Ok(())
    }
    fn endurance_fact(&mut self, owner: &str, day: i32, n: i32) -> Result<(), StoreError> {
        self.spent = self.spent.checked_add(n).ok_or_else(invalid)?;
        self.side_rev(owner, 1)?;
        self.doc["Festivals"][owner]["Ship"]["EnduranceDay"] = json!(day);
        let spent = self.spent;
        self.mission(owner, 2, spent.min(5), true, 5);
        self.mission(owner, 3, spent.min(20), true, 20);
        self.mission(owner, 4, spent.min(30), true, 30);
        self.mission(
            owner,
            7,
            1 + (if spent >= 5 { 1 } else { 0 })
                + (if spent >= 20 { 1 } else { 0 })
                + (if spent >= 30 { 1 } else { 0 }),
            true,
            6,
        );
        Ok(())
    }
    fn fleet(&mut self, owner: &str) -> &mut Value {
        &mut self.doc["Festivals"][owner]["Air2557"]
    }
    fn apply(&mut self, owner: &str, day: i32, step: Step) -> Result<(), StoreError> {
        let version = self
            .fields(owner, "Version")?
            .checked_add(1)
            .ok_or_else(invalid)?;
        match step {
            Step::Move(map, cell) => {
                if self.fields(owner, "Map")? != map || self.fields(owner, "Port")? != 0 {
                    return Err(invalid());
                }
                self.fleet(owner)["Cell"] = json!(cell);
                self.point(map, cell)?;
            }
            Step::Fight(map, cell) => {
                if self.fields(owner, "Map")? != map
                    || self.fields(owner, "Cell")? != cell
                    || self.fields(owner, "Port")? != 0
                    || self.wins >= 8
                {
                    return Err(invalid());
                }
                let end = self
                    .fields(owner, "Endurance")?
                    .checked_sub(3)
                    .filter(|v| *v >= 0)
                    .ok_or_else(invalid)?;
                let silver = self
                    .fields(owner, "Silver")?
                    .checked_add(250)
                    .ok_or_else(invalid)?;
                let key = map * 1000 + cell;
                let collected = self.fleet(owner)["Collected"]
                    .as_array_mut()
                    .ok_or_else(invalid)?;
                if collected.contains(&json!(key)) {
                    return Err(invalid());
                }
                collected.push(json!(key));
                self.wins += 1;
                self.fleet(owner)["Endurance"] = json!(end);
                self.fleet(owner)["Silver"] = json!(silver);
                put(&mut self.panel, 0x38, end);
                put(&mut self.panel, 0x2c, silver);
                self.endurance_fact(owner, day, 3)?;
                self.side_rev(owner, 2)?;
                let wins = self.wins;
                self.mission(owner, 23, wins, false, 45);
                self.mission(owner, 24, wins, false, 95);
                let row = if map == 19 { 3 } else { 2 };
                for (i, v) in [4, row, cell % 35, cell / 35, 108].into_iter().enumerate() {
                    put(
                        &mut self.panel,
                        0x8c0 + 20 * ((wins - 1) as usize) + 4 * i,
                        v,
                    );
                }
            }
            Step::Dock(map, cell, port, spawn) => {
                if self.fields(owner, "Map")? != map
                    || self.fields(owner, "Cell")? != cell
                    || self.fields(owner, "Port")? != 0
                {
                    return Err(invalid());
                }
                self.fleet(owner)["Port"] = json!(port);
                self.fleet(owner)["Home"] = json!(port);
                self.fleet(owner)["Cell"] = json!(spawn);
                put(&mut self.panel, 4, 1);
                put(&mut self.panel, 8, port);
                put(&mut self.panel, 12, port);
                self.point(map, spawn)?;
                if port == 302 {
                    let visited = self.fleet(owner)["Visited"]
                        .as_array_mut()
                        .ok_or_else(invalid)?;
                    if visited.contains(&json!(port)) {
                        return Err(invalid());
                    }
                    visited.push(json!(port));
                    self.doc["Festivals"][owner]["Ship"]["FoundCities"]
                        .as_array_mut()
                        .ok_or_else(invalid)?
                        .push(json!(port));
                    self.side_rev(owner, 1)?;
                    self.mission(owner, 29, 1, false, 3);
                    self.mission(owner, 30, 1, false, 6);
                    self.panel[0x890 + 6 * ((port - 301) as usize) + 4] = 1;
                }
            }
            Step::Reform => {
                if self.fields(owner, "Port")? != 301
                    || self.fields(owner, "Formations")? != 1
                    || self.fleet(owner)["Using"] != json!([1])
                {
                    return Err(invalid());
                }
                self.fleet(owner)["Formations"] = json!(0);
                self.fleet(owner)["Endurance"] = json!(13);
                put(&mut self.panel, 0x28, 0);
                put(&mut self.panel, 0x38, 13);
            }
            Step::Depart => {
                if self.fields(owner, "Port")? != 301 || self.fields(owner, "Endurance")? != 13 {
                    return Err(invalid());
                }
                self.fleet(owner)["Port"] = json!(0);
                self.fleet(owner)["Cell"] = json!(328);
                put(&mut self.panel, 4, 0);
                self.point(19, 328)?;
            }
            Step::Cross => {
                if self.fields(owner, "Map")? != 19
                    || self.fields(owner, "Cell")? != 17
                    || self.fields(owner, "Port")? != 0
                {
                    return Err(invalid());
                }
                let end = self
                    .fields(owner, "Endurance")?
                    .checked_sub(1)
                    .filter(|v| *v >= 0)
                    .ok_or_else(invalid)?;
                self.fleet(owner)["Map"] = json!(15);
                self.fleet(owner)["Cell"] = json!(822);
                self.fleet(owner)["Endurance"] = json!(end);
                self.point(15, 822)?;
                put(&mut self.panel, 0x38, end);
                self.endurance_fact(owner, day, 1)?;
            }
            Step::Buy => {
                if self.fields(owner, "Port")? != 302
                    || self.fields(owner, "Silver")? != 3000
                    || self.fields(owner, "NextNumber")? != 2
                    || self.wins != 8
                    || self.spent != 25
                    || self.fleet(owner)["Ships"]
                        .as_array()
                        .is_none_or(|v| v.len() != 1)
                {
                    return Err(invalid());
                }
                self.fleet(owner)["Silver"] = json!(0);
                self.fleet(owner)["NextNumber"] = json!(3);
                self.fleet(owner)["Ships"]
                    .as_array_mut()
                    .ok_or_else(invalid)?
                    .push(json!({"Number":2,"Model":202,"Level":1}));
                put(&mut self.panel, 0x2c, 0);
                put(&mut self.panel, 0x58 + 12, 202);
            }
        }
        self.fleet(owner)["Version"] = json!(version);
        Ok(())
    }
    fn sections(&self, ops: &[u16]) -> Result<Vec<(u16, Vec<u8>)>, StoreError> {
        ops.iter()
            .copied()
            .map(|op| {
                Ok((
                    op,
                    match op {
                        2072 => self.panel.to_vec(),
                        2073 => self.panel[..0xd0].to_vec(),
                        2074 => [&self.panel[..0x44], &self.panel[0x4d0..0x890]].concat(),
                        2075 => section(&self.panel),
                        2076 => [
                            &self.panel[..0x44],
                            &self.panel[0x890..],
                            &self.panel[0xd0..0x4d0],
                        ]
                        .concat(),
                        _ => return Err(invalid()),
                    },
                ))
            })
            .collect()
    }
}
pub(crate) fn expected_ship_build(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    index: usize,
    request: &[u8],
) -> Result<Option<ExpectedBattle>, StoreError> {
    let Some(step) = ROUTE.get(index).copied() else {
        return Ok(None);
    };
    let (values, ops, ack_values) = step.metadata();
    if !exact_request(request, &values) {
        return Ok(None);
    }
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let mut image = Image::new(&role.account_id, day, market, &sites)?;
    for previous in ROUTE[..index].iter().copied() {
        image.apply(&role.account_id, day, previous)?;
    }
    let Some(actual) = saved.document.as_ref() else {
        return Ok(None);
    };
    if &image.doc != actual {
        return Ok(None);
    }
    let Some(next) = saved.revision.checked_add(1) else {
        return Ok(None);
    };
    image.doc = actual.clone();
    image.apply(&role.account_id, day, step)?;
    let sections = image.sections(ops)?;
    Ok(Some(ExpectedBattle {
        next_document: Some((next, image.doc)),
        sections,
        ack_body: ack(values[1], &ack_values),
    }))
}
pub(crate) fn retained_ship_build_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let mut image = Image::new(&role.account_id, day, market, &sites)?;
    for step in ROUTE {
        image.apply(&role.account_id, day, step)?;
    }
    Ok((saved.document.as_ref() == Some(&image.doc)).then(|| image.panel.to_vec()))
}

pub(crate) fn step_opcode(index: usize, body: &[u8]) -> Option<u16> {
    let (values, ops, _) = ROUTE.get(index).copied()?.metadata();
    exact_request(body, &values).then(|| ops[0])
}
pub(crate) fn route_request(body: &[u8]) -> bool {
    (0..ROUTE.len()).any(|i| step_opcode(i, body).is_some())
}
pub(crate) fn more(index: usize) -> bool {
    index.checked_add(1).is_some_and(|i| i < ROUTE.len())
}
pub(crate) fn exact_ship_build_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
    whole: &Value,
) -> bool {
    if raw != normalized
        || row.account_id.is_empty()
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()
            .as_ref()
            .is_none_or(|v| v.get("grow_type").and_then(Value::as_u64) != Some(1))
        || !(1..=253_402_300_799).contains(&now)
    {
        return false;
    }
    let Ok(day) = service_day(now) else {
        return false;
    };
    let Ok(anchor) = service_day(0) else {
        return false;
    };
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    let Ok(mut image) = Image::new(&row.account_id, day, (day - anchor).rem_euclid(49), &sites)
    else {
        return false;
    };
    for step in ROUTE {
        if image.apply(&row.account_id, day, step).is_err() {
            return false;
        }
    }
    &image.doc == whole && image.doc["Festivals"][row.account_id.as_str()] == *raw
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_source_eight_wins_then_first_owned_ship() {
        let row = CharacterRecord {
            id: 1,
            account_id: "pure_a105_fixture".into(),
            name: "fixture".into(),
            slot: 0,
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let now = 1_798_598_400;
        let day = service_day(now).unwrap();
        let sites = Sites {
            boxes: BOXES[..10].try_into().unwrap(),
            treasures: std::array::from_fn(|i| TREASURES[i][0]),
        };
        let mut doc = JourneyDocument {
            revision: 5,
            document: Some(
                exact_document(&row.account_id, day, &sites, BattleStage::Won5).unwrap(),
            ),
        };
        let mut final_dock = Vec::new();
        for (index, step) in ROUTE.iter().copied().enumerate() {
            let (values, ops, ack_values) = step.metadata();
            let request: Vec<u8> = values.iter().copied().flat_map(i32::to_le_bytes).collect();
            let mut extra = request.clone();
            extra.push(0);
            assert!(
                expected_ship_build(&row, &doc, now, index, &extra)
                    .unwrap()
                    .is_none()
            );
            assert!(
                expected_ship_build(&row, &doc, now + 86400, index, &request)
                    .unwrap()
                    .is_none()
            );
            let plan = expected_ship_build(&row, &doc, now, index, &request)
                .unwrap()
                .unwrap();
            assert!(
                plan.sections
                    .iter()
                    .map(|(id, _)| *id)
                    .eq(ops.iter().copied())
            );
            assert_eq!(plan.ack_body, ack(values[1], &ack_values));
            if index == 22 {
                final_dock = plan.sections[0].1.clone();
            }
            let (revision, next) = plan.next_document.unwrap();
            assert_eq!(revision, doc.revision + 1);
            doc = JourneyDocument {
                revision,
                document: Some(next),
            };
        }
        let own = &doc.document.as_ref().unwrap()["Festivals"][&row.account_id];
        assert_eq!(doc.revision, 28);
        assert_eq!(own["Air2557"]["Silver"], 0);
        assert_eq!(
            own["Air2557"]["Ships"],
            json!([{"Number":1,"Model":205,"Level":1},{"Number":2,"Model":202,"Level":1}])
        );
        assert_eq!(own["Ship"]["Revision"], 27);
        assert_eq!(
            own["Ship"]["Today"],
            json!({"1":1,"2":5,"3":20,"4":25,"7":3})
        );
        let panel = retained_ship_build_body(&row, &doc, now).unwrap().unwrap();
        assert_eq!(panel[..0xd0], final_dock);
        assert!(
            retained_ship_build_body(&row, &doc, now + 86400)
                .unwrap()
                .is_none()
        );
        let mut foreign = row.clone();
        foreign.account_id = "other".into();
        assert!(
            retained_ship_build_body(&foreign, &doc, now)
                .unwrap()
                .is_none()
        );
    }
}
