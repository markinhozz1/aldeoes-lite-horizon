//! Catalog of Aldeões Lite blocks, hopper-safe containers, job-site workstations, crops, and armor.

/// Definition of a placeable Aldeões Lite cabinet block.
#[derive(Clone, Copy, Debug)]
pub struct BlockDef {
    pub id: &'static str,
    pub has_container: bool,
    pub has_villager: bool,
}

/// Container slot counts and automation-exposed index ranges.
///
/// Hopper safety:
/// - `auto_balcao`: preview slots `0..3` are excluded from `inputs`/`outputs`/`faces`.
/// - `visor_bau`: armor slots `8..12` are excluded from `inputs`/`outputs`/`faces`.
#[derive(Clone, Copy, Debug)]
pub struct ContainerDef {
    pub block_id: &'static str,
    pub total_slots: usize,
    pub input_start: usize,
    pub input_len: usize,
    pub output_start: usize,
    pub output_len: usize,
    pub kind: &'static str,
}

/// All 8 Aldeões Lite cabinet blocks.
pub const BLOCKS: &[BlockDef] = &[
    BlockDef {
        id: "balcao",
        has_container: false,
        has_villager: true,
    },
    BlockDef {
        id: "auto_balcao",
        has_container: true,
        has_villager: true,
    },
    BlockDef {
        id: "horta",
        has_container: true,
        has_villager: true,
    },
    BlockDef {
        id: "bercario",
        has_container: true,
        has_villager: true,
    },
    BlockDef {
        id: "purificador",
        has_container: true,
        has_villager: true,
    },
    BlockDef {
        id: "forja_ferro",
        has_container: true,
        has_villager: true,
    },
    BlockDef {
        id: "incubadora",
        has_container: true,
        has_villager: true,
    },
    BlockDef {
        id: "visor_bau",
        has_container: true,
        has_villager: true,
    },
];

/// Container definitions for the 7 inventory-bearing cabinets.
pub const CONTAINERS: &[ContainerDef] = &[
    ContainerDef {
        block_id: "horta",
        total_slots: 4,
        input_start: 0,
        input_len: 0,
        output_start: 0,
        output_len: 4,
        kind: "output",
    },
    ContainerDef {
        block_id: "forja_ferro",
        total_slots: 4,
        input_start: 0,
        input_len: 0,
        output_start: 0,
        output_len: 4,
        kind: "output",
    },
    ContainerDef {
        block_id: "bercario",
        total_slots: 8,
        input_start: 0,
        input_len: 4,
        output_start: 4,
        output_len: 4,
        kind: "bercario",
    },
    ContainerDef {
        block_id: "purificador",
        total_slots: 8,
        input_start: 0,
        input_len: 4,
        output_start: 4,
        output_len: 4,
        kind: "purificador",
    },
    ContainerDef {
        block_id: "incubadora",
        total_slots: 8,
        input_start: 0,
        input_len: 4,
        output_start: 4,
        output_len: 4,
        kind: "incubadora",
    },
    ContainerDef {
        block_id: "auto_balcao",
        total_slots: 11,
        input_start: 3,
        input_len: 4,
        output_start: 7,
        output_len: 4,
        kind: "auto_balcao",
    },
    ContainerDef {
        block_id: "visor_bau",
        total_slots: 12,
        input_start: 0,
        input_len: 8,
        output_start: 0,
        output_len: 8,
        kind: "visor_bau",
    },
];

pub fn container_for_block(block_id: &str) -> Option<&'static ContainerDef> {
    let bare = block_id.strip_prefix("aldeoes_lite:").unwrap_or(block_id);
    CONTAINERS.iter().find(|c| c.block_id == bare)
}

/// Vanilla workstation block -> villager profession & work sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkstationSpec {
    pub block_id: &'static str,
    pub profession: &'static str,
    pub work_sound: &'static str,
}

pub const WORKSTATIONS: &[WorkstationSpec] = &[
    WorkstationSpec {
        block_id: "minecraft:blast_furnace",
        profession: "minecraft:armorer",
        work_sound: "minecraft:entity.villager.work_armorer",
    },
    WorkstationSpec {
        block_id: "minecraft:smoker",
        profession: "minecraft:butcher",
        work_sound: "minecraft:entity.villager.work_butcher",
    },
    WorkstationSpec {
        block_id: "minecraft:cartography_table",
        profession: "minecraft:cartographer",
        work_sound: "minecraft:entity.villager.work_cartographer",
    },
    WorkstationSpec {
        block_id: "minecraft:brewing_stand",
        profession: "minecraft:cleric",
        work_sound: "minecraft:entity.villager.work_cleric",
    },
    WorkstationSpec {
        block_id: "minecraft:composter",
        profession: "minecraft:farmer",
        work_sound: "minecraft:entity.villager.work_farmer",
    },
    WorkstationSpec {
        block_id: "minecraft:barrel",
        profession: "minecraft:fisherman",
        work_sound: "minecraft:entity.villager.work_fisherman",
    },
    WorkstationSpec {
        block_id: "minecraft:fletching_table",
        profession: "minecraft:fletcher",
        work_sound: "minecraft:entity.villager.work_fletcher",
    },
    WorkstationSpec {
        block_id: "minecraft:cauldron",
        profession: "minecraft:leatherworker",
        work_sound: "minecraft:entity.villager.work_leatherworker",
    },
    WorkstationSpec {
        block_id: "minecraft:lectern",
        profession: "minecraft:librarian",
        work_sound: "minecraft:entity.villager.work_librarian",
    },
    WorkstationSpec {
        block_id: "minecraft:stonecutter",
        profession: "minecraft:mason",
        work_sound: "minecraft:entity.villager.work_mason",
    },
    WorkstationSpec {
        block_id: "minecraft:loom",
        profession: "minecraft:shepherd",
        work_sound: "minecraft:entity.villager.work_shepherd",
    },
    WorkstationSpec {
        block_id: "minecraft:smithing_table",
        profession: "minecraft:toolsmith",
        work_sound: "minecraft:entity.villager.work_toolsmith",
    },
    WorkstationSpec {
        block_id: "minecraft:grindstone",
        profession: "minecraft:weaponsmith",
        work_sound: "minecraft:entity.villager.work_weaponsmith",
    },
];

