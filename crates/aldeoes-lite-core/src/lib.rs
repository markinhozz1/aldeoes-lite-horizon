//! Pure Rust domain logic for **Aldeões Lite** (`aldeoes_lite`).
//!
//! Independent MIT-licensed implementation with zero OS or Horizon SDK dependencies,
//! compiling cleanly for both native unit tests (`cargo test --workspace`) and
//! `wasm32-unknown-unknown`.

pub mod catalog;
pub mod machines;
pub mod villager;
pub mod world_state;

pub use catalog::*;
pub use machines::*;
pub use villager::*;
pub use world_state::*;

/// Mod namespace for all blocks, items, payloads, menus, and assets.
pub const MOD_ID: &str = "aldeoes_lite";
/// Package version.
pub const MOD_VERSION: &str = "0.1.0";

/// Default machine timings (ticks, 20 ticks = 1 second).
pub const BREEDING_TIME: u64 = 20 * 60; // 1200 ticks (60s)
pub const CONVERTING_TIME: u64 = 20 * 60 * 5; // 6000 ticks (5m)
pub const PURIFIER_ZOMBIFY_TIME: u64 = 20 * 3; // 60 ticks (3s)
pub const PURIFIER_CURE_TIME: u64 = PURIFIER_ZOMBIFY_TIME + 20 * 3; // 120 ticks (6s)
pub const PURIFIER_CONVERT_TIME: u64 = PURIFIER_CURE_TIME + CONVERTING_TIME; // 6120 ticks
pub const PURIFIER_FINALIZE_TIME: u64 = PURIFIER_CONVERT_TIME + 20 * 3; // 6180 ticks

/// Chance denominator checked once per second (`1/FARM_SPEED`).
pub const FARM_SPEED: u32 = 10;

/// Iron forge timing: golem spawns at 4600, yields loot at 4800.
pub const GOLEM_TOTAL_TIME: u64 = 20 * 60 * 4; // 4800 ticks (4m)
pub const GOLEM_SPAWN_TIME: u64 = GOLEM_TOTAL_TIME - 20 * 10; // 4600 ticks
pub const GOLEM_KILL_TIME: u64 = GOLEM_SPAWN_TIME + 20 * 10; // 4800 ticks

/// Trading cabinet restock windows and auto-trading cooldown.
pub const BALCAO_MIN_RESTOCK: u64 = 20 * 60; // 1200 ticks
pub const BALCAO_MAX_RESTOCK: u64 = 20 * 60 * 3; // 3600 ticks
pub const AUTO_BALCAO_MIN_RESTOCK: u64 = 20 * 60; // 1200 ticks
pub const AUTO_BALCAO_MAX_RESTOCK: u64 = 20 * 60 * 3; // 3600 ticks
pub const AUTO_BALCAO_COOLDOWN: u64 = 20; // 1s

/// Incubator growth multiplier for baby villagers (`Age < 0`).
pub const INCUBATOR_SPEED: i32 = 2;
/// Standard vanilla baby villager starting age.
pub const BABY_START_AGE: i32 = -24_000;
/// Age threshold above which the incubator moves an adult to output.
pub const INCUBATOR_EJECT_AGE: i32 = 20;

/// Ambient sound cadence (`game_time % AMBIENT_INTERVAL == 0 && chance(1, AMBIENT_DENOM)`).
pub const AMBIENT_INTERVAL: u64 = 20;
pub const AMBIENT_DENOM: u64 = 40;

/// Total breeding nutrition required from food slots (bread=4, carrot/potato/beetroot=1).
pub const BREED_FOOD_REQUIRED: u32 = 24;

/// Deterministic, dependency-free SplitMix64 PRNG for reproducible rolls and tests.
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn gen_range_u32(&mut self, low: u32, high_inclusive: u32) -> u32 {
        if high_inclusive <= low {
            return low;
        }
        let span = (high_inclusive - low) as u64 + 1;
        low + (self.next_u64() % span) as u32
    }

    pub fn gen_range_u64(&mut self, low: u64, high_exclusive: u64) -> u64 {
        if high_exclusive <= low {
            return low;
        }
        let span = high_exclusive - low;
        low + (self.next_u64() % span)
    }

    pub fn gen_range_usize(&mut self, len: usize) -> usize {
        if len <= 1 {
            return 0;
        }
        (self.next_u64() % len as u64) as usize
    }

    pub fn chance(&mut self, numerator: u64, denominator: u64) -> bool {
        if denominator == 0 {
            return false;
        }
        (self.next_u64() % denominator) < numerator
    }
}
