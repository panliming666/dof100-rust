//! Source-derived ordinary base-stat block, strictly for the verified
//! original career/growth combinations. No equipment, crafting, durability or server damage
//! calculation is part of this value. It is not a complete message.

pub const NATIVE_BASE_STATS_BYTES: usize = 92;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeBaseStatsError {
    UnsupportedCareer,
    InvalidLevel,
    InvalidAwakeningLevel,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeOriginalBaseStats {
    body: [u8; NATIVE_BASE_STATS_BYTES],
}

// All supported base and growth numbers except the original job6 branch3
// fire growth have at most one decimal place; store exact tenths for those.
// The fractional fire growth retains the original binary64 multiplication
// order and round-to-nearest-even behaviour rather than rounding its slope.
#[derive(Clone, Copy)]
struct Career {
    hp: (i32, i32),
    mp: (i32, i32),
    strength: (i32, i32),
    vitality: (i32, i32),
    intelligence: (i32, i32),
    spirit: (i32, i32),
    load: (i32, i32),
    mp_regen: (i32, i32),
    hit_recovery: (i32, i32),
    fire: i32,
    fire_growth: f64,
    water: i32,
    dark: i32,
    light: i32,
    move_speed: i32,
    attack_speed: i32,
    cast_speed: i32,
    jump: i32,
}

const JOB0: Career = Career {
    hp: (1800, 450),
    mp: (1400, 250),
    strength: (75, 48),
    vitality: (75, 48),
    intelligence: (45, 42),
    spirit: (45, 42),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 200,
    light: -200,
    move_speed: 8500,
    attack_speed: 8500,
    cast_speed: 7000,
    jump: 4300,
};

const JOB1: Career = Career {
    hp: (2000, 500),
    mp: (1200, 200),
    strength: (75, 50),
    vitality: (75, 50),
    intelligence: (45, 40),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: -200,
    light: 200,
    move_speed: 9100,
    attack_speed: 9500,
    cast_speed: 10_000,
    jump: 4700,
};

const JOB2: Career = Career {
    hp: (1600, 400),
    mp: (1600, 300),
    strength: (65, 45),
    vitality: (65, 45),
    intelligence: (55, 45),
    spirit: (55, 45),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8300,
    attack_speed: 9500,
    cast_speed: 8000,
    jump: 4700,
};

const JOB5: Career = Career {
    hp: (1500, 375),
    mp: (1700, 325),
    strength: (65, 45),
    vitality: (65, 45),
    intelligence: (55, 45),
    spirit: (55, 45),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5500, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8500,
    attack_speed: 9500,
    cast_speed: 8000,
    jump: 4400,
};

const JOB7: Career = Career {
    hp: (2100, 500),
    mp: (1100, 180),
    strength: (75, 50),
    vitality: (75, 50),
    intelligence: (45, 40),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: -200,
    light: 200,
    move_speed: 8800,
    attack_speed: 9500,
    cast_speed: 10_000,
    jump: 4700,
};

const JOB0_BRANCH1: Career = Career {
    hp: (1800, 500),
    mp: (1400, 200),
    strength: (75, 50),
    vitality: (75, 50),
    intelligence: (45, 40),
    spirit: (45, 40),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB0
};

const JOB0_BRANCH2: Career = Career {
    hp: (1800, 400),
    mp: (1400, 300),
    strength: (75, 35),
    vitality: (75, 35),
    intelligence: (45, 55),
    spirit: (45, 55),
    load: (480_000, 3000),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB0
};

const JOB0_BRANCH3: Career = Career {
    hp: (1800, 550),
    mp: (1400, 150),
    strength: (75, 55),
    vitality: (75, 55),
    intelligence: (45, 35),
    spirit: (45, 35),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB0
};

const JOB0_BRANCH4: Career = Career {
    hp: (1800, 450),
    mp: (1400, 250),
    strength: (75, 30),
    vitality: (75, 45),
    intelligence: (45, 60),
    spirit: (45, 45),
    load: (480_000, 3000),
    mp_regen: (500, 40),
    hit_recovery: (6000, 20),
    ..JOB0
};

const JOB0_BRANCH5: Career = Career {
    hp: (1800, 500),
    mp: (1400, 200),
    strength: (75, 50),
    vitality: (75, 50),
    intelligence: (45, 40),
    spirit: (45, 40),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB0
};

const JOB9: Career = Career {
    hp: (1800, 450),
    mp: (1400, 250),
    strength: (75, 48),
    vitality: (75, 48),
    intelligence: (45, 42),
    spirit: (45, 42),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 200,
    light: -200,
    move_speed: 8500,
    attack_speed: 10_000,
    cast_speed: 10_000,
    jump: 4300,
};

const JOB10: Career = Career {
    hp: (1200, 350),
    mp: (2000, 350),
    strength: (45, 40),
    vitality: (45, 40),
    intelligence: (75, 50),
    spirit: (75, 50),
    load: (340_000, 2500),
    mp_regen: (800, 40),
    hit_recovery: (5000, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8200,
    attack_speed: 10_000,
    cast_speed: 10_000,
    jump: 3500,
};

const JOB11: Career = Career {
    hp: (1700, 400),
    mp: (1500, 300),
    strength: (70, 46),
    vitality: (70, 46),
    intelligence: (50, 44),
    spirit: (50, 44),
    load: (450_000, 2900),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 200,
    light: -200,
    move_speed: 9000,
    attack_speed: 9000,
    cast_speed: 8000,
    jump: 4400,
};

const JOB3: Career = Career {
    hp: (1200, 350),
    mp: (2000, 350),
    strength: (45, 40),
    vitality: (45, 40),
    intelligence: (75, 50),
    spirit: (75, 50),
    load: (340_000, 2500),
    mp_regen: (800, 40),
    hit_recovery: (5000, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8200,
    attack_speed: 10_000,
    cast_speed: 10_000,
    jump: 3500,
};

const JOB4: Career = Career {
    hp: (2200, 500),
    mp: (1000, 200),
    strength: (65, 47),
    vitality: (65, 48),
    intelligence: (45, 40),
    spirit: (65, 45),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8000,
    attack_speed: 9500,
    cast_speed: 10_000,
    jump: 4400,
};

const JOB8: Career = Career {
    hp: (1150, 345),
    mp: (2050, 355),
    strength: (40, 35),
    vitality: (45, 40),
    intelligence: (80, 55),
    spirit: (75, 50),
    load: (340_000, 2500),
    mp_regen: (800, 40),
    hit_recovery: (5000, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8300,
    attack_speed: 10_000,
    cast_speed: 10_000,
    jump: 3500,
};

const JOB14: Career = Career {
    hp: (1800, 500),
    mp: (1400, 200),
    strength: (65, 47),
    vitality: (65, 48),
    intelligence: (45, 40),
    spirit: (65, 45),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 10),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8500,
    attack_speed: 9500,
    cast_speed: 10_000,
    jump: 4400,
};

const JOB6: Career = Career {
    hp: (1700, 425),
    mp: (1500, 275),
    strength: (75, 50),
    vitality: (55, 40),
    intelligence: (65, 50),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 9600,
    attack_speed: 10_000,
    cast_speed: 10_000,
    jump: 4650,
};

const JOB12: Career = Career {
    hp: (1500, 450),
    mp: (1500, 250),
    strength: (70, 48),
    vitality: (70, 48),
    intelligence: (50, 42),
    spirit: (50, 42),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 50,
    fire_growth: 0.0,
    water: 50,
    dark: 50,
    light: 50,
    move_speed: 9000,
    attack_speed: 9000,
    cast_speed: 8000,
    jump: 4300,
};

const JOB13: Career = Career {
    hp: (1700, 400),
    mp: (1500, 300),
    strength: (70, 46),
    vitality: (70, 46),
    intelligence: (50, 44),
    spirit: (50, 44),
    load: (450_000, 2900),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 9000,
    attack_speed: 9000,
    cast_speed: 8000,
    jump: 4400,
};

const JOB15: Career = Career {
    hp: (1700, 400),
    mp: (1500, 300),
    strength: (70, 46),
    vitality: (70, 46),
    intelligence: (50, 44),
    spirit: (50, 44),
    load: (450_000, 2900),
    mp_regen: (500, 25),
    hit_recovery: (6000, 15),
    fire: 0,
    fire_growth: 0.0,
    water: 0,
    dark: 0,
    light: 0,
    move_speed: 8500,
    attack_speed: 9000,
    cast_speed: 8000,
    jump: 4400,
};

const JOB11_BRANCH1: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 50),
    intelligence: (50, 40),
    spirit: (50, 40),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB11
};

const JOB11_BRANCH2: Career = Career {
    hp: (1700, 400),
    mp: (1500, 300),
    strength: (70, 35),
    vitality: (70, 35),
    intelligence: (50, 55),
    spirit: (50, 55),
    load: (450_000, 3000),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB11
};

const JOB11_BRANCH3: Career = Career {
    hp: (1700, 550),
    mp: (1500, 150),
    strength: (70, 55),
    vitality: (70, 55),
    intelligence: (50, 35),
    spirit: (50, 35),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB11
};

const JOB11_BRANCH4: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 55),
    vitality: (70, 55),
    intelligence: (50, 35),
    spirit: (50, 35),
    load: (450_000, 3000),
    mp_regen: (500, 40),
    hit_recovery: (6000, 20),
    ..JOB11
};

