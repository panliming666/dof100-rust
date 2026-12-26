//! Static CN100 Sirocco raid map metadata only.
//! Source: C# bd056dc, sirocco-raid-layouts.json (577076441284ed378aaa1b3d7cace4a896c454de).
//! Dungeons with equal room coordinates remain distinct original IDs.
//! No raid phase, admission, movement, combat or reward behavior is encoded.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomMetadata {
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutMetadata {
    pub dungeon: u32,
    pub first_map: u32,
    pub boss_map: u32,
    pub rooms: &'static [RoomMetadata],
}

const fn room(map: u32, x: u8, y: u8) -> RoomMetadata {
    RoomMetadata { map, x, y }
}

const fn descriptor(
    dungeon: u32,
    first_map: u32,
    boss_map: u32,
    rooms: &'static [RoomMetadata],
) -> LayoutMetadata {
    LayoutMetadata {
        dungeon,
        first_map,
        boss_map,
        rooms,
    }
}

const ROOMS_0: &[RoomMetadata] = &[
    room(100000709, 0, 1),
    room(100000710, 1, 1),
    room(100000711, 2, 1),
    room(100000712, 3, 1),
    room(100000713, 3, 0),
];

const ROOMS_1: &[RoomMetadata] = &[
    room(100000709, 0, 1),
    room(100000710, 1, 1),
    room(100000770, 2, 1),
    room(100000712, 3, 1),
    room(100000773, 3, 0),
];

const ROOMS_2: &[RoomMetadata] = &[
    room(100000709, 0, 1),
    room(100000710, 1, 1),
    room(100000771, 2, 1),
    room(100000712, 3, 1),
    room(100000774, 3, 0),
];

const ROOMS_3: &[RoomMetadata] = &[
    room(100000709, 0, 1),
    room(100000710, 1, 1),
    room(100000772, 2, 1),
    room(100000712, 3, 1),
    room(100000775, 3, 0),
];

const ROOMS_4: &[RoomMetadata] = &[
    room(100000714, 0, 0),
    room(100000715, 1, 0),
    room(100000716, 1, 1),
    room(100000717, 2, 1),
    room(100000718, 2, 0),
    room(100000719, 3, 0),
    room(100000720, 3, 1),
];

const ROOMS_5: &[RoomMetadata] = &[
    room(100000721, 0, 0),
    room(100000722, 1, 0),
    room(100000723, 2, 0),
    room(100000724, 3, 0),
    room(100000725, 4, 0),
    room(100000729, 0, 1),
    room(100000730, 1, 1),
    room(100000731, 2, 1),
    room(100000732, 3, 1),
    room(100000733, 4, 1),
];

const ROOMS_6: &[RoomMetadata] = &[
    room(100000734, 0, 0),
    room(100000735, 1, 0),
    room(100000736, 2, 0),
    room(100000737, 3, 0),
    room(100000738, 4, 0),
];

const ROOMS_7: &[RoomMetadata] = &[
    room(100000739, 0, 0),
    room(100000740, 1, 0),
    room(100000741, 2, 0),
    room(100000742, 3, 0),
    room(100000743, 4, 0),
];

const ROOMS_8: &[RoomMetadata] = &[
    room(100000744, 0, 0),
    room(100000745, 1, 0),
    room(100000746, 2, 0),
    room(100000747, 3, 0),
];

const ROOMS_9: &[RoomMetadata] = &[
    room(100000751, 3, 0),
    room(100000750, 2, 0),
    room(100000749, 1, 0),
    room(100000748, 0, 0),
];

const ROOMS_10: &[RoomMetadata] = &[
    room(100000752, 0, 0),
    room(100000753, 0, 1),
    room(100000754, 0, 2),
    room(100000755, 0, 3),
];

const ROOMS_11: &[RoomMetadata] = &[
    room(100000759, 0, 3),
    room(100000758, 0, 2),
    room(100000757, 0, 1),
    room(100000756, 0, 0),
];

const ROOMS_12: &[RoomMetadata] = &[room(100000760, 0, 0), room(100000761, 1, 0)];

