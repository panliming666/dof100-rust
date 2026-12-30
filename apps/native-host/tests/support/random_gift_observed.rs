use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    game::NativeRandomGiftEntropy,
    store::{CharacterRecord, StoreError},
};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Legal representatives of observed outcomes, not a claim about hidden source
/// RNG bytes. A rejected draw is opaque; the same closed pool's first interval
/// is used to test that rejected operation without feeding any final state.
pub fn tickets(case: &Value) -> Vec<i64> {
    if case["FailureClass"] == "one-free-cell-distinct-two-result" {
        return vec![0, 1000];
    }
    if case["Saved"] == true {
        assert!(matches!(
            case["OutcomeEvidence"].as_str().unwrap(),
            "actual-ack-outcomes" | "actual-single-new-copy"
        ));
        return case["Outcomes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| match item.as_i64().unwrap() {
                8107 => 0,
                8108 => 1000,
                _ => panic!("outside original finite pool"),
            })
            .collect();
    }
    let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
    let amount = body
        .get(2..6)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
        .unwrap_or(0);
    vec![
        0;
        if (1..=100).contains(&amount) {
            amount as usize
        } else {
            0
        }
    ]
}
pub struct ObservedRandomGift {
    cases: Vec<Value>,
    next: AtomicUsize,
}
impl ObservedRandomGift {
    pub fn new(cases: &[Value]) -> Self {
        Self {
            cases: cases.to_vec(),
            next: AtomicUsize::new(0),
        }
    }
    pub fn consumed(&self) -> usize {
        self.next.load(Ordering::SeqCst)
    }
}
impl NativeRandomGiftEntropy for ObservedRandomGift {
    fn observe(
        &self,
        selected: &CharacterRecord,
        body: &[u8],
        opcode: u16,
    ) -> Result<Option<Vec<i64>>, StoreError> {
        let index = self.next.fetch_add(1, Ordering::SeqCst);
        let case = self.cases.get(index).ok_or(StoreError::InvalidRecord)?;
        let expected: CharacterRecord = serde_json::from_value(case["SelectedBefore"].clone())
            .map_err(|_| StoreError::InvalidRecord)?;
        if selected != &expected
            || case["Opcode"].as_u64() != Some(u64::from(opcode))
            || STANDARD
                .decode(case["Body"].as_str().ok_or(StoreError::InvalidRecord)?)
                .map_err(|_| StoreError::InvalidRecord)?
                != body
        {
            eprintln!("RANDOM_GIFT_ENTROPY_INPUT_MISMATCH index={index}");
            return Err(StoreError::InvalidRecord);
        }
        Ok(Some(tickets(case)))
    }
}
