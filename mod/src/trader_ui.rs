//! Custom interactive Trading Counter screen (`aldeoes_lite:balcao`) and compact
//! "Ciclo (C)" overlay button for vanilla `MerchantScreen`.

use crate::nbt::{item_stack_of, offer_result_stack};
use aldeoes_lite_core::{
    TradeOffer, level_name, profession_display_name, profession_tint_rgb, xp_progress_fraction,
};
use mod_api::{
    ClientHost, Compound, DrawContext, GuiEntity, GuiEntityLook, GuiEntityView, ItemStack, Tag,
    Text,
};
use std::sync::Mutex;

pub const BALCAO_SCREEN_ID: &str = aldeoes_lite_core::MOD_ID;

#[derive(Clone, Debug)]
pub struct BalcaoSnapshot {
    pub pos: [i32; 3],
    pub profession: String,
    pub villager_type: String,
    pub level: i32,
    pub xp: i32,
    pub cured_count: u32,
    pub reputation: i32,
    pub can_cycle: bool,
    pub offers: Vec<TradeOffer>,
    pub selected: usize,
    pub scroll: usize,
}

#[derive(Default)]
pub struct ClientUiState {
    pub open_requested: bool,
    pub close_requested: bool,
    pub screen_active: bool,
    pub snapshot: Option<BalcaoSnapshot>,
    pub last_gui_size: [f32; 2],
    pub vanilla_cycle_rect: Option<[f32; 4]>,
    pub last_world_villager_id: Option<u32>,
}

static CLIENT_UI: Mutex<Option<ClientUiState>> = Mutex::new(None);

pub fn with_client_ui<R>(f: impl FnOnce(&mut ClientUiState) -> R) -> R {
    let mut g = CLIENT_UI.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(ClientUiState::default))
}

