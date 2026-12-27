//! All 8 Aldeões Lite block entities, container screens, slot rules, and server ticking.

use crate::nbt::{
    VANILLA_ARMOR_KEYS, apply_cure_bonus, build_villager_item, decode_stack_full,
    encode_stack_full, extract_villager_nbt, get_compound, get_i32, get_list, get_str, get_u64,
    is_villager_item, is_weakness_potion, item_stack_of, offer_result_stack, parse_villager_state,
    write_villager_state,
};
use crate::render::{build_update_tag, submit_cabinet};
use crate::trader_ui::{BalcaoSnapshot, apply_balcao_snapshot_local, encode_balcao_snapshot};
use crate::world_store;
use aldeoes_lite_core::{
    AUTO_BALCAO_COOLDOWN, AUTO_BALCAO_MAX_RESTOCK, AUTO_BALCAO_MIN_RESTOCK, BABY_START_AGE,
    BREEDING_TIME, PURIFIER_CONVERT_TIME, PURIFIER_CURE_TIME, PURIFIER_FINALIZE_TIME,
    PURIFIER_ZOMBIFY_TIME, FARM_SPEED, GOLEM_KILL_TIME, GOLEM_SPAWN_TIME, INCUBATOR_EJECT_AGE,
    INCUBATOR_SPEED, SplitMix64, BALCAO_MAX_RESTOCK, BALCAO_MIN_RESTOCK, AMBIENT_INTERVAL,
    AMBIENT_DENOM, advance_age, apply_trade_xp, armor_slot_for_item,
    biome_to_villager_type, can_afford_trade, container_for_block, crop_for_seed,
    plan_breed_food_consumption, restock_offers, roll_iron_golem_drops, villager_food_value,
    workstation_for_block,
};
use mod_api::{
    BlockEntityPart, BlockEntityRef, BlockEntitySubmitEvent, BlockEntityTickEvent,
    BlockEntityTickReply, BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockPart,
    ClientHost, Compound, DrawContext, Hand, Host, HostTransaction, InteractionResult, ItemStack,
    LevelRandomHost, LevelRef, MenuButtonEvent, MenuContainer, MenuPart, MenuSlotPickupEvent,
    MenuSlotRulesEvent, ParticleKey, ParticleOptions, PayloadBytes, PayloadId,
    PreRemoveSideEffectsEvent, Screen, ScreenClickEvent, ScreenDrawEvent, ScreenEvent, ServerHost,
    SoundSource, Tag, Text, UseItemOnEvent, UseWithoutItemEvent,
};
use std::sync::Mutex;

pub const SYNC_PAYLOAD_ID: &str = "aldeoes_lite:sync_balcao";

pub struct CabinetBlockPart;
pub struct CabinetMenu;

static RNG_SEED: Mutex<u64> = Mutex::new(0x5EED_E451_711A_6E25);
static HEART_PARTICLE: Mutex<Option<ParticleKey>> = Mutex::new(None);

pub fn set_heart_particle_key(key: ParticleKey) {
    *HEART_PARTICLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(key);
}

pub fn next_rng() -> SplitMix64 {
    let mut g = RNG_SEED.lock().unwrap_or_else(|e| e.into_inner());
    *g = g.wrapping_add(0x9E37_79B9_7F4A_7C15);
    SplitMix64::new(*g)
}

fn bare_id(id: &str) -> &str {
    id.strip_prefix("aldeoes_lite:").unwrap_or(id)
}

pub fn play_sound_at(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], sound: &str) {
    let _ = level.play_sound(
        host,
        sound,
        [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5],
        SoundSource::Blocks,
        1.0,
        1.0,
    );
}

fn play_random_villager_sound(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    game_time: u64,
    sound: &str,
) {
    if game_time % AMBIENT_INTERVAL == 0 {
        let mut rng = next_rng();
        if rng.chance(1, AMBIENT_DENOM) {
            play_sound_at(host, level, pos, sound);
        }
    }
}

fn try_insert_range(
    host: &dyn Host,
    items: &mut [Option<ItemStack>],
    start: usize,
    len: usize,
    incoming: ItemStack,
) -> bool {
    let end = (start + len).min(items.len());
    let mut remaining = incoming;
    let max_stack = host.max_stack_size(remaining.item()).unwrap_or(64);
    for slot in &mut items[start..end] {
        if let Some(existing) = slot {
            if existing.is_stackable_with(&remaining) && existing.count() < max_stack {
                let space = max_stack - existing.count();
                let take = remaining.count().min(space);
                let _ = existing.grow(take);
                match remaining.shrink(take) {
                    Some(rem) => remaining = rem,
                    None => return true,
                }
            }
        }
    }
    for slot in &mut items[start..end] {
        if slot.is_none() {
            *slot = Some(remaining);
            return true;
        }
    }
    false
}

fn can_fit_in_range(
    host: &dyn Host,
    items: &[Option<ItemStack>],
    start: usize,
    len: usize,
    incoming: &ItemStack,
) -> bool {
    let end = (start + len).min(items.len());
    let max_stack = host.max_stack_size(incoming.item()).unwrap_or(64);
    let mut need = incoming.count();
    for slot in &items[start..end] {
        match slot {
            None => return true,
            Some(ex) if ex.is_stackable_with(incoming) && ex.count() < max_stack => {
                need = need.saturating_sub(max_stack - ex.count());
                if need == 0 {
                    return true;
                }
            }
            _ => {}
        }
    }
    need == 0
}

fn give_or_drop_to_player(
    host: &mut dyn ServerHost,
    player_uuid: u128,
    hand: Hand,
    held_empty: bool,
    stack: ItemStack,
) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    if held_empty && hand == Hand::Main {
        if let Some(slot) = player.selected_slot(host) {
            let _ = player.set_inventory_slot(host, slot as u32, Some(stack));
            return;
        }
    } else if held_empty && hand == Hand::Off {
        let _ = player.set_inventory_slot(host, 40, Some(stack));
        return;
    }
    let _ = player.give_stack(host, stack);
}

fn consume_one_held(host: &mut dyn ServerHost, player_uuid: u128, hand: Hand) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    if player.has_infinite_materials(host) == Some(true) {
        return;
    }
    let slot_idx = if hand == Hand::Off {
        Some(40u32)
    } else {
        player.selected_slot(host).map(|s| s as u32)
    };
    let Some(idx) = slot_idx else { return };
    if let Some(inv) = player.inventory_slots(host) {
        if let Some((_, stack)) = inv.into_iter().find(|(i, _)| *i == idx) {
            let _ = player.set_inventory_slot(host, idx, stack.shrink(1));
        }
    }
}

fn fix_profession_for_workstation(nbt: &mut Compound, ws_block: &str) {
    let Some(spec) = workstation_for_block(ws_block) else {
        return;
    };
    let Some(Tag::Compound(v_nbt)) = nbt.get(&"Villager".into()) else {
        return;
    };
    let mut state = parse_villager_state(v_nbt);
    if state.xp <= 0 && state.profession != "minecraft:nitwit" && state.profession != spec.profession {
        state.profession = spec.profession.to_string();
        state.offers.clear();
        if !state.is_baby() {
            let mut rng = next_rng();
            state.ensure_offers(&mut rng);
        }
        let updated = write_villager_state(v_nbt, &state);
        nbt.insert("Villager".into(), Tag::Compound(updated));
    }
}