pub fn workstation_for_block(block_id: &str) -> Option<&'static WorkstationSpec> {
    WORKSTATIONS.iter().find(|w| w.block_id == block_id)
}

pub fn workstation_for_profession(profession: &str) -> Option<&'static WorkstationSpec> {
    WORKSTATIONS.iter().find(|w| w.profession == profession)
}

/// Vanilla villager breeding food nutrition values.
pub fn villager_food_value(item_id: &str) -> u32 {
    match item_id {
        "minecraft:bread" => 4,
        "minecraft:carrot" | "minecraft:potato" | "minecraft:beetroot" => 1,
        _ => 0,
    }
}

/// Crop specification supported by the `horta` cabinet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropSpec {
    pub seed_id: &'static str,
    pub block_id: &'static str,
    pub max_age: i32,
    pub produce_id: &'static str,
    pub produce_min: u32,
    pub produce_max: u32,
    pub extra_seed_max: u32,
    pub bonus_id: Option<&'static str>,
    pub bonus_chance_pct: u32,
}

pub const SUPPORTED_CROPS: &[CropSpec] = &[
    CropSpec {
        seed_id: "minecraft:wheat_seeds",
        block_id: "minecraft:wheat",
        max_age: 7,
        produce_id: "minecraft:wheat",
        produce_min: 1,
        produce_max: 1,
        extra_seed_max: 3,
        bonus_id: None,
        bonus_chance_pct: 0,
    },
    CropSpec {
        seed_id: "minecraft:carrot",
        block_id: "minecraft:carrots",
        max_age: 7,
        produce_id: "minecraft:carrot",
        produce_min: 2,
        produce_max: 5,
        extra_seed_max: 0,
        bonus_id: None,
        bonus_chance_pct: 0,
    },
    CropSpec {
        seed_id: "minecraft:potato",
        block_id: "minecraft:potatoes",
        max_age: 7,
        produce_id: "minecraft:potato",
        produce_min: 2,
        produce_max: 5,
        extra_seed_max: 0,
        bonus_id: Some("minecraft:poisonous_potato"),
        bonus_chance_pct: 2,
    },
    CropSpec {
        seed_id: "minecraft:beetroot_seeds",
        block_id: "minecraft:beetroots",
        max_age: 3,
        produce_id: "minecraft:beetroot",
        produce_min: 1,
        produce_max: 1,
        extra_seed_max: 3,
        bonus_id: None,
        bonus_chance_pct: 0,
    },
    CropSpec {
        seed_id: "minecraft:torchflower_seeds",
        block_id: "minecraft:torchflower_crop",
        max_age: 2,
        produce_id: "minecraft:torchflower",
        produce_min: 1,
        produce_max: 1,
        extra_seed_max: 0,
        bonus_id: None,
        bonus_chance_pct: 0,
    },
    CropSpec {
        seed_id: "minecraft:pitcher_pod",
        block_id: "minecraft:pitcher_crop",
        max_age: 4,
        produce_id: "minecraft:pitcher_plant",
        produce_min: 1,
        produce_max: 1,
        extra_seed_max: 0,
        bonus_id: None,
        bonus_chance_pct: 0,
    },
];

pub const BLOCKED_SEEDS: &[&str] = &[];

pub fn crop_for_seed(seed_id: &str) -> Option<&'static CropSpec> {
    if BLOCKED_SEEDS.contains(&seed_id) {
        return None;
    }
    SUPPORTED_CROPS.iter().find(|c| c.seed_id == seed_id)
}

pub fn crop_for_block(block_id: &str) -> Option<&'static CropSpec> {
    SUPPORTED_CROPS.iter().find(|c| c.block_id == block_id)
}

/// Armor slot index for `visor_bau` (`0=head`, `1=chest`, `2=legs`, `3=feet`).
pub fn armor_slot_for_item(item_id: &str) -> Option<usize> {
    let bare = item_id.strip_prefix("minecraft:").unwrap_or(item_id);
    if bare.ends_with("_helmet")
        || matches!(
            bare,
            "turtle_helmet"
                | "carved_pumpkin"
                | "player_head"
                | "zombie_head"
                | "skeleton_skull"
                | "wither_skeleton_skull"
                | "creeper_head"
                | "dragon_head"
                | "piglin_head"
        )
    {
        Some(0)
    } else if bare.ends_with("_chestplate") || bare == "elytra" {
        Some(1)
    } else if bare.ends_with("_leggings") {
        Some(2)
    } else if bare.ends_with("_boots") {
        Some(3)
    } else {
        None
    }
}