const JOB11_BRANCH5: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 50),
    intelligence: (50, 40),
    spirit: (50, 40),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB11
};

const JOB1_BRANCH1: Career = Career {
    hp: (2000, 400),
    mp: (1200, 300),
    strength: (75, 35),
    vitality: (75, 35),
    intelligence: (45, 55),
    spirit: (45, 55),
    load: (430_000, 2700),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB1
};

const JOB1_BRANCH2: Career = Career {
    hp: (2000, 525),
    mp: (1200, 175),
    strength: (75, 55),
    vitality: (75, 55),
    intelligence: (45, 35),
    spirit: (45, 35),
    load: (430_000, 2700),
    mp_regen: (500, 30),
    hit_recovery: (6000, 30),
    ..JOB1
};

const JOB1_BRANCH3: Career = Career {
    hp: (2000, 475),
    mp: (1200, 225),
    strength: (75, 50),
    vitality: (75, 40),
    intelligence: (45, 50),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 35),
    hit_recovery: (6000, 20),
    ..JOB1
};

const JOB1_BRANCH4: Career = Career {
    hp: (2000, 550),
    mp: (1200, 150),
    strength: (75, 50),
    vitality: (75, 60),
    intelligence: (45, 35),
    spirit: (45, 35),
    load: (430_000, 2700),
    mp_regen: (500, 30),
    hit_recovery: (6000, 30),
    ..JOB1
};

