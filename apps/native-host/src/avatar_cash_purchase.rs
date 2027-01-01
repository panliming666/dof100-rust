//! Fixed ordinary C64 single-style purchase; 132 permanent hats, hairstyles, pants, shoes and waist avatars each; fixed source rows only.
//! Source fd72: CashShopCatalog, AvatarOptionRules, PlanPurchaseItem and
//! ordinary homogeneous CashCart. Durable writes use the existing owner,
//! selected-row CAS and account Cera debit transaction only.
pub(crate) mod grade_one;

use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

// Exact original permanent hat catalog, not a product-ID range or generic
// avatar allowlist. All entries share price, period, jobs and options.
const HATS: [(u32, i64); 132] = [
    (120002, 39032),
    (120005, 39033),
    (120008, 39034),
    (120011, 39035),
    (120014, 39040),
    (120017, 39041),
    (120020, 39042),
    (120023, 39043),
    (120026, 39044),
    (120029, 39045),
    (120032, 39047),
    (120035, 39046),
    (120086, 39052),
    (120089, 39053),
    (120092, 39054),
    (120095, 39055),
    (120110, 39067),
    (120113, 39068),
    (120116, 39069),
    (120119, 39070),
    (120122, 39060),
    (120125, 39061),
    (120128, 39062),
    (120131, 39063),
    (120134, 39076),
    (120137, 39077),
    (120140, 39078),
    (120143, 39079),
    (120146, 39056),
    (120149, 39057),
    (120152, 39058),
    (120155, 39059),
    (120158, 39086),
    (120161, 39087),
    (120164, 39088),
    (120167, 39089),
    (120170, 39093),
    (120173, 39094),
    (120176, 39095),
    (120179, 39096),
    (120194, 39109),
    (120197, 39110),
    (120200, 39111),
    (120203, 39112),
    (120230, 39097),
    (120233, 39098),
    (120236, 39099),
    (120239, 39100),
    (120242, 39081),
    (120245, 39082),
    (120248, 39083),
    (120251, 39084),
    (120254, 2683992),
    (120257, 2683993),
    (120260, 2683994),
    (120263, 2683995),
    (120290, 39134),
    (120293, 39135),
    (120296, 39136),
    (120299, 39137),
    (120302, 39123),
    (120305, 39124),
    (120308, 39125),
    (120311, 39126),
    (120338, 39160),
    (120341, 39161),
    (120344, 39162),
    (120347, 39163),
    (120350, 39140),
    (120353, 39141),
    (120356, 39142),
    (120359, 39143),
    (120374, 39146),
    (120377, 39147),
    (120380, 39148),
    (120383, 39149),
    (120398, 39168),
    (120401, 39169),
    (120404, 39170),
    (120407, 39171),
    (120410, 39188),
    (120413, 39189),
    (120416, 39190),
    (120419, 39191),
    (120434, 39198),
    (120437, 39199),
    (120440, 39200),
    (120443, 39201),
    (120458, 39207),
    (120461, 39208),
    (120464, 39209),
    (120467, 39210),
    (120482, 2684050),
    (120485, 2684051),
    (120488, 2684052),
    (120491, 2684053),
    (120494, 2684054),
    (120497, 2684055),
    (120500, 2684056),
    (120503, 2684057),
    (120518, 2684069),
    (120521, 2684070),
    (120524, 2684071),
    (120527, 2684072),
    (120542, 2684083),
    (120545, 2684084),
    (120548, 2684085),
    (120551, 2684086),
    (120566, 2744118),
    (120569, 2744119),
    (120572, 2744120),
    (120575, 2744121),
    (120578, 101550512),
    (120581, 101550513),
    (120584, 101550514),
    (120587, 101550515),
    (120602, 101550543),
    (120605, 101550544),
    (120608, 101550545),
    (120611, 101550546),
    (120629, 101550564),
    (120632, 101550565),
    (120635, 101550566),
    (120638, 101550567),
    (120653, 101550683),
    (120656, 101550682),
    (120659, 101550681),
    (120662, 101550680),
    (120665, 401550102),
    (120668, 401550103),
    (120671, 401550104),
    (120674, 401550105),
];

// Explicit native permanent hairstyle table, separately priced at 6200.
// Neither family is matched by a range or caller-provided item/price.
const HAIR: [(u32, i64); 132] = [
    (125002, 39484),
    (125005, 39485),
    (125008, 39486),
    (125011, 39487),
    (125014, 39488),
    (125017, 39489),
    (125020, 39490),
    (125023, 39491),
    (125026, 39492),
    (125029, 39493),
    (125032, 39494),
    (125035, 39495),
    (125098, 39500),
    (125101, 39501),
    (125104, 39502),
    (125107, 39503),
    (125122, 39512),
    (125125, 39513),
    (125128, 39514),
    (125131, 39515),
    (125146, 39508),
    (125149, 39509),
    (125152, 39510),
    (125155, 39511),
    (125170, 39516),
    (125173, 39517),
    (125176, 39518),
    (125179, 39519),
    (125194, 39504),
    (125197, 39505),
    (125200, 39506),
    (125203, 39507),
    (125218, 39525),
    (125221, 39526),
    (125224, 39527),
    (125227, 39528),
    (125242, 39529),
    (125245, 39530),
    (125248, 39531),
    (125251, 39532),
    (125266, 39542),
    (125269, 39543),
    (125272, 39544),
    (125275, 39545),
    (125302, 39533),
    (125305, 39534),
    (125308, 39535),
    (125311, 39536),
    (125326, 39520),
    (125329, 39521),
    (125332, 39522),
    (125335, 39523),
    (125338, 2684122),
    (125341, 2684123),
    (125344, 2684124),
    (125347, 2684125),
    (125374, 39561),
    (125377, 39562),
    (125380, 39563),
    (125383, 39564),
    (125386, 39555),
    (125389, 39556),
    (125392, 39557),
    (125395, 39558),
    (125422, 39588),
    (125425, 39589),
    (125428, 39590),
    (125431, 39591),
    (125434, 39567),
    (125437, 39568),
    (125440, 39569),
    (125443, 39570),
    (125458, 39574),
    (125461, 39575),
    (125464, 39576),
    (125467, 39577),
    (125482, 39594),
    (125485, 39595),
    (125488, 39596),
    (125491, 39597),
    (125494, 39609),
    (125497, 39610),
    (125500, 39611),
    (125503, 39612),
    (125518, 39619),
    (125521, 39620),
    (125524, 39621),
    (125527, 39622),
    (125542, 39628),
    (125545, 39629),
    (125548, 39630),
    (125551, 39631),
    (125566, 2684174),
    (125569, 2684175),
    (125572, 2684176),
    (125575, 2684177),
    (125578, 2684178),
    (125581, 2684179),
    (125584, 2684180),
    (125587, 2684181),
    (125602, 2684196),
    (125605, 2684197),
    (125608, 2684198),
    (125611, 2684199),
    (125626, 2684210),
    (125629, 2684211),
    (125632, 2684212),
    (125635, 2684213),
    (125650, 2684223),
    (125653, 2684224),
    (125656, 2684225),
    (125659, 2684226),
    (125662, 101560678),
    (125665, 101560679),
    (125668, 101560680),
    (125671, 101560681),
    (125686, 101560703),
    (125689, 101560704),
    (125692, 101560705),
    (125695, 101560706),
    (125710, 101560722),
    (125713, 101560723),
    (125716, 101560724),
    (125719, 101560725),
    (125734, 101560832),
    (125737, 101560831),
    (125740, 101560830),
    (125743, 101560829),
    (125746, 401560059),
    (125749, 401560060),
    (125752, 401560061),
    (125755, 401560062),
];

// Exact native permanent pants: their source offers only options 0..2.
// Preserve the prior hat/hair option and price rules unchanged.
const PANTS: [(u32, i64); 132] = [
    (145002, 41089),
    (145005, 41090),
    (145008, 41091),
    (145011, 41092),
    (145014, 41093),
    (145017, 41094),
    (145020, 41095),
    (145023, 41096),
    (145026, 41100),
    (145029, 41101),
    (145032, 41102),
    (145035, 41103),
    (145086, 41108),
    (145089, 41109),
    (145092, 41110),
    (145095, 41111),
    (145110, 41120),
    (145113, 41121),
    (145116, 41122),
    (145119, 41123),
    (145134, 41116),
    (145137, 41117),
    (145140, 41118),
    (145143, 41119),
    (145158, 41124),
    (145161, 41125),
    (145164, 41126),
    (145167, 41127),
    (145182, 41112),
    (145185, 41113),
    (145188, 41114),
    (145191, 41115),
    (145206, 41134),
    (145209, 41135),
    (145212, 41136),
    (145215, 41137),
    (145230, 41138),
    (145233, 41139),
    (145236, 41140),
    (145239, 41141),
    (145254, 41153),
    (145257, 41154),
    (145260, 41155),
    (145263, 41156),
    (145290, 41142),
    (145293, 41143),
    (145296, 41144),
    (145299, 41145),
    (145314, 41129),
    (145317, 41130),
    (145320, 41131),
    (145323, 41132),
    (145326, 2684642),
    (145329, 2684643),
    (145332, 2684644),
    (145335, 2684645),
    (145362, 41176),
    (145365, 41177),
    (145368, 41178),
    (145371, 41179),
    (145374, 41168),
    (145377, 41169),
    (145380, 41170),
    (145383, 41171),
    (145410, 41207),
    (145413, 41208),
    (145416, 2684662),
    (145419, 41210),
    (145422, 41184),
    (145425, 41185),
    (145428, 41186),
    (145431, 41187),
    (145446, 41191),
    (145449, 41192),
    (145452, 41193),
    (145455, 41194),
    (145470, 41213),
    (145473, 41214),
    (145476, 41215),
    (145479, 41216),
    (145482, 41228),
    (145485, 41229),
    (145488, 41230),
    (145491, 41231),
    (145506, 41238),
    (145509, 41239),
    (145512, 41240),
    (145515, 41241),
    (145530, 41247),
    (145533, 41248),
    (145536, 41249),
    (145539, 41250),
    (145554, 2684697),
    (145557, 2684698),
    (145560, 2684699),
    (145563, 2684700),
    (145566, 2684701),
    (145569, 2684702),
    (145572, 2684703),
    (145575, 2684704),
    (145590, 2684723),
    (145593, 2684724),
    (145596, 2684725),
    (145599, 2684726),
    (145614, 2684737),
    (145617, 2684738),
    (145620, 2684739),
    (145623, 2684740),
    (145638, 2684754),
    (145641, 2684755),
    (145644, 2684756),
    (145647, 2684757),
    (145650, 101510859),
    (145653, 101510860),
    (145656, 101510861),
    (145659, 101510862),
    (145674, 101510890),
    (145677, 101510891),
    (145680, 101510892),
    (145683, 101510893),
    (145698, 101510907),
    (145701, 101510908),
    (145704, 101510909),
    (145707, 101510910),
    (145722, 101511020),
    (145725, 101511019),
    (145728, 101511018),
    (145731, 101511017),
    (145734, 401510071),
    (145737, 401510072),
    (145740, 401510073),
    (145743, 401510074),
];

// Exact native permanent shoes, direct choices 0..3 only.
const SHOES: [(u32, i64); 132] = [
    (155002, 41868),
    (155005, 41869),
    (155008, 41870),
    (155011, 41871),
    (155014, 41872),
    (155017, 41873),
    (155020, 41874),
    (155023, 41875),
    (155026, 41876),
    (155029, 41877),
    (155032, 41878),
    (155035, 41879),
    (155086, 41884),
    (155089, 41885),
    (155092, 41886),
    (155095, 41887),
    (155110, 41896),
    (155113, 41897),
    (155116, 41898),
    (155119, 41899),
    (155134, 41892),
    (155137, 41893),
    (155140, 41894),
    (155143, 41895),
    (155158, 41900),
    (155161, 41901),
    (155164, 41902),
    (155167, 41903),
    (155182, 41888),
    (155185, 41889),
    (155188, 41890),
    (155191, 41891),
    (155206, 41910),
    (155209, 41911),
    (155212, 41912),
    (155215, 41913),
    (155230, 41914),
    (155233, 41915),
    (155236, 41916),
    (155239, 41917),
    (155254, 41930),
    (155257, 41931),
    (155260, 41932),
    (155263, 41933),
    (155290, 41918),
    (155293, 41919),
    (155296, 41920),
    (155299, 41921),
    (155314, 41905),
    (155317, 41906),
    (155320, 41907),
    (155323, 41908),
    (155326, 2684902),
    (155329, 2684903),
    (155332, 2684904),
    (155335, 2684905),
    (155362, 41952),
    (155365, 41953),
    (155368, 41954),
    (155371, 41955),
    (155374, 41944),
    (155377, 41945),
    (155380, 41946),
    (155383, 41947),
    (155410, 41981),
    (155413, 41982),
    (155416, 41983),
    (155419, 41984),
    (155422, 41958),
    (155425, 41959),
    (155428, 41960),
    (155431, 41961),
    (155446, 41965),
    (155449, 41966),
    (155452, 41967),
    (155455, 41968),
    (155470, 41987),
    (155473, 41988),
    (155476, 41989),
    (155479, 41990),
    (155482, 42005),
    (155485, 42006),
    (155488, 42007),
    (155491, 42008),
    (155506, 42012),
    (155509, 42013),
    (155512, 42014),
    (155515, 42015),
    (155530, 42021),
    (155533, 42022),
    (155536, 42023),
    (155539, 42024),
    (155554, 2684955),
    (155557, 2684956),
    (155560, 2684957),
    (155563, 2684958),
    (155566, 2684959),
    (155569, 2684960),
    (155572, 2684961),
    (155575, 2684962),
    (155590, 2684981),
    (155593, 2684982),
    (155596, 2684983),
    (155599, 2684984),
    (155614, 2684995),
    (155617, 2684996),
    (155620, 2684997),
    (155623, 2684998),
    (155638, 2685012),
    (155641, 2685013),
    (155644, 2685014),
    (155647, 2685015),
    (155650, 101540612),
    (155653, 101540613),
    (155656, 101540614),
    (155659, 101540615),
    (155674, 101540641),
    (155677, 101540642),
    (155680, 101540643),
    (155683, 101540644),
    (155698, 101540658),
    (155701, 101540659),
    (155704, 101540660),
    (155707, 101540661),
    (155722, 101540771),
    (155725, 101540770),
    (155728, 101540769),
    (155731, 101540768),
    (155734, 401540067),
    (155737, 401540068),
    (155740, 401540069),
    (155743, 401540070),
];

