//! What the engine accepts. The Studio offers the same ranges.

use std::ops::RangeInclusive;

pub type Range = RangeInclusive<i32>;

pub const NAME: usize = 40;
pub const DESCRIPTION: usize = 500;
/// What a passer-by says in one breath.
pub const SAYING: usize = 160;
pub const LICENCE: usize = 60;
pub const VERSION: Range = 0..=1_000_000;
/// Entries in any one list.
pub const LIST: usize = 200;

pub const MONEY: Range = 0..=1_000_000;
pub const COST: Range = 0..=100_000;
pub const PERCENT: Range = 0..=100;
pub const NEED: Range = 1..=100;
pub const MONTH_DAYS: Range = 1..=60;
pub const DAYS: Range = 1..=1_000;
pub const REST_DAYS: Range = 0..=1_000;
pub const SETTLERS: Range = 1..=50;
pub const SIZE: Range = 1..=6;
pub const CREW: Range = 0..=500;
pub const JOBS: Range = 0..=100;
pub const ROAD_REACH: Range = 1..=4;
pub const CLIMB: Range = 0..=crate::Map::HIGHEST;
pub const HEIGHT: Range = 0..=60;
/// Of one building.
pub const APPEAL: Range = -100..=100;
pub const APPEAL_REACH: Range = 1..=12;
/// Of all the buildings around a home.
pub const APPEAL_NEED: Range = 1..=1_000;
pub const LEVELS: usize = 12;
pub const ROOM: Range = 1..=200;
/// For 10 people at work.
pub const WAGES: Range = 0..=1_000;
pub const TAX: Range = 0..=10_000;
/// Goods in a batch, a load or a store.
pub const AMOUNT: Range = 1..=10_000;
pub const BATCHES: Range = 1..=20;
pub const ROUND_TILES: Range = 1..=200;
pub const COUNT: Range = 1..=1_000_000;
pub const MONTHS: Range = 1..=1_200;
/// What an event gives, or takes below 0.
pub const MONEY_CHANGE: Range = -1_000_000..=1_000_000;
pub const GOODS_CHANGE: Range = -10_000..=10_000;
/// Of the usual speed or price.
pub const CHANGE: Range = 0..=1_000;
/// How large a picture is drawn, in percent of its usual size.
pub const PICTURE_SIZE: Range = 10..=400;
/// Images for each side of a picture that walks.
pub const STEPS: Range = 2..=16;
/// Percent of a tile.
pub const STRIDE: Range = 10..=400;
/// Letters on one page of a scene, so that it fits a phone.
pub const PAGE: usize = 320;
pub const PAGES: usize = 20;
/// Of what a god or a city thinks of the town, which goes from 0 to 100.
pub const FAVOUR_CHANGE: Range = -100..=100;
/// How much a hazard builds up in a month.
pub const RISK: Range = 1..=1_000;
/// Buildings struck at once.
pub const STRUCK: Range = 1..=100;
pub const RUIN_MONTHS: Range = 0..=120;
/// What a level of difficulty changes, in percent of what it was.
pub const LEVEL: Range = 10..=1_000;
/// Of one soldier.
pub const MIGHT: Range = 1..=1_000;
/// Of a building in the way of an enemy.
pub const WALL: Range = 1..=100_000;
/// Of the walls of another city.
pub const WALLS: Range = 0..=1_000_000;
/// The harm a building does.
pub const SHOT: Range = 0..=10_000;
/// Tiles.
pub const REACH: Range = 1..=12;
/// Tiles along one side of a battlefield.
pub const FIELD: Range = 16..=64;
pub const WORKS: usize = 64;
/// What a formation changes, in percent.
pub const FORMATION: Range = 10..=400;
pub const WIDE: Range = 1..=20;
/// Percent more for each level.
pub const DOWNHILL: Range = 0..=100;
pub const CAPTURE: Range = 0..=100;
pub const SQUAD: Range = 1..=50;
pub const SOLDIERS: Range = 1..=1_000;
/// Goods on the building site of one building.
pub const MATERIALS: usize = 6;
/// Of 10 of a good.
pub const PRICE: Range = 0..=10_000;
/// Goods that a city deals in, each way. Also the prayers to one god.
pub const DEALS: usize = 12;
