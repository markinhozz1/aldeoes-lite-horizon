//! Per-save machine index persisted via `ServerHost::world_data_files()` (`maquinas.tsv`)
//! with full cleanup on world close to prevent cross-world state leaks.

use crate::nbt::{get_compound, get_i32, get_str, parse_villager_state};
use aldeoes_lite_core::{MachineRecord, WorldIndex, purifier_stage};
use mod_api::{Compound, ConfigFileError, ConfigPath, ServerHost};
use std::sync::Mutex;

const INDEX_FILE: &str = "maquinas.tsv";

static WORLD_INDEX: Mutex<Option<WorldIndex>> = Mutex::new(None);

fn index_path() -> Option<ConfigPath> {
    ConfigPath::new(INDEX_FILE).ok()
}

pub fn ensure_loaded(host: &dyn ServerHost) {
    {
        let g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_some() {
            return;
        }
    }
    let loaded = match index_path() {
        Some(path) => match host.world_data_files().read(&path) {
            Ok(bytes) => WorldIndex::decode_tsv(&String::from_utf8_lossy(&bytes)),
            Err(ConfigFileError::NotFound) | Err(_) => WorldIndex::new(),
        },
        None => WorldIndex::new(),
    };
    let mut g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(loaded);
    }
}

pub fn advance_tick(host: &dyn ServerHost) -> u64 {
    ensure_loaded(host);
    let mut g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
    let idx = g.get_or_insert_with(WorldIndex::new);
    idx.world_tick = idx.world_tick.wrapping_add(1);
    idx.world_tick
}

pub fn world_tick() -> u64 {
    WORLD_INDEX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map_or(0, |i| i.world_tick)
}

pub fn flush_if_dirty(host: &dyn ServerHost, force: bool) {
    let encoded = {
        let mut g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
        let Some(idx) = g.as_mut() else {
            return;
        };
        if !force && !idx.dirty {
            return;
        }
        idx.dirty = false;
        idx.encode_tsv()
    };
    if let Some(path) = index_path() {
        if host
            .world_data_files()
            .write(&path, encoded.as_bytes())
            .is_err()
        {
            let mut g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(idx) = g.as_mut() {
                idx.dirty = true;
            }
        }
    }
}

pub fn clear_world_state(host: &dyn ServerHost, flush: bool) {
    if flush {
        flush_if_dirty(host, true);
    }
    *WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn record_from_nbt(dimension: &str, pos: [i32; 3], block_id: &str, nbt: &Compound) {
    let bare = block_id.strip_prefix("aldeoes_lite:").unwrap_or(block_id);
    let v_nbt = get_compound(nbt, "Villager").or_else(|| get_compound(nbt, "Villager1"));
    let (has_villager, profession, level) = match v_nbt {
        Some(v) => {
            let st = parse_villager_state(v);
            (true, st.profession, st.level)
        }
        None => (false, "minecraft:none".to_string(), 1),
    };
    let mut notes = Vec::new();
    if let Some(ws) = get_str(nbt, "Workstation") {
        notes.push(format!("ws={ws}"));
    }
    if let Some(crop) = get_str(nbt, "Crop") {
        let age = get_i32(nbt, "CropAge").unwrap_or(0);
        notes.push(format!("crop={crop}@{age}"));
    }
    if bare == "purificador" {
        let timer = get_i32(nbt, "Timer").unwrap_or(0) as u64;
        notes.push(format!("stage={:?}", purifier_stage(timer)));
    } else if bare == "forja_ferro" {
        let timer = get_i32(nbt, "Timer").unwrap_or(0);
        notes.push(format!("timer={timer}"));
    } else if bare == "auto_balcao" {
        let trade = get_i32(nbt, "Trade").unwrap_or(0);
        notes.push(format!("trade={trade}"));
    } else if bare == "bercario" && nbt.contains_key(&"Villager2".into()) {
        notes.push("v2=1".to_string());
    }
    let rec = MachineRecord {
        dimension: dimension.to_string(),
        pos,
        block_id: bare.to_string(),
        has_villager,
        profession,
        level,
        summary: notes.join(","),
    };
    let mut g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
    let idx = g.get_or_insert_with(WorldIndex::new);
    idx.upsert(rec);
}

pub fn is_tracked(dimension: &str, pos: [i32; 3]) -> bool {
    WORLD_INDEX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|i| i.machines.contains_key(&(dimension.to_string(), pos)))
}

pub fn remove_machine(dimension: &str, pos: [i32; 3]) {
    let mut g = WORLD_INDEX.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(idx) = g.as_mut() {
        idx.remove(dimension, pos);
    }
}

pub fn snapshot_machines() -> Vec<MachineRecord> {
    WORLD_INDEX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|i| i.machines.values().cloned().collect())
        .unwrap_or_default()
}