pub fn reset_client_ui() {
    *CLIENT_UI.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Applies a fresh `BalcaoSnapshot` to the local client UI state and requests opening the screen.
/// Used both by the S2C network `SyncHandler` and directly in integrated singleplayer.
pub fn apply_balcao_snapshot_local(snap: BalcaoSnapshot) {
    with_client_ui(|ui| {
        if let Some(old) = &ui.snapshot {
            if old.pos == snap.pos {
                let mut merged = snap;
                merged.selected = old.selected.min(merged.offers.len().saturating_sub(1));
                merged.scroll = old
                    .scroll
                    .min(merged.offers.len().saturating_sub(VISIBLE_ROWS));
                ui.snapshot = Some(merged);
                ui.open_requested = true;
                return;
            }
        }
        ui.snapshot = Some(snap);
        ui.open_requested = true;
    });
}

#[derive(Clone, Debug)]
pub struct BalcaoLayout {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub row_rects: Vec<[f32; 4]>,
    pub trade_btn: [f32; 4],
    pub max_btn: [f32; 4],
    pub cycle_btn: [f32; 4],
    pub close_btn: [f32; 4],
    pub scroll_up_btn: [f32; 4],
    pub scroll_down_btn: [f32; 4],
}

pub const VISIBLE_ROWS: usize = 6;

pub fn compute_layout(gui_size: [f32; 2], offer_count: usize) -> BalcaoLayout {
    let w = 276.0_f32;
    let h = 166.0_f32;
    let x = ((gui_size[0] - w) * 0.5).floor().max(4.0);
    let y = ((gui_size[1] - h) * 0.5).floor().max(4.0);

    let mut row_rects = Vec::new();
    let rows = offer_count.min(VISIBLE_ROWS);
    for i in 0..rows {
        row_rects.push([x + 8.0, y + 26.0 + (i as f32) * 21.0, 128.0, 20.0]);
    }

    BalcaoLayout {
        x,
        y,
        w,
        h,
        row_rects,
        scroll_up_btn: [x + 138.0, y + 26.0, 14.0, 12.0],
        scroll_down_btn: [x + 138.0, y + 139.0, 14.0, 12.0],
        trade_btn: [x + 160.0, y + 114.0, 52.0, 20.0],
        max_btn: [x + 216.0, y + 114.0, 52.0, 20.0],
        cycle_btn: [x + 160.0, y + 138.0, 108.0, 18.0],
        close_btn: [x + w - 18.0, y + 6.0, 12.0, 12.0],
    }
}

pub fn point_in(rect: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= rect[0] && p[0] < rect[0] + rect[2] && p[1] >= rect[1] && p[1] < rect[1] + rect[3]
}

fn fill(draw: &mut dyn DrawContext, x: f32, y: f32, w: f32, h: f32, color: u32) {
    draw.fill([x, y, w, h], color);
}

fn draw_text_centered(draw: &mut dyn DrawContext, text: &str, center: [f32; 2], color: u32) {
    let w = draw.text_width(text);
    draw.text(text, [center[0] - w * 0.5, center[1]], color, false);
}

fn draw_panel_frame(draw: &mut dyn DrawContext, x: f32, y: f32, w: f32, h: f32) {
    // Original Aldeões Lite dark slate-and-emerald beveled card frame
    fill(draw, x - 2.0, y - 2.0, w + 4.0, h + 4.0, 0xFF0A_1014);
    fill(draw, x - 1.0, y - 1.0, w + 2.0, h + 2.0, 0xFF2E_8B57);
    fill(draw, x, y, w, h, 0xFF1E_252B);
    fill(draw, x, y, w, 22.0, 0xFF15_1B20);
    fill(draw, x, y + 22.0, w, 1.0, 0xFF2E_8B57);
}

fn draw_button(
    draw: &mut dyn DrawContext,
    rect: [f32; 4],
    label: &str,
    hovered: bool,
    enabled: bool,
    accent: u32,
) {
    let bg = if !enabled {
        0xFF2A_2F35
    } else if hovered {
        accent
    } else {
        0xFF33_3E47
    };
    let fg = if !enabled { 0xFF70_7880 } else { 0xFFF2_F6F8 };
    fill(draw, rect[0], rect[1], rect[2], rect[3], 0xFF0E_1317);
    fill(
        draw,
        rect[0] + 1.0,
        rect[1] + 1.0,
        rect[2] - 2.0,
        rect[3] - 2.0,
        bg,
    );
    let tx = rect[0] + rect[2] * 0.5;
    let ty = rect[1] + (rect[3] - 8.0) * 0.5;
    draw_text_centered(draw, label, [tx, ty], fg);
}

fn draw_offer_item(
    draw: &mut dyn DrawContext,
    stack: &ItemStack,
    x: f32,
    y: f32,
    count_override: Option<u32>,
) {
    let count = count_override.unwrap_or(stack.count());
    let label = if count > 1 {
        Some(count.to_string())
    } else {
        None
    };
    draw.gui_draw_item_with(stack, [x, y], label.as_deref());
}

fn pretty_item_name(id: &str) -> String {
    let bare = id.strip_prefix("minecraft:").unwrap_or(id);
    bare.split('_')
        .map(|part| {
            let mut cs = part.chars();
            match cs.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + cs.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn tr(host: &dyn ClientHost, key: &str, fallback: &str) -> String {
    host.translate(key).unwrap_or_else(|| fallback.to_string())
}

fn translate_item_name(host: &dyn ClientHost, id: &str) -> String {
    let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
    host.translate(&format!("item.{ns}.{path}"))
        .or_else(|| host.translate(&format!("block.{ns}.{path}")))
        .unwrap_or_else(|| pretty_item_name(id))
}

fn translate_enchant_name(host: &dyn ClientHost, id: &str) -> String {
    let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
    host.translate(&format!("enchantment.{ns}.{path}"))
        .unwrap_or_else(|| pretty_item_name(id))
}

fn tooltip_for_offer_item(
    host: &dyn ClientHost,
    id: &str,
    count: u32,
    enchant: Option<&(String, i32)>,
) -> Vec<Text> {
    let mut lines = vec![Text::literal(format!("{} ×{}", translate_item_name(host, id), count))];
    if let Some((ench, lvl)) = enchant {
        lines.push(Text::literal(format!(
            "{} {}",
            translate_enchant_name(host, ench),
            lvl
        )));
    }
    lines
}

pub fn draw_balcao_screen(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    mouse: [f32; 2],
    snap: &BalcaoSnapshot,
) {
    let gui_size = draw.size();
    let layout = compute_layout(gui_size, snap.offers.len().saturating_sub(snap.scroll));

    fill(draw, 0.0, 0.0, gui_size[0], gui_size[1], 0x9908_0C10);
    draw_panel_frame(draw, layout.x, layout.y, layout.w, layout.h);

    let bare_prof = snap
        .profession
        .strip_prefix("minecraft:")
        .unwrap_or(&snap.profession);
    let prof_name = tr(
        host,
        &format!("entity.minecraft.villager.{bare_prof}"),
        profession_display_name(&snap.profession),
    );
    let lvl_name = tr(
        host,
        &format!("merchant.level.{}", snap.level.clamp(1, 5)),
        level_name(snap.level),
    );
    let tint = 0xFF00_0000 | profession_tint_rgb(&snap.profession);
    fill(draw, layout.x + 6.0, layout.y + 4.0, 4.0, 14.0, tint);
    let title = if snap.cured_count > 0 {
        let tpl = tr(host, "tooltip.aldeoes_lite.purified", "Purificado %s×");
        let cured = tpl.replace("%s", &snap.cured_count.to_string());
        format!("{prof_name} · {lvl_name} ({cured})")
    } else {
        format!("{prof_name} · {lvl_name}")
    };
    draw.text(&title, [layout.x + 14.0, layout.y + 7.0], 0xFFE8_F4EC, false);

    draw_button(
        draw,
        layout.close_btn,
        "×",
        point_in(layout.close_btn, mouse),
        true,
        0xFFB5_3B3B,
    );

    fill(draw, layout.x + 6.0, layout.y + 25.0, 148.0, 134.0, 0xFF14_191E);
    let mut tooltip: Option<Vec<Text>> = None;

    for (vis_idx, rect) in layout.row_rects.iter().enumerate() {
        let idx = snap.scroll + vis_idx;
        let Some(offer) = snap.offers.get(idx) else {
            break;
        };
        let is_sel = idx == snap.selected;
        let is_hov = point_in(*rect, mouse);
        let bg = if is_sel {
            0xFF28_5C42
        } else if is_hov {
            0xFF2E_3842
        } else {
            0xFF23_2B32
        };
        fill(draw, rect[0], rect[1], rect[2], rect[3], 0xFF0E_1317);
        fill(
            draw,
            rect[0] + 1.0,
            rect[1] + 1.0,
            rect[2] - 2.0,
            rect[3] - 2.0,
            bg,
        );

        let max_a = item_stack_of(host, &offer.cost_a_id, 1)
            .and_then(|s| host.max_stack_size(s.item()))
            .unwrap_or(64);
        let eff_a = offer.effective_cost_a(max_a);
        if let Some(stack_a) = item_stack_of(host, &offer.cost_a_id, eff_a) {
            draw_offer_item(draw, &stack_a, rect[0] + 4.0, rect[1] + 2.0, Some(eff_a));
            if point_in([rect[0] + 4.0, rect[1] + 2.0, 16.0, 16.0], mouse) {
                let mut lines = tooltip_for_offer_item(host, &offer.cost_a_id, eff_a, None);
                if eff_a < offer.cost_a_count {
                    let tpl = tr(
                        host,
                        "gui.aldeoes_lite.discounted_from",
                        "Desconto de %s",
                    );
                    lines.push(Text::literal(tpl.replace("%s", &offer.cost_a_count.to_string())));
                }
                tooltip = Some(lines);
            }
        }
        if eff_a < offer.cost_a_count {
            let d = format!("-{}", offer.cost_a_count - eff_a);
            draw.text(&d, [rect[0] + 22.0, rect[1] + 6.0], 0xFF66_EE88, false);
        }

        if let Some(bid) = &offer.cost_b_id {
            if let Some(stack_b) = item_stack_of(host, bid, offer.cost_b_count) {
                draw_offer_item(
                    draw,
                    &stack_b,
                    rect[0] + 42.0,
                    rect[1] + 2.0,
                    Some(offer.cost_b_count),
                );
                if point_in([rect[0] + 42.0, rect[1] + 2.0, 16.0, 16.0], mouse) {
                    tooltip = Some(tooltip_for_offer_item(host, bid, offer.cost_b_count, None));
                }
            }
        }

        if offer.is_out_of_stock() {
            draw.text("✕", [rect[0] + 72.0, rect[1] + 6.0], 0xFFFF_5555, false);
        } else {
            draw.text("→", [rect[0] + 72.0, rect[1] + 6.0], 0xFF9E_C9B0, false);
        }

        if let Some(res) = offer_result_stack(host, offer) {
            draw_offer_item(
                draw,
                &res,
                rect[0] + 92.0,
                rect[1] + 2.0,
                Some(offer.result_count),
            );
            if point_in([rect[0] + 92.0, rect[1] + 2.0, 16.0, 16.0], mouse) {
                tooltip = Some(tooltip_for_offer_item(
                    host,
                    &offer.result_id,
                    offer.result_count,
                    offer.result_enchant.as_ref(),
                ));
            }
        }

        let left = (offer.max_uses - offer.uses).max(0);
        let left_s = format!("{left}");
        draw.text(
            &left_s,
            [rect[0] + 114.0, rect[1] + 6.0],
            if left == 0 { 0xFFFF_5555 } else { 0xFFCC_D4D8 },
            false,
        );
    }

    let can_up = snap.scroll > 0;
    let can_down = snap.scroll + VISIBLE_ROWS < snap.offers.len();
    draw_button(
        draw,
        layout.scroll_up_btn,
        "▲",
        point_in(layout.scroll_up_btn, mouse),
        can_up,
        0xFF3E_6B89,
    );
    draw_button(
        draw,
        layout.scroll_down_btn,
        "▼",
        point_in(layout.scroll_down_btn, mouse),
        can_down,
        0xFF3E_6B89,
    );

    // Live 3D villager portrait
    fill(draw, layout.x + 160.0, layout.y + 25.0, 108.0, 62.0, 0xFF10_151A);
    let mut vd = Compound::new();
    vd.insert("profession".into(), Tag::String(snap.profession.as_str().into()));
    vd.insert("level".into(), Tag::Int(snap.level.clamp(1, 5)));
    vd.insert("type".into(), Tag::String(snap.villager_type.as_str().into()));
    let mut vdata = Compound::new();
    vdata.insert("VillagerData".into(), Tag::Compound(vd));
    let entity = GuiEntity::with_data("minecraft:villager", vdata);
    let view = GuiEntityView::new(
        [layout.x + 160.0, layout.y + 25.0, layout.x + 268.0, layout.y + 87.0],
        26.0,
        0.04,
        GuiEntityLook::At(mouse),
    );
    let _ = draw.entity(&entity, view);

    // XP progress bar
    let bar_x = layout.x + 160.0;
    let bar_y = layout.y + 91.0;
    let bar_w = 108.0;
    let frac = xp_progress_fraction(snap.level, snap.xp);
    fill(draw, bar_x, bar_y, bar_w, 7.0, 0xFF0E_1317);
    fill(draw, bar_x + 1.0, bar_y + 1.0, (bar_w - 2.0) * frac, 5.0, 0xFF34_B866);
    let xp_label = format!("XP {}  (Nv. {})", snap.xp, snap.level);
    draw_text_centered(draw, &xp_label, [bar_x + bar_w * 0.5, bar_y + 10.0], 0xFFCC_D4D8);

    let sel_offer = snap.offers.get(snap.selected);
    let can_trade = sel_offer.is_some_and(|o| !o.is_out_of_stock());
    let trade_lbl = tr(host, "gui.aldeoes_lite.trade", "Trocar");
    let max_lbl = tr(host, "gui.aldeoes_lite.trade_max", "Máx.");
    let cycle_lbl = tr(host, "gui.aldeoes_lite.cycle_btn", "Trocar Ofertas (C)");
    draw_button(
        draw,
        layout.trade_btn,
        &trade_lbl,
        point_in(layout.trade_btn, mouse),
        can_trade,
        0xFF2E_8B57,
    );
    draw_button(
        draw,
        layout.max_btn,
        &max_lbl,
        point_in(layout.max_btn, mouse),
        can_trade,
        0xFF2E_7D99,
    );
    draw_button(
        draw,
        layout.cycle_btn,
        &cycle_lbl,
        point_in(layout.cycle_btn, mouse),
        snap.can_cycle,
        0xFF9C_6B2E,
    );

    if let Some(lines) = tooltip {
        let _ = draw.gui_tooltip(&lines, mouse);
    }
}

pub fn draw_vanilla_cycle_overlay(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    mouse: [f32; 2],
) -> [f32; 4] {
    let size = draw.size();
    let cx = ((size[0] - 276.0) * 0.5).floor();
    let cy = ((size[1] - 166.0) * 0.5).floor();
    let rect = [cx + 107.0, cy + 5.0, 56.0, 14.0];
    let lbl = tr(host, "gui.aldeoes_lite.cycle_short", "Ciclo (C)");
    draw_button(draw, rect, &lbl, point_in(rect, mouse), true, 0xFF9C_6B2E);
    rect
}

pub fn encode_balcao_snapshot(s: &BalcaoSnapshot) -> Vec<u8> {
    let mut b = Vec::new();
    let put_str = |buf: &mut Vec<u8>, st: &str| {
        let bytes = st.as_bytes();
        buf.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(bytes);
    };
    b.push(1);
    for c in s.pos {
        b.extend_from_slice(&c.to_le_bytes());
    }
    put_str(&mut b, &s.profession);
    put_str(&mut b, &s.villager_type);
    b.extend_from_slice(&s.level.to_le_bytes());
    b.extend_from_slice(&s.xp.to_le_bytes());
    b.extend_from_slice(&s.cured_count.to_le_bytes());
    b.extend_from_slice(&s.reputation.to_le_bytes());
    b.push(if s.can_cycle { 1 } else { 0 });
    b.extend_from_slice(&(s.offers.len() as u16).to_le_bytes());
    for o in &s.offers {
        put_str(&mut b, &o.cost_a_id);
        b.extend_from_slice(&o.cost_a_count.to_le_bytes());
        put_str(&mut b, o.cost_b_id.as_deref().unwrap_or(""));
        b.extend_from_slice(&o.cost_b_count.to_le_bytes());
        put_str(&mut b, &o.result_id);
        b.extend_from_slice(&o.result_count.to_le_bytes());
        if let Some((e, l)) = &o.result_enchant {
            put_str(&mut b, e);
            b.extend_from_slice(&l.to_le_bytes());
        } else {
            put_str(&mut b, "");
            b.extend_from_slice(&0i32.to_le_bytes());
        }
        b.extend_from_slice(&o.uses.to_le_bytes());
        b.extend_from_slice(&o.max_uses.to_le_bytes());
        b.extend_from_slice(&o.xp.to_le_bytes());
        b.extend_from_slice(&o.price_multiplier.to_le_bytes());
        b.extend_from_slice(&o.demand.to_le_bytes());
        b.extend_from_slice(&o.special_price_diff.to_le_bytes());
    }
    b
}

pub fn decode_balcao_snapshot(data: &[u8]) -> Option<BalcaoSnapshot> {
    let mut i = 0usize;
    let need = |idx: &usize, n: usize| data.get(*idx..(*idx + n));
    if *need(&i, 1)?.first()? != 1 {
        return None;
    }
    i += 1;
    let get_i32 = |idx: &mut usize| -> Option<i32> {
        let s = need(idx, 4)?;
        *idx += 4;
        Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    let get_u32 = |idx: &mut usize| -> Option<u32> {
        let s = need(idx, 4)?;
        *idx += 4;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    let get_f32 = |idx: &mut usize| -> Option<f32> {
        let s = need(idx, 4)?;
        *idx += 4;
        Some(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    let get_u16 = |idx: &mut usize| -> Option<u16> {
        let s = need(idx, 2)?;
        *idx += 2;
        Some(u16::from_le_bytes([s[0], s[1]]))
    };
    let get_str = |idx: &mut usize| -> Option<String> {
        let len = get_u16(idx)? as usize;
        let s = need(idx, len)?;
        *idx += len;
        String::from_utf8(s.to_vec()).ok()
    };

    let pos = [get_i32(&mut i)?, get_i32(&mut i)?, get_i32(&mut i)?];
    let profession = get_str(&mut i)?;
    let villager_type = get_str(&mut i)?;
    let level = get_i32(&mut i)?;
    let xp = get_i32(&mut i)?;
    let cured_count = get_u32(&mut i)?;
    let reputation = get_i32(&mut i)?;
    let can_cycle = *need(&i, 1)?.first()? != 0;
    i += 1;
    let count = get_u16(&mut i)? as usize;
    let mut offers = Vec::with_capacity(count);
    for _ in 0..count {
        let cost_a_id = get_str(&mut i)?;
        let cost_a_count = get_u32(&mut i)?;
        let cb = get_str(&mut i)?;
        let cost_b_count = get_u32(&mut i)?;
        let result_id = get_str(&mut i)?;
        let result_count = get_u32(&mut i)?;
        let ench = get_str(&mut i)?;
        let ench_lvl = get_i32(&mut i)?;
        let uses = get_i32(&mut i)?;
        let max_uses = get_i32(&mut i)?;
        let oxp = get_i32(&mut i)?;
        let price_multiplier = get_f32(&mut i)?;
        let demand = get_i32(&mut i)?;
        let special_price_diff = get_i32(&mut i)?;
        offers.push(TradeOffer {
            cost_a_id,
            cost_a_count,
            cost_b_id: if cb.is_empty() { None } else { Some(cb) },
            cost_b_count,
            result_id,
            result_count,
            result_enchant: if ench.is_empty() {
                None
            } else {
                Some((ench, ench_lvl))
            },
            uses,
            max_uses,
            xp: oxp,
            price_multiplier,
            demand,
            special_price_diff,
        });
    }
    Some(BalcaoSnapshot {
        pos,
        profession,
        villager_type,
        level,
        xp,
        cured_count,
        reputation,
        can_cycle,
        offers,
        selected: 0,
        scroll: 0,
    })
}
