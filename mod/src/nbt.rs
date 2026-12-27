//! Vanilla-compatible villager NBT helpers, item builders, and potion/stack codecs.

use aldeoes_lite_core::{
    MOD_ID, TradeOffer, VillagerState, level_name, profession_display_name, recalculate_discounts,
};
use mod_api::{Compound, Host, Identifier, ItemStack, Tag};

pub const VILLAGER_ITEM_ID: &str = "aldeoes_lite:aldeao";
pub const CUSTOM_DATA_KEY: &str = "minecraft:custom_data";
pub const VILLAGER_NBT_KEY: &str = "Villager";
pub const VANILLA_ARMOR_KEYS: [&str; 4] = ["head", "chest", "legs", "feet"];

pub fn get_str(c: &Compound, key: &str) -> Option<String> {
    match c.get(&key.into()) {
        Some(Tag::String(s)) => Some(s.to_string_lossy()),
        _ => None,
    }
}

pub fn get_i32(c: &Compound, key: &str) -> Option<i32> {
    match c.get(&key.into()) {
        Some(Tag::Int(n)) => Some(*n),
        Some(Tag::Short(n)) => Some(*n as i32),
        Some(Tag::Byte(n)) => Some(*n as i32),
        Some(Tag::Long(n)) => Some(*n as i32),
        _ => None,
    }
}

pub fn get_u64(c: &Compound, key: &str) -> Option<u64> {
    match c.get(&key.into()) {
        Some(Tag::Long(n)) => Some(*n as u64),
        Some(Tag::Int(n)) => Some(*n as u64),
        _ => None,
    }
}

pub fn get_f32(c: &Compound, key: &str) -> Option<f32> {
    match c.get(&key.into()) {
        Some(Tag::Float(n)) => Some(f32::from_bits(*n)),
        Some(Tag::Double(n)) => Some(f64::from_bits(*n) as f32),
        _ => None,
    }
}

pub fn get_compound<'a>(c: &'a Compound, key: &str) -> Option<&'a Compound> {
    match c.get(&key.into()) {
        Some(Tag::Compound(sub)) => Some(sub),
        _ => None,
    }
}

pub fn get_list<'a>(c: &'a Compound, key: &str) -> Option<&'a [Tag]> {
    match c.get(&key.into()) {
        Some(Tag::List(items)) => Some(items.as_slice()),
        _ => None,
    }
}

pub fn item_stack_of(host: &dyn Host, id: &str, count: u32) -> Option<ItemStack> {
    let ident = Identifier::parse(id).ok()?;
    let key = host.item_key(&ident)?;
    ItemStack::new(key, count.max(1))
}

pub fn enchanted_book_stack(host: &dyn Host, ench_id: &str, level: i32) -> Option<ItemStack> {
    let mut stack = item_stack_of(host, "minecraft:enchanted_book", 1)?;
    let mut stored = Compound::new();
    stored.insert(ench_id.into(), Tag::Int(level));
    let mut patch = Compound::new();
    patch.insert("minecraft:stored_enchantments".into(), Tag::Compound(stored));
    let _ = stack.apply_components(&patch);
    Some(stack)
}

pub fn offer_result_stack(host: &dyn Host, offer: &TradeOffer) -> Option<ItemStack> {
    if offer.result_id == "minecraft:enchanted_book" {
        if let Some((ench, lvl)) = &offer.result_enchant {
            return enchanted_book_stack(host, ench, *lvl);
        }
    }
    item_stack_of(host, &offer.result_id, offer.result_count)
}

pub fn is_villager_item(host: &dyn Host, stack: &ItemStack) -> bool {
    stack.item().id(host) == VILLAGER_ITEM_ID
}

pub fn is_weakness_potion(host: &dyn Host, stack: &ItemStack) -> bool {
    let id = stack.item().id(host);
    if !matches!(
        id.as_str(),
        "minecraft:potion" | "minecraft:splash_potion" | "minecraft:lingering_potion"
    ) {
        return false;
    }
    let Some(comps) = stack.components() else {
        return false;
    };
    let Some(pc) = get_compound(comps.as_nbt(), "minecraft:potion_contents") else {
        return false;
    };
    matches!(
        get_str(pc, "potion").as_deref(),
        Some("minecraft:weakness" | "minecraft:long_weakness")
    )
}