const JOB7_BRANCH1: Career = Career {
    hp: (2100, 425),
    mp: (1100, 280),
    strength: (75, 35),
    vitality: (75, 35),
    intelligence: (45, 55),
    spirit: (45, 55),
    load: (430_000, 2700),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB7
};

const JOB7_BRANCH2: Career = Career {
    hp: (2100, 550),
    mp: (1100, 175),
    strength: (75, 55),
    vitality: (75, 55),
    intelligence: (45, 35),
    spirit: (45, 35),
    load: (430_000, 2700),
    mp_regen: (500, 30),
    hit_recovery: (6000, 30),
    ..JOB7
};

const JOB7_BRANCH3: Career = Career {
    hp: (2100, 500),
    mp: (1100, 205),
    strength: (75, 50),
    vitality: (75, 40),
    intelligence: (45, 50),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 35),
    hit_recovery: (6000, 20),
    ..JOB7
};

const JOB7_BRANCH4: Career = Career {
    hp: (2100, 575),
    mp: (1100, 130),
    strength: (75, 50),
    vitality: (75, 60),
    intelligence: (45, 35),
    spirit: (45, 35),
    load: (430_000, 2700),
    mp_regen: (500, 30),
    hit_recovery: (6000, 30),
    ..JOB7
};

const JOB2_BRANCH1: Career = Career {
    hp: (1600, 475),
    mp: (1600, 225),
    strength: (65, 55),
    vitality: (65, 55),
    intelligence: (55, 35),
    spirit: (55, 35),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB2
};

