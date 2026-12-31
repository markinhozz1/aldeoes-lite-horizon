//! Horizon WASM entry point for **Aldeões Lite** (`aldeoes_lite`, MIT License).

mod machines;
mod nbt;
mod render;
mod trader_ui;
mod world_store;

use aldeoes_lite_core::{
    AMBIENT_DENOM, AMBIENT_INTERVAL, BLOCKS, CONTAINERS, MAX_ACTION_DISTANCE, MOD_ID, MOD_VERSION,
    apply_trade_xp, can_afford_trade, is_entity_within_reach, is_within_reach,
};
use machines::{
    CabinetBlockPart, CabinetMenu, SYNC_PAYLOAD_ID, next_rng, play_sound_at, send_balcao_sync,
    set_heart_particle_key,
};
use mod_api::{
    BlockDropsEvent, BlockShapes, BlocksEvent, ClientHost, ClientTickPostEvent, Command,
    CommandArgumentValue, CommandEvent, CrosshairTarget, DispenseItemEvent, Dispensed, Flow, Hand,
    HandlerThread, Hooks, HostSide, IPayloadContext, IPayloadHandler, InteractionResult, ItemKey,
    ItemPart, ItemsEvent, KeyConflictContext, KeyRegistration, LevelHost, ModContainer,
    PayloadBytes, PayloadDeclaration, PayloadDirection, PayloadHandleError, PayloadId,
    PayloadProtocol, RegisterClientCommandsEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, RenderShape, RunModCommandEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, ServerHost, ServerStoppingEvent,
    ServerTickEvent, ServerTickPhase, StandaloneModelsEvent, Tag, Text, UseOnEvent,
    WorldLifecycleEvent, WorldPhase,
};
use nbt::{
    build_block_item_lore, build_villager_item, extract_villager_nbt, get_compound, get_i32,
    get_str, is_villager_item, offer_result_stack, parse_villager_state, sanitize_for_summon,
    strip_auto_balcao_preview_items, write_villager_state,
};
use render::MINI_MODELS;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use trader_ui::{
    BALCAO_SCREEN_ID, VISIBLE_ROWS, apply_balcao_snapshot_local, compute_layout,
    decode_balcao_snapshot, draw_balcao_screen, draw_vanilla_cycle_overlay, point_in,
    reset_client_ui, with_client_ui,
};

pub const ACTION_PAYLOAD_ID: &str = "aldeoes_lite:acao";

const ACT_PICKUP: u8 = 1;
const ACT_CYCLE_WORLD: u8 = 2;
const ACT_BALCAO_TRADE: u8 = 3;
const ACT_BALCAO_CYCLE: u8 = 4;
const ACT_AUTO_BALCAO_STEP: u8 = 5;

#[derive(Default)]
struct Mod;
struct VillagerItemPart;
struct ActionHandler;
struct SyncHandler;

static LAST_VILLAGER_BY_PLAYER: Mutex<BTreeMap<u128, u32>> = Mutex::new(BTreeMap::new());
static BLOCK_ITEM_KEYS: Mutex<Vec<ItemKey>> = Mutex::new(Vec::new());
static PENDING_LOCAL_ACTIONS: Mutex<Vec<(Option<u128>, Vec<u8>)>> = Mutex::new(Vec::new());

/// Collision/selection shape matching `models/block/gabinete.json` (solid base plinth `y=0..2/16`).
fn cabinet_shape() -> BlockShapes {
    let wall = 1.5 / 16.0;
    let base = 2.0 / 16.0;
    BlockShapes {
        properties: Vec::new(),
        values: BTreeMap::new(),
        default: Some(vec![
            [0.0, 0.0, 0.0, 1.0, base, 1.0],
            [0.0, 1.0 - wall, 0.0, 1.0, 1.0, 1.0],
            [0.0, base, 0.0, wall, 1.0 - wall, 1.0],
            [1.0 - wall, base, 0.0, 1.0, 1.0 - wall, 1.0],
            [0.0, base, 0.0, 1.0, 1.0 - wall, wall],
            [0.0, base, 1.0 - wall, 1.0, 1.0 - wall, 1.0],
        ]),
    }
}

fn mod_lore() -> Tag {
    Tag::List(vec![Tag::String(format!("@{MOD_ID}").as_str().into())])
}

fn send_action(host: &dyn ClientHost, bytes: Vec<u8>) {
    let sent = host
        .queue_payload_to_server(
            &PayloadId(ACTION_PAYLOAD_ID.to_string()),
            PayloadBytes(bytes.clone()),
        )
        .is_ok();
    if !sent {
        // Integrated singleplayer fallback: drain on the next ServerTickEnd.
        let uuid = host.local_player().map(|p| p.uuid());
        PENDING_LOCAL_ACTIONS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((uuid, bytes));
    }
}

