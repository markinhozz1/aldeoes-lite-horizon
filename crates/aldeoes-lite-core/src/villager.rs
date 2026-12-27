//! Villager data model, authentic trade generation, discounts, leveling, restocking & aging.

use crate::SplitMix64;

/// Vanilla XP thresholds to reach levels 1..=5.
pub const LEVEL_XP_THRESHOLDS: [i32; 5] = [0, 10, 70, 150, 250];

pub const LEVEL_NAMES_EN: [&str; 5] = [
    "Novice",
    "Apprentice",
    "Journeyman",
    "Expert",
    "Master",
];

pub const LEVEL_NAMES_PT: [&str; 5] = [
    "Novato",
    "Aprendiz",
    "Experiente",
    "Especialista",
    "Mestre",
];

pub fn level_name(level: i32) -> &'static str {
    let idx = (level.clamp(1, 5) - 1) as usize;
    LEVEL_NAMES_EN[idx]
}

pub fn profession_display_name(profession: &str) -> &'static str {
    match profession {
        "minecraft:armorer" => "Armorer",
        "minecraft:butcher" => "Butcher",
        "minecraft:cartographer" => "Cartographer",
        "minecraft:cleric" => "Cleric",
        "minecraft:farmer" => "Farmer",
        "minecraft:fisherman" => "Fisherman",
        "minecraft:fletcher" => "Fletcher",
        "minecraft:leatherworker" => "Leatherworker",
        "minecraft:librarian" => "Librarian",
        "minecraft:mason" => "Mason",
        "minecraft:nitwit" => "Nitwit",
        "minecraft:shepherd" => "Shepherd",
        "minecraft:toolsmith" => "Toolsmith",
        "minecraft:weaponsmith" => "Weaponsmith",
        _ => "Villager",
    }
}

/// ARGB tint used on the profession sash/apron of the 3D miniature villager model and UI badges.
pub fn profession_tint_rgb(profession: &str) -> u32 {
    match profession {
        "minecraft:armorer" => 0x6E7885,
        "minecraft:butcher" => 0xC9B9A6,
        "minecraft:cartographer" => 0x4A9BB5,
        "minecraft:cleric" => 0x7A3BA8,
        "minecraft:farmer" => 0xC9A44A,
        "minecraft:fisherman" => 0x5E7E91,
        "minecraft:fletcher" => 0x9C7546,
        "minecraft:leatherworker" => 0x8A5230,
        "minecraft:librarian" => 0xC83A3A,
        "minecraft:mason" => 0x8B847E,
        "minecraft:nitwit" => 0x4A8C3F,
        "minecraft:shepherd" => 0xE0DED6,
        "minecraft:toolsmith" => 0x444A54,
        "minecraft:weaponsmith" => 0x2F3238,
        _ => 0x8E603E,
    }
}