const JOB2_BRANCH2: Career = Career {
    hp: (1600, 450),
    mp: (1600, 250),
    strength: (65, 55),
    vitality: (65, 55),
    intelligence: (55, 35),
    spirit: (55, 35),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB2
};

const JOB2_BRANCH3: Career = Career {
    hp: (1600, 350),
    mp: (1600, 350),
    strength: (65, 35),
    vitality: (65, 35),
    intelligence: (55, 55),
    spirit: (55, 55),
    load: (400_000, 3000),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB2
};

const JOB2_BRANCH4: Career = Career {
    hp: (1600, 400),
    mp: (1600, 300),
    strength: (65, 47),
    vitality: (65, 43),
    intelligence: (55, 47),
    spirit: (55, 43),
    load: (400_000, 3000),
    mp_regen: (500, 30),
    hit_recovery: (6000, 20),
    ..JOB2
};

const JOB2_BRANCH5: Career = Career {
    hp: (1600, 500),
    mp: (1600, 200),
    strength: (65, 55),
    vitality: (65, 55),
    intelligence: (55, 35),
    spirit: (55, 35),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB2
};

const JOB5_BRANCH1: Career = Career {
    hp: (1500, 450),
    mp: (1700, 250),
    strength: (65, 55),
    vitality: (65, 55),
    intelligence: (55, 35),
    spirit: (55, 35),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5500, 20),
    ..JOB5
};

const JOB5_BRANCH2: Career = Career {
    hp: (1500, 425),
    mp: (1700, 275),
    strength: (65, 55),
    vitality: (65, 55),
    intelligence: (55, 35),
    spirit: (55, 35),
    load: (400_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5500, 20),
    ..JOB5
};

const JOB5_BRANCH3: Career = Career {
    hp: (1500, 325),
    mp: (1700, 375),
    strength: (65, 35),
    vitality: (65, 35),
    intelligence: (55, 55),
    spirit: (55, 55),
    load: (400_000, 3000),
    mp_regen: (500, 50),
    hit_recovery: (5500, 10),
    ..JOB5
};

const JOB5_BRANCH4: Career = Career {
    hp: (1500, 375),
    mp: (1700, 325),
    strength: (65, 47),
    vitality: (65, 43),
    intelligence: (55, 47),
    spirit: (55, 43),
    load: (400_000, 3000),
    mp_regen: (500, 30),
    hit_recovery: (5500, 20),
    ..JOB5
};

const JOB3_BRANCH1: Career = Career {
    hp: (1200, 300),
    mp: (2000, 400),
    strength: (45, 35),
    vitality: (45, 35),
    intelligence: (75, 55),
    spirit: (75, 55),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 10),
    ..JOB3
};

const JOB3_BRANCH2: Career = Career {
    hp: (1200, 325),
    mp: (2000, 375),
    strength: (45, 38),
    vitality: (45, 37),
    intelligence: (75, 53),
    spirit: (75, 52),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 10),
    ..JOB3
};

const JOB3_BRANCH3: Career = Career {
    hp: (1200, 400),
    mp: (2000, 300),
    strength: (45, 50),
    vitality: (45, 40),
    intelligence: (75, 50),
    spirit: (75, 40),
    load: (340_000, 2500),
    mp_regen: (800, 40),
    hit_recovery: (5000, 30),
    ..JOB3
};

const JOB3_BRANCH4: Career = Career {
    hp: (1200, 350),
    mp: (2000, 350),
    strength: (45, 45),
    vitality: (45, 40),
    intelligence: (75, 52),
    spirit: (75, 43),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 20),
    ..JOB3
};

const JOB3_BRANCH5: Career = Career {
    hp: (1200, 550),
    mp: (2000, 150),
    strength: (45, 35),
    vitality: (45, 55),
    intelligence: (75, 55),
    spirit: (75, 35),
    load: (340_000, 3000),
    mp_regen: (800, 25),
    hit_recovery: (5000, 20),
    ..JOB3
};

const JOB4_BRANCH1: Career = Career {
    hp: (2200, 550),
    mp: (1000, 150),
    strength: (65, 35),
    vitality: (65, 55),
    intelligence: (45, 35),
    spirit: (65, 55),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 20),
    ..JOB4
};

