use dof100_domain::native_initial_career::{InitialCareerError, initial_career};

// Independently derived from the pinned original C# grant algorithm and
// initial-job-skills / all-job-skills metadata, across all valid combinations.
// Digest covers every ordered (id LE16, rank U8, slot U8) tuple.
const ORIGINAL: [(u8, u8, usize, u64); 77] = [
    (0, 0, 7, 0x891e262ef914d3db),
    (0, 1, 19, 0xb3a4af2ce5cb7117),
    (0, 2, 16, 0x4182276018d1aa2d),
    (0, 3, 13, 0xebff91b76458066b),
    (0, 4, 12, 0xf4c2bd8c29a20df9),
    (0, 5, 11, 0x4da3a6e23e270670),
    (1, 0, 7, 0x3b3a3186a251861c),
    (1, 1, 14, 0xd94051b9933846fc),
    (1, 2, 12, 0xd6d1ad75c31fc36d),
    (1, 3, 16, 0x945656eed91070fa),
    (1, 4, 14, 0x8d019bb48c099d1a),
    (2, 0, 7, 0x7e1397f1ca8fd2f8),
    (2, 1, 12, 0xed2a2d0311aa31a6),
    (2, 2, 13, 0x799b08672f9d694f),
    (2, 3, 13, 0xe2e6378f7d828a4e),
    (2, 4, 14, 0x8ffbee628c363ab7),
    (2, 5, 12, 0x749dd777a9d6e876),
    (3, 0, 7, 0x27c9fffc9af75c50),
    (3, 1, 15, 0x671dffcc05cbbd3e),
    (3, 2, 12, 0xe8517a69c0999a47),
    (3, 3, 17, 0xe0b97fd47ca013ee),
    (3, 4, 16, 0xf5198268062dafac),
    (3, 5, 13, 0x6639cd58774df007),
    (4, 0, 7, 0xd54ef30336d8bc0e),
    (4, 1, 12, 0x994fdcf93144953f),
    (4, 2, 13, 0x67aa9a9b7ad5bd8b),
    (4, 3, 18, 0xaa905b8db34dcaa1),
    (4, 4, 14, 0xf2b459de4d10e9dd),
    (5, 0, 7, 0x9f88dc8166dab2f4),
    (5, 1, 12, 0xcd465d57b8ef89dc),
    (5, 2, 13, 0x9351a03c2ccc20ab),
    (5, 3, 13, 0x902c9f786a85d83a),
    (5, 4, 15, 0x2695ef7680aa8846),
    (6, 0, 7, 0xe4f8837d4e9c859e),
    (6, 1, 12, 0x0df231e022c231a7),
    (6, 2, 16, 0xda000a8f1d489938),
    (6, 3, 12, 0x50e4beb495eef3c1),
    (6, 4, 11, 0x26a4709364259ba2),
    (7, 0, 7, 0x3b3a3186a251861c),
    (7, 1, 14, 0x173624ea93ca68e6),
    (7, 2, 15, 0xf2997469232e455a),
    (7, 3, 16, 0x945656eed91070fa),
    (7, 4, 15, 0x559ab7c430a4fc8d),
    (8, 0, 9, 0xd29b49f00f2e819d),
    (8, 1, 15, 0x0befae72b93efef3),
    (8, 2, 15, 0x51a5a293b1a0198e),
    (8, 3, 16, 0x5114d8127bbfa056),
    (8, 4, 14, 0x0fe6b7aef98b087b),
    (8, 5, 18, 0x7c8ebbd762c47208),
    (9, 0, 22, 0x8368e6169152abdb),
    (10, 0, 10, 0xbd80ca43eaa1301f),
    (11, 0, 8, 0x376b34ce414949b4),
    (11, 1, 14, 0x967e5145df218f40),
    (11, 2, 12, 0x78075fc37010d085),
    (11, 3, 12, 0xf89016f2b92ff743),
    (11, 4, 17, 0x7daad5e195f6fae3),
    (11, 5, 12, 0xee1e112c03eb33fa),
    (12, 0, 7, 0x3957b74e2c2d13cc),
    (12, 1, 13, 0x9ff7d194322e8d91),
    (12, 2, 17, 0x64ebcd4360c406bf),
    (12, 3, 13, 0xf2e451c3207bb831),
    (12, 4, 14, 0x95db3ee6013d7b68),
    (13, 0, 7, 0xaeee1f880b8b743a),
    (13, 1, 14, 0xea17b7bf7b63aff4),
    (13, 2, 12, 0x71cc10d7a88a52be),
    (13, 3, 13, 0x9e8cc3ec9236fefb),
    (13, 4, 13, 0xf59b3230e9a621d5),
    (14, 0, 7, 0xd05477e14da21c79),
    (14, 1, 13, 0x05807f37c6ec6131),
    (14, 2, 14, 0xa890ffab84df92c5),
    (14, 3, 12, 0xc39f4d74b14be8e9),
    (14, 4, 11, 0xf595d05bfc1c103f),
    (15, 0, 7, 0x29af26d4146afd3c),
    (15, 1, 11, 0x4f5b3c11d16e5204),
    (15, 2, 12, 0x9606c9c686bcb947),
    (15, 3, 13, 0x856e5250fbef5669),
    (15, 4, 12, 0xa79bbf45afc98f77),
];