const ROOMS_13: &[RoomMetadata] = &[room(100000762, 1, 0), room(100000763, 0, 0)];

const ROOMS_14: &[RoomMetadata] = &[
    room(100000764, 0, 0),
    room(100000765, 1, 0),
    room(100000766, 2, 0),
];

const ROOMS_15: &[RoomMetadata] = &[
    room(100000767, 2, 0),
    room(100000768, 1, 0),
    room(100000769, 0, 0),
];

const ROOMS_16: &[RoomMetadata] = &[
    room(100000831, 0, 0),
    room(100000832, 1, 0),
    room(100000833, 2, 0),
    room(100000834, 3, 0),
    room(100000843, 0, 1),
    room(100000844, 1, 1),
    room(100000845, 2, 1),
    room(100000846, 3, 1),
];

const ROOMS_17: &[RoomMetadata] = &[room(100000847, 0, 0), room(100000848, 1, 0)];

const ROOMS_18: &[RoomMetadata] = &[room(100000849, 0, 0), room(100000850, 1, 0)];

const ROOMS_19: &[RoomMetadata] = &[room(100000851, 0, 0), room(100000852, 1, 0)];

const ROOMS_20: &[RoomMetadata] = &[room(100000853, 0, 0), room(100000854, 1, 0)];

const ROOMS_21: &[RoomMetadata] = &[room(100000861, 0, 0), room(100000862, 1, 0)];

const ROOMS_22: &[RoomMetadata] = &[room(100000863, 0, 0), room(100000864, 1, 0)];

const ROOMS_23: &[RoomMetadata] = &[room(100000865, 0, 0), room(100000866, 1, 0)];

const ROOMS_24: &[RoomMetadata] = &[
    room(100000776, 0, 0),
    room(100000777, 1, 0),
    room(100000778, 2, 0),
    room(100000779, 3, 0),
    room(100000780, 0, 1),
    room(100000781, 1, 1),
    room(100000782, 2, 1),
    room(100000783, 3, 1),
    room(100000784, 0, 2),
    room(100000785, 1, 2),
    room(100000786, 2, 2),
    room(100000787, 3, 2),
    room(100000788, 0, 3),
    room(100000869, 1, 3),
    room(100000855, 2, 3),
    room(100000856, 3, 3),
];

const ROOMS_25: &[RoomMetadata] = &[room(100000857, 0, 0), room(100000858, 1, 0)];

const ROOMS_26: &[RoomMetadata] = &[room(100000859, 0, 0), room(100000860, 1, 0)];

const ROOMS_27: &[RoomMetadata] = &[
    room(100001337, 0, 1),
    room(100001338, 1, 1),
    room(100001339, 2, 1),
    room(100001340, 3, 1),
    room(100001341, 3, 0),
];

const ROOMS_28: &[RoomMetadata] = &[
    room(100001337, 0, 1),
    room(100001338, 1, 1),
    room(100001342, 2, 1),
    room(100001340, 3, 1),
    room(100001345, 3, 0),
];

const ROOMS_29: &[RoomMetadata] = &[
    room(100001337, 0, 1),
    room(100001338, 1, 1),
    room(100001343, 2, 1),
    room(100001340, 3, 1),
    room(100001346, 3, 0),
];

const ROOMS_30: &[RoomMetadata] = &[
    room(100001337, 0, 1),
    room(100001338, 1, 1),
    room(100001344, 2, 1),
    room(100001340, 3, 1),
    room(100001347, 3, 0),
];

const ROOMS_31: &[RoomMetadata] = &[
    room(100001348, 0, 0),
    room(100001349, 1, 0),
    room(100001350, 1, 1),
    room(100001351, 2, 1),
    room(100001352, 2, 0),
    room(100001353, 3, 0),
    room(100001354, 3, 1),
];

const ROOMS_32: &[RoomMetadata] = &[
    room(100001355, 0, 0),
    room(100001356, 1, 0),
    room(100001357, 2, 0),
    room(100001358, 3, 0),
    room(100001359, 4, 0),
    room(100001363, 0, 1),
    room(100001364, 1, 1),
    room(100001365, 2, 1),
    room(100001366, 3, 1),
    room(100001367, 4, 1),
];