const JOB4_BRANCH2: Career = Career {
    hp: (2200, 500),
    mp: (1000, 200),
    strength: (65, 52),
    vitality: (65, 50),
    intelligence: (45, 39),
    spirit: (65, 39),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 20),
    ..JOB4
};

const JOB4_BRANCH3: Career = Career {
    hp: (2200, 400),
    mp: (1000, 300),
    strength: (65, 50),
    vitality: (65, 40),
    intelligence: (45, 50),
    spirit: (65, 40),
    load: (480_000, 3000),
    mp_regen: (500, 50),
    hit_recovery: (5000, 10),
    ..JOB4
};

const JOB4_BRANCH4: Career = Career {
    hp: (2200, 400),
    mp: (1000, 300),
    strength: (65, 35),
    vitality: (65, 35),
    intelligence: (45, 55),
    spirit: (65, 55),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 20),
    ..JOB4
};

const JOB6_BRANCH1: Career = Career {
    hp: (1700, 475),
    mp: (1500, 225),
    strength: (75, 53),
    vitality: (55, 45),
    intelligence: (65, 42),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 30),
    hit_recovery: (6000, 20),
    ..JOB6
};

const JOB6_BRANCH2: Career = Career {
    hp: (1700, 375),
    mp: (1500, 325),
    strength: (75, 47),
    vitality: (55, 35),
    intelligence: (65, 53),
    spirit: (45, 45),
    load: (430_000, 2700),
    mp_regen: (500, 40),
    hit_recovery: (6000, 10),
    ..JOB6
};

const JOB6_BRANCH3: Career = Career {
    hp: (1700, 350),
    mp: (1500, 350),
    strength: (75, 45),
    vitality: (55, 35),
    intelligence: (65, 55),
    spirit: (45, 45),
    load: (430_000, 2700),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    fire_growth: 0.05,
    ..JOB6
};

const JOB6_BRANCH4: Career = Career {
    hp: (1700, 450),
    mp: (1500, 250),
    strength: (75, 55),
    vitality: (55, 45),
    intelligence: (65, 40),
    spirit: (45, 40),
    load: (430_000, 2700),
    mp_regen: (500, 30),
    hit_recovery: (6000, 20),
    ..JOB6
};

const JOB8_BRANCH1: Career = Career {
    hp: (1150, 300),
    mp: (2050, 400),
    strength: (40, 35),
    vitality: (45, 35),
    intelligence: (80, 55),
    spirit: (75, 55),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 10),
    ..JOB8
};

const JOB8_BRANCH2: Career = Career {
    hp: (1150, 320),
    mp: (2050, 380),
    strength: (40, 35),
    vitality: (45, 37),
    intelligence: (80, 55),
    spirit: (75, 52),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 10),
    ..JOB8
};

const JOB8_BRANCH3: Career = Career {
    hp: (1150, 500),
    mp: (2050, 200),
    strength: (40, 55),
    vitality: (45, 55),
    intelligence: (80, 35),
    spirit: (75, 35),
    load: (340_000, 2500),
    mp_regen: (800, 25),
    hit_recovery: (5000, 30),
    ..JOB8
};

const JOB8_BRANCH4: Career = Career {
    hp: (1150, 475),
    mp: (2050, 225),
    strength: (40, 55),
    vitality: (45, 52),
    intelligence: (80, 35),
    spirit: (75, 38),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 25),
    ..JOB8
};

const JOB8_BRANCH5: Career = Career {
    hp: (1150, 300),
    mp: (2050, 400),
    strength: (40, 35),
    vitality: (45, 35),
    intelligence: (80, 55),
    spirit: (75, 55),
    load: (340_000, 2500),
    mp_regen: (800, 50),
    hit_recovery: (5000, 10),
    ..JOB8
};

const JOB12_BRANCH1: Career = Career {
    hp: (1500, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 50),
    intelligence: (50, 40),
    spirit: (50, 40),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB12
};

const JOB12_BRANCH2: Career = Career {
    hp: (1500, 400),
    mp: (1500, 300),
    strength: (70, 35),
    vitality: (70, 35),
    intelligence: (50, 55),
    spirit: (50, 55),
    load: (450_000, 3000),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB12
};