pub fn extract_villager_nbt(stack: &ItemStack) -> Compound {
    if let Some(comps) = stack.components() {
        if let Some(cd) = get_compound(comps.as_nbt(), CUSTOM_DATA_KEY) {
            if let Some(v) = get_compound(cd, VILLAGER_NBT_KEY) {
                return v.clone();
            }
        }
    }
    Compound::new()
}

pub fn build_villager_item(host: &dyn Host, villager_nbt: &Compound) -> Option<ItemStack> {
    let mut stack = item_stack_of(host, VILLAGER_ITEM_ID, 1)?;
    let state = parse_villager_state(villager_nbt);

    let mut cd = Compound::new();
    cd.insert(VILLAGER_NBT_KEY.into(), Tag::Compound(villager_nbt.clone()));

    let mut patch = Compound::new();
    patch.insert(CUSTOM_DATA_KEY.into(), Tag::Compound(cd));

    let display = if let Some(custom) = &state.custom_name {
        custom.clone()
    } else if state.is_baby() {
        "Bebê Aldeão".to_string()
    } else if state.profession != "minecraft:none" {
        profession_display_name(&state.profession).to_string()
    } else {
        "Aldeão".to_string()
    };
    patch.insert("minecraft:custom_name".into(), Tag::String(display.as_str().into()));

    let mut lore_items = vec![Tag::String(
        format!(
            "{} ({})",
            profession_display_name(&state.profession),
            level_name(state.level)
        )
        .as_str()
        .into(),
    )];
    if state.cured_count > 0 {
        lore_items.push(Tag::String(
            format!("Purificado {}×", state.cured_count).as_str().into(),
        ));
    }
    lore_items.push(Tag::String(format!("@{MOD_ID}").as_str().into()));
    patch.insert("minecraft:lore".into(), Tag::List(lore_items));

    let _ = stack.apply_components(&patch);
    Some(stack)
}

pub fn sanitize_for_summon(raw: &Compound) -> Compound {
    let mut out = raw.clone();
    for key in [
        "Pos",
        "Motion",
        "Rotation",
        "UUID",
        "SleepingX",
        "SleepingY",
        "SleepingZ",
        "HurtTime",
        "FallDistance",
        "Fire",
        "OnGround",
        "PortalCooldown",
        "Brain",
        "id",
    ] {
        out.remove(&key.into());
    }
    out
}

fn parse_enchant_from_components(c: &Compound) -> Option<(String, i32)> {
    let comps = get_compound(c, "components")?;
    let stored = get_compound(comps, "minecraft:stored_enchantments")?;
    for (k, v) in stored {
        if let Tag::Int(lvl) = v {
            return Some((k.to_string_lossy(), *lvl));
        }
    }
    None
}

fn parse_offer(c: &Compound) -> Option<TradeOffer> {
    let buy = get_compound(c, "buy")?;
    let cost_a_id = get_str(buy, "id")?;
    let cost_a_count = get_i32(buy, "count").unwrap_or(1).max(1) as u32;

    let (cost_b_id, cost_b_count) = match get_compound(c, "buyB") {
        Some(buy_b) => match get_str(buy_b, "id") {
            Some(id) if !id.is_empty() && id != "minecraft:air" => {
                (Some(id), get_i32(buy_b, "count").unwrap_or(1).max(1) as u32)
            }
            _ => (None, 0),
        },
        None => (None, 0),
    };

    let sell = get_compound(c, "sell")?;
    let result_id = get_str(sell, "id")?;
    let result_count = get_i32(sell, "count").unwrap_or(1).max(1) as u32;
    let result_enchant = parse_enchant_from_components(sell);

    Some(TradeOffer {
        cost_a_id,
        cost_a_count,
        cost_b_id,
        cost_b_count,
        result_id,
        result_count,
        result_enchant,
        uses: get_i32(c, "uses").unwrap_or(0),
        max_uses: get_i32(c, "maxUses").unwrap_or(12).max(1),
        xp: get_i32(c, "xp").unwrap_or(1),
        price_multiplier: get_f32(c, "priceMultiplier").unwrap_or(0.05),
        demand: get_i32(c, "demand").unwrap_or(0),
        special_price_diff: get_i32(c, "specialPrice").unwrap_or(0),
    })
}