pub fn build_balcao_snapshot(pos: [i32; 3], v_nbt: &Compound) -> BalcaoSnapshot {
    let mut state = parse_villager_state(v_nbt);
    if state.offers.is_empty() && state.has_job() && !state.is_baby() {
        let mut rng = next_rng();
        state.ensure_offers(&mut rng);
    }
    BalcaoSnapshot {
        pos,
        profession: state.profession.clone(),
        villager_type: state.villager_type.clone(),
        level: state.level,
        xp: state.xp,
        cured_count: state.cured_count,
        reputation: state.reputation,
        can_cycle: state.can_cycle_trades(),
        offers: state.offers,
        selected: 0,
        scroll: 0,
    }
}

pub fn send_balcao_sync(
    host: &mut dyn ServerHost,
    player_uuid: u128,
    pos: [i32; 3],
    v_nbt: &Compound,
) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let snap = build_balcao_snapshot(pos, v_nbt);
    let bytes = encode_balcao_snapshot(&snap);
    let sent = player
        .send_payload(host, &PayloadId(SYNC_PAYLOAD_ID.to_string()), PayloadBytes(bytes))
        .is_ok();
    if !sent {
        // Integrated singleplayer shares this WASM instance between server & client.
        apply_balcao_snapshot_local(snap);
    }
}

fn save_viewer_slots_into_nbt(
    host: &dyn Host,
    items: &[Option<ItemStack>],
    v_nbt: &Compound,
) -> Compound {
    let mut out = v_nbt.clone();
    let mut inv_list = Vec::new();
    for i in 0..8 {
        if let Some(Some(st)) = items.get(i) {
            let mut c = encode_stack_full(host, st);
            c.insert("Slot".into(), Tag::Byte(i as i8));
            inv_list.push(Tag::Compound(c));
        }
    }
    out.insert("Inventory".into(), Tag::List(inv_list));

    // Write directly to vanilla `equipment` compound (preserving mainhand/offhand/body/saddle).
    let mut eq = get_compound(&out, "equipment").cloned().unwrap_or_default();
    for (i, slot_name) in VANILLA_ARMOR_KEYS.iter().enumerate() {
        let slot_idx = 8 + i;
        if let Some(Some(st)) = items.get(slot_idx) {
            eq.insert((*slot_name).into(), Tag::Compound(encode_stack_full(host, st)));
        } else {
            eq.remove(&(*slot_name).into());
        }
    }
    if eq.is_empty() {
        out.remove(&"equipment".into());
    } else {
        out.insert("equipment".into(), Tag::Compound(eq));
    }
    out.remove(&"LegacyArmor".into());
    out
}

fn load_viewer_slots_from_nbt(
    host: &dyn Host,
    items: &mut [Option<ItemStack>],
    v_nbt: &Compound,
) {
    for s in items.iter_mut() {
        *s = None;
    }
    if let Some(inv_list) = get_list(v_nbt, "Inventory") {
        for (idx, tag) in inv_list.iter().enumerate() {
            if let Tag::Compound(c) = tag {
                let slot = get_i32(c, "Slot").unwrap_or(idx as i32) as usize;
                if slot < 8 {
                    items[slot] = decode_stack_full(host, c);
                }
            }
        }
    }
    if let Some(eq) = get_compound(v_nbt, "equipment") {
        for (idx, slot_name) in VANILLA_ARMOR_KEYS.iter().enumerate() {
            if let Some(c) = get_compound(eq, slot_name) {
                items[8 + idx] = decode_stack_full(host, c);
            }
        }
    } else if let Some(armor_list) = get_list(v_nbt, "LegacyArmor") {
        for (idx, tag) in armor_list.iter().take(4).enumerate() {
            if let Tag::Compound(c) = tag {
                items[8 + idx] = decode_stack_full(host, c);
            }
        }
    }
}

fn load_viewer_slots_into_be(host: &mut dyn ServerHost, be: BlockEntityRef, v_nbt: &Compound) {
    let mut slots: Vec<Option<ItemStack>> = vec![None; 12];
    load_viewer_slots_from_nbt(host, &mut slots, v_nbt);
    let _ = host.transaction(|host, tx| {
        for (i, st) in slots.into_iter().enumerate() {
            let _ = be.set_item_slot(host, tx, i as u32, st);
        }
        Ok::<(), ()>(())
    });
}

fn flush_and_clear_viewer_be(
    host: &mut dyn ServerHost,
    be: BlockEntityRef,
    v_nbt: &Compound,
    had_pending_init: bool,
) -> Compound {
    let updated = if had_pending_init {
        v_nbt.clone()
    } else {
        let mut live: Vec<Option<ItemStack>> = Vec::with_capacity(12);
        for i in 0..12 {
            live.push(be.item_slot(host, i as u32).ok().flatten());
        }
        save_viewer_slots_into_nbt(host, &live, v_nbt)
    };
    let _ = host.transaction(|host, tx| {
        for i in 0..12 {
            let _ = be.set_item_slot(host, tx, i as u32, None);
        }
        Ok::<(), ()>(())
    });
    updated
}

fn stacks_equal_for_preview(host: &dyn Host, a: &Option<ItemStack>, b: &Option<ItemStack>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(sa), Some(sb)) => {
            sa.count() == sb.count()
                && sa.item().id(host) == sb.item().id(host)
                && sa.components().map(|c| c.as_nbt()) == sb.components().map(|c| c.as_nbt())
        }
        _ => false,
    }
}