const JOB12_BRANCH3: Career = Career {
    hp: (1500, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 55),
    intelligence: (50, 20),
    spirit: (50, 55),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB12
};

const JOB12_BRANCH4: Career = Career {
    hp: (1500, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 50),
    intelligence: (50, 40),
    spirit: (50, 40),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB12
};

const JOB13_BRANCH1: Career = Career {
    hp: (1700, 550),
    mp: (1500, 150),
    strength: (70, 55),
    vitality: (70, 55),
    intelligence: (50, 35),
    spirit: (50, 35),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB13
};

const JOB13_BRANCH2: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 50),
    intelligence: (50, 40),
    spirit: (50, 40),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB13
};

const JOB13_BRANCH3: Career = Career {
    hp: (1700, 450),
    mp: (1500, 250),
    strength: (70, 30),
    vitality: (70, 45),
    intelligence: (50, 60),
    spirit: (50, 45),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB13
};

const JOB13_BRANCH4: Career = Career {
    hp: (1700, 450),
    mp: (1500, 250),
    strength: (70, 35),
    vitality: (70, 35),
    intelligence: (50, 55),
    spirit: (50, 55),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB13
};

const JOB14_BRANCH1: Career = Career {
    hp: (1800, 550),
    mp: (1400, 150),
    strength: (65, 35),
    vitality: (65, 55),
    intelligence: (45, 55),
    spirit: (65, 35),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 20),
    ..JOB14
};

const JOB14_BRANCH2: Career = Career {
    hp: (1800, 500),
    mp: (1400, 200),
    strength: (65, 52),
    vitality: (65, 50),
    intelligence: (45, 35),
    spirit: (65, 43),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 20),
    ..JOB14
};

const JOB14_BRANCH3: Career = Career {
    hp: (1800, 400),
    mp: (1400, 300),
    strength: (65, 35),
    vitality: (65, 35),
    intelligence: (45, 55),
    spirit: (65, 55),
    load: (480_000, 2700),
    mp_regen: (500, 50),
    hit_recovery: (5000, 10),
    ..JOB14
};

const JOB14_BRANCH4: Career = Career {
    hp: (1800, 400),
    mp: (1400, 300),
    strength: (65, 35),
    vitality: (65, 35),
    intelligence: (45, 55),
    spirit: (65, 55),
    load: (480_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (5000, 20),
    ..JOB14
};

const JOB15_BRANCH1: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 55),
    vitality: (70, 55),
    intelligence: (50, 35),
    spirit: (50, 35),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB15
};

const JOB15_BRANCH2: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 50),
    vitality: (70, 50),
    intelligence: (50, 40),
    spirit: (50, 40),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB15
};

const JOB15_BRANCH3: Career = Career {
    hp: (1700, 500),
    mp: (1500, 200),
    strength: (70, 52),
    vitality: (70, 50),
    intelligence: (50, 35),
    spirit: (50, 43),
    load: (450_000, 3000),
    mp_regen: (500, 25),
    hit_recovery: (6000, 20),
    ..JOB15
};

const JOB15_BRANCH4: Career = Career {
    hp: (1700, 425),
    mp: (1500, 280),
    strength: (70, 35),
    vitality: (70, 35),
    intelligence: (50, 55),
    spirit: (50, 55),
    load: (450_000, 2700),
    mp_regen: (500, 50),
    hit_recovery: (6000, 10),
    ..JOB15
};

fn put_u32(body: &mut [u8], offset: usize, value: i32) {
    body[offset..offset + 4].copy_from_slice(&(value.max(0) as u32).to_le_bytes());
}

fn put_u16(body: &mut [u8], offset: usize, value: i32) {
    body[offset..offset + 2]
        .copy_from_slice(&(value.clamp(0, i32::from(u16::MAX)) as u16).to_le_bytes());
}

fn put_i16(body: &mut [u8], offset: usize, value: i32) {
    body[offset..offset + 2].copy_from_slice(
        &(value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16).to_le_bytes(),
    );
}

