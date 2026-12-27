//! Pure Rust world-index state, TSV persistence codec, and trade/reach validation helpers.

use std::collections::BTreeMap;

/// Maximum Euclidean interaction distance allowed for server-validated C2S actions.
pub const MAX_ACTION_DISTANCE: f64 = 10.0;

/// Per-cabinet summary persisted in `<save>/horizon-mod-data/aldeoes_lite/maquinas.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineRecord {
    pub dimension: String,
    pub pos: [i32; 3],
    pub block_id: String,
    pub has_villager: bool,
    pub profession: String,
    pub level: i32,
    pub summary: String,
}

fn clean_tsv_field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\r' | '\n' => ' ',
            other => other,
        })
        .collect()
}

/// Lightweight per-world index persisted via `ServerHost::world_data_files()`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldIndex {
    pub world_tick: u64,
    pub machines: BTreeMap<(String, [i32; 3]), MachineRecord>,
    pub dirty: bool,
}

impl WorldIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert(&mut self, mut rec: MachineRecord) {
        rec.dimension = clean_tsv_field(&rec.dimension);
        rec.block_id = clean_tsv_field(&rec.block_id);
        rec.profession = clean_tsv_field(&rec.profession);
        rec.summary = clean_tsv_field(&rec.summary);
        let key = (rec.dimension.clone(), rec.pos);
        if self.machines.get(&key) == Some(&rec) {
            return;
        }
        self.machines.insert(key, rec);
        self.dirty = true;
    }

    pub fn remove(&mut self, dimension: &str, pos: [i32; 3]) -> bool {
        let removed = self.machines.remove(&(dimension.to_string(), pos)).is_some();
        if removed {
            self.dirty = true;
        }
        removed
    }

    pub fn encode_tsv(&self) -> String {
        let mut out = format!("#tick={}\n", self.world_tick);
        for rec in self.machines.values() {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                clean_tsv_field(&rec.dimension),
                rec.pos[0],
                rec.pos[1],
                rec.pos[2],
                clean_tsv_field(&rec.block_id),
                if rec.has_villager { 1 } else { 0 },
                clean_tsv_field(&rec.profession),
                rec.level,
                clean_tsv_field(&rec.summary),
            ));
        }
        out
    }

    pub fn decode_tsv(raw: &str) -> Self {
        let mut idx = Self::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(val) = trimmed.strip_prefix("#tick=") {
                if let Ok(t) = val.trim().parse::<u64>() {
                    idx.world_tick = t;
                }
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 8 {
                continue;
            }
            let (Ok(x), Ok(y), Ok(z), Ok(hv), Ok(lvl)) = (
                parts[1].parse::<i32>(),
                parts[2].parse::<i32>(),
                parts[3].parse::<i32>(),
                parts[5].parse::<u8>(),
                parts[7].parse::<i32>(),
            ) else {
                continue;
            };
            let summary = if parts.len() >= 9 {
                parts[8].to_string()
            } else {
                String::new()
            };
            let rec = MachineRecord {
                dimension: parts[0].to_string(),
                pos: [x, y, z],
                block_id: parts[4].to_string(),
                has_villager: hv != 0,
                profession: parts[6].to_string(),
                level: lvl.clamp(1, 5),
                summary,
            };
            idx.machines.insert((rec.dimension.clone(), rec.pos), rec);
        }
        idx.dirty = false;
        idx
    }
}

/// Returns true when `slot` is an `auto_balcao` read-only preview slot (`0..3`).
pub fn is_auto_balcao_preview_slot(block_id: &str, slot: i32) -> bool {
    let bare = block_id.strip_prefix("aldeoes_lite:").unwrap_or(block_id);
    bare == "auto_balcao" && (0..3).contains(&slot)
}

pub fn is_within_reach(player_pos: [f64; 3], block_pos: [i32; 3], max_dist: f64) -> bool {
    let dx = player_pos[0] - (block_pos[0] as f64 + 0.5);
    let dy = player_pos[1] - (block_pos[1] as f64 + 0.5);
    let dz = player_pos[2] - (block_pos[2] as f64 + 0.5);
    dx * dx + dy * dy + dz * dz <= max_dist * max_dist
}

pub fn is_entity_within_reach(a: [f64; 3], b: [f64; 3], max_dist: f64) -> bool {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz <= max_dist * max_dist
}

/// Checks whether available counts can pay both `cost_a` and optional `cost_b`,
/// summing required amounts when both reference the same item ID.
pub fn can_afford_trade(
    cost_a_id: &str,
    cost_a_count: u32,
    have_a: u32,
    cost_b_id: Option<&str>,
    cost_b_count: u32,
    have_b: u32,
) -> bool {
    if let Some(bid) = cost_b_id {
        if bid == cost_a_id {
            return have_a >= cost_a_count.saturating_add(cost_b_count);
        }
        return have_a >= cost_a_count && have_b >= cost_b_count;
    }
    have_a >= cost_a_count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_index_tsv_round_trip_and_dirty_flag() {
        let mut idx = WorldIndex::new();
        idx.world_tick = 4200;
        let rec = MachineRecord {
            dimension: "minecraft:overworld".into(),
            pos: [5, 70, -12],
            block_id: "balcao".into(),
            has_villager: true,
            profession: "minecraft:librarian".into(),
            level: 3,
            summary: "ws=minecraft:lectern".into(),
        };
        idx.upsert(rec.clone());
        assert!(idx.dirty);
        idx.dirty = false;
        idx.upsert(rec.clone());
        assert!(!idx.dirty);

        let raw = format!("{}\nbad\trow\n", idx.encode_tsv());
        let parsed = WorldIndex::decode_tsv(&raw);
        assert_eq!(parsed.world_tick, 4200);
        assert_eq!(parsed.machines.len(), 1);
        assert_eq!(
            parsed.machines.get(&("minecraft:overworld".into(), [5, 70, -12])),
            Some(&rec)
        );
        assert!(!parsed.dirty);

        let mut copy = parsed;
        assert!(copy.remove("minecraft:overworld", [5, 70, -12]));
        assert!(copy.dirty);
        assert!(copy.machines.is_empty());
    }

    #[test]
    fn preview_slots_reach_and_same_item_payment() {
        assert!(is_auto_balcao_preview_slot("auto_balcao", 0));
        assert!(is_auto_balcao_preview_slot("aldeoes_lite:auto_balcao", 2));
        assert!(!is_auto_balcao_preview_slot("aldeoes_lite:auto_balcao", 3));
        assert!(!is_auto_balcao_preview_slot("aldeoes_lite:horta", 0));

        assert!(is_within_reach([0.5, 64.5, 0.5], [0, 64, 0], 10.0));
        assert!(!is_within_reach([20.0, 64.5, 0.5], [0, 64, 0], 10.0));

        assert!(!can_afford_trade("minecraft:emerald", 5, 6, Some("minecraft:emerald"), 2, 6));
        assert!(can_afford_trade("minecraft:emerald", 5, 7, Some("minecraft:emerald"), 2, 7));
        assert!(can_afford_trade("minecraft:emerald", 5, 5, Some("minecraft:book"), 1, 1));
        assert!(!can_afford_trade("minecraft:emerald", 5, 5, Some("minecraft:book"), 1, 0));
    }
}
