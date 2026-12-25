//! Original CN100 Blade Song activity and scenario map metadata.
//! Source: C# 621399e, blade-dungeon-layouts.json (51797844cef3eeaec449e732390c29d3defe6a49).
//! Distinct DGN rows are retained even when their room lists are identical.
//! Stage is the source event stage, not a historical version or admission rule.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomMetadata {
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutKind {
    Activity,
    Scenario,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutMetadata {
    pub dungeon: u32,
    pub first_map: u32,
    pub boss_map: u32,
    pub source_stage: u8,
    pub kind: LayoutKind,
    pub rooms: &'static [RoomMetadata],
}

const fn room(map: u32, x: u8, y: u8) -> RoomMetadata {
    RoomMetadata { map, x, y }
}

const fn descriptor(
    dungeon: u32,
    first_map: u32,
    boss_map: u32,
    source_stage: u8,
    kind: LayoutKind,
    rooms: &'static [RoomMetadata],
) -> LayoutMetadata {
    LayoutMetadata {
        dungeon,
        first_map,
        boss_map,
        source_stage,
        kind,
        rooms,
    }
}

const ROOMS_0: &[RoomMetadata] = &[
    room(100002056, 0, 0),
    room(100002051, 0, 1),
    room(100002052, 1, 1),
    room(100002050, 0, 2),
    room(100002055, 1, 2),
    room(100002053, 0, 3),
    room(100002054, 1, 3),
];

const ROOMS_1: &[RoomMetadata] = &[
    room(100002543, 0, 1),
    room(100002544, 1, 1),
    room(100002545, 2, 1),
    room(100002546, 2, 0),
    room(100002547, 3, 0),
    room(100002548, 4, 0),
    room(100002549, 2, 2),
    room(100002550, 3, 2),
    room(100002551, 4, 2),
];

const ROOMS_2: &[RoomMetadata] = &[
    room(100002570, 0, 0),
    room(100002571, 1, 0),
    room(100002572, 2, 0),
    room(100002573, 3, 0),
    room(100002574, 4, 0),
    room(100002575, 5, 0),
    room(100002576, 6, 0),
    room(100002577, 7, 0),
];

const ROOMS_3: &[RoomMetadata] = &[
    room(100002579, 0, 2),
    room(100002580, 1, 2),
    room(100002581, 2, 2),
    room(100002582, 2, 1),
    room(100002583, 3, 1),
    room(100002584, 4, 1),
    room(100002585, 4, 0),
];

const ROOMS_4: &[RoomMetadata] = &[
    room(100002600, 1, 0),
    room(100002601, 2, 0),
    room(100002598, 0, 1),
    room(100002599, 1, 1),
    room(100002602, 2, 1),
    room(100002605, 3, 1),
    room(100002606, 4, 1),
    room(100002603, 2, 2),
    room(100002604, 3, 2),
];

const ROOMS_5: &[RoomMetadata] = &[
    room(400003117, 7, 1),
    room(400003118, 6, 1),
    room(400003119, 5, 1),
    room(400003120, 4, 1),
    room(400003121, 3, 1),
    room(400003122, 2, 1),
    room(400003123, 2, 0),
    room(400003124, 1, 0),
    room(400003125, 1, 1),
    room(400003126, 0, 1),
];

const ROOMS_6: &[RoomMetadata] = &[
    room(400003129, 0, 0),
    room(400003128, 1, 0),
    room(400003127, 2, 0),
    room(400003130, 0, 1),
    room(400003131, 1, 1),
    room(400003132, 1, 2),
    room(400003133, 1, 3),
    room(400003134, 2, 3),
    room(400003135, 3, 3),
];

const ROOMS_7: &[RoomMetadata] = &[
    room(400003136, 1, 4),
    room(400003137, 1, 3),
    room(400003138, 0, 3),
    room(400003139, 0, 2),
    room(400003140, 1, 2),
    room(400003141, 1, 1),
    room(400003143, 1, 0),
    room(400003142, 0, 0),
];

const ROOMS_8: &[RoomMetadata] = &[
    room(400003115, 2, 0),
    room(400003108, 3, 0),
    room(400003111, 0, 1),
    room(400003110, 1, 1),
    room(400003116, 2, 1),
    room(400003109, 3, 1),
    room(400003113, 0, 2),
    room(400003112, 1, 2),
    room(400003107, 2, 2),
    room(400003114, 3, 2),
    room(400003105, 1, 3),
    room(400003106, 2, 3),
];

const ROOMS_9: &[RoomMetadata] = &[
    room(400003152, 2, 0),
    room(400003148, 0, 1),
    room(400003149, 1, 1),
    room(400003153, 2, 1),
    room(400003146, 0, 2),
    room(400003154, 2, 2),
    room(400003145, 0, 3),
    room(400003155, 2, 3),
    room(400003147, 0, 4),
    room(400003151, 1, 4),
    room(400003157, 2, 4),
];

const ROOMS_10: &[RoomMetadata] = &[
    room(400004174, 0, 0),
    room(400004175, 1, 0),
    room(400004176, 0, 1),
    room(400004177, 1, 1),
    room(400004178, 2, 1),
    room(400004179, 1, 2),
    room(400004180, 2, 2),
    room(400004181, 3, 2),
    room(400004182, 2, 3),
    room(400004183, 3, 3),
];

const ROOMS_11: &[RoomMetadata] = &[
    room(400004195, 3, 0),
    room(400004198, 1, 1),
    room(400004197, 2, 1),
    room(400004196, 3, 1),
    room(400004201, 0, 2),
    room(400004199, 1, 2),
    room(400004200, 2, 2),
    room(400004202, 3, 2),
    room(400004206, 0, 3),
    room(400004205, 1, 3),
    room(400004204, 2, 3),
    room(400004203, 3, 3),
];

const ROOMS_12: &[RoomMetadata] = &[
    room(400004207, 0, 0),
    room(400004208, 0, 1),
    room(400004209, 1, 1),
    room(400004215, 2, 1),
    room(400004214, 3, 1),
    room(400004210, 0, 2),
    room(400004211, 1, 2),
    room(400004212, 2, 2),
    room(400004213, 3, 2),
];

const ROOMS_13: &[RoomMetadata] = &[
    room(400004224, 1, 0),
    room(400004223, 2, 0),
    room(400004222, 3, 0),
    room(400004225, 0, 1),
    room(400004221, 1, 1),
    room(400004217, 3, 1),
    room(400004216, 4, 1),
    room(400004220, 1, 2),
    room(400004219, 2, 2),
    room(400004218, 3, 2),
];

const ROOMS_14: &[RoomMetadata] = &[
    room(400004231, 1, 0),
    room(400004232, 2, 0),
    room(400004233, 3, 0),
    room(400004234, 4, 0),
    room(400004235, 5, 0),
    room(400004226, 0, 1),
    room(400004227, 1, 1),
    room(400004228, 2, 1),
    room(400004229, 3, 1),
    room(400004230, 4, 1),
];

const ROOMS_15: &[RoomMetadata] = &[
    room(100003148, 0, 0),
    room(100003149, 1, 0),
    room(100003150, 2, 0),
    room(100003151, 3, 0),
    room(100003152, 4, 0),
    room(100003153, 5, 0),
];

const ROOMS_16: &[RoomMetadata] = &[
    room(100003158, 0, 0),
    room(100003159, 1, 0),
    room(100003160, 2, 0),
    room(100003161, 2, 1),
    room(100003162, 1, 1),
    room(100003163, 1, 2),
];

const ROOMS_17: &[RoomMetadata] = &[
    room(100003164, 0, 0),
    room(100003165, 1, 0),
    room(100003166, 2, 0),
];

const ROOMS_18: &[RoomMetadata] = &[
    room(100003167, 0, 0),
    room(100003168, 1, 0),
    room(100003169, 2, 0),
];

const ROOMS_19: &[RoomMetadata] = &[
    room(100003170, 0, 0),
    room(100003171, 1, 0),
    room(100003172, 1, 1),
    room(100003173, 2, 1),
    room(100003174, 3, 1),
];

const ROOMS_20: &[RoomMetadata] = &[
    room(100003175, 0, 0),
    room(100003176, 1, 0),
];

const ROOMS_21: &[RoomMetadata] = &[
    room(100003181, 0, 0),
    room(100003178, 1, 0),
    room(100003182, 2, 0),
    room(100003180, 3, 0),
];

const ROOMS_22: &[RoomMetadata] = &[
    room(100003183, 0, 2),
    room(100003184, 0, 1),
    room(100003185, 0, 0),
    room(100003186, 1, 0),
    room(100003187, 2, 0),
];

const ROOMS_23: &[RoomMetadata] = &[
    room(100003188, 0, 0),
    room(100003189, 0, 1),
    room(100003190, 1, 1),
    room(100003191, 1, 2),
    room(100003192, 2, 2),
];

const ROOMS_24: &[RoomMetadata] = &[
    room(100003196, 2, 0),
    room(100003197, 3, 0),
    room(100003193, 0, 1),
    room(100003194, 1, 1),
    room(100003195, 2, 1),
];

const ROOMS_25: &[RoomMetadata] = &[
    room(100003198, 0, 0),
    room(100003199, 1, 0),
    room(100003200, 1, 1),
    room(100003201, 2, 1),
    room(100003202, 3, 1),
];

const ROOMS_26: &[RoomMetadata] = &[
    room(100003203, 0, 0),
    room(100003204, 1, 0),
    room(100003205, 2, 0),
    room(100003206, 3, 0),
    room(100003207, 4, 0),
];

const ROOMS_27: &[RoomMetadata] = &[
    room(100003211, 0, 0),
    room(100003212, 1, 0),
    room(100003213, 2, 0),
    room(100003214, 3, 0),
];

use LayoutKind::{Activity, Scenario};

pub const LAYOUTS: [LayoutMetadata; 163] = [
    descriptor(400001401, 100002050, 100002055, 1, Activity, ROOMS_0),
    descriptor(400001402, 100002050, 100002055, 2, Activity, ROOMS_0),
    descriptor(400001403, 100002050, 100002055, 3, Activity, ROOMS_0),
    descriptor(400001404, 100002050, 100002055, 4, Activity, ROOMS_0),
    descriptor(400001405, 100002050, 100002055, 5, Activity, ROOMS_0),
    descriptor(400001406, 100002050, 100002055, 6, Activity, ROOMS_0),
    descriptor(400001407, 100002050, 100002055, 7, Activity, ROOMS_0),
    descriptor(400001408, 100002050, 100002055, 8, Activity, ROOMS_0),
    descriptor(400001409, 100002050, 100002055, 9, Activity, ROOMS_0),
    descriptor(400001410, 100002050, 100002055, 10, Activity, ROOMS_0),
    descriptor(400001411, 100002543, 100002548, 1, Activity, ROOMS_1),
    descriptor(400001412, 100002543, 100002548, 2, Activity, ROOMS_1),
    descriptor(400001413, 100002543, 100002548, 3, Activity, ROOMS_1),
    descriptor(400001414, 100002543, 100002548, 4, Activity, ROOMS_1),
    descriptor(400001415, 100002543, 100002548, 5, Activity, ROOMS_1),
    descriptor(400001416, 100002543, 100002548, 6, Activity, ROOMS_1),
    descriptor(400001417, 100002543, 100002548, 7, Activity, ROOMS_1),
    descriptor(400001418, 100002543, 100002548, 8, Activity, ROOMS_1),
    descriptor(400001419, 100002543, 100002548, 9, Activity, ROOMS_1),
    descriptor(400001420, 100002543, 100002548, 10, Activity, ROOMS_1),
    descriptor(400001421, 100002570, 100002577, 1, Activity, ROOMS_2),
    descriptor(400001422, 100002570, 100002577, 2, Activity, ROOMS_2),
    descriptor(400001423, 100002570, 100002577, 3, Activity, ROOMS_2),
    descriptor(400001424, 100002570, 100002577, 4, Activity, ROOMS_2),
    descriptor(400001425, 100002570, 100002577, 5, Activity, ROOMS_2),
    descriptor(400001426, 100002570, 100002577, 6, Activity, ROOMS_2),
    descriptor(400001427, 100002570, 100002577, 7, Activity, ROOMS_2),
    descriptor(400001428, 100002570, 100002577, 8, Activity, ROOMS_2),
    descriptor(400001429, 100002570, 100002577, 9, Activity, ROOMS_2),
    descriptor(400001430, 100002570, 100002577, 10, Activity, ROOMS_2),
    descriptor(400001431, 100002579, 100002585, 1, Activity, ROOMS_3),
    descriptor(400001432, 100002579, 100002585, 2, Activity, ROOMS_3),
    descriptor(400001433, 100002579, 100002585, 3, Activity, ROOMS_3),
    descriptor(400001434, 100002579, 100002585, 4, Activity, ROOMS_3),
    descriptor(400001435, 100002579, 100002585, 5, Activity, ROOMS_3),
    descriptor(400001436, 100002579, 100002585, 6, Activity, ROOMS_3),
    descriptor(400001437, 100002579, 100002585, 7, Activity, ROOMS_3),
    descriptor(400001438, 100002579, 100002585, 8, Activity, ROOMS_3),
    descriptor(400001439, 100002579, 100002585, 9, Activity, ROOMS_3),
    descriptor(400001440, 100002579, 100002585, 10, Activity, ROOMS_3),
    descriptor(400001441, 100002598, 100002606, 1, Activity, ROOMS_4),
    descriptor(400001442, 100002598, 100002606, 2, Activity, ROOMS_4),
    descriptor(400001443, 100002598, 100002606, 3, Activity, ROOMS_4),
    descriptor(400001444, 100002598, 100002606, 4, Activity, ROOMS_4),
    descriptor(400001445, 100002598, 100002606, 5, Activity, ROOMS_4),
    descriptor(400001446, 100002598, 100002606, 6, Activity, ROOMS_4),
    descriptor(400001447, 100002598, 100002606, 7, Activity, ROOMS_4),
    descriptor(400001448, 100002598, 100002606, 8, Activity, ROOMS_4),
    descriptor(400001449, 100002598, 100002606, 9, Activity, ROOMS_4),
    descriptor(400001450, 100002598, 100002606, 10, Activity, ROOMS_4),
    descriptor(400001451, 400003117, 400003126, 1, Activity, ROOMS_5),
    descriptor(400001452, 400003117, 400003126, 2, Activity, ROOMS_5),
    descriptor(400001453, 400003117, 400003126, 3, Activity, ROOMS_5),
    descriptor(400001454, 400003117, 400003126, 4, Activity, ROOMS_5),
    descriptor(400001455, 400003117, 400003126, 5, Activity, ROOMS_5),
    descriptor(400001456, 400003117, 400003126, 6, Activity, ROOMS_5),
    descriptor(400001457, 400003117, 400003126, 7, Activity, ROOMS_5),
    descriptor(400001458, 400003117, 400003126, 8, Activity, ROOMS_5),
    descriptor(400001459, 400003117, 400003126, 9, Activity, ROOMS_5),
    descriptor(400001460, 400003117, 400003126, 10, Activity, ROOMS_5),
    descriptor(400001461, 400003127, 400003135, 1, Activity, ROOMS_6),
    descriptor(400001462, 400003127, 400003135, 2, Activity, ROOMS_6),
    descriptor(400001463, 400003127, 400003135, 3, Activity, ROOMS_6),
    descriptor(400001464, 400003127, 400003135, 4, Activity, ROOMS_6),
    descriptor(400001465, 400003127, 400003135, 5, Activity, ROOMS_6),
    descriptor(400001466, 400003127, 400003135, 6, Activity, ROOMS_6),
    descriptor(400001467, 400003127, 400003135, 7, Activity, ROOMS_6),
    descriptor(400001468, 400003127, 400003135, 8, Activity, ROOMS_6),
    descriptor(400001469, 400003127, 400003135, 9, Activity, ROOMS_6),
    descriptor(400001470, 400003127, 400003135, 10, Activity, ROOMS_6),
    descriptor(400001471, 400003136, 400003142, 1, Activity, ROOMS_7),
    descriptor(400001472, 400003136, 400003142, 2, Activity, ROOMS_7),
    descriptor(400001473, 400003136, 400003142, 3, Activity, ROOMS_7),
    descriptor(400001474, 400003136, 400003142, 4, Activity, ROOMS_7),
    descriptor(400001475, 400003136, 400003142, 5, Activity, ROOMS_7),
    descriptor(400001476, 400003136, 400003142, 6, Activity, ROOMS_7),
    descriptor(400001477, 400003136, 400003142, 7, Activity, ROOMS_7),
    descriptor(400001478, 400003136, 400003142, 8, Activity, ROOMS_7),
    descriptor(400001479, 400003136, 400003142, 9, Activity, ROOMS_7),
    descriptor(400001480, 400003136, 400003142, 10, Activity, ROOMS_7),
    descriptor(400001481, 400003105, 400003115, 1, Activity, ROOMS_8),
    descriptor(400001482, 400003105, 400003115, 2, Activity, ROOMS_8),
    descriptor(400001483, 400003105, 400003115, 3, Activity, ROOMS_8),
    descriptor(400001484, 400003105, 400003115, 4, Activity, ROOMS_8),
    descriptor(400001485, 400003105, 400003115, 5, Activity, ROOMS_8),
    descriptor(400001486, 400003105, 400003115, 6, Activity, ROOMS_8),
    descriptor(400001487, 400003105, 400003115, 7, Activity, ROOMS_8),
    descriptor(400001488, 400003105, 400003115, 8, Activity, ROOMS_8),
    descriptor(400001489, 400003105, 400003115, 9, Activity, ROOMS_8),
    descriptor(400001490, 400003105, 400003115, 10, Activity, ROOMS_8),
    descriptor(400001491, 400003151, 400003152, 1, Activity, ROOMS_9),
    descriptor(400001492, 400003151, 400003152, 2, Activity, ROOMS_9),
    descriptor(400001493, 400003151, 400003152, 3, Activity, ROOMS_9),
    descriptor(400001494, 400003151, 400003152, 4, Activity, ROOMS_9),
    descriptor(400001495, 400003151, 400003152, 5, Activity, ROOMS_9),
    descriptor(400001496, 400003151, 400003152, 6, Activity, ROOMS_9),
    descriptor(400001497, 400003151, 400003152, 7, Activity, ROOMS_9),
    descriptor(400001498, 400003151, 400003152, 8, Activity, ROOMS_9),
    descriptor(400001499, 400003151, 400003152, 9, Activity, ROOMS_9),
    descriptor(400001500, 400003151, 400003152, 10, Activity, ROOMS_9),
    descriptor(400001501, 400004174, 400004183, 1, Activity, ROOMS_10),
    descriptor(400001502, 400004174, 400004183, 2, Activity, ROOMS_10),
    descriptor(400001503, 400004174, 400004183, 3, Activity, ROOMS_10),
    descriptor(400001504, 400004174, 400004183, 4, Activity, ROOMS_10),
    descriptor(400001505, 400004174, 400004183, 5, Activity, ROOMS_10),
    descriptor(400001506, 400004174, 400004183, 6, Activity, ROOMS_10),
    descriptor(400001507, 400004174, 400004183, 7, Activity, ROOMS_10),
    descriptor(400001508, 400004174, 400004183, 8, Activity, ROOMS_10),
    descriptor(400001509, 400004174, 400004183, 9, Activity, ROOMS_10),
    descriptor(400001510, 400004174, 400004183, 10, Activity, ROOMS_10),
    descriptor(400001511, 400004195, 400004206, 1, Activity, ROOMS_11),
    descriptor(400001512, 400004195, 400004206, 2, Activity, ROOMS_11),
    descriptor(400001513, 400004195, 400004206, 3, Activity, ROOMS_11),
    descriptor(400001514, 400004195, 400004206, 4, Activity, ROOMS_11),
    descriptor(400001515, 400004195, 400004206, 5, Activity, ROOMS_11),
    descriptor(400001516, 400004195, 400004206, 6, Activity, ROOMS_11),
    descriptor(400001517, 400004195, 400004206, 7, Activity, ROOMS_11),
    descriptor(400001518, 400004195, 400004206, 8, Activity, ROOMS_11),
    descriptor(400001519, 400004195, 400004206, 9, Activity, ROOMS_11),
    descriptor(400001520, 400004195, 400004206, 10, Activity, ROOMS_11),
    descriptor(400001521, 400004207, 400004215, 1, Activity, ROOMS_12),
    descriptor(400001522, 400004207, 400004215, 2, Activity, ROOMS_12),
    descriptor(400001523, 400004207, 400004215, 3, Activity, ROOMS_12),
    descriptor(400001524, 400004207, 400004215, 4, Activity, ROOMS_12),
    descriptor(400001525, 400004207, 400004215, 5, Activity, ROOMS_12),
    descriptor(400001526, 400004207, 400004215, 6, Activity, ROOMS_12),
    descriptor(400001527, 400004207, 400004215, 7, Activity, ROOMS_12),
    descriptor(400001528, 400004207, 400004215, 8, Activity, ROOMS_12),
    descriptor(400001529, 400004207, 400004215, 9, Activity, ROOMS_12),
    descriptor(400001530, 400004207, 400004215, 10, Activity, ROOMS_12),
    descriptor(400001531, 400004216, 400004225, 1, Activity, ROOMS_13),
    descriptor(400001532, 400004216, 400004225, 2, Activity, ROOMS_13),
    descriptor(400001533, 400004216, 400004225, 3, Activity, ROOMS_13),
    descriptor(400001534, 400004216, 400004225, 4, Activity, ROOMS_13),
    descriptor(400001535, 400004216, 400004225, 5, Activity, ROOMS_13),
    descriptor(400001536, 400004216, 400004225, 6, Activity, ROOMS_13),
    descriptor(400001537, 400004216, 400004225, 7, Activity, ROOMS_13),
    descriptor(400001538, 400004216, 400004225, 8, Activity, ROOMS_13),
    descriptor(400001539, 400004216, 400004225, 9, Activity, ROOMS_13),
    descriptor(400001540, 400004216, 400004225, 10, Activity, ROOMS_13),
    descriptor(400001541, 400004226, 400004235, 1, Activity, ROOMS_14),
    descriptor(400001542, 400004226, 400004235, 2, Activity, ROOMS_14),
    descriptor(400001543, 400004226, 400004235, 3, Activity, ROOMS_14),
    descriptor(400001544, 400004226, 400004235, 4, Activity, ROOMS_14),
    descriptor(400001545, 400004226, 400004235, 5, Activity, ROOMS_14),
    descriptor(400001546, 400004226, 400004235, 6, Activity, ROOMS_14),
    descriptor(400001547, 400004226, 400004235, 7, Activity, ROOMS_14),
    descriptor(400001548, 400004226, 400004235, 8, Activity, ROOMS_14),
    descriptor(400001549, 400004226, 400004235, 9, Activity, ROOMS_14),
    descriptor(400001550, 400004226, 400004235, 10, Activity, ROOMS_14),
    descriptor(100002457, 100003148, 100003153, 0, Scenario, ROOMS_15),
    descriptor(100002458, 100003158, 100003163, 0, Scenario, ROOMS_16),
    descriptor(100002459, 100003164, 100003166, 0, Scenario, ROOMS_17),
    descriptor(100002460, 100003167, 100003169, 0, Scenario, ROOMS_18),
    descriptor(100002461, 100003170, 100003174, 0, Scenario, ROOMS_19),
    descriptor(100002462, 100003176, 100003175, 0, Scenario, ROOMS_20),
    descriptor(100002463, 100003181, 100003180, 0, Scenario, ROOMS_21),
    descriptor(100002464, 100003183, 100003187, 0, Scenario, ROOMS_22),
    descriptor(100002465, 100003188, 100003192, 0, Scenario, ROOMS_23),
    descriptor(100002466, 100003193, 100003197, 0, Scenario, ROOMS_24),
    descriptor(100002467, 100003198, 100003202, 0, Scenario, ROOMS_25),
    descriptor(100002468, 100003203, 100003207, 0, Scenario, ROOMS_26),
    descriptor(100002469, 100003211, 100003214, 0, Scenario, ROOMS_27),
];

pub fn layout(dungeon: u32) -> Option<&'static LayoutMetadata> {
    LAYOUTS.iter().find(|row| row.dungeon == dungeon)
}