fn dispatch_action(host: &mut dyn ServerHost, uuid: u128, data: &[u8]) {
    let Some(&kind) = data.first() else {
        return;
    };
    let read_i32 = |off: usize| -> Option<i32> {
        let s = data.get(off..off + 4)?;
        Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    match kind {
        ACT_PICKUP => {
            if let Some(eid) = read_i32(1) {
                pickup_world_villager(host, uuid, eid as u32);
            }
        }
        ACT_CYCLE_WORLD => {
            handle_world_cycle(host, uuid);
        }
        ACT_BALCAO_TRADE => {
            if let (Some(x), Some(y), Some(z), Some(idx), Some(m)) = (
                read_i32(1),
                read_i32(5),
                read_i32(9),
                read_i32(13),
                data.get(17),
            ) {
                handle_balcao_trade(host, uuid, [x, y, z], idx.max(0) as usize, *m != 0);
            }
        }
        ACT_BALCAO_CYCLE => {
            if let (Some(x), Some(y), Some(z)) = (read_i32(1), read_i32(5), read_i32(9)) {
                handle_balcao_cycle(host, uuid, [x, y, z]);
            }
        }
        ACT_AUTO_BALCAO_STEP => {
            if let (Some(x), Some(y), Some(z), Some(d)) =
                (read_i32(1), read_i32(5), read_i32(9), read_i32(13))
            {
                handle_auto_balcao_step(host, uuid, [x, y, z], d);
            }
        }
        _ => {}
    }
}

fn pickup_world_villager(host: &mut dyn ServerHost, player_uuid: u128, entity_id: u32) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let Some(player_pos) = player.entity().position(host) else {
        return;
    };
    let Some(entity) = host.entity(entity_id) else {
        return;
    };
    let Some(entity_pos) = entity.position(host) else {
        return;
    };
    if !is_entity_within_reach(player_pos, entity_pos, MAX_ACTION_DISTANCE) {
        return;
    }
    let Some(kind) = entity.kind(host) else {
        return;
    };
    if kind.id(host) != "minecraft:villager" {
        return;
    }
    if !host.entity_is_valid(entity) {
        return;
    }
    let Some(living) = host.living(entity) else {
        return;
    };
    if living.is_sleeping(host) == Some(true) {
        return;
    }
    let Some(nbt) = entity.nbt(host) else {
        return;
    };
    let Some(item) = build_villager_item(host, &nbt) else {
        return;
    };
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let selected = player.selected_slot(host);
    let main_empty = selected.is_some_and(|s| {
        player
            .inventory_slots(host)
            .is_some_and(|inv| !inv.iter().any(|(idx, _)| *idx == s as u32))
    });
    if main_empty {
        if let Some(s) = selected {
            let _ = player.set_inventory_slot(host, s as u32, Some(item));
            let _ = entity.discard(host);
            return;
        }
    }
    let _ = player.give_stack(host, item);
    let _ = entity.discard(host);
}

fn deduct_from_player(host: &mut dyn ServerHost, player_uuid: u128, target_id: &str, mut need: u32) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let Some(inv) = player.inventory_slots(host) else {
        return;
    };
    for (slot_idx, stack) in inv {
        if need == 0 {
            break;
        }
        if stack.item().id(host) == target_id {
            let take = need.min(stack.count());
            need -= take;
            let _ = player.set_inventory_slot(host, slot_idx, stack.shrink(take));
        }
    }
}