fn screen_for_block(block_id: &str) -> Screen {
    let bare = bare_id(block_id);
    match bare {
        "horta" | "forja_ferro" => {
            let mut slots = Vec::with_capacity(4);
            for i in 0..4 {
                slots.push(Some([52.0 + (i as f32) * 18.0, 20.0]));
            }
            Screen {
                width: 176.0,
                height: 133.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 51.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        "bercario" | "purificador" | "incubadora" => {
            let mut slots = Vec::with_capacity(8);
            for i in 0..4 {
                slots.push(Some([52.0 + (i as f32) * 18.0, 20.0]));
            }
            for i in 0..4 {
                slots.push(Some([52.0 + (i as f32) * 18.0, 51.0]));
            }
            Screen {
                width: 176.0,
                height: 164.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 82.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        "auto_balcao" => {
            let mut slots = Vec::with_capacity(11);
            slots.push(Some([36.0, 21.0]));
            slots.push(Some([62.0, 21.0]));
            slots.push(Some([120.0, 22.0]));
            for i in 0..4 {
                slots.push(Some([53.0 + (i as f32) * 18.0, 57.0]));
            }
            for i in 0..4 {
                slots.push(Some([53.0 + (i as f32) * 18.0, 88.0]));
            }
            Screen {
                width: 176.0,
                height: 202.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 120.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        "visor_bau" => {
            let mut slots = Vec::with_capacity(12);
            for i in 0..4 {
                slots.push(Some([52.0 + (i as f32) * 18.0, 20.0]));
            }
            for i in 0..4 {
                slots.push(Some([52.0 + (i as f32) * 18.0, 38.0]));
            }
            for i in 0..4 {
                slots.push(Some([52.0 + (i as f32) * 18.0, 69.0]));
            }
            Screen {
                width: 176.0,
                height: 182.0,
                slots,
                inventory_x: 8.0,
                inventory_y: 100.0,
                own_labels: false,
                own_background: false,
                recipe_book: None,
                recipe_book_toggle: None,
            }
        }
        _ => Screen {
            width: 176.0,
            height: 166.0,
            slots: Vec::new(),
            inventory_x: 8.0,
            inventory_y: 84.0,
            own_labels: false,
            own_background: false,
            recipe_book: None,
            recipe_book_toggle: None,
        },
    }
}

fn interact_cabinet(
    host: &mut dyn ServerHost,
    player_uuid: u128,
    pos: [i32; 3],
    hand: Hand,
    held: Option<ItemStack>,
) -> Option<InteractionResult> {
    let held_empty = held.is_none();
    let held_is_villager = held.as_ref().is_some_and(|s| is_villager_item(host, s));
    let open_container = || {
        if held_empty {
            None
        } else {
            Some(InteractionResult::TryWithEmptyHand)
        }
    };

    let Some(player) = host.player(player_uuid) else {
        return Some(InteractionResult::Pass);
    };
    let Some(level) = player.level(host) else {
        return Some(InteractionResult::Pass);
    };
    let Some(be) = host.block_entity(level, pos) else {
        return Some(InteractionResult::Pass);
    };
    let block_id = level.block(host, pos).map(|b| b.id(host)).unwrap_or_default();
    let bare = bare_id(&block_id);
    let dim = player
        .dimension(host)
        .map(|d| d.to_string())
        .unwrap_or_else(|| "minecraft:overworld".to_string());
    let mut nbt = be.data(host).unwrap_or_default();
    let sneaking = player.entity().is_shift_key_down(host).unwrap_or(false);

    match bare {
        "balcao" | "auto_balcao" => {
            let has_v = nbt.contains_key(&"Villager".into());
            let has_ws = get_str(&nbt, "Workstation").is_some();

            if !has_v && held_is_villager {
                let v_nbt = extract_villager_nbt(held.as_ref().unwrap());
                nbt.insert("Villager".into(), Tag::Compound(v_nbt));
                if let Some(ws) = get_str(&nbt, "Workstation") {
                    fix_profession_for_workstation(&mut nbt, &ws);
                }
                let _ = be.merge_data(host, nbt.clone());
                world_store::record_from_nbt(&dim, pos, bare, &nbt);
                consume_one_held(host, player_uuid, hand);
                play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                host.block_entity_sync(pos);
                return Some(InteractionResult::Success);
            }
            if !has_ws {
                if let Some(ref st) = held {
                    let sid = st.item().id(host);
                    if let Some(spec) = workstation_for_block(&sid) {
                        nbt.insert("Workstation".into(), Tag::String(spec.block_id.into()));
                        fix_profession_for_workstation(&mut nbt, spec.block_id);
                        let _ = be.merge_data(host, nbt.clone());
                        world_store::record_from_nbt(&dim, pos, bare, &nbt);
                        consume_one_held(host, player_uuid, hand);
                        play_sound_at(host, level, pos, spec.work_sound);
                        host.block_entity_sync(pos);
                        return Some(InteractionResult::Success);
                    }
                }
            }
            if sneaking && has_v {
                if let Some(Tag::Compound(v_nbt)) = nbt.remove(&"Villager".into()) {
                    if let Some(item) = build_villager_item(host, &v_nbt) {
                        let _ = be.replace_data(host, nbt.clone());
                        world_store::record_from_nbt(&dim, pos, bare, &nbt);
                        give_or_drop_to_player(host, player_uuid, hand, held_empty, item);
                        play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                        host.block_entity_sync(pos);
                    }
                }
                return Some(InteractionResult::Success);
            }
            if sneaking && has_ws {
                if let Some(ws) = get_str(&nbt, "Workstation") {
                    nbt.remove(&"Workstation".into());
                    let _ = be.replace_data(host, nbt.clone());
                    world_store::record_from_nbt(&dim, pos, bare, &nbt);
                    if let Some(ws_item) = item_stack_of(host, &ws, 1) {
                        give_or_drop_to_player(host, player_uuid, hand, held_empty, ws_item);
                    }
                    play_sound_at(host, level, pos, "minecraft:entity.villager.no");
                    host.block_entity_sync(pos);
                }
                return Some(InteractionResult::Success);
            }
            if bare == "balcao" {
                if let Some(Tag::Compound(v_nbt)) = nbt.get(&"Villager".into()).cloned() {
                    if let Some(ws) = get_str(&nbt, "Workstation") {
                        fix_profession_for_workstation(&mut nbt, &ws);
                    }
                    let latest_v = get_compound(&nbt, "Villager").cloned().unwrap_or(v_nbt);
                    let mut state = parse_villager_state(&latest_v);
                    if !state.is_baby() && state.has_job() {
                        if state.offers.is_empty() {
                            let mut rng = next_rng();
                            state.ensure_offers(&mut rng);
                            let updated = write_villager_state(&latest_v, &state);
                            nbt.insert("Villager".into(), Tag::Compound(updated.clone()));
                            let _ = be.merge_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            host.block_entity_sync(pos);
                            send_balcao_sync(host, player_uuid, pos, &updated);
                        } else {
                            send_balcao_sync(host, player_uuid, pos, &latest_v);
                        }
                        return Some(InteractionResult::Success);
                    } else if !state.has_job() {
                        let _ = player.tell(
                            host,
                            Text::literal("Coloque uma bancada de trabalho no Balcão para definir a profissão do aldeão."),
                        );
                    }
                }
                return Some(InteractionResult::Success);
            }
            open_container()
        }
            "horta" => {
                let has_v = nbt.contains_key(&"Villager".into());
                let has_crop = get_str(&nbt, "Crop").is_some();
                if !has_v && held_is_villager {
                    let v_nbt = extract_villager_nbt(held.as_ref().unwrap());
                    let mut st = parse_villager_state(&v_nbt);
                    if st.xp <= 0 && st.profession != "minecraft:nitwit" {
                        st.profession = "minecraft:farmer".to_string();
                    }
                    nbt.insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &st)));
                    let _ = be.merge_data(host, nbt.clone());
                    world_store::record_from_nbt(&dim, pos, bare, &nbt);
                    consume_one_held(host, player_uuid, hand);
                    play_sound_at(host, level, pos, "minecraft:entity.villager.yes");
                    host.block_entity_sync(pos);
                    return Some(InteractionResult::Success);
                }
                if !has_crop {
                    if let Some(ref st) = held {
                        let sid = st.item().id(host);
                        if crop_for_seed(&sid).is_some() {
                            nbt.insert("Crop".into(), Tag::String(sid.as_str().into()));
                            nbt.insert("CropAge".into(), Tag::Int(0));
                            let _ = be.merge_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            consume_one_held(host, player_uuid, hand);
                            play_sound_at(host, level, pos, "minecraft:item.crop.plant");
                            host.block_entity_sync(pos);
                            return Some(InteractionResult::Success);
                        }
                    }
                }
                if sneaking && has_crop {
                    if let Some(crop_id) = get_str(&nbt, "Crop") {
                        nbt.remove(&"Crop".into());
                        nbt.remove(&"CropAge".into());
                        let _ = be.replace_data(host, nbt.clone());
                        world_store::record_from_nbt(&dim, pos, bare, &nbt);
                        if let Some(seed_item) = item_stack_of(host, &crop_id, 1) {
                            give_or_drop_to_player(host, player_uuid, hand, held_empty, seed_item);
                        }
                        play_sound_at(host, level, pos, "minecraft:entity.villager.no");
                        host.block_entity_sync(pos);
                    }
                    return Some(InteractionResult::Success);
                }
                if sneaking && has_v {
                    if let Some(Tag::Compound(v_nbt)) = nbt.remove(&"Villager".into()) {
                        if let Some(item) = build_villager_item(host, &v_nbt) {
                            let _ = be.replace_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            give_or_drop_to_player(host, player_uuid, hand, held_empty, item);
                            play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                            host.block_entity_sync(pos);
                        }
                    }
                    return Some(InteractionResult::Success);
                }
            open_container()
            }
            "bercario" => {
                let has_v1 = nbt.contains_key(&"Villager1".into());
                let has_v2 = nbt.contains_key(&"Villager2".into());
                if !has_v1 && held_is_villager {
                    let v_nbt = extract_villager_nbt(held.as_ref().unwrap());
                    nbt.insert("Villager1".into(), Tag::Compound(v_nbt));
                    let _ = be.merge_data(host, nbt.clone());
                    world_store::record_from_nbt(&dim, pos, bare, &nbt);
                    consume_one_held(host, player_uuid, hand);
                    play_sound_at(host, level, pos, "minecraft:entity.villager.yes");
                    host.block_entity_sync(pos);
                    return Some(InteractionResult::Success);
                }
                if !has_v2 && held_is_villager {
                    let v_nbt = extract_villager_nbt(held.as_ref().unwrap());
                    nbt.insert("Villager2".into(), Tag::Compound(v_nbt));
                    let _ = be.merge_data(host, nbt.clone());
                    world_store::record_from_nbt(&dim, pos, bare, &nbt);
                    consume_one_held(host, player_uuid, hand);
                    play_sound_at(host, level, pos, "minecraft:entity.villager.yes");
                    host.block_entity_sync(pos);
                    return Some(InteractionResult::Success);
                }
                if sneaking && has_v2 {
                    if let Some(Tag::Compound(v_nbt)) = nbt.remove(&"Villager2".into()) {
                        if let Some(item) = build_villager_item(host, &v_nbt) {
                            let _ = be.replace_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            give_or_drop_to_player(host, player_uuid, hand, held_empty, item);
                            play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                            host.block_entity_sync(pos);
                        }
                    }
                    return Some(InteractionResult::Success);
                }
                if sneaking && has_v1 {
                    if let Some(Tag::Compound(v_nbt)) = nbt.remove(&"Villager1".into()) {
                        if let Some(item) = build_villager_item(host, &v_nbt) {
                            let _ = be.replace_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            give_or_drop_to_player(host, player_uuid, hand, held_empty, item);
                            play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                            host.block_entity_sync(pos);
                        }
                    }
                    return Some(InteractionResult::Success);
                }
            open_container()
            }
            "forja_ferro" => {
                let has_v = nbt.contains_key(&"Villager".into());
                if !has_v && held_is_villager {
                    let v_nbt = extract_villager_nbt(held.as_ref().unwrap());
                    nbt.insert("Villager".into(), Tag::Compound(v_nbt));
                    let _ = be.merge_data(host, nbt.clone());
                    world_store::record_from_nbt(&dim, pos, bare, &nbt);
                    consume_one_held(host, player_uuid, hand);
                    play_sound_at(host, level, pos, "minecraft:entity.villager.no");
                    host.block_entity_sync(pos);
                    return Some(InteractionResult::Success);
                }
                if sneaking && has_v {
                    if let Some(Tag::Compound(v_nbt)) = nbt.remove(&"Villager".into()) {
                        if let Some(item) = build_villager_item(host, &v_nbt) {
                            let _ = be.replace_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            give_or_drop_to_player(host, player_uuid, hand, held_empty, item);
                            play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                            host.block_entity_sync(pos);
                        }
                    }
                    return Some(InteractionResult::Success);
                }
            open_container()
            }
            "purificador" | "incubadora" => open_container(),
            "visor_bau" => {
                let has_v = nbt.contains_key(&"Villager".into());
                if !has_v && held_is_villager {
                    let v_nbt = extract_villager_nbt(held.as_ref().unwrap());
                    nbt.insert("Villager".into(), Tag::Compound(v_nbt.clone()));
                    nbt.remove(&"ViewerInit".into());
                    let _ = be.merge_data(host, nbt.clone());
                    load_viewer_slots_into_be(host, be, &v_nbt);
                    world_store::record_from_nbt(&dim, pos, bare, &nbt);
                    consume_one_held(host, player_uuid, hand);
                    play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                    host.block_entity_sync(pos);
                    return Some(InteractionResult::Success);
                }
                if sneaking && has_v {
                    let had_pending_init = get_i32(&nbt, "ViewerInit").unwrap_or(0) != 0;
                    if let Some(Tag::Compound(v_nbt)) = nbt.remove(&"Villager".into()) {
                        nbt.remove(&"ViewerInit".into());
                        // Flush live container slots (0..12) into Villager NBT & clear slots atomically.
                        let flushed = flush_and_clear_viewer_be(host, be, &v_nbt, had_pending_init);
                        if let Some(item) = build_villager_item(host, &flushed) {
                            let _ = be.replace_data(host, nbt.clone());
                            world_store::record_from_nbt(&dim, pos, bare, &nbt);
                            give_or_drop_to_player(host, player_uuid, hand, held_empty, item);
                            play_sound_at(host, level, pos, "minecraft:entity.villager.celebrate");
                            host.block_entity_sync(pos);
                        }
                    }
                    return Some(InteractionResult::Success);
                }
                if has_v {
                    return open_container();
                }
                Some(InteractionResult::Success)
            }
            _ => Some(InteractionResult::Pass),
        }
    }

#[mod_api::horizon_part]
impl BlockPart for CabinetBlockPart {
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        interact_cabinet(
            host,
            event.click.player,
            event.click.pos,
            event.click.hand,
            event.click.stack.cloned(),
        )
    }

    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        interact_cabinet(host, event.click.player, event.click.pos, event.click.hand, None)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for CabinetBlockPart {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let block_id = get_str(&event.entity.nbt, "_bid")
            .unwrap_or_else(|| event.entity.id().to_string());
        Some(build_update_tag(&event.entity.nbt, &block_id))
    }

    fn block_entity_submit(
        &self,
        host: &dyn ClientHost,
        event: &mut BlockEntitySubmitEvent<'_>,
    ) {
        submit_cabinet(host, event);
    }

    fn pre_remove_side_effects(
        &self,
        _level: &mut dyn LevelRandomHost,
        _event: &mut PreRemoveSideEffectsEvent<'_>,
    ) {
        // Villagers, workstation, and crop are preserved inside the dropped block item via
        // `Hooks::block_drops` (`minecraft:block_entity_data`), via `Hooks::block_drops`.
    }

    fn screen(&self, _: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(screen_for_block(event.block))
    }

    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        let tr = |key: &str, fb: &str| host.translate(key).unwrap_or_else(|| fb.to_string());
        let ox = event.origin[0];
        let oy = event.origin[1];
        let draw: &mut dyn DrawContext = event.draw;
        let bare = bare_id(event.block);
        match bare {
            "horta" | "forja_ferro" => {
                let lbl = tr("gui.aldeoes_lite.output_items", "Output");
                draw.text(&lbl, [ox + 52.0, oy + 9.0], 0xFF40_4040, false);
            }
            "bercario" => {
                let food = tr("gui.aldeoes_lite.food_items", "Food Items");
                let out = tr("gui.aldeoes_lite.output_items", "Output");
                draw.text(&food, [ox + 52.0, oy + 9.0], 0xFF40_4040, false);
                draw.text(&out, [ox + 52.0, oy + 40.0], 0xFF40_4040, false);
            }
            "purificador" | "incubadora" => {
                let inp = tr("gui.aldeoes_lite.input_villagers", "Villager Input");
                let out = tr("gui.aldeoes_lite.output_villagers", "Villager Output");
                draw.text(&inp, [ox + 52.0, oy + 9.0], 0xFF40_4040, false);
                draw.text(&out, [ox + 52.0, oy + 40.0], 0xFF40_4040, false);
            }
            "auto_balcao" => {
                if event.data.first().copied() == Some(1) {
                    draw.text("✕", [ox + 92.0, oy + 25.0], 0xFFFF_4444, false);
                } else {
                    draw.text("→", [ox + 92.0, oy + 25.0], 0xFF40_4040, false);
                }
                let inp = tr("gui.aldeoes_lite.input", "Input Items");
                let out = tr("gui.aldeoes_lite.output", "Output Items");
                draw.text(&inp, [ox + 53.0, oy + 46.0], 0xFF40_4040, false);
                draw.text(&out, [ox + 53.0, oy + 77.0], 0xFF40_4040, false);
                if !draw.sprite(
                    "aldeoes_lite:gui/container/arrow_button",
                    [0.0, 0.0, 14.0, 16.0],
                    [ox + 16.0, oy + 21.0, 14.0, 16.0],
                    None,
                ) {
                    draw.fill([ox + 16.0, oy + 21.0, 14.0, 16.0], 0xFF5A_5A60);
                }
                draw.text("<", [ox + 20.0, oy + 25.0], 0xFFFF_FFFF, false);
                if !draw.sprite(
                    "aldeoes_lite:gui/container/arrow_button",
                    [0.0, 0.0, 14.0, 16.0],
                    [ox + 144.0, oy + 21.0, 14.0, 16.0],
                    None,
                ) {
                    draw.fill([ox + 144.0, oy + 21.0, 14.0, 16.0], 0xFF5A_5A60);
                }
                draw.text(">", [ox + 148.0, oy + 25.0], 0xFFFF_FFFF, false);
            }
            "visor_bau" => {
                let inv = tr("gui.aldeoes_lite.villager_inventory", "Villager Inventory");
                let eq = tr("gui.aldeoes_lite.villager_equipment", "Villager Equipment");
                draw.text(&inv, [ox + 52.0, oy + 9.0], 0xFF40_4040, false);
                draw.text(&eq, [ox + 52.0, oy + 58.0], 0xFF40_4040, false);
            }
            _ => {}
        }
    }

    fn screen_click(&self, _: &dyn ClientHost, event: &mut ScreenClickEvent<'_>) -> Option<i32> {
        if bare_id(event.block) != "auto_balcao" || event.right {
            return None;
        }
        let [x, y] = event.at;
        if (16.0..30.0).contains(&x) && (21.0..37.0).contains(&y) {
            Some(0)
        } else if (144.0..158.0).contains(&x) && (21.0..37.0).contains(&y) {
            Some(1)
        } else {
            None
        }
    }

    fn menu_button(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        let delta = match event.context.id {
            0 => -1,
            1 => 1,
            _ => return,
        };
        let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() else {
            return;
        };
        let mut state = parse_villager_state(&v_nbt);
        if state.has_job() && !state.is_baby() && state.offers.is_empty() {
            let mut rng = next_rng();
            state.ensure_offers(&mut rng);
        }
        let count = state.offers.len() as i32;
        if count <= 0 {
            return;
        }
        let cur = get_i32(&event.entity.nbt, "Trade").unwrap_or(0);
        let next = (cur + delta).rem_euclid(count);
        event.entity.nbt.insert("Trade".into(), Tag::Int(next));
        event
            .entity
            .nbt
            .insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &state)));
        let _ = refresh_auto_balcao_preview(host, &mut event.entity, state.offers.get(next as usize));
    }

    fn block_entity_tick(
        &self,
        host: &mut dyn ServerHost,
        event: &mut BlockEntityTickEvent<'_>,
    ) {
        let Some(level) = host
            .levels()
            .list_levels()
            .into_iter()
            .find(|lvl| lvl.in_place(host))
            .or_else(|| host.levels().list_levels().into_iter().next())
        else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let Some(block_id) = level.block(host, event.pos).map(|b| b.id(host)) else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let bare = bare_id(&block_id).to_string();
        let dim = host.dimension();
        let mut dirty = false;
        if get_str(&event.entity.nbt, "_bid").as_deref() != Some(bare.as_str()) {
            event
                .entity
                .nbt
                .insert("_bid".into(), Tag::String(bare.as_str().into()));
            dirty = true;
        }
        let game_time = level
            .game_time(host)
            .map(|t| t.max(0) as u64)
            .unwrap_or_else(world_store::world_tick);

        let machine_dirty = match bare.as_str() {
            "balcao" => tick_balcao(host, level, event, game_time),
            "auto_balcao" => tick_auto_balcao(host, level, event, game_time),
            "horta" => tick_horta(host, level, event, game_time),
            "bercario" => tick_bercario(host, level, event, game_time),
            "purificador" => tick_purificador(host, level, event, game_time),
            "forja_ferro" => tick_forja_ferro(host, level, event, game_time),
            "incubadora" => tick_incubadora(host, level, event, game_time),
            "visor_bau" => tick_visor_bau(host, level, event, game_time),
            _ => false,
        };
        dirty |= machine_dirty;

        if dirty || !world_store::is_tracked(dim, event.pos) {
            world_store::record_from_nbt(dim, event.pos, &bare, &event.entity.nbt);
        }
        if !dirty {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

fn tick_balcao(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() else {
        return false;
    };
    let mut state = parse_villager_state(&v_nbt);
    let prev_age = state.age;
    let mut sync_needed = advance_age(&mut state.age, 1);
    let mut dirty = state.age != prev_age;
    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");

    let next_restock = get_u64(&event.entity.nbt, "NextRestock").unwrap_or(BALCAO_MIN_RESTOCK);
    let last_restock = get_u64(&event.entity.nbt, "LastRestock").unwrap_or(0);
    if game_time.saturating_sub(last_restock) > next_restock {
        if let Some(ws) = get_str(&event.entity.nbt, "Workstation") {
            if let Some(spec) = workstation_for_block(&ws) {
                if state.profession == spec.profession && !state.offers.is_empty() {
                    restock_offers(&mut state.offers);
                    let mut rng = next_rng();
                    let next = rng.gen_range_u64(BALCAO_MIN_RESTOCK, BALCAO_MAX_RESTOCK);
                    event.entity.nbt.insert("LastRestock".into(), Tag::Long(game_time as i64));
                    event.entity.nbt.insert("NextRestock".into(), Tag::Long(next as i64));
                    play_sound_at(host, level, event.pos, spec.work_sound);
                    sync_needed = true;
                    dirty = true;
                }
            }
        }
    }

    if dirty {
        event
            .entity
            .nbt
            .insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &state)));
    }
    if sync_needed {
        host.block_entity_sync(event.pos);
    }
    dirty
}