const ROOMS_33: &[RoomMetadata] = &[
    room(100001368, 0, 0),
    room(100001369, 1, 0),
    room(100001370, 2, 0),
    room(100001371, 3, 0),
    room(100001372, 4, 0),
];

const ROOMS_34: &[RoomMetadata] = &[
    room(100001373, 0, 0),
    room(100001374, 1, 0),
    room(100001375, 2, 0),
    room(100001376, 3, 0),
    room(100001377, 4, 0),
];

const ROOMS_35: &[RoomMetadata] = &[
    room(100001386, 0, 0),
    room(100001387, 0, 1),
    room(100001388, 0, 2),
    room(100001389, 0, 3),
];

const ROOMS_36: &[RoomMetadata] = &[
    room(100001393, 0, 3),
    room(100001392, 0, 2),
    room(100001391, 0, 1),
    room(100001390, 0, 0),
];

const ROOMS_37: &[RoomMetadata] = &[
    room(100001378, 0, 0),
    room(100001379, 1, 0),
    room(100001380, 2, 0),
    room(100001381, 3, 0),
];

const ROOMS_38: &[RoomMetadata] = &[
    room(100001385, 3, 0),
    room(100001384, 2, 0),
    room(100001383, 1, 0),
    room(100001382, 0, 0),
];

const ROOMS_39: &[RoomMetadata] = &[room(100001394, 0, 0), room(100001395, 1, 0)];

const ROOMS_40: &[RoomMetadata] = &[room(100001396, 1, 0), room(100001397, 0, 0)];

const ROOMS_41: &[RoomMetadata] = &[
    room(100001398, 0, 0),
    room(100001399, 1, 0),
    room(100001400, 2, 0),
];

const ROOMS_42: &[RoomMetadata] = &[
    room(100001401, 2, 0),
    room(100001402, 1, 0),
    room(100001403, 0, 0),
];

const ROOMS_43: &[RoomMetadata] = &[
    room(100001404, 0, 0),
    room(100001405, 1, 0),
    room(100001406, 2, 0),
    room(100001407, 3, 0),
    room(100001416, 0, 1),
    room(100001417, 1, 1),
    room(100001418, 2, 1),
    room(100001419, 3, 1),
];

const ROOMS_44: &[RoomMetadata] = &[room(100001468, 0, 0), room(100001469, 1, 0)];

const ROOMS_45: &[RoomMetadata] = &[room(100001470, 0, 0), room(100001471, 1, 0)];

const ROOMS_46: &[RoomMetadata] = &[room(100001472, 0, 0), room(100001473, 1, 0)];

const ROOMS_47: &[RoomMetadata] = &[room(100001474, 0, 0), room(100001475, 1, 0)];

const ROOMS_48: &[RoomMetadata] = &[room(100001496, 0, 0), room(100001497, 1, 0)];

const ROOMS_49: &[RoomMetadata] = &[room(100001498, 0, 0), room(100001499, 1, 0)];

const ROOMS_50: &[RoomMetadata] = &[room(100001500, 0, 0), room(100001501, 1, 0)];

const ROOMS_51: &[RoomMetadata] = &[
    room(100001482, 0, 0),
    room(100001483, 1, 0),
    room(100001484, 2, 0),
    room(100001485, 3, 0),
    room(100001486, 0, 1),
    room(100001487, 1, 1),
    room(100001488, 2, 1),
    room(100001489, 3, 1),
    room(100001490, 0, 2),
    room(100001491, 1, 2),
    room(100001492, 2, 2),
    room(100001493, 3, 2),
    room(100001494, 0, 3),
    room(100001495, 1, 3),
    room(100001476, 2, 3),
    room(100001477, 3, 3),
];

const ROOMS_52: &[RoomMetadata] = &[room(100001478, 0, 0), room(100001479, 1, 0)];

const ROOMS_53: &[RoomMetadata] = &[room(100001480, 0, 0), room(100001481, 1, 0)];