// Only the verified source branch rows and source-published awakening
// stage levels are accepted here. The high nibble does not affect base
// growth; this numeric envelope never proves a role obtained an awakening.
fn verified_branch_stats(job: u8, level: u8, raw_grow: u8) -> Result<Career, NativeBaseStatsError> {
    let career = match (job, raw_grow & 15) {
        (0, 1) => JOB0_BRANCH1,
        (0, 2) => JOB0_BRANCH2,
        (0, 3) => JOB0_BRANCH3,
        (0, 4) => JOB0_BRANCH4,
        (0, 5) => JOB0_BRANCH5,
        (11, 1) => JOB11_BRANCH1,
        (11, 2) => JOB11_BRANCH2,
        (11, 3) => JOB11_BRANCH3,
        (11, 4) => JOB11_BRANCH4,
        (11, 5) => JOB11_BRANCH5,
        (1, 1) => JOB1_BRANCH1,
        (1, 2) => JOB1_BRANCH2,
        (1, 3) => JOB1_BRANCH3,
        (1, 4) => JOB1_BRANCH4,
        (7, 1) => JOB7_BRANCH1,
        (7, 2) => JOB7_BRANCH2,
        (7, 3) => JOB7_BRANCH3,
        (7, 4) => JOB7_BRANCH4,
        (2, 1) => JOB2_BRANCH1,
        (2, 2) => JOB2_BRANCH2,
        (2, 3) => JOB2_BRANCH3,
        (2, 4) => JOB2_BRANCH4,
        (2, 5) => JOB2_BRANCH5,
        (5, 1) => JOB5_BRANCH1,
        (5, 2) => JOB5_BRANCH2,
        (5, 3) => JOB5_BRANCH3,
        (5, 4) => JOB5_BRANCH4,
        (3, 1) => JOB3_BRANCH1,
        (3, 2) => JOB3_BRANCH2,
        (3, 3) => JOB3_BRANCH3,
        (3, 4) => JOB3_BRANCH4,
        (3, 5) => JOB3_BRANCH5,
        (4, 1) => JOB4_BRANCH1,
        (4, 2) => JOB4_BRANCH2,
        (4, 3) => JOB4_BRANCH3,
        (4, 4) => JOB4_BRANCH4,
        (6, 1) => JOB6_BRANCH1,
        (6, 2) => JOB6_BRANCH2,
        (6, 3) => JOB6_BRANCH3,
        (6, 4) => JOB6_BRANCH4,
        (8, 1) => JOB8_BRANCH1,
        (8, 2) => JOB8_BRANCH2,
        (8, 3) => JOB8_BRANCH3,
        (8, 4) => JOB8_BRANCH4,
        (8, 5) => JOB8_BRANCH5,
        // Original job9/job10 each have one canonical branch (0).
        // High-nibble awakening changes the numeric envelope, not growth.
        (9, 0) => JOB9,
        (10, 0) => JOB10,
        (12, 1) => JOB12_BRANCH1,
        (12, 2) => JOB12_BRANCH2,
        (12, 3) => JOB12_BRANCH3,
        (12, 4) => JOB12_BRANCH4,
        (13, 1) => JOB13_BRANCH1,
        (13, 2) => JOB13_BRANCH2,
        (13, 3) => JOB13_BRANCH3,
        (13, 4) => JOB13_BRANCH4,
        (14, 1) => JOB14_BRANCH1,
        (14, 2) => JOB14_BRANCH2,
        (14, 3) => JOB14_BRANCH3,
        (14, 4) => JOB14_BRANCH4,
        (15, 1) => JOB15_BRANCH1,
        (15, 2) => JOB15_BRANCH2,
        (15, 3) => JOB15_BRANCH3,
        (15, 4) => JOB15_BRANCH4,
        _ => return Err(NativeBaseStatsError::UnsupportedCareer),
    };
    let minimum = match raw_grow >> 4 {
        0 => 1,
        1 => 50,
        2 => 75,
        3 => 100,
        _ => return Err(NativeBaseStatsError::UnsupportedCareer),
    };
    if level < minimum {
        return Err(NativeBaseStatsError::InvalidAwakeningLevel);
    }
    Ok(career)
}