fn refresh_auto_balcao_preview(
    host: &dyn Host,
    entity: &mut mod_api::ModBlockEntityView<'_>,
    offer: Option<&aldeoes_lite_core::TradeOffer>,
) -> bool {
    let mut changed = false;
    if entity.data.is_empty() {
        entity.data.push(0);
        changed = true;
    }
    let (want0, want1, want2, want_flag) = if let Some(offer) = offer {
        let max_a = item_stack_of(host, &offer.cost_a_id, 1)
            .and_then(|s| host.max_stack_size(s.item()))
            .unwrap_or(64);
        let count_a = offer.auto_trader_cost_a(max_a);
        (
            item_stack_of(host, &offer.cost_a_id, count_a),
            offer
                .cost_b_id
                .as_deref()
                .and_then(|bid| item_stack_of(host, bid, offer.cost_b_count)),
            offer_result_stack(host, offer),
            if offer.is_out_of_stock() { 1 } else { 0 },
        )
    } else {
        (None, None, None, 0)
    };
    let wants = [want0, want1, want2];
    for (idx, want) in wants.into_iter().enumerate() {
        if let Some(slot) = entity.items.get_mut(idx) {
            if !stacks_equal_for_preview(host, slot, &want) {
                *slot = want;
                changed = true;
            }
        }
    }
    if entity.data[0] != want_flag {
        entity.data[0] = want_flag;
        changed = true;
    }
    changed
}