// Exact native permanent waist avatars, direct choices 0..5 only.
const WAIST: [(u32, i64); 132] = [
    (150002, 41440),
    (150005, 41441),
    (150008, 41442),
    (150011, 41443),
    (150014, 41432),
    (150017, 41433),
    (150020, 41434),
    (150023, 41435),
    (150026, 41436),
    (150029, 41437),
    (150032, 41438),
    (150035, 41439),
    (150074, 41444),
    (150077, 41445),
    (150080, 41446),
    (150083, 41447),
    (150086, 41456),
    (150089, 41457),
    (150092, 41458),
    (150095, 41459),
    (150098, 41452),
    (150101, 41453),
    (150104, 41454),
    (150107, 41455),
    (150110, 41460),
    (150113, 41461),
    (150116, 41462),
    (150119, 41463),
    (150122, 41448),
    (150125, 41449),
    (150128, 41450),
    (150131, 41451),
    (150134, 41469),
    (150137, 41470),
    (150140, 41471),
    (150143, 41472),
    (150146, 41473),
    (150149, 41474),
    (150152, 41475),
    (150155, 41476),
    (150170, 41487),
    (150173, 41488),
    (150176, 41489),
    (150179, 41490),
    (150206, 41477),
    (150209, 41478),
    (150212, 41479),
    (150215, 41480),
    (150218, 41464),
    (150221, 41465),
    (150224, 41466),
    (150227, 41467),
    (150230, 2684772),
    (150233, 2684773),
    (150236, 2684774),
    (150239, 2684775),
    (150266, 41505),
    (150269, 41506),
    (150272, 41507),
    (150275, 41508),
    (150278, 41499),
    (150281, 41500),
    (150284, 41501),
    (150287, 41502),
    (150314, 41530),
    (150317, 41531),
    (150320, 41532),
    (150323, 41533),
    (150326, 41511),
    (150329, 41512),
    (150332, 41513),
    (150335, 41514),
    (150350, 41517),
    (150353, 41518),
    (150356, 41519),
    (150359, 41520),
    (150374, 41536),
    (150377, 41537),
    (150380, 41538),
    (150383, 41539),
    (150386, 41550),
    (150389, 41551),
    (150392, 41552),
    (150395, 41553),
    (150410, 41559),
    (150413, 41560),
    (150416, 41561),
    (150419, 41562),
    (150434, 41563),
    (150437, 41564),
    (150440, 41565),
    (150443, 41566),
    (150458, 2684825),
    (150461, 2684826),
    (150464, 2684827),
    (150467, 2684828),
    (150470, 2684829),
    (150473, 2684830),
    (150476, 2684831),
    (150479, 2684832),
    (150494, 2684846),
    (150497, 2684847),
    (150500, 2684848),
    (150503, 2684849),
    (150518, 2684860),
    (150521, 2684861),
    (150524, 2684862),
    (150527, 2684863),
    (150542, 2684877),
    (150545, 2684878),
    (150548, 2684879),
    (150551, 2684880),
    (150554, 101530462),
    (150557, 101530463),
    (150560, 101530464),
    (150563, 101530465),
    (150578, 101530486),
    (150581, 101530487),
    (150584, 101530488),
    (150587, 101530489),
    (150602, 101530502),
    (150605, 101530503),
    (150608, 101530504),
    (150611, 101530505),
    (150626, 101530599),
    (150629, 101530598),
    (150632, 101530597),
    (150635, 101530596),
    (150638, 401530040),
    (150641, 401530041),
    (150644, 401530042),
    (150647, 401530043),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SourceOffer {
    item: i64,
    cost: i64,
    max_ability: u8,
}

fn source_offer(product: u32) -> Option<SourceOffer> {
    if let Some((_, item)) = HATS.iter().find(|(id, _)| *id == product) {
        return Some(SourceOffer {
            item: *item,
            cost: COST,
            max_ability: 4,
        });
    }
    if let Some((_, item)) = HAIR.iter().find(|(id, _)| *id == product) {
        return Some(SourceOffer {
            item: *item,
            cost: HAIR_COST,
            max_ability: 4,
        });
    }
    if let Some((_, item)) = PANTS.iter().find(|(id, _)| *id == product) {
        return Some(SourceOffer {
            item: *item,
            cost: PANTS_COST,
            max_ability: 2,
        });
    }
    if let Some((_, item)) = SHOES.iter().find(|(id, _)| *id == product) {
        return Some(SourceOffer {
            item: *item,
            cost: SHOES_COST,
            max_ability: 3,
        });
    }
    WAIST
        .iter()
        .find(|(id, _)| *id == product)
        .map(|(_, item)| SourceOffer {
            item: *item,
            cost: WAIST_COST,
            max_ability: 5,
        })
}

#[cfg(test)]
fn source_item(product: u32) -> Option<i64> {
    source_offer(product).map(|offer| offer.item)
}

#[cfg(test)]
const PRODUCT: u32 = 120002;
#[cfg(test)]
const ITEM: i64 = 39032;
const PERIOD: i32 = 3;
const COST: i64 = 4500;
const HAIR_COST: i64 = 6200;
const PANTS_COST: i64 = 6500;
const SHOES_COST: i64 = 4500;
const WAIST_COST: i64 = 4500;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    product: u32,
    period: u8,
    ability: u8,
}

/// Exact ordinary single plain legacy line for these fixed source catalog SKUs.
/// Other cart shapes/products remain outside this service.
pub fn parse_request(body: &[u8]) -> Option<Request> {
    if body.len() != 19
        || !matches!(body[0], 0 | 2)
        || body[1..5] != [0, 1, 0, 0]
        || body[11..].iter().any(|&v| v != 0)
    {
        return None;
    }
    let product = u32::from_le_bytes(body[7..11].try_into().ok()?);
    source_offer(product)?;
    Some(Request {
        product,
        period: body[6],
        ability: body[5],
    })
}

fn cera(row: Option<&CharacterRecord>) -> i64 {
    row.and_then(|row| row.state().ok())
        .and_then(|state| state["cera"].as_i64())
        .filter(|amount| (0..=i64::from(i32::MAX)).contains(amount))
        .unwrap_or(0)
}

pub struct Plan {
    pub character: CharacterRecord,
    product: u32,
    item: i64,
    cost: i64,
    slot: i32,
    purchased_at: i64,
    ability: i32,
}

/// Strictly retain existing, canonical source avatar rows. A malformed
/// document must not be interpreted as an empty inventory and overwritten.
fn existing_rows(state: &Value) -> Option<Vec<Value>> {
    if state
        .get("avatar_expansion_stage")
        .is_some_and(|v| v.as_i64().is_none_or(|n| !(0..=45).contains(&n)))
    {
        return None;
    }
    let mut result = Vec::new();
    let mut occupied = BTreeSet::new();
    if let Some(raw) = state.get("avatar_inventory") {
        for row in raw.as_array()? {
            let values = row.as_array().filter(|v| v.len() == 6)?;
            let slot = values[0].as_i64().filter(|s| (0..=479).contains(s))?;
            values[1]
                .as_i64()
                .filter(|i| (1..=i64::from(u32::MAX)).contains(i))?;
            if !crate::avatar_inventory::valid_period(values[1].as_i64()?, values[2].as_i64()?) {
                return None;
            }
            values[3].as_i64()?;
            values[4].as_i64().filter(|n| *n > 0)?;
            i32::try_from(values[5].as_i64()?).ok()?;
            if !occupied.insert(slot) {
                return None;
            }
            result.push(row.clone());
        }
    }
    Some(result)
}

/// Plan one of the fixed paid permanent swordman/demonic-swordman hats/hairstyles/pants/shoes/waist. The SKU, price,
/// eligible jobs and options are fixed by the source, never supplied by a
/// caller. This requires the exact already owned physical role and wallet.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(offer) = source_offer(request.product) else {
        return Ok(None);
    };
    let amount = cera(Some(row));
    if row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|existing| existing == row)
        || snapshot.globals["AccountCera"][row.account_id.as_str()].as_i64() != Some(amount)
        || amount < offer.cost
        || request.period != PERIOD as u8
        || !matches!(row.job, 0 | 9)
        || request.ability > offer.max_ability
        || now < 0
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let Some(mut items) = existing_rows(&state) else {
        return Ok(None);
    };
    let last = 119 + i32::from(crate::avatar_inventory::extra_slots(&state));
    let occupied: BTreeSet<i32> = items
        .iter()
        .filter_map(|r| r[0].as_i64().and_then(|s| i32::try_from(s).ok()))
        .collect();
    // Do not normalize or relocate anomalous old rows outside the actual bag.
    if occupied.iter().any(|slot| *slot > last) {
        return Ok(None);
    }
    let Some(slot) = (0..=last).find(|slot| !occupied.contains(slot)) else {
        return Ok(None);
    };
    let ability = i32::from(request.ability);
    items.push(json!([slot, offer.item, PERIOD, now, 1, ability]));
    items.sort_by_key(|row| row[0].as_i64().expect("validated slot"));
    state["avatar_inventory"] = Value::Array(items);
    state["cera"] = json!(amount - offer.cost);
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    let character = commit_projection(snapshot, row, &next, now)?;
    Ok(Some(Plan {
        character,
        product: request.product,
        item: offer.item,
        cost: offer.cost,
        slot,
        purchased_at: now,
        ability,
    }))
}

pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub publication_failure: Option<StoreError>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn wallet(amount: i64) -> EntryPacket {
    let mut body = vec![1];
    body.extend((amount as u32).to_le_bytes());
    body.extend([0; 8]);
    packet(0, 53, body)
}
fn reject(product: u32, error: u8, amount: i64) -> Outcome {
    let mut body = vec![0, error, 0, 0];
    body.extend(u32::MAX.to_le_bytes());
    body.extend(product.to_le_bytes());
    body.extend([0; 12]);
    Outcome {
        prepared: None,
        packets: vec![packet(1, 64, body), wallet(amount)],
        publication_failure: None,
    }
}