fn handle_balcao_trade(
    host: &mut dyn ServerHost,
    player_uuid: u128,
    pos: [i32; 3],
    offer_idx: usize,
    max_trades: bool,
) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let Some(player_pos) = player.entity().position(host) else {
        return;
    };
    if !is_within_reach(player_pos, pos, MAX_ACTION_DISTANCE) {
        return;
    }
    let Some(level) = player.level(host) else {
        return;
    };
    if level.block(host, pos).map(|b| b.id(host)).as_deref() != Some("aldeoes_lite:balcao") {
        return;
    }
    let Some(be) = host.block_entity(level, pos) else {
        return;
    };
    let mut nbt = be.data(host).unwrap_or_default();
    let Some(v_nbt) = get_compound(&nbt, "Villager").cloned() else {
        return;
    };
    let mut state = parse_villager_state(&v_nbt);
    if state.is_baby() || !state.has_job() {
        return;
    }
    let mut rng = next_rng();
    state.ensure_offers(&mut rng);
    let Some(offer) = state.offers.get(offer_idx).cloned() else {
        return;
    };
    if offer.is_out_of_stock() {
        return;
    }
    let max_a = nbt::item_stack_of(host, &offer.cost_a_id, 1)
        .and_then(|s| host.max_stack_size(s.item()))
        .unwrap_or(64);
    let cost_a = offer.effective_cost_a(max_a);
    let max_uses_left = (offer.max_uses - offer.uses).max(0) as u32;
    let target_trades = if max_trades { max_uses_left } else { 1 };
    let mut done = 0u32;

    for _ in 0..target_trades {
        let Some(inv) = player.inventory_slots(host) else {
            break;
        };
        let have_a: u32 = inv
            .iter()
            .filter(|(_, s)| s.item().id(host) == offer.cost_a_id)
            .map(|(_, s)| s.count())
            .sum();
        let have_b: u32 = match &offer.cost_b_id {
            Some(bid) => inv
                .iter()
                .filter(|(_, s)| s.item().id(host) == *bid)
                .map(|(_, s)| s.count())
                .sum(),
            None => u32::MAX,
        };
        if !can_afford_trade(
            &offer.cost_a_id,
            cost_a,
            have_a,
            offer.cost_b_id.as_deref(),
            offer.cost_b_count,
            have_b,
        ) {
            break;
        }
        let Some(res_stack) = offer_result_stack(host, &offer) else {
            break;
        };
        deduct_from_player(host, player_uuid, &offer.cost_a_id, cost_a);
        if let Some(bid) = &offer.cost_b_id {
            deduct_from_player(host, player_uuid, bid, offer.cost_b_count);
        }
        if let Some(p) = host.player(player_uuid) {
            let _ = p.give_stack(host, res_stack);
        }
        done += 1;
    }

    if done > 0 {
        let xp_per = offer.xp;
        if let Some(om) = state.offers.get_mut(offer_idx) {
            om.uses += done as i32;
        }
        apply_trade_xp(&mut state, xp_per * done as i32, &mut rng);
        let updated = write_villager_state(&v_nbt, &state);
        nbt.insert("Villager".into(), Tag::Compound(updated.clone()));
        let _ = be.merge_data(host, nbt.clone());
        let dim = player
            .dimension(host)
            .map(|d| d.to_string())
            .unwrap_or_else(|| "minecraft:overworld".to_string());
        world_store::record_from_nbt(&dim, pos, "balcao", &nbt);
        play_sound_at(host, level, pos, "minecraft:entity.villager.trade");
        host.block_entity_sync(pos);
        send_balcao_sync(host, player_uuid, pos, &updated);
    }
}

fn handle_balcao_cycle(host: &mut dyn ServerHost, player_uuid: u128, pos: [i32; 3]) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let Some(player_pos) = player.entity().position(host) else {
        return;
    };
    if !is_within_reach(player_pos, pos, MAX_ACTION_DISTANCE) {
        return;
    }
    let Some(level) = player.level(host) else {
        return;
    };
    if level.block(host, pos).map(|b| b.id(host)).as_deref() != Some("aldeoes_lite:balcao") {
        return;
    }
    let Some(be) = host.block_entity(level, pos) else {
        return;
    };
    let mut nbt = be.data(host).unwrap_or_default();
    let Some(v_nbt) = get_compound(&nbt, "Villager").cloned() else {
        return;
    };
    let mut state = parse_villager_state(&v_nbt);
    let mut rng = next_rng();
    if state.cycle_trades(&mut rng) {
        let updated = write_villager_state(&v_nbt, &state);
        nbt.insert("Villager".into(), Tag::Compound(updated.clone()));
        let _ = be.merge_data(host, nbt);
        play_sound_at(host, level, pos, "minecraft:entity.villager.yes");
        send_balcao_sync(host, player_uuid, pos, &updated);
    }
}

fn handle_world_cycle(host: &mut dyn ServerHost, player_uuid: u128) {
    let entity_id = LAST_VILLAGER_BY_PLAYER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&player_uuid)
        .copied();
    let Some(eid) = entity_id else { return };
    let Some(entity) = host.entity(eid) else { return };
    let Some(merchant) = host.merchant(entity) else { return };
    if merchant.xp(host).unwrap_or(1) > 0 {
        return;
    }
    let Some(prof) = merchant.profession(host) else {
        return;
    };
    if prof == "minecraft:none" || prof == "minecraft:nitwit" {
        return;
    }
    host.close_menu(player_uuid);
    let _ = merchant.set_profession(host, "minecraft:none");
    let _ = merchant.set_profession(host, &prof);
    if let Some(level) = host.player(player_uuid).and_then(|p| p.level(host)) {
        if let Some(pos) = entity.block_position(host) {
            play_sound_at(host, level, pos, "minecraft:entity.villager.yes");
        }
    }
}

