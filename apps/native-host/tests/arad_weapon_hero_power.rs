// Reuse the existing isolated source fixture's identity, host and comparison helpers.
include!("arad_box_shop_tcp.rs");

#[test]
#[ignore = "actual ordinary controlled preheld weapon and warm existing owner hero; Actions only"]
fn source_arad_weapon_hero_power() {
    run_source_arad_fixture(true, true);
}