#[test]
fn every_original_career_matches_the_ordered_initial_skill_projection() {
    for (job, branch, count, digest) in ORIGINAL {
        let result = initial_career(job, branch).unwrap();
        assert_eq!(
            (
                result.job(),
                result.branch(),
                result.level(),
                result.awakening_stage()
            ),
            (job, branch, 1, 0)
        );
        assert_eq!(result.skills().len(), count, "career {job}/{branch}");
        let mut hash = 0xcbf29ce484222325_u64;
        let mut ids = std::collections::BTreeSet::new();
        let mut slots = std::collections::BTreeSet::new();
        for skill in result.skills() {
            for byte in skill
                .id
                .to_le_bytes()
                .into_iter()
                .chain([skill.rank, skill.slot])
            {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
            assert!(skill.rank > 0);
            assert!(ids.insert(skill.id));
            assert!(slots.insert(skill.slot));
            assert!(skill.slot < 14 || (102..=254).contains(&skill.slot));
        }
        assert_eq!(hash, digest, "career {job}/{branch}");
    }
}

#[test]
fn exactly_the_original_careers_and_two_aliases_are_supported() {
    for job in 0..=u8::MAX {
        for branch in 0..=u8::MAX {
            let normalized = if matches!(job, 9 | 10) && branch == 1 {
                0
            } else {
                branch
            };
            let known = ORIGINAL
                .iter()
                .any(|&(j, b, _, _)| j == job && b == normalized);
            if known {
                assert_eq!(initial_career(job, branch).unwrap().branch(), normalized);
            } else {
                assert_eq!(
                    initial_career(job, branch),
                    Err(InitialCareerError::UnsupportedCareer)
                );
            }
        }
    }
}

#[test]
fn common_rank_cancel_and_special_seed_order_are_original() {
    assert!(
        initial_career(11, 0)
            .unwrap()
            .skills()
            .iter()
            .any(|r| r.id == 1)
    );
    assert!(
        !initial_career(11, 5)
            .unwrap()
            .skills()
            .iter()
            .any(|r| r.id == 1)
    );
    let base = initial_career(0, 0).unwrap();
    let seeds = [
        (5, 1, 0),
        (46, 1, 1),
        (169, 1, 2),
        (190, 1, 6),
        (174, 1, 102),
        (179, 7, 103),
        (511, 1, 104),
    ];
    assert_eq!(
        base.skills()
            .iter()
            .map(|r| (r.id, r.rank, r.slot))
            .collect::<Vec<_>>(),
        seeds
    );
}