fn handle_auto_balcao_step(
    host: &mut dyn ServerHost,
    player_uuid: u128,
    pos: [i32; 3],
    delta: i32,
) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let Some(player_pos) = player.entity().position(host) else {
        return;
    };
    if !is_within_reach(player_pos, pos, MAX_ACTION_DISTANCE) {
        return;
    }
    let Some(level) = player.level(host) else {
        return;
    };
    if level.block(host, pos).map(|b| b.id(host)).as_deref() != Some("aldeoes_lite:auto_balcao") {
        return;
    }
    let Some(be) = host.block_entity(level, pos) else {
        return;
    };
    let mut nbt = be.data(host).unwrap_or_default();
    let Some(v_nbt) = get_compound(&nbt, "Villager").cloned() else {
        return;
    };
    let state = parse_villager_state(&v_nbt);
    let count = state.offers.len() as i32;
    if count <= 0 {
        return;
    }
    let cur = get_i32(&nbt, "Trade").unwrap_or(0);
    let next = (cur + delta).rem_euclid(count);
    nbt.insert("Trade".into(), Tag::Int(next));
    let _ = be.merge_data(host, nbt.clone());
    let dim = player
        .dimension(host)
        .map(|d| d.to_string())
        .unwrap_or_else(|| "minecraft:overworld".to_string());
    world_store::record_from_nbt(&dim, pos, "auto_balcao", &nbt);
    host.block_entity_sync(pos);
}

impl IPayloadHandler for ActionHandler {
    fn handle(
        &self,
        payload: PayloadBytes,
        context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let Ok(player) = context.player() else {
            return Ok(());
        };
        let uuid = player.uuid();
        let Ok(host) = context.server_host() else {
            return Ok(());
        };
        dispatch_action(host, uuid, &payload.0);
        Ok(())
    }
}

impl IPayloadHandler for SyncHandler {
    fn handle(
        &self,
        payload: PayloadBytes,
        _context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        if let Some(snap) = decode_balcao_snapshot(&payload.0) {
            apply_balcao_snapshot_local(snap);
        }
        Ok(())
    }
}

#[mod_api::horizon_part]
impl ItemPart for VillagerItemPart {
    fn use_on(&self, side: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else {
            return Some(InteractionResult::Success);
        };
        let Some(player) = host.player(event.player) else {
            return Some(InteractionResult::Pass);
        };
        let stack = event.stack.clone();
        let spawn_pos = [
            event.pos[0] as f64 + event.face[0] as f64 + 0.5,
            event.pos[1] as f64 + event.face[1] as f64,
            event.pos[2] as f64 + event.face[2] as f64 + 0.5,
        ];
        let v_nbt = sanitize_for_summon(&extract_villager_nbt(&stack));
        let dim = player
            .dimension(host)
            .map(|id| id.to_string())
            .unwrap_or_else(|| "minecraft:overworld".to_string());
        if host.summon(&dim, "minecraft:villager", spawn_pos, v_nbt).is_some() {
            let slot_idx = if event.hand == Hand::Off {
                Some(40u32)
            } else {
                player.selected_slot(host).map(|s| s as u32)
            };
            if let Some(idx) = slot_idx {
                if let Some(p) = host.player(event.player) {
                    let _ = p.set_inventory_slot(host, idx, stack.shrink(1));
                }
            }
            Some(InteractionResult::SuccessServer)
        } else {
            Some(InteractionResult::Pass)
        }
    }