fn tick_auto_balcao(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() else {
        return refresh_auto_balcao_preview(host, &mut event.entity, None);
    };
    let mut state = parse_villager_state(&v_nbt);
    let mut rng = next_rng();
    let prev_age = state.age;
    let mut sync_needed = advance_age(&mut state.age, 1);
    let mut dirty = state.age != prev_age;

    if state.has_job() && !state.is_baby() && state.offers.is_empty() {
        state.ensure_offers(&mut rng);
        dirty = true;
    }

    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");

    let next_restock = get_u64(&event.entity.nbt, "NextRestock").unwrap_or(AUTO_BALCAO_MIN_RESTOCK);
    let last_restock = get_u64(&event.entity.nbt, "LastRestock").unwrap_or(0);
    if game_time.saturating_sub(last_restock) > next_restock {
        if let Some(ws) = get_str(&event.entity.nbt, "Workstation") {
            if let Some(spec) = workstation_for_block(&ws) {
                if state.profession == spec.profession && !state.offers.is_empty() {
                    restock_offers(&mut state.offers);
                    let next = rng.gen_range_u64(AUTO_BALCAO_MIN_RESTOCK, AUTO_BALCAO_MAX_RESTOCK);
                    event.entity.nbt.insert("LastRestock".into(), Tag::Long(game_time as i64));
                    event.entity.nbt.insert("NextRestock".into(), Tag::Long(next as i64));
                    play_sound_at(host, level, event.pos, spec.work_sound);
                    dirty = true;
                }
            }
        }
    }

    let mut trade_idx = get_i32(&event.entity.nbt, "Trade").unwrap_or(0).max(0) as usize;
    if !state.offers.is_empty() && trade_idx >= state.offers.len() {
        trade_idx = 0;
        event.entity.nbt.insert("Trade".into(), Tag::Int(0));
        dirty = true;
    }

    if let Some(offer) = state.offers.get(trade_idx).cloned() {
        let max_a = item_stack_of(host, &offer.cost_a_id, 1)
            .and_then(|s| host.max_stack_size(s.item()))
            .unwrap_or(64);
        let count_a = offer.auto_trader_cost_a(max_a);
        if game_time % AUTO_BALCAO_COOLDOWN == 0 && !offer.is_out_of_stock() {
            if let Some(result_stack) = offer_result_stack(host, &offer) {
                let have_a = count_item_in_range(host, &event.entity.items, 3, 4, &offer.cost_a_id);
                let have_b = match &offer.cost_b_id {
                    Some(bid) => count_item_in_range(host, &event.entity.items, 3, 4, bid),
                    None => u32::MAX,
                };
                let can_pay = can_afford_trade(
                    &offer.cost_a_id,
                    count_a,
                    have_a,
                    offer.cost_b_id.as_deref(),
                    offer.cost_b_count,
                    have_b,
                );
                if can_pay && can_fit_in_range(host, &event.entity.items, 7, 4, &result_stack) {
                    remove_item_in_range(host, &mut event.entity.items, 3, 4, &offer.cost_a_id, count_a);
                    if let Some(bid) = &offer.cost_b_id {
                        remove_item_in_range(host, &mut event.entity.items, 3, 4, bid, offer.cost_b_count);
                    }
                    try_insert_range(host, &mut event.entity.items, 7, 4, result_stack);
                    let xp_gain = offer.xp;
                    if let Some(o_mut) = state.offers.get_mut(trade_idx) {
                        o_mut.uses += 1;
                    }
                    if apply_trade_xp(&mut state, xp_gain, &mut rng) {
                        sync_needed = true;
                    }
                    dirty = true;
                }
            }
        }
    }

    if refresh_auto_balcao_preview(host, &mut event.entity, state.offers.get(trade_idx)) {
        dirty = true;
    }
    if dirty {
        event
            .entity
            .nbt
            .insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &state)));
    }
    if sync_needed {
        host.block_entity_sync(event.pos);
    }
    dirty
}