pub fn xp_progress_fraction(level: i32, xp: i32) -> f32 {
    let lvl = level.clamp(1, 5) as usize;
    if lvl >= 5 {
        return 1.0;
    }
    let min_xp = LEVEL_XP_THRESHOLDS[lvl - 1];
    let max_xp = LEVEL_XP_THRESHOLDS[lvl];
    let span = (max_xp - min_xp).max(1) as f32;
    ((xp - min_xp).max(0) as f32 / span).clamp(0.0, 1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TradeOffer {
    pub cost_a_id: String,
    pub cost_a_count: u32,
    pub cost_b_id: Option<String>,
    pub cost_b_count: u32,
    pub result_id: String,
    pub result_count: u32,
    /// Optional stored enchantment for `minecraft:enchanted_book`.
    pub result_enchant: Option<(String, i32)>,
    pub uses: i32,
    pub max_uses: i32,
    pub xp: i32,
    pub price_multiplier: f32,
    pub demand: i32,
    pub special_price_diff: i32,
}

impl TradeOffer {
    pub fn simple(
        cost_a_id: &str,
        cost_a_count: u32,
        result_id: &str,
        result_count: u32,
        max_uses: i32,
        xp: i32,
        price_multiplier: f32,
    ) -> Self {
        Self {
            cost_a_id: cost_a_id.to_string(),
            cost_a_count,
            cost_b_id: None,
            cost_b_count: 0,
            result_id: result_id.to_string(),
            result_count,
            result_enchant: None,
            uses: 0,
            max_uses,
            xp,
            price_multiplier,
            demand: 0,
            special_price_diff: 0,
        }
    }

    pub fn with_cost_b(mut self, cost_b_id: &str, cost_b_count: u32) -> Self {
        self.cost_b_id = Some(cost_b_id.to_string());
        self.cost_b_count = cost_b_count;
        self
    }

    pub fn with_enchant(mut self, enchant_id: &str, level: i32) -> Self {
        self.result_enchant = Some((enchant_id.to_string(), level));
        self
    }

    pub fn is_out_of_stock(&self) -> bool {
        self.uses >= self.max_uses
    }

    /// Exact vanilla `MerchantOffer.getModifiedCostCount`.
    pub fn effective_cost_a(&self, max_stack: u32) -> u32 {
        let base = self.cost_a_count as i32;
        let demand_bonus = (base as f32 * self.demand.max(0) as f32 * self.price_multiplier).floor() as i32;
        let total = base + demand_bonus + self.special_price_diff;
        total.clamp(1, max_stack.max(1) as i32) as u32
    }

    /// Auto counter input count clamped to base offer cost (`min(costA, baseCostA)`).
    pub fn auto_trader_cost_a(&self, max_stack: u32) -> u32 {
        self.effective_cost_a(max_stack).min(self.cost_a_count)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VillagerState {
    pub profession: String,
    pub level: i32,
    pub xp: i32,
    pub villager_type: String,
    pub age: i32,
    pub reputation: i32,
    pub cured_count: u32,
    pub custom_name: Option<String>,
    pub offers: Vec<TradeOffer>,
}

impl Default for VillagerState {
    fn default() -> Self {
        Self {
            profession: "minecraft:none".to_string(),
            level: 1,
            xp: 0,
            villager_type: "minecraft:plains".to_string(),
            age: 0,
            reputation: 0,
            cured_count: 0,
            custom_name: None,
            offers: Vec::new(),
        }
    }
}

impl VillagerState {
    pub fn is_baby(&self) -> bool {
        self.age < 0
    }

    pub fn has_job(&self) -> bool {
        self.profession != "minecraft:none" && self.profession != "minecraft:nitwit"
    }

    pub fn can_cycle_trades(&self) -> bool {
        !self.is_baby() && self.has_job() && self.xp <= 0
    }

    pub fn ensure_offers(&mut self, rng: &mut SplitMix64) {
        if self.offers.is_empty() && self.has_job() && !self.is_baby() {
            for lvl in 1..=self.level.clamp(1, 5) {
                self.offers
                    .extend(roll_tier_offers(&self.profession, lvl, rng));
            }
            recalculate_discounts(&mut self.offers, self.reputation);
        }
    }

    pub fn cycle_trades(&mut self, rng: &mut SplitMix64) -> bool {
        if !self.can_cycle_trades() {
            return false;
        }
        self.offers = roll_tier_offers(&self.profession, 1, rng);
        recalculate_discounts(&mut self.offers, self.reputation);
        true
    }
}

/// Universal positive reputation discount calculation.
pub fn recalculate_discounts(offers: &mut [TradeOffer], reputation: i32) {
    for offer in offers {
        offer.special_price_diff = 0;
        if reputation != 0 {
            offer.special_price_diff -= (reputation as f32 * offer.price_multiplier).floor() as i32;
        }
    }
}

/// Restocks all offers using vanilla demand accumulation.
pub fn restock_offers(offers: &mut [TradeOffer]) {
    for offer in offers {
        let new_demand = offer.demand + offer.uses - (offer.max_uses - offer.uses);
        offer.demand = new_demand.max(0);
        offer.uses = 0;
    }
}

/// Applies trade XP, levels up if threshold reached (up to level 5), and rolls new tier offers.
/// Returns `true` if the villager leveled up.
pub fn apply_trade_xp(villager: &mut VillagerState, xp_gain: i32, rng: &mut SplitMix64) -> bool {
    villager.xp = villager.xp.saturating_add(xp_gain.max(0));
    let mut leveled = false;
    while villager.level < 5 {
        let next = villager.level + 1;
        if villager.xp >= LEVEL_XP_THRESHOLDS[(next - 1) as usize] {
            villager.level = next;
            villager
                .offers
                .extend(roll_tier_offers(&villager.profession, next, rng));
            leveled = true;
        } else {
            break;
        }
    }
    if leveled {
        recalculate_discounts(&mut villager.offers, villager.reputation);
    }
    leveled
}

/// Advances villager age by `amount`. Returns `true` when transitioning baby (`< 0`) to adult (`>= 0`).
pub fn advance_age(age: &mut i32, amount: i32) -> bool {
    let prev = *age;
    let next = prev.saturating_add(amount);
    *age = next;
    prev < 0 && next >= 0
}

/// Enchanted book pool for Librarian trades (vanilla enchantment IDs & max levels).
const LIBRARIAN_ENCHANTS: &[(&str, i32, u32)] = &[
    ("minecraft:mending", 1, 20),
    ("minecraft:unbreaking", 3, 18),
    ("minecraft:efficiency", 5, 28),
    ("minecraft:fortune", 3, 24),
    ("minecraft:silk_touch", 1, 22),
    ("minecraft:sharpness", 5, 30),
    ("minecraft:smite", 5, 24),
    ("minecraft:looting", 3, 22),
    ("minecraft:protection", 4, 24),
    ("minecraft:feather_falling", 4, 22),
    ("minecraft:respiration", 3, 18),
    ("minecraft:aqua_affinity", 1, 14),
    ("minecraft:depth_strider", 3, 18),
    ("minecraft:frost_walker", 2, 24),
    ("minecraft:thorns", 3, 20),
    ("minecraft:power", 5, 28),
    ("minecraft:punch", 2, 16),
    ("minecraft:flame", 1, 15),
    ("minecraft:infinity", 1, 18),
    ("minecraft:fire_aspect", 2, 16),
    ("minecraft:sweeping_edge", 3, 18),
    ("minecraft:knockback", 2, 12),
    ("minecraft:loyalty", 3, 16),
    ("minecraft:impaling", 5, 22),
    ("minecraft:quick_charge", 3, 18),
    ("minecraft:piercing", 4, 16),
    ("minecraft:multishot", 1, 15),
];

fn roll_enchanted_book(rng: &mut SplitMix64, xp: i32) -> TradeOffer {
    let idx = rng.gen_range_usize(LIBRARIAN_ENCHANTS.len());
    let (ench_id, max_lvl, base_price) = LIBRARIAN_ENCHANTS[idx];
    let lvl = if max_lvl > 1 {
        rng.gen_range_u32(1, max_lvl as u32) as i32
    } else {
        1
    };
    let price = (base_price.min(10 + lvl as u32 * 5) + rng.gen_range_u32(0, 8)).clamp(5, 64);
    TradeOffer::simple(
        "minecraft:emerald",
        price,
        "minecraft:enchanted_book",
        1,
        12,
        xp,
        0.2,
    )
    .with_cost_b("minecraft:book", 1)
    .with_enchant(ench_id, lvl)
}

/// Generates 2 vanilla-faithful trade offers for `(profession, level)`.
pub fn roll_tier_offers(profession: &str, level: i32, rng: &mut SplitMix64) -> Vec<TradeOffer> {
    let pick = |rng: &mut SplitMix64, pool: &[TradeOffer]| -> TradeOffer {
        pool[rng.gen_range_usize(pool.len())].clone()
    };
    match (profession, level.clamp(1, 5)) {
        ("minecraft:librarian", 1) => vec![
            TradeOffer::simple("minecraft:paper", 24, "minecraft:emerald", 1, 16, 2, 0.05),
            if rng.chance(2, 3) {
                roll_enchanted_book(rng, 1)
            } else {
                TradeOffer::simple("minecraft:emerald", 9, "minecraft:bookshelf", 1, 12, 1, 0.05)
            },
        ],
        ("minecraft:librarian", 2) => vec![
            TradeOffer::simple("minecraft:book", 4, "minecraft:emerald", 1, 12, 10, 0.05),
            roll_enchanted_book(rng, 5),
        ],
        ("minecraft:librarian", 3) => vec![
            TradeOffer::simple("minecraft:ink_sac", 5, "minecraft:emerald", 1, 12, 20, 0.05),
            if rng.chance(1, 2) {
                roll_enchanted_book(rng, 10)
            } else {
                TradeOffer::simple("minecraft:emerald", 1, "minecraft:glass", 4, 12, 10, 0.05)
            },
        ],
        ("minecraft:librarian", 4) => vec![
            TradeOffer::simple(
                "minecraft:book_and_quill",
                2,
                "minecraft:emerald",
                1,
                12,
                30,
                0.05,
            ),
            if rng.chance(1, 2) {
                roll_enchanted_book(rng, 15)
            } else {
                TradeOffer::simple("minecraft:emerald", 5, "minecraft:clock", 1, 12, 15, 0.05)
            },
        ],
        ("minecraft:librarian", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            20,
            "minecraft:name_tag",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:farmer", 1) => vec![
            pick(
                rng,
                &[
                    TradeOffer::simple("minecraft:wheat", 20, "minecraft:emerald", 1, 16, 2, 0.05),
                    TradeOffer::simple("minecraft:potato", 26, "minecraft:emerald", 1, 16, 2, 0.05),
                    TradeOffer::simple("minecraft:carrot", 22, "minecraft:emerald", 1, 16, 2, 0.05),
                    TradeOffer::simple(
                        "minecraft:beetroot",
                        15,
                        "minecraft:emerald",
                        1,
                        16,
                        2,
                        0.05,
                    ),
                ],
            ),
            TradeOffer::simple("minecraft:emerald", 1, "minecraft:bread", 6, 16, 1, 0.05),
        ],
        ("minecraft:farmer", 2) => vec![
            TradeOffer::simple("minecraft:pumpkin", 6, "minecraft:emerald", 1, 12, 10, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:pumpkin_pie",
                4,
                12,
                5,
                0.05,
            ),
        ],
        ("minecraft:farmer", 3) => vec![
            TradeOffer::simple("minecraft:melon", 4, "minecraft:emerald", 1, 12, 20, 0.05),
            TradeOffer::simple("minecraft:emerald", 3, "minecraft:cookie", 18, 12, 10, 0.05),
        ],
        ("minecraft:farmer", 4) => vec![TradeOffer::simple(
            "minecraft:emerald",
            1,
            "minecraft:cake",
            1,
            12,
            15,
            0.05,
        )],
        ("minecraft:farmer", 5) => vec![
            TradeOffer::simple(
                "minecraft:emerald",
                3,
                "minecraft:golden_carrot",
                3,
                12,
                30,
                0.05,
            ),
            TradeOffer::simple(
                "minecraft:emerald",
                4,
                "minecraft:glistering_melon_slice",
                3,
                12,
                30,
                0.05,
            ),
        ],

        ("minecraft:fletcher", 1) => vec![
            TradeOffer::simple("minecraft:stick", 32, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple("minecraft:emerald", 1, "minecraft:arrow", 16, 12, 1, 0.05),
        ],
        ("minecraft:fletcher", 2) => vec![
            TradeOffer::simple("minecraft:flint", 26, "minecraft:emerald", 1, 12, 10, 0.05),
            TradeOffer::simple("minecraft:emerald", 2, "minecraft:bow", 1, 12, 5, 0.05),
        ],
        ("minecraft:fletcher", 3) => vec![
            TradeOffer::simple("minecraft:string", 14, "minecraft:emerald", 1, 16, 20, 0.05),
            TradeOffer::simple("minecraft:emerald", 3, "minecraft:crossbow", 1, 12, 10, 0.05),
        ],
        ("minecraft:fletcher", 4) => vec![TradeOffer::simple(
            "minecraft:feather",
            24,
            "minecraft:emerald",
            1,
            16,
            30,
            0.05,
        )],
        ("minecraft:fletcher", 5) => vec![TradeOffer::simple(
            "minecraft:tripwire_hook",
            8,
            "minecraft:emerald",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:cleric", 1) => vec![
            TradeOffer::simple(
                "minecraft:rotten_flesh",
                32,
                "minecraft:emerald",
                1,
                16,
                2,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 1, "minecraft:redstone", 2, 12, 1, 0.05),
        ],
        ("minecraft:cleric", 2) => vec![
            TradeOffer::simple(
                "minecraft:gold_ingot",
                3,
                "minecraft:emerald",
                1,
                12,
                10,
                0.05,
            ),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:lapis_lazuli",
                1,
                12,
                5,
                0.05,
            ),
        ],
        ("minecraft:cleric", 3) => vec![
            TradeOffer::simple(
                "minecraft:rabbit_foot",
                2,
                "minecraft:emerald",
                1,
                12,
                20,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 4, "minecraft:glowstone", 1, 12, 10, 0.05),
        ],
        ("minecraft:cleric", 4) => vec![
            TradeOffer::simple(
                "minecraft:glass_bottle",
                9,
                "minecraft:emerald",
                1,
                12,
                30,
                0.05,
            ),
            TradeOffer::simple(
                "minecraft:emerald",
                5,
                "minecraft:ender_pearl",
                1,
                12,
                15,
                0.05,
            ),
        ],
        ("minecraft:cleric", 5) => vec![
            TradeOffer::simple(
                "minecraft:nether_wart",
                22,
                "minecraft:emerald",
                1,
                12,
                30,
                0.05,
            ),
            TradeOffer::simple(
                "minecraft:emerald",
                3,
                "minecraft:experience_bottle",
                1,
                12,
                30,
                0.05,
            ),
        ],

        ("minecraft:armorer", 1) => vec![
            TradeOffer::simple("minecraft:coal", 15, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                5,
                "minecraft:iron_helmet",
                1,
                12,
                1,
                0.2,
            ),
        ],
        ("minecraft:armorer", 2) => vec![
            TradeOffer::simple(
                "minecraft:iron_ingot",
                4,
                "minecraft:emerald",
                1,
                12,
                10,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 36, "minecraft:bell", 1, 12, 5, 0.2),
        ],
        ("minecraft:armorer", 3) => vec![
            TradeOffer::simple(
                "minecraft:lava_bucket",
                1,
                "minecraft:emerald",
                1,
                12,
                20,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 5, "minecraft:shield", 1, 12, 10, 0.2),
        ],
        ("minecraft:armorer", 4) => vec![
            TradeOffer::simple(
                "minecraft:emerald",
                22,
                "minecraft:diamond_leggings",
                1,
                3,
                15,
                0.2,
            ),
            TradeOffer::simple(
                "minecraft:emerald",
                16,
                "minecraft:diamond_boots",
                1,
                3,
                15,
                0.2,
            ),
        ],
        ("minecraft:armorer", 5) => vec![
            TradeOffer::simple(
                "minecraft:emerald",
                28,
                "minecraft:diamond_chestplate",
                1,
                3,
                30,
                0.2,
            ),
            TradeOffer::simple(
                "minecraft:emerald",
                18,
                "minecraft:diamond_helmet",
                1,
                3,
                30,
                0.2,
            ),
        ],

        ("minecraft:toolsmith", 1) => vec![
            TradeOffer::simple("minecraft:coal", 15, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:stone_pickaxe",
                1,
                12,
                1,
                0.05,
            ),
        ],
        ("minecraft:toolsmith", 2) => vec![
            TradeOffer::simple(
                "minecraft:iron_ingot",
                4,
                "minecraft:emerald",
                1,
                12,
                10,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 36, "minecraft:bell", 1, 12, 5, 0.2),
        ],
        ("minecraft:toolsmith", 3) => vec![
            TradeOffer::simple("minecraft:flint", 30, "minecraft:emerald", 1, 12, 20, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                12,
                "minecraft:diamond_hoe",
                1,
                3,
                10,
                0.2,
            ),
        ],
        ("minecraft:toolsmith", 4) => vec![
            TradeOffer::simple("minecraft:diamond", 1, "minecraft:emerald", 1, 12, 30, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                15,
                "minecraft:diamond_axe",
                1,
                3,
                15,
                0.2,
            ),
        ],
        ("minecraft:toolsmith", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            22,
            "minecraft:diamond_pickaxe",
            1,
            3,
            30,
            0.2,
        )],

        ("minecraft:weaponsmith", 1) => vec![
            TradeOffer::simple("minecraft:coal", 15, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple("minecraft:emerald", 3, "minecraft:iron_axe", 1, 12, 1, 0.2),
        ],
        ("minecraft:weaponsmith", 2) => vec![
            TradeOffer::simple(
                "minecraft:iron_ingot",
                4,
                "minecraft:emerald",
                1,
                12,
                10,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 36, "minecraft:bell", 1, 12, 5, 0.2),
        ],
        ("minecraft:weaponsmith", 3) => vec![TradeOffer::simple(
            "minecraft:flint",
            24,
            "minecraft:emerald",
            1,
            12,
            20,
            0.05,
        )],
        ("minecraft:weaponsmith", 4) => vec![
            TradeOffer::simple("minecraft:diamond", 1, "minecraft:emerald", 1, 12, 30, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                16,
                "minecraft:diamond_axe",
                1,
                3,
                15,
                0.2,
            ),
        ],
        ("minecraft:weaponsmith", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            20,
            "minecraft:diamond_sword",
            1,
            3,
            30,
            0.2,
        )],

        ("minecraft:butcher", 1) => vec![
            TradeOffer::simple("minecraft:chicken", 14, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:rabbit_stew",
                1,
                12,
                1,
                0.05,
            ),
        ],
        ("minecraft:butcher", 2) => vec![
            TradeOffer::simple("minecraft:coal", 15, "minecraft:emerald", 1, 16, 10, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:cooked_porkchop",
                5,
                16,
                5,
                0.05,
            ),
        ],
        ("minecraft:butcher", 3) => vec![TradeOffer::simple(
            "minecraft:beef",
            10,
            "minecraft:emerald",
            1,
            12,
            20,
            0.05,
        )],
        ("minecraft:butcher", 4) => vec![TradeOffer::simple(
            "minecraft:dried_kelp_block",
            10,
            "minecraft:emerald",
            1,
            12,
            30,
            0.05,
        )],
        ("minecraft:butcher", 5) => vec![TradeOffer::simple(
            "minecraft:sweet_berries",
            10,
            "minecraft:emerald",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:cartographer", 1) => vec![
            TradeOffer::simple("minecraft:paper", 24, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple("minecraft:emerald", 7, "minecraft:map", 1, 12, 1, 0.05),
        ],
        ("minecraft:cartographer", 2) => vec![TradeOffer::simple(
            "minecraft:glass_pane",
            11,
            "minecraft:emerald",
            1,
            16,
            10,
            0.05,
        )],
        ("minecraft:cartographer", 3) => vec![TradeOffer::simple(
            "minecraft:compass",
            1,
            "minecraft:emerald",
            1,
            12,
            20,
            0.05,
        )],
        ("minecraft:cartographer", 4) => vec![TradeOffer::simple(
            "minecraft:emerald",
            7,
            "minecraft:item_frame",
            1,
            12,
            15,
            0.05,
        )],
        ("minecraft:cartographer", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            8,
            "minecraft:globe_banner_pattern",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:fisherman", 1) => vec![
            TradeOffer::simple("minecraft:string", 20, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:cooked_cod",
                6,
                16,
                1,
                0.05,
            ),
        ],
        ("minecraft:fisherman", 2) => vec![
            TradeOffer::simple("minecraft:cod", 15, "minecraft:emerald", 1, 16, 10, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:cooked_salmon",
                6,
                16,
                5,
                0.05,
            ),
        ],
        ("minecraft:fisherman", 3) => vec![TradeOffer::simple(
            "minecraft:salmon",
            13,
            "minecraft:emerald",
            1,
            16,
            20,
            0.05,
        )],
        ("minecraft:fisherman", 4) => vec![TradeOffer::simple(
            "minecraft:tropical_fish",
            6,
            "minecraft:emerald",
            1,
            12,
            30,
            0.05,
        )],
        ("minecraft:fisherman", 5) => vec![TradeOffer::simple(
            "minecraft:pufferfish",
            4,
            "minecraft:emerald",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:leatherworker", 1) => vec![
            TradeOffer::simple("minecraft:leather", 6, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                3,
                "minecraft:leather_leggings",
                1,
                12,
                1,
                0.05,
            ),
        ],
        ("minecraft:leatherworker", 2) => vec![
            TradeOffer::simple("minecraft:flint", 26, "minecraft:emerald", 1, 12, 10, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                5,
                "minecraft:leather_chestplate",
                1,
                12,
                5,
                0.05,
            ),
        ],
        ("minecraft:leatherworker", 3) => vec![TradeOffer::simple(
            "minecraft:rabbit_hide",
            9,
            "minecraft:emerald",
            1,
            12,
            20,
            0.05,
        )],
        ("minecraft:leatherworker", 4) => vec![TradeOffer::simple(
            "minecraft:emerald",
            6,
            "minecraft:leather_horse_armor",
            1,
            12,
            15,
            0.05,
        )],
        ("minecraft:leatherworker", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            6,
            "minecraft:saddle",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:mason", 1) => vec![
            TradeOffer::simple("minecraft:clay_ball", 10, "minecraft:emerald", 1, 16, 2, 0.05),
            TradeOffer::simple("minecraft:emerald", 1, "minecraft:brick", 10, 16, 1, 0.05),
        ],
        ("minecraft:mason", 2) => vec![
            TradeOffer::simple("minecraft:stone", 20, "minecraft:emerald", 1, 16, 10, 0.05),
            TradeOffer::simple(
                "minecraft:emerald",
                1,
                "minecraft:chiseled_stone_bricks",
                4,
                16,
                5,
                0.05,
            ),
        ],
        ("minecraft:mason", 3) => vec![TradeOffer::simple(
            "minecraft:granite",
            16,
            "minecraft:emerald",
            1,
            16,
            20,
            0.05,
        )],
        ("minecraft:mason", 4) => vec![TradeOffer::simple(
            "minecraft:quartz",
            12,
            "minecraft:emerald",
            1,
            12,
            30,
            0.05,
        )],
        ("minecraft:mason", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            1,
            "minecraft:quartz_block",
            1,
            12,
            30,
            0.05,
        )],

        ("minecraft:shepherd", 1) => vec![
            TradeOffer::simple(
                "minecraft:white_wool",
                18,
                "minecraft:emerald",
                1,
                16,
                2,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 2, "minecraft:shears", 1, 12, 1, 0.05),
        ],
        ("minecraft:shepherd", 2) => vec![
            TradeOffer::simple(
                "minecraft:white_dye",
                12,
                "minecraft:emerald",
                1,
                16,
                10,
                0.05,
            ),
            TradeOffer::simple("minecraft:emerald", 1, "minecraft:white_wool", 1, 16, 5, 0.05),
        ],
        ("minecraft:shepherd", 3) => vec![TradeOffer::simple(
            "minecraft:emerald",
            3,
            "minecraft:white_bed",
            1,
            12,
            10,
            0.05,
        )],
        ("minecraft:shepherd", 4) => vec![TradeOffer::simple(
            "minecraft:emerald",
            3,
            "minecraft:white_banner",
            1,
            12,
            15,
            0.05,
        )],
        ("minecraft:shepherd", 5) => vec![TradeOffer::simple(
            "minecraft:emerald",
            2,
            "minecraft:painting",
            3,
            12,
            30,
            0.05,
        )],

        _ => Vec::new(),
    }
}

/// Vanilla iron golem loot table: `3..=5` iron ingots + `0..=2` poppies.
pub fn roll_iron_golem_drops(rng: &mut SplitMix64) -> Vec<(&'static str, u32)> {
    let iron = rng.gen_range_u32(3, 5);
    let poppy = rng.gen_range_u32(0, 2);
    let mut out = vec![("minecraft:iron_ingot", iron)];
    if poppy > 0 {
        out.push(("minecraft:poppy", poppy));
    }
    out
}