fn success_packets(planned: &Plan, amount: i64) -> Result<Vec<EntryPacket>, StoreError> {
    let mut ack = vec![1, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(planned.product.to_le_bytes());
    ack.extend([0; 14]);
    let avatar = crate::avatar_inventory::Avatar {
        slot: planned.slot,
        item: planned.item,
        period: PERIOD,
        started: planned.purchased_at,
        count: 1,
        ability: planned.ability,
    };
    // Original NewAvatar916 is the plain AvatarRow168 (no dye projection).
    let body = crate::avatar_inventory::bag_row(&avatar, planned.purchased_at)?;
    Ok(vec![
        packet(1, 64, ack),
        packet(0, 916, body),
        wallet(amount - planned.cost),
    ])
}

/// The existing native owner/selection authority and Cera transaction are
/// mandatory. Failure has no write or avatar grant; commit outcome unknown
/// remains unknown, rather than encouraging a double payment.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current_owner: bool,
    phase: &str,
    request: Request,
    now: i64,
) -> Result<Outcome, StoreError> {
    let Some(offer) = source_offer(request.product) else {
        return Ok(reject(request.product, 20, 0));
    };
    // Current-owner/phase and the cached physical authority are checked
    // before any wallet-dependent response. A rejected old or foreign view
    // never receives an account balance from this new handler.
    let Some(selected) = selected.filter(|_| current_owner && phase == "Town") else {
        return Ok(reject(request.product, 20, 0));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(reject(request.product, 20, 0));
        }
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        || !requested.is_some_and(|old| {
            old.row.id == selected.id
                && old.row.account_id == selected.account_id
                && old.row.state_json == selected.state_json
                && fixed_view_revision(&snapshot, &selected.account_id).ok()
                    == Some(old.fixed_revision)
        })
    {
        return Ok(reject(request.product, 20, 0));
    }
    let physical = source_selected_physical(&snapshot, selected)?;
    let amount = cera(Some(&physical));
    if snapshot.account.id != physical.account_id
        || !snapshot.characters.iter().any(|row| row == &physical)
        || cera(Some(selected)) != amount
        || snapshot.globals["AccountCera"][physical.account_id.as_str()].as_i64() != Some(amount)
    {
        return Ok(reject(request.product, 20, 0));
    }
    if request.period != PERIOD as u8 || request.ability == 255 {
        return Ok(reject(request.product, 20, amount));
    }
    if amount < offer.cost {
        return Ok(reject(request.product, 11, amount));
    }
    let planned = match plan(&snapshot, &physical, request, now) {
        Ok(Some(planned)) => planned,
        Ok(None) | Err(StoreError::InvalidRecord) => {
            return Ok(reject(request.product, 20, amount));
        }
        Err(error) => return Err(error),
    };
    let saved =
        match store.save_native_cera_debit_stage(&snapshot, &planned.character, planned.cost) {
            Ok(saved) => saved,
            Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
            Err(_) => return Ok(reject(request.product, 20, amount)),
        };
    // Publish only after the durable transaction, retaining its committed row
    // if preparing the display fails. A permanent row has no time-dependent
    // serialization failure for its exact valid source metadata.
    let (packets, publication_failure) = match success_packets(&planned, amount) {
        Ok(packets) => (packets, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRecord, NativeMysqlConfig};

    const NOW: i64 = 1_798_300_000;

    fn row(id: u16, owner: &str, job: u8, amount: i32, avatars: Value) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: owner.into(),
            slot: id - 1,
            name: format!("Fixture{id}"),
            level: 10,
            job,
            state_json: json!({"cera": amount, "avatar_inventory":avatars, "unknown":"keep+me", "inventory":[]}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }

    fn account(owner: &str) -> AccountRecord {
        AccountRecord {
            id: owner.into(),
            created: 0,
            password_hash: None,
            other: Default::default(),
        }
    }

    fn empty_material_view() -> Value {
        json!({"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]})
    }

    fn snapshot(row: &CharacterRecord) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 3,
            globals: json!({
                "AccountCera": {(row.account_id.clone()):cera(Some(row))},
                "AccountFixedMaterials": {(row.account_id.clone()): empty_material_view()}
            }),
            account: account(&row.account_id),
            characters: vec![row.clone()],
        }
    }

    fn request(ability: u8) -> Request {
        Request {
            product: PRODUCT,
            period: 3,
            ability,
        }
    }

    #[test]
    fn only_plain_single_source_sku_is_recognized() {
        let mut body = vec![0, 0, 1, 0, 0, 2, 3];
        body.extend(PRODUCT.to_le_bytes());
        body.extend([0; 8]);
        assert_eq!(parse_request(&body), Some(request(2)));
        for (at, val) in [
            (0, 1),
            (1, 1),
            (2, 2),
            (3, 1),
            (4, 1),
            (7, 1),
            (11, 1),
            (18, 1),
        ] {
            let mut invalid = body.clone();
            invalid[at] = val;
            assert!(parse_request(&invalid).is_none());
        }
    }

    #[test]
    fn fixed_source_style_is_paid_and_allocated_as_separate_sorted_instance() {
        let row = row(
            1,
            "fixture",
            0,
            10_000,
            json!([[2, 39032, 3, NOW - 10, 1, 0], [0, 39032, 3, NOW - 20, 1, 1]]),
        );
        let snap = snapshot(&row);
        let first = plan(&snap, &row, request(4), NOW).unwrap().unwrap();
        let state = first.character.state().unwrap();
        assert_eq!(first.slot, 1);
        assert_eq!(
            state["avatar_inventory"],
            json!([
                [0, 39032, 3, NOW - 20, 1, 1],
                [1, 39032, 3, NOW, 1, 4],
                [2, 39032, 3, NOW - 10, 1, 0]
            ])
        );
        assert_eq!(state["cera"], 5500);
        assert_eq!(state["inventory"], row.state().unwrap()["inventory"]);
        assert_eq!(state["unknown"], "keep+me");
        assert!(first.character.state_json.contains("\\u002B"));
        assert_eq!(row.state().unwrap()["cera"], 10_000);
        let packets = success_packets(&first, 10_000).unwrap();
        assert_eq!(
            packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(1, 64), (0, 916), (0, 53)]
        );
        assert_eq!(packets[0].body.len(), 24);
        assert_eq!(packets[1].body.len(), 168);
        assert_eq!(&packets[1].body[14..16], &4u16.to_le_bytes());
        assert_eq!(&packets[2].body[1..5], &5500u32.to_le_bytes());
    }

    fn source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-hat-twelve-fd72.json"
        ))
        .unwrap()
    }

    fn full_source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-hat-family-132-fd72.json"
        ))
        .unwrap()
    }

    fn plain_body(product: u32, ability: u8) -> Vec<u8> {
        let mut body = vec![0, 0, 1, 0, 0, ability, 3];
        body.extend(product.to_le_bytes());
        body.extend([0; 8]);
        body
    }

    #[test]
    fn every_fixed_source_option_and_job_preserves_exact_permanent_display() {
        let fixture = full_source_fixture();
        assert_eq!(
            fixture["source_commit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        assert_eq!(fixture["remaining_family_count"], 120);
        assert_eq!(fixture["excluded_original_timed_product_count"], 264);
        let old_fixture = source_fixture();
        assert_eq!(
            &family[..12],
            old_fixture["family"].as_array().unwrap().as_slice()
        );
        let mut exact = Vec::new();
        // Compare the full source metadata and layouts rather than selected
        // byte substrings. 132 named products x 2 source jobs x 5 options.
        for entry in family {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            exact.push((product, item));
            assert_eq!(entry["price_cera"], 4500);
            assert_eq!(entry["period"], 3);
            assert_eq!(entry["quantity"], 1);
            assert_eq!(entry["jobs"], json!([0, 9]));
            assert_eq!(entry["options"], json!([0, 1, 2, 3, 4]));
            assert_eq!(entry["native_model_job_mask"], 513);
            assert_eq!(entry["equipment_kind"], "[hat avatar]");
            assert_eq!(entry["ordinary_offer_overlap"], false);
            assert_eq!(entry["package_commodity"], false);
            assert_eq!(source_item(product), Some(item));
            for unrelated in [product - 2, product - 1, 120038, 120077, 105522, 999999] {
                assert!(parse_request(&plain_body(unrelated, 0)).is_none());
            }
            for job in [0, 9] {
                for ability in 0..=4 {
                    let row = row(1, "fixture", job, 4500, json!([]));
                    let request = parse_request(&plain_body(product, ability)).unwrap();
                    let planned = plan(&snapshot(&row), &row, request, NOW).unwrap().unwrap();
                    assert_eq!(
                        planned.character.state().unwrap()["avatar_inventory"],
                        json!([[0, item, 3, NOW, 1, ability]])
                    );
                    assert_eq!(planned.character.state().unwrap()["cera"], 0);
                    let packets = success_packets(&planned, 4500).unwrap();
                    let mut expected_ack = [0_u8; 24];
                    expected_ack[0] = 1;
                    expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                    let mut expected_avatar = [0_u8; 168];
                    expected_avatar[0] = 1;
                    expected_avatar[1] = 1;
                    expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                    expected_avatar[14] = ability;
                    let expected_wallet = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                    assert_eq!(
                        packets
                            .iter()
                            .map(|p| (p.class, p.opcode, p.compressed))
                            .collect::<Vec<_>>(),
                        [(1, 64, false), (0, 916, false), (0, 53, false)]
                    );
                    assert_eq!(packets[0].body, expected_ack);
                    assert_eq!(packets[1].body, expected_avatar);
                    assert_eq!(packets[2].body, expected_wallet);
                }
            }
            let wrong_job = row(1, "fixture", 1, 4500, json!([]));
            let valid = parse_request(&plain_body(product, 0)).unwrap();
            assert!(
                plan(&snapshot(&wrong_job), &wrong_job, valid, NOW)
                    .unwrap()
                    .is_none()
            );
            let allowed = row(1, "fixture", 0, 4500, json!([]));
            let wrong_option = parse_request(&plain_body(product, 5)).unwrap();
            assert!(
                plan(&snapshot(&allowed), &allowed, wrong_option, NOW)
                    .unwrap()
                    .is_none()
            );
            let mut bad_period = plain_body(product, 0);
            bad_period[6] = 2;
            assert!(
                plan(
                    &snapshot(&allowed),
                    &allowed,
                    parse_request(&bad_period).unwrap(),
                    NOW
                )
                .unwrap()
                .is_none()
            );
        }
        assert_eq!(exact.as_slice(), &HATS);
    }

    fn hair_source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-hair-family-132-fd72.json"
        ))
        .unwrap()
    }

    #[test]
    fn permanent_hairstyles_use_exact_source_price_options_and_separate_instances() {
        let fixture = hair_source_fixture();
        assert_eq!(
            fixture["source_commit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        assert_eq!(fixture["excluded_original_timed_product_count"], 264);
        let mut mapped = Vec::new();
        for entry in family {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            mapped.push((product, item));
            assert_eq!(entry["price_cera"], 6200);
            assert_eq!(entry["period"], 3);
            assert_eq!(entry["quantity"], 1);
            assert_eq!(entry["jobs"], json!([0, 9]));
            assert_eq!(entry["options"], json!([0, 1, 2, 3, 4]));
            assert_eq!(entry["native_model_job_mask"], 513);
            assert_eq!(entry["equipment_kind"], "[hair avatar]");
            assert_eq!(entry["worn_kind_index"], 1);
            assert_eq!(entry["ordinary_offer_overlap"], false);
            assert_eq!(entry["package_commodity"], false);
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6200,
                    max_ability: 4
                })
            );
            assert!(
                HATS.iter()
                    .all(|(hat, hat_item)| *hat != product && *hat_item != item)
            );
            for unrelated in [product - 2, product - 1, 125038, 125041, 105522, 999999] {
                assert!(parse_request(&plain_body(unrelated, 0)).is_none());
            }

            for job in [0, 9] {
                for ability in 0..=4 {
                    let owned = row(
                        1,
                        "fixture",
                        job,
                        6200,
                        json!([[0, item, 3, NOW - 10, 1, 0]]),
                    );
                    let selected = parse_request(&plain_body(product, ability)).unwrap();
                    let planned = plan(&snapshot(&owned), &owned, selected, NOW)
                        .unwrap()
                        .unwrap();
                    let state = planned.character.state().unwrap();
                    assert_eq!(
                        state["avatar_inventory"],
                        json!([[0, item, 3, NOW - 10, 1, 0], [1, item, 3, NOW, 1, ability]])
                    );
                    assert_eq!(state["cera"], 0);
                    assert_eq!(state["inventory"], owned.state().unwrap()["inventory"]);
                    let packets = success_packets(&planned, 6200).unwrap();
                    let mut expected_ack = [0_u8; 24];
                    expected_ack[0] = 1;
                    expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                    let mut expected_avatar = [0_u8; 168];
                    expected_avatar[0] = 1;
                    expected_avatar[1] = 1;
                    expected_avatar[3..5].copy_from_slice(&1_u16.to_le_bytes());
                    expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                    expected_avatar[14] = ability;
                    assert_eq!(
                        packets
                            .iter()
                            .map(|p| (p.class, p.opcode, p.compressed))
                            .collect::<Vec<_>>(),
                        [(1, 64, false), (0, 916, false), (0, 53, false)]
                    );
                    assert_eq!(packets[0].body, expected_ack);
                    assert_eq!(packets[1].body, expected_avatar);
                    assert_eq!(packets[2].body, wallet(0).body);
                }
            }
            let req = parse_request(&plain_body(product, 0)).unwrap();
            let hat_budget = row(1, "fixture", 0, 4500, json!([]));
            let short = row(1, "fixture", 0, 6199, json!([]));
            let wrong_job = row(1, "fixture", 1, 6200, json!([]));
            for row in [&hat_budget, &short, &wrong_job] {
                assert!(plan(&snapshot(row), row, req, NOW).unwrap().is_none());
            }
            let legitimate = row(1, "fixture", 0, 6200, json!([]));
            let bad_option = parse_request(&plain_body(product, 5)).unwrap();
            assert!(
                plan(&snapshot(&legitimate), &legitimate, bad_option, NOW)
                    .unwrap()
                    .is_none()
            );
            let mut wrong_period = plain_body(product, 0);
            wrong_period[6] = 2;
            assert!(
                plan(
                    &snapshot(&legitimate),
                    &legitimate,
                    parse_request(&wrong_period).unwrap(),
                    NOW
                )
                .unwrap()
                .is_none()
            );
        }
        assert_eq!(mapped.as_slice(), &HAIR);
        for (product, item) in HATS {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 4
                })
            );
        }
    }

    fn pants_source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-pants-family-132-fd72.json"
        ))
        .unwrap()
    }

    #[test]
    fn permanent_pants_use_exact_source_price_options_and_separate_instances() {
        let fixture = pants_source_fixture();
        assert_eq!(
            fixture["source_commit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        assert_eq!(fixture["excluded_original_timed_product_count"], 264);
        let mut mapped = Vec::new();
        for entry in family {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            mapped.push((product, item));
            assert_eq!(entry["price_cera"], 6500);
            assert_eq!(entry["period"], 3);
            assert_eq!(entry["quantity"], 1);
            assert_eq!(entry["jobs"], json!([0, 9]));
            assert_eq!(entry["options"], json!([0, 1, 2]));
            assert_eq!(entry["native_model_job_mask"], 513);
            assert_eq!(entry["equipment_kind"], "[pants avatar]");
            assert_eq!(entry["worn_kind_index"], 4);
            assert_eq!(entry["ordinary_offer_overlap"], false);
            assert_eq!(entry["package_commodity"], false);
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6500,
                    max_ability: 2
                })
            );
            assert!(
                HATS.iter()
                    .chain(HAIR.iter())
                    .all(|(hat, hat_item)| *hat != product && *hat_item != item)
            );
            for unrelated in [product - 2, product - 1, 145038, 145041, 105522, 999999] {
                assert!(parse_request(&plain_body(unrelated, 0)).is_none());
            }

            for job in [0, 9] {
                for ability in 0..=2 {
                    let owned = row(
                        1,
                        "fixture",
                        job,
                        6500,
                        json!([[0, item, 3, NOW - 10, 1, 0]]),
                    );
                    let selected = parse_request(&plain_body(product, ability)).unwrap();
                    let planned = plan(&snapshot(&owned), &owned, selected, NOW)
                        .unwrap()
                        .unwrap();
                    let state = planned.character.state().unwrap();
                    assert_eq!(
                        state["avatar_inventory"],
                        json!([[0, item, 3, NOW - 10, 1, 0], [1, item, 3, NOW, 1, ability]])
                    );
                    assert_eq!(state["cera"], 0);
                    assert_eq!(state["inventory"], owned.state().unwrap()["inventory"]);
                    let packets = success_packets(&planned, 6500).unwrap();
                    let mut expected_ack = [0_u8; 24];
                    expected_ack[0] = 1;
                    expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                    let mut expected_avatar = [0_u8; 168];
                    expected_avatar[0] = 1;
                    expected_avatar[1] = 1;
                    expected_avatar[3..5].copy_from_slice(&1_u16.to_le_bytes());
                    expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                    expected_avatar[14] = ability;
                    assert_eq!(
                        packets
                            .iter()
                            .map(|p| (p.class, p.opcode, p.compressed))
                            .collect::<Vec<_>>(),
                        [(1, 64, false), (0, 916, false), (0, 53, false)]
                    );
                    assert_eq!(packets[0].body, expected_ack);
                    assert_eq!(packets[1].body, expected_avatar);
                    assert_eq!(packets[2].body, wallet(0).body);
                }
            }
            let req = parse_request(&plain_body(product, 0)).unwrap();
            let hat_budget = row(1, "fixture", 0, 4500, json!([]));
            let hair_budget = row(1, "fixture", 0, 6200, json!([]));
            let short = row(1, "fixture", 0, 6499, json!([]));
            let wrong_job = row(1, "fixture", 1, 6500, json!([]));
            for row in [&hat_budget, &hair_budget, &short, &wrong_job] {
                assert!(plan(&snapshot(row), row, req, NOW).unwrap().is_none());
            }
            let legitimate = row(1, "fixture", 0, 6500, json!([]));
            for bad in [3, 4, 255] {
                let bad_option = parse_request(&plain_body(product, bad)).unwrap();
                assert!(
                    plan(&snapshot(&legitimate), &legitimate, bad_option, NOW)
                        .unwrap()
                        .is_none()
                );
            }
            let mut wrong_period = plain_body(product, 0);
            wrong_period[6] = 2;
            assert!(
                plan(
                    &snapshot(&legitimate),
                    &legitimate,
                    parse_request(&wrong_period).unwrap(),
                    NOW
                )
                .unwrap()
                .is_none()
            );
        }
        assert_eq!(mapped.as_slice(), &PANTS);
        for (product, item) in HAIR {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6200,
                    max_ability: 4
                })
            );
        }
        for (product, item) in HATS {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 4
                })
            );
        }
    }

    fn shoes_source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-shoes-family-132-fd72.json"
        ))
        .unwrap()
    }

    #[test]
    fn permanent_shoes_use_exact_source_price_options_and_separate_instances() {
        let fixture = shoes_source_fixture();
        assert_eq!(
            fixture["source_commit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        assert_eq!(fixture["excluded_original_timed_product_count"], 264);
        let mut mapped = Vec::new();
        for entry in family {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            mapped.push((product, item));
            assert_eq!(entry["price_cera"], 4500);
            assert_eq!(entry["period"], 3);
            assert_eq!(entry["quantity"], 1);
            assert_eq!(entry["jobs"], json!([0, 9]));
            assert_eq!(entry["options"], json!([0, 1, 2, 3]));
            assert_eq!(entry["native_model_job_mask"], 513);
            assert_eq!(entry["equipment_kind"], "[shoes avatar]");
            assert_eq!(entry["worn_kind_index"], 5);
            assert_eq!(entry["ordinary_offer_overlap"], false);
            assert_eq!(entry["package_commodity"], false);
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 3
                })
            );
            assert!(
                HATS.iter()
                    .chain(HAIR.iter())
                    .chain(PANTS.iter())
                    .all(|(hat, hat_item)| *hat != product && *hat_item != item)
            );
            for unrelated in [product - 2, product - 1, 155038, 155041, 105522, 999999] {
                assert!(parse_request(&plain_body(unrelated, 0)).is_none());
            }

            for job in [0, 9] {
                for ability in 0..=3 {
                    let owned = row(
                        1,
                        "fixture",
                        job,
                        4500,
                        json!([[0, item, 3, NOW - 10, 1, 0]]),
                    );
                    let selected = parse_request(&plain_body(product, ability)).unwrap();
                    let planned = plan(&snapshot(&owned), &owned, selected, NOW)
                        .unwrap()
                        .unwrap();
                    let state = planned.character.state().unwrap();
                    assert_eq!(
                        state["avatar_inventory"],
                        json!([[0, item, 3, NOW - 10, 1, 0], [1, item, 3, NOW, 1, ability]])
                    );
                    assert_eq!(state["cera"], 0);
                    assert_eq!(state["inventory"], owned.state().unwrap()["inventory"]);
                    let packets = success_packets(&planned, 4500).unwrap();
                    let mut expected_ack = [0_u8; 24];
                    expected_ack[0] = 1;
                    expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                    let mut expected_avatar = [0_u8; 168];
                    expected_avatar[0] = 1;
                    expected_avatar[1] = 1;
                    expected_avatar[3..5].copy_from_slice(&1_u16.to_le_bytes());
                    expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                    expected_avatar[14] = ability;
                    assert_eq!(
                        packets
                            .iter()
                            .map(|p| (p.class, p.opcode, p.compressed))
                            .collect::<Vec<_>>(),
                        [(1, 64, false), (0, 916, false), (0, 53, false)]
                    );
                    assert_eq!(packets[0].body, expected_ack);
                    assert_eq!(packets[1].body, expected_avatar);
                    assert_eq!(packets[2].body, wallet(0).body);
                }
            }
            let req = parse_request(&plain_body(product, 0)).unwrap();
            let short = row(1, "fixture", 0, 4499, json!([]));
            let wrong_job = row(1, "fixture", 1, 4500, json!([]));
            for row in [&short, &wrong_job] {
                assert!(plan(&snapshot(row), row, req, NOW).unwrap().is_none());
            }
            let legitimate = row(1, "fixture", 0, 4500, json!([]));
            for bad in [4, 255] {
                let bad_option = parse_request(&plain_body(product, bad)).unwrap();
                assert!(
                    plan(&snapshot(&legitimate), &legitimate, bad_option, NOW)
                        .unwrap()
                        .is_none()
                );
            }
            let mut wrong_period = plain_body(product, 0);
            wrong_period[6] = 2;
            assert!(
                plan(
                    &snapshot(&legitimate),
                    &legitimate,
                    parse_request(&wrong_period).unwrap(),
                    NOW
                )
                .unwrap()
                .is_none()
            );
        }
        assert_eq!(mapped.as_slice(), &SHOES);
        for (product, item) in PANTS {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6500,
                    max_ability: 2
                })
            );
        }
        for (product, item) in HAIR {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6200,
                    max_ability: 4
                })
            );
        }
        for (product, item) in HATS {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 4
                })
            );
        }
    }

    fn waist_source_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/permanent-waist-family-132-fd72.json"
        ))
        .unwrap()
    }

    #[test]
    fn permanent_waist_use_exact_source_price_options_and_separate_instances() {
        let fixture = waist_source_fixture();
        assert_eq!(
            fixture["source_commit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        assert_eq!(fixture["excluded_original_timed_product_count"], 264);
        let mut mapped = Vec::new();
        for entry in family {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            mapped.push((product, item));
            assert_eq!(entry["price_cera"], 4500);
            assert_eq!(entry["period"], 3);
            assert_eq!(entry["quantity"], 1);
            assert_eq!(entry["jobs"], json!([0, 9]));
            assert_eq!(entry["options"], json!([0, 1, 2, 3, 4, 5]));
            assert_eq!(entry["native_model_job_mask"], 513);
            assert_eq!(entry["equipment_kind"], "[waist avatar]");
            assert_eq!(entry["worn_kind_index"], 7);
            assert_eq!(entry["ordinary_offer_overlap"], false);
            assert_eq!(entry["package_commodity"], false);
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 5
                })
            );
            assert!(
                HATS.iter()
                    .chain(HAIR.iter())
                    .chain(PANTS.iter())
                    .chain(SHOES.iter())
                    .all(|(hat, hat_item)| *hat != product && *hat_item != item)
            );
            for unrelated in [product - 2, product - 1, 150038, 150041, 105522, 999999] {
                assert!(parse_request(&plain_body(unrelated, 0)).is_none());
            }

            for job in [0, 9] {
                for ability in 0..=5 {
                    let owned = row(
                        1,
                        "fixture",
                        job,
                        4500,
                        json!([[0, item, 3, NOW - 10, 1, 0]]),
                    );
                    let selected = parse_request(&plain_body(product, ability)).unwrap();
                    let planned = plan(&snapshot(&owned), &owned, selected, NOW)
                        .unwrap()
                        .unwrap();
                    let state = planned.character.state().unwrap();
                    assert_eq!(
                        state["avatar_inventory"],
                        json!([[0, item, 3, NOW - 10, 1, 0], [1, item, 3, NOW, 1, ability]])
                    );
                    assert_eq!(state["cera"], 0);
                    assert_eq!(state["inventory"], owned.state().unwrap()["inventory"]);
                    let packets = success_packets(&planned, 4500).unwrap();
                    let mut expected_ack = [0_u8; 24];
                    expected_ack[0] = 1;
                    expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                    let mut expected_avatar = [0_u8; 168];
                    expected_avatar[0] = 1;
                    expected_avatar[1] = 1;
                    expected_avatar[3..5].copy_from_slice(&1_u16.to_le_bytes());
                    expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                    expected_avatar[14] = ability;
                    assert_eq!(
                        packets
                            .iter()
                            .map(|p| (p.class, p.opcode, p.compressed))
                            .collect::<Vec<_>>(),
                        [(1, 64, false), (0, 916, false), (0, 53, false)]
                    );
                    assert_eq!(packets[0].body, expected_ack);
                    assert_eq!(packets[1].body, expected_avatar);
                    assert_eq!(packets[2].body, wallet(0).body);
                }
            }
            let req = parse_request(&plain_body(product, 0)).unwrap();
            let short = row(1, "fixture", 0, 4499, json!([]));
            let wrong_job = row(1, "fixture", 1, 4500, json!([]));
            for row in [&short, &wrong_job] {
                assert!(plan(&snapshot(row), row, req, NOW).unwrap().is_none());
            }
            let legitimate = row(1, "fixture", 0, 4500, json!([]));
            for bad in [6, 255] {
                let bad_option = parse_request(&plain_body(product, bad)).unwrap();
                assert!(
                    plan(&snapshot(&legitimate), &legitimate, bad_option, NOW)
                        .unwrap()
                        .is_none()
                );
            }
            let mut wrong_period = plain_body(product, 0);
            wrong_period[6] = 2;
            assert!(
                plan(
                    &snapshot(&legitimate),
                    &legitimate,
                    parse_request(&wrong_period).unwrap(),
                    NOW
                )
                .unwrap()
                .is_none()
            );
        }
        assert_eq!(mapped.as_slice(), &WAIST);
        for (product, item) in SHOES {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 3
                })
            );
        }
        for (product, item) in PANTS {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6500,
                    max_ability: 2
                })
            );
        }
        for (product, item) in HAIR {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 6200,
                    max_ability: 4
                })
            );
        }
        for (product, item) in HATS {
            assert_eq!(
                source_offer(product),
                Some(SourceOffer {
                    item,
                    cost: 4500,
                    max_ability: 4
                })
            );
        }
    }

    #[test]
    fn unsupported_owner_wallet_options_job_period_and_legacy_corruption_never_plan() {
        for (job, amount, req) in [
            (1, 10_000, request(0)),
            (0, 4499, request(0)),
            (0, 10_000, request(5)),
            (
                0,
                10_000,
                Request {
                    product: PRODUCT,
                    period: 2,
                    ability: 0,
                },
            ),
            (0, 10_000, request(255)),
        ] {
            let row = row(1, "fixture", job, amount, json!([]));
            assert!(plan(&snapshot(&row), &row, req, NOW).unwrap().is_none());
        }
        let row = row(1, "fixture", 9, 4500, json!([]));
        let mut snap = snapshot(&row);
        assert!(plan(&snap, &row, request(0), NOW).unwrap().is_some());
        snap.account.id = "other-fixture".into();
        assert!(plan(&snap, &row, request(0), NOW).unwrap().is_none());
        let mut snap = snapshot(&row);
        snap.globals["AccountCera"]["fixture"] = json!(4501);
        assert!(plan(&snap, &row, request(0), NOW).unwrap().is_none());
        for bad in [
            json!(null),
            json!({}),
            json!([[0, 39032, 3, 0, 1, 0], [0, 39032, 3, 0, 1, 0]]),
            json!([[0, 39032, 3, 0, 1, 0], [1, 39032, 3, 0, 1, "bad"]]),
            json!([[300, 39032, 3, 0, 1, 0]]),
        ] {
            let row = self::row(1, "fixture", 0, 5000, bad);
            assert!(
                plan(&snapshot(&row), &row, request(0), NOW)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn full_bag_no_purchase_and_existing_legacy_capacity_preserved() {
        let full = json!(
            (0..=119)
                .map(|slot| json!([slot, 39032, 3, 0, 1, 0]))
                .collect::<Vec<_>>()
        );
        let row = row(1, "fixture", 0, 4500, full.clone());
        assert!(
            plan(&snapshot(&row), &row, request(1), NOW)
                .unwrap()
                .is_none()
        );
        let mut expanded = row.clone();
        let mut state = row.state().unwrap();
        state["avatar_expansion_stage"] = json!(1);
        expanded.state_json = state.to_string();
        let next = plan(&snapshot(&expanded), &expanded, request(1), NOW)
            .unwrap()
            .unwrap();
        assert_eq!(next.slot, 120);
        assert_eq!(next.character.state().unwrap()["avatar_expansion_stage"], 1);
        assert_eq!(next.character.state().unwrap()["cera"], 0);
        let mut malformed = expanded.clone();
        state["avatar_expansion_stage"] = json!("bad");
        malformed.state_json = state.to_string();
        assert!(
            plan(&snapshot(&malformed), &malformed, request(1), NOW)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    #[ignore = "requires fresh dedicated loopback MySQL avatar-purchase test schema"]
    fn actual_isolated_avatar_payment_rolls_back_and_uses_current_owner() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();
        let owner = "fixture-avatar-owner";
        let selected = row(1, owner, 0, 10_000, json!([]));
        let sibling = row(2, owner, 0, 10_000, json!([[0, 39032, 3, 0, 1, 0]]));
        let another = row(3, "fixture-other-owner", 0, 7777, json!([]));
        for (ordinal, role) in [&selected, &another].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)", params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [&selected, &sibling, &another].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",params!{"globals"=>json!({"AccountCera":{(owner):10000, "fixture-other-owner":7777}, "AccountFixedMaterials":{(owner):empty_material_view(), "fixture-other-owner":empty_material_view()}}).to_string()}).unwrap();
        let before = store.account_snapshot(owner).unwrap();
        let authority = RequestedRoster::from_physical(&before, &selected).unwrap();
        // A separate synthetic external document revision changes only the
        // hidden fixed-material credential, never its zero counts or role
        // bytes. The old view must not debit or disclose the account wallet.
        let mut changed_globals = before.globals.clone();
        changed_globals["AccountFixedMaterials"][owner]["Revision"] = json!(1);
        sql.exec_drop(
            "UPDATE cn100_world SET revision=revision+1,globals_json=:globals WHERE singleton=1",
            params! {"globals"=>changed_globals.to_string()},
        )
        .unwrap();
        let revised = store.account_snapshot(owner).unwrap();
        assert_eq!(revised.characters, before.characters);
        assert_eq!(
            revised.globals["AccountFixedMaterials"][owner]["Counts"],
            before.globals["AccountFixedMaterials"][owner]["Counts"]
        );
        assert_eq!(
            revised.globals["AccountCera"],
            before.globals["AccountCera"]
        );
        let hidden_stale = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(hidden_stale.prepared.is_none());
        assert_eq!(hidden_stale.packets[1].body, wallet(0).body);
        let after_hidden = store.account_snapshot(owner).unwrap();
        assert_eq!(after_hidden.revision, revised.revision);
        assert_eq!(after_hidden.globals, revised.globals);
        assert_eq!(after_hidden.characters, revised.characters);
        // Renew this ordinary fixture from the actual new account snapshot;
        // no reset or replacement of durable balances/progress.
        let before = after_hidden;
        let authority = RequestedRoster::from_physical(&before, &selected).unwrap();
        let foreign_before = store.account_snapshot(&another.account_id).unwrap();
        let assert_unchanged = || {
            let after = store.account_snapshot(owner).unwrap();
            assert_eq!(after.revision, before.revision);
            assert_eq!(after.characters, before.characters);
            assert_eq!(after.globals, before.globals);
        };
        for (current_owner, phase) in [(false, "Town"), (true, "Dungeon")] {
            let denied = execute(
                &store,
                Some(&selected),
                Some(&authority),
                current_owner,
                phase,
                request(1),
                NOW,
            )
            .unwrap();
            assert!(denied.prepared.is_none());
            assert_eq!(denied.packets[1].body, wallet(0).body);
        }
        let mut stale_authority = authority.clone();
        stale_authority.row.state_json = "{}".to_owned();
        let denied = execute(
            &store,
            Some(&selected),
            Some(&stale_authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(denied.prepared.is_none());
        assert_eq!(denied.packets[1].body, wallet(0).body);
        assert_unchanged();
        sql.query_drop("CREATE TRIGGER avatar_purchase_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated avatar purchase fault'").unwrap();
        let failed = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        sql.query_drop("DROP TRIGGER avatar_purchase_fault")
            .unwrap();
        assert!(failed.prepared.is_none());
        assert_eq!(failed.packets.len(), 2);
        assert_unchanged();
        let result = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(result.publication_failure.is_none());
        let saved = result.prepared.unwrap();
        let after = store.account_snapshot(owner).unwrap();
        assert_eq!(after.characters, saved.snapshot.characters);
        assert_eq!(after.globals["AccountCera"][owner], 5500);
        assert_eq!(
            after.globals["AccountFixedMaterials"],
            before.globals["AccountFixedMaterials"]
        );
        assert_eq!(
            saved.character.state().unwrap()["avatar_inventory"],
            json!([[0, ITEM, PERIOD, NOW, 1, 1]])
        );
        assert_eq!(
            after
                .characters
                .iter()
                .find(|r| r.id == 2)
                .unwrap()
                .state()
                .unwrap()["avatar_inventory"],
            sibling.state().unwrap()["avatar_inventory"]
        );
        assert!(after.characters.iter().all(|r| cera(Some(r)) == 5500));
        let foreign_after = store.account_snapshot(&another.account_id).unwrap();
        assert_eq!(foreign_after.characters, foreign_before.characters);
        assert_eq!(
            foreign_after.globals["AccountCera"][&another.account_id],
            7777
        );
        let stale = execute(
            &store,
            Some(&selected),
            Some(&authority),
            true,
            "Town",
            request(1),
            NOW,
        )
        .unwrap();
        assert!(stale.prepared.is_none());
        assert_eq!(stale.packets[1].body, wallet(0).body);
        assert_eq!(
            store.account_snapshot(owner).unwrap().characters,
            after.characters
        );
    }

    #[test]
    #[ignore = "fresh dedicated loopback MySQL permanent hats family test schema"]
    fn actual_isolated_permanent_hats_twelve_paid_family() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();
        let owner = "fixture-hats-owner";
        let old_hats = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 39033, 3, NOW - 200, 1, 1]
        ]);
        // Existing synthetic paid wallet, all 12 ordinary goods paid at source cost.
        let selected = row(1, owner, 9, 54_000, old_hats.clone());
        let sibling = row(2, owner, 0, 54_000, json!([[0, 39032, 3, NOW - 300, 1, 0]]));
        let foreign = row(3, "fixture-hats-foreign", 9, 7777, json!([]));
        for (ordinal, role) in [&selected, &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [&selected, &sibling, &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owner):54000, "fixture-hats-foreign":7777},
                "AccountFixedMaterials":{(owner):empty_material_view(),"fixture-hats-foreign":empty_material_view()}}).to_string()}).unwrap();
        let initial = store.account_snapshot(owner).unwrap();
        let initial_auth = RequestedRoster::from_physical(&initial, &selected).unwrap();
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        let mut current = selected.clone();
        let mut balance = 54_000_i64;
        let mut expected_hats = old_hats.as_array().unwrap().clone();
        let fixture = source_fixture();
        for (index, entry) in fixture["family"].as_array().unwrap().iter().enumerate() {
            let product = entry["product"].as_u64().unwrap() as u32;
            let item = entry["item"].as_i64().unwrap();
            let ability = (index % 5) as u8;
            let request = parse_request(&plain_body(product, ability)).unwrap();
            let before = store.account_snapshot(owner).unwrap();
            let authority = RequestedRoster::from_physical(&before, &current).unwrap();
            if index == 0 || index == 5 {
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    false,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                assert_eq!(denied.packets[1].body, wallet(0).body);
                let mut stale = authority.clone();
                stale.fixed_revision = Some(42);
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&stale),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[1].body, wallet(0).body);
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Dungeon",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[1].body, wallet(0).body);
                sql.query_drop("CREATE TRIGGER hat_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated permanent hat family fault'").unwrap();
                let denied = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                sql.query_drop("DROP TRIGGER hat_family_fault").unwrap();
                assert!(denied.prepared.is_none());
                assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                let unchanged = store.account_snapshot(owner).unwrap();
                assert_eq!(unchanged.revision, before.revision);
                assert_eq!(unchanged.globals, before.globals);
                assert_eq!(unchanged.characters, before.characters);
            }

            let result = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(result.publication_failure.is_none());
            let saved = result.prepared.unwrap();
            balance -= COST;
            let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
            expected_hats.push(json!([slot, item, 3, NOW, 1, ability]));
            expected_hats.sort_by_key(|row| row[0].as_u64().unwrap());
            let mut expected_ack = [0_u8; 24];
            expected_ack[0] = 1;
            expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
            expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
            let mut expected_avatar = [0_u8; 168];
            expected_avatar[0] = 1;
            expected_avatar[1] = 1;
            expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
            expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
            expected_avatar[14] = ability;
            assert_eq!(
                result
                    .packets
                    .iter()
                    .map(|p| (p.class, p.opcode, p.compressed))
                    .collect::<Vec<_>>(),
                [(1, 64, false), (0, 916, false), (0, 53, false)]
            );
            assert_eq!(result.packets[0].body, expected_ack);
            assert_eq!(result.packets[1].body, expected_avatar);
            assert_eq!(result.packets[2].body, wallet(balance).body);
            assert_eq!(
                saved.character.state().unwrap()["avatar_inventory"],
                json!(expected_hats)
            );
            assert_eq!(saved.character.state().unwrap()["cera"], balance);
            let after = store.account_snapshot(owner).unwrap();
            assert_eq!(after.revision, before.revision + 1);
            assert_eq!(after.characters, saved.snapshot.characters);
            assert_eq!(after.globals["AccountCera"][owner], balance);
            assert_eq!(
                after.globals["AccountFixedMaterials"],
                initial.globals["AccountFixedMaterials"]
            );
            assert!(
                after
                    .characters
                    .iter()
                    .all(|row| cera(Some(row)) == balance)
            );
            let sibling_after = after.characters.iter().find(|r| r.id == 2).unwrap();
            assert_eq!(
                sibling_after.state().unwrap()["avatar_inventory"],
                sibling.state().unwrap()["avatar_inventory"]
            );
            current = saved.character;
        }
        assert_eq!(balance, 0);
        let reloaded = store.account_snapshot(owner).unwrap();
        assert_eq!(
            reloaded.characters.iter().find(|r| r.id == 1),
            Some(&current)
        );
        assert_eq!(
            current.state().unwrap()["avatar_inventory"]
                .as_array()
                .unwrap()
                .len(),
            14
        );
        let request = parse_request(&plain_body(PRODUCT, 0)).unwrap();
        let stale = execute(
            &store,
            Some(&selected),
            Some(&initial_auth),
            true,
            "Town",
            request,
            NOW,
        )
        .unwrap();
        assert!(stale.prepared.is_none());
        assert_eq!(stale.packets[1].body, wallet(0).body);
        let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
        let insufficient = execute(
            &store,
            Some(&current),
            Some(&authority),
            true,
            "Town",
            request,
            NOW,
        )
        .unwrap();
        assert!(insufficient.prepared.is_none());
        assert_eq!(insufficient.packets[0].body[1], 11);
        let unchanged = store.account_snapshot(owner).unwrap();
        assert_eq!(unchanged.revision, reloaded.revision);
        assert_eq!(unchanged.globals, reloaded.globals);
        assert_eq!(unchanged.characters, reloaded.characters);
        let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
        assert_eq!(foreign_after.characters, foreign_before.characters);
        assert_eq!(
            foreign_after.globals["AccountCera"]["fixture-hats-foreign"],
            7777
        );
    }

    #[test]
    #[ignore = "fresh dedicated loopback MySQL remaining permanent hats family test schema"]
    fn actual_isolated_permanent_hats_remaining_family_paid_120() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();

        let owners = ["fixture-remaining-hats-a", "fixture-remaining-hats-b"];
        let old_hats = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 39033, 3, NOW - 200, 1, 1]
        ]);
        // Two ordinary source jobs, each with their independently preexisting
        // synthetic wallet and sixty paid copies. No capacity expansion or
        // fund reset after starting a group.
        let primary = [
            row(1, owners[0], 0, 270_000, old_hats.clone()),
            row(3, owners[1], 9, 270_000, old_hats.clone()),
        ];
        let siblings = [
            row(
                2,
                owners[0],
                9,
                270_000,
                json!([[0, 39032, 3, NOW - 300, 1, 0]]),
            ),
            row(4, owners[1], 0, 270_000, json!([])),
        ];
        let foreign = row(5, "fixture-remaining-hats-foreign", 0, 7777, json!([]));
        for (ordinal, role) in [&primary[0], &primary[1], &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [
            &primary[0],
            &siblings[0],
            &primary[1],
            &siblings[1],
            &foreign,
        ]
        .into_iter()
        .enumerate()
        {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owners[0]):270000,(owners[1]):270000,"fixture-remaining-hats-foreign":7777},
                "AccountFixedMaterials":{(owners[0]):empty_material_view(),(owners[1]):empty_material_view(),
                    "fixture-remaining-hats-foreign":empty_material_view()}}).to_string()}).unwrap();
        let fixture = full_source_fixture();
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        for (group, entries) in family[12..].chunks_exact(60).enumerate() {
            let owner = owners[group];
            let other = owners[1 - group];
            let initial = store.account_snapshot(owner).unwrap();
            let initial_authority =
                RequestedRoster::from_physical(&initial, &primary[group]).unwrap();
            let other_before = store.account_snapshot(other).unwrap();
            let other_balance = other_before.globals["AccountCera"][other].clone();
            let mut current = primary[group].clone();
            let mut balance = 270_000_i64;
            let mut expected_hats = old_hats.as_array().unwrap().clone();
            for (index, entry) in entries.iter().enumerate() {
                let product = entry["product"].as_u64().unwrap() as u32;
                let item = entry["item"].as_i64().unwrap();
                let ability = (index % 5) as u8;
                let request = parse_request(&plain_body(product, ability)).unwrap();
                let before = store.account_snapshot(owner).unwrap();
                let authority = RequestedRoster::from_physical(&before, &current).unwrap();
                if index == 0 || index == 30 {
                    for (allowed, phase) in [(false, "Town"), (true, "Dungeon")] {
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            allowed,
                            phase,
                            request,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                        assert_eq!(denied.packets[1].body, wallet(0).body);
                    }
                    let mut stale = authority.clone();
                    stale.fixed_revision = Some(42);
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&stale),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[1].body, wallet(0).body);
                    sql.query_drop("CREATE TRIGGER remaining_hat_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated remaining hat family fault'").unwrap();
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&authority),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    sql.query_drop("DROP TRIGGER remaining_hat_family_fault")
                        .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                    let unchanged = store.account_snapshot(owner).unwrap();
                    assert_eq!(unchanged.revision, before.revision);
                    assert_eq!(unchanged.globals, before.globals);
                    assert_eq!(unchanged.characters, before.characters);
                }
                let result = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(result.publication_failure.is_none());
                let saved = result.prepared.unwrap();
                balance -= COST;
                let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
                expected_hats.push(json!([slot, item, 3, NOW, 1, ability]));
                expected_hats.sort_by_key(|row| row[0].as_u64().unwrap());
                let mut expected_ack = [0_u8; 24];
                expected_ack[0] = 1;
                expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                let mut expected_avatar = [0_u8; 168];
                expected_avatar[0] = 1;
                expected_avatar[1] = 1;
                expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
                expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                expected_avatar[14] = ability;
                assert_eq!(
                    result
                        .packets
                        .iter()
                        .map(|p| (p.class, p.opcode, p.compressed))
                        .collect::<Vec<_>>(),
                    [(1, 64, false), (0, 916, false), (0, 53, false)]
                );
                assert_eq!(result.packets[0].body, expected_ack);
                assert_eq!(result.packets[1].body, expected_avatar);
                assert_eq!(result.packets[2].body, wallet(balance).body);
                assert_eq!(
                    saved.character.state().unwrap()["avatar_inventory"],
                    json!(expected_hats)
                );
                assert_eq!(saved.character.state().unwrap()["cera"], balance);
                let after = store.account_snapshot(owner).unwrap();
                assert_eq!(after.revision, before.revision + 1);
                assert_eq!(after.characters, saved.snapshot.characters);
                assert_eq!(after.globals["AccountCera"][owner], balance);
                assert_eq!(after.globals["AccountCera"][other], other_balance);
                assert_eq!(
                    after.globals["AccountCera"]["fixture-remaining-hats-foreign"],
                    7777
                );
                assert_eq!(
                    after.globals["AccountFixedMaterials"],
                    initial.globals["AccountFixedMaterials"]
                );
                assert!(
                    after
                        .characters
                        .iter()
                        .all(|row| cera(Some(row)) == balance)
                );
                let sibling = after
                    .characters
                    .iter()
                    .find(|r| r.id == siblings[group].id)
                    .unwrap();
                assert_eq!(
                    sibling.state().unwrap()["avatar_inventory"],
                    siblings[group].state().unwrap()["avatar_inventory"]
                );
                current = saved.character;
            }
            assert_eq!(balance, 0);
            let reloaded = store.account_snapshot(owner).unwrap();
            assert_eq!(
                reloaded.characters.iter().find(|r| r.id == current.id),
                Some(&current)
            );
            assert_eq!(
                current.state().unwrap()["avatar_inventory"]
                    .as_array()
                    .unwrap()
                    .len(),
                62
            );
            let request = parse_request(&plain_body(PRODUCT, 0)).unwrap();
            let stale = execute(
                &store,
                Some(&primary[group]),
                Some(&initial_authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(stale.prepared.is_none());
            assert_eq!(stale.packets[1].body, wallet(0).body);
            let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
            let insufficient = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(insufficient.prepared.is_none());
            assert_eq!(insufficient.packets[0].body[1], 11);
            let unchanged = store.account_snapshot(owner).unwrap();
            assert_eq!(unchanged.revision, reloaded.revision);
            assert_eq!(unchanged.globals, reloaded.globals);
            assert_eq!(unchanged.characters, reloaded.characters);
            let other_after = store.account_snapshot(other).unwrap();
            assert_eq!(other_after.characters, other_before.characters);
            assert_eq!(other_after.globals["AccountCera"][other], other_balance);
            let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
            assert_eq!(foreign_after.characters, foreign_before.characters);
            assert_eq!(
                foreign_after.globals["AccountCera"]["fixture-remaining-hats-foreign"],
                7777
            );
        }
    }
    #[test]
    #[ignore = "fresh dedicated loopback MySQL permanent hairstyle family test schema"]
    fn actual_isolated_permanent_hairstyles_family_paid_132() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();

        let owners = ["fixture-permanent-hair-a", "fixture-permanent-hair-b"];
        let old_styles = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 39484, 3, NOW - 200, 1, 1]
        ]);
        // Two ordinary source jobs, each with their independently preexisting
        // synthetic wallet and sixty-six paid copies. No capacity expansion or
        // fund reset after starting a group.
        let primary = [
            row(1, owners[0], 0, 409_200, old_styles.clone()),
            row(3, owners[1], 9, 409_200, old_styles.clone()),
        ];
        let siblings = [
            row(
                2,
                owners[0],
                9,
                409_200,
                json!([[0, 39032, 3, NOW - 300, 1, 0]]),
            ),
            row(4, owners[1], 0, 409_200, json!([])),
        ];
        let foreign = row(5, "fixture-permanent-hair-foreign", 0, 7777, json!([]));
        for (ordinal, role) in [&primary[0], &primary[1], &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [
            &primary[0],
            &siblings[0],
            &primary[1],
            &siblings[1],
            &foreign,
        ]
        .into_iter()
        .enumerate()
        {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owners[0]):409200,(owners[1]):409200,"fixture-permanent-hair-foreign":7777},
                "AccountFixedMaterials":{(owners[0]):empty_material_view(),(owners[1]):empty_material_view(),
                    "fixture-permanent-hair-foreign":empty_material_view()}}).to_string()}).unwrap();
        let fixture = hair_source_fixture();
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        for (group, entries) in family.chunks_exact(66).enumerate() {
            let owner = owners[group];
            let other = owners[1 - group];
            let initial = store.account_snapshot(owner).unwrap();
            let initial_authority =
                RequestedRoster::from_physical(&initial, &primary[group]).unwrap();
            let other_before = store.account_snapshot(other).unwrap();
            let other_balance = other_before.globals["AccountCera"][other].clone();
            let mut current = primary[group].clone();
            let mut balance = 409_200_i64;
            let mut expected_styles = old_styles.as_array().unwrap().clone();
            for (index, entry) in entries.iter().enumerate() {
                let product = entry["product"].as_u64().unwrap() as u32;
                let item = entry["item"].as_i64().unwrap();
                let ability = (index % 5) as u8;
                let request = parse_request(&plain_body(product, ability)).unwrap();
                let before = store.account_snapshot(owner).unwrap();
                let authority = RequestedRoster::from_physical(&before, &current).unwrap();
                if index == 0 || index == 30 {
                    for (allowed, phase) in [(false, "Town"), (true, "Dungeon")] {
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            allowed,
                            phase,
                            request,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                        assert_eq!(denied.packets[1].body, wallet(0).body);
                    }
                    let mut stale = authority.clone();
                    stale.fixed_revision = Some(42);
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&stale),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[1].body, wallet(0).body);
                    sql.query_drop("CREATE TRIGGER permanent_hair_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated permanent hair family fault'").unwrap();
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&authority),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    sql.query_drop("DROP TRIGGER permanent_hair_family_fault")
                        .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                    let unchanged = store.account_snapshot(owner).unwrap();
                    assert_eq!(unchanged.revision, before.revision);
                    assert_eq!(unchanged.globals, before.globals);
                    assert_eq!(unchanged.characters, before.characters);
                }
                let result = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(result.publication_failure.is_none());
                let saved = result.prepared.unwrap();
                balance -= HAIR_COST;
                let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
                expected_styles.push(json!([slot, item, 3, NOW, 1, ability]));
                expected_styles.sort_by_key(|row| row[0].as_u64().unwrap());
                let mut expected_ack = [0_u8; 24];
                expected_ack[0] = 1;
                expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                let mut expected_avatar = [0_u8; 168];
                expected_avatar[0] = 1;
                expected_avatar[1] = 1;
                expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
                expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                expected_avatar[14] = ability;
                assert_eq!(
                    result
                        .packets
                        .iter()
                        .map(|p| (p.class, p.opcode, p.compressed))
                        .collect::<Vec<_>>(),
                    [(1, 64, false), (0, 916, false), (0, 53, false)]
                );
                assert_eq!(result.packets[0].body, expected_ack);
                assert_eq!(result.packets[1].body, expected_avatar);
                assert_eq!(result.packets[2].body, wallet(balance).body);
                assert_eq!(
                    saved.character.state().unwrap()["avatar_inventory"],
                    json!(expected_styles)
                );
                assert_eq!(saved.character.state().unwrap()["cera"], balance);
                let after = store.account_snapshot(owner).unwrap();
                assert_eq!(after.revision, before.revision + 1);
                assert_eq!(after.characters, saved.snapshot.characters);
                assert_eq!(after.globals["AccountCera"][owner], balance);
                assert_eq!(after.globals["AccountCera"][other], other_balance);
                assert_eq!(
                    after.globals["AccountCera"]["fixture-permanent-hair-foreign"],
                    7777
                );
                assert_eq!(
                    after.globals["AccountFixedMaterials"],
                    initial.globals["AccountFixedMaterials"]
                );
                assert!(
                    after
                        .characters
                        .iter()
                        .all(|row| cera(Some(row)) == balance)
                );
                let sibling = after
                    .characters
                    .iter()
                    .find(|r| r.id == siblings[group].id)
                    .unwrap();
                assert_eq!(
                    sibling.state().unwrap()["avatar_inventory"],
                    siblings[group].state().unwrap()["avatar_inventory"]
                );
                current = saved.character;
            }
            assert_eq!(balance, 0);
            let reloaded = store.account_snapshot(owner).unwrap();
            assert_eq!(
                reloaded.characters.iter().find(|r| r.id == current.id),
                Some(&current)
            );
            assert_eq!(
                current.state().unwrap()["avatar_inventory"]
                    .as_array()
                    .unwrap()
                    .len(),
                68
            );
            let request = parse_request(&plain_body(125002, 0)).unwrap();
            let stale = execute(
                &store,
                Some(&primary[group]),
                Some(&initial_authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(stale.prepared.is_none());
            assert_eq!(stale.packets[1].body, wallet(0).body);
            let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
            let insufficient = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(insufficient.prepared.is_none());
            assert_eq!(insufficient.packets[0].body[1], 11);
            let unchanged = store.account_snapshot(owner).unwrap();
            assert_eq!(unchanged.revision, reloaded.revision);
            assert_eq!(unchanged.globals, reloaded.globals);
            assert_eq!(unchanged.characters, reloaded.characters);
            let other_after = store.account_snapshot(other).unwrap();
            assert_eq!(other_after.characters, other_before.characters);
            assert_eq!(other_after.globals["AccountCera"][other], other_balance);
            let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
            assert_eq!(foreign_after.characters, foreign_before.characters);
            assert_eq!(
                foreign_after.globals["AccountCera"]["fixture-permanent-hair-foreign"],
                7777
            );
        }
    }
    #[test]
    #[ignore = "fresh dedicated loopback MySQL permanent pants family test schema"]
    fn actual_isolated_permanent_pants_family_paid_132() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();

        let owners = ["fixture-permanent-pants-a", "fixture-permanent-pants-b"];
        let old_styles = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 41089, 3, NOW - 200, 1, 1]
        ]);
        // Two ordinary source jobs, each with their independently preexisting
        // synthetic wallet and sixty-six paid copies. No capacity expansion or
        // fund reset after starting a group.
        let primary = [
            row(1, owners[0], 0, 429_000, old_styles.clone()),
            row(3, owners[1], 9, 429_000, old_styles.clone()),
        ];
        let siblings = [
            row(
                2,
                owners[0],
                9,
                429_000,
                json!([[0, 39032, 3, NOW - 300, 1, 0]]),
            ),
            row(4, owners[1], 0, 429_000, json!([])),
        ];
        let foreign = row(5, "fixture-permanent-pants-foreign", 0, 7777, json!([]));
        for (ordinal, role) in [&primary[0], &primary[1], &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [
            &primary[0],
            &siblings[0],
            &primary[1],
            &siblings[1],
            &foreign,
        ]
        .into_iter()
        .enumerate()
        {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owners[0]):429000,(owners[1]):429000,"fixture-permanent-pants-foreign":7777},
                "AccountFixedMaterials":{(owners[0]):empty_material_view(),(owners[1]):empty_material_view(),
                    "fixture-permanent-pants-foreign":empty_material_view()}}).to_string()}).unwrap();
        let fixture = pants_source_fixture();
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        for (group, entries) in family.chunks_exact(66).enumerate() {
            let owner = owners[group];
            let other = owners[1 - group];
            let initial = store.account_snapshot(owner).unwrap();
            let initial_authority =
                RequestedRoster::from_physical(&initial, &primary[group]).unwrap();
            let other_before = store.account_snapshot(other).unwrap();
            let other_balance = other_before.globals["AccountCera"][other].clone();
            let mut current = primary[group].clone();
            let mut balance = 429_000_i64;
            let mut expected_styles = old_styles.as_array().unwrap().clone();
            for (index, entry) in entries.iter().enumerate() {
                let product = entry["product"].as_u64().unwrap() as u32;
                let item = entry["item"].as_i64().unwrap();
                let ability = (index % 3) as u8;
                let request = parse_request(&plain_body(product, ability)).unwrap();
                let before = store.account_snapshot(owner).unwrap();
                let authority = RequestedRoster::from_physical(&before, &current).unwrap();
                if index == 0 || index == 30 {
                    for bad in [3, 4] {
                        let invalid = parse_request(&plain_body(product, bad)).unwrap();
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            true,
                            "Town",
                            invalid,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[1], 20);
                        assert_eq!(denied.packets[1].body, wallet(balance).body);
                    }
                    for (allowed, phase) in [(false, "Town"), (true, "Dungeon")] {
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            allowed,
                            phase,
                            request,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                        assert_eq!(denied.packets[1].body, wallet(0).body);
                    }
                    let mut stale = authority.clone();
                    stale.fixed_revision = Some(42);
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&stale),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[1].body, wallet(0).body);
                    sql.query_drop("CREATE TRIGGER permanent_pants_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated permanent pants family fault'").unwrap();
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&authority),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    sql.query_drop("DROP TRIGGER permanent_pants_family_fault")
                        .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                    let unchanged = store.account_snapshot(owner).unwrap();
                    assert_eq!(unchanged.revision, before.revision);
                    assert_eq!(unchanged.globals, before.globals);
                    assert_eq!(unchanged.characters, before.characters);
                }
                let result = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(result.publication_failure.is_none());
                let saved = result.prepared.unwrap();
                balance -= PANTS_COST;
                let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
                expected_styles.push(json!([slot, item, 3, NOW, 1, ability]));
                expected_styles.sort_by_key(|row| row[0].as_u64().unwrap());
                let mut expected_ack = [0_u8; 24];
                expected_ack[0] = 1;
                expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                let mut expected_avatar = [0_u8; 168];
                expected_avatar[0] = 1;
                expected_avatar[1] = 1;
                expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
                expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                expected_avatar[14] = ability;
                assert_eq!(
                    result
                        .packets
                        .iter()
                        .map(|p| (p.class, p.opcode, p.compressed))
                        .collect::<Vec<_>>(),
                    [(1, 64, false), (0, 916, false), (0, 53, false)]
                );
                assert_eq!(result.packets[0].body, expected_ack);
                assert_eq!(result.packets[1].body, expected_avatar);
                assert_eq!(result.packets[2].body, wallet(balance).body);
                assert_eq!(
                    saved.character.state().unwrap()["avatar_inventory"],
                    json!(expected_styles)
                );
                assert_eq!(saved.character.state().unwrap()["cera"], balance);
                let after = store.account_snapshot(owner).unwrap();
                assert_eq!(after.revision, before.revision + 1);
                assert_eq!(after.characters, saved.snapshot.characters);
                assert_eq!(after.globals["AccountCera"][owner], balance);
                assert_eq!(after.globals["AccountCera"][other], other_balance);
                assert_eq!(
                    after.globals["AccountCera"]["fixture-permanent-pants-foreign"],
                    7777
                );
                assert_eq!(
                    after.globals["AccountFixedMaterials"],
                    initial.globals["AccountFixedMaterials"]
                );
                assert!(
                    after
                        .characters
                        .iter()
                        .all(|row| cera(Some(row)) == balance)
                );
                let sibling = after
                    .characters
                    .iter()
                    .find(|r| r.id == siblings[group].id)
                    .unwrap();
                assert_eq!(
                    sibling.state().unwrap()["avatar_inventory"],
                    siblings[group].state().unwrap()["avatar_inventory"]
                );
                current = saved.character;
            }
            assert_eq!(balance, 0);
            let reloaded = store.account_snapshot(owner).unwrap();
            assert_eq!(
                reloaded.characters.iter().find(|r| r.id == current.id),
                Some(&current)
            );
            assert_eq!(
                current.state().unwrap()["avatar_inventory"]
                    .as_array()
                    .unwrap()
                    .len(),
                68
            );
            let request = parse_request(&plain_body(145002, 0)).unwrap();
            let stale = execute(
                &store,
                Some(&primary[group]),
                Some(&initial_authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(stale.prepared.is_none());
            assert_eq!(stale.packets[1].body, wallet(0).body);
            let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
            let insufficient = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(insufficient.prepared.is_none());
            assert_eq!(insufficient.packets[0].body[1], 11);
            let unchanged = store.account_snapshot(owner).unwrap();
            assert_eq!(unchanged.revision, reloaded.revision);
            assert_eq!(unchanged.globals, reloaded.globals);
            assert_eq!(unchanged.characters, reloaded.characters);
            let other_after = store.account_snapshot(other).unwrap();
            assert_eq!(other_after.characters, other_before.characters);
            assert_eq!(other_after.globals["AccountCera"][other], other_balance);
            let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
            assert_eq!(foreign_after.characters, foreign_before.characters);
            assert_eq!(
                foreign_after.globals["AccountCera"]["fixture-permanent-pants-foreign"],
                7777
            );
        }
    }
    #[test]
    #[ignore = "fresh dedicated loopback MySQL permanent shoes family test schema"]
    fn actual_isolated_permanent_shoes_family_paid_132() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();

        let owners = ["fixture-permanent-shoes-a", "fixture-permanent-shoes-b"];
        let old_styles = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 41868, 3, NOW - 200, 1, 1]
        ]);
        // Two ordinary source jobs, each with their independently preexisting
        // synthetic wallet and sixty-six paid copies. No capacity expansion or
        // fund reset after starting a group.
        let primary = [
            row(1, owners[0], 0, 297_000, old_styles.clone()),
            row(3, owners[1], 9, 297_000, old_styles.clone()),
        ];
        let siblings = [
            row(
                2,
                owners[0],
                9,
                297_000,
                json!([[0, 39032, 3, NOW - 300, 1, 0]]),
            ),
            row(4, owners[1], 0, 297_000, json!([])),
        ];
        let foreign = row(5, "fixture-permanent-shoes-foreign", 0, 7777, json!([]));
        for (ordinal, role) in [&primary[0], &primary[1], &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [
            &primary[0],
            &siblings[0],
            &primary[1],
            &siblings[1],
            &foreign,
        ]
        .into_iter()
        .enumerate()
        {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owners[0]):297000,(owners[1]):297000,"fixture-permanent-shoes-foreign":7777},
                "AccountFixedMaterials":{(owners[0]):empty_material_view(),(owners[1]):empty_material_view(),
                    "fixture-permanent-shoes-foreign":empty_material_view()}}).to_string()}).unwrap();
        let fixture = shoes_source_fixture();
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        for (group, entries) in family.chunks_exact(66).enumerate() {
            let owner = owners[group];
            let other = owners[1 - group];
            let initial = store.account_snapshot(owner).unwrap();
            let initial_authority =
                RequestedRoster::from_physical(&initial, &primary[group]).unwrap();
            let other_before = store.account_snapshot(other).unwrap();
            let other_balance = other_before.globals["AccountCera"][other].clone();
            let mut current = primary[group].clone();
            let mut balance = 297_000_i64;
            let mut expected_styles = old_styles.as_array().unwrap().clone();
            for (index, entry) in entries.iter().enumerate() {
                let product = entry["product"].as_u64().unwrap() as u32;
                let item = entry["item"].as_i64().unwrap();
                let ability = (index % 4) as u8;
                let request = parse_request(&plain_body(product, ability)).unwrap();
                let before = store.account_snapshot(owner).unwrap();
                let authority = RequestedRoster::from_physical(&before, &current).unwrap();
                if index == 0 || index == 30 {
                    for bad in [4, 255] {
                        let invalid = parse_request(&plain_body(product, bad)).unwrap();
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            true,
                            "Town",
                            invalid,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[1], 20);
                        assert_eq!(denied.packets[1].body, wallet(balance).body);
                    }
                    for (allowed, phase) in [(false, "Town"), (true, "Dungeon")] {
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            allowed,
                            phase,
                            request,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                        assert_eq!(denied.packets[1].body, wallet(0).body);
                    }
                    let mut stale = authority.clone();
                    stale.fixed_revision = Some(42);
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&stale),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[1].body, wallet(0).body);
                    sql.query_drop("CREATE TRIGGER permanent_shoes_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated permanent shoes family fault'").unwrap();
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&authority),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    sql.query_drop("DROP TRIGGER permanent_shoes_family_fault")
                        .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                    let unchanged = store.account_snapshot(owner).unwrap();
                    assert_eq!(unchanged.revision, before.revision);
                    assert_eq!(unchanged.globals, before.globals);
                    assert_eq!(unchanged.characters, before.characters);
                }
                let result = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(result.publication_failure.is_none());
                let saved = result.prepared.unwrap();
                balance -= SHOES_COST;
                let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
                expected_styles.push(json!([slot, item, 3, NOW, 1, ability]));
                expected_styles.sort_by_key(|row| row[0].as_u64().unwrap());
                let mut expected_ack = [0_u8; 24];
                expected_ack[0] = 1;
                expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                let mut expected_avatar = [0_u8; 168];
                expected_avatar[0] = 1;
                expected_avatar[1] = 1;
                expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
                expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                expected_avatar[14] = ability;
                assert_eq!(
                    result
                        .packets
                        .iter()
                        .map(|p| (p.class, p.opcode, p.compressed))
                        .collect::<Vec<_>>(),
                    [(1, 64, false), (0, 916, false), (0, 53, false)]
                );
                assert_eq!(result.packets[0].body, expected_ack);
                assert_eq!(result.packets[1].body, expected_avatar);
                assert_eq!(result.packets[2].body, wallet(balance).body);
                assert_eq!(
                    saved.character.state().unwrap()["avatar_inventory"],
                    json!(expected_styles)
                );
                assert_eq!(saved.character.state().unwrap()["cera"], balance);
                let after = store.account_snapshot(owner).unwrap();
                assert_eq!(after.revision, before.revision + 1);
                assert_eq!(after.characters, saved.snapshot.characters);
                assert_eq!(after.globals["AccountCera"][owner], balance);
                assert_eq!(after.globals["AccountCera"][other], other_balance);
                assert_eq!(
                    after.globals["AccountCera"]["fixture-permanent-shoes-foreign"],
                    7777
                );
                assert_eq!(
                    after.globals["AccountFixedMaterials"],
                    initial.globals["AccountFixedMaterials"]
                );
                assert!(
                    after
                        .characters
                        .iter()
                        .all(|row| cera(Some(row)) == balance)
                );
                let sibling = after
                    .characters
                    .iter()
                    .find(|r| r.id == siblings[group].id)
                    .unwrap();
                assert_eq!(
                    sibling.state().unwrap()["avatar_inventory"],
                    siblings[group].state().unwrap()["avatar_inventory"]
                );
                current = saved.character;
            }
            assert_eq!(balance, 0);
            let reloaded = store.account_snapshot(owner).unwrap();
            assert_eq!(
                reloaded.characters.iter().find(|r| r.id == current.id),
                Some(&current)
            );
            assert_eq!(
                current.state().unwrap()["avatar_inventory"]
                    .as_array()
                    .unwrap()
                    .len(),
                68
            );
            let request = parse_request(&plain_body(155002, 0)).unwrap();
            let stale = execute(
                &store,
                Some(&primary[group]),
                Some(&initial_authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(stale.prepared.is_none());
            assert_eq!(stale.packets[1].body, wallet(0).body);
            let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
            let insufficient = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(insufficient.prepared.is_none());
            assert_eq!(insufficient.packets[0].body[1], 11);
            let unchanged = store.account_snapshot(owner).unwrap();
            assert_eq!(unchanged.revision, reloaded.revision);
            assert_eq!(unchanged.globals, reloaded.globals);
            assert_eq!(unchanged.characters, reloaded.characters);
            let other_after = store.account_snapshot(other).unwrap();
            assert_eq!(other_after.characters, other_before.characters);
            assert_eq!(other_after.globals["AccountCera"][other], other_balance);
            let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
            assert_eq!(foreign_after.characters, foreign_before.characters);
            assert_eq!(
                foreign_after.globals["AccountCera"]["fixture-permanent-shoes-foreign"],
                7777
            );
        }
    }
    #[test]
    #[ignore = "fresh dedicated loopback MySQL permanent waist family test schema"]
    fn actual_isolated_permanent_waist_family_paid_132() {
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_AVATAR_PURCHASE_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_avatar_purchase_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = std::env::var("RUST_AVATAR_PURCHASE_SQL_USER").unwrap();
        assert!(
            user.strip_prefix("cn100_audit_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();

        let owners = ["fixture-permanent-waist-a", "fixture-permanent-waist-b"];
        let old_styles = json!([
            [0, 39032, 3, NOW - 100, 1, 0],
            [2, 41440, 3, NOW - 200, 1, 1]
        ]);
        // Two ordinary source jobs, each with their independently preexisting
        // synthetic wallet and sixty-six paid copies. No capacity expansion or
        // fund reset after starting a group.
        let primary = [
            row(1, owners[0], 0, 297_000, old_styles.clone()),
            row(3, owners[1], 9, 297_000, old_styles.clone()),
        ];
        let siblings = [
            row(
                2,
                owners[0],
                9,
                297_000,
                json!([[0, 39032, 3, NOW - 300, 1, 0]]),
            ),
            row(4, owners[1], 0, 297_000, json!([])),
        ];
        let foreign = row(5, "fixture-permanent-waist-foreign", 0, 7777, json!([]));
        for (ordinal, role) in [&primary[0], &primary[1], &foreign].into_iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,:ordinal,:json)",
                params!{"owner"=>&role.account_id,"ordinal"=>ordinal,"json"=>serde_json::to_string(&account(&role.account_id)).unwrap()}).unwrap();
        }
        for (ordinal, role) in [
            &primary[0],
            &siblings[0],
            &primary[1],
            &siblings[1],
            &foreign,
        ]
        .into_iter()
        .enumerate()
        {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
                params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal,"json"=>serde_json::to_string(role).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET globals_json=:globals WHERE singleton=1",
            params!{"globals"=>json!({"AccountCera":{(owners[0]):297000,(owners[1]):297000,"fixture-permanent-waist-foreign":7777},
                "AccountFixedMaterials":{(owners[0]):empty_material_view(),(owners[1]):empty_material_view(),
                    "fixture-permanent-waist-foreign":empty_material_view()}}).to_string()}).unwrap();
        let fixture = waist_source_fixture();
        let family = fixture["family"].as_array().unwrap();
        assert_eq!(family.len(), 132);
        let foreign_before = store.account_snapshot(&foreign.account_id).unwrap();
        for (group, entries) in family.chunks_exact(66).enumerate() {
            let owner = owners[group];
            let other = owners[1 - group];
            let initial = store.account_snapshot(owner).unwrap();
            let initial_authority =
                RequestedRoster::from_physical(&initial, &primary[group]).unwrap();
            let other_before = store.account_snapshot(other).unwrap();
            let other_balance = other_before.globals["AccountCera"][other].clone();
            let mut current = primary[group].clone();
            let mut balance = 297_000_i64;
            let mut expected_styles = old_styles.as_array().unwrap().clone();
            for (index, entry) in entries.iter().enumerate() {
                let product = entry["product"].as_u64().unwrap() as u32;
                let item = entry["item"].as_i64().unwrap();
                let ability = (index % 6) as u8;
                let request = parse_request(&plain_body(product, ability)).unwrap();
                let before = store.account_snapshot(owner).unwrap();
                let authority = RequestedRoster::from_physical(&before, &current).unwrap();
                if index == 0 || index == 30 {
                    for bad in [6, 255] {
                        let invalid = parse_request(&plain_body(product, bad)).unwrap();
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            true,
                            "Town",
                            invalid,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[1], 20);
                        assert_eq!(denied.packets[1].body, wallet(balance).body);
                    }
                    for (allowed, phase) in [(false, "Town"), (true, "Dungeon")] {
                        let denied = execute(
                            &store,
                            Some(&current),
                            Some(&authority),
                            allowed,
                            phase,
                            request,
                            NOW,
                        )
                        .unwrap();
                        assert!(denied.prepared.is_none());
                        assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                        assert_eq!(denied.packets[1].body, wallet(0).body);
                    }
                    let mut stale = authority.clone();
                    stale.fixed_revision = Some(42);
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&stale),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[1].body, wallet(0).body);
                    sql.query_drop("CREATE TRIGGER permanent_waist_family_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated permanent waist family fault'").unwrap();
                    let denied = execute(
                        &store,
                        Some(&current),
                        Some(&authority),
                        true,
                        "Town",
                        request,
                        NOW,
                    )
                    .unwrap();
                    sql.query_drop("DROP TRIGGER permanent_waist_family_fault")
                        .unwrap();
                    assert!(denied.prepared.is_none());
                    assert_eq!(denied.packets[0].body[8..12], product.to_le_bytes());
                    let unchanged = store.account_snapshot(owner).unwrap();
                    assert_eq!(unchanged.revision, before.revision);
                    assert_eq!(unchanged.globals, before.globals);
                    assert_eq!(unchanged.characters, before.characters);
                }
                let result = execute(
                    &store,
                    Some(&current),
                    Some(&authority),
                    true,
                    "Town",
                    request,
                    NOW,
                )
                .unwrap();
                assert!(result.publication_failure.is_none());
                let saved = result.prepared.unwrap();
                balance -= WAIST_COST;
                let slot = if index == 0 { 1_u16 } else { index as u16 + 2 };
                expected_styles.push(json!([slot, item, 3, NOW, 1, ability]));
                expected_styles.sort_by_key(|row| row[0].as_u64().unwrap());
                let mut expected_ack = [0_u8; 24];
                expected_ack[0] = 1;
                expected_ack[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                expected_ack[6..10].copy_from_slice(&product.to_le_bytes());
                let mut expected_avatar = [0_u8; 168];
                expected_avatar[0] = 1;
                expected_avatar[1] = 1;
                expected_avatar[3..5].copy_from_slice(&slot.to_le_bytes());
                expected_avatar[5..9].copy_from_slice(&(item as u32).to_le_bytes());
                expected_avatar[14] = ability;
                assert_eq!(
                    result
                        .packets
                        .iter()
                        .map(|p| (p.class, p.opcode, p.compressed))
                        .collect::<Vec<_>>(),
                    [(1, 64, false), (0, 916, false), (0, 53, false)]
                );
                assert_eq!(result.packets[0].body, expected_ack);
                assert_eq!(result.packets[1].body, expected_avatar);
                assert_eq!(result.packets[2].body, wallet(balance).body);
                assert_eq!(
                    saved.character.state().unwrap()["avatar_inventory"],
                    json!(expected_styles)
                );
                assert_eq!(saved.character.state().unwrap()["cera"], balance);
                let after = store.account_snapshot(owner).unwrap();
                assert_eq!(after.revision, before.revision + 1);
                assert_eq!(after.characters, saved.snapshot.characters);
                assert_eq!(after.globals["AccountCera"][owner], balance);
                assert_eq!(after.globals["AccountCera"][other], other_balance);
                assert_eq!(
                    after.globals["AccountCera"]["fixture-permanent-waist-foreign"],
                    7777
                );
                assert_eq!(
                    after.globals["AccountFixedMaterials"],
                    initial.globals["AccountFixedMaterials"]
                );
                assert!(
                    after
                        .characters
                        .iter()
                        .all(|row| cera(Some(row)) == balance)
                );
                let sibling = after
                    .characters
                    .iter()
                    .find(|r| r.id == siblings[group].id)
                    .unwrap();
                assert_eq!(
                    sibling.state().unwrap()["avatar_inventory"],
                    siblings[group].state().unwrap()["avatar_inventory"]
                );
                current = saved.character;
            }
            assert_eq!(balance, 0);
            let reloaded = store.account_snapshot(owner).unwrap();
            assert_eq!(
                reloaded.characters.iter().find(|r| r.id == current.id),
                Some(&current)
            );
            assert_eq!(
                current.state().unwrap()["avatar_inventory"]
                    .as_array()
                    .unwrap()
                    .len(),
                68
            );
            let request = parse_request(&plain_body(150002, 0)).unwrap();
            let stale = execute(
                &store,
                Some(&primary[group]),
                Some(&initial_authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(stale.prepared.is_none());
            assert_eq!(stale.packets[1].body, wallet(0).body);
            let authority = RequestedRoster::from_physical(&reloaded, &current).unwrap();
            let insufficient = execute(
                &store,
                Some(&current),
                Some(&authority),
                true,
                "Town",
                request,
                NOW,
            )
            .unwrap();
            assert!(insufficient.prepared.is_none());
            assert_eq!(insufficient.packets[0].body[1], 11);
            let unchanged = store.account_snapshot(owner).unwrap();
            assert_eq!(unchanged.revision, reloaded.revision);
            assert_eq!(unchanged.globals, reloaded.globals);
            assert_eq!(unchanged.characters, reloaded.characters);
            let other_after = store.account_snapshot(other).unwrap();
            assert_eq!(other_after.characters, other_before.characters);
            assert_eq!(other_after.globals["AccountCera"][other], other_balance);
            let foreign_after = store.account_snapshot(&foreign.account_id).unwrap();
            assert_eq!(foreign_after.characters, foreign_before.characters);
            assert_eq!(
                foreign_after.globals["AccountCera"]["fixture-permanent-waist-foreign"],
                7777
            );
        }
    }
}
