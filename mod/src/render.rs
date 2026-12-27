//! Live 3D interior rendering for Aldeões Lite glass display cabinets.

use crate::nbt::{get_i32, get_str, parse_villager_state};
use aldeoes_lite_core::{
    GOLEM_SPAWN_TIME, PURIFIER_CONVERT_TIME, PURIFIER_CURE_TIME, PURIFIER_ZOMBIFY_TIME,
    crop_for_seed, profession_tint_rgb,
};
use mod_api::{
    BlockEntityDrawContext, BlockEntitySubmitEvent, ClientHost, Compound, Identifier, ModelRef,
    Tag,
};

pub const MINI_MODELS: &[&str] = &[
    "aldeoes_lite:block/mini_villager",
    "aldeoes_lite:block/mini_baby_villager",
    "aldeoes_lite:block/mini_zombie",
    "aldeoes_lite:block/mini_zombie_villager",
    "aldeoes_lite:block/mini_iron_golem",
    "aldeoes_lite:block/mini_bed",
];

pub fn build_update_tag(nbt: &Compound, block_id: &str) -> Compound {
    let mut out = Compound::new();
    let bare = block_id.strip_prefix("aldeoes_lite:").unwrap_or(block_id);

    if let Some(Tag::Compound(v1)) = nbt.get(&"Villager".into()) {
        let st = parse_villager_state(v1);
        out.insert("v1".into(), Tag::Byte(1));
        out.insert("v1_prof".into(), Tag::String(st.profession.as_str().into()));
        out.insert("v1_baby".into(), Tag::Byte(if st.is_baby() { 1 } else { 0 }));
    } else if let Some(Tag::Compound(v1)) = nbt.get(&"Villager1".into()) {
        let st = parse_villager_state(v1);
        out.insert("v1".into(), Tag::Byte(1));
        out.insert("v1_prof".into(), Tag::String(st.profession.as_str().into()));
        out.insert("v1_baby".into(), Tag::Byte(if st.is_baby() { 1 } else { 0 }));
    } else {
        out.insert("v1".into(), Tag::Byte(0));
    }

    if let Some(Tag::Compound(v2)) = nbt.get(&"Villager2".into()) {
        let st = parse_villager_state(v2);
        out.insert("v2".into(), Tag::Byte(1));
        out.insert("v2_baby".into(), Tag::Byte(if st.is_baby() { 1 } else { 0 }));
    } else {
        out.insert("v2".into(), Tag::Byte(0));
    }

    if let Some(ws) = get_str(nbt, "Workstation") {
        out.insert("ws".into(), Tag::String(ws.as_str().into()));
    }
    if let Some(crop) = get_str(nbt, "Crop") {
        out.insert("crop".into(), Tag::String(crop.as_str().into()));
        out.insert("crop_age".into(), Tag::Int(get_i32(nbt, "CropAge").unwrap_or(0)));
    }

    if bare == "purificador" {
        let timer = get_i32(nbt, "Timer").unwrap_or(0) as u64;
        let stage = if timer >= PURIFIER_CONVERT_TIME {
            3
        } else if timer >= PURIFIER_CURE_TIME {
            2
        } else if timer >= PURIFIER_ZOMBIFY_TIME {
            1
        } else {
            0
        };
        out.insert("pur_stage".into(), Tag::Byte(stage));
    } else if bare == "forja_ferro" {
        let timer = get_i32(nbt, "Timer").unwrap_or(0) as u64;
        out.insert(
            "golem".into(),
            Tag::Byte(if timer >= GOLEM_SPAWN_TIME { 1 } else { 0 }),
        );
    }

    out
}

fn load_model(host: &dyn ClientHost, name: &str) -> Option<ModelRef> {
    let id = Identifier::parse(&format!("aldeoes_lite:block/{name}")).ok()?;
    host.render_assets().model(&id).ok()
}

fn draw_mini_model(
    host: &dyn ClientHost,
    draw: &mut dyn BlockEntityDrawContext,
    name: &str,
    translate: [f32; 3],
    scale: f32,
    tint_rgb: u32,
) {
    let Some(m) = load_model(host, name) else {
        return;
    };
    draw.push();
    draw.translate(translate);
    draw.scale([scale, scale, scale]);
    let _ = draw.model(m, 0xFF00_0000 | (tint_rgb & 0x00FF_FFFF));
    draw.pop();
}

fn draw_mini_block(
    host: &dyn ClientHost,
    draw: &mut dyn BlockEntityDrawContext,
    block_id: &str,
    props: &[(&str, &str)],
    translate: [f32; 3],
    scale: [f32; 3],
) {
    let Some(key) = host.block_key(block_id) else {
        return;
    };
    draw.push();
    draw.translate(translate);
    draw.scale(scale);
    let _ = draw.block(key, props);
    draw.pop();
}