impl NativeOriginalBaseStats {
    /// Current CN100 source data only. Reject unknown career/growth rather
    /// than copying the original general-purpose fallback to another career.
    /// Level is explicit and never silently clamped across an invalid state.
    pub fn new(job: u8, level: u8, raw_grow: u8) -> Result<Self, NativeBaseStatsError> {
        if !(1..=100).contains(&level) {
            return Err(NativeBaseStatsError::InvalidLevel);
        }
        let career = match (job, raw_grow) {
            (0, 0) => JOB0,
            (0, _) => verified_branch_stats(job, level, raw_grow)?,
            (1, 0) => JOB1,
            (1, _) => verified_branch_stats(job, level, raw_grow)?,
            (2, 0) => JOB2,
            (2, _) => verified_branch_stats(job, level, raw_grow)?,
            (3, 0) => JOB3,
            (3, _) => verified_branch_stats(job, level, raw_grow)?,
            (4, 0) => JOB4,
            (4, _) => verified_branch_stats(job, level, raw_grow)?,
            (5, 0) => JOB5,
            (5, _) => verified_branch_stats(job, level, raw_grow)?,
            (6, 0) => JOB6,
            (6, _) => verified_branch_stats(job, level, raw_grow)?,
            (7, 0) => JOB7,
            (7, _) => verified_branch_stats(job, level, raw_grow)?,
            (8, 0) => JOB8,
            (8, _) => verified_branch_stats(job, level, raw_grow)?,
            (9, 0) => JOB9,
            (9, _) => verified_branch_stats(job, level, raw_grow)?,
            (10, 0) => JOB10,
            (10, _) => verified_branch_stats(job, level, raw_grow)?,
            (11, 0) => JOB11,
            (11, _) => verified_branch_stats(job, level, raw_grow)?,
            (12, 0) => JOB12,
            (12, _) => verified_branch_stats(job, level, raw_grow)?,
            (13, 0) => JOB13,
            (13, _) => verified_branch_stats(job, level, raw_grow)?,
            (14, 0) => JOB14,
            (14, _) => verified_branch_stats(job, level, raw_grow)?,
            (15, 0) => JOB15,
            (15, _) => verified_branch_stats(job, level, raw_grow)?,
            _ => return Err(NativeBaseStatsError::UnsupportedCareer),
        };
        let n = i32::from(level) - 1;
        let scaled = |(base, growth): (i32, i32)| base + growth * n;
        let mut body = [0; NATIVE_BASE_STATS_BYTES];
        put_u32(&mut body, 0, scaled(career.hp) + 9800);
        put_u32(&mut body, 4, scaled(career.mp) + 10_500);
        put_u16(&mut body, 8, scaled(career.strength));
        put_u16(&mut body, 10, scaled(career.vitality));
        put_u16(&mut body, 12, scaled(career.intelligence));
        put_u16(&mut body, 14, scaled(career.spirit));
        // Four elemental resistances remain SIGNED tenths. The 18
        // status resistance fields follow the original zero layout.
        let fire = if career.fire_growth == 0.0 {
            career.fire
        } else {
            // Original CharacterStats.ComputeBase then ToTenths:
            // Math.Round((base + growth * n) * 10.0), midpoint to even.
            let grown = f64::from(career.fire) / 10.0 + career.fire_growth * f64::from(n);
            (grown * 10.0).round_ties_even() as i32
        };
        put_i16(&mut body, 16, fire);
        put_i16(&mut body, 18, career.water);
        put_i16(&mut body, 20, career.dark);
        put_i16(&mut body, 22, career.light);
        put_u32(&mut body, 60, scaled(career.load));
        // HpRegen at 64 is zero; MpRegen is the original scaled value.
        put_u16(&mut body, 66, scaled(career.mp_regen));
        put_u32(&mut body, 68, career.move_speed);
        put_u16(&mut body, 72, career.attack_speed);
        put_u16(&mut body, 74, career.cast_speed);
        put_u16(&mut body, 76, scaled(career.hit_recovery));
        put_u16(&mut body, 78, career.jump);
        put_u32(&mut body, 80, 500_000);
        body[84] = 100;
        Ok(Self { body })
    }

    pub fn body(&self) -> &[u8; NATIVE_BASE_STATS_BYTES] {
        &self.body
    }
}