fn encode_offer(o: &TradeOffer) -> Compound {
    let mut buy = Compound::new();
    buy.insert("id".into(), Tag::String(o.cost_a_id.as_str().into()));
    buy.insert("count".into(), Tag::Int(o.cost_a_count as i32));

    let mut sell = Compound::new();
    sell.insert("id".into(), Tag::String(o.result_id.as_str().into()));
    sell.insert("count".into(), Tag::Int(o.result_count as i32));
    if let Some((ench, lvl)) = &o.result_enchant {
        let mut stored = Compound::new();
        stored.insert(ench.as_str().into(), Tag::Int(*lvl));
        let mut comps = Compound::new();
        comps.insert("minecraft:stored_enchantments".into(), Tag::Compound(stored));
        sell.insert("components".into(), Tag::Compound(comps));
    }

    let mut c = Compound::new();
    c.insert("buy".into(), Tag::Compound(buy));
    if let Some(bid) = &o.cost_b_id {
        let mut buy_b = Compound::new();
        buy_b.insert("id".into(), Tag::String(bid.as_str().into()));
        buy_b.insert("count".into(), Tag::Int(o.cost_b_count as i32));
        c.insert("buyB".into(), Tag::Compound(buy_b));
    }
    c.insert("sell".into(), Tag::Compound(sell));
    c.insert("uses".into(), Tag::Int(o.uses));
    c.insert("maxUses".into(), Tag::Int(o.max_uses));
    c.insert("xp".into(), Tag::Int(o.xp));
    c.insert("priceMultiplier".into(), Tag::Float(o.price_multiplier.to_bits()));
    c.insert("demand".into(), Tag::Int(o.demand));
    c.insert("specialPrice".into(), Tag::Int(o.special_price_diff));
    c.insert("rewardExp".into(), Tag::Byte(1));
    c
}

pub fn parse_villager_state(nbt: &Compound) -> VillagerState {
    let mut state = VillagerState::default();
    if let Some(vd) = get_compound(nbt, "VillagerData") {
        if let Some(p) = get_str(vd, "profession") {
            state.profession = p;
        }
        if let Some(l) = get_i32(vd, "level") {
            state.level = l.clamp(1, 5);
        }
        if let Some(t) = get_str(vd, "type") {
            state.villager_type = t;
        }
    }
    state.xp = get_i32(nbt, "Xp").unwrap_or(0);
    state.age = get_i32(nbt, "Age").unwrap_or(0);
    state.cured_count = get_i32(nbt, "CuredCount").unwrap_or(0).max(0) as u32;
    state.custom_name = get_str(nbt, "CustomName").map(|s| s.trim_matches('"').to_string());

    let mut rep = 0i32;
    if let Some(gossips) = get_list(nbt, "Gossips") {
        for g in gossips {
            if let Tag::Compound(gc) = g {
                let kind = get_str(gc, "Type").unwrap_or_default();
                let val = get_i32(gc, "Value").unwrap_or(0);
                match kind.as_str() {
                    "major_positive" => rep += val * 5,
                    "minor_positive" | "trading" => rep += val,
                    _ => {}
                }
            }
        }
    }
    state.reputation = rep;

    if let Some(offers_c) = get_compound(nbt, "Offers") {
        if let Some(recipes) = get_list(offers_c, "Recipes") {
            for r in recipes {
                if let Tag::Compound(rc) = r {
                    if let Some(o) = parse_offer(rc) {
                        state.offers.push(o);
                    }
                }
            }
        }
    }
    state
}

pub fn write_villager_state(base: &Compound, state: &VillagerState) -> Compound {
    let mut out = base.clone();

    let mut vd = get_compound(&out, "VillagerData").cloned().unwrap_or_default();
    vd.insert("profession".into(), Tag::String(state.profession.as_str().into()));
    vd.insert("level".into(), Tag::Int(state.level.clamp(1, 5)));
    vd.insert("type".into(), Tag::String(state.villager_type.as_str().into()));
    out.insert("VillagerData".into(), Tag::Compound(vd));

    out.insert("Xp".into(), Tag::Int(state.xp));
    out.insert("Age".into(), Tag::Int(state.age));
    out.insert("CuredCount".into(), Tag::Int(state.cured_count as i32));

    let recipes: Vec<Tag> = state
        .offers
        .iter()
        .map(|o| Tag::Compound(encode_offer(o)))
        .collect();
    let mut offers_c = Compound::new();
    offers_c.insert("Recipes".into(), Tag::List(recipes));
    out.insert("Offers".into(), Tag::Compound(offers_c));

    out
}

