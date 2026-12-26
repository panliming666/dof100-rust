use dof100_domain::native_blade_song_route_metadata::{LAYOUTS, LayoutKind, source_display};
use std::collections::BTreeSet;

#[test]
fn source_display_labels_cover_every_original_layout_without_name_deduplication() {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    let mut names = BTreeSet::new();
    let mut area_counts = [0; 4];
    for layout in &LAYOUTS {
        let row = source_display(layout.dungeon).unwrap();
        assert_eq!(row.dungeon, layout.dungeon);
        assert!(!row.name.is_empty());
        names.insert(row.name);
        feed(u64::from(row.dungeon));
        feed(row.name.len() as u64);
        for byte in row.name.bytes() {
            feed(u64::from(byte));
        }
        let (area_index, area_name) = match row.area {
            None => {
                assert_eq!(layout.kind, LayoutKind::Scenario);
                (0, "")
            }
            Some(area) => {
                assert_eq!(layout.kind, LayoutKind::Activity);
                (usize::from(area.index) + 1, area.name)
            }
        };
        area_counts[area_index] += 1;
        feed(area_index as u64);
        feed(area_name.len() as u64);
        for byte in area_name.bytes() {
            feed(u64::from(byte));
        }
    }
    // Ordered source fingerprint over IDs, exact UTF-8 names and area labels.
    assert_eq!(hash, 0x3c3e89dbba6f07a3);
    assert_eq!(LAYOUTS.len(), 163);
    assert_eq!(names.len(), 159);
    assert_eq!(area_counts, [13, 50, 50, 50]);
}

#[test]
fn explicit_source_area_examples_and_phase_labels() {
    for (id, name, index, area) in [
        (400001401, "幽暗密林1阶段", 0, "格兰之森"),
        (400001410, "幽暗密林10阶段", 0, "格兰之森"),
        (400001491, "疑惑之村1阶段", 1, "诺斯玛尔"),
        (400001550, "红色魔女之森10阶段", 2, "地轨中心"),
    ] {
        let row = source_display(id).unwrap();
        assert_eq!(row.name, name);
        let area_label = row.area.unwrap();
        assert_eq!((area_label.index, area_label.name), (index, area));
    }
}

#[test]
fn scenario_names_preserve_duplicate_labels_and_no_area() {
    for (ids, name) in [
        (&[100002458, 100002460][..], "灰地沙漠"),
        (&[100002463, 100002464, 100002465][..], "风雪山脊"),
        (&[100002467, 100002468][..], "格兰之森深处"),
    ] {
        for &id in ids {
            let row = source_display(id).unwrap();
            assert_eq!(row.dungeon, id);
            assert_eq!(row.name, name);
            assert!(row.area.is_none());
        }
    }
    for id in [0, 100002456, 100002470, 400001400, 400001551] {
        assert!(source_display(id).is_none());
    }
}
