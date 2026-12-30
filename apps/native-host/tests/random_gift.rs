use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    dark_remodel,
    ordinary3_combat::{DrawKind, LootRandom},
    random_gift,
    store::{CharacterRecord, StoreError},
};
use serde_json::Value;
use sha2::{Digest, Sha256};

struct Representatives {
    tickets: Vec<i64>,
    index: usize,
}
impl LootRandom for Representatives {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!(kind, DrawKind::NextMax);
        assert_eq!((min, max), (0, 2000));
        let ticket = *self
            .tickets
            .get(self.index)
            .ok_or(StoreError::InvalidRecord)?;
        self.index += 1;
        Ok(ticket)
    }
}
#[test]
#[ignore = "actual original random Build/Preview/WriteReceived; representative tickets for actual observed outcomes, no host claim"]
fn actual_fd72_random_gift_8111_plan_and_receipt() {
    let bytes = std::fs::read(std::env::var("CSHARP_RANDOM_GIFT_PROBE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 8_388_608);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_RANDOM_GIFT_PROBE_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], false);
    assert_eq!(source["Store"], false);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        // The ACK records the actual source outcomes, not its hidden RNG
        // values. Pick a legal representative within each observed interval.
        let tickets = case["Plan"]["Rewards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|reward| match reward["Item"].as_i64().unwrap() {
                8107 => 0,
                8108 => 1000,
                _ => panic!("outside pinned pool"),
            })
            .collect();
        let mut random = Representatives { tickets, index: 0 };
        let plan = random_gift::plan_with_random(&row, &body, 160, now, &mut random)
            .unwrap()
            .unwrap();
        assert_eq!(random.index, random.tickets.len());
        assert_eq!(serde_json::to_value(&plan).unwrap(), case["Plan"]);
        let after = random_gift::received_candidate(&row, &plan, now)
            .unwrap()
            .unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["After"].clone()).unwrap();
        assert_eq!(after.state_json, expected.state_json);
        assert_eq!(
            dark_remodel::opened(&plan),
            STANDARD.decode(case["Opened"].as_str().unwrap()).unwrap()
        );
    }
    println!(
        "\nNATIVE_FD72_RANDOM_GIFT_PROBE_PASS source=8111 cases=8 outcomes=2 batch100=true host=false store=false"
    );
}
