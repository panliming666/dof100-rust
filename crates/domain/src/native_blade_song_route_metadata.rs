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

const ROOMS_20: &[RoomMetadata] = &[room(100003175, 0, 0), room(100003176, 1, 0)];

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

/// The current source's area number and Chinese display name.
/// Scenario layouts whose raw Area is -1 have no area label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceAreaLabel {
    pub index: u8,
    pub name: &'static str,
}

/// Original catalogue display fields only; no availability or permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceDisplayMetadata {
    pub dungeon: u32,
    pub name: &'static str,
    pub area: Option<SourceAreaLabel>,
}

const AREA_0: Option<SourceAreaLabel> = Some(SourceAreaLabel {
    index: 0,
    name: "格兰之森",
});
const AREA_1: Option<SourceAreaLabel> = Some(SourceAreaLabel {
    index: 1,
    name: "诺斯玛尔",
});
const AREA_2: Option<SourceAreaLabel> = Some(SourceAreaLabel {
    index: 2,
    name: "地轨中心",
});

const fn display(
    dungeon: u32,
    name: &'static str,
    area: Option<SourceAreaLabel>,
) -> SourceDisplayMetadata {
    SourceDisplayMetadata {
        dungeon,
        name,
        area,
    }
}

// Exact Name and Area fields of C# 246b876 blade-dungeon-layouts.json
// (51797844cef3eeaec449e732390c29d3defe6a49); area labels from
// BladeSongDungeons.cs (eff1d30c7f1a88301296637be19fc46cc147cf1b).
// No grouping by display name: distinct dungeon identifiers are retained.
const DISPLAY_LABELS: [SourceDisplayMetadata; 163] = [
    display(400001401, "幽暗密林1阶段", AREA_0),
    display(400001402, "幽暗密林2阶段", AREA_0),
    display(400001403, "幽暗密林3阶段", AREA_0),
    display(400001404, "幽暗密林4阶段", AREA_0),
    display(400001405, "幽暗密林5阶段", AREA_0),
    display(400001406, "幽暗密林6阶段", AREA_0),
    display(400001407, "幽暗密林7阶段", AREA_0),
    display(400001408, "幽暗密林8阶段", AREA_0),
    display(400001409, "幽暗密林9阶段", AREA_0),
    display(400001410, "幽暗密林10阶段", AREA_0),
    display(400001411, "雷鸣废墟1阶段", AREA_0),
    display(400001412, "雷鸣废墟2阶段", AREA_0),
    display(400001413, "雷鸣废墟3阶段", AREA_0),
    display(400001414, "雷鸣废墟4阶段", AREA_0),
    display(400001415, "雷鸣废墟5阶段", AREA_0),
    display(400001416, "雷鸣废墟6阶段", AREA_0),
    display(400001417, "雷鸣废墟7阶段", AREA_0),
    display(400001418, "雷鸣废墟8阶段", AREA_0),
    display(400001419, "雷鸣废墟9阶段", AREA_0),
    display(400001420, "雷鸣废墟10阶段", AREA_0),
    display(400001421, "冰霜幽暗密林1阶段", AREA_0),
    display(400001422, "冰霜幽暗密林2阶段", AREA_0),
    display(400001423, "冰霜幽暗密林3阶段", AREA_0),
    display(400001424, "冰霜幽暗密林4阶段", AREA_0),
    display(400001425, "冰霜幽暗密林5阶段", AREA_0),
    display(400001426, "冰霜幽暗密林6阶段", AREA_0),
    display(400001427, "冰霜幽暗密林7阶段", AREA_0),
    display(400001428, "冰霜幽暗密林8阶段", AREA_0),
    display(400001429, "冰霜幽暗密林9阶段", AREA_0),
    display(400001430, "冰霜幽暗密林10阶段", AREA_0),
    display(400001431, "烈焰格拉卡1阶段", AREA_0),
    display(400001432, "烈焰格拉卡2阶段", AREA_0),
    display(400001433, "烈焰格拉卡3阶段", AREA_0),
    display(400001434, "烈焰格拉卡4阶段", AREA_0),
    display(400001435, "烈焰格拉卡5阶段", AREA_0),
    display(400001436, "烈焰格拉卡6阶段", AREA_0),
    display(400001437, "烈焰格拉卡7阶段", AREA_0),
    display(400001438, "烈焰格拉卡8阶段", AREA_0),
    display(400001439, "烈焰格拉卡9阶段", AREA_0),
    display(400001440, "烈焰格拉卡10阶段", AREA_0),
    display(400001441, "暗黑雷鸣废墟1阶段", AREA_0),
    display(400001442, "暗黑雷鸣废墟2阶段", AREA_0),
    display(400001443, "暗黑雷鸣废墟3阶段", AREA_0),
    display(400001444, "暗黑雷鸣废墟4阶段", AREA_0),
    display(400001445, "暗黑雷鸣废墟5阶段", AREA_0),
    display(400001446, "暗黑雷鸣废墟6阶段", AREA_0),
    display(400001447, "暗黑雷鸣废墟7阶段", AREA_0),
    display(400001448, "暗黑雷鸣废墟8阶段", AREA_0),
    display(400001449, "暗黑雷鸣废墟9阶段", AREA_0),
    display(400001450, "暗黑雷鸣废墟10阶段", AREA_0),
    display(400001451, "绿都格罗兹尼1阶段", AREA_1),
    display(400001452, "绿都格罗兹尼2阶段", AREA_1),
    display(400001453, "绿都格罗兹尼3阶段", AREA_1),
    display(400001454, "绿都格罗兹尼4阶段", AREA_1),
    display(400001455, "绿都格罗兹尼5阶段", AREA_1),
    display(400001456, "绿都格罗兹尼6阶段", AREA_1),
    display(400001457, "绿都格罗兹尼7阶段", AREA_1),
    display(400001458, "绿都格罗兹尼8阶段", AREA_1),
    display(400001459, "绿都格罗兹尼9阶段", AREA_1),
    display(400001460, "绿都格罗兹尼10阶段", AREA_1),
    display(400001461, "堕落的盗贼1阶段", AREA_1),
    display(400001462, "堕落的盗贼2阶段", AREA_1),
    display(400001463, "堕落的盗贼3阶段", AREA_1),
    display(400001464, "堕落的盗贼4阶段", AREA_1),
    display(400001465, "堕落的盗贼5阶段", AREA_1),
    display(400001466, "堕落的盗贼6阶段", AREA_1),
    display(400001467, "堕落的盗贼7阶段", AREA_1),
    display(400001468, "堕落的盗贼8阶段", AREA_1),
    display(400001469, "堕落的盗贼9阶段", AREA_1),
    display(400001470, "堕落的盗贼10阶段", AREA_1),
    display(400001471, "迷乱之村哈穆林1阶段", AREA_1),
    display(400001472, "迷乱之村哈穆林2阶段", AREA_1),
    display(400001473, "迷乱之村哈穆林3阶段", AREA_1),
    display(400001474, "迷乱之村哈穆林4阶段", AREA_1),
    display(400001475, "迷乱之村哈穆林5阶段", AREA_1),
    display(400001476, "迷乱之村哈穆林6阶段", AREA_1),
    display(400001477, "迷乱之村哈穆林7阶段", AREA_1),
    display(400001478, "迷乱之村哈穆林8阶段", AREA_1),
    display(400001479, "迷乱之村哈穆林9阶段", AREA_1),
    display(400001480, "迷乱之村哈穆林10阶段", AREA_1),
    display(400001481, "血蝴蝶之舞1阶段", AREA_1),
    display(400001482, "血蝴蝶之舞2阶段", AREA_1),
    display(400001483, "血蝴蝶之舞3阶段", AREA_1),
    display(400001484, "血蝴蝶之舞4阶段", AREA_1),
    display(400001485, "血蝴蝶之舞5阶段", AREA_1),
    display(400001486, "血蝴蝶之舞6阶段", AREA_1),
    display(400001487, "血蝴蝶之舞7阶段", AREA_1),
    display(400001488, "血蝴蝶之舞8阶段", AREA_1),
    display(400001489, "血蝴蝶之舞9阶段", AREA_1),
    display(400001490, "血蝴蝶之舞10阶段", AREA_1),
    display(400001491, "疑惑之村1阶段", AREA_1),
    display(400001492, "疑惑之村2阶段", AREA_1),
    display(400001493, "疑惑之村3阶段", AREA_1),
    display(400001494, "疑惑之村4阶段", AREA_1),
    display(400001495, "疑惑之村5阶段", AREA_1),
    display(400001496, "疑惑之村6阶段", AREA_1),
    display(400001497, "疑惑之村7阶段", AREA_1),
    display(400001498, "疑惑之村8阶段", AREA_1),
    display(400001499, "疑惑之村9阶段", AREA_1),
    display(400001500, "疑惑之村10阶段", AREA_1),
    display(400001501, "时间广场1阶段", AREA_2),
    display(400001502, "时间广场2阶段", AREA_2),
    display(400001503, "时间广场3阶段", AREA_2),
    display(400001504, "时间广场4阶段", AREA_2),
    display(400001505, "时间广场5阶段", AREA_2),
    display(400001506, "时间广场6阶段", AREA_2),
    display(400001507, "时间广场7阶段", AREA_2),
    display(400001508, "时间广场8阶段", AREA_2),
    display(400001509, "时间广场9阶段", AREA_2),
    display(400001510, "时间广场10阶段", AREA_2),
    display(400001511, "兽人峡谷1阶段", AREA_2),
    display(400001512, "兽人峡谷2阶段", AREA_2),
    display(400001513, "兽人峡谷3阶段", AREA_2),
    display(400001514, "兽人峡谷4阶段", AREA_2),
    display(400001515, "兽人峡谷5阶段", AREA_2),
    display(400001516, "兽人峡谷6阶段", AREA_2),
    display(400001517, "兽人峡谷7阶段", AREA_2),
    display(400001518, "兽人峡谷8阶段", AREA_2),
    display(400001519, "兽人峡谷9阶段", AREA_2),
    display(400001520, "兽人峡谷10阶段", AREA_2),
    display(400001521, "恐怖的栖息地1阶段", AREA_2),
    display(400001522, "恐怖的栖息地2阶段", AREA_2),
    display(400001523, "恐怖的栖息地3阶段", AREA_2),
    display(400001524, "恐怖的栖息地4阶段", AREA_2),
    display(400001525, "恐怖的栖息地5阶段", AREA_2),
    display(400001526, "恐怖的栖息地6阶段", AREA_2),
    display(400001527, "恐怖的栖息地7阶段", AREA_2),
    display(400001528, "恐怖的栖息地8阶段", AREA_2),
    display(400001529, "恐怖的栖息地9阶段", AREA_2),
    display(400001530, "恐怖的栖息地10阶段", AREA_2),
    display(400001531, "疾风地带1阶段", AREA_2),
    display(400001532, "疾风地带2阶段", AREA_2),
    display(400001533, "疾风地带3阶段", AREA_2),
    display(400001534, "疾风地带4阶段", AREA_2),
    display(400001535, "疾风地带5阶段", AREA_2),
    display(400001536, "疾风地带6阶段", AREA_2),
    display(400001537, "疾风地带7阶段", AREA_2),
    display(400001538, "疾风地带8阶段", AREA_2),
    display(400001539, "疾风地带9阶段", AREA_2),
    display(400001540, "疾风地带10阶段", AREA_2),
    display(400001541, "红色魔女之森1阶段", AREA_2),
    display(400001542, "红色魔女之森2阶段", AREA_2),
    display(400001543, "红色魔女之森3阶段", AREA_2),
    display(400001544, "红色魔女之森4阶段", AREA_2),
    display(400001545, "红色魔女之森5阶段", AREA_2),
    display(400001546, "红色魔女之森6阶段", AREA_2),
    display(400001547, "红色魔女之森7阶段", AREA_2),
    display(400001548, "红色魔女之森8阶段", AREA_2),
    display(400001549, "红色魔女之森9阶段", AREA_2),
    display(400001550, "红色魔女之森10阶段", AREA_2),
    display(100002457, "克劳威尔领地", None),
    display(100002458, "灰地沙漠", None),
    display(100002459, "无名镇", None),
    display(100002460, "灰地沙漠", None),
    display(100002461, "巨型蚁穴", None),
    display(100002462, "夏特利", None),
    display(100002463, "风雪山脊", None),
    display(100002464, "风雪山脊", None),
    display(100002465, "风雪山脊", None),
    display(100002466, "绝密区域", None),
    display(100002467, "格兰之森深处", None),
    display(100002468, "格兰之森深处", None),
    display(100002469, "帝国监狱", None),
];

