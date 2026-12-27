//! Pure cabinet state-machine logic and unit tests for Aldeões Lite.

use crate::{
    BREED_FOOD_REQUIRED, GOLEM_KILL_TIME, GOLEM_SPAWN_TIME, PURIFIER_CONVERT_TIME,
    PURIFIER_CURE_TIME, PURIFIER_FINALIZE_TIME, PURIFIER_ZOMBIFY_TIME, villager_food_value,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurifierStage {
    Idle,
    Infected,
    Curing,
    Recovered,
    Finalize,
}

impl PurifierStage {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Infected => 1,
            Self::Curing => 2,
            Self::Recovered => 3,
            Self::Finalize => 4,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Infected,
            2 => Self::Curing,
            3 => Self::Recovered,
            4 => Self::Finalize,
            _ => Self::Idle,
        }
    }
}

pub fn purifier_stage(timer: u64) -> PurifierStage {
    if timer >= PURIFIER_FINALIZE_TIME {
        PurifierStage::Finalize
    } else if timer >= PURIFIER_CONVERT_TIME {
        PurifierStage::Recovered
    } else if timer >= PURIFIER_CURE_TIME {
        PurifierStage::Curing
    } else if timer >= PURIFIER_ZOMBIFY_TIME {
        PurifierStage::Infected
    } else {
        PurifierStage::Idle
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IronForgeStage {
    Waiting,
    GolemActive,
    HarvestDrops,
}

pub fn iron_forge_stage(timer: u64) -> IronForgeStage {
    if timer >= GOLEM_KILL_TIME {
        IronForgeStage::HarvestDrops
    } else if timer >= GOLEM_SPAWN_TIME {
        IronForgeStage::GolemActive
    } else {
        IronForgeStage::Waiting
    }
}

/// Computes minimal slot decrements to satisfy `BREED_FOOD_REQUIRED` (24 nutrition).
/// Returns `None` when total available nutrition is insufficient.
pub fn plan_breed_food_consumption(slots: &[(Option<&str>, u32)]) -> Option<Vec<(usize, u32)>> {
    let total: u32 = slots
        .iter()
        .filter_map(|(id, count)| id.map(|s| villager_food_value(s) * *count))
        .sum();
    if total < BREED_FOOD_REQUIRED {
        return None;
    }
    let mut acc = 0u32;
    let mut plan = Vec::new();
    for (idx, (id, count)) in slots.iter().enumerate() {
        let Some(item_id) = id else { continue };
        let val = villager_food_value(item_id);
        if val == 0 || *count == 0 {
            continue;
        }
        let needed = BREED_FOOD_REQUIRED - acc;
        let to_take = needed.div_ceil(val).min(*count);
        if to_take > 0 {
            plan.push((idx, to_take));
            acc += to_take * val;
            if acc >= BREED_FOOD_REQUIRED {
                return Some(plan);
            }
        }
    }
    None
}

/// Maps a vanilla biome ID to its corresponding villager outfit variant.
pub fn biome_to_villager_type(biome_id: &str) -> &'static str {
    let bare = biome_id.strip_prefix("minecraft:").unwrap_or(biome_id);
    if bare.contains("desert") {
        "minecraft:desert"
    } else if bare.contains("savanna") {
        "minecraft:savanna"
    } else if bare.contains("snow")
        || bare.contains("ice")
        || bare.contains("frozen")
        || bare.contains("grove")
    {
        "minecraft:snow"
    } else if bare.contains("taiga") || bare.contains("spruce") {
        "minecraft:taiga"
    } else if bare.contains("jungle") || bare.contains("bamboo") {
        "minecraft:jungle"
    } else if bare.contains("swamp") || bare.contains("mangrove") {
        "minecraft:swamp"
    } else {
        "minecraft:plains"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn default_timings_are_consistent() {
        assert_eq!(BREEDING_TIME, 1200);
        assert_eq!(CONVERTING_TIME, 6000);
        assert_eq!(PURIFIER_ZOMBIFY_TIME, 60);
        assert_eq!(PURIFIER_CURE_TIME, 120);
        assert_eq!(PURIFIER_CONVERT_TIME, 6120);
        assert_eq!(PURIFIER_FINALIZE_TIME, 6180);
        assert_eq!(GOLEM_SPAWN_TIME, 4600);
        assert_eq!(GOLEM_KILL_TIME, 4800);
        assert_eq!(FARM_SPEED, 10);
        assert_eq!(INCUBATOR_SPEED, 2);
        assert_eq!(BREED_FOOD_REQUIRED, 24);
    }

    #[test]
    fn catalog_and_hopper_isolation() {
        assert_eq!(BLOCKS.len(), 8);
        assert_eq!(CONTAINERS.len(), 7);
        assert_eq!(WORKSTATIONS.len(), 13);

        let auto = container_for_block("auto_balcao").unwrap();
        assert_eq!(auto.total_slots, 11);
        assert_eq!(auto.input_start, 3);
        assert_eq!(auto.input_len, 4);
        assert_eq!(auto.output_start, 7);
        assert_eq!(auto.output_len, 4);

        let viewer = container_for_block("aldeoes_lite:visor_bau").unwrap();
        assert_eq!(viewer.total_slots, 12);
        assert_eq!(viewer.output_len, 8);
        assert_eq!(armor_slot_for_item("minecraft:diamond_helmet"), Some(0));
        assert_eq!(armor_slot_for_item("minecraft:elytra"), Some(1));
        assert_eq!(armor_slot_for_item("minecraft:iron_leggings"), Some(2));
        assert_eq!(armor_slot_for_item("minecraft:netherite_boots"), Some(3));
        assert_eq!(armor_slot_for_item("minecraft:emerald"), None);
    }

    #[test]
    fn workstations_and_crops() {
        assert_eq!(
            workstation_for_block("minecraft:lectern").unwrap().profession,
            "minecraft:librarian"
        );
        assert_eq!(
            workstation_for_profession("minecraft:farmer").unwrap().block_id,
            "minecraft:composter"
        );
        assert!(crop_for_seed("minecraft:wheat_seeds").is_some());
        assert!(crop_for_seed("minecraft:potato").is_some());
        assert!(crop_for_seed("minecraft:cobblestone").is_none());
    }

    #[test]
    fn breeder_food_plan_is_exact() {
        let low = [(Some("minecraft:bread"), 5)];
        assert_eq!(plan_breed_food_consumption(&low), None);

        let exact_bread = [(Some("minecraft:bread"), 10)];
        assert_eq!(plan_breed_food_consumption(&exact_bread), Some(vec![(0, 6)]));

        let mixed = [(Some("minecraft:bread"), 5), (Some("minecraft:carrot"), 10)];
        assert_eq!(plan_breed_food_consumption(&mixed), Some(vec![(0, 5), (1, 4)]));
    }

    #[test]
    fn purifier_and_forge_stages() {
        assert_eq!(purifier_stage(0), PurifierStage::Idle);
        assert_eq!(purifier_stage(60), PurifierStage::Infected);
        assert_eq!(purifier_stage(120), PurifierStage::Curing);
        assert_eq!(purifier_stage(6120), PurifierStage::Recovered);
        assert_eq!(purifier_stage(6180), PurifierStage::Finalize);

        assert_eq!(iron_forge_stage(4599), IronForgeStage::Waiting);
        assert_eq!(iron_forge_stage(4600), IronForgeStage::GolemActive);
        assert_eq!(iron_forge_stage(4800), IronForgeStage::HarvestDrops);
    }

    #[test]
    fn trade_discounts_restock_leveling_and_golem_drops() {
        let mut rng = SplitMix64::new(42);
        let mut v = VillagerState {
            profession: "minecraft:librarian".to_string(),
            level: 1,
            xp: 0,
            ..Default::default()
        };
        v.ensure_offers(&mut rng);
        assert_eq!(v.offers.len(), 2);
        assert!(v.cycle_trades(&mut rng));

        let mut sample = TradeOffer::simple("minecraft:emerald", 20, "minecraft:book", 1, 12, 5, 0.2);
        recalculate_discounts(std::slice::from_mut(&mut sample), 25);
        assert_eq!(sample.special_price_diff, -5);
        assert_eq!(sample.effective_cost_a(64), 15);
        sample.uses = 12;
        assert!(sample.is_out_of_stock());
        restock_offers(std::slice::from_mut(&mut sample));
        assert_eq!(sample.uses, 0);
        assert_eq!(sample.demand, 12);

        assert!(apply_trade_xp(&mut v, 10, &mut rng));
        assert_eq!(v.level, 2);
        assert!(!v.can_cycle_trades());

        let mut age = -1;
        assert!(advance_age(&mut age, 1));
        assert_eq!(age, 0);

        for seed in 0..20 {
            let mut r = SplitMix64::new(seed);
            let drops = roll_iron_golem_drops(&mut r);
            assert_eq!(drops[0].0, "minecraft:iron_ingot");
            assert!((3..=5).contains(&drops[0].1));
        }
    }

    #[test]
    fn biome_mapping() {
        assert_eq!(biome_to_villager_type("minecraft:desert"), "minecraft:desert");
        assert_eq!(biome_to_villager_type("minecraft:snowy_plains"), "minecraft:snow");
        assert_eq!(
            biome_to_villager_type("minecraft:old_growth_pine_taiga"),
            "minecraft:taiga"
        );
        assert_eq!(biome_to_villager_type("minecraft:plains"), "minecraft:plains");
    }
}