const ROOMS_54: &[RoomMetadata] = &[
    room(100001504, 0, 0),
    room(100001505, 1, 0),
    room(100001508, 2, 0),
];

const ROOMS_55: &[RoomMetadata] = &[
    room(100001530, 0, 1),
    room(100001531, 1, 1),
    room(100001532, 2, 1),
    room(100001533, 3, 1),
    room(100001534, 3, 0),
];

const ROOMS_56: &[RoomMetadata] = &[
    room(100001530, 0, 1),
    room(100001531, 1, 1),
    room(100001535, 2, 1),
    room(100001533, 3, 1),
    room(100001538, 3, 0),
];

const ROOMS_57: &[RoomMetadata] = &[
    room(100001530, 0, 1),
    room(100001531, 1, 1),
    room(100001536, 2, 1),
    room(100001533, 3, 1),
    room(100001539, 3, 0),
];

const ROOMS_58: &[RoomMetadata] = &[
    room(100001530, 0, 1),
    room(100001531, 1, 1),
    room(100001537, 2, 1),
    room(100001533, 3, 1),
    room(100001540, 3, 0),
];

const ROOMS_59: &[RoomMetadata] = &[
    room(100001541, 0, 0),
    room(100001542, 1, 0),
    room(100001543, 1, 1),
    room(100001544, 2, 1),
    room(100001545, 2, 0),
    room(100001546, 3, 0),
    room(100001547, 3, 1),
];

const ROOMS_60: &[RoomMetadata] = &[
    room(100001548, 0, 0),
    room(100001549, 1, 0),
    room(100001550, 2, 0),
    room(100001551, 3, 0),
    room(100001552, 4, 0),
    room(100001556, 0, 1),
    room(100001557, 1, 1),
    room(100001558, 2, 1),
    room(100001559, 3, 1),
    room(100001560, 4, 1),
];

const ROOMS_61: &[RoomMetadata] = &[
    room(100001561, 0, 0),
    room(100001562, 1, 0),
    room(100001563, 2, 0),
    room(100001564, 3, 0),
    room(100001565, 4, 0),
];

const ROOMS_62: &[RoomMetadata] = &[
    room(100001566, 0, 0),
    room(100001567, 1, 0),
    room(100001568, 2, 0),
    room(100001569, 3, 0),
    room(100001570, 4, 0),
];

const ROOMS_63: &[RoomMetadata] = &[
    room(100001579, 0, 0),
    room(100001580, 0, 1),
    room(100001581, 0, 2),
    room(100001582, 0, 3),
];

const ROOMS_64: &[RoomMetadata] = &[
    room(100001586, 0, 3),
    room(100001585, 0, 2),
    room(100001584, 0, 1),
    room(100001583, 0, 0),
];

const ROOMS_65: &[RoomMetadata] = &[
    room(100001571, 0, 0),
    room(100001572, 1, 0),
    room(100001573, 2, 0),
    room(100001574, 3, 0),
];

const ROOMS_66: &[RoomMetadata] = &[
    room(100001578, 3, 0),
    room(100001577, 2, 0),
    room(100001576, 1, 0),
    room(100001575, 0, 0),
];

const ROOMS_67: &[RoomMetadata] = &[room(100001587, 0, 0), room(100001588, 1, 0)];

const ROOMS_68: &[RoomMetadata] = &[room(100001589, 1, 0), room(100001590, 0, 0)];

const ROOMS_69: &[RoomMetadata] = &[
    room(100001591, 0, 0),
    room(100001592, 1, 0),
    room(100001593, 2, 0),
];

const ROOMS_70: &[RoomMetadata] = &[
    room(100001594, 2, 0),
    room(100001595, 1, 0),
    room(100001596, 0, 0),
];

const ROOMS_71: &[RoomMetadata] = &[
    room(100001597, 0, 0),
    room(100001598, 1, 0),
    room(100001599, 2, 0),
    room(100001600, 3, 0),
    room(100001609, 0, 1),
    room(100001610, 1, 1),
    room(100001611, 2, 1),
    room(100001612, 3, 1),
];