/// Read the exact static source label for a dungeon identifier.
/// Unknown IDs return None; repeated names never identify a dungeon.
pub fn source_display(dungeon: u32) -> Option<SourceDisplayMetadata> {
    DISPLAY_LABELS
        .iter()
        .find(|row| row.dungeon == dungeon)
        .copied()
}

/// Original fd72 BladeSongDungeons.cs (1ddfe91ae1e0dab3b6eb15e67b62501fc9f8828b),
/// BladeSongCatalog.cs (c16cea7d1c37d7fe3bffb76bb91e519281b8614f), and the
/// blade-dungeon-layouts.json (51797844cef3eeaec449e732390c29d3defe6a49).
/// Source recommendation and room-basis labels, never player level or gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BladeStageLevelLabel {
    pub stage: u8,
    pub basis_level: u8,
    pub recommended_min: u8,
    pub recommended_max: u8,
}

const BLADE_STAGE_LEVEL_LABELS: [(u8, u8, u8); 10] = [
    (20, 17, 27),
    (35, 28, 36),
    (45, 37, 45),
    (55, 46, 53),
    (65, 54, 62),
    (75, 63, 71),
    (85, 72, 81),
    (95, 82, 91),
    (110, 92, 99),
    (120, 100, 100),
];

fn stage_level_label(stage: u8) -> Option<BladeStageLevelLabel> {
    let &(basis_level, recommended_min, recommended_max) =
        BLADE_STAGE_LEVEL_LABELS.get(usize::from(stage.checked_sub(1)?))?;
    Some(BladeStageLevelLabel {
        stage,
        basis_level,
        recommended_min,
        recommended_max,
    })
}

/// The ten activity stages have a recommendation table. Scenario maps do
/// not use those stage labels, and unknown maps never acquire a default.
pub fn source_stage_level_label(dungeon: u32) -> Option<BladeStageLevelLabel> {
    let row = layout(dungeon)?;
    if row.kind != LayoutKind::Activity {
        return None;
    }
    stage_level_label(row.source_stage)
}

/// A source recommendation-table label, not a level or route decision.
pub fn recommended_stage_label(level: u8) -> Option<BladeStageLevelLabel> {
    let index = BLADE_STAGE_LEVEL_LABELS
        .iter()
        .position(|&(_, lo, hi)| (lo..=hi).contains(&level))?;
    stage_level_label(u8::try_from(index + 1).ok()?)
}