pub fn count_item_in_range(
    host: &dyn Host,
    items: &[Option<ItemStack>],
    start: usize,
    len: usize,
    target_id: &str,
) -> u32 {
    let end = (start + len).min(items.len());
    items[start..end]
        .iter()
        .filter_map(|s| s.as_ref())
        .filter(|s| s.item().id(host) == target_id)
        .map(|s| s.count())
        .sum()
}

pub fn remove_item_in_range(
    host: &dyn Host,
    items: &mut [Option<ItemStack>],
    start: usize,
    len: usize,
    target_id: &str,
    mut need: u32,
) {
    let end = (start + len).min(items.len());
    for slot in &mut items[start..end] {
        if need == 0 {
            break;
        }
        let matches = slot.as_ref().is_some_and(|s| s.item().id(host) == target_id);
        if matches {
            if let Some(st) = slot.take() {
                let take = need.min(st.count());
                need -= take;
                *slot = st.shrink(take);
            }
        }
    }
}

fn tick_horta(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let mut dirty = false;
    let mut sync_needed = false;
    let mut has_adult_farmer = false;

    if let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() {
        let mut st = parse_villager_state(&v_nbt);
        play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");
        let prev_age = st.age;
        if advance_age(&mut st.age, 1) {
            sync_needed = true;
        }
        has_adult_farmer = !st.is_baby() && st.profession == "minecraft:farmer";
        if st.age != prev_age {
            event
                .entity
                .nbt
                .insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &st)));
            dirty = true;
        }
    }

    if game_time % 20 == 0 {
        if let Some(seed_id) = get_str(&event.entity.nbt, "Crop") {
            if let Some(spec) = crop_for_seed(&seed_id) {
                let mut rng = next_rng();
                if rng.chance(1, FARM_SPEED as u64) {
                    let age = get_i32(&event.entity.nbt, "CropAge").unwrap_or(0);
                    if age >= spec.max_age {
                        if has_adult_farmer {
                            let produce_cnt = rng.gen_range_u32(spec.produce_min, spec.produce_max);
                            if let Some(st) = item_stack_of(host, spec.produce_id, produce_cnt) {
                                // Pause harvest when output is completely full instead of deleting crops.
                                if can_fit_in_range(host, &event.entity.items, 0, 4, &st) {
                                    try_insert_range(host, &mut event.entity.items, 0, 4, st);
                                    if spec.extra_seed_max > 0 {
                                        let seeds = rng.gen_range_u32(0, spec.extra_seed_max);
                                        if seeds > 0 {
                                            if let Some(seed_st) = item_stack_of(host, spec.seed_id, seeds) {
                                                try_insert_range(host, &mut event.entity.items, 0, 4, seed_st);
                                            }
                                        }
                                    }
                                    if let Some(bonus) = spec.bonus_id {
                                        if rng.chance(spec.bonus_chance_pct as u64, 100) {
                                            if let Some(b_st) = item_stack_of(host, bonus, 1) {
                                                try_insert_range(host, &mut event.entity.items, 0, 4, b_st);
                                            }
                                        }
                                    }
                                    event.entity.nbt.insert("CropAge".into(), Tag::Int(0));
                                    play_sound_at(host, level, event.pos, "minecraft:entity.villager.work_farmer");
                                    sync_needed = true;
                                    dirty = true;
                                }
                            }
                        }
                    } else {
                        event.entity.nbt.insert("CropAge".into(), Tag::Int(age + 1));
                        sync_needed = true;
                        dirty = true;
                    }
                }
            }
        }
    }

    if sync_needed {
        host.block_entity_sync(event.pos);
    }
    dirty
}

