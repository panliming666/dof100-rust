use dof100_domain::native_santorini_catalog::{
    SANTORINI_SOURCE_ITEMS,
    SantoriniSourceCategory::{Equipment, NonEquipment},
    santorini_source_item,
};

const ALL: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const JOB_A: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 14, 15];
const JOB_B: &[u8] = &[0, 2, 3, 5, 6, 8, 11, 13, 15];
const JOB_C: &[u8] = &[0, 1, 2, 4, 6, 7, 9, 11, 12, 13, 15];
const JOB_D: &[u8] = &[0, 1, 2, 4, 5, 7, 9, 11, 12, 13, 14];
const JOB_E: &[u8] = &[0, 3, 4, 9, 10, 11, 12, 14];

#[test]
fn exact_seventeen_static_source_rows_and_214_job_entries() {
    // Independent explicit original job lists, not derived from Rust masks.
    let expected = [
        (10315595, NonEquipment, ALL),
        (10315596, NonEquipment, ALL),
        (10315717, NonEquipment, ALL),
        (100050950, Equipment, JOB_A),
        (100050951, Equipment, JOB_A),
        (100060815, Equipment, JOB_B),
        (100060816, Equipment, JOB_B),
        (100070751, Equipment, JOB_C),
        (100070752, Equipment, JOB_C),
        (100080777, Equipment, JOB_D),
        (100080778, Equipment, JOB_D),
        (100090574, Equipment, JOB_E),
        (100090575, Equipment, JOB_E),
        (100312943, Equipment, ALL),
        (100390411, Equipment, ALL),
        (400310401, Equipment, ALL),
        (490016969, NonEquipment, ALL),
    ];
    assert_eq!(SANTORINI_SOURCE_ITEMS, expected.map(|(item, _, _)| item));
    assert!(
        SANTORINI_SOURCE_ITEMS
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    let mut rows = 0;
    let mut equipment = 0;
    for (item, category, jobs) in expected {
        let observed = santorini_source_item(item).unwrap();
        assert_eq!(observed.item, item);
        assert_eq!(observed.category, category);
        let mask = jobs.iter().fold(0u16, |mask, &job| mask | (1u16 << job));
        assert_eq!(observed.source_job_mask(), mask);
        for job in 0..=u8::MAX {
            let present = observed.has_source_job(job);
            assert_eq!(present, jobs.contains(&job), "item {item} job {job}");
            rows += usize::from(present);
        }
        equipment += usize::from(category == Equipment);
    }
    assert_eq!(rows, 214);
    assert_eq!(equipment, 13);
}

#[test]
fn missing_source_rows_do_not_inherit_neighbouring_category_or_job_mask() {
    for item in [
        0,
        10315594,
        10315597,
        10315716,
        10315718,
        100050949,
        100050952,
        100090573,
        100312942,
        400310400,
        490016968,
        490016970,
        u32::MAX,
    ] {
        assert_eq!(santorini_source_item(item), None);
    }
}
