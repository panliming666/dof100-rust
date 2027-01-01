//! Fixed original #834 exact Lv20 post-reward archive observation.
//! Detached comparison only, not membership, authorization or a write plan.
use super::{OwnView, canonical_confirmed_lv2, expected_document, expected_mail, progressed};
use crate::{
    journey::service_day,
    store::{CharacterRecord, StoreError},
};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tier {
    First10,
    Second20,
}

impl Tier {
    pub(crate) fn from_observed_role(row: &CharacterRecord, revision: i64) -> Option<Self> {
        let state = row.state().ok()?;
        let original = row.level == 20 && state["exp"] == 1_219_958 && state["fatigue"] == 144;
        if !progressed(row)
            || row.job != 2
            || row.slot != 0
            || !(original || super::campaign_progress(row, &state))
        {
            return None;
        }
        match revision {
            5 => Some(Self::First10),
            6 => Some(Self::Second20),
            _ => None,
        }
    }
    pub(crate) fn count(self) -> usize {
        match self {
            Self::First10 => 2,
            Self::Second20 => 3,
        }
    }
    pub(crate) fn level(self) -> u8 {
        match self {
            Self::First10 => 10,
            Self::Second20 => 20,
        }
    }
    fn revision(self) -> i64 {
        match self {
            Self::First10 => 5,
            Self::Second20 => 6,
        }
    }
    pub(crate) fn expected_member(self, row: &CharacterRecord, registered: i64) -> Value {
        let mut member = canonical_confirmed_lv2(&row.account_id, row.id, registered);
        member["Revision"] = json!(self.revision());
        member["ClaimedLevelReward"] = json!(self.level());
        member
    }
    pub(crate) fn expected_archive(
        self,
        row: &CharacterRecord,
        registered: i64,
        stamps: &[(i64, i64)],
        now: i64,
    ) -> Result<Option<Value>, StoreError> {
        if stamps.len() != self.count() || registered <= 0 || registered > now {
            return Ok(None);
        }
        let day = service_day(now)?;
        if service_day(registered)? != day {
            return Ok(None);
        }
        let mut previous = registered;
        for &(created, expires) in stamps {
            let Some(expiry_base) = expires.checked_sub(30 * 86_400) else {
                return Ok(None);
            };
            if created < previous
                || expiry_base < created
                || expiry_base > now
                || service_day(created)? != day
                || service_day(expiry_base)? != day
            {
                return Ok(None);
            }
            previous = expiry_base;
        }
        let owner = &row.account_id;
        let mut doc = expected_document(owner, row.id, stamps[0].0, stamps[0].1);
        for (i, &(created, expires)) in stamps.iter().enumerate().skip(1) {
            let (level, item) = match i {
                1 => (10, 490025811),
                2 if self == Self::Second20 => (20, 490025814),
                _ => return Ok(None),
            };
            let mut mail = expected_mail(owner, row.id, created, expires);
            mail["Id"] = json!(i + 1);
            mail["Items"][0]["ItemId"] = json!(item);
            doc["Mails"]
                .as_array_mut()
                .expect("fixed comparison shape")
                .push(mail);
            doc["BladeSongDeliveries"][format!("{owner}/level/{level}")] = json!("");
        }
        doc["NextId"] = json!(self.count() + 1);
        Ok(Some(doc))
    }
}

/// Existing normal owner preconditions remain independent and unchanged.
/// This returns only recognition of the entire exact archive, never a
/// session, capability, reward plan, or permission to restore.
pub(crate) fn recognize(view: &OwnView<'_>, now: i64) -> Result<Option<Tier>, StoreError> {
    let Some(registered) = super::known_owner(view, now)? else {
        return Ok(None);
    };
    let Some(revision) = view.registration["Revision"].as_i64() else {
        return Ok(None);
    };
    let Some(tier) = Tier::from_observed_role(view.row, revision) else {
        return Ok(None);
    };
    if *view.registration != tier.expected_member(view.row, registered)
        || view.document.revision <= 0
    {
        return Ok(None);
    }
    let Some(document) = view.document.document.as_ref() else {
        return Ok(None);
    };
    let Some(mails) = document["Mails"]
        .as_array()
        .filter(|m| m.len() == tier.count())
    else {
        return Ok(None);
    };
    let Some(stamps) = mails
        .iter()
        .map(|mail| Some((mail["CreatedAt"].as_i64()?, mail["ExpiresAt"].as_i64()?)))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    Ok((tier
        .expected_archive(view.row, registered, &stamps, now)?
        .as_ref()
        == Some(document))
    .then_some(tier))
}

#[test]
fn detached_original_level20_archive_positive_and_negative_observations() {
    use crate::store::JourneyDocument;
    const NOW: i64 = 1_800_000_000;
    let row = CharacterRecord {
        id: 1,
        account_id: "detached_owner".into(),
        slot: 0,
        name: "detached".into(),
        level: 20,
        job: 2,
        favorite_slot: 0,
        other: Default::default(),
        state_json: json!({"level":20,"exp":1219958,"fatigue":144,"grow_type":1,
            "tutorial_finished":true,"cera":0,"accepted_quests":[],"completed_quests":[]})
        .to_string(),
    };
    let registered = NOW - 60;
    let stamps = [
        (NOW - 50, NOW - 50 + 30 * 86400),
        (NOW - 40, NOW - 40 + 30 * 86400),
        (NOW - 30, NOW - 30 + 30 * 86400),
    ];
    for tier in [Tier::First10, Tier::Second20] {
        let member = tier.expected_member(&row, registered);
        let archive = tier
            .expected_archive(&row, registered, &stamps[..tier.count()], NOW)
            .unwrap()
            .unwrap();
        let mut doc = JourneyDocument {
            revision: i64::try_from(tier.count()).unwrap(),
            document: Some(archive.clone()),
        };
        let check = |member: &Value, document: &JourneyDocument, current: bool| {
            recognize(
                &OwnView {
                    row: &row,
                    owner: &row.account_id,
                    world_revision: 19,
                    own_cera: 0,
                    registration: member,
                    document,
                    current_owner_verified: current,
                },
                NOW,
            )
            .unwrap()
        };
        assert_eq!(check(&member, &doc, true), Some(tier));
        assert!(check(&member, &doc, false).is_none());
        let mut wrong_member = member.clone();
        wrong_member["ClaimedLevelReward"] = json!(30);
        assert!(check(&wrong_member, &doc, true).is_none());
        for (key, bad) in [
            ("ToCharId", json!(2)),
            ("ToAccount", json!("foreign")),
            ("Claimed", json!(true)),
            ("ExpiresAt", json!(NOW - 1)),
        ] {
            let mut altered = archive.clone();
            altered["Mails"][1][key] = bad;
            doc.document = Some(altered);
            assert!(check(&member, &doc, true).is_none());
        }
        let mut missing = archive.clone();
        missing["BladeSongDeliveries"]
            .as_object_mut()
            .unwrap()
            .remove(&format!("{}/level/10", row.account_id));
        doc.document = Some(missing);
        assert!(check(&member, &doc, true).is_none());
    }
    let mut wrong = row.clone();
    wrong.level = 19;
    assert!(Tier::from_observed_role(&wrong, 5).is_none());
}