    fn dispense_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut DispenseItemEvent<'_>,
    ) -> Option<Dispensed> {
        let [dx, dy, dz] = event.facing.normal();
        let spawn_pos = [
            (event.pos[0] + dx) as f64 + 0.5,
            (event.pos[1] + dy) as f64,
            (event.pos[2] + dz) as f64 + 0.5,
        ];
        let v_nbt = sanitize_for_summon(&extract_villager_nbt(event.stack));
        if host
            .summon(event.dimension, "minecraft:villager", spawn_pos, v_nbt)
            .is_some()
        {
            Some((event.stack.clone().shrink(1), 1000))
        } else {
            Some((Some(event.stack.clone()), 1001))
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        let shape = cabinet_shape();
        let lore = mod_lore();
        for def in BLOCKS {
            let mut block = mod_api::Block::new(def.id, "minecraft:carved_pumpkin");
            block.properties.hardness = Some(2.5);
            block.properties.sounds = Some("minecraft:iron_block".to_string());
            block.properties.render_shape = Some(RenderShape::Model);
            block.properties.occludes = Some(false);
            block.shapes = Some(shape.clone());
            block.collision_shapes = Some(shape.clone());
            block
                .components
                .push(("minecraft:lore".to_string(), Some(lore.clone())));
            event.blocks.push(block);
        }
    }

    fn items(&self, _: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        let mut item = mod_api::Item::new("aldeao", "minecraft:emerald");
        item.max_stack_size = Some(1);
        item.components
            .push(("minecraft:lore".to_string(), Some(mod_lore())));
        event.items.push(item);
    }

    fn standalone_models(&self, _: &RegistrationContext, event: &mut StandaloneModelsEvent<'_>) {
        for m in MINI_MODELS {
            event.models.push((*m).to_string());
        }
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let block_ids: Vec<&'static str> = BLOCKS.iter().map(|b| b.id).collect();
        let kind = registrar
            .block_entity_type("gabinete")
            .blocks(&block_ids)
            .build();
        registrar
            .block_entity_part(&kind, CabinetBlockPart)
            .expect("register Aldeões Lite block entity part");

        for def in CONTAINERS {
            let full_id = format!("{MOD_ID}:{}", def.block_id);
            let inputs: Vec<usize> = (def.input_start..def.input_start + def.input_len).collect();
            let outputs: Vec<usize> =
                (def.output_start..def.output_start + def.output_len).collect();
            let mut all_io = inputs.clone();
            for &o in &outputs {
                if !all_io.contains(&o) {
                    all_io.push(o);
                }
            }
            let block_key = registrar.block_key(&full_id);
            registrar.block_container(
                &block_key,
                ModContainer {
                    slots: def.total_slots,
                    faces: std::array::from_fn(|_| all_io.clone()),
                    inputs,
                    outputs,
                    menu: Some(full_id.clone()),
                },
            );
            registrar.block_container_keeps_contents(&block_key);
            registrar.menu_part(&full_id, CabinetMenu);
        }

        {
            let mut keys = BLOCK_ITEM_KEYS.lock().unwrap_or_else(|e| e.into_inner());
            keys.clear();
            for def in BLOCKS {
                let id = format!("{MOD_ID}:{}", def.id);
                keys.push(registrar.item_key(&id));
            }
        }

        let v_key = registrar.item_key("aldeoes_lite:aldeao");
        registrar.item_part(v_key, VillagerItemPart);
        set_heart_particle_key(registrar.particle_key("minecraft:heart"));

        registrar.register_key_mapping(
            KeyRegistration::new("capturar", "key.keyboard.v")
                .label("key.aldeoes_lite.capturar")
                .category("key.categories.aldeoes_lite")
                .context(KeyConflictContext::InGame),
        );
        registrar.register_key_mapping(
            KeyRegistration::new("ciclo_ofertas", "key.keyboard.c")
                .label("key.aldeoes_lite.ciclo_ofertas")
                .category("key.categories.aldeoes_lite")
                .context(KeyConflictContext::Gui),
        );

        registrar.add_payload(
            PayloadDeclaration::new(
                PayloadId(ACTION_PAYLOAD_ID.to_string()),
                "1".to_string(),
                PayloadProtocol::Play,
                PayloadDirection::ToServer,
                true,
                HandlerThread::Main,
            ),
            Some(Arc::new(ActionHandler)),
            None,
        );
        registrar.add_payload(
            PayloadDeclaration::new(
                PayloadId(SYNC_PAYLOAD_ID.to_string()),
                "1".to_string(),
                PayloadProtocol::Play,
                PayloadDirection::ToClient,
                true,
                HandlerThread::Main,
            ),
            None,
            Some(Arc::new(SyncHandler)),
        );
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("aldeoes_lite info"));
        event
            .commands
            .push(Command::new("aldeoes_lite info <pos:block_pos>"));
        event.commands.push(Command::new("aldeoes_lite list"));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let path = event.command.literals.as_slice();
        if path.first().map(String::as_str) != Some("aldeoes_lite") {
            return Flow::Continue;
        }
        world_store::ensure_loaded(host);
        let sub = path.get(1).map(String::as_str).unwrap_or("info");
        match sub {
            "list" => {
                let mut entries = world_store::snapshot_machines();
                let mut pruned = 0usize;
                let mut lines = Vec::new();
                for rec in entries.drain(..) {
                    let loaded_ok = host
                        .level(&rec.dimension)
                        .filter(|lvl| lvl.is_loaded(host, rec.pos))
                        .map(|lvl| {
                            lvl.block(host, rec.pos)
                                .map(|b| b.id(host))
                                .is_some_and(|id| id.starts_with("aldeoes_lite:"))
                        });
                    if loaded_ok == Some(false) {
                        world_store::remove_machine(&rec.dimension, rec.pos);
                        pruned += 1;
                        continue;
                    }
                    let status = match loaded_ok {
                        Some(true) => "loaded",
                        _ => "unloaded",
                    };
                    let v_txt = if rec.has_villager {
                        format!("{} L{}", rec.profession, rec.level)
                    } else {
                        "empty".to_string()
                    };
                    lines.push(format!(
                        "- {} [{},{},{}] {} ({}) {} [{}]",
                        rec.dimension,
                        rec.pos[0],
                        rec.pos[1],
                        rec.pos[2],
                        rec.block_id,
                        v_txt,
                        rec.summary,
                        status
                    ));
                }
                if pruned > 0 {
                    world_store::flush_if_dirty(host, false);
                }
                let header = format!(
                    "Aldeões Lite {MOD_VERSION} — {} gabinete(s){}",
                    lines.len(),
                    if pruned > 0 {
                        format!(" (podados {pruned})")
                    } else {
                        String::new()
                    }
                );
                let _ = host.commands().feedback(Text::literal(header));
                for line in lines.into_iter().take(20) {
                    let _ = host.commands().feedback(Text::literal(line));
                }
            }
            _ => {
                if let Some(CommandArgumentValue::BlockPos(pos)) = event.command.argument("pos") {
                    let dim = match event.command.dimension {
                        mod_api::DimensionKey::OVERWORLD => "minecraft:overworld",
                        mod_api::DimensionKey::NETHER => "minecraft:the_nether",
                        mod_api::DimensionKey::END => "minecraft:the_end",
                        _ => host.dimension(),
                    };
                    let Some(level) = host.level(dim) else {
                        let _ = host
                            .commands()
                            .feedback(Text::literal(format!("Dimensão {dim} não carregada")));
                        return Flow::Cancel;
                    };
                    let block_id = level
                        .block(host, *pos)
                        .map(|b| b.id(host))
                        .unwrap_or_else(|| "minecraft:air".to_string());
                    let Some(be) = host.block_entity(level, *pos) else {
                        let _ = host.commands().feedback(Text::literal(format!(
                            "{dim} [{},{},{}] block={block_id} (sem block entity)",
                            pos[0], pos[1], pos[2]
                        )));
                        return Flow::Cancel;
                    };
                    let data = be.data(host).unwrap_or_default();
                    let mut parts = vec![format!(
                        "{dim} [{},{},{}] block={block_id}",
                        pos[0], pos[1], pos[2]
                    )];
                    for key in ["Villager", "Villager1", "Villager2"] {
                        if let Some(v) = get_compound(&data, key) {
                            let st = parse_villager_state(v);
                            parts.push(format!(
                                "{key}={} L{} xp={} age={} cured={} offers={}",
                                st.profession,
                                st.level,
                                st.xp,
                                st.age,
                                st.cured_count,
                                st.offers.len()
                            ));
                        }
                    }
                    if let Some(ws) = get_str(&data, "Workstation") {
                        parts.push(format!("ws={ws}"));
                    }
                    if let Some(crop) = get_str(&data, "Crop") {
                        parts.push(format!(
                            "crop={crop}@{}",
                            get_i32(&data, "CropAge").unwrap_or(0)
                        ));
                    }
                    if let Some(t) = get_i32(&data, "Timer") {
                        parts.push(format!("timer={t}"));
                    }
                    if let Some(tr) = get_i32(&data, "Trade") {
                        parts.push(format!("trade={tr}"));
                    }
                    let _ = host.commands().feedback(Text::literal(parts.join(" | ")));
                } else {
                    let count = world_store::snapshot_machines().len();
                    let wt = world_store::world_tick();
                    let holders = host
                        .players()
                        .server_players()
                        .into_iter()
                        .filter(|p| {
                            p.inventory_slots(host)
                                .is_some_and(|inv| inv.iter().any(|(_, s)| is_villager_item(host, s)))
                        })
                        .count();
                    let _ = host.commands().feedback(Text::literal(format!(
                        "Aldeões Lite {MOD_VERSION} (MIT) — 8 gabinetes | rastreados={count} | tick={wt} | jogadores_com_aldeao={holders}"
                    )));
                }
            }
        }
        Flow::Cancel
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("aldeoes_lite_client"));
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        if event.command != "aldeoes_lite_client" {
            return Flow::Continue;
        }
        let (active, has_snap, last_vid) = with_client_ui(|ui| {
            (
                ui.screen_active,
                ui.snapshot.is_some(),
                ui.last_world_villager_id,
            )
        });
        let scr = host.mod_screen().unwrap_or("none");
        let _ = host.chat_line(Text::literal(format!(
            "Aldeões Lite client: screen={scr} active={active} snapshot={has_snap} last_villager={last_vid:?}"
        )));
        Flow::Cancel
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _: &mut ServerStoppingEvent) {
        world_store::flush_if_dirty(host, true);
    }

    fn world_lifecycle(
        &self,
        host: &mut dyn ServerHost,
        event: &mut WorldLifecycleEvent<'_>,
    ) {
        match event.phase {
            WorldPhase::WorldCloseFinal | WorldPhase::WorldCloseFailed => {
                world_store::clear_world_state(host, true);
                LAST_VILLAGER_BY_PLAYER
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                PENDING_LOCAL_ACTIONS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                reset_client_ui();
            }
            WorldPhase::WorldOpenFailed => {
                world_store::clear_world_state(host, false);
                LAST_VILLAGER_BY_PLAYER
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                PENDING_LOCAL_ACTIONS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                reset_client_ui();
            }
            _ => {}
        }
    }

    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        let Some(be) = event.block_entity else {
            return Flow::Continue;
        };
        let Some(saved) = level.block_entity_data(be) else {
            return Flow::Continue;
        };
        let is_auto_balcao = level.state_block(event.state) == Some("aldeoes_lite:auto_balcao");
        let mut be_data = saved.clone();
        let has_real_items = strip_auto_balcao_preview_items(&mut be_data, is_auto_balcao);
        let has_meta = ["Villager", "Villager1", "Villager2", "Workstation", "Crop"]
            .iter()
            .any(|k| be_data.contains_key(&(*k).into()));
        if !has_meta && !has_real_items {
            return Flow::Continue;
        }
        let keys = BLOCK_ITEM_KEYS.lock().unwrap_or_else(|e| e.into_inner());
        be_data.insert("id".into(), Tag::String("aldeoes_lite:gabinete".into()));
        let lore = build_block_item_lore(&be_data);
        let mut patch = mod_api::Compound::new();
        patch.insert("minecraft:block_entity_data".into(), Tag::Compound(be_data));
        patch.insert("minecraft:lore".into(), Tag::List(lore));

        for drop in event.drops.iter_mut() {
            if keys.contains(&drop.stack.item()) {
                let _ = drop.stack.apply_components(&patch);
                break;
            }
        }
        Flow::Continue
    }

    fn entity_interact(
        &self,
        side: HostSide<'_>,
        event: &mut mod_api::EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        if event.kind != "minecraft:villager" {
            return None;
        }
        let eid = event.entity as u32;
        match side {
            HostSide::Server(host) => {
                let Some(actor) = host.players().acting_player().or_else(|| {
                    let ps = host.players().server_players();
                    if ps.len() == 1 {
                        ps.into_iter().next()
                    } else {
                        None
                    }
                }) else {
                    return None;
                };
                let uuid = actor.uuid();
                LAST_VILLAGER_BY_PLAYER
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(uuid, eid);
                if event.hand == Hand::Main
                    && actor.entity().is_shift_key_down(host).unwrap_or(false)
                {
                    pickup_world_villager(host, uuid, eid);
                    return Some(InteractionResult::SuccessServer);
                }
                None
            }
            HostSide::Client(host) => {
                with_client_ui(|ui| {
                    ui.last_world_villager_id = Some(eid);
                });
                let sneaking = host
                    .local_player()
                    .and_then(|p| p.entity().is_shift_key_down(host))
                    .unwrap_or(false);
                if sneaking && event.hand == Hand::Main {
                    return Some(InteractionResult::Success);
                }
                None
            }
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(
            event.phase,
            ServerTickPhase::ServerTickEnd {
                world_running: true
            }
        ) {
            return;
        }
        let queued: Vec<(Option<u128>, Vec<u8>)> = {
            let mut g = PENDING_LOCAL_ACTIONS
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *g)
        };
        for (maybe_uuid, bytes) in queued {
            let uuid = maybe_uuid.or_else(|| {
                host.players()
                    .server_players()
                    .into_iter()
                    .next()
                    .map(|p| p.uuid())
            });
            if let Some(u) = uuid {
                dispatch_action(host, u, &bytes);
            }
        }
        let gt = world_store::advance_tick(host);
        if gt % 200 == 0 {
            world_store::flush_if_dirty(host, false);
        }
        if gt % AMBIENT_INTERVAL != 0 {
            return;
        }
        let mut rng = next_rng();
        if !rng.chance(1, AMBIENT_DENOM) {
            return;
        }
        for player in host.players().server_players() {
            if let Some(inv) = player.inventory_slots(host) {
                if inv.iter().any(|(_, s)| is_villager_item(host, s)) {
                    if let (Some(level), Some(pos)) =
                        (player.level(host), player.entity().block_position(host))
                    {
                        play_sound_at(host, level, pos, "minecraft:entity.villager.ambient");
                    }
                }
            }
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.consume_click(MOD_ID, "capturar") {
            if let Some(CrosshairTarget::Entity { entity, .. }) = host.crosshair_target() {
                if entity
                    .kind(host)
                    .is_some_and(|k| k.id(host) == "minecraft:villager")
                {
                    let mut buf = vec![ACT_PICKUP];
                    buf.extend_from_slice(&(entity.id() as i32).to_le_bytes());
                    send_action(host, buf);
                }
            }
        }

        let (want_open, want_close, was_active) =
            with_client_ui(|ui| (ui.open_requested, ui.close_requested, ui.screen_active));

        if want_close {
            if host.mod_screen() == Some(BALCAO_SCREEN_ID) {
                host.mod_screen_close(BALCAO_SCREEN_ID);
            }
            with_client_ui(|ui| {
                ui.close_requested = false;
                ui.screen_active = false;
            });
            return;
        }
        if want_open {
            if host.mod_screen() == Some(BALCAO_SCREEN_ID)
                || host.mod_screen_open(BALCAO_SCREEN_ID)
            {
                with_client_ui(|ui| {
                    ui.open_requested = false;
                    ui.screen_active = true;
                });
            }
            return;
        }
        if was_active && host.mod_screen() != Some(BALCAO_SCREEN_ID) {
            with_client_ui(|ui| {
                ui.screen_active = false;
                ui.open_requested = false;
                ui.close_requested = false;
                ui.snapshot = None;
            });
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() == Some(BALCAO_SCREEN_ID) {
            let gui_size = event.draw.size();
            let snap = with_client_ui(|ui| {
                ui.last_gui_size = gui_size;
                ui.snapshot.clone()
            });
            if let Some(s) = snap {
                draw_balcao_screen(host, event.draw, event.screen.mouse, &s);
            }
            return;
        }

        let is_merchant = host
            .screen_menu()
            .is_some_and(|m| matches!(m.merchant_offers(host), Ok(Some(_))));
        if is_merchant {
            let rect = draw_vanilla_cycle_overlay(host, event.draw, event.screen.mouse);
            with_client_ui(|ui| {
                ui.vanilla_cycle_rect = Some(rect);
            });
        } else {
            with_client_ui(|ui| {
                ui.vanilla_cycle_rect = None;
            });
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let mouse = event.screen.mouse;
        let is_shift = (event.modifiers & 1) != 0;

        if host.mod_screen() != Some(BALCAO_SCREEN_ID) {
            if event.button == 0 {
                let clicked = with_client_ui(|ui| {
                    ui.vanilla_cycle_rect.is_some_and(|r| point_in(r, mouse))
                });
                if clicked {
                    send_action(host, vec![ACT_CYCLE_WORLD]);
                    return Flow::Cancel;
                }
            }
            return Flow::Continue;
        }

        if event.button != 0 {
            return Flow::Cancel;
        }

        let action: Option<Vec<u8>> = with_client_ui(|ui| {
            let Some(snap) = ui.snapshot.as_mut() else {
                return None;
            };
            let layout = compute_layout(
                ui.last_gui_size,
                snap.offers.len().saturating_sub(snap.scroll),
            );
            if point_in(layout.close_btn, mouse) {
                ui.close_requested = true;
                return None;
            }
            if point_in(layout.scroll_up_btn, mouse) && snap.scroll > 0 {
                snap.scroll -= 1;
                return None;
            }
            if point_in(layout.scroll_down_btn, mouse)
                && snap.scroll + VISIBLE_ROWS < snap.offers.len()
            {
                snap.scroll += 1;
                return None;
            }
            for (vis_idx, rect) in layout.row_rects.iter().enumerate() {
                if point_in(*rect, mouse) {
                    let idx = snap.scroll + vis_idx;
                    if idx < snap.offers.len() {
                        snap.selected = idx;
                    }
                    return None;
                }
            }
            if point_in(layout.trade_btn, mouse) || point_in(layout.max_btn, mouse) {
                let do_max = is_shift || point_in(layout.max_btn, mouse);
                let mut buf = vec![ACT_BALCAO_TRADE];
                for c in snap.pos {
                    buf.extend_from_slice(&c.to_le_bytes());
                }
                buf.extend_from_slice(&(snap.selected as i32).to_le_bytes());
                buf.push(if do_max { 1 } else { 0 });
                return Some(buf);
            }
            if point_in(layout.cycle_btn, mouse) && snap.can_cycle {
                let mut buf = vec![ACT_BALCAO_CYCLE];
                for c in snap.pos {
                    buf.extend_from_slice(&c.to_le_bytes());
                }
                return Some(buf);
            }
            None
        });

        if let Some(buf) = action {
            send_action(host, buf);
        }
        Flow::Cancel
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(BALCAO_SCREEN_ID) {
            if matches!(event.key, "key.keyboard.escape" | "key.keyboard.e") {
                with_client_ui(|ui| {
                    ui.close_requested = true;
                });
                return Flow::Cancel;
            }
            if event.key == "key.keyboard.c" {
                let buf = with_client_ui(|ui| {
                    ui.snapshot.as_ref().filter(|s| s.can_cycle).map(|snap| {
                        let mut b = vec![ACT_BALCAO_CYCLE];
                        for c in snap.pos {
                            b.extend_from_slice(&c.to_le_bytes());
                        }
                        b
                    })
                });
                if let Some(b) = buf {
                    send_action(host, b);
                }
                return Flow::Cancel;
            }
            return Flow::Cancel;
        }

        if event.key == "key.keyboard.c"
            && host
                .screen_menu()
                .is_some_and(|m| matches!(m.merchant_offers(host), Ok(Some(_))))
        {
            send_action(host, vec![ACT_CYCLE_WORLD]);
            return Flow::Cancel;
        }
        Flow::Continue
    }
}