pub fn submit_cabinet(host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
    let bare = event
        .block
        .strip_prefix("aldeoes_lite:")
        .unwrap_or(event.block);
    let nbt = &event.entity.nbt;
    let draw: &mut dyn BlockEntityDrawContext = event.draw;

    let has_v1 = get_i32(nbt, "v1").unwrap_or(0) != 0;
    let v1_prof = get_str(nbt, "v1_prof").unwrap_or_else(|| "minecraft:none".to_string());
    let v1_baby = get_i32(nbt, "v1_baby").unwrap_or(0) != 0;
    let has_v2 = get_i32(nbt, "v2").unwrap_or(0) != 0;
    let v2_baby = get_i32(nbt, "v2_baby").unwrap_or(0) != 0;
    let v1_tint = profession_tint_rgb(&v1_prof);

    let facing = host
        .local_player()
        .and_then(|p| p.entity().level(host))
        .and_then(|lvl| lvl.block_property(host, event.pos, "facing"))
        .unwrap_or_else(|| "north".to_string());
    let angle = match facing.as_str() {
        "east" => 270.0,
        "south" => 180.0,
        "west" => 90.0,
        _ => 0.0,
    };

    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], angle, [0.5, 0.5, 0.5]);

    match bare {
        "balcao" | "auto_balcao" => {
            if let Some(ws) = get_str(nbt, "ws") {
                draw_mini_block(
                    host,
                    draw,
                    &ws,
                    &[],
                    [0.275, 0.125, 0.09],
                    [0.44, 0.44, 0.44],
                );
            }
            if has_v1 {
                let model = if v1_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(host, draw, model, [0.24, 0.125, 0.42], 0.50, v1_tint);
            }
        }
        "horta" => {
            draw_mini_block(
                host,
                draw,
                "minecraft:farmland",
                &[("moisture", "7")],
                [0.08, 0.125, 0.08],
                [0.84, 0.08, 0.40],
            );
            if let Some(seed) = get_str(nbt, "crop") {
                if let Some(spec) = crop_for_seed(&seed) {
                    let age = get_i32(nbt, "crop_age")
                        .unwrap_or(0)
                        .clamp(0, spec.max_age);
                    let age_str = age.to_string();
                    draw_mini_block(
                        host,
                        draw,
                        spec.block_id,
                        &[("age", age_str.as_str())],
                        [0.24, 0.20, 0.10],
                        [0.52, 0.50, 0.38],
                    );
                }
            }
            if has_v1 {
                let model = if v1_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(
                    host,
                    draw,
                    model,
                    [0.24, 0.125, 0.44],
                    0.48,
                    profession_tint_rgb("minecraft:farmer"),
                );
            }
        }
        "bercario" => {
            draw_mini_model(host, draw, "mini_bed", [0.18, 0.125, 0.09], 0.60, 0xFFFFFF);
            if has_v1 {
                let model = if v1_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(host, draw, model, [0.10, 0.125, 0.44], 0.46, v1_tint);
            }
            if has_v2 {
                let model = if v2_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(host, draw, model, [0.42, 0.125, 0.44], 0.46, 0x8E603E);
            }
        }
        "purificador" => {
            draw_mini_model(host, draw, "mini_zombie", [0.07, 0.125, 0.26], 0.46, 0xFFFFFF);
            if has_v1 {
                let stage = get_i32(nbt, "pur_stage").unwrap_or(0);
                let model = if stage == 1 || stage == 2 {
                    "mini_zombie_villager"
                } else if v1_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(host, draw, model, [0.46, 0.125, 0.26], 0.46, v1_tint);
            }
        }
        "forja_ferro" => {
            draw_mini_model(host, draw, "mini_zombie", [0.07, 0.125, 0.14], 0.40, 0xFFFFFF);
            if has_v1 {
                let model = if v1_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(host, draw, model, [0.50, 0.125, 0.14], 0.40, v1_tint);
            }
            if get_i32(nbt, "golem").unwrap_or(0) != 0 {
                draw_mini_model(
                    host,
                    draw,
                    "mini_iron_golem",
                    [0.22, 0.125, 0.44],
                    0.52,
                    0xFFFFFF,
                );
            }
        }
        "incubadora" | "visor_bau" => {
            if has_v1 {
                let model = if v1_baby {
                    "mini_baby_villager"
                } else {
                    "mini_villager"
                };
                draw_mini_model(host, draw, model, [0.22, 0.125, 0.22], 0.54, v1_tint);
            }
        }
        _ => {}
    }

    draw.pop();
}