fn tick_bercario(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let mut dirty = false;
    let mut sync_needed = false;
    let mut adult1 = false;
    let mut adult2 = false;

    if let Some(v1) = get_compound(&event.entity.nbt, "Villager1").cloned() {
        let mut st = parse_villager_state(&v1);
        let prev_age = st.age;
        if advance_age(&mut st.age, 1) {
            sync_needed = true;
        }
        adult1 = !st.is_baby();
        if st.age != prev_age {
            event
                .entity
                .nbt
                .insert("Villager1".into(), Tag::Compound(write_villager_state(&v1, &st)));
            dirty = true;
        }
    }
    if let Some(v2) = get_compound(&event.entity.nbt, "Villager2").cloned() {
        let mut st = parse_villager_state(&v2);
        let prev_age = st.age;
        if advance_age(&mut st.age, 1) {
            sync_needed = true;
        }
        adult2 = !st.is_baby();
        if st.age != prev_age {
            event
                .entity
                .nbt
                .insert("Villager2".into(), Tag::Compound(write_villager_state(&v2, &st)));
            dirty = true;
        }
    }

    if adult1 || adult2 {
        play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");
    }

    if game_time % BREEDING_TIME == 0 && adult1 && adult2 {
        let slot_desc: Vec<(Option<String>, u32)> = (0..4)
            .map(|i| match event.entity.items.get(i).and_then(|s| s.as_ref()) {
                Some(st) => (Some(st.item().id(host)), st.count()),
                None => (None, 0),
            })
            .collect();
        let slot_refs: Vec<(Option<&str>, u32)> = slot_desc
            .iter()
            .map(|(id, c)| (id.as_deref(), *c))
            .collect();
        if let Some(plan) = plan_breed_food_consumption(&slot_refs) {
            let mut baby_nbt = Compound::new();
            let mut vd = Compound::new();
            let biome_id = level
                .biome_at(host, event.pos)
                .unwrap_or_else(|| "minecraft:plains".to_string());
            let vtype = biome_to_villager_type(&biome_id);
            vd.insert("profession".into(), Tag::String("minecraft:none".into()));
            vd.insert("level".into(), Tag::Int(1));
            vd.insert("type".into(), Tag::String(vtype.into()));
            baby_nbt.insert("VillagerData".into(), Tag::Compound(vd));
            baby_nbt.insert("Age".into(), Tag::Int(BABY_START_AGE));

            if let Some(baby_stack) = build_villager_item(host, &baby_nbt) {
                if can_fit_in_range(host, &event.entity.items, 4, 4, &baby_stack) {
                    for (idx, take) in plan {
                        if let Some(slot) = event.entity.items.get_mut(idx) {
                            *slot = slot.take().and_then(|s| s.shrink(take));
                        }
                    }
                    try_insert_range(host, &mut event.entity.items, 4, 4, baby_stack);
                    play_sound_at(host, level, event.pos, "minecraft:entity.villager.celebrate");
                    if let Some(heart_key) = *HEART_PARTICLE.lock().unwrap_or_else(|e| e.into_inner()) {
                        let opts = ParticleOptions::simple(heart_key);
                        let _ = level.send_particles(
                            host,
                            &opts,
                            None,
                            [
                                event.pos[0] as f64 + 0.5,
                                event.pos[1] as f64 + 1.0,
                                event.pos[2] as f64 + 0.5,
                            ],
                            [0.35, 0.35, 0.35],
                            0.0,
                            5,
                        );
                    }
                    dirty = true;
                }
            }
        }
    }

    if sync_needed {
        host.block_entity_sync(event.pos);
    }
    dirty
}

fn tick_purificador(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let has_v = event.entity.nbt.contains_key(&"Villager".into());
    let mut timer = get_i32(&event.entity.nbt, "Timer").unwrap_or(0) as u64;

    if !has_v && timer == 0 {
        let mut v_idx = None;
        let mut apple_idx = None;
        let mut pot_idx = None;
        for i in 0..4 {
            if let Some(st) = event.entity.items.get(i).and_then(|s| s.as_ref()) {
                if v_idx.is_none() && is_villager_item(host, st) {
                    v_idx = Some(i);
                } else if apple_idx.is_none() && st.item().id(host) == "minecraft:golden_apple" {
                    apple_idx = Some(i);
                } else if pot_idx.is_none() && is_weakness_potion(host, st) {
                    pot_idx = Some(i);
                }
            }
        }
        if let (Some(vi), Some(ai), Some(pi)) = (v_idx, apple_idx, pot_idx) {
            if let Some(vs) = event.entity.items[vi].clone() {
                let v_nbt = extract_villager_nbt(&vs);
                event.entity.items[vi] = vs.shrink(1);
                event.entity.items[ai] = event.entity.items[ai].take().and_then(|s| s.shrink(1));
                event.entity.items[pi] = event.entity.items[pi].take().and_then(|s| s.shrink(1));
                event.entity.nbt.insert("Villager".into(), Tag::Compound(v_nbt));
                event.entity.nbt.insert("Timer".into(), Tag::Int(1));
                host.block_entity_sync(event.pos);
                return true;
            }
        }
        return false;
    }

    if !has_v {
        if timer != 0 {
            event.entity.nbt.insert("Timer".into(), Tag::Int(0));
            return true;
        }
        return false;
    }

    if let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() {
        let mut st = parse_villager_state(&v_nbt);
        let prev_age = st.age;
        if advance_age(&mut st.age, 1) {
            host.block_entity_sync(event.pos);
        }
        if st.age != prev_age {
            event
                .entity
                .nbt
                .insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &st)));
        }
    }

    timer += 1;
    event.entity.nbt.insert("Timer".into(), Tag::Int(timer as i32));

    if timer == PURIFIER_ZOMBIFY_TIME {
        play_sound_at(host, level, event.pos, "minecraft:entity.zombie.infect");
        host.block_entity_sync(event.pos);
    } else if timer == PURIFIER_CURE_TIME {
        play_sound_at(host, level, event.pos, "minecraft:entity.zombie_villager.cure");
        host.block_entity_sync(event.pos);
    } else if timer == PURIFIER_CONVERT_TIME {
        play_sound_at(host, level, event.pos, "minecraft:entity.zombie_villager.converted");
        host.block_entity_sync(event.pos);
    } else if timer >= PURIFIER_FINALIZE_TIME {
        if let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() {
            let cured = apply_cure_bonus(&v_nbt);
            if let Some(item) = build_villager_item(host, &cured) {
                if can_fit_in_range(host, &event.entity.items, 4, 4, &item) {
                    try_insert_range(host, &mut event.entity.items, 4, 4, item);
                    event.entity.nbt.remove(&"Villager".into());
                    event.entity.nbt.insert("Timer".into(), Tag::Int(0));
                    host.block_entity_sync(event.pos);
                    return true;
                }
            }
        }
    }

    if timer < PURIFIER_ZOMBIFY_TIME || timer >= PURIFIER_CONVERT_TIME {
        play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");
    } else {
        play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.zombie_villager.ambient");
    }
    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.zombie.ambient");
    true
}