const ROOMS_72: &[RoomMetadata] = &[room(100001661, 0, 0), room(100001662, 1, 0)];

const ROOMS_73: &[RoomMetadata] = &[room(100001663, 0, 0), room(100001664, 1, 0)];

const ROOMS_74: &[RoomMetadata] = &[room(100001665, 0, 0), room(100001666, 1, 0)];

const ROOMS_75: &[RoomMetadata] = &[room(100001667, 0, 0), room(100001668, 1, 0)];

const ROOMS_76: &[RoomMetadata] = &[room(100001689, 0, 0), room(100001690, 1, 0)];

const ROOMS_77: &[RoomMetadata] = &[room(100001691, 0, 0), room(100001692, 1, 0)];

const ROOMS_78: &[RoomMetadata] = &[room(100001693, 0, 0), room(100001694, 1, 0)];

const ROOMS_79: &[RoomMetadata] = &[
    room(100001675, 0, 0),
    room(100001676, 1, 0),
    room(100001677, 2, 0),
    room(100001678, 3, 0),
    room(100001679, 0, 1),
    room(100001680, 1, 1),
    room(100001681, 2, 1),
    room(100001682, 3, 1),
    room(100001683, 0, 2),
    room(100001684, 1, 2),
    room(100001685, 2, 2),
    room(100001686, 3, 2),
    room(100001687, 0, 3),
    room(100001688, 1, 3),
    room(100001669, 2, 3),
    room(100001670, 3, 3),
];

const ROOMS_80: &[RoomMetadata] = &[room(100001671, 0, 0), room(100001672, 1, 0)];

const ROOMS_81: &[RoomMetadata] = &[room(100001673, 0, 0), room(100001674, 1, 0)];

const ROOMS_82: &[RoomMetadata] = &[
    room(100001964, 2, 0),
    room(100001963, 1, 0),
    room(100001962, 0, 0),
];

const ROOMS_83: &[RoomMetadata] = &[
    room(100001959, 0, 0),
    room(100001960, 1, 0),
    room(100001961, 2, 0),
];

