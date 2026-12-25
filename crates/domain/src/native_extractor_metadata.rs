//! 原版副职业提取器工具、倍率和工具配方的静态描述。
//! 不执行提取、配方生产、资格判定或任何数值收益计算。

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalExtractorTool {
    pub template: u32,
    pub profession: u32,
    pub min_level: u32,
    pub rank: u32,
    pub min_exp_raw: u32,
    pub max_exp_raw: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalExtractorRate {
    pub tool: u32,
    pub rarity: u32,
    pub product: u32,
    /// 原 decimal 倍率精确数值，分母恒为 10000。
    pub scale_per_10000: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalExtractorRecipe {
    pub recipe: u32,
    pub profession: u32,
    pub rank: u32,
    pub product: u32,
    pub count: u32,
    /// 原始输入顺序；仅描述，不消耗。
    pub inputs: &'static [(u32, u32)],
}

type RawTool = (u32, u32, u32, u32, u32, u32);
const TOOLS: [RawTool; 18] = [
    (2600463, 2, 1, 1, 0, 1),
    (2600464, 2, 35, 3, 0, 1),
    (2600465, 2, 45, 5, 0, 1),
    (2600466, 2, 55, 7, 0, 1),
    (2600467, 2, 65, 9, 0, 1),
    (2600474, 4, 1, 1, 0, 1),
    (2600475, 4, 35, 3, 0, 1),
    (2600476, 4, 45, 5, 0, 1),
    (2600477, 4, 55, 7, 0, 1),
    (2600478, 4, 65, 9, 0, 1),
    (2600482, 1, 1, 1, 0, 1),
    (2600483, 1, 35, 3, 0, 1),
    (2600484, 1, 45, 5, 0, 1),
    (2600485, 1, 55, 7, 0, 1),
    (2600486, 1, 65, 9, 0, 1),
    (2600547, 2, 75, 11, 0, 1),
    (2600549, 4, 75, 11, 0, 1),
    (2600550, 1, 75, 11, 0, 1),
];
const RATES: [(u32, u32, u32, u32); 108] = [
    (2600463, 0, 2610024, 110),
    (2600463, 1, 2610024, 220),
    (2600463, 2, 2610024, 330),
    (2600463, 3, 2610024, 440),
    (2600463, 5, 2610024, 400),
    (2600463, 6, 2610024, 440),
    (2600464, 0, 2610024, 230),
    (2600464, 1, 2610024, 345),
    (2600464, 2, 2610024, 460),
    (2600464, 3, 2610024, 575),
    (2600464, 5, 2610024, 500),
    (2600464, 6, 2610024, 575),
    (2600465, 0, 2610024, 240),
    (2600465, 1, 2610024, 360),
    (2600465, 2, 2610024, 480),
    (2600465, 3, 2610024, 720),
    (2600465, 5, 2610024, 600),
    (2600465, 6, 2610024, 720),
    (2600466, 0, 2610024, 375),
    (2600466, 1, 2610024, 500),
    (2600466, 2, 2610024, 750),
    (2600466, 3, 2610024, 1000),
    (2600466, 5, 2610024, 800),
    (2600466, 6, 2610024, 1000),
    (2600467, 0, 2610024, 375),
    (2600467, 1, 2610024, 500),
    (2600467, 2, 2610024, 750),
    (2600467, 3, 2610024, 1250),
    (2600467, 5, 2610024, 1000),
    (2600467, 6, 2610024, 1250),
    (2600474, 0, 2610042, 100),
    (2600474, 1, 2610043, 100),
    (2600474, 2, 2610044, 100),
    (2600474, 3, 2610048, 100),
    (2600474, 5, 3262, 500),
    (2600474, 6, 3262, 650),
    (2600475, 0, 2610042, 100),
    (2600475, 1, 2610043, 100),
    (2600475, 2, 2610044, 100),
    (2600475, 3, 2610048, 100),
    (2600475, 5, 3262, 500),
    (2600475, 6, 3262, 650),
    (2600476, 0, 2610042, 100),
    (2600476, 1, 2610043, 100),
    (2600476, 2, 2610044, 100),
    (2600476, 3, 2610048, 100),
    (2600476, 5, 3262, 500),
    (2600476, 6, 3262, 650),
    (2600477, 0, 2610042, 100),
    (2600477, 1, 2610043, 100),
    (2600477, 2, 2610044, 100),
    (2600477, 3, 2610048, 100),
    (2600477, 5, 3262, 500),
    (2600477, 6, 3262, 650),
    (2600478, 0, 2610042, 100),
    (2600478, 1, 2610043, 100),
    (2600478, 2, 2610044, 100),
    (2600478, 3, 2610048, 100),
    (2600478, 5, 3262, 500),
    (2600478, 6, 3262, 650),
    (2600482, 0, 3227, 110),
    (2600482, 1, 3227, 220),
    (2600482, 2, 3227, 330),
    (2600482, 3, 3227, 440),
    (2600482, 5, 3227, 400),
    (2600482, 6, 3227, 440),
    (2600483, 0, 3227, 230),
    (2600483, 1, 3227, 345),
    (2600483, 2, 3227, 460),
    (2600483, 3, 3227, 575),
    (2600483, 5, 3227, 500),
    (2600483, 6, 3227, 575),
    (2600484, 0, 3227, 240),
    (2600484, 1, 3227, 360),
    (2600484, 2, 3227, 480),
    (2600484, 3, 3227, 720),
    (2600484, 5, 3227, 600),
    (2600484, 6, 3227, 720),
    (2600485, 0, 3227, 375),
    (2600485, 1, 3227, 500),
    (2600485, 2, 3227, 750),
    (2600485, 3, 3227, 1000),
    (2600485, 5, 3227, 800),
    (2600485, 6, 3227, 1000),
    (2600486, 0, 3227, 375),
    (2600486, 1, 3227, 500),
    (2600486, 2, 3227, 750),
    (2600486, 3, 3227, 1250),
    (2600486, 5, 3227, 1000),
    (2600486, 6, 3227, 1250),
    (2600547, 0, 2610024, 520),
    (2600547, 1, 2610024, 650),
    (2600547, 2, 2610024, 1040),
    (2600547, 3, 2610024, 2600),
    (2600547, 5, 2610024, 1500),
    (2600547, 6, 2610024, 1950),
    (2600549, 0, 2610042, 100),
    (2600549, 1, 2610043, 100),
    (2600549, 2, 2610044, 100),
    (2600549, 3, 2610048, 100),
    (2600549, 5, 3262, 500),
    (2600549, 6, 3262, 650),
    (2600550, 0, 3227, 520),
    (2600550, 1, 3227, 650),
    (2600550, 2, 3227, 1040),
    (2600550, 3, 3227, 2600),
    (2600550, 5, 3227, 1500),
    (2600550, 6, 3227, 1950),
];
const RECIPES: [OriginalExtractorRecipe; 18] = [
    OriginalExtractorRecipe {
        recipe: 2600492,
        profession: 2,
        rank: 1,
        product: 2600463,
        count: 1,
        inputs: &[(3166, 10), (3037, 300)],
    },
    OriginalExtractorRecipe {
        recipe: 2600493,
        profession: 2,
        rank: 3,
        product: 2600464,
        count: 1,
        inputs: &[(2600463, 1), (3037, 400), (3034, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600494,
        profession: 2,
        rank: 5,
        product: 2600465,
        count: 1,
        inputs: &[(2600464, 1), (3037, 500), (3033, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600495,
        profession: 2,
        rank: 7,
        product: 2600466,
        count: 1,
        inputs: &[(2600465, 1), (3037, 600), (3036, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600496,
        profession: 2,
        rank: 9,
        product: 2600467,
        count: 1,
        inputs: &[(2600466, 1), (3037, 700), (3035, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600502,
        profession: 4,
        rank: 1,
        product: 2600474,
        count: 1,
        inputs: &[(3166, 10), (3037, 300)],
    },
    OriginalExtractorRecipe {
        recipe: 2600503,
        profession: 4,
        rank: 3,
        product: 2600475,
        count: 1,
        inputs: &[(2600474, 1), (3037, 400), (3034, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600504,
        profession: 4,
        rank: 5,
        product: 2600476,
        count: 1,
        inputs: &[(2600475, 1), (3037, 500), (3033, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600505,
        profession: 4,
        rank: 7,
        product: 2600477,
        count: 1,
        inputs: &[(2600476, 1), (3037, 600), (3036, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600506,
        profession: 4,
        rank: 9,
        product: 2600478,
        count: 1,
        inputs: &[(2600477, 1), (3037, 700), (3035, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600512,
        profession: 1,
        rank: 1,
        product: 2600482,
        count: 1,
        inputs: &[(3167, 10), (3037, 300)],
    },
    OriginalExtractorRecipe {
        recipe: 2600513,
        profession: 1,
        rank: 3,
        product: 2600483,
        count: 1,
        inputs: &[(2600482, 1), (3037, 400), (3034, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600514,
        profession: 1,
        rank: 5,
        product: 2600484,
        count: 1,
        inputs: &[(2600483, 1), (3037, 500), (3033, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600515,
        profession: 1,
        rank: 7,
        product: 2600485,
        count: 1,
        inputs: &[(2600484, 1), (3037, 600), (3036, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600516,
        profession: 1,
        rank: 9,
        product: 2600486,
        count: 1,
        inputs: &[(2600485, 1), (3037, 700), (3035, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600576,
        profession: 2,
        rank: 11,
        product: 2600547,
        count: 1,
        inputs: &[(2600467, 1), (3037, 800), (3034, 200)],
    },
    OriginalExtractorRecipe {
        recipe: 2600620,
        profession: 4,
        rank: 11,
        product: 2600549,
        count: 1,
        inputs: &[(2600478, 1), (3035, 200), (3037, 800)],
    },
    OriginalExtractorRecipe {
        recipe: 2600653,
        profession: 1,
        rank: 11,
        product: 2600550,
        count: 1,
        inputs: &[(2600486, 1), (3037, 800), (3036, 200)],
    },
];

fn as_tool(row: RawTool) -> OriginalExtractorTool {
    let (template, profession, min_level, rank, min_exp_raw, max_exp_raw) = row;
    OriginalExtractorTool {
        template,
        profession,
        min_level,
        rank,
        min_exp_raw,
        max_exp_raw,
    }
}

fn as_rate(row: (u32, u32, u32, u32)) -> OriginalExtractorRate {
    let (tool, rarity, product, scale_per_10000) = row;
    OriginalExtractorRate {
        tool,
        rarity,
        product,
        scale_per_10000,
    }
}

pub fn original_extractor_tool(template: u32) -> Option<OriginalExtractorTool> {
    TOOLS
        .binary_search_by_key(&template, |row| row.0)
        .ok()
        .map(|i| as_tool(TOOLS[i]))
}

pub fn original_extractor_rate(tool: u32, rarity: u32) -> Option<OriginalExtractorRate> {
    RATES
        .binary_search_by_key(&(tool, rarity), |row| (row.0, row.1))
        .ok()
        .map(|i| as_rate(RATES[i]))
}

pub fn original_extractor_recipe(recipe: u32) -> Option<OriginalExtractorRecipe> {
    RECIPES
        .binary_search_by_key(&recipe, |row| row.recipe)
        .ok()
        .map(|i| RECIPES[i])
}

pub fn original_extractor_tools() -> impl ExactSizeIterator<Item = OriginalExtractorTool> {
    TOOLS.iter().copied().map(as_tool)
}

pub fn original_extractor_rates() -> impl ExactSizeIterator<Item = OriginalExtractorRate> {
    RATES.iter().copied().map(as_rate)
}

pub fn original_extractor_recipes() -> &'static [OriginalExtractorRecipe] {
    &RECIPES
}