fn tick_forja_ferro(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() else {
        return false;
    };
    let mut st = parse_villager_state(&v_nbt);
    let prev_age = st.age;
    let mut sync_needed = advance_age(&mut st.age, 1);
    let mut dirty = st.age != prev_age;
    if dirty {
        event
            .entity
            .nbt
            .insert("Villager".into(), Tag::Compound(write_villager_state(&v_nbt, &st)));
    }

    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");
    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.zombie.ambient");

    let prev_timer = get_i32(&event.entity.nbt, "Timer").unwrap_or(0) as u64;
    let timer = prev_timer.saturating_add(1).min(GOLEM_KILL_TIME);
    if timer != prev_timer {
        event.entity.nbt.insert("Timer".into(), Tag::Int(timer as i32));
        dirty = true;
    }

    if timer == GOLEM_SPAWN_TIME && prev_timer < GOLEM_SPAWN_TIME {
        play_sound_at(host, level, event.pos, "minecraft:entity.zombie.ambient");
        sync_needed = true;
    } else if timer > GOLEM_SPAWN_TIME && timer < GOLEM_KILL_TIME && timer % 20 == 0 {
        play_sound_at(host, level, event.pos, "minecraft:entity.iron_golem.hurt");
    } else if timer >= GOLEM_KILL_TIME {
        // Pause golem kill until at least iron ingots can fit in output slots.
        let mut rng = next_rng();
        let drops = roll_iron_golem_drops(&mut rng);
        let iron_probe = item_stack_of(host, drops[0].0, drops[0].1);
        let fits = iron_probe
            .as_ref()
            .is_some_and(|st| can_fit_in_range(host, &event.entity.items, 0, 4, st));
        if fits {
            play_sound_at(host, level, event.pos, "minecraft:entity.iron_golem.death");
            for (item_id, cnt) in drops {
                if let Some(stack) = item_stack_of(host, item_id, cnt) {
                    try_insert_range(host, &mut event.entity.items, 0, 4, stack);
                }
            }
            event.entity.nbt.insert("Timer".into(), Tag::Int(0));
            sync_needed = true;
            dirty = true;
        }
    }

    if sync_needed {
        host.block_entity_sync(event.pos);
    }
    dirty
}

fn tick_incubadora(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    if !event.entity.nbt.contains_key(&"Villager".into()) {
        for i in 0..4 {
            if let Some(st) = event.entity.items.get(i).and_then(|s| s.as_ref()) {
                if is_villager_item(host, st) {
                    let v_nbt = extract_villager_nbt(st);
                    event.entity.items[i] = st.clone().shrink(1);
                    event.entity.nbt.insert("Villager".into(), Tag::Compound(v_nbt));
                    host.block_entity_sync(event.pos);
                    return true;
                }
            }
        }
        return false;
    }

    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");
    let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() else {
        return false;
    };
    let mut st = parse_villager_state(&v_nbt);
    let prev_age = st.age;
    let mut sync_needed = false;
    if st.is_baby() {
        let step = INCUBATOR_SPEED.min(st.age.abs());
        if advance_age(&mut st.age, step) {
            sync_needed = true;
        }
    } else {
        advance_age(&mut st.age, 1);
    }
    let mut dirty = st.age != prev_age;
    let updated = write_villager_state(&v_nbt, &st);
    if dirty {
        event.entity.nbt.insert("Villager".into(), Tag::Compound(updated.clone()));
    }

    if st.age > INCUBATOR_EJECT_AGE {
        if let Some(item) = build_villager_item(host, &updated) {
            if can_fit_in_range(host, &event.entity.items, 4, 4, &item) {
                try_insert_range(host, &mut event.entity.items, 4, 4, item);
                event.entity.nbt.remove(&"Villager".into());
                sync_needed = true;
                dirty = true;
            }
        }
    }

    if sync_needed {
        host.block_entity_sync(event.pos);
    }
    dirty
}

fn tick_visor_bau(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    game_time: u64,
) -> bool {
    let Some(v_nbt) = get_compound(&event.entity.nbt, "Villager").cloned() else {
        return false;
    };
    play_random_villager_sound(host, level, event.pos, game_time, "minecraft:entity.villager.ambient");
    if get_i32(&event.entity.nbt, "ViewerInit").unwrap_or(0) != 0 {
        load_viewer_slots_from_nbt(host, &mut event.entity.items, &v_nbt);
        event.entity.nbt.remove(&"ViewerInit".into());
        return true;
    }
    let updated = save_viewer_slots_into_nbt(host, &event.entity.items, &v_nbt);
    if updated != v_nbt {
        event.entity.nbt.insert("Villager".into(), Tag::Compound(updated));
        return true;
    }
    false
}

#[mod_api::horizon_part]
impl MenuPart for CabinetMenu {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main {
            return;
        }
        let Some(def) = container_for_block(event.menu) else {
            return;
        };
        let item_id = event.stack.item().id(host);
        match def.kind {
            "output" => {
                event.may_place = false;
            }
            "bercario" => {
                if event.slot < 4 {
                    if villager_food_value(&item_id) == 0 {
                        event.may_place = false;
                    }
                } else {
                    event.may_place = false;
                }
            }
            "purificador" => {
                if event.slot < 4 {
                    let ok = is_villager_item(host, event.stack)
                        || item_id == "minecraft:golden_apple"
                        || is_weakness_potion(host, event.stack);
                    if !ok {
                        event.may_place = false;
                    }
                } else {
                    event.may_place = false;
                }
            }
            "incubadora" => {
                if event.slot < 4 {
                    if is_villager_item(host, event.stack) {
                        event.max_stack = event.max_stack.min(1);
                    } else {
                        event.may_place = false;
                    }
                } else {
                    event.may_place = false;
                }
            }
            "auto_balcao" => {
                if event.slot < 3 || event.slot >= 7 {
                    event.may_place = false;
                }
            }
            "visor_bau" => {
                if event.slot >= 8 {
                    let wanted = event.slot - 8;
                    if armor_slot_for_item(&item_id) == Some(wanted) {
                        event.max_stack = event.max_stack.min(1);
                    } else {
                        event.may_place = false;
                    }
                }
            }
            _ => {}
        }
    }

    fn menu_slot_pickup(&self, _: &dyn Host, event: &mut MenuSlotPickupEvent<'_>) {
        if event.container == MenuContainer::Main
            && bare_id(event.menu) == "auto_balcao"
            && event.slot < 3
        {
            event.may_pickup = false;
        }
    }
}
