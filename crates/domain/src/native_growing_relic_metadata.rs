//! 原成长圣物静态来源记录。不是开盒、分类或职业资格判断。

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalGrowingRelicSource {
    pub source: u32,
    pub forge_raw: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalGrowingRelicChildRelation {
    pub source: u32,
    pub child: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalGrowingRelicJobDeclaration {
    pub source: u32,
    /// 原 Allowed 条件明示的 job 编号，只作源描述。
    pub job_code_raw: u32,
}

const SOURCES: [(u32, u32); 72] = [
    (10314743, 3),
    (10314744, 0),
    (10314745, 0),
    (10314778, 0),
    (10314811, 3),
    (10314812, 0),
    (10314996, 3),
    (10314997, 0),
    (10315300, 3),
    (10315301, 0),
    (10315913, 3),
    (10315914, 0),
    (10316400, 3),
    (10316401, 0),
    (10317057, 3),
    (10317058, 0),
    (10318020, 3),
    (10318021, 0),
    (10318675, 3),
    (10318676, 0),
    (10319550, 3),
    (10319551, 0),
    (10319761, 3),
    (10319762, 0),
    (10320012, 3),
    (10320013, 0),
    (10321167, 3),
    (10321168, 0),
    (490014409, 5),
    (490014410, 0),
    (490014474, 5),
    (490014475, 0),
    (490016919, 0),
    (490017194, 5),
    (490017199, 0),
    (490017761, 0),
    (490018067, 5),
    (490018068, 0),
    (490018834, 5),
    (490018835, 0),
    (490019487, 5),
    (490019488, 0),
    (490020050, 5),
    (490020051, 0),
    (490020129, 5),
    (490020579, 5),
    (490020580, 0),
    (490020813, 5),
    (490020814, 0),
    (490021472, 0),
    (490021473, 5),
    (490021854, 0),
    (490021855, 5),
    (490022518, 5),
    (490022519, 0),
    (490022567, 5),
    (490022568, 0),
    (490023081, 5),
    (490023082, 0),
    (490023256, 5),
    (490023257, 0),
    (490024758, 5),
    (490024759, 0),
    (490025808, 5),
    (490025809, 0),
    (490706914, 0),
    (490706966, 5),
    (490706967, 5),
    (490706968, 5),
    (490706969, 5),
    (490709713, 5),
    (490709714, 0),
];

const EQUIPMENT_TEMPLATES: [u32; 69] = [
    100050949, 100060813, 100070750, 100080776, 100090572, 100100832, 100110780, 100120723,
    100130737, 100140548, 100150796, 100160714, 100170693, 100180699, 100190514, 100200770,
    100210739, 100220693, 100230702, 100240520, 100250793, 100260761, 100270695, 100280699,
    100290540, 101000878, 101011043, 101020822, 101030909, 101040605, 102000643, 102010698,
    102020600, 102030592, 102040650, 104000673, 104010656, 104020642, 104030658, 104040666,
    106000620, 106010644, 106020689, 106030721, 106040595, 108000616, 108010604, 108020516,
    108030629, 108040579, 109000581, 109010533, 109030508, 109040389, 114000320, 114010301,
    114020203, 114030203, 116000219, 116010196, 116020198, 116030233, 400300501, 400310499,
    400320501, 402000047, 402020047, 402030045, 402040047,
];

const CHILD_RELATIONS: [OriginalGrowingRelicChildRelation; 9] = [
    OriginalGrowingRelicChildRelation {
        source: 10314744,
        child: 10314743,
    },
    OriginalGrowingRelicChildRelation {
        source: 10314745,
        child: 10314743,
    },
    OriginalGrowingRelicChildRelation {
        source: 10314778,
        child: 10314743,
    },
    OriginalGrowingRelicChildRelation {
        source: 10314778,
        child: 10314744,
    },
    OriginalGrowingRelicChildRelation {
        source: 10314778,
        child: 10314745,
    },
    OriginalGrowingRelicChildRelation {
        source: 490706914,
        child: 490706966,
    },
    OriginalGrowingRelicChildRelation {
        source: 490706914,
        child: 490706967,
    },
    OriginalGrowingRelicChildRelation {
        source: 490706914,
        child: 490706968,
    },
    OriginalGrowingRelicChildRelation {
        source: 490706914,
        child: 490706969,
    },
];

const JOB_DECLARATIONS: [OriginalGrowingRelicJobDeclaration; 5] = [
    OriginalGrowingRelicJobDeclaration {
        source: 490706914,
        job_code_raw: 1,
    },
    OriginalGrowingRelicJobDeclaration {
        source: 490706966,
        job_code_raw: 1,
    },
    OriginalGrowingRelicJobDeclaration {
        source: 490706967,
        job_code_raw: 1,
    },
    OriginalGrowingRelicJobDeclaration {
        source: 490706968,
        job_code_raw: 1,
    },
    OriginalGrowingRelicJobDeclaration {
        source: 490706969,
        job_code_raw: 1,
    },
];

fn source_metadata(row: (u32, u32)) -> OriginalGrowingRelicSource {
    let (source, forge_raw) = row;
    OriginalGrowingRelicSource { source, forge_raw }
}

pub fn original_growing_relic_source(source: u32) -> Option<OriginalGrowingRelicSource> {
    SOURCES
        .binary_search_by_key(&source, |row| row.0)
        .ok()
        .map(|i| source_metadata(SOURCES[i]))
}

pub fn original_growing_relic_sources() -> impl ExactSizeIterator<Item = OriginalGrowingRelicSource>
{
    SOURCES.iter().copied().map(source_metadata)
}

pub fn original_growing_relic_equipment_templates() -> &'static [u32] {
    &EQUIPMENT_TEMPLATES
}

pub fn original_growing_relic_child_relations() -> &'static [OriginalGrowingRelicChildRelation] {
    &CHILD_RELATIONS
}

/// 未列来源仅表示没有这条显式原声明，不能推断其当前可用职业。
pub fn original_growing_relic_job_declarations() -> &'static [OriginalGrowingRelicJobDeclaration] {
    &JOB_DECLARATIONS
}