pub const LAYOUTS: [LayoutMetadata; 123] = [
    descriptor(100000231, 100000709, 100000713, ROOMS_0),
    descriptor(100000232, 100000709, 100000773, ROOMS_1),
    descriptor(100000233, 100000709, 100000774, ROOMS_2),
    descriptor(100000234, 100000709, 100000775, ROOMS_3),
    descriptor(100000235, 100000714, 100000720, ROOMS_4),
    descriptor(100000236, 100000721, 100000733, ROOMS_5),
    descriptor(100000237, 100000734, 100000738, ROOMS_6),
    descriptor(100000238, 100000739, 100000743, ROOMS_7),
    descriptor(100000239, 100000744, 100000747, ROOMS_8),
    descriptor(100000240, 100000751, 100000748, ROOMS_9),
    descriptor(100000241, 100000752, 100000755, ROOMS_10),
    descriptor(100000242, 100000759, 100000756, ROOMS_11),
    descriptor(100000243, 100000760, 100000761, ROOMS_12),
    descriptor(100000244, 100000762, 100000763, ROOMS_13),
    descriptor(100000245, 100000764, 100000766, ROOMS_14),
    descriptor(100000246, 100000767, 100000769, ROOMS_15),
    descriptor(100000261, 100000831, 100000846, ROOMS_16),
    descriptor(100000262, 100000831, 100000846, ROOMS_16),
    descriptor(100000263, 100000831, 100000846, ROOMS_16),
    descriptor(100000264, 100000831, 100000846, ROOMS_16),
    descriptor(100000265, 100000847, 100000848, ROOMS_17),
    descriptor(100000266, 100000849, 100000850, ROOMS_18),
    descriptor(100000267, 100000851, 100000852, ROOMS_19),
    descriptor(100000268, 100000853, 100000854, ROOMS_20),
    descriptor(100000269, 100000861, 100000862, ROOMS_21),
    descriptor(100000270, 100000863, 100000864, ROOMS_22),
    descriptor(100000271, 100000865, 100000866, ROOMS_23),
    descriptor(100000272, 100000776, 100000777, ROOMS_24),
    descriptor(100000273, 100000857, 100000858, ROOMS_25),
    descriptor(100000274, 100000859, 100000860, ROOMS_26),
    descriptor(100000343, 100001337, 100001341, ROOMS_27),
    descriptor(100000344, 100001337, 100001345, ROOMS_28),
    descriptor(100000345, 100001337, 100001346, ROOMS_29),
    descriptor(100000346, 100001337, 100001347, ROOMS_30),
    descriptor(100000347, 100001348, 100001354, ROOMS_31),
    descriptor(100000348, 100001355, 100001367, ROOMS_32),
    descriptor(100000349, 100001368, 100001372, ROOMS_33),
    descriptor(100000350, 100001373, 100001377, ROOMS_34),
    descriptor(100000351, 100001386, 100001389, ROOMS_35),
    descriptor(100000352, 100001393, 100001390, ROOMS_36),
    descriptor(100000353, 100001378, 100001381, ROOMS_37),
    descriptor(100000354, 100001385, 100001382, ROOMS_38),
    descriptor(100000355, 100001394, 100001395, ROOMS_39),
    descriptor(100000356, 100001396, 100001397, ROOMS_40),
    descriptor(100000357, 100001398, 100001400, ROOMS_41),
    descriptor(100000358, 100001401, 100001403, ROOMS_42),
    descriptor(100000359, 100001404, 100001419, ROOMS_43),
    descriptor(100000360, 100001404, 100001419, ROOMS_43),
    descriptor(100000361, 100001404, 100001419, ROOMS_43),
    descriptor(100000362, 100001404, 100001419, ROOMS_43),
    descriptor(100000363, 100001468, 100001469, ROOMS_44),
    descriptor(100000364, 100001470, 100001471, ROOMS_45),
    descriptor(100000365, 100001472, 100001473, ROOMS_46),
    descriptor(100000366, 100001474, 100001475, ROOMS_47),
    descriptor(100000367, 100001496, 100001497, ROOMS_48),
    descriptor(100000368, 100001498, 100001499, ROOMS_49),
    descriptor(100000369, 100001500, 100001501, ROOMS_50),
    descriptor(100000370, 100001482, 100001483, ROOMS_51),
    descriptor(100000371, 100001478, 100001479, ROOMS_52),
    descriptor(100000372, 100001480, 100001481, ROOMS_53),
    descriptor(100000374, 100001504, 100001508, ROOMS_54),
    descriptor(100000387, 100001530, 100001534, ROOMS_55),
    descriptor(100000388, 100001530, 100001538, ROOMS_56),
    descriptor(100000389, 100001530, 100001539, ROOMS_57),
    descriptor(100000390, 100001530, 100001540, ROOMS_58),
    descriptor(100000391, 100001541, 100001547, ROOMS_59),
    descriptor(100000392, 100001548, 100001560, ROOMS_60),
    descriptor(100000393, 100001561, 100001565, ROOMS_61),
    descriptor(100000394, 100001566, 100001570, ROOMS_62),
    descriptor(100000395, 100001579, 100001582, ROOMS_63),
    descriptor(100000396, 100001586, 100001583, ROOMS_64),
    descriptor(100000397, 100001571, 100001574, ROOMS_65),
    descriptor(100000398, 100001578, 100001575, ROOMS_66),
    descriptor(100000399, 100001587, 100001588, ROOMS_67),
    descriptor(100000400, 100001589, 100001590, ROOMS_68),
    descriptor(100000401, 100001591, 100001593, ROOMS_69),
    descriptor(100000402, 100001594, 100001596, ROOMS_70),
    descriptor(100000403, 100001597, 100001612, ROOMS_71),
    descriptor(100000404, 100001597, 100001612, ROOMS_71),
    descriptor(100000405, 100001597, 100001612, ROOMS_71),
    descriptor(100000406, 100001597, 100001612, ROOMS_71),
    descriptor(100000407, 100001661, 100001662, ROOMS_72),
    descriptor(100000408, 100001663, 100001664, ROOMS_73),
    descriptor(100000409, 100001665, 100001666, ROOMS_74),
    descriptor(100000410, 100001667, 100001668, ROOMS_75),
    descriptor(100000411, 100001689, 100001690, ROOMS_76),
    descriptor(100000412, 100001691, 100001692, ROOMS_77),
    descriptor(100000413, 100001693, 100001694, ROOMS_78),
    descriptor(100000414, 100001675, 100001676, ROOMS_79),
    descriptor(100000415, 100001671, 100001672, ROOMS_80),
    descriptor(100000416, 100001673, 100001674, ROOMS_81),
    descriptor(100000447, 100001530, 100001534, ROOMS_55),
    descriptor(100000448, 100001530, 100001538, ROOMS_56),
    descriptor(100000449, 100001530, 100001539, ROOMS_57),
    descriptor(100000450, 100001530, 100001540, ROOMS_58),
    descriptor(100000451, 100001541, 100001547, ROOMS_59),
    descriptor(100000452, 100001548, 100001560, ROOMS_60),
    descriptor(100000453, 100001561, 100001565, ROOMS_61),
    descriptor(100000454, 100001566, 100001570, ROOMS_62),
    descriptor(100000455, 100001579, 100001582, ROOMS_63),
    descriptor(100000456, 100001586, 100001583, ROOMS_64),
    descriptor(100000457, 100001571, 100001574, ROOMS_65),
    descriptor(100000458, 100001578, 100001575, ROOMS_66),
    descriptor(100000459, 100001587, 100001588, ROOMS_67),
    descriptor(100000460, 100001589, 100001590, ROOMS_68),
    descriptor(100000461, 100001591, 100001593, ROOMS_69),
    descriptor(100000462, 100001594, 100001596, ROOMS_70),
    descriptor(100000463, 100001597, 100001612, ROOMS_71),
    descriptor(100000464, 100001597, 100001612, ROOMS_71),
    descriptor(100000465, 100001597, 100001612, ROOMS_71),
    descriptor(100000466, 100001597, 100001612, ROOMS_71),
    descriptor(100000467, 100001661, 100001662, ROOMS_72),
    descriptor(100000468, 100001663, 100001664, ROOMS_73),
    descriptor(100000469, 100001665, 100001666, ROOMS_74),
    descriptor(100000470, 100001667, 100001668, ROOMS_75),
    descriptor(100000471, 100001689, 100001690, ROOMS_76),
    descriptor(100000472, 100001691, 100001692, ROOMS_77),
    descriptor(100000473, 100001693, 100001694, ROOMS_78),
    descriptor(100000474, 100001675, 100001676, ROOMS_79),
    descriptor(100000475, 100001671, 100001672, ROOMS_80),
    descriptor(100000476, 100001673, 100001674, ROOMS_81),
    descriptor(100000549, 100001964, 100001962, ROOMS_82),
    descriptor(100000550, 100001959, 100001961, ROOMS_83),
];

pub fn layout(dungeon: u32) -> Option<&'static LayoutMetadata> {
    LAYOUTS.iter().find(|row| row.dungeon == dungeon)
}

/// Exact source display name for the separate Sirocco conquest catalogue.
/// C# 246b876, sirocco-challenge-layouts.json (21d442b1bd7ba3dc2730e6f067160d7c91852af4).
/// These labels are not part of the 123 raid layouts above and do not
/// express availability, route order, mode selection or gameplay authority.
pub const fn conquest_source_display_name(dungeon: u32) -> Option<&'static str> {
    match dungeon {
        100000531 => Some("法则之境"),
        100000532 => Some("知性之境"),
        100000533 => Some("苦难之境"),
        100000534 => Some("悬空之城"),
        100000535 => Some("真理的无欲之棺"),
        100000536 => Some("真理的意识之棺 : 莱斯特"),
        100000537 => Some("真理的意识之棺 : 拉维茜"),
        100000538 => Some("真理的意识之棺 : 吉里"),
        100000539 => Some("阴影之棺"),
        _ => None,
    }
}
