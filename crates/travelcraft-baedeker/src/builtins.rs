//! The cartridges that ship with TravelCraft, countries before their cities.

use crate::cartridge::{italy_country_cartridge, venice_city_cartridge, Cartridge};
use crate::packs_china::{china_country_cartridge, shenzhen_city_cartridge};
use crate::packs_cities::{tokyo_city_cartridge, vienna_city_cartridge};
use crate::packs_europe::{
    austria_country_cartridge, france_country_cartridge, london_city_cartridge,
    paris_city_cartridge, salzburg_city_cartridge, uk_country_cartridge,
};
use crate::packs_germany::{berlin_city_cartridge, germany_country_cartridge};
use crate::packs_japan::{japan_country_cartridge, kyoto_city_cartridge};

/// Every built-in cartridge. A parent always comes before its children.
pub fn builtin_cartridges() -> Vec<Cartridge> {
    vec![
        austria_country_cartridge(),
        vienna_city_cartridge(),
        salzburg_city_cartridge(),
        japan_country_cartridge(),
        tokyo_city_cartridge(),
        kyoto_city_cartridge(),
        italy_country_cartridge(),
        venice_city_cartridge(),
        uk_country_cartridge(),
        london_city_cartridge(),
        france_country_cartridge(),
        paris_city_cartridge(),
        germany_country_cartridge(),
        berlin_city_cartridge(),
        china_country_cartridge(),
        shenzhen_city_cartridge(),
    ]
}
