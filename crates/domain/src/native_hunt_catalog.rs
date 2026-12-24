//! Factual target IDs, order, limits and predicates from the pinned original C# baseline.
use super::{HuntCreditSource, HuntDefinition, HuntMonster, HuntTarget};

pub(super) static DEFINITIONS: &[HuntDefinition] = &[
    HuntDefinition {
        quest: 674,
        targets: &[
            HuntTarget::enemy(163, 63021, 1).difficulty(2),
            HuntTarget::enemy(163, 59018, 1).difficulty(2),
            HuntTarget::enemy(163, 59046, 1).difficulty(2),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 675,
        targets: &[
            HuntTarget::enemy(82, 61710, 1).difficulty(2),
            HuntTarget::enemy(82, 56503, 1).difficulty(2),
            HuntTarget::enemy(82, 56502, 1).difficulty(2),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 2635,
        targets: &[
            HuntTarget::enemy(311, 63767, 1).difficulty(2),
            HuntTarget::enemy(314, 63796, 1).difficulty(2),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 2942,
        targets: &[
            HuntTarget::enemy(5097, 53764, 3).passive(),
            HuntTarget::enemy(5098, 107001865, 1).require_boss(),
        ],
        source: HuntCreditSource::CommittedEkernRun,
    },
    HuntDefinition {
        quest: 3203,
        targets: &[
            HuntTarget::enemy(24, 271, 4),
            HuntTarget::enemy(24, 272, 6),
            HuntTarget::enemy(24, 280, 7),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3260,
        targets: &[
            HuntTarget::enemy(153, 65609, 15),
            HuntTarget::enemy(153, 65608, 10),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3263,
        targets: &[
            HuntTarget::enemy(154, 65322, 20),
            HuntTarget::enemy(154, 65022, 15),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3472,
        targets: &[
            HuntTarget::enemy(158, 65031, 25),
            HuntTarget::enemy(158, 70176, 1),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3520,
        targets: &[
            HuntTarget::enemy(80, 61803, 25),
            HuntTarget::enemy(80, 66315, 1),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3542,
        targets: &[
            HuntTarget::enemy(83, 61437, 10),
            HuntTarget::enemy(83, 61442, 15),
            HuntTarget::enemy(83, 56422, 1),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3574,
        targets: &[
            HuntTarget::enemy(86, 65475, 1),
            HuntTarget::enemy(86, 65481, 1),
            HuntTarget::enemy(86, 65477, 1),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3577,
        targets: &[
            HuntTarget::enemy(87, 10199, 3).passive(),
            HuntTarget::enemy(87, 10197, 6).passive(),
            HuntTarget::enemy(87, 10198, 9).passive(),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3583,
        targets: &[
            HuntTarget::enemy(92, 61245, 10),
            HuntTarget::enemy(92, 61243, 10),
            HuntTarget::enemy(92, 61246, 5),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3731,
        targets: &[
            HuntTarget::enemy(101, 63046, 25),
            HuntTarget::enemy(101, 63047, 25),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 3739,
        targets: &[
            HuntTarget::enemy(102, 16100, 1).passive(),
            HuntTarget::enemy(102, 16101, 1).passive(),
            HuntTarget::enemy(102, 16132, 1).passive(),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 6115,
        targets: &[
            HuntTarget::district(
                &[
                    291100268, 291100293, 291100308, 291100309, 291100317, 291100319, 7322, 5340,
                    5341, 5342, 5343, 5344, 5345, 7300, 7301, 7302, 7303, 7328, 7329, 7304, 7305,
                    7306, 7307, 7330, 7331, 7308, 7309, 7310, 7311, 7332, 7333, 7312, 7313, 7314,
                    7315, 7334, 7335, 7316, 7317, 7318, 7319, 7336, 7337, 7327, 7320, 7321, 7323,
                    7324, 7325, 7326, 530, 7191, 291100371,
                ],
                HuntMonster::Any,
                150,
            ),
            HuntTarget::district(
                &[
                    291100268, 291100293, 291100308, 291100309, 291100317, 291100319, 7322, 5340,
                    5341, 5342, 5343, 5344, 5345, 7300, 7301, 7302, 7303, 7328, 7329, 7304, 7305,
                    7306, 7307, 7330, 7331, 7308, 7309, 7310, 7311, 7332, 7333, 7312, 7313, 7314,
                    7315, 7334, 7335, 7316, 7317, 7318, 7319, 7336, 7337, 7327, 7320, 7321, 7323,
                    7324, 7325, 7326, 530, 7191, 291100371,
                ],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 7344,
        targets: &[
            HuntTarget::enemy(11007, 56445, 1),
            HuntTarget::enemy(11007, 56446, 1),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 8723,
        targets: &[
            HuntTarget::enemy(100000177, 107002223, 5).require_boss(),
            HuntTarget::enemy(100000176, 109010704, 5).require_boss(),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13031,
        targets: &[
            HuntTarget::district(&[40, 41, 42, 43, 141, 45, 46], HuntMonster::Any, 100),
            HuntTarget::district(&[40, 41, 42, 43, 141, 45, 46], HuntMonster::Boss, 3),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13033,
        targets: &[
            HuntTarget::district(
                &[61, 50, 51, 52, 53, 242, 7123, 7146],
                HuntMonster::Any,
                100,
            ),
            HuntTarget::district(&[61, 50, 51, 52, 53, 242, 7123, 7146], HuntMonster::Boss, 3),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13036,
        targets: &[
            HuntTarget::district(
                &[144, 145, 146, 148, 7156, 7157, 7147, 9616],
                HuntMonster::Any,
                100,
            ),
            HuntTarget::district(
                &[144, 145, 146, 148, 7156, 7157, 7147, 9616],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13037,
        targets: &[
            HuntTarget::district(
                &[156, 157, 158, 159, 160, 7158, 7148],
                HuntMonster::Any,
                100,
            ),
            HuntTarget::district(&[156, 157, 158, 159, 160, 7158, 7148], HuntMonster::Boss, 3),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13040,
        targets: &[
            HuntTarget::district(&[161, 162, 163, 164, 165, 7149], HuntMonster::Any, 100),
            HuntTarget::district(&[161, 162, 163, 164, 165, 7149], HuntMonster::Boss, 3),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13041,
        targets: &[
            HuntTarget::district(
                &[
                    80, 81, 82, 88, 89, 83, 84, 85, 90, 2005, 5107, 7150, 9615, 9614, 291100420,
                    291100424,
                ],
                HuntMonster::Any,
                100,
            ),
            HuntTarget::district(
                &[
                    80, 81, 82, 88, 89, 83, 84, 85, 90, 2005, 5107, 7150, 9615, 9614, 291100420,
                    291100424,
                ],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13044,
        targets: &[
            HuntTarget::district(
                &[86, 87, 92, 93, 91, 96, 94, 7151, 7542, 291100422],
                HuntMonster::Any,
                110,
            ),
            HuntTarget::district(
                &[86, 87, 92, 93, 91, 96, 94, 7151, 7542, 291100422],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13047,
        targets: &[
            HuntTarget::district(
                &[
                    70, 71, 72, 74, 75, 76, 77, 515, 516, 78, 517, 520, 8003, 7527, 7152, 5100,
                    100000195,
                ],
                HuntMonster::Any,
                120,
            ),
            HuntTarget::district(
                &[
                    70, 71, 72, 74, 75, 76, 77, 515, 516, 78, 517, 520, 8003, 7527, 7152, 5100,
                    100000195,
                ],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13050,
        targets: &[
            HuntTarget::district(
                &[
                    101, 102, 103, 104, 522, 8010, 8011, 8004, 7530, 7153, 291100435,
                ],
                HuntMonster::Any,
                130,
            ),
            HuntTarget::district(
                &[
                    101, 102, 103, 104, 522, 8010, 8011, 8004, 7530, 7153, 291100435,
                ],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13053,
        targets: &[
            HuntTarget::district(
                &[190, 191, 192, 193, 194, 195, 7533, 8012, 7154],
                HuntMonster::Any,
                140,
            ),
            HuntTarget::district(
                &[190, 191, 192, 193, 194, 195, 7533, 8012, 7154],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13056,
        targets: &[
            HuntTarget::district(
                &[
                    310, 311, 312, 313, 314, 315, 316, 317, 7539, 7155, 291100331, 291100318,
                    291100332, 9613, 9611, 9612, 5406, 5407, 5335, 5336, 5337, 5338, 5339,
                ],
                HuntMonster::Any,
                150,
            ),
            HuntTarget::district(
                &[
                    310, 311, 312, 313, 314, 315, 316, 317, 7539, 7155, 291100331, 291100318,
                    291100332, 9613, 9611, 9612, 5406, 5407, 5335, 5336, 5337, 5338, 5339,
                ],
                HuntMonster::Boss,
                3,
            ),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13605,
        targets: &[
            HuntTarget::enemy(4000, 69584, 1),
            HuntTarget::enemy(4000, 69591, 1),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 13606,
        targets: &[
            HuntTarget::enemy(4000, 69635, 4),
            HuntTarget::enemy(4000, 69636, 4),
        ],
        source: HuntCreditSource::Ordinary,
    },
    HuntDefinition {
        quest: 17004,
        targets: &[
            HuntTarget::enemy(400002115, 109013881, 1).difficulty(0),
            HuntTarget::enemy(400002116, 109014572, 1).difficulty(0),
            HuntTarget::enemy(400002117, 407004417, 1).difficulty(0),
        ],
        source: HuntCreditSource::SanctuaryAccountTransaction,
    },
];