pub fn apply_cure_bonus(base: &Compound) -> Compound {
    let mut state = parse_villager_state(base);
    state.cured_count = state.cured_count.saturating_add(1);
    let mut out = base.clone();
    let mut gossips = get_list(&out, "Gossips")
        .map(|s| s.to_vec())
        .unwrap_or_default();
    let mut major = Compound::new();
    major.insert("Type".into(), Tag::String("major_positive".into()));
    major.insert("Value".into(), Tag::Int(20));
    gossips.push(Tag::Compound(major));
    let mut minor = Compound::new();
    minor.insert("Type".into(), Tag::String("minor_positive".into()));
    minor.insert("Value".into(), Tag::Int(25));
    gossips.push(Tag::Compound(minor));
    out.insert("Gossips".into(), Tag::List(gossips));
    out.insert("CuredCount".into(), Tag::Int(state.cured_count as i32));

    let mut refreshed = parse_villager_state(&out);
    recalculate_discounts(&mut refreshed.offers, refreshed.reputation);
    write_villager_state(&out, &refreshed)
}

pub fn build_block_item_lore(nbt: &Compound) -> Vec<Tag> {
    let mut lines = Vec::new();
    for key in ["Villager", "Villager1", "Villager2"] {
        if let Some(v_nbt) = get_compound(nbt, key) {
            let st = parse_villager_state(v_nbt);
            lines.push(Tag::String(
                format!(
                    "{} ({})",
                    profession_display_name(&st.profession),
                    level_name(st.level)
                )
                .as_str()
                .into(),
            ));
        }
    }
    if let Some(ws) = get_str(nbt, "Workstation") {
        let bare = ws.strip_prefix("minecraft:").unwrap_or(&ws);
        lines.push(Tag::String(bare.replace('_', " ").as_str().into()));
    }
    if let Some(crop) = get_str(nbt, "Crop") {
        let bare = crop.strip_prefix("minecraft:").unwrap_or(&crop);
        lines.push(Tag::String(bare.replace('_', " ").as_str().into()));
    }
    lines.push(Tag::String(format!("@{MOD_ID}").as_str().into()));
    lines
}

pub fn encode_stack_full(host: &dyn Host, stack: &ItemStack) -> Compound {
    stack
        .to_nbt(host)
        .unwrap_or_else(|| encode_simple_stack(host, stack))
}

pub fn decode_stack_full(host: &dyn Host, c: &Compound) -> Option<ItemStack> {
    ItemStack::from_saved_nbt(host, c).or_else(|| decode_simple_stack(host, c))
}

pub fn encode_simple_stack(host: &dyn Host, stack: &ItemStack) -> Compound {
    let mut c = Compound::new();
    c.insert("id".into(), Tag::String(stack.item().id(host).as_str().into()));
    c.insert("count".into(), Tag::Int(stack.count() as i32));
    c
}

/// Removes `auto_balcao` read-only preview slots (`0..3`) before serializing to item data,
/// returning `true` when at least one real stored item remains.
pub fn strip_auto_balcao_preview_items(be_data: &mut Compound, is_auto_balcao: bool) -> bool {
    let Some(items_slice) = get_list(be_data, "Items") else {
        return false;
    };
    let mut kept = Vec::with_capacity(items_slice.len());
    for entry in items_slice {
        if let Tag::Compound(c) = entry {
            let slot = get_i32(c, "Slot").unwrap_or(-1);
            if is_auto_balcao && (0..3).contains(&slot) {
                continue;
            }
            if let Some(id) = get_str(c, "id") {
                if !id.is_empty() && id != "minecraft:air" {
                    kept.push(Tag::Compound(c.clone()));
                }
            }
        }
    }
    let has_real = !kept.is_empty();
    if is_auto_balcao {
        if kept.is_empty() {
            be_data.remove(&"Items".into());
        } else {
            be_data.insert("Items".into(), Tag::List(kept));
        }
    }
    has_real
}

pub fn decode_simple_stack(host: &dyn Host, c: &Compound) -> Option<ItemStack> {
    let id = get_str(c, "id")?;
    if id.is_empty() || id == "minecraft:air" {
        return None;
    }
    let count = get_i32(c, "count").unwrap_or(1).max(1) as u32;
    item_stack_of(host, &id, count)
}
