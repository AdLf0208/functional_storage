//! Game-side glue for Functional Storage slice 1 (the 1x1 storage drawers).
//!
//! [`crate::runtime`] is the pure engine; this module is the only place that reads the game and
//! writes it back: the block entity's saved compound and view slot, the one-slot menu and its
//! screen, the insert/sweep/lock clicks, the break-and-place contents, the comparator reading and
//! the `/functionalstorage info` readout.
//!
//! The pin's container slot is one `ItemStack` (at most a stack), while a drawer holds up to 2048.
//! The block entity's saved compound keeps the true amount and the stored stack (components
//! included); the container slot is a proportional view of it (`runtime::Drawer::view_count`). Every
//! external change of that slot (a hopper, a menu take) is reconciled in the block entity's tick
//! (`runtime::Drawer::sync_view`).
//!
//! A broken drawer's contents ride its item component (`functionalstorage:drawer`):
//! `break_block`/`explosion_detonate` read the block entity before it goes and stash the **whole
//! reconciled amount** plus the upgrade stacks (the container is declared
//! `block_container_keeps_contents`, so nothing scatters beside the drop), `loot_drops` attaches
//! the stash to the drawer item drop, and `ItemPart::on_block_placed_by` restores it.
//!
//! The 0.2.0 package replaced the retired `.hnmod` bundle; the mapping from the old hook helpers to
//! this module is in `notes.md` under `## Migration to the SDK format`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mod_api::{
    AnalogOutputEvent, AttachmentCodec, AttachmentError, AttachmentType, BlockEntityPart,
    BlockEntityRef, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTickReply,
    BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockPart, BlockSignalEvent, BlockState,
    Capability, ClientHost, Command, CommandArgumentValue, Component, Compound, Direction, FLUIDS,
    Flow, FluidResource, FluidStack, Hand, HasAnalogOutputEvent, Holder, Host, HostBlockStates,
    HostSide, HostTransaction, ITEM_FLUIDS, ITEMS, Identifier, Ingredient, InteractionResult,
    ItemDisplayContext, ItemKey, ItemPart, ItemPlace, ItemResource, ItemStack, LevelHost, LevelRef,
    MenuContainer, MenuPart, MenuSlotRulesEvent, ModContainer, NeighbourUpdate,
    OnBlockPlacedByEvent, PlacementSource, PlayerRef, RecipeInput, Registrar, ResourceHandler,
    RunModCommandEvent, Screen, ScreenDrawEvent, ScreenEvent, ServerHost, ServerTickEvent,
    ServerTickPhase, StateForPlacementEvent, Tag, Tags, Text, Transaction,
};

use crate::runtime::{
    COLLECTOR_ITEMS, CONTROLLER_ENTRIES, ControllerEntry, ControllerFluidEntry, Drawer,
    EnderUtility, FluidDrawer, FluidRules, FluidSlot, LinkedDrawer, MOVE_FLUID_PER_OP,
    MOVE_ITEMS_PER_OP, Tier, UPGRADE_SLOTS, UpgradeKind, capacity, chain_from_edges,
    controller_entries, controller_fluid_entries, controller_fluid_text, controller_total,
    drain_target, drawer_shape, ender_utility_pass, fill_order, generate_due, generated_fluid,
    is_compacting, is_drawer2, pull_fluid_targets, push_fluid_sources, take_deltas, upgrade_due,
    upgrade_kind, void_consumed,
};

/// The menu type the carried content declares (`data/functionalstorage/horizon/menu/drawer.json`).
pub const DRAWER_MENU: &str = "functionalstorage:drawer";
/// The compacting drawer's menu type.
pub const COMPACTING_MENU: &str = "functionalstorage:compacting";
/// The simple compacting drawer's menu type (two views and three upgrades).
pub const SIMPLE_COMPACTING_MENU: &str = "functionalstorage:simple_compacting";
/// The fluid drawer's menu type (four upgrade slots, no item views).
pub const FLUID_MENU: &str = "functionalstorage:fluid_drawer";
/// The armory cabinet's menu type (its 8x4 window of one-item slots).
pub const ARMORY_MENU: &str = "functionalstorage:armory";
/// The ender drawer's menu type (its one shared view and the lock).
pub const ENDER_MENU: &str = "functionalstorage:ender";
/// The item component carrying a broken drawer's contents.
pub const DRAWER_COMPONENT: &str = "functionalstorage:drawer";
/// The storage controller's block, menu and block entity type path.
pub const CONTROLLER_BLOCK: &str = "functionalstorage:storage_controller";
pub const CONTROLLER_MENU: &str = "functionalstorage:controller";
const CONTROLLER_TYPE: &str = "controller";
/// The controller extension: a second block that opens the controller's
/// aggregation (upstream `StorageControllerExtensionTile` delegates to it).
pub const CONTROLLER_EXTENSION_BLOCK: &str = "functionalstorage:controller_extension";
pub const CONTROLLER_EXTENSION_MENU: &str = "functionalstorage:controller_extension";
const CONTROLLER_EXTENSION_TYPE: &str = "controller_extension";
/// The linking tool and the item component that remembers its controller.
pub const LINKING_TOOL: &str = "functionalstorage:linking_tool";
pub const LINKING_COMPONENT: &str = "functionalstorage:linking";
/// The controller's saved keys: the linked positions (a list of `[x, y, z]`), the
/// controller a linking tool points at (`controller`), the source of each
/// rendered entry (`e0`..`e15`, as `[x, y, z, slot]`) and its shown count (`v0`..`v15`).
const KEY_LINKS: &str = "links";
const KEY_CONTROLLER: &str = "controller";
/// The controller's linking range, saved by its tick from the storage upgrades
/// in its menu slots (upstream `getStorageMultiplier`).
const KEY_RANGE: &str = "range";
/// The block entity type's path, in this mod's namespace.
const DRAWER_TYPE: &str = "drawer";
/// The block entity's saved keys.
const KEY_ITEM: &str = "item";
const KEY_AMOUNT: &str = "amount";
const KEY_LOCKED: &str = "locked";
const KEY_LIMIT: &str = "limit";
const KEY_ITEM1: &str = "item1";
const KEY_AMOUNT1: &str = "amount1";
const KEY_ITEM2: &str = "item2";
const KEY_AMOUNT2: &str = "amount2";
const KEY_ITEM3: &str = "item3";
const KEY_AMOUNT3: &str = "amount3";
const KEY_UPGRADE: &str = "upgrade";
/// A framed drawer's style: upstream `FramedDrawerModelData`'s saved compound
/// (`particle`, `side`, `front`, `front_divider`, each a block item id).
const KEY_STYLE: &str = "style";
/// The game's own tank list on a block entity: a list of `{Fluid, Amount}`
/// compounds (`native_fluids.rs::read_tanks`).
const KEY_FLUIDS: &str = "fluids";
const KEY_FLUID: &str = "Fluid";
const KEY_FLUID_AMOUNT: &str = "Amount";
/// A fluid drawer's per-tank lock filters (upstream `BigFluidHandler.filterStack`):
/// one fluid id per tank saved when the drawer is locked, `minecraft:empty` for none.
const KEY_LOCKED_FLUIDS: &str = "locked_fluids";
/// The saved creative-vending flag: the upgrade slots are the source of truth,
/// but the tick reconciles a menu take before it re-reads them, so the flag
/// rides the compound like `locked` (and the drop component).
const KEY_CREATIVE: &str = "creative";

/// The ender drawer's frequency key: the string every drawer of that frequency
/// shares (upstream `EnderDrawerTile.frequency`).
const KEY_FREQUENCY: &str = "frequency";

/// The view count an ender drawer last rendered into its container slot: the
/// baseline its next reconcile reads the slot against (several drawers show
/// one shared amount, so the amount itself is not that baseline).
const KEY_LAST_VIEW: &str = "view";

/// The shared ender handler's void flag (upstream `EnderInventoryHandler.NBT_VOID`).
const KEY_VOID: &str = "void";
/// The shared ender handler's creative-take flag: a creative utility upgrade
/// installed in any drawer of the frequency keeps the shared amount through
/// takes (upstream has no such rule; its handler is never creative).
const KEY_VENDS: &str = "vends";
/// A compacting tier's saved factor and last rendered count, per view slot.
const KEY_NEED: [&str; 3] = ["need0", "need1", "need2"];
const KEY_VIEW: [&str; 3] = ["view0", "view1", "view2"];
/// The client tag's marker that this front is a compacting drawer.
const KEY_COMPACTING: &str = "compacting";
/// Upstream's storage-upgrade slot count on a compacting drawer
/// (`CompactingDrawerTile.getStorageSlotAmount`).
const COMPACTING_UPGRADE_SLOTS: usize = 3;
/// The controller's storage-upgrade slots (upstream
/// `StorageControllerTile.getStorageSlotAmount`): their levels set its linking range.
const CONTROLLER_UPGRADE_SLOTS: usize = 4;
/// How long an unconsumed break stash is kept before the server tick drops it.
const STASH_LIFETIME: Duration = Duration::from_secs(2);
/// How many ticks a comparator reading is kept without its drawer ticking (10 s).
const SIGNAL_LIFETIME: u64 = 200;
/// Upstream's double-click window for the whole-inventory sweep.
const SWEEP_WINDOW: Duration = Duration::from_millis(300);
/// Upstream's `removeTicks`: a left click on a drawer's front is handled once every three ticks.
const TAKE_COOLDOWN_TICKS: u64 = 3;

/// The twenty drawers' paths (the block entity type's `blocks` list), without the namespace.
const DRAWER_PATHS: &[&str] = &[
    "oak_1",
    "spruce_1",
    "birch_1",
    "jungle_1",
    "acacia_1",
    "dark_oak_1",
    "crimson_1",
    "warped_1",
    "mangrove_1",
    "cherry_1",
    "oak_2",
    "spruce_2",
    "birch_2",
    "jungle_2",
    "acacia_2",
    "dark_oak_2",
    "crimson_2",
    "warped_2",
    "mangrove_2",
    "cherry_2",
    "oak_4",
    "spruce_4",
    "birch_4",
    "jungle_4",
    "acacia_4",
    "dark_oak_4",
    "crimson_4",
    "warped_4",
    "mangrove_4",
    "cherry_4",
    "compacting_drawer",
    "simple_compacting_drawer",
    "fluid_1",
    "fluid_2",
    "fluid_4",
    "ender_drawer",
    "framed_1",
    "framed_2",
    "framed_4",
];

/// A broken drawer's contents, waiting for its loot drop.
struct Stash {
    dimension: String,
    pos: [i32; 3],
    data: Compound,
    at: Instant,
}

/// One drawer's last comparator answer (and redstone-upgrade answer), and the tick it was read at.
#[derive(Clone, Copy)]
struct Signal {
    value: i32,
    upgrade: Option<i32>,
    seen: u64,
}

/// The glue's per-session state: the break stash, the comparators waiting for an answer refresh,
/// the tick counter and the last whole-inventory insert attempt of each player.
#[derive(Default)]
pub struct Core {
    stash: Vec<Stash>,
    /// `(level, pos, has-redstone-upgrade)` whose signal answer changed; refreshed at
    /// `level_tick_post`.
    output: Vec<(LevelRef, [i32; 3], bool)>,
    /// The last comparator answer of each drawer, by `(dimension, pos)`.
    signal: HashMap<(String, [i32; 3]), Signal>,
    tick: u64,
    /// The last whole-inventory insert attempt of each player (300 ms).
    last_click: HashMap<u128, Instant>,
    /// The tick each drawer was last left-clicked at, by `(dimension, pos)` (upstream's
    /// `removeTicks`).
    take: HashMap<(String, [i32; 3]), u64>,
    /// The fluid drawers that ticked this tick, with their level: their upgrade slots
    /// are read and their generating upgrades worked at `level_tick_post`, where the
    /// game's fluid capability answers (a block entity is out of the world in its own
    /// tick, `native_fluids.rs`).
    fluid_drawers: Vec<(LevelRef, [i32; 3])>,
}

static STATE: Mutex<Option<Core>> = Mutex::new(None);

/// The shared state; a poisoned lock is fatal, never silently recovered.
fn core() -> std::sync::MutexGuard<'static, Option<Core>> {
    STATE
        .lock()
        .expect("the drawer state lock is never held across a panic")
}

/// Whether `block` is a drawer this slice implements.
fn is_drawer(block: &str) -> bool {
    crate::runtime::is_drawer(block)
}

// ---------------------------------------------------------------------------
// Declarations
// ---------------------------------------------------------------------------

/// The 1x2 drawers' menu type (six slots: two views and four upgrades).
pub const DRAWER2_MENU: &str = "functionalstorage:drawer2";
/// The 2x2 drawers' menu type (eight slots: four views and four upgrades).
pub const DRAWER4_MENU: &str = "functionalstorage:drawer4";

/// How many upgrade slots a drawer block carries: upstream's four storage
/// slots on the plain drawers, three on the compacting drawer, and the ender
/// drawer's three utility slots (its storage slot amount is 0 - the handler's
/// limit ignores upgrades).
fn upgrade_slots(block: &str) -> usize {
    if crate::runtime::is_ender(block) {
        crate::runtime::ENDER_UTILITY_SLOTS
    } else if is_compacting(block) {
        COMPACTING_UPGRADE_SLOTS
    } else {
        UPGRADE_SLOTS
    }
}

/// Declare the drawers: one block entity type covering all of them, a container and menu
/// each (the 1x2s get a second view slot), the block-entity Part (which answers the block
/// moments too), and the item Parts that restore a placed drawer's contents. The
/// `functionalstorage:custom_compacting` recipe type registers here too: the compacting
/// drawer reads its six carried recipes to build a tier chain.
pub fn declare(r: &mut dyn Registrar) {
    let kind = r
        .block_entity_type(DRAWER_TYPE)
        .blocks(DRAWER_PATHS)
        .build();
    for block in crate::runtime::DRAWER_BLOCKS
        .iter()
        .chain(crate::runtime::DRAWER2_BLOCKS)
        .chain(crate::runtime::DRAWER4_BLOCKS)
        .chain(crate::runtime::COMPACTING_BLOCKS)
        .chain(crate::runtime::SIMPLE_COMPACTING_BLOCKS)
        .chain(crate::runtime::FLUID_BLOCKS)
        .chain([&crate::runtime::ENDER_BLOCK])
        .chain(crate::runtime::FRAMED_BLOCKS)
    {
        let key = r.block_key(block);
        r.block_container(&key, container_for(block));
        if keeps_contents(block) {
            r.block_container_keeps_contents(&key);
        }
        // A fluid drawer is the same block entity with the pin's fluid tanks:
        // the capacity is declared once here (upstream scales it with storage
        // upgrades; `ModFluidTanks` has no per-upgrade hook at this pin).
        if let Some((tanks, base)) = crate::runtime::fluid_shape(block) {
            r.block_fluids(
                &key,
                fluid_tanks(tanks, crate::runtime::fluid_capacity(base)),
            );
        }
        // Bind the key first: `item_part(r.item_key(id), part)` is two mutable borrows of the
        // registrar.
        let item = r.item_key(block);
        r.item_part(item, Placed);
    }
    r.register_recipe_type("custom_compacting");
    r.register_raw_recipe_serializer("custom_compacting", "functionalstorage:custom_compacting");
    // The framed style recipe is a crafting kind: the crafting engine asks it
    // for every grid, and it matches the framed drawer plus two block items.
    r.register_crafting_recipe_serializer("framed_recipe", FramedRecipeKind);
    // Without the Part the drawers would sit inert, so a refusal must stop the registration
    // instead of loading a half-working mod; only our own duplicate declaration can refuse here.
    r.block_entity_part(&kind, DrawerPart)
        .expect("the drawer Part attaches to the type this mod just declared");
    // The storage controller: its own block entity type, a menu-only container (the
    // entries it renders are not automation storage; the linked drawers stay hopper
    // targets themselves), and the Part that aggregates them into the menu.
    let controller_kind = r
        .block_entity_type(CONTROLLER_TYPE)
        .blocks(&["storage_controller"])
        .build();
    let controller_key = r.block_key(CONTROLLER_BLOCK);
    r.block_container(&controller_key, controller_container());
    // The controller's entries are views of the linked drawers and its upgrade slots
    // travel in its drop: nothing of its container scatters on removal.
    r.block_container_keeps_contents(&controller_key);
    // Its item restores the stashed upgrade stacks on placement (the same Part
    // the drawers use; its controller branch handles them).
    let controller_item = r.item_key(CONTROLLER_BLOCK);
    r.item_part(controller_item, Placed);
    r.block_entity_part(&controller_kind, ControllerPart)
        .expect("the controller Part attaches to the type this mod just declared");
    // The controller is a fluid handler too (upstream `ControllerFluidHandler`):
    // every tank of its linked fluid drawers, answered per position.
    r.block_entity_capability(&FLUIDS, &controller_kind, |_host, at| {
        let handler: Box<dyn ResourceHandler<FluidResource>> = Box::new(ControllerFluids {
            controller: Some(at.pos),
        });
        Some(handler)
    });
    // The controller extension: the same aggregation opened from a second block
    // (upstream `StorageControllerExtensionTile` delegates to its controller).
    let extension_kind = r
        .block_entity_type(CONTROLLER_EXTENSION_TYPE)
        .blocks(&["controller_extension"])
        .build();
    let extension_key = r.block_key(CONTROLLER_EXTENSION_BLOCK);
    r.block_container(&extension_key, extension_container());
    // Its entries are the controller's views, never its own storage.
    r.block_container_keeps_contents(&extension_key);
    r.block_entity_part(&extension_kind, ExtensionPart)
        .expect("the extension Part attaches to the type this mod just declared");
    // The extension is a fluid handler too: upstream `StorageControllerExtensionTile.getFluidHandler`
    // delegates to its controller (and answers null without one), so a bucket on the extension
    // works the same aggregated tanks at a second position.
    r.block_entity_capability(&FLUIDS, &extension_kind, |host, at| {
        let controller = host
            .block_entity(at.level, at.pos)
            .and_then(|entity| entity.data(&*host))
            .and_then(|nbt| controller_of(&nbt));
        let handler: Box<dyn ResourceHandler<FluidResource>> =
            Box::new(ControllerFluids { controller });
        Some(handler)
    });
    // The armory cabinet: its own block entity, its 8x4 window of one-item
    // slots (kept on break: the contents ride its drop), the Part that keeps
    // one certified item per slot and the menu Part that filters placement.
    let armory_kind = r
        .block_entity_type(ARMORY_TYPE)
        .blocks(&["armory_cabinet"])
        .build();
    let armory_key = r.block_key(crate::runtime::ARMORY_BLOCK);
    r.block_container(&armory_key, armory_container());
    r.block_container_keeps_contents(&armory_key);
    let armory_item = r.item_key(crate::runtime::ARMORY_BLOCK);
    r.item_part(armory_item, Placed);
    r.block_entity_part(&armory_kind, ArmoryPart)
        .expect("the armory Part attaches to the type this mod just declared");
    r.menu_part(ARMORY_MENU, ArmoryMenuPart);
}

/// Whether a drawer's container contents are carried by the mod's own drop
/// instead of being scattered when the block is removed
/// (`DefaultCapabilitiesRegistrar::block_container_keeps_contents`).
///
/// Every drawer's container slots - the big views and the menu-only upgrade
/// slots - travel in the drawer item's component (as upstream's whole-tile NBT
/// does). The engine scatters every declared container's slots on removal
/// unless the block is declared kept, so a scattering drawer would duplicate an
/// installed upgrade (one loose item plus the one the drop restores) and split
/// the stored amount between the item and the loose views.
fn keeps_contents(block: &str) -> bool {
    is_drawer(block) || crate::runtime::is_fluid_drawer(block)
}

/// The item view slots of a drawer block: none for a fluid drawer, whose
/// container is its upgrade slots alone (upstream `FluidDrawerTile.getItemHandler`
/// answers null).
fn view_count(block: &str) -> usize {
    if crate::runtime::is_fluid_drawer(block) {
        0
    } else if is_compacting(block) {
        crate::runtime::compacting_views(block)
    } else {
        drawer_shape(block).0
    }
}

/// The view slots plus the upgrade slots behind a drawer, and its menu: hoppers reach
/// only the views (every face lists them); the upgrade slots are menu-only, as upstream's
/// separate upgrade handler is.
pub fn container_for(block: &str) -> ModContainer {
    let views = view_count(block);
    let upgrades = upgrade_slots(block);
    let view_slots: Vec<usize> = (0..views).collect();
    let menu = if crate::runtime::is_fluid_drawer(block) {
        FLUID_MENU
    } else if crate::runtime::is_ender(block) {
        ENDER_MENU
    } else if is_compacting(block) {
        if crate::runtime::is_simple_compacting(block) {
            SIMPLE_COMPACTING_MENU
        } else {
            COMPACTING_MENU
        }
    } else {
        match views {
            2 => DRAWER2_MENU,
            4 => DRAWER4_MENU,
            _ => DRAWER_MENU,
        }
    };
    ModContainer {
        slots: views + upgrades,
        faces: std::array::from_fn(|_| view_slots.clone()),
        inputs: view_slots.clone(),
        outputs: view_slots,
        menu: Some(menu.to_owned()),
    }
}

/// The tanks a fluid drawer declares: every tank at `capacity` millibuckets,
/// reached from every face and open to both fills and drains (the game's
/// default mod tank, `ModFluidTanks`).
fn fluid_tanks(tanks: usize, capacity: u32) -> mod_api::ModFluidTanks {
    let mut declared = mod_api::ModFluidTanks::default();
    declared.tanks = vec![capacity.min(i32::MAX as u32) as i32; tanks];
    declared.inputs = (0..tanks).collect();
    declared.outputs = (0..tanks).collect();
    declared.faces = std::array::from_fn(|_| (0..tanks).collect());
    declared
}

pub fn container() -> ModContainer {
    container_for("functionalstorage:oak_1")
}

/// A fluid drawer's tanks read from its saved compound: the game keeps them
/// under `fluids` as a list of `{Fluid: <id>, Amount: <mB>}` compounds, and
/// reports an empty tank as `minecraft:empty`.
fn read_fluids(nbt: &Compound, tanks: usize, capacity: u32) -> FluidDrawer {
    let mut drawer = FluidDrawer::new(tanks, capacity);
    let Some(Tag::List(list)) = tag(nbt, KEY_FLUIDS) else {
        return drawer;
    };
    for (slot, entry) in list.iter().take(tanks).enumerate() {
        let Tag::Compound(map) = entry else {
            continue;
        };
        let fluid = match tag(map, KEY_FLUID) {
            Some(Tag::String(id)) if id.to_string_lossy() != "minecraft:empty" => {
                Some(id.to_string_lossy())
            }
            _ => None,
        };
        let amount = match tag(map, KEY_FLUID_AMOUNT) {
            Some(Tag::Int(amount)) if *amount > 0 => *amount as u32,
            _ => 0,
        };
        // A zeroed tank is empty, whatever fluid id the game left in it.
        if fluid.is_some() && amount > 0 {
            drawer.tanks[slot] = FluidSlot { fluid, amount };
        }
    }
    drawer
}

/// A linked drawer's fluid tanks read from its saved compound: `block`'s
/// fluid shape and its `fluids` list; none for a block that is not a carried
/// fluid drawer (the controller aggregates fluid drawers only, as upstream's
/// `ConnectedDrawers` adds a handler for a `FluidDrawerTile`).
fn drawer_fluids(nbt: &Compound, block: &str) -> Option<FluidDrawer> {
    let (tanks, base) = crate::runtime::fluid_shape(block)?;
    Some(read_fluids(
        nbt,
        tanks,
        crate::runtime::fluid_capacity(base),
    ))
}

/// The lock's saved filters of a fluid drawer: one per tank, `None` for an
/// unfiltered tank (upstream `BigFluidHandler.filterStack`).
fn locked_filters(nbt: &Compound, tanks: usize) -> Vec<Option<String>> {
    let mut filters = vec![None; tanks];
    let Some(Tag::List(list)) = tag(nbt, KEY_LOCKED_FLUIDS) else {
        return filters;
    };
    for (index, entry) in list.iter().take(tanks).enumerate() {
        if let Tag::String(id) = entry {
            let id = id.to_string_lossy();
            if id != "minecraft:empty" && !id.is_empty() {
                filters[index] = Some(id);
            }
        }
    }
    filters
}

/// Whether the fluid id `id` is the one `held` carries (the container's fluid
/// compared to a tank's or a filter's saved id, components included).
fn held_is(host: &dyn ServerHost, held: &FluidStack, id: &str) -> bool {
    host.fluid_key(id)
        .is_some_and(|key| FluidResource::of(held).matches(&FluidStack::new(key, 1)))
}

/// What a bucket click on a fluid drawer did.
enum FluidClick {
    /// The game's fluid handler moved fluid (the click is answered).
    Moved,
    /// The lock refuses the held fluid (the click is answered without a move).
    Refused,
    /// Nothing moved and nothing was refused: the click falls through.
    Idle,
}

/// A bucket click on the fluid drawer at `pos`: the game's own fluid handler
/// moves the fluid, under the drawer's upgrade rules (upstream
/// `BigFluidHandler`): the lock keeps each tank to its filter, a creative drawer
/// never lowers its amount, and a void one consumes what it cannot hold.
fn fluid_click(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    hand: Hand,
    level: LevelRef,
    pos: [i32; 3],
    side: Option<Direction>,
    block: &str,
) -> FluidClick {
    let Some((tanks, base)) = crate::runtime::fluid_shape(block) else {
        return FluidClick::Idle;
    };
    let capacity = crate::runtime::fluid_capacity(base);
    let Some(entity) = host.block_entity(level, pos) else {
        return FluidClick::Idle;
    };
    let Some(nbt) = entity.data(&*host) else {
        return FluidClick::Idle;
    };
    let before = read_fluids(&nbt, tanks, capacity);
    let place = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand,
    };
    let held = mod_api::fluid_util::first_stack_contained(host, &place);
    let mut rules = FluidRules {
        locked: matches!(tag(&nbt, KEY_LOCKED), Some(Tag::Byte(1))),
        filters: locked_filters(&nbt, tanks),
        ..FluidRules::default()
    };
    for slot in 0..upgrade_slots(block) {
        match entity
            .item_slot(&*host, slot as u32)
            .ok()
            .flatten()
            .and_then(|stack| upgrade_kind(&stack.item().id(&*host)))
        {
            Some(UpgradeKind::Void) => rules.void = true,
            Some(UpgradeKind::Creative) => rules.creative = true,
            _ => {}
        }
    }
    // The ids that name the held fluid, compared once: every tank's and every filter's.
    let same: Vec<String> = match &held {
        Some(held) => rules
            .filters
            .iter()
            .flatten()
            .cloned()
            .chain(before.tanks.iter().filter_map(|tank| tank.fluid.clone()))
            .filter(|id| held_is(&*host, held, id))
            .collect(),
        None => Vec::new(),
    };
    let matches = |id: &str| same.iter().any(|known| known == id);
    if held.is_some() && !rules.admits_any(&before, matches) {
        return FluidClick::Refused;
    }
    let tanks_before = tag(&nbt, KEY_FLUIDS).cloned();
    let moved =
        mod_api::fluid_util::interact_with_fluid_handler(host, player, hand, level, pos, side);
    let after = read_fluids(&entity.data(&*host).unwrap_or_default(), tanks, capacity);
    if moved && rules.keeps_on_take(&before, &after) {
        restore_fluids(host, entity, tanks_before);
    }
    if held.is_some() && rules.void {
        // The ids naming the held fluid now include a tank it just reached.
        let mut same_after = same.clone();
        if let Some(held) = &held {
            for id in after.tanks.iter().filter_map(|tank| tank.fluid.as_ref()) {
                if held_is(&*host, held, id) && !same_after.contains(id) {
                    same_after.push(id.clone());
                }
            }
        }
        // A void upgrade consumes what the tank cannot hold even when the
        // handler moved nothing (a full tank is exactly that case).
        if rules.voids(&after, |id| same_after.iter().any(|known| known == id)) {
            discard_held_fluid(host, player, hand);
            return FluidClick::Moved;
        }
    }
    if !moved {
        return FluidClick::Idle;
    }
    // A tank filled while locked and unfiltered becomes filtered: the lock keeps
    // the fluid it now holds (upstream sets the filter from the clicked container).
    if rules.locked {
        let nbt = entity.data(&*host).unwrap_or_default();
        if let Some(filters) = filled_filters(&nbt, &after, tanks) {
            write_filters(host, entity, &filters);
        }
    }
    FluidClick::Moved
}

/// The tank list put back on a creative drawer after a take (upstream's creative
/// drain answers without touching the tank).
fn restore_fluids(host: &mut dyn ServerHost, entity: BlockEntityRef, fluids: Option<Tag>) {
    let Some(fluids) = fluids else {
        return;
    };
    let mut nbt = entity.data(&*host).unwrap_or_default();
    nbt.insert(KEY_FLUIDS.into(), fluids);
    let _ = entity.replace_data(host, nbt);
}

/// Empties the fluid the player's held container still carries, as a void
/// upgrade discards it (upstream `CustomFluidTank.fill` claims the whole amount).
fn discard_held_fluid(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) {
    let place = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand,
    };
    let Some(item) = place.capability(host, &ITEM_FLUIDS) else {
        return;
    };
    let outcome: Result<(), ()> = host.transaction(|host, tx| {
        for index in 0..item.size(host) {
            let Some(resource) = item.resource(host, index) else {
                continue;
            };
            let amount = item.amount(host, index);
            if amount > 0 && item.extract(host, tx, index, &resource, amount) > 0 {
                break;
            }
        }
        Ok(())
    });
    let _ = outcome;
}

/// The filters with an entry for every unfiltered tank that now holds a fluid:
/// the first fluid clicked into a locked empty tank becomes its filter (upstream
/// `FluidDrawerTile.onSlotActivated`). None when nothing changes.
fn filled_filters(
    nbt: &Compound,
    drawer: &FluidDrawer,
    tanks: usize,
) -> Option<Vec<Option<String>>> {
    let mut filters = locked_filters(nbt, tanks);
    let mut changed = false;
    for (index, tank) in drawer.tanks.iter().enumerate() {
        let Some(fluid) = &tank.fluid else {
            continue;
        };
        if filters.get(index).is_none_or(Option::is_none) {
            filters[index] = Some(fluid.clone());
            changed = true;
        }
    }
    changed.then_some(filters)
}

/// Saves the filters in the drawer's compound (upstream's `filterStack` NBT).
fn write_filters(host: &mut dyn ServerHost, entity: BlockEntityRef, filters: &[Option<String>]) {
    let mut nbt = entity.data(&*host).unwrap_or_default();
    let list = filters
        .iter()
        .map(|filter| Tag::String(filter.as_deref().unwrap_or("minecraft:empty").into()))
        .collect();
    nbt.insert(KEY_LOCKED_FLUIDS.into(), Tag::List(list));
    let _ = entity.replace_data(host, nbt);
}

/// The lock toggle's fluid half: on lock, save each tank's fluid as its filter
/// (upstream `BigFluidHandler.lockHandler`); on unlock, clear them.
fn toggle_fluid_lock(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    block: &str,
    locked: bool,
) {
    let Some((tanks, base)) = crate::runtime::fluid_shape(block) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    if !locked {
        let mut nbt = entity.data(&*host).unwrap_or_default();
        nbt.remove(&KEY_LOCKED_FLUIDS.into());
        let _ = entity.replace_data(host, nbt);
        return;
    }
    let nbt = entity.data(&*host).unwrap_or_default();
    let drawer = read_fluids(&nbt, tanks, crate::runtime::fluid_capacity(base));
    let filters: Vec<Option<String>> = drawer.tanks.iter().map(|tank| tank.fluid.clone()).collect();
    write_filters(host, entity, &filters);
}

/// The fluid menu's data slots: the millibuckets held, the block's capacity and
/// the lock, which the screen draws as `amount / limit`.
fn fluid_menu_data(drawer: &FluidDrawer, locked: bool) -> Vec<i32> {
    vec![
        drawer.total().min(i32::MAX as u64) as i32,
        drawer.capacity_total().min(i32::MAX as u64) as i32,
        i32::from(locked),
    ]
}

/// One `amount/limit kind` chunk per tank, the readout's own shape.
fn fluid_chunks(drawer: &FluidDrawer) -> Vec<String> {
    drawer
        .tanks
        .iter()
        .map(|tank| {
            format!(
                "{}/{} {}",
                tank.amount,
                drawer.capacity,
                tank.fluid.as_deref().unwrap_or("empty")
            )
        })
        .collect()
}

/// What the upgrade slots hold, classified: the storage multipliers, whether a
/// void upgrade is installed, whether a redstone one is, and whether a creative
/// one is.
#[derive(Debug, Default, PartialEq, Eq)]
struct Installed {
    mults: Vec<u32>,
    void: bool,
    redstone: bool,
    creative: bool,
    puller: bool,
    pusher: bool,
    collector: bool,
}

/// Classifies upgrade item ids into what they do in a drawer: the storage
/// multipliers, the void rule and the redstone rule.
fn installed_upgrades(items: impl Iterator<Item = String>) -> Installed {
    let mut installed = Installed::default();
    for item in items {
        match upgrade_kind(&item) {
            Some(UpgradeKind::Storage(mult)) => installed.mults.push(mult),
            Some(UpgradeKind::Void) => installed.void = true,
            Some(UpgradeKind::Redstone) => installed.redstone = true,
            Some(UpgradeKind::Creative) => installed.creative = true,
            Some(UpgradeKind::Puller) => installed.puller = true,
            Some(UpgradeKind::Pusher) => installed.pusher = true,
            Some(UpgradeKind::Collector) => installed.collector = true,
            // The fluid generators change no drawer state: the tick drives
            // them from the slot ids (`generated_fluid`).
            Some(UpgradeKind::Dripping) | Some(UpgradeKind::Water) => {}
            None => {}
        }
    }
    installed
}

/// Re-reads the upgrade slots into `drawer`: the menu engine and the
/// right-click route write those container slots directly, and the capacity
/// product (and the void/redstone rules) is whatever they hold now.
fn refresh_upgrades(host: &dyn Host, entity: BlockEntityRef, drawer: &mut Drawer, upgrades: usize) {
    let views = drawer.views();
    let installed = installed_upgrades((views..views + upgrades).filter_map(|slot| {
        entity
            .item_slot(host, slot as u32)
            .ok()
            .flatten()
            .map(|stack| stack.item().id(host))
    }));
    drawer.upgrades = installed.mults;
    drawer.void = installed.void;
    drawer.redstone = installed.redstone.then_some(0);
    drawer.creative = installed.creative;
}

/// The first big slot holding anything (the left-click take's slot).
fn first_filled_slot(drawer: &Drawer) -> Option<usize> {
    (0..drawer.views()).find(|&slot| drawer.amount(slot) > 0)
}

/// Register the component that carries a broken drawer's contents, before content (and so the
/// item's stack codec) loads.
pub fn declare_component(types: &mut Vec<String>) {
    for id in [DRAWER_COMPONENT, LINKING_COMPONENT] {
        if !types.iter().any(|known| known == id) {
            types.push(id.to_owned());
        }
    }
}

/// `/functionalstorage info <pos>`: the readout the in-game check asserts on.
///
/// It is an **operator's** command: any position the server has loaded can be named, and the answer
/// names a drawer's stored item and amount, so a normal player has no business reading another
/// machine's contents through chat.
pub fn declare_commands(commands: &mut Vec<Command>) {
    commands.push(Command::op("functionalstorage info <pos:block_pos>", 2));
}

/// The item component a broken drawer's contents ride: the drawer's own saved compound
/// (`item`, `amount`, `locked`, `limit`), so a drawer carried across the migration keeps them.
struct DrawerContents;

impl Component for DrawerContents {
    type Value = Compound;

    fn id(&self) -> &str {
        DRAWER_COMPONENT
    }

    fn decode(&self, value: &Tag) -> Option<Self::Value> {
        match value {
            Tag::Compound(nbt) => Some(nbt.clone()),
            _ => None,
        }
    }

    fn encode(&self, value: Self::Value) -> Tag {
        Tag::Compound(value)
    }
}

/// The Part of every drawer: the block moments (`state_for_placement`, the comparator) and the
/// block-entity moments (the tick, the client tag, the front renderer and the menu's screen).
pub struct DrawerPart;

/// The block entity's block half: a drawer faces its placer, and a comparator reads its fullness.
#[mod_api::horizon_part]
impl BlockPart for DrawerPart {
    /// Upstream's `getNearestLookingDirection().getOpposite()`: the drawer's front faces the player
    /// who placed it.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let block = level.state_block(event.state)?;
        if !is_drawer(block) {
            return None;
        }
        let facing = facing_for_yaw(placement_yaw(event.context));
        // Parse `<block>[facing=<direction>]`, the state the block's own default would take with
        // that property set; `None` leaves vanilla's placement answer alone.
        Some(Some(
            level.block_state_id(&format!("{block}[facing={facing}]"))?,
        ))
    }

    /// `BlockBehaviour.hasAnalogOutputSignal`: a drawer's fullness is readable by a comparator.
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if is_ours(level, event.state) {
            event.output = true;
        }
    }

    /// `BlockBehaviour.getAnalogOutputSignal`: the fullness the drawer's last tick read.
    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        if !is_ours(level, event.state) {
            return;
        }
        let dimension = event.dimension.key().id();
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let guard = core();
        if let Some(reading) = guard
            .as_ref()
            .and_then(|state| state.signal.get(&(dimension.to_owned(), pos)))
        {
            event.output = reading.value;
        }
    }

    /// `BlockState.getSignal` / `getDirectSignal`: a redstone upgrade answers its selected view's
    /// signal on every face (upstream `EmitRedstoneBehavior`); without the upgrade vanilla's
    /// answer stays 0. The tick caches the answer and refreshes the neighbours when it changes.
    fn block_signal(&self, level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        if !is_ours(level, event.state) {
            return;
        }
        let dimension = event.dimension.key().id().to_owned();
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let guard = core();
        if let Some(answer) = guard
            .as_ref()
            .and_then(|state| state.signal.get(&(dimension, pos)))
            .and_then(|reading| reading.upgrade)
        {
            event.signal = answer;
        }
    }
}

/// The block entity's half: it ticks, it tells clients what to draw, and it shows the true count.
#[mod_api::horizon_part]
impl BlockEntityPart for DrawerPart {
    /// `EntityBlock.getTicker`: the drawers tick. Never clear a value an earlier mod set.
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    /// One server tick: reconcile the view slot with the true amount, write it back and note the
    /// comparator answer. The payload is left `Changed` only when something moved, so an idle
    /// drawer does not dirty its chunk every tick.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        tick(host, event);
    }

    /// What clients get of a drawer: the item id and one item, for the front renderer,
    /// plus the true amount, for the count the front draws under the item.
    ///
    /// The saved stack carries every component it was stored with — written book pages, shulker
    /// contents, potion data — and a chunk-update tag goes to **every** viewer of the chunk, so
    /// sending the saved stack whole disclosed them without opening the drawer. Only the fields the
    /// model needs ride; the rest stays on the server. The amount is a plain number every player
    /// facing the drawer can already count from the front, so it rides with the item.
    fn block_entity_update_tag(
        &self,
        event: &mut BlockEntityUpdateTagEvent<'_>,
    ) -> Option<Compound> {
        Some(client_tag(&event.entity.nbt))
    }

    /// The drawer's one-slot menu layout.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(screen_for(event.block))
    }

    /// Draws the true count over the drawer menu (the menu's data slots are
    /// `[amount, limit, locked]`) and the lock state under it.
    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        draw_screen(event);
    }

    /// Draws the stored item and its true count at the drawer's front
    /// (`BlockEntityDrawContext::text`, as a sign draws its lines).
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        submit(host, event);
    }
}

/// The drawer item's Part: a placed drawer takes back the contents its stack carries.
pub struct Placed;

#[mod_api::horizon_part]
impl ItemPart for Placed {
    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        block_placed(host, event);
    }
}

// ---------------------------------------------------------------------------
// The saved compound and the view slot
// ---------------------------------------------------------------------------

/// The saved-compound keys of a big slot: slot 0 keeps the original names.
fn slot_keys(slot: usize) -> (&'static str, &'static str) {
    match slot {
        1 => (KEY_ITEM1, KEY_AMOUNT1),
        2 => (KEY_ITEM2, KEY_AMOUNT2),
        3 => (KEY_ITEM3, KEY_AMOUNT3),
        _ => (KEY_ITEM, KEY_AMOUNT),
    }
}

/// `key`'s tag, with Java's UTF-16 key spelling (`JavaString` is not exported).
fn tag<'a>(nbt: &'a Compound, key: &str) -> Option<&'a Tag> {
    let units: Vec<u16> = key.encode_utf16().collect();
    nbt.iter()
        .find(|(name, _)| name.0 == units)
        .map(|(_, value)| value)
}

/// The identity key of a stack: its item and every component, as the pure engine compares them.
fn stack_key(host: &dyn Host, stack: &ItemStack) -> String {
    format!(
        "{}|{}|{:?}",
        stack.item().id(host),
        stack.damage(),
        stack.components()
    )
}

/// The item's own stack size, at least 1.
fn max_stack_of(host: &dyn Host, stack: &ItemStack) -> u32 {
    host.max_stack_size(stack.item()).unwrap_or(64).max(1)
}

/// A drawer read from its saved compound, with the stack each big slot stores. A kind that
/// stands at zero is still a kind: a locked drawer keeps it after the last item leaves.
fn read_drawer(
    host: &dyn Host,
    nbt: &Compound,
    views: usize,
    base: u32,
) -> (Drawer, Vec<Option<ItemStack>>) {
    let mut drawer = Drawer::sized(views, base);
    drawer.locked = matches!(tag(nbt, KEY_LOCKED), Some(Tag::Byte(1)));
    drawer.creative = matches!(tag(nbt, KEY_CREATIVE), Some(Tag::Byte(1)));
    drawer.upgrades = match tag(nbt, KEY_UPGRADE) {
        Some(Tag::Int(n)) if *n > 1 => vec![*n as u32],
        Some(Tag::Long(n)) if *n > 1 => vec![*n as u32],
        _ => Vec::new(),
    };
    let mut stacks: Vec<Option<ItemStack>> = (0..views).map(|_| None).collect();
    for slot in 0..views {
        let (item_key, amount_key) = slot_keys(slot);
        let Some(Tag::Compound(item)) = tag(nbt, item_key) else {
            continue;
        };
        let Some(stack) = ItemStack::from_nbt(host, item) else {
            continue;
        };
        let amount = match tag(nbt, amount_key) {
            Some(Tag::Int(n)) if *n > 0 => *n as u32,
            _ => 0,
        };
        let key = stack_key(host, &stack);
        if let Some(big) = drawer.slots.get_mut(slot) {
            big.item = Some(key);
            big.amount = amount;
        }
        if let Some(entry) = stacks.get_mut(slot) {
            *entry = Some(stack);
        }
    }
    (drawer, stacks)
}

/// A compacting drawer read from its saved compound: the tier chain (item keys
/// in `item`/`item1`/`item2`, factors in `need0..2`), the shared amount in
/// `amount`, and the counts last rendered in `view0..2`. `views` is the block's
/// view count (three for the compacting drawer, two for the simple one).
fn read_compacting(
    host: &dyn Host,
    nbt: &Compound,
    views: usize,
) -> (Drawer, Vec<Option<ItemStack>>) {
    let mut drawer = Drawer::compacting(views);
    drawer.locked = matches!(tag(nbt, KEY_LOCKED), Some(Tag::Byte(1)));
    drawer.creative = matches!(tag(nbt, KEY_CREATIVE), Some(Tag::Byte(1)));
    drawer.upgrades = match tag(nbt, KEY_UPGRADE) {
        Some(Tag::Int(n)) if *n > 1 => vec![*n as u32],
        Some(Tag::Long(n)) if *n > 1 => vec![*n as u32],
        _ => Vec::new(),
    };
    drawer.low = match tag(nbt, KEY_AMOUNT) {
        Some(Tag::Long(n)) if *n > 0 => *n as u64,
        Some(Tag::Int(n)) if *n > 0 => *n as u64,
        _ => 0,
    };
    let mut stacks: Vec<Option<ItemStack>> = vec![None; views];
    for (slot, need_key) in KEY_NEED.iter().take(views).enumerate() {
        let (item_key, _) = slot_keys(slot);
        let Some(Tag::Compound(item)) = tag(nbt, item_key) else {
            continue;
        };
        let Some(stack) = ItemStack::from_nbt(host, item) else {
            continue;
        };
        let needed = match tag(nbt, need_key) {
            Some(Tag::Int(n)) if *n > 0 => *n as u32,
            _ => 1,
        };
        drawer.chain[slot] = Tier {
            item: Some(stack_key(host, &stack)),
            needed,
        };
        stacks[slot] = Some(stack);
    }
    drawer.last_views = KEY_VIEW
        .iter()
        .take(views)
        .map(|key| match tag(nbt, key) {
            Some(Tag::Int(n)) if *n > 0 => *n as u32,
            _ => 0,
        })
        .collect();
    (drawer, stacks)
}

/// A drawer of any carried shape read from its saved compound.
fn read_for(host: &dyn Host, block: &str, nbt: &Compound) -> (Drawer, Vec<Option<ItemStack>>) {
    if let Some((_, base)) = crate::runtime::fluid_shape(block) {
        // A fluid drawer has no item views: the same drawer state carries only
        // its lock and upgrades; the tanks are the game's own `fluids` list.
        let mut drawer = Drawer::sized(0, base);
        drawer.locked = matches!(tag(nbt, KEY_LOCKED), Some(Tag::Byte(1)));
        return (drawer, Vec::new());
    }
    if is_compacting(block) {
        read_compacting(host, nbt, crate::runtime::compacting_views(block))
    } else {
        let (views, base) = drawer_shape(block);
        read_drawer(host, nbt, views, base)
    }
}

/// Writes a drawer's state into its saved compound: per big slot the stored stack at count
/// one and the true amount, plus the lock, the slot's limit and the upgrade product. An
/// emptied **unlocked** slot drops its item and amount keys; a locked one keeps its kind
/// (at amount 0), as upstream's `extractItem` does.
fn write_drawer(
    host: &dyn Host,
    nbt: &mut Compound,
    drawer: &Drawer,
    stacks: &[Option<ItemStack>],
    limit: u32,
) {
    if drawer.is_compacting() {
        write_compacting(host, nbt, drawer, stacks);
        return;
    }
    for slot in 0..drawer.slots.len() {
        let (item_key, amount_key) = slot_keys(slot);
        match (
            stacks.get(slot).and_then(Option::as_ref),
            drawer.item(slot).is_some(),
        ) {
            (Some(stack), true) => {
                let mut one = stack.clone();
                let _ = one.set_count(1);
                match one.to_nbt(host) {
                    Some(item) => {
                        nbt.insert(item_key.into(), Tag::Compound(item));
                        nbt.insert(amount_key.into(), Tag::Int(drawer.amount(slot) as i32));
                    }
                    None => {
                        nbt.remove(&item_key.into());
                        nbt.remove(&amount_key.into());
                    }
                }
            }
            _ => {
                nbt.remove(&item_key.into());
                nbt.remove(&amount_key.into());
            }
        }
    }
    nbt.insert(
        KEY_LOCKED.into(),
        Tag::Byte(if drawer.locked { 1 } else { 0 }),
    );
    if drawer.creative {
        nbt.insert(KEY_CREATIVE.into(), Tag::Byte(1));
    } else {
        nbt.remove(&KEY_CREATIVE.into());
    }
    nbt.insert(KEY_LIMIT.into(), Tag::Int(limit as i32));
    if drawer.upgrade_mult() > 1 {
        nbt.insert(
            KEY_UPGRADE.into(),
            Tag::Long(i64::from(drawer.upgrade_mult())),
        );
    } else {
        nbt.remove(&KEY_UPGRADE.into());
    }
}

/// The compacting drawer's half of [`write_drawer`]: tier item keys, their factors,
/// the shared amount and the counts last rendered.
fn write_compacting(
    host: &dyn Host,
    nbt: &mut Compound,
    drawer: &Drawer,
    stacks: &[Option<ItemStack>],
) {
    for (slot, (need_key, view_key)) in KEY_NEED
        .iter()
        .zip(KEY_VIEW)
        .enumerate()
        .take(drawer.views())
    {
        let (item_key, _) = slot_keys(slot);
        let kept = drawer
            .chain
            .get(slot)
            .is_some_and(|tier| tier.item.is_some());
        match stacks.get(slot).and_then(Option::as_ref) {
            Some(stack) if kept => {
                let mut one = stack.clone();
                let _ = one.set_count(1);
                match one.to_nbt(host) {
                    Some(item) => {
                        nbt.insert(item_key.into(), Tag::Compound(item));
                    }
                    None => {
                        nbt.remove(&item_key.into());
                    }
                }
            }
            _ => {
                nbt.remove(&item_key.into());
            }
        }
        let needed = drawer.chain.get(slot).map_or(1, |tier| tier.needed.max(1));
        nbt.insert((*need_key).into(), Tag::Int(needed as i32));
        let shown = drawer.last_views.get(slot).copied().unwrap_or(0);
        nbt.insert(
            (*view_key).into(),
            Tag::Int(shown.min(i32::MAX as u32) as i32),
        );
    }
    nbt.insert(
        KEY_AMOUNT.into(),
        Tag::Long(drawer.low.min(i64::MAX as u64) as i64),
    );
    nbt.insert(
        KEY_LOCKED.into(),
        Tag::Byte(if drawer.locked { 1 } else { 0 }),
    );
    if drawer.creative {
        nbt.insert(KEY_CREATIVE.into(), Tag::Byte(1));
    } else {
        nbt.remove(&KEY_CREATIVE.into());
    }
    nbt.insert(
        KEY_LIMIT.into(),
        Tag::Int(drawer.total().min(i32::MAX as u64) as i32),
    );
    if drawer.upgrade_mult() > 1 {
        nbt.insert(
            KEY_UPGRADE.into(),
            Tag::Long(i64::from(drawer.upgrade_mult())),
        );
    } else {
        nbt.remove(&KEY_UPGRADE.into());
    }
}

/// The saved contents of a drawer, as its item component carries them.
fn drawer_data(nbt: &Compound) -> Compound {
    let mut out = Compound::new();
    for key in [
        KEY_ITEM,
        KEY_AMOUNT,
        KEY_ITEM1,
        KEY_AMOUNT1,
        KEY_ITEM2,
        KEY_AMOUNT2,
        KEY_ITEM3,
        KEY_AMOUNT3,
        KEY_LOCKED,
        KEY_LIMIT,
        KEY_UPGRADE,
        KEY_CREATIVE,
        KEY_NEED[0],
        KEY_NEED[1],
        KEY_NEED[2],
        KEY_VIEW[0],
        KEY_VIEW[1],
        KEY_VIEW[2],
        KEY_STYLE,
    ] {
        if let Some(value) = tag(nbt, key) {
            out.insert(key.into(), value.clone());
        }
    }
    out
}

/// The framed style a drawer's saved compound carries, as the readout names it:
/// `particle=… side=… front=… front_divider=…`, upstream's key order. None when
/// the block has no style (a plain drawer, or a framed one with its default skin).
fn style_text(nbt: &Compound) -> Option<String> {
    let Some(Tag::Compound(style)) = tag(nbt, KEY_STYLE) else {
        return None;
    };
    let parts: Vec<String> = crate::runtime::FRAMED_STYLE_KEYS
        .iter()
        .filter_map(|key| match tag(style, key) {
            Some(Tag::String(id)) if !id.to_string_lossy().is_empty() => {
                Some(format!("{key}={}", id.to_string_lossy()))
            }
            _ => None,
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

// ---------------------------------------------------------------------------
// The framed style recipe
// ---------------------------------------------------------------------------

/// The framed recipe (`functionalstorage:framed_recipe`, upstream
/// `FramedDrawerRecipe`): a framed drawer plus two block items makes a styled
/// framed drawer - the first item is the side/particle layer, the second the
/// front, an optional third the divider between the front's slots. It is a
/// crafting kind because it matches the corner of any crafting grid.
pub struct FramedRecipeKind;

impl mod_api::CraftingRecipeKind for FramedRecipeKind {
    type Value = ();

    fn codec(&self) -> Option<mod_api::CraftingRecipeCodec<()>> {
        Some(mod_api::CraftingRecipeCodec::wire())
    }

    /// The carried file is `{"type": "functionalstorage:framed_recipe",
    /// "category": "misc"}`: the type is stripped before this and the category
    /// carries no data.
    fn decode(&self, _json: &str) -> Result<(), String> {
        Ok(())
    }

    fn write(&self, _value: &()) -> Result<String, String> {
        Ok("{}".to_owned())
    }

    /// Upstream `FramedDrawerRecipe.matches`: the first two cells are block
    /// items, the third a framed drawer, the fourth empty or a block item. The
    /// port also requires every other cell empty, so a craft never silently
    /// eats an item the recipe does not name (upstream's default remainders
    /// would drop them).
    fn matches(&self, _value: &(), grid: mod_api::CraftingGrid) -> bool {
        let cells = &grid.cells;
        let Some(Some(side)) = cells.first() else {
            return false;
        };
        let Some(Some(front)) = cells.get(1) else {
            return false;
        };
        let Some(Some(drawer)) = cells.get(2) else {
            return false;
        };
        if !is_block_item(side) || !is_block_item(front) {
            return false;
        }
        if !item_name(drawer).is_some_and(|id| crate::runtime::is_framed(&id)) {
            return false;
        }
        if let Some(divider) = cells.get(3).and_then(Option::as_ref)
            && !is_block_item(divider)
        {
            return false;
        }
        cells.iter().skip(4).all(Option::is_none)
    }

    /// Upstream `FramedDrawerBlock.fill`: the drawer keeps its own contents; the
    /// style rides beside them under its own key in the one drawer component.
    fn assemble(&self, _value: &(), grid: mod_api::CraftingGrid) -> Option<mod_api::ItemStack> {
        let cells = &grid.cells;
        let side = item_name(cells.first()?.as_ref()?)?;
        let front = item_name(cells.get(1)?.as_ref()?)?;
        let divider = cells.get(3).and_then(Option::as_ref).and_then(item_name);
        let mut out = cells.get(2)?.clone()?;
        out.set_count(1).ok()?;
        let mut contents = out.get(&DrawerContents).unwrap_or_default();
        contents.insert(
            KEY_STYLE.into(),
            Tag::Compound(style_compound(&side, &front, divider.as_deref())),
        );
        out.set(&DrawerContents, contents).ok()?;
        Some(out)
    }
}

/// A framed drawer's saved style compound: upstream
/// `FramedDrawerModelData.serializeNBT`, one string per layer.
fn style_compound(side: &str, front: &str, divider: Option<&str>) -> Compound {
    let mut style = Compound::new();
    for (key, id) in crate::runtime::framed_style(side, front, divider) {
        style.insert(key.into(), Tag::String(id.as_str().into()));
    }
    style
}

/// The registry name of `stack`'s item. A crafting kind's callbacks take no
/// host, and the public host route reads names to keys only, so this uses the
/// SDK's `__private` name resolver (the route other ports document, e.g.
/// extended_industrialization's item id).
fn item_name(stack: &mod_api::ItemStack) -> Option<String> {
    mod_api::__private::item_key_id(stack.item()).map(str::to_owned)
}

/// Whether `stack` holds a block item (upstream `stack.getItem() instanceof BlockItem`).
fn is_block_item(stack: &mod_api::ItemStack) -> bool {
    item_name(stack).is_some_and(|id| mod_api::__private::block_key(&id).is_some())
}

// ---------------------------------------------------------------------------
// The ender drawer: one store shared by frequency
// ---------------------------------------------------------------------------

/// One saved drawer compound per frequency: the shared ender store (upstream
/// `EnderSavedData`'s map of frequency to `EnderInventoryHandler`).
type EnderStore = std::collections::BTreeMap<String, Compound>;

/// The level's ender store, as a level attachment: the pin's form of NeoForge's
/// per-level SavedData (the shape `buildinggadgets2` stores its redprints with).
/// Upstream keeps it on the Overworld's data storage; the pin has no
/// server-wide holder, so it lives on the level the drawer stands in - drawers
/// of one frequency share within that level, not across dimensions.
static ENDER_STORE: AttachmentType<EnderStore> = AttachmentType {
    namespace: "functionalstorage",
    name: "ender_store",
    default: empty_ender_store,
    codec: Some(AttachmentCodec {
        encode: encode_ender_store,
        decode: decode_ender_store,
    }),
    copy_on_death: false,
    sync: false,
};

/// `AttachmentType`'s default constructor: a fresh, empty store.
fn empty_ender_store() -> EnderStore {
    EnderStore::new()
}

/// `EnderSavedData.save`: the frequency -> handler map as one compound, each
/// handler's own saved compound under its frequency.
fn encode_ender_store(store: &EnderStore) -> Result<Compound, AttachmentError> {
    let mut saved = Compound::new();
    for (frequency, drawer) in store {
        saved.insert(frequency.as_str().into(), Tag::Compound(drawer.clone()));
    }
    Ok(saved)
}

/// `EnderSavedData.load`: what [`encode_ender_store`] wrote. An entry that is
/// not a compound is skipped, as a saved data that starts over is.
fn decode_ender_store(saved: &Compound) -> Result<EnderStore, AttachmentError> {
    let mut store = EnderStore::new();
    for (frequency, value) in saved {
        if let Tag::Compound(drawer) = value {
            store.insert(frequency.to_string_lossy(), drawer.clone());
        }
    }
    Ok(store)
}

/// The level's ender store, empty when nothing was ever stored: a read never
/// writes the store.
fn ender_store(host: &mut dyn ServerHost) -> EnderStore {
    ENDER_STORE
        .get_existing(host.attachments(), Holder::Level)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Replaces the level's ender store after a change.
fn save_ender_store(host: &mut dyn ServerHost, store: &EnderStore) {
    let _ = ENDER_STORE.set(host.attachments(), Holder::Level, store.clone());
}

/// A drawer's frequency, when its compound carries one.
fn frequency_of(nbt: &Compound) -> Option<String> {
    match tag(nbt, KEY_FREQUENCY) {
        Some(Tag::String(frequency)) => Some(frequency.to_string_lossy()),
        _ => None,
    }
}

/// The frequency this ender drawer answers with, writing the position-derived
/// default into its compound when it has none yet (upstream's constructor
/// always draws one).
fn ensure_frequency(host: &mut dyn ServerHost, nbt: &mut Compound, pos: [i32; 3]) -> String {
    if let Some(frequency) = frequency_of(nbt) {
        return frequency;
    }
    let dimension = host.dimension().to_owned();
    let frequency = crate::runtime::default_frequency(&dimension, pos);
    nbt.insert(KEY_FREQUENCY.into(), Tag::String(frequency.as_str().into()));
    frequency
}

/// The view count an ender drawer last rendered, when it has rendered one.
fn last_view(nbt: &Compound) -> Option<u32> {
    match tag(nbt, KEY_LAST_VIEW) {
        Some(Tag::Int(view)) if *view >= 0 => Some(*view as u32),
        _ => None,
    }
}

/// The shared drawer `nbt`'s frequency names, read from the level store.
fn read_ender(host: &mut dyn ServerHost, nbt: &Compound) -> (Drawer, Vec<Option<ItemStack>>) {
    let Some(frequency) = frequency_of(nbt) else {
        return (Drawer::sized(1, crate::runtime::ENDER_BASE), vec![None]);
    };
    let store = ender_store(host);
    let shared = store.get(&frequency).cloned().unwrap_or_default();
    let (mut drawer, stacks) = read_drawer(&*host, &shared, 1, crate::runtime::ENDER_BASE);
    drawer.void = matches!(tag(&shared, KEY_VOID), Some(Tag::Byte(1)));
    drawer.creative_take = matches!(tag(&shared, KEY_VENDS), Some(Tag::Byte(1)));
    (drawer, stacks)
}

/// Writes the shared ender drawer back to the level store and leaves the block
/// entity its render cache (the keys the client tag and the front renderer
/// read) and the view count it just rendered. Answers the rendered view.
fn write_ender(
    host: &mut dyn ServerHost,
    nbt: &mut Compound,
    drawer: &Drawer,
    stacks: &[Option<ItemStack>],
) -> Option<ItemStack> {
    let max_stack = stacks
        .first()
        .and_then(Option::as_ref)
        .map_or(64, |stack| max_stack_of(&*host, stack));
    let mut shared = Compound::new();
    write_drawer(
        &*host,
        &mut shared,
        drawer,
        stacks,
        drawer.limit(0, max_stack),
    );
    if drawer.void {
        shared.insert(KEY_VOID.into(), Tag::Byte(1));
    }
    if drawer.creative_take {
        shared.insert(KEY_VENDS.into(), Tag::Byte(1));
    }
    if let Some(frequency) = frequency_of(nbt) {
        let mut store = ender_store(host);
        if store.get(&frequency) != Some(&shared) {
            store.insert(frequency, shared.clone());
            save_ender_store(host, &store);
        }
    }
    for key in [KEY_ITEM, KEY_AMOUNT, KEY_LOCKED, KEY_LIMIT] {
        match shared.get(&key.into()) {
            Some(value) => nbt.insert(key.into(), value.clone()),
            None => nbt.remove(&key.into()),
        };
    }
    let view = view_stack(
        drawer,
        0,
        stacks.first().and_then(Option::as_ref),
        max_stack,
    );
    let shown = view.as_ref().map_or(0, ItemStack::count);
    nbt.insert(
        KEY_LAST_VIEW.into(),
        Tag::Int(shown.min(i32::MAX as u32) as i32),
    );
    view
}

/// A click's write on an ender drawer: the shared store is read and written
/// instead of the block entity's own compound, reconciled against the view this
/// block last rendered; the block entity keeps the render cache and the view.
fn mutate_ender(
    host: &mut dyn ServerHost,
    pos: [i32; 3],
    change: impl FnOnce(&mut Drawer, &[Option<ItemStack>]) -> Vec<(usize, ItemStack)>,
) -> bool {
    let Some(level) = host.level(host.dimension()) else {
        return false;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    let Some(mut nbt) = entity.data(&*host) else {
        return false;
    };
    let _ = ensure_frequency(host, &mut nbt, pos);
    let (mut drawer, stacks) = read_ender(host, &nbt);
    let max_stack = stacks
        .first()
        .and_then(Option::as_ref)
        .map_or(64, |stack| max_stack_of(&*host, stack));
    let mut rejected: Vec<ItemStack> = Vec::new();
    if let Some(view) = last_view(&nbt) {
        let held = entity.item_slot(&*host, 0).ok().flatten();
        let observed = held
            .as_ref()
            .map(|stack| (stack_key(&*host, stack), stack.count()));
        let sync = drawer.sync_view_seen(
            0,
            observed.as_ref().map(|(key, count)| (key.as_str(), *count)),
            max_stack,
            view,
        );
        if let Some(stack) = sync.rejected.and(held) {
            rejected.push(stack);
        }
    }
    let adopted = change(&mut drawer, &stacks);
    let mut stacks_out = stacks;
    for (slot, stack) in adopted {
        if let Some(entry) = stacks_out.get_mut(slot) {
            *entry = Some(stack);
        }
    }
    let view = write_ender(host, &mut nbt, &drawer, &stacks_out);
    let _ = entity.replace_data(host, nbt);
    let _ = host.transaction(|host, tx| entity.set_item_slot(host, tx, 0, view));
    let _ = entity.set_data_slots(host, menu_data(&drawer, max_stack));
    for stack in rejected {
        eject(host, level, pos, stack);
    }
    true
}

/// What a client needs to draw a drawer's stored item: its id, at count one, and nothing else.
///
/// The saved stack is the whole item — components included — and the chunk-update tag reaches every
/// player who can see the chunk; a written book's pages or a shulker's contents must not. The
/// renderer draws the item model, so the id is the field it cannot do without.
#[cfg(test)]
fn render_item(nbt: &Compound) -> Option<Compound> {
    render_item_key(nbt, KEY_ITEM)
}

fn render_item_key(nbt: &Compound, key: &str) -> Option<Compound> {
    let Some(Tag::Compound(item)) = tag(nbt, key) else {
        return None;
    };
    let mut out = Compound::new();
    out.insert("id".into(), item.get(&"id".into())?.clone());
    out.insert("count".into(), Tag::Int(1));
    Some(out)
}

/// The amount the front renderer may show for one slot, read from a client block-entity
/// copy: only the slot's amount key rides for the count (the true amount, never the view).
fn front_amount_key(nbt: &Compound, key: &str) -> Option<i32> {
    match tag(nbt, key) {
        Some(Tag::Int(n)) => Some(*n),
        _ => None,
    }
}

#[cfg(test)]
fn front_amount(nbt: &Compound) -> Option<i32> {
    front_amount_key(nbt, KEY_AMOUNT)
}

/// The chunk-update tag a client copy is merged from. A filled drawer sends its
/// item id (at count one) and true amount. An empty one (or a kind standing at
/// zero) sends a tombstone instead: an empty `item` compound and `amount: 0`.
/// A client **merges** this tag into its copy, so omitting the keys leaves the
/// old item drawn at the front forever; present-but-empty keys overwrite it.
fn client_tag(nbt: &Compound) -> Compound {
    if is_compacting_nbt(nbt) {
        return compacting_client_tag(nbt);
    }
    let mut out = Compound::new();
    let put_slot = |out: &mut Compound, item_key: &str, amount_key: &str| {
        if let (Some(amount), Some(item)) = (
            front_amount_key(nbt, amount_key),
            render_item_key(nbt, item_key),
        ) && amount > 0
        {
            out.insert(item_key.into(), Tag::Compound(item));
            out.insert(amount_key.into(), Tag::Int(amount));
            return;
        }
        out.insert(item_key.into(), Tag::Compound(Compound::new()));
        out.insert(amount_key.into(), Tag::Int(0));
    };
    for slot in 0..4 {
        let (item_key, amount_key) = slot_keys(slot);
        put_slot(&mut out, item_key, amount_key);
    }
    out
}

/// Whether a saved compound is a compacting drawer's (its tier factors are written).
fn is_compacting_nbt(nbt: &Compound) -> bool {
    tag(nbt, KEY_NEED[0]).is_some()
}

/// How many tier windows a compacting front draws: the number of view amount
/// keys the client tag carries (two on the simple drawer, three on the
/// compacting drawer). A legacy copy with none still draws all three.
fn compacting_front_views(nbt: &Compound) -> usize {
    let counted = (0..3)
        .filter(|slot| tag(nbt, slot_keys(*slot).1).is_some())
        .count();
    if counted == 0 { 3 } else { counted }
}

/// The view count a compacting saved compound was written with: one tier
/// factor key per view (three for a legacy compound with none).
fn compacting_saved_views(nbt: &Compound) -> usize {
    let counted = KEY_NEED
        .iter()
        .filter(|key| tag(nbt, key).is_some())
        .count();
    if counted == 0 { 3 } else { counted }
}

/// The compacting front's tag: per view the tier's item id (count one) and how many of
/// that tier the drawer holds, plus the marker that the front is compacting.
fn compacting_client_tag(nbt: &Compound) -> Compound {
    let mut out = Compound::new();
    let low = match tag(nbt, KEY_AMOUNT) {
        Some(Tag::Long(n)) if *n > 0 => *n as u64,
        Some(Tag::Int(n)) if *n > 0 => *n as u64,
        _ => 0,
    };
    for (slot, need_key) in KEY_NEED
        .iter()
        .enumerate()
        .take(compacting_saved_views(nbt))
    {
        let (item_key, amount_key) = slot_keys(slot);
        let needed = match tag(nbt, need_key) {
            Some(Tag::Int(n)) if *n > 0 => *n as u64,
            _ => 1,
        };
        let count = low / needed;
        match (render_item_key(nbt, item_key), count) {
            (Some(item), count) if count > 0 => {
                out.insert(item_key.into(), Tag::Compound(item));
                out.insert(
                    amount_key.into(),
                    Tag::Int(count.min(i32::MAX as u64) as i32),
                );
            }
            _ => {
                out.insert(item_key.into(), Tag::Compound(Compound::new()));
                out.insert(amount_key.into(), Tag::Int(0));
            }
        }
    }
    out.insert(KEY_COMPACTING.into(), Tag::Byte(1));
    out
}

/// Whether the front draws the stored item at all: never at amount zero (or
/// below). A missing amount key (a copy written before the count rode the tag)
/// still draws, as it always did.
fn front_draws_item(amount: Option<i32>) -> bool {
    !matches!(amount, Some(n) if n <= 0)
}

/// Whether a take emptied the drawer (`before` held, `taken` left).
fn take_emptied(before: u32, taken: u32) -> bool {
    taken > 0 && taken == before
}

/// How far the count glyphs turn about y so they face out of the front and
/// read left to right (glyphs face their local +z at no turn).
fn front_text_degrees(facing: &str) -> f32 {
    match facing {
        "south" => 0.0,
        "east" => 90.0,
        "west" => 270.0,
        _ => 180.0,
    }
}

/// The count line drawn on a drawer's front: the true amount as text, or nothing
/// when the drawer holds nothing (empty, or a kind standing at zero).
fn front_count_text(amount: Option<i32>) -> Option<String> {
    match amount {
        Some(n) if n > 0 => Some(n.to_string()),
        _ => None,
    }
}

/// Brings `drawer` up to date with what container slot `slot` holds **now**, and answers the
/// stack that slot holds when the drawer must hand it back (a kind it does not keep).
///
/// The block-entity tick reconciles each view slot once a tick, but a menu click or a hopper
/// can take from one between two ticks. A write-back or a break that started from the saved
/// amount alone would restore that take, and a break would pack it into the drop a second
/// time, so both go through here first.
fn settle(
    host: &dyn Host,
    entity: BlockEntityRef,
    drawer: &mut Drawer,
    slot: usize,
    max_stack: u32,
) -> Option<ItemStack> {
    let held = entity.item_slot(host, slot as u32).ok().flatten();
    let observed = held
        .as_ref()
        .map(|stack| (stack_key(host, stack), stack.count()));
    let sync = drawer.sync_view(
        slot,
        observed.as_ref().map(|(key, count)| (key.as_str(), *count)),
        max_stack,
    );
    sync.rejected.and(held)
}

/// The stack container slot `slot` shows for `drawer`: `view_count` of the stored stack,
/// components kept, or `None` when the drawer is empty there.
fn view_stack(
    drawer: &Drawer,
    slot: usize,
    stored: Option<&ItemStack>,
    max_stack: u32,
) -> Option<ItemStack> {
    let view = drawer.view_count(slot, max_stack);
    if view == 0 {
        return None;
    }
    let mut stack = stored?.clone();
    let _ = stack.set_count(view);
    Some(stack)
}

/// The view count each big slot must render when a drawer is re-placed from its broken
/// item: the proportional view of every restored amount. Without it the fresh container
/// is empty on the first tick, which the tick reads as a take of the rendered view.
fn restored_view_counts(drawer: &Drawer, max_stacks: &[u32]) -> Vec<u32> {
    (0..drawer.views())
        .map(|slot| drawer.view_count(slot, max_stacks.get(slot).copied().unwrap_or(64)))
        .collect()
}

/// The menu's data slots: the true amount, the slot's limit and the lock (first big slot);
/// the compacting drawer's shared amount, its total and the lock.
fn menu_data(drawer: &Drawer, max_stack: u32) -> Vec<i32> {
    if drawer.is_compacting() {
        return vec![
            drawer.low.min(i32::MAX as u64) as i32,
            drawer.total().min(i32::MAX as u64) as i32,
            i32::from(drawer.locked),
        ];
    }
    vec![
        drawer.amount(0) as i32,
        drawer.limit(0, max_stack) as i32,
        i32::from(drawer.locked),
    ]
}

/// The drawer's block entity at `pos`, its state and its stored stacks, when a drawer
/// stands there.
fn read_state(host: &dyn ServerHost, pos: [i32; 3]) -> Option<(Drawer, Vec<Option<ItemStack>>)> {
    let level = host.level(host.dimension())?;
    let block = level.block(host, pos)?;
    let block_id = block.id(host);
    if !is_drawer(&block_id) && !crate::runtime::is_fluid_drawer(&block_id) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let nbt = entity.data(host)?;
    Some(read_for(host, &block_id, &nbt))
}

// ---------------------------------------------------------------------------
// Writing a drawer back
// ---------------------------------------------------------------------------

/// Reads the drawer at `pos` and applies `change`; writes it back. `change` receives the
/// drawer and every big slot's stored stack, and returns `(slot, stack)` when that slot
/// adopted a new stored stack.
///
/// Every view slot is reconciled with the container **before** `change` runs: a menu or a
/// hopper take the tick has not seen yet must not be restored by this write-back.
fn mutate(
    host: &mut dyn ServerHost,
    pos: [i32; 3],
    change: impl FnOnce(&mut Drawer, &[Option<ItemStack>]) -> Vec<(usize, ItemStack)>,
) -> bool {
    let Some(level) = host.level(host.dimension()) else {
        return false;
    };
    let Some(block) = level.block(&*host, pos) else {
        return false;
    };
    let block_id = block.id(&*host);
    if crate::runtime::is_ender(&block_id) {
        return mutate_ender(host, pos, change);
    }
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    let Some(nbt) = entity.data(&*host) else {
        return false;
    };
    let (mut drawer, stacks) = read_for(&*host, &block_id, &nbt);
    let views = drawer.views();
    let mut rejected: Vec<ItemStack> = Vec::new();
    for slot in 0..views {
        let max_stack = stacks
            .get(slot)
            .and_then(Option::as_ref)
            .map_or(64, |stack| max_stack_of(&*host, stack));
        if let Some(stack) = settle(&*host, entity, &mut drawer, slot, max_stack) {
            rejected.push(stack);
        }
    }
    refresh_upgrades(&*host, entity, &mut drawer, upgrade_slots(&block_id));
    let adopted = change(&mut drawer, &stacks);
    let mut stacks_out = stacks;
    for (slot, stack) in adopted {
        if let Some(entry) = stacks_out.get_mut(slot) {
            *entry = Some(stack);
        }
    }
    write_entity(host, entity, &mut drawer, &stacks_out);
    // A stack of another kind in a view is handed back rather than overwritten by our own view.
    for stack in rejected {
        eject(host, level, pos, stack);
    }
    true
}

/// Writes a drawer back to its block entity: the saved compound, the view slots and the
/// menu's data slots. The menu engine and the tick both read the views, so an outside
/// actor's take is not lost.
fn write_entity(
    host: &mut dyn ServerHost,
    entity: BlockEntityRef,
    drawer: &mut Drawer,
    stacks: &[Option<ItemStack>],
) {
    let max_stack = stacks
        .first()
        .and_then(Option::as_ref)
        .map_or(64, |stack| max_stack_of(&*host, stack));
    let views: Vec<Option<ItemStack>> = (0..drawer.views())
        .map(|slot| {
            let slot_max = stacks
                .get(slot)
                .and_then(Option::as_ref)
                .map_or(64, |stack| max_stack_of(&*host, stack));
            view_stack(
                drawer,
                slot,
                stacks.get(slot).and_then(Option::as_ref),
                slot_max,
            )
        })
        .collect();
    if drawer.is_compacting() {
        drawer.last_views = views
            .iter()
            .map(|view| view.as_ref().map_or(0, ItemStack::count))
            .collect();
    }
    let mut nbt = entity.data(&*host).unwrap_or_default();
    write_drawer(&*host, &mut nbt, drawer, stacks, max_stack);
    let _ = entity.replace_data(host, nbt);
    for (slot, view) in views.into_iter().enumerate() {
        let _ = host.transaction(|host, tx| entity.set_item_slot(host, tx, slot as u32, view));
    }
    let _ = entity.set_data_slots(host, menu_data(drawer, max_stack));
}

/// Drops `stack` at the block's centre, as `Block.popResource` does for a stack the drawer refuses.
fn eject(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], stack: ItemStack) {
    if stack.count() == 0 {
        return;
    }
    let _ = level.spawn_item(
        host,
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
        stack,
        10,
    );
}

// ---------------------------------------------------------------------------
// The tick: reconcile the view slot, note the comparator answer
// ---------------------------------------------------------------------------

/// One server tick of a drawer.
fn tick(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let Some(level) = level_in_place(&*host) else {
        return;
    };
    let block_id = level
        .block(&*host, pos)
        .map_or_else(String::new, |block| block.id(&*host));
    if !is_drawer(&block_id) && !crate::runtime::is_fluid_drawer(&block_id) {
        return;
    }
    if crate::runtime::is_fluid_drawer(&block_id) {
        tick_fluid(host, event, &block_id);
        return;
    }
    if crate::runtime::is_ender(&block_id) {
        tick_ender(host, event, &block_id);
        return;
    }
    let upgrades = upgrade_slots(&block_id);
    let (mut drawer, stacks) = read_for(&*host, &block_id, &event.entity.nbt);
    let views = drawer.views();
    let total = views + upgrades;
    if event.entity.items.len() < total {
        event.entity.items.resize(total, None);
    }
    // 1. Reconcile what an outside actor did to each view slot (a hopper, the menu), at the
    //    limit each view was rendered at. 2. Refresh the upgrade product. 3. Write back.
    for slot in 0..views {
        let observed = event
            .entity
            .items
            .get(slot)
            .and_then(Option::as_ref)
            .map(|stack| (stack_key(&*host, stack), stack.count()));
        let slot_max = stacks
            .get(slot)
            .and_then(Option::as_ref)
            .map_or(64, |stack| max_stack_of(&*host, stack));
        let sync = drawer.sync_view(
            slot,
            observed.as_ref().map(|(key, count)| (key.as_str(), *count)),
            slot_max,
        );
        if sync.rejected.is_some()
            && let Some(stack) = event.entity.items[slot].take()
        {
            eject(host, level, pos, stack);
        }
    }
    // Only now refresh the upgrades, as the menu (or a click) left them: the reconcile
    // above must read the views at the limit they were rendered at, or a limit change reads
    // as phantom items (68 -> 70 when the first copper landed). The write below then renders
    // the views at the new limit and persists the new product.
    let installed = installed_upgrades(
        event
            .entity
            .items
            .iter()
            .skip(views)
            .take(upgrades)
            .filter_map(|slot| slot.as_ref())
            .map(|stack| stack.item().id(&*host)),
    );
    drawer.upgrades = installed.mults;
    drawer.void = installed.void;
    drawer.redstone = installed.redstone.then_some(0);
    drawer.creative = installed.creative;
    let (puller, pusher, collector) = (installed.puller, installed.pusher, installed.collector);
    let mut stacks_out: Vec<Option<ItemStack>> = Vec::with_capacity(views);
    for slot in 0..views {
        let adopted = match drawer.item(slot) {
            None => None,
            Some(key) => match stacks.get(slot).and_then(Option::as_ref) {
                Some(stack) if stack_key(&*host, stack) == key => Some(stack.clone()),
                _ => event.entity.items.get(slot).and_then(Option::clone),
            },
        };
        stacks_out.push(adopted);
    }
    let max_stack = stacks_out
        .first()
        .and_then(Option::as_ref)
        .map_or(64, |stack| max_stack_of(&*host, stack));
    let before_nbt = event.entity.nbt.clone();
    let before_items = event.entity.items.clone();
    let before_data = event.entity.data.clone();
    // The behaviour upgrades move items every `UPGRADE_TICK` ticks, after the view
    // reconcile above and before the write below, so one tick writes one result.
    if (puller || pusher || collector) && upgrade_due(current_tick()) {
        if puller {
            pull_items(host, level, pos, &mut drawer, &mut stacks_out);
        }
        if pusher {
            push_items(host, level, pos, &mut drawer, &stacks_out, max_stack);
        }
        if collector {
            collect_items(host, level, pos, &mut drawer, &mut stacks_out);
        }
        // A push may have emptied a slot: the view below must go too, not keep the old stack.
        for (slot, entry) in stacks_out.iter_mut().enumerate() {
            if drawer.item(slot).is_none() {
                *entry = None;
            }
        }
    }
    let rendered: Vec<Option<ItemStack>> = (0..views)
        .map(|slot| {
            let slot_max = stacks_out
                .get(slot)
                .and_then(Option::as_ref)
                .map_or(64, |stack| max_stack_of(&*host, stack));
            view_stack(
                &drawer,
                slot,
                stacks_out.get(slot).and_then(Option::as_ref),
                slot_max,
            )
        })
        .collect();
    if drawer.is_compacting() {
        drawer.last_views = rendered
            .iter()
            .map(|view| view.as_ref().map_or(0, ItemStack::count))
            .collect();
    }
    write_drawer(
        &*host,
        &mut event.entity.nbt,
        &drawer,
        &stacks_out,
        max_stack,
    );
    for (slot, view) in rendered.into_iter().enumerate() {
        event.entity.items[slot] = view;
    }
    let data = menu_data(&drawer, max_stack);
    if event.entity.data != data {
        event.entity.data = data;
    }
    if event.entity.nbt == before_nbt
        && event.entity.items == before_items
        && event.entity.data == before_data
    {
        *event.reply = BlockEntityTickReply::Unchanged;
    } else {
        // A client's copy of the block entity only gets a new tag when its
        // block changes, so push the front's tag (items + true amounts) now
        // that something moved; without this the front keeps drawing the
        // empty drawer it was placed as.
        host.block_entity_sync(pos);
    }
    note_signal(
        host,
        pos,
        drawer.signal(max_stack),
        drawer.signal_upgrade(max_stack),
    );
}

/// One server tick of an ender drawer: reconcile this block's view against the
/// shared drawer it mirrors (using the view this block last rendered as the
/// baseline), let its utility upgrade slots rule the shared handler, write the
/// shared result back to the level store, and leave the block entity its render
/// cache, its view and its menu data. The ten-tick void-consume pass and the
/// four-tick utility behaviour pass (puller/pusher/collector) act on that same
/// shared drawer. An unchanged drawer answers `Unchanged`.
fn tick_ender(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>, block_id: &str) {
    let pos = event.pos;
    let Some(level) = level_in_place(&*host) else {
        return;
    };
    let upgrades = upgrade_slots(block_id);
    let total = 1 + upgrades;
    if event.entity.items.len() < total {
        event.entity.items.resize(total, None);
    }
    let mut nbt = event.entity.nbt.clone();
    let _ = ensure_frequency(host, &mut nbt, pos);
    let (mut drawer, mut stacks) = read_ender(host, &nbt);
    // The utility slots rule the shared handler, as upstream reads them in
    // `EnderDrawerTile.serverTick`: a creative upgrade vends (the amount is
    // kept through takes, the limit stays the handler's own), and it sticks in
    // the shared compound so every drawer of the frequency answers it.
    let installed = installed_upgrades(
        event
            .entity
            .items
            .iter()
            .skip(1)
            .take(upgrades)
            .filter_map(|slot| slot.as_ref())
            .map(|stack| stack.item().id(&*host)),
    );
    drawer.creative_take |= installed.creative;
    drawer.redstone = installed.redstone.then_some(0);
    // Upstream's ender tile runs two utility passes on the shared handler: its
    // own ten-tick void-consume pass and its parent's four-tick behaviour pass.
    let mut utility = Vec::new();
    if !drawer.void {
        utility.push(EnderUtility::VoidConsume);
    }
    if installed.puller {
        utility.push(EnderUtility::Puller);
    }
    if installed.pusher {
        utility.push(EnderUtility::Pusher);
    }
    if installed.collector {
        utility.push(EnderUtility::Collector);
    }
    let pass = ender_utility_pass(current_tick(), &utility);
    let mut max_stack = stacks
        .first()
        .and_then(Option::as_ref)
        .map_or(64, |stack| max_stack_of(&*host, stack));
    if let Some(view) = last_view(&nbt) {
        let observed = event
            .entity
            .items
            .first()
            .and_then(Option::as_ref)
            .map(|stack| (stack_key(&*host, stack), stack.count()));
        let sync = drawer.sync_view_seen(
            0,
            observed.as_ref().map(|(key, count)| (key.as_str(), *count)),
            max_stack,
            view,
        );
        if sync.rejected.is_some()
            && let Some(stack) = event.entity.items.first_mut().and_then(Option::take)
        {
            eject(host, level, pos, stack);
        }
    }
    let before_nbt = event.entity.nbt.clone();
    let before_items = event.entity.items.clone();
    let before_data = event.entity.data.clone();
    // The ten-tick utility pass consumes one void upgrade into the shared
    // handler (upstream `EnderDrawerTile.serverTick`): the slot shrinks by one
    // and the shared handler is void from then on.
    if pass.void_consume {
        let void_slot = (1..total).find(|&slot| {
            event.entity.items[slot].as_ref().is_some_and(|stack| {
                upgrade_kind(&stack.item().id(&*host)) == Some(UpgradeKind::Void)
            })
        });
        if let Some(slot) = void_slot {
            let held = event
                .entity
                .items
                .get(slot)
                .and_then(Option::as_ref)
                .map_or(0, ItemStack::count);
            if void_consumed(drawer.void, held) > 0 {
                let remaining = held.saturating_sub(1);
                if remaining == 0 {
                    event.entity.items[slot] = None;
                } else if let Some(mut stack) = event.entity.items[slot].clone() {
                    let _ = stack.set_count(remaining);
                    event.entity.items[slot] = Some(stack);
                }
                drawer.void = true;
            }
        }
    }
    // `ControllableDrawerTile.serverTick` runs the same utility behaviours on
    // the ender tile, where `getStorage()` is the shared handler. Work them on
    // the shared drawer + stacks before writing the store back, as `tick` does
    // for a plain drawer.
    if pass.behaviour_move {
        if installed.puller {
            pull_items(host, level, pos, &mut drawer, &mut stacks);
        }
        if installed.pusher {
            push_items(host, level, pos, &mut drawer, &stacks, max_stack);
        }
        if installed.collector {
            collect_items(host, level, pos, &mut drawer, &mut stacks);
        }
        if drawer.item(0).is_none() {
            stacks[0] = None;
        }
        max_stack = stacks
            .first()
            .and_then(Option::as_ref)
            .map_or(64, |stack| max_stack_of(&*host, stack));
    }
    let view = write_ender(host, &mut nbt, &drawer, &stacks);
    event.entity.nbt = nbt;
    event.entity.items[0] = view;
    let data = menu_data(&drawer, max_stack);
    if event.entity.data != data {
        event.entity.data = data;
    }
    if event.entity.nbt == before_nbt
        && event.entity.items == before_items
        && event.entity.data == before_data
    {
        *event.reply = BlockEntityTickReply::Unchanged;
    } else {
        host.block_entity_sync(pos);
    }
    note_signal(
        host,
        pos,
        drawer.signal(max_stack),
        drawer.signal_upgrade(max_stack),
    );
}

/// One server tick of a fluid drawer: read its tanks for the menu data and the
/// comparator, and remember the drawer so `level_tick_post` can work its
/// generating upgrades. The tank contents are the game's own `fluids` list and
/// its capability is their only writer (a bucket click goes through it in
/// `right_click`): a block entity is out of the world in its own tick
/// (`native_fluids.rs`), so the generators run in the level's post-tick pass,
/// not here. An unchanged tank answers `Unchanged`.
fn tick_fluid(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>, block: &str) {
    let Some((tanks, base)) = crate::runtime::fluid_shape(block) else {
        return;
    };
    let capacity = crate::runtime::fluid_capacity(base);
    let upgrades = upgrade_slots(block);
    if event.entity.items.len() < upgrades {
        event.entity.items.resize(upgrades, None);
    }
    let installed = installed_upgrades(
        event
            .entity
            .items
            .iter()
            .take(upgrades)
            .filter_map(|slot| slot.as_ref())
            .map(|stack| stack.item().id(&*host)),
    );
    let locked = matches!(tag(&event.entity.nbt, KEY_LOCKED), Some(Tag::Byte(1)));
    let fluid = read_fluids(&event.entity.nbt, tanks, capacity);
    // The generating upgrade items are read at `level_tick_post` from this drawer's
    // upgrade slots: the tick's own item view is not the authority there, the
    // container is.
    let level = level_in_place(&*host);
    if let Some(level) = level {
        let mut guard = core();
        let state = guard.get_or_insert_with(Core::default);
        if !state
            .fluid_drawers
            .iter()
            .any(|(known, pos)| known == &level && *pos == event.pos)
        {
            state.fluid_drawers.push((level, event.pos));
        }
    }
    let data = fluid_menu_data(&fluid, locked);
    let signal_upgrade = installed.redstone.then(|| {
        let count = fluid.tanks.first().map_or(0, |tank| tank.amount);
        let answer = (u64::from(count) * 14 / u64::from(capacity.max(1))).min(14) as i32;
        answer + i32::from(answer > 0)
    });
    if event.entity.data == data {
        *event.reply = BlockEntityTickReply::Unchanged;
    } else {
        event.entity.data = data;
    }
    note_signal(host, event.pos, fluid.signal(), signal_upgrade);
}

/// The level whose block entities the server ticks now. A block-entity tick is not told its level;
/// the level in place is the one being ticked.
fn level_in_place(host: &dyn ServerHost) -> Option<LevelRef> {
    host.levels()
        .list_levels()
        .into_iter()
        .find(|level| level.in_place(host))
}

/// The campaign's tick counter, advanced at each server tick's end: the upgrades' work period.
fn current_tick() -> u64 {
    core().as_ref().map_or(0, |state| state.tick)
}

/// The block a move upgrade works on: the drawer's north neighbour, reached through its south
/// face (upstream `MoveItemsBehavior`: `pos.relative(direction)`, `direction.getOpposite()`; the
/// item's DIRECTION attachment is not carried, so this is upstream's default north).
fn upgrade_target(pos: [i32; 3]) -> [i32; 3] {
    [pos[0], pos[1], pos[2] - 1]
}

/// The puller (`MoveItemsBehavior(drawerIsSource = false, …)`): move up to
/// `MOVE_ITEMS_PER_OP` items from each slot of the neighbour's item container into the drawer.
fn pull_items(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    drawer: &mut Drawer,
    stacks: &mut [Option<ItemStack>],
) {
    let target = upgrade_target(pos);
    let Some(handler) = level.capability(host, &ITEMS, target, Some(Direction::South)) else {
        return;
    };
    let mut adopted: Vec<(usize, ItemStack)> = Vec::new();
    let outcome: Result<(), ()> = host.transaction(|host, tx| {
        for index in 0..handler.size(host) {
            let Some(resource) = handler.resource(host, index) else {
                continue;
            };
            let available = handler.amount(host, index);
            let Some(one) = resource.to_stack(1) else {
                continue;
            };
            let key = stack_key(&*host, &one);
            let stack_size = max_stack_of(&*host, &one);
            let budget = MOVE_ITEMS_PER_OP.min(available);
            let Some((slot, want)) = drawer.accept_offer(&key, stack_size, budget) else {
                continue;
            };
            let got = handler.extract(host, tx, index, &resource, want);
            if got > 0 {
                drawer.insert(slot, &key, got, stack_size);
                adopted.push((slot, one));
            }
        }
        Ok(())
    });
    let _ = outcome;
    for (slot, stack) in adopted {
        if stacks.get(slot).and_then(Option::as_ref).is_none() {
            stacks[slot] = Some(stack);
        }
    }
}

/// The pusher (`MoveItemsBehavior(drawerIsSource = true, …)`): move up to
/// `MOVE_ITEMS_PER_OP` items from each filled view into the neighbour's item container.
fn push_items(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    drawer: &mut Drawer,
    stacks: &[Option<ItemStack>],
    max_stack: u32,
) {
    let target = upgrade_target(pos);
    let Some(handler) = level.capability(host, &ITEMS, target, Some(Direction::South)) else {
        return;
    };
    let offers = drawer.push_offers(MOVE_ITEMS_PER_OP);
    if offers.is_empty() {
        return;
    }
    let mut moved: Vec<(usize, u32)> = Vec::new();
    let outcome: Result<(), ()> = host.transaction(|host, tx| {
        for (slot, want) in offers {
            let Some(stack) = stacks.get(slot).and_then(Option::as_ref) else {
                continue;
            };
            let resource = ItemResource::of(stack);
            let went = handler.insert_any(host, tx, &resource, want);
            if went > 0 {
                moved.push((slot, went));
            }
        }
        Ok(())
    });
    let _ = outcome;
    for (slot, went) in moved {
        drawer.extract(slot, went, max_stack);
    }
}

/// The collector (`CollectItemEntitiesBehavior`): pick dropped item entities up from the block
/// on the drawer's north side, up to `COLLECTOR_ITEMS` per operation, one entity per tick.
fn collect_items(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    drawer: &mut Drawer,
    stacks: &mut [Option<ItemStack>],
) {
    let min = [
        f64::from(pos[0]),
        f64::from(pos[1]),
        f64::from(pos[2]) - 1.0,
    ];
    let max = [min[0] + 1.0, min[1] + 1.0, min[2] + 1.0];
    let entities = level.entities_in(&*host, min, max).unwrap_or_default();
    for entity in entities {
        let Some(item) = host.item_entity(entity) else {
            continue;
        };
        let Some(stack) = item.stack(&*host) else {
            continue;
        };
        let count = stack.count();
        let key = stack_key(&*host, &stack);
        let stack_size = max_stack_of(&*host, &stack);
        let budget = COLLECTOR_ITEMS.min(count);
        let Some((slot, want)) = drawer.accept_offer(&key, stack_size, budget) else {
            continue;
        };
        let got = drawer.insert(slot, &key, want, stack_size);
        if got == 0 {
            continue;
        }
        let empty_slot = stacks.get(slot).and_then(Option::as_ref).is_none();
        match kept_count(count, got) {
            Some(left) => {
                // Shrink the entity first: only a committed write may add the take to
                // the drawer, so a refused write stores nothing.
                let mut rest = stack.clone();
                let written =
                    rest.set_count(left).is_ok() && matches!(item.set_stack(host, rest), Ok(true));
                if !written {
                    drawer.extract(slot, got, stack_size);
                } else if empty_slot {
                    stacks[slot] = Some(stack.clone());
                }
            }
            None => {
                // The whole stack moves: discard the entity once the drawer holds it,
                // and put it back into the drawer when the discard is refused.
                if !entity.discard(host) {
                    drawer.extract(slot, got, stack_size);
                } else if empty_slot {
                    stacks[slot] = Some(stack.clone());
                }
            }
        }
        // Upstream returns after the first entity it takes from.
        return;
    }
}

/// Notes a drawer's comparator answer for `analog_output` and its redstone-upgrade answer for
/// `block_signal`, and queues one neighbour refresh when either differs from the last one (a
/// load, a click, a hopper) or, with a redstone upgrade, every 20 ticks (upstream's `work`).
fn note_signal(host: &mut dyn ServerHost, pos: [i32; 3], value: i32, upgrade: Option<i32>) {
    let dimension = host.dimension().to_owned();
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    let tick = state.tick;
    let previous = state.signal.insert(
        (dimension, pos),
        Signal {
            value,
            upgrade,
            seen: tick,
        },
    );
    let changed =
        previous.map(|reading| (reading.value, reading.upgrade)) != Some((value, upgrade));
    // Upstream's EmitRedstoneBehavior.work re-notifies the neighbours every 20 ticks: a block
    // only told through `OutputSignal` (a comparator) would miss a lamp or a wire.
    let periodic = upgrade.is_some() && tick.is_multiple_of(20);
    if (changed || periodic)
        && !state
            .output
            .iter()
            .any(|(queued, queued_pos, _)| *queued == level && *queued_pos == pos)
    {
        state.output.push((level, pos, upgrade.is_some()));
    }
}

/// After a level's tick pass: work the generating upgrades of its fluid drawers and tell the
/// neighbours of every drawer whose answer changed to read it again. The comparator path uses
/// `Level.updateNeighbourForOutputSignal`; a drawer with a redstone upgrade also gets a full
/// `updateNeighborsAt` (upstream's `work`), because the output-signal update only reaches
/// comparators and conductors.
pub fn level_tick_post(host: HostSide<'_>, event: &mut mod_api::LevelTickPostEvent) {
    let HostSide::Server(server) = host else {
        return;
    };
    let level = event.level;
    let (positions, fluid_drawers) = {
        let mut guard = core();
        let state = guard.get_or_insert_with(Core::default);
        let mut keep = Vec::new();
        let mut mine = Vec::new();
        for (entry_level, pos, upgraded) in std::mem::take(&mut state.output) {
            if entry_level == level {
                mine.push((pos, upgraded));
            } else {
                keep.push((entry_level, pos, upgraded));
            }
        }
        state.output = keep;
        let mut others = Vec::new();
        let mut drawers = Vec::new();
        for (entry_level, pos) in std::mem::take(&mut state.fluid_drawers) {
            if entry_level == level {
                drawers.push(pos);
            } else {
                others.push((entry_level, pos));
            }
        }
        state.fluid_drawers = others;
        (mine, drawers)
    };
    work_generators(server, level, &fluid_drawers);
    work_fluid_movers(server, level, &fluid_drawers);
    for (pos, upgraded) in positions {
        let Some(state) = level.block_state(&*server, pos) else {
            continue;
        };
        let _ = level.update_neighbors(server, pos, state, NeighbourUpdate::OutputSignal);
        if upgraded {
            let _ = level.update_neighbors(server, pos, state, NeighbourUpdate::Neighbours);
        }
    }
}

/// The generating upgrades (upstream `GenerateFluidBehavior` inside `ExecuteEveryBehavior`)
/// of the fluid drawers that ticked this tick: read each drawer's upgrade slots (the menu and
/// the right-click route write them) and put their fluid into its own tank through the game's
/// [`FLUIDS`] capability, each on its work period.
fn work_generators(host: &mut dyn ServerHost, level: LevelRef, drawers: &[[i32; 3]]) {
    let tick = current_tick();
    for &pos in drawers {
        let Some(block) = level.block(&*host, pos) else {
            continue;
        };
        let id = block.id(&*host);
        if !crate::runtime::is_fluid_drawer(&id) {
            continue;
        }
        let Some(entity) = host.block_entity(level, pos) else {
            continue;
        };
        let nbt = entity.data(&*host).unwrap_or_default();
        let rules = FluidRules {
            locked: matches!(tag(&nbt, KEY_LOCKED), Some(Tag::Byte(1))),
            filters: locked_filters(
                &nbt,
                crate::runtime::fluid_shape(&id).map_or(0, |(tanks, _)| tanks),
            ),
            ..FluidRules::default()
        };
        for slot in 0..upgrade_slots(&id) {
            let Some(stack) = entity.item_slot(&*host, slot as u32).ok().flatten() else {
                continue;
            };
            let item_id = stack.item().id(&*host);
            let Some((fluid, amount, period)) = generated_fluid(&item_id) else {
                continue;
            };
            if !generate_due(tick, period) {
                continue;
            }
            // A locked drawer keeps its tanks to their filters; the generator
            // makes no click, so it cannot set one.
            let mut same: Vec<String> = Vec::new();
            for filter in rules.filters.iter().flatten() {
                if host.fluid_key(filter) == host.fluid_key(fluid) {
                    same.push(filter.clone());
                }
            }
            if rules.admits_generated(|filter| same.iter().any(|id| id == filter)) {
                insert_generated_fluid(host, level, pos, fluid, amount);
            }
        }
    }
}

/// Puts up to `amount` of `fluid` into the tanks at `pos` through the game's own [`FLUIDS`]
/// capability, the route a bucket takes: the level is in place here, so the block entity
/// answers, unlike in its own tick.
fn insert_generated_fluid(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    fluid: &str,
    amount: u32,
) {
    let Some(handler) = level.capability(host, &FLUIDS, pos, Some(Direction::Up)) else {
        return;
    };
    let Some(key) = host.fluid_key(fluid) else {
        return;
    };
    let resource = FluidResource::of(&FluidStack::new(key, amount));
    let outcome: Result<(), ()> = host.transaction(|host, tx| {
        let _ = handler.insert_any(host, tx, &resource, amount);
        Ok(())
    });
    let _ = outcome;
}

/// The move upgrades' fluid half (upstream `MoveFluidsBehavior` inside the
/// puller/pusher's `ExecuteEveryBehavior(UPGRADE_TICK)`): the puller moves fluid
/// from the neighbour into the fluid drawer, the pusher from the drawer into the
/// neighbour, 500 mB per operation. It runs in the level's post-tick pass, like
/// the generators, because a block entity is out of the world in its own tick.
fn work_fluid_movers(host: &mut dyn ServerHost, level: LevelRef, drawers: &[[i32; 3]]) {
    if !upgrade_due(current_tick()) {
        return;
    }
    for &pos in drawers {
        let Some(block) = level.block(&*host, pos) else {
            continue;
        };
        let id = block.id(&*host);
        let Some((tanks, base)) = crate::runtime::fluid_shape(&id) else {
            continue;
        };
        let Some(entity) = host.block_entity(level, pos) else {
            continue;
        };
        let mut puller = false;
        let mut pusher = false;
        for slot in 0..upgrade_slots(&id) {
            match entity
                .item_slot(&*host, slot as u32)
                .ok()
                .flatten()
                .and_then(|stack| upgrade_kind(&stack.item().id(&*host)))
            {
                Some(UpgradeKind::Puller) => puller = true,
                Some(UpgradeKind::Pusher) => pusher = true,
                _ => {}
            }
        }
        if !puller && !pusher {
            continue;
        }
        let drawer = read_fluids(
            &entity.data(&*host).unwrap_or_default(),
            tanks,
            crate::runtime::fluid_capacity(base),
        );
        let target = upgrade_target(pos);
        if pusher {
            push_fluids(host, level, pos, target, &drawer);
        }
        if puller {
            pull_fluids(host, level, pos, target, &drawer);
        }
    }
}

/// The pusher's fluid half: each held tank in turn, drained into the neighbour's
/// fluid handler by exactly what it accepts.
fn push_fluids(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    target: [i32; 3],
    drawer: &FluidDrawer,
) {
    let Some(own) = level.capability(host, &FLUIDS, pos, None) else {
        return;
    };
    let Some(other) = level.capability(host, &FLUIDS, target, Some(Direction::South)) else {
        return;
    };
    for (tank, want) in push_fluid_sources(drawer) {
        let Some(resource) = own.resource(host, tank) else {
            continue;
        };
        let outcome: Result<(), ()> = host.transaction(|host, tx| {
            let went = other.insert_any(host, tx, &resource, want);
            if went == 0 {
                return Err(());
            }
            if own.extract(host, tx, tank, &resource, went) != went {
                return Err(());
            }
            Ok(())
        });
        if outcome.is_ok() {
            return;
        }
    }
}

/// The puller's fluid half: the neighbour's first held fluid, into the first
/// tank that takes it, at most `MOVE_FLUID_PER_OP` millibuckets.
fn pull_fluids(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    target: [i32; 3],
    drawer: &FluidDrawer,
) {
    let Some(own) = level.capability(host, &FLUIDS, pos, None) else {
        return;
    };
    let Some(other) = level.capability(host, &FLUIDS, target, Some(Direction::South)) else {
        return;
    };
    for index in 0..other.size(host) {
        let Some(resource) = other.resource(host, index) else {
            continue;
        };
        let want = other.amount(host, index).min(MOVE_FLUID_PER_OP);
        if want == 0 {
            continue;
        }
        let targets = pull_fluid_targets(drawer, |id| {
            host.fluid_key(id)
                .is_some_and(|key| resource.matches(&FluidStack::new(key, 1)))
        });
        for tank in targets {
            let outcome: Result<(), ()> = host.transaction(|host, tx| {
                let got = other.extract(host, tx, index, &resource, want);
                if got == 0 {
                    return Err(());
                }
                if own.insert(host, tx, tank, &resource, got) != got {
                    return Err(());
                }
                Ok(())
            });
            if outcome.is_ok() {
                return;
            }
        }
        return;
    }
}

/// End of a server tick: expire a stash no loot roll consumed, age the comparator readings and
/// advance the tick counter that prunes them.
pub fn server_tick(_host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
        return;
    }
    let now = Instant::now();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state.tick = state.tick.wrapping_add(1);
    let tick = state.tick;
    state
        .stash
        .retain(|entry| now.duration_since(entry.at) < STASH_LIFETIME);
    state
        .signal
        .retain(|_, reading| tick.saturating_sub(reading.seen) < SIGNAL_LIFETIME);
    state
        .last_click
        .retain(|_, at| now.duration_since(*at) < SWEEP_WINDOW);
}

// ---------------------------------------------------------------------------
// Player interaction
// ---------------------------------------------------------------------------

/// A right click (`PlayerInteractEvent.RightClickBlock`): the front face inserts the held stack; a
/// second click within 300 ms sweeps the whole inventory; sneak with an empty hand toggles the
/// lock; an empty hand lets the drawer's menu open.
pub fn right_click(host: HostSide<'_>, event: &mut mod_api::RightClickBlockEvent<'_>) -> Flow {
    if event.cancelled {
        return Flow::Continue;
    }
    let click = event.click;
    if click.hand != Hand::Main {
        return Flow::Continue;
    }
    let HostSide::Server(server) = host else {
        return Flow::Continue;
    };
    let pos = click.pos;
    let Some(level) = server.level(server.dimension()) else {
        return Flow::Continue;
    };
    let Some(state) = level.block_state(&*server, pos) else {
        return Flow::Continue;
    };
    let Some(block) = level.block(&*server, pos) else {
        return Flow::Continue;
    };
    let block_id = block.id(&*server);
    // The linking tool works the controller and the drawers from any face: it
    // configures the controller, then links each clicked drawer to it.
    let linking = click
        .stack
        .as_ref()
        .is_some_and(|stack| stack.item().id(&*server) == LINKING_TOOL);
    if linking {
        let Some(player) = server.player(click.player) else {
            return Flow::Continue;
        };
        let Some(held) = click.stack.cloned() else {
            return Flow::Continue;
        };
        if block_id == CONTROLLER_BLOCK {
            configure_controller(server, player, pos, &held);
        } else if block_id == CONTROLLER_EXTENSION_BLOCK {
            link_extension(server, player, pos, &held);
        } else if crate::runtime::is_ender(&block_id) && tool_frequency(&held).is_some() {
            let frequency = tool_frequency(&held).unwrap_or_default();
            apply_ender_frequency(server, player, pos, &frequency);
        } else if is_drawer(&block_id) || crate::runtime::is_fluid_drawer(&block_id) {
            link_drawer(server, player, pos, &held);
        } else {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::Success;
        return Flow::Cancel;
    }
    // The controller: a click with a stack feeds its linked drawers, an empty
    // hand falls through so the block opens its menu.
    if block_id == CONTROLLER_BLOCK {
        let Some(held) = click.stack.cloned() else {
            return Flow::Continue;
        };
        let Some(player) = server.player(click.player) else {
            return Flow::Continue;
        };
        // A held fluid container works the controller's aggregated tanks first
        // (upstream `ControllerFluidHandler` stands behind the block's fluid
        // capability): a bucket fills a linked fluid drawer or drains one.
        let side = Direction::ALL
            .into_iter()
            .find(|direction| direction.normal() == click.hit.face);
        if controller_fluid_click(server, player, click.hand, level, pos, side) {
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }
        insert_through_controller(server, player, pos, held);
        *event.cancellation_result = InteractionResult::Success;
        return Flow::Cancel;
    }
    // The extension: the same, through the controller it delegates to (upstream
    // `StorageControllerExtensionTile.onSlotActivated` calls the controller's).
    if block_id == CONTROLLER_EXTENSION_BLOCK {
        let Some(held) = click.stack.cloned() else {
            return Flow::Continue;
        };
        let Some(player) = server.player(click.player) else {
            return Flow::Continue;
        };
        let controller = server.block_entity(level, pos).and_then(|entity| {
            let nbt = entity.data(&*server)?;
            controller_of(&nbt)
        });
        let Some(controller) = controller else {
            return Flow::Continue;
        };
        // A held fluid container works the controller's aggregated tanks through
        // the extension (upstream delegates `getFluidHandler` to it).
        let side = Direction::ALL
            .into_iter()
            .find(|direction| direction.normal() == click.hit.face);
        if controller_fluid_click(server, player, click.hand, level, pos, side) {
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }
        insert_through_controller(server, player, controller, held);
        *event.cancellation_result = InteractionResult::Success;
        return Flow::Cancel;
    }
    if !is_drawer(&block_id) && !crate::runtime::is_fluid_drawer(&block_id) {
        return Flow::Continue;
    }
    let facing = {
        let states = server.block_states();
        state
            .property(&states, "facing")
            .ok()
            .flatten()
            .map(str::to_owned)
    };
    let Some(facing) = facing else {
        return Flow::Continue;
    };
    if facing_offset(&facing) != click.hit.face {
        return Flow::Continue;
    }
    let uuid = click.player;
    let Some(player) = server.player(uuid) else {
        return Flow::Continue;
    };
    let sneaking = player.is_secondary_use_active(&*server).unwrap_or(false);
    // A fluid drawer first answers the held container: a bucket fills it or
    // drains it through the game's FLUIDS capability, under the drawer's
    // upgrade rules, and only a click that moved fluid (or was refused by the
    // lock) is cancelled (a refused one falls through to the world, as
    // upstream's `FluidUtil.interactWithFluidHandler` does).
    if crate::runtime::is_fluid_drawer(&block_id) {
        let side = Direction::ALL
            .into_iter()
            .find(|direction| direction.normal() == click.hit.face);
        match fluid_click(server, player, click.hand, level, pos, side, &block_id) {
            FluidClick::Moved => {
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            FluidClick::Refused => {
                let _ = player.action_bar(server, Text::literal("The drawer is locked"));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            FluidClick::Idle => {}
        }
    }
    let Some(held) = click.stack.cloned() else {
        if sneaking
            && mutate(server, pos, |drawer, _| {
                drawer.toggle_locked();
                Vec::new()
            })
        {
            let locked = read_state(&*server, pos).is_some_and(|(drawer, _)| drawer.locked);
            if crate::runtime::is_fluid_drawer(&block_id) {
                toggle_fluid_lock(server, level, pos, &block_id, locked);
            }
            let _ = player.action_bar(
                server,
                Text::literal(if locked {
                    "Drawer locked"
                } else {
                    "Drawer unlocked"
                }),
            );
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }
        return Flow::Continue;
    };
    // An upgrade in hand goes into the drawer's first free upgrade slot
    // instead of the stored kind (the menu route puts them there too); with
    // every slot full it stays in the hand. Storage factors multiply, as
    // upstream's per-slot factors do; the void and redstone upgrades only
    // set their rule.
    if let Some(kind) = upgrade_kind(&held.item().id(&*server)) {
        let views = view_count(&block_id);
        let upgrades = upgrade_slots(&block_id);
        let ender = crate::runtime::is_ender(&block_id);
        let entity = server.block_entity(level, pos);
        let mut target: Option<usize> = None;
        if let Some(entity) = entity {
            for slot in views..views + upgrades {
                if matches!(entity.item_slot(&*server, slot as u32), Ok(None)) {
                    target = Some(slot);
                    break;
                }
            }
        }
        let mut applied = false;
        let changed = mutate(server, pos, |drawer, _| {
            applied = match kind {
                UpgradeKind::Storage(mult) => drawer.insert_upgrade(mult),
                UpgradeKind::Void => {
                    // The ender's void rule is upstream's consume-once into the
                    // shared handler: the utility slot keeps the item and the
                    // ender drawer's ten-tick pass consumes one into the store's
                    // void flag.
                    if !ender {
                        drawer.void = true;
                    }
                    true
                }
                UpgradeKind::Redstone => {
                    drawer.redstone = Some(0);
                    true
                }
                UpgradeKind::Creative => {
                    if ender {
                        // The ender handler's limit ignores upgrades: its
                        // creative slot only vends.
                        drawer.creative_take = true;
                    } else {
                        drawer.creative = true;
                    }
                    true
                }
                UpgradeKind::Puller | UpgradeKind::Pusher | UpgradeKind::Collector => true,
                UpgradeKind::Dripping | UpgradeKind::Water => true,
            };
            Vec::new()
        });
        *event.cancellation_result = InteractionResult::Success;
        if changed
            && applied
            && let Some(slot) = target
        {
            if let Some(entity) = entity {
                let mut one = held.clone();
                let _ = one.set_count(1);
                let _ = server
                    .transaction(|host, tx| entity.set_item_slot(host, tx, slot as u32, Some(one)));
            }
            if let Some(slot) = player.selected_slot(&*server) {
                let _ = player.set_inventory_slot(server, slot as u32, remaining(&held, 1));
            }
            let _ = player.action_bar(server, Text::literal("Upgrade installed"));
        } else {
            let _ = player.action_bar(server, Text::literal("The drawer's upgrade slots are full"));
        }
        return Flow::Cancel;
    }
    // A compacting drawer is seeded by the first item clicked into it: the tier
    // chain comes from the game's own compacting data (the mod's custom recipes
    // first, then a crafting round trip), as upstream's CompactingUtil reads it.
    if is_compacting(&block_id)
        && read_state(&*server, pos).is_none_or(|(drawer, _)| !drawer.is_setup())
    {
        let (chain, chain_stacks) = build_chain(
            &*server,
            level,
            &held,
            crate::runtime::compacting_views(&block_id),
        );
        let _ = mutate(server, pos, |drawer, _| {
            drawer.configure(chain);
            chain_stacks
                .iter()
                .enumerate()
                .filter_map(|(slot, stack)| stack.clone().map(|stack| (slot, stack)))
                .collect()
        });
    }
    let key = stack_key(&*server, &held);
    let max_stack = max_stack_of(&*server, &held);
    let mut inserted = 0;
    let changed = mutate(server, pos, |drawer, stacks| {
        // The first big slot that takes this kind (upstream picks by hit half; the
        // harness click carries only the face, so acceptance order decides).
        for slot in 0..drawer.views() {
            inserted = drawer.insert(slot, &key, held.count(), max_stack);
            if inserted > 0 {
                return if stacks.get(slot).and_then(Option::as_ref).is_none() {
                    // The slot adopted the held stack as its kind.
                    let mut one = held.clone();
                    let _ = one.set_count(1);
                    vec![(slot, one)]
                } else {
                    Vec::new()
                };
            }
        }
        Vec::new()
    });
    if !changed {
        return Flow::Continue;
    }
    if inserted == 0 {
        *event.cancellation_result = InteractionResult::Success;
        let _ = player.action_bar(server, Text::literal("The drawer holds another item"));
        return Flow::Cancel;
    }
    // What the hand keeps, and the write that takes the stored part out of it. `set_inventory_slot`
    // writes the selected slot as `/item replace` does and sends it with the tick's inventory sync.
    let hand = remaining(&held, inserted);
    if let Some(slot) = player.selected_slot(&*server) {
        let _ = player.set_inventory_slot(server, slot as u32, hand);
    }
    // Upstream's double-click window: a second click within 300 ms fills the drawer from the whole
    // inventory.
    let sweep = {
        let now = Instant::now();
        let mut guard = core();
        let state = guard.get_or_insert_with(Core::default);
        let sweep = state
            .last_click
            .get(&uuid)
            .is_some_and(|then| now.duration_since(*then) < SWEEP_WINDOW);
        state.last_click.insert(uuid, now);
        sweep
    };
    if sweep {
        sweep_inventory(server, pos);
    }
    let (drawer, stacks) = read_state(&*server, pos).unwrap_or_default();
    let (amount, limit) = if drawer.is_compacting() {
        (
            drawer.low.min(u64::from(u32::MAX)) as u32,
            drawer.total().min(u64::from(u32::MAX)) as u32,
        )
    } else {
        let amount = drawer.amount(0);
        let limit = stacks.first().and_then(Option::as_ref).map_or_else(
            || capacity(64),
            |stack| drawer.limit(0, max_stack_of(&*server, stack)),
        );
        (amount, limit)
    };
    *event.cancellation_result = InteractionResult::Success;
    let _ = player.action_bar(server, Text::literal(format!("{amount} / {limit}")));
    Flow::Cancel
}

/// A left click on a drawer's front panel: upstream's take — one item, or the stored item's whole
/// stack while sneaking — handed to the player, and the dig cancelled so the front panel is never
/// mined. A click on any other face digs the drawer as usual.
///
/// Upstream `ItemControllableDrawerTile.onClicked` runs the take on the server only, only when the
/// ray hits the front face, and at most once every three ticks (`removeTicks`). It clears the stored
/// stack only when the drawer is unlocked, so a locked drawer keeps its kind at zero.
pub fn left_click(host: &mut dyn ServerHost, event: &mut mod_api::LeftClickBlockEvent) -> Flow {
    if event.cancelled {
        return Flow::Continue;
    }
    let pos = event.pos;
    let Some(level) = host.level(host.dimension()) else {
        return Flow::Continue;
    };
    let Some(state) = level.block_state(&*host, pos) else {
        return Flow::Continue;
    };
    let Some(block) = level.block(&*host, pos) else {
        return Flow::Continue;
    };
    if !is_drawer(&block.id(&*host)) {
        return Flow::Continue;
    }
    let facing = {
        let states = host.block_states();
        state
            .property(&states, "facing")
            .ok()
            .flatten()
            .map(str::to_owned)
    };
    let Some(facing) = facing else {
        return Flow::Continue;
    };
    if facing_offset(&facing) != event.face {
        return Flow::Continue;
    }
    // A left click with the linking tool on an ender drawer stores its
    // frequency in the tool (upstream's left-click handler), before any take.
    let block_id = block.id(&*host);
    if crate::runtime::is_ender(&block_id) {
        let player = host.players().acting_player();
        if let Some(player) = player
            && store_ender_frequency(host, player, pos)
        {
            return Flow::Cancel;
        }
    }
    // From here on the click is on the front panel: the dig is cancelled (upstream's handler cancels
    // it whenever the ray hits the panel), and the tick window decides the take.
    let dimension = host.dimension().to_owned();
    let now = core().as_ref().map_or(0, |state| state.tick);
    let last = {
        let guard = core();
        guard
            .as_ref()
            .and_then(|state| state.take.get(&(dimension.clone(), pos)).copied())
    };
    if !take_ready(last, now) {
        return Flow::Cancel;
    }
    {
        let mut guard = core();
        let state = guard.get_or_insert_with(Core::default);
        state.take.insert((dimension.clone(), pos), now);
    }
    let Some((drawer0, stacks0)) = read_state(&*host, pos) else {
        return Flow::Cancel;
    };
    // Upstream picks the slot by hit half; the harness click carries only the face, so the
    // first filled slot is taken from (documented deviation, as for inserts).
    let Some(slot) = first_filled_slot(&drawer0) else {
        return Flow::Cancel;
    };
    let stored = stacks0.get(slot).and_then(Option::clone);
    let Some(stored) = stored else {
        return Flow::Cancel;
    };
    let Some(player) = host.players().acting_player() else {
        return Flow::Cancel;
    };
    let max_stack = max_stack_of(&*host, &stored);
    let sneaking = player.is_secondary_use_active(&*host).unwrap_or(false);
    let want = take_count(sneaking, max_stack);
    let mut taken = 0;
    let mut amount_before = 0;
    let changed = mutate(host, pos, |drawer, _| {
        let take_slot = first_filled_slot(drawer).unwrap_or(0);
        amount_before = drawer.amount(take_slot);
        taken = drawer.extract(take_slot, want, max_stack);
        Vec::new()
    });
    if !changed || taken == 0 {
        return Flow::Cancel;
    }
    // The take is the stored stack (its components included) at the count that left the drawer.
    let mut give = stored;
    if give.set_count(taken).is_err() {
        return Flow::Cancel;
    }
    // `PlayerRef::give_stack` is the API's `ItemHandlerHelper.giveItemToPlayer`: `Inventory.add`
    // fills matching stacks, then empty slots, and throws what does not fit from the player's eyes.
    // A refused give (a dead or stale player) drops the take at the drawer instead of destroying it.
    if player.give_stack(host, give.clone()).is_err() {
        eject(host, level, pos, give);
    }
    if take_emptied(amount_before, taken) {
        // The take emptied the drawer outside a block-entity tick, so the tick
        // sees no change to sync: push the (now tombstone) tag ourselves, or the
        // client's copy keeps drawing the item that just left.
        host.block_entity_sync(pos);
    }
    Flow::Cancel
}

/// How many items a left click takes: one, or the item's whole stack while sneaking
/// (`ItemControllableDrawerTile.onClicked`: `isShiftKeyDown() ? stackInSlot(slot).getMaxStackSize() : 1`).
fn take_count(sneaking: bool, max_stack: u32) -> u32 {
    if sneaking { max_stack.max(1) } else { 1 }
}

/// Whether a drawer may be clicked again: upstream's `removeTicks` is set to 3 on a click and
/// counted down by the tile's tick, so two takes are at least [`TAKE_COOLDOWN_TICKS`] apart.
fn take_ready(last: Option<u64>, now: u64) -> bool {
    match last {
        None => true,
        Some(last) => now.wrapping_sub(last) >= TAKE_COOLDOWN_TICKS,
    }
}

/// What is left of `stack` after `taken` of it left: `None` when nothing is left.
///
/// `ItemStack::set_count(0)` is **refused** at this pin, so `stack.set_count(count - taken)` leaves an
/// emptied stack at its old count: the drawer stored the stack and the hand kept it, an item
/// duplication the 0.2.1 in-game leg caught (the server still held the 64 stone after the click). An
/// emptied hand is `None`, never a zero-count copy.
fn remaining(stack: &ItemStack, taken: u32) -> Option<ItemStack> {
    let left = kept_count(stack.count(), taken)?;
    let mut rest = stack.clone();
    rest.set_count(left).ok()?;
    Some(rest)
}

/// The count a stack keeps after `taken` of its `have` left: `None` when nothing is left.
///
/// An emptied stack is `None`, never a zero-count copy: `set_count(0)` is refused, so a "keep the
/// rest" written as `stack.set_count(count - taken)` silently keeps the whole stack.
fn kept_count(have: u32, taken: u32) -> Option<u32> {
    let left = have.saturating_sub(taken);
    (left > 0).then_some(left)
}

/// Inserts every matching stack of the acting player's inventory (upstream's 300 ms second click).
fn sweep_inventory(host: &mut dyn ServerHost, pos: [i32; 3]) {
    let Some((drawer0, stacks0)) = read_state(&*host, pos) else {
        return;
    };
    // Each big slot's kind key and stack size, for matching inventory stacks.
    let slot_info: Vec<(Option<String>, u32)> = stacks0
        .iter()
        .enumerate()
        .map(|(slot, stack)| {
            let _ = slot;
            match stack {
                Some(stack) => (Some(stack_key(&*host, stack)), max_stack_of(&*host, stack)),
                None => (None, 64),
            }
        })
        .collect();
    let _ = drawer0;
    let Some(player) = host.players().acting_player() else {
        return;
    };
    let slots = player.inventory_slots(&*host).unwrap_or_default();
    for (inv_slot, stack) in slots {
        // The main inventory (0..=35) and the off hand (40): the armour and body slots are not
        // swept, as the retired `native_take_items` path did not reach them.
        if !matches!(inv_slot, 0..=35 | 40) {
            continue;
        }
        let key = stack_key(&*host, &stack);
        let Some((_, max_stack)) = slot_info
            .iter()
            .find(|(slot_key, _)| slot_key.as_deref() == Some(key.as_str()))
        else {
            continue;
        };
        let max_stack = *max_stack;
        let mut take = 0;
        let _ = mutate(host, pos, |drawer, _| {
            for slot in 0..drawer.views() {
                if drawer.item(slot) == Some(key.as_str()) {
                    take = drawer.insert(slot, &key, stack.count(), max_stack);
                    break;
                }
            }
            Vec::new()
        });
        if take == 0 {
            break;
        }
        let _ = player.set_inventory_slot(host, inv_slot, remaining(&stack, take));
    }
}

// ---------------------------------------------------------------------------
// The compacting chain
// ---------------------------------------------------------------------------

/// An item stack from a plain item id, when the game knows the item.
fn vanilla_stack(host: &dyn Host, id: &str) -> Option<ItemStack> {
    let identifier = Identifier::parse(id).ok()?;
    let key = host.item_key(&identifier)?;
    Some(ItemStack::of(key))
}

/// The item a stack of one kind stands for, as the identity key the chain uses.
type Known = std::cell::RefCell<HashMap<String, ItemStack>>;

/// A tier chain for a compacting drawer seeded with `held`: the mod's own
/// `custom_compacting` recipes are preferred for both directions, then a
/// crafting round trip (upstream `CompactingUtil.autoSetup` with
/// `findUpperTier`/`findLowerTier`).
fn build_chain(
    host: &dyn Host,
    level: LevelRef,
    held: &ItemStack,
    views: usize,
) -> (Vec<Tier>, Vec<Option<ItemStack>>) {
    let known: Known = std::cell::RefCell::new(HashMap::new());
    let seed_key = stack_key(host, held);
    known.borrow_mut().insert(seed_key.clone(), held.clone());
    // The mod's own recipes: n of the lower item make one of the higher.
    let mut custom: Vec<(String, String, u32)> = Vec::new();
    for recipe in host
        .recipes_of_type("functionalstorage:custom_compacting")
        .iter()
    {
        let lower = recipe.json.get("lower_input");
        let higher = recipe.json.get("higher_input");
        let (Some(lower), Some(higher)) = (lower, higher) else {
            continue;
        };
        let (Some(lower_id), Some(higher_id)) = (
            lower.get("id").and_then(|value| value.as_str()),
            higher.get("id").and_then(|value| value.as_str()),
        ) else {
            continue;
        };
        let lower_count = lower
            .get("count")
            .and_then(|value| value.as_u64())
            .unwrap_or(1);
        let higher_count = higher
            .get("count")
            .and_then(|value| value.as_u64())
            .unwrap_or(1)
            .max(1);
        let (Some(lower_stack), Some(higher_stack)) = (
            vanilla_stack(host, lower_id),
            vanilla_stack(host, higher_id),
        ) else {
            continue;
        };
        let lower_key = stack_key(host, &lower_stack);
        let higher_key = stack_key(host, &higher_stack);
        known.borrow_mut().insert(lower_key.clone(), lower_stack);
        known.borrow_mut().insert(higher_key.clone(), higher_stack);
        custom.push((
            lower_key,
            higher_key,
            (lower_count / higher_count).max(1) as u32,
        ));
    }
    let crafting = Identifier::parse("minecraft:crafting").expect("the vanilla crafting id parses");
    let mut upper = |key: &str| -> Option<(String, u32)> {
        if let Some((_, higher, needed)) = custom.iter().find(|(lower, _, _)| lower == key) {
            return Some((higher.clone(), *needed));
        }
        crafting_upper(host, level, &known, key, &crafting)
    };
    let mut lower = |key: &str| -> Option<(String, u32)> {
        if let Some((lower, _, needed)) = custom.iter().find(|(_, higher, _)| higher == key) {
            return Some((lower.clone(), *needed));
        }
        crafting_lower(host, level, &known, key, &crafting)
    };
    let chain = chain_from_edges(&seed_key, views, &mut upper, &mut lower);
    let stacks = chain
        .iter()
        .map(|tier| {
            tier.item
                .as_ref()
                .and_then(|key| known.borrow().get(key).cloned())
        })
        .collect();
    (chain, stacks)
}

/// The next tier up by a crafting round trip: a full 3x3 (or 2x2) grid of
/// `key` crafts something, and one of that output crafts back to a full grid
/// of `key`.
fn crafting_upper(
    host: &dyn Host,
    level: LevelRef,
    known: &Known,
    key: &str,
    crafting: &Identifier,
) -> Option<(String, u32)> {
    let stack = known.borrow().get(key).cloned()?;
    for size in [3u32, 2] {
        let slots = vec![Some(stack.clone()); (size * size) as usize];
        let input = RecipeInput::Crafting {
            width: size,
            height: size,
            slots,
        };
        let Ok(Some(matched)) = level.recipe_for(host, crafting, &input) else {
            continue;
        };
        let output = matched.output;
        if output.count() == 0 {
            continue;
        }
        let input = RecipeInput::Crafting {
            width: 1,
            height: 1,
            slots: vec![Some(output.clone())],
        };
        let Ok(Some(reverse)) = level.recipe_for(host, crafting, &input) else {
            continue;
        };
        if reverse.output.count() != size * size || !reverse.output.same_item(&stack) {
            continue;
        }
        let needed = (size * size) / output.count().max(1);
        let output_key = stack_key(host, &output);
        known.borrow_mut().insert(output_key.clone(), output);
        return Some((output_key, needed));
    }
    None
}

/// The next tier down: a crafting recipe makes `key`, every one of its
/// ingredients accepts one common item, and one `key` crafts back to that
/// many items.
fn crafting_lower(
    host: &dyn Host,
    level: LevelRef,
    known: &Known,
    key: &str,
    crafting: &Identifier,
) -> Option<(String, u32)> {
    let stack = known.borrow().get(key).cloned()?;
    let recipes = host.recipes_of_type("minecraft:crafting");
    for recipe in recipes.iter() {
        let Some(result) = recipe
            .results
            .iter()
            .find(|result| result.same_item(&stack))
        else {
            continue;
        };
        let size = recipe.ingredients.len() as u32;
        if size != 9 && size != 4 {
            continue;
        }
        let Some(matched) = try_match(host, &recipe.ingredients) else {
            continue;
        };
        let input = RecipeInput::Crafting {
            width: 1,
            height: 1,
            slots: vec![Some(result.clone())],
        };
        let Ok(Some(reverse)) = level.recipe_for(host, crafting, &input) else {
            continue;
        };
        if reverse.output.count() != size || !reverse.output.same_item(&matched) {
            continue;
        }
        let matched_key = stack_key(host, &matched);
        known.borrow_mut().insert(matched_key.clone(), matched);
        return Some((matched_key, size));
    }
    None
}

/// One item every ingredient of a 3x3 or 2x2 recipe accepts (upstream
/// `CompactingUtil.tryMatch`), as a stack.
fn try_match(host: &dyn Host, ingredients: &[Ingredient]) -> Option<ItemStack> {
    if ingredients.len() != 9 && ingredients.len() != 4 {
        return None;
    }
    let first = &ingredients[0];
    for candidate in first.order.iter().chain(first.items.iter()) {
        if ingredients
            .iter()
            .all(|ingredient| ingredient.items.contains(candidate))
        {
            return vanilla_stack(host, candidate);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Breaking, placing and the command
// ---------------------------------------------------------------------------

/// A player breaks a drawer (`BreakBlockEvent`): keep its contents for the loot drop.
/// The container is declared kept (`keeps_contents`), so no view slot scatters: the stash carries
/// the whole reconciled amount and the upgrade stacks.
pub fn break_block(host: &mut dyn ServerHost, event: &mut mod_api::BreakBlockEvent<'_>) -> Flow {
    let block = event.state.block().id(&*host);
    if !event.cancelled {
        let dimension = host.dimension().to_owned();
        if is_drawer(&block)
            || crate::runtime::is_fluid_drawer(&block)
            || block == crate::runtime::ARMORY_BLOCK
        {
            stash_bulk(host, &dimension, event.pos);
        }
        if block == CONTROLLER_BLOCK {
            stash_controller(host, &dimension, event.pos);
        }
        clear_kept_container(host, &dimension, event.pos, &block);
    }
    Flow::Continue
}

/// An explosion is about to break blocks: keep the drawers' bulk for their loot drops.
pub fn explosion_detonate(
    host: &mut dyn ServerHost,
    event: &mut mod_api::ExplosionDetonateEvent<'_>,
) {
    let dimension = event.dimension.to_owned();
    let positions: Vec<[i32; 3]> = event.blocks.clone();
    for pos in positions {
        let Some(level) = host.level(&dimension) else {
            return;
        };
        let Some(block) = level.block(&*host, pos) else {
            continue;
        };
        let id = block.id(&*host);
        if is_drawer(&id)
            || crate::runtime::is_fluid_drawer(&id)
            || id == crate::runtime::ARMORY_BLOCK
        {
            stash_bulk(host, &dimension, pos);
        }
        if id == CONTROLLER_BLOCK {
            stash_controller(host, &dimension, pos);
        }
        clear_kept_container(host, &dimension, pos, &id);
    }
}

/// Empties one of our block entities' live container slots before removal.
///
/// At Horizon ee172b7 the engine's removal fallback (`horizon-world`
/// `removal::pre_remove`) reads the block's template class: these blocks ride
/// the `minecraft:barrel` template (`Class::Barrel`), so even with
/// `block_container_keeps_contents` registered the fallback still spills the
/// first 27 block-entity slots. Our stash already carries the contents for the
/// drop (and the controller entries are views of the linked drawers, never
/// dropped), so the live slots are cleared here and the removal finds nothing
/// to scatter.
fn clear_kept_container(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3], block: &str) {
    let slots = if is_drawer(block) || crate::runtime::is_fluid_drawer(block) {
        view_count(block) + upgrade_slots(block)
    } else if block == CONTROLLER_BLOCK {
        CONTROLLER_ENTRIES + CONTROLLER_UPGRADE_SLOTS
    } else if block == CONTROLLER_EXTENSION_BLOCK {
        CONTROLLER_ENTRIES
    } else if block == crate::runtime::ARMORY_BLOCK {
        crate::runtime::ARMORY_SLOTS
    } else {
        return;
    };
    let Some(level) = host.level(dimension) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let outcome: Result<(), ()> = host.transaction(|host, tx| {
        for slot in 0..slots {
            let _ = entity.set_item_slot(host, tx, slot as u32, None);
        }
        Ok(())
    });
    let _ = outcome;
}

/// Stashes a drawer's contents for its loot drop: the whole amount per view plus the upgrade stacks.
///
/// The drawer is reconciled with the view slot first, like a click's write-back: a take the tick has
/// not seen yet has already left the slot, and packing the saved amount into the drop would hand the
/// withdrawal out a second time. The container is kept (`keeps_contents`), so nothing scatters and
/// the drop carries the reconciled amount as it stands.
fn stash_bulk(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3]) {
    let Some(level) = host.level(dimension) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let Some(nbt) = entity.data(&*host) else {
        return;
    };
    let Some(block) = level.block(&*host, pos) else {
        return;
    };
    let block_id = block.id(&*host);
    if block_id == crate::runtime::ARMORY_BLOCK {
        stash_armory(host, dimension, pos);
        return;
    }
    if crate::runtime::is_fluid_drawer(&block_id) {
        stash_fluid(host, dimension, pos, entity, &nbt);
        return;
    }
    if crate::runtime::is_ender(&block_id) {
        stash_ender(host, dimension, pos, entity, &nbt);
        return;
    }
    if is_compacting(&block_id) {
        let views = crate::runtime::compacting_views(&block_id);
        stash_compacting(host, dimension, pos, entity, &nbt, views);
        return;
    }
    let (views, base) = drawer_shape(&block_id);
    let mut upgrade_stacks: Vec<(usize, ItemStack)> = Vec::new();
    for slot in views..views + UPGRADE_SLOTS {
        if let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32) {
            upgrade_stacks.push((slot, stack));
        }
    }
    let any_item = (0..views).any(|slot| tag(&nbt, slot_keys(slot).0).is_some());
    // A framed drawer's style rides its drop even when it holds nothing
    // (upstream `copyTo` saves the style beside the contents).
    let has_style = tag(&nbt, KEY_STYLE).is_some();
    if !any_item && upgrade_stacks.is_empty() && !has_style {
        return;
    }
    let (mut drawer, stacks) = read_drawer(&*host, &nbt, views, base);
    let mut rejected: Vec<ItemStack> = Vec::new();
    for slot in 0..views {
        let slot_max = stacks
            .get(slot)
            .and_then(Option::as_ref)
            .map_or(64, |stack| max_stack_of(&*host, stack));
        if let Some(stack) = settle(&*host, entity, &mut drawer, slot, slot_max) {
            rejected.push(stack);
        }
    }
    let _ = rejected;
    refresh_upgrades(&*host, entity, &mut drawer, UPGRADE_SLOTS);
    let mut data = drawer_data(&nbt);
    let mut any_bulk = false;
    for slot in 0..views {
        // The container is kept: no view slot scatters on removal, so the drop
        // carries the whole reconciled amount, not `amount − view`.
        let bulk = drawer.amount(slot);
        if bulk > 0 || drawer.item(slot).is_some() {
            any_bulk = true;
        }
        data.insert(slot_keys(slot).1.into(), Tag::Int(bulk as i32));
    }
    if !any_bulk && upgrade_stacks.is_empty() && !has_style {
        return;
    }
    if drawer.upgrade_mult() > 1 {
        data.insert(
            KEY_UPGRADE.into(),
            Tag::Long(i64::from(drawer.upgrade_mult())),
        );
    } else {
        data.remove(&KEY_UPGRADE.into());
    }
    // The upgrade stacks themselves travel beside the saved keys, so a placed
    // drawer carries the same tiers in the same slots.
    for (slot, stack) in &upgrade_stacks {
        if let Some(item_nbt) = stack.to_nbt(&*host) {
            let upg_key = format!("upg{slot}");
            data.insert(upg_key.as_str().into(), Tag::Compound(item_nbt));
        }
    }
    let dimension = dimension.to_owned();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state
        .stash
        .retain(|entry| !(entry.dimension == dimension && entry.pos == pos));
    state.stash.push(Stash {
        dimension,
        pos,
        data,
        at: Instant::now(),
    });
}

/// The ender drawer's stash: its contents stay in the level's shared store
/// (they are keyed by frequency, not held by the block), so the drop carries the
/// frequency - a re-place reconnects to the same shared drawer - and the utility
/// upgrade stacks, which live in the block's menu-only slots (upstream saves the
/// whole tile NBT in the broken item).
fn stash_ender(
    host: &mut dyn ServerHost,
    dimension: &str,
    pos: [i32; 3],
    entity: BlockEntityRef,
    nbt: &Compound,
) {
    let frequency =
        frequency_of(nbt).unwrap_or_else(|| crate::runtime::default_frequency(dimension, pos));
    let mut data = Compound::new();
    data.insert(KEY_FREQUENCY.into(), Tag::String(frequency.as_str().into()));
    for slot in 1..1 + upgrade_slots(crate::runtime::ENDER_BLOCK) {
        if let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32)
            && let Some(item_nbt) = stack.to_nbt(&*host)
        {
            let upg_key = format!("upg{slot}");
            data.insert(upg_key.as_str().into(), Tag::Compound(item_nbt));
        }
    }
    let dimension = dimension.to_owned();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state
        .stash
        .retain(|entry| !(entry.dimension == dimension && entry.pos == pos));
    state.stash.push(Stash {
        dimension,
        pos,
        data,
        at: Instant::now(),
    });
}

/// A fluid drawer's stash: the tanks are the game's `fluids` list, which the
/// removed container does not spill, so the drop carries the list itself (and
/// the lock and the upgrade stacks). A placement copies it back.
fn stash_fluid(
    host: &mut dyn ServerHost,
    dimension: &str,
    pos: [i32; 3],
    entity: BlockEntityRef,
    nbt: &Compound,
) {
    let mut upgrade_stacks: Vec<(usize, ItemStack)> = Vec::new();
    for slot in 0..UPGRADE_SLOTS {
        if let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32) {
            upgrade_stacks.push((slot, stack));
        }
    }
    let fluids = tag(nbt, KEY_FLUIDS).cloned();
    let holds_fluid = match &fluids {
        Some(Tag::List(list)) => list.iter().any(|entry| {
            matches!(entry,
                Tag::Compound(map)
                    if matches!(tag(map, KEY_FLUID_AMOUNT), Some(Tag::Int(amount)) if *amount > 0))
        }),
        _ => false,
    };
    let locked = matches!(tag(nbt, KEY_LOCKED), Some(Tag::Byte(1)));
    if !holds_fluid && upgrade_stacks.is_empty() && !locked {
        return;
    }
    let mut data = Compound::new();
    if let Some(list) = fluids {
        data.insert(KEY_FLUIDS.into(), list);
    }
    if locked {
        data.insert(KEY_LOCKED.into(), Tag::Byte(1));
    }
    for (slot, stack) in &upgrade_stacks {
        if let Some(item_nbt) = stack.to_nbt(&*host) {
            let upg_key = format!("upg{slot}");
            data.insert(upg_key.as_str().into(), Tag::Compound(item_nbt));
        }
    }
    let dimension = dimension.to_owned();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state
        .stash
        .retain(|entry| !(entry.dimension == dimension && entry.pos == pos));
    state.stash.push(Stash {
        dimension,
        pos,
        data,
        at: Instant::now(),
    });
}

/// The compacting drawer's stash: the container is kept, so the drop carries the
/// shared amount whole (plus the chain and the upgrade stacks).
fn stash_compacting(
    host: &mut dyn ServerHost,
    dimension: &str,
    pos: [i32; 3],
    entity: BlockEntityRef,
    nbt: &Compound,
    views: usize,
) {
    let mut upgrade_stacks: Vec<(usize, ItemStack)> = Vec::new();
    for slot in views..views + COMPACTING_UPGRADE_SLOTS {
        if let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32) {
            upgrade_stacks.push((slot, stack));
        }
    }
    let (mut drawer, stacks) = read_compacting(&*host, nbt, views);
    for slot in 0..views {
        let slot_max = stacks
            .get(slot)
            .and_then(Option::as_ref)
            .map_or(64, |stack| max_stack_of(&*host, stack));
        let _ = settle(&*host, entity, &mut drawer, slot, slot_max);
    }
    refresh_upgrades(&*host, entity, &mut drawer, COMPACTING_UPGRADE_SLOTS);
    // The container is kept: none of the rendered tier views scatters on
    // removal, so the drop carries the shared amount as it stands.
    let bulk = drawer.low;
    if bulk == 0 && upgrade_stacks.is_empty() && !drawer.locked {
        return;
    }
    let mut data = drawer_data(nbt);
    data.insert(KEY_AMOUNT.into(), Tag::Long(bulk as i64));
    if drawer.upgrade_mult() > 1 {
        data.insert(
            KEY_UPGRADE.into(),
            Tag::Long(i64::from(drawer.upgrade_mult())),
        );
    } else {
        data.remove(&KEY_UPGRADE.into());
    }
    for (slot, stack) in &upgrade_stacks {
        if let Some(item_nbt) = stack.to_nbt(&*host) {
            let upg_key = format!("upg{slot}");
            data.insert(upg_key.as_str().into(), Tag::Compound(item_nbt));
        }
    }
    let dimension = dimension.to_owned();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state
        .stash
        .retain(|entry| !(entry.dimension == dimension && entry.pos == pos));
    state.stash.push(Stash {
        dimension,
        pos,
        data,
        at: Instant::now(),
    });
}

/// The controller's stash: its entries are views of the linked drawers (they
/// stay in the drawers), so only its storage-upgrade stacks travel in its drop.
/// The container is kept, so nothing scatters beside it.
fn stash_controller(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3]) {
    let Some(level) = host.level(dimension) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let nbt = entity.data(&*host).unwrap_or_default();
    let mut data = Compound::new();
    if let Some(Tag::List(list)) = tag(&nbt, KEY_LINKS) {
        data.insert(KEY_LINKS.into(), Tag::List(list.clone()));
    }
    for slot in CONTROLLER_ENTRIES..CONTROLLER_ENTRIES + CONTROLLER_UPGRADE_SLOTS {
        if let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32)
            && let Some(item_nbt) = stack.to_nbt(&*host)
        {
            data.insert(
                format!("upg{slot}").as_str().into(),
                Tag::Compound(item_nbt),
            );
        }
    }
    if data.is_empty() {
        return;
    }
    let dimension = dimension.to_owned();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state
        .stash
        .retain(|entry| !(entry.dimension == dimension && entry.pos == pos));
    state.stash.push(Stash {
        dimension,
        pos,
        data,
        at: Instant::now(),
    });
}

/// Attaches a broken drawer's contents to its item drop.
pub fn loot_drops(host: &mut dyn ServerHost, event: &mut mod_api::LootDropsEvent<'_>) {
    let Some((pos, state)) = event.context.block else {
        return;
    };
    let block = state.block().id(&*host);
    if !is_drawer(&block)
        && !crate::runtime::is_fluid_drawer(&block)
        && block != CONTROLLER_BLOCK
        && block != crate::runtime::ARMORY_BLOCK
    {
        return;
    }
    let Some(index) = event
        .drops
        .iter()
        .position(|stack| stack.item().id(&*host) == block)
    else {
        return;
    };
    let dimension = event.context.dimension.to_owned();
    let data = {
        let mut guard = core();
        let state = guard.get_or_insert_with(Core::default);
        let found = state
            .stash
            .iter()
            .position(|entry| entry.dimension == dimension && entry.pos == pos);
        found.map(|index| state.stash.remove(index).data)
    };
    let Some(data) = data else {
        return;
    };
    if data.is_empty() {
        return;
    }
    let _ = event.drops[index].set(&DrawerContents, data);
}

/// A drawer is placed from a stack: restore the contents its component carries.
fn block_placed(host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
    let block = event.state.block().id(&*host);
    if block == CONTROLLER_BLOCK {
        let Some(contents) = event.stack.get(&DrawerContents) else {
            return;
        };
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let Some(entity) = host.block_entity(level, event.pos) else {
            return;
        };
        // The linked positions ride the drop as upstream's whole-tile NBT does;
        // the rendered entry map (`e`/`v`) does not, so the first tick reads no take.
        if let Some(links) = contents.get(&KEY_LINKS.into()) {
            let mut data = entity.data(&*host).unwrap_or_default();
            data.insert(KEY_LINKS.into(), links.clone());
            let _ = entity.replace_data(host, data);
        }
        for slot in CONTROLLER_ENTRIES..CONTROLLER_ENTRIES + CONTROLLER_UPGRADE_SLOTS {
            if let Some(Tag::Compound(item)) = contents.get(&format!("upg{slot}").as_str().into())
                && let Some(stack) = ItemStack::from_nbt(&*host, item)
            {
                let _ = host.transaction(|host, tx| {
                    entity.set_item_slot(host, tx, slot as u32, Some(stack))
                });
            }
        }
        host.block_entity_sync(event.pos);
        return;
    }
    if block == crate::runtime::ARMORY_BLOCK {
        if let Some(contents) = event.stack.get(&DrawerContents) {
            armory_placed(host, &contents, event.pos);
        }
        return;
    }
    if crate::runtime::is_ender(&block) {
        let Some(contents) = event.stack.get(&DrawerContents) else {
            return;
        };
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        let Some(entity) = host.block_entity(level, event.pos) else {
            return;
        };
        let mut data = entity.data(&*host).unwrap_or_default();
        if let Some(Tag::String(frequency)) = contents.get(&KEY_FREQUENCY.into()) {
            data.insert(KEY_FREQUENCY.into(), Tag::String(frequency.clone()));
        }
        // A fresh container: the first tick renders the shared view instead of
        // reading an empty slot as a take.
        data.remove(&KEY_LAST_VIEW.into());
        let _ = entity.replace_data(host, data);
        // The utility upgrade stacks ride the same drop, as upstream's tile NBT
        // does: a placement puts them back into their menu slots.
        for slot in 1..1 + upgrade_slots(&block) {
            let upg_key = format!("upg{slot}");
            if let Some(Tag::Compound(item)) = contents.get(&upg_key.as_str().into())
                && let Some(stack) = ItemStack::from_nbt(&*host, item)
            {
                let _ = host.transaction(|host, tx| {
                    entity.set_item_slot(host, tx, slot as u32, Some(stack))
                });
            }
        }
        host.block_entity_sync(event.pos);
        return;
    }
    if !is_drawer(&block) && !crate::runtime::is_fluid_drawer(&block) {
        return;
    }
    let Some(contents) = event.stack.get(&DrawerContents) else {
        return;
    };
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(entity) = host.block_entity(level, event.pos) else {
        return;
    };
    let mut data = entity.data(&*host).unwrap_or_default();
    let views = view_count(&block);
    let upgrades = upgrade_slots(&block);
    let mut upgrade_stacks: Vec<(usize, ItemStack)> = Vec::new();
    for slot in views..views + upgrades {
        if let Some(Tag::Compound(item)) = contents.get(&format!("upg{slot}").as_str().into())
            && let Some(stack) = ItemStack::from_nbt(&*host, item)
        {
            upgrade_stacks.push((slot, stack));
        }
    }
    for (key, value) in &contents {
        if (views..views + upgrades)
            .any(|slot| key.0 == format!("upg{slot}").encode_utf16().collect::<Vec<u16>>())
        {
            continue;
        }
        data.insert(key.clone(), value.clone());
    }
    if is_compacting(&block) {
        // The rendered counts are a property of the old container, not of the
        // contents: a fresh block entity's slots are empty, so the first tick
        // must not read them as takes against the carried amount.
        for key in KEY_VIEW {
            data.remove(&key.into());
        }
    }
    let _ = entity.replace_data(host, data);
    for (slot, stack) in upgrade_stacks {
        let _ =
            host.transaction(|host, tx| entity.set_item_slot(host, tx, slot as u32, Some(stack)));
    }
    // The fresh container is empty: render the views the restored amounts imply, so the
    // first tick reads them as the drawer's own state instead of a take (the compacting
    // drawer reconciles against its own last-rendered counts instead).
    if !is_compacting(&block) {
        let restored_nbt = entity.data(&*host).unwrap_or_default();
        let (restored, stacks) = read_for(&*host, &block, &restored_nbt);
        let max_stacks: Vec<u32> = (0..restored.views())
            .map(|slot| {
                stacks
                    .get(slot)
                    .and_then(Option::as_ref)
                    .map_or(64, |stack| max_stack_of(&*host, stack))
            })
            .collect();
        for (slot, count) in restored_view_counts(&restored, &max_stacks)
            .into_iter()
            .enumerate()
        {
            if count == 0 {
                continue;
            }
            if let Some(stored) = stacks.get(slot).and_then(Option::as_ref) {
                let mut view = stored.clone();
                let _ = view.set_count(count);
                let _ = host.transaction(|host, tx| {
                    entity.set_item_slot(host, tx, slot as u32, Some(view))
                });
            }
        }
    }
    host.block_entity_sync(event.pos);
}

/// Run `/functionalstorage info <pos>`.
pub fn run_command(host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
    if event.command.literals.first().map(String::as_str) != Some("functionalstorage") {
        return Flow::Continue;
    }
    if event.command.literals.get(1).map(String::as_str) != Some("info") {
        return Flow::Continue;
    }
    let Some(CommandArgumentValue::BlockPos(pos)) = event.command.argument("pos") else {
        let _ = host
            .commands()
            .feedback(Text::literal("usage: /functionalstorage info <x> <y> <z>"));
        return Flow::Cancel;
    };
    let pos = *pos;
    if let Some(line) = controller_readout(&*host, pos) {
        let _ = host.commands().feedback(Text::literal(line));
        return Flow::Cancel;
    }
    if let Some(line) = armory_readout(&*host, pos) {
        let _ = host.commands().feedback(Text::literal(line));
        return Flow::Cancel;
    }
    if let Some(line) = fluid_readout(&*host, pos) {
        let _ = host.commands().feedback(Text::literal(line));
        return Flow::Cancel;
    }
    if let Some(line) = ender_readout(host, pos) {
        let _ = host.commands().feedback(Text::literal(line));
        return Flow::Cancel;
    }
    let line = match read_state(&*host, pos) {
        Some((drawer, stacks)) => {
            // One `amount/limit kind` chunk per big slot (the 1x1 form is unchanged).
            let chunks: Vec<String> = (0..drawer.views())
                .map(|slot| {
                    let stored = stacks.get(slot).and_then(Option::as_ref);
                    let max_stack = stored.map_or(64, |stack| max_stack_of(&*host, stack));
                    let item = stored
                        .as_ref()
                        .map_or_else(|| "empty".to_owned(), |stack| stack.item().id(&*host));
                    format!(
                        "{}/{} {}",
                        drawer.amount(slot),
                        drawer.limit(slot, max_stack),
                        item
                    )
                })
                .collect();
            format!(
                "{}: {}{}{}",
                block_id(host, pos),
                chunks.join(", "),
                if drawer.locked { " locked" } else { "" },
                framed_style_at(&*host, pos)
                    .map_or_else(String::new, |style| format!(" style {style}"))
            )
        }
        // Anything that is not one of our drawers gets the same generic answer: naming the block
        // would let a caller probe for hidden blocks anywhere the server has it loaded, and the
        // stored item and amount are a drawer's business only.
        None => "Not a drawer.".to_owned(),
    };
    let _ = host.commands().feedback(Text::literal(line));
    Flow::Cancel
}

/// The framed style at `pos` as [`style_text`] names it, `none` for a framed drawer
/// that has not been styled yet: None for a wooden drawer.
fn framed_style_at(host: &dyn ServerHost, pos: [i32; 3]) -> Option<String> {
    if !crate::runtime::is_framed(&block_id(host, pos)) {
        return None;
    }
    let level = host.level(host.dimension())?;
    let nbt = host.block_entity(level, pos)?.data(host)?;
    Some(style_text(&nbt).unwrap_or_else(|| "none".to_owned()))
}

/// The block id at `pos`, or "" where no level is in place.
fn block_id(host: &dyn ServerHost, pos: [i32; 3]) -> String {
    host.level(host.dimension())
        .and_then(|level| level.block(host, pos))
        .map(|block| block.id(host))
        .unwrap_or_default()
}

/// A fluid drawer's readout: its block id and one `mB/capacity fluid` chunk per
/// tank (the same shape the item readout uses); none when the block at `pos` is
/// not a carried fluid drawer.
fn fluid_readout(host: &dyn ServerHost, pos: [i32; 3]) -> Option<String> {
    let level = host.level(host.dimension())?;
    let block = level.block(host, pos)?;
    let id = block.id(host);
    if !crate::runtime::is_fluid_drawer(&id) {
        return None;
    }
    let (tanks, base) = crate::runtime::fluid_shape(&id)?;
    let entity = host.block_entity(level, pos)?;
    let nbt = entity.data(host)?;
    let drawer = read_fluids(&nbt, tanks, crate::runtime::fluid_capacity(base));
    let locked = matches!(tag(&nbt, KEY_LOCKED), Some(Tag::Byte(1)));
    Some(format!(
        "{}: {}{}",
        id,
        fluid_chunks(&drawer).join(", "),
        if locked { " locked" } else { "" }
    ))
}

/// An ender drawer's readout: its block id and one `amount/limit kind` chunk for
/// its shared big slot (the same shape the item readout uses), read from the
/// level store so every drawer of a frequency answers the same.
fn ender_readout(host: &mut dyn ServerHost, pos: [i32; 3]) -> Option<String> {
    let level = host.level(host.dimension())?;
    let block = level.block(&*host, pos)?;
    let id = block.id(&*host);
    if !crate::runtime::is_ender(&id) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let nbt = entity.data(&*host)?;
    let (drawer, stacks) = read_ender(host, &nbt);
    let stored = stacks.first().and_then(Option::as_ref);
    let max_stack = stored.map_or(64, |stack| max_stack_of(&*host, stack));
    let item = stored.map_or_else(|| "empty".to_owned(), |stack| stack.item().id(&*host));
    Some(format!(
        "{id}: {}/{} {}{}",
        drawer.amount(0),
        drawer.limit(0, max_stack),
        item,
        if drawer.locked { " locked" } else { "" }
    ))
}

// ---------------------------------------------------------------------------
// The storage controller and its linking tool
// ---------------------------------------------------------------------------

/// The controller's container: its entries and its storage-upgrade slots. No face
/// reaches it (a hopper works the linked drawers themselves, as upstream's handlers
/// are the drawers'), and the menu shows every slot. `menu_only` is the pin's own
/// shape: the drawer upgrade slots are menu-only the same way.
fn controller_container() -> ModContainer {
    ModContainer {
        slots: CONTROLLER_ENTRIES + CONTROLLER_UPGRADE_SLOTS,
        faces: std::array::from_fn(|_| Vec::new()),
        inputs: Vec::new(),
        outputs: Vec::new(),
        menu: Some(CONTROLLER_MENU.to_owned()),
    }
}

/// The extension's container: the same entries as the controller's menu, and no
/// upgrade slots (upstream opens the controller's own GUI here; the extension
/// tile's one storage slot is not reachable from it).
fn extension_container() -> ModContainer {
    ModContainer {
        slots: CONTROLLER_ENTRIES,
        faces: std::array::from_fn(|_| Vec::new()),
        inputs: Vec::new(),
        outputs: Vec::new(),
        menu: Some(CONTROLLER_EXTENSION_MENU.to_owned()),
    }
}

/// The linking tool's saved target: the controller position (upstream
/// `FSAttachments.CONTROLLER`), as `[x, y, z]` under `controller`.
struct LinkingData;

impl Component for LinkingData {
    type Value = Compound;

    fn id(&self) -> &str {
        LINKING_COMPONENT
    }

    fn decode(&self, value: &Tag) -> Option<Self::Value> {
        match value {
            Tag::Compound(nbt) => Some(nbt.clone()),
            _ => None,
        }
    }

    fn encode(&self, value: Self::Value) -> Tag {
        Tag::Compound(value)
    }
}

/// The storage controller's Part: the block moment (it faces its placer) and the
/// block-entity moments (the tick that aggregates, the screen and its draw).
pub struct ControllerPart;

#[mod_api::horizon_part]
impl BlockPart for ControllerPart {
    /// The controller faces its placer, like the drawers.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let block = level.state_block(event.state)?;
        if block != CONTROLLER_BLOCK {
            return None;
        }
        let facing = facing_for_yaw(placement_yaw(event.context));
        Some(Some(
            level.block_state_id(&format!("{block}[facing={facing}]"))?,
        ))
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for ControllerPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        controller_tick(host, event);
    }

    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        (event.block == CONTROLLER_BLOCK).then(controller_screen)
    }

    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block == CONTROLLER_BLOCK {
            controller_draw(event);
        }
    }
}

/// The controller extension's Part: the block moment (it faces its placer) and the
/// block-entity moments (the tick that renders the controller's aggregation into
/// its own menu, the screen and its draw).
pub struct ExtensionPart;

#[mod_api::horizon_part]
impl BlockPart for ExtensionPart {
    /// The extension faces its placer, like the controller.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let block = level.state_block(event.state)?;
        if block != CONTROLLER_EXTENSION_BLOCK {
            return None;
        }
        let facing = facing_for_yaw(placement_yaw(event.context));
        Some(Some(
            level.block_state_id(&format!("{block}[facing={facing}]"))?,
        ))
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for ExtensionPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        extension_tick(host, event);
    }

    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        (event.block == CONTROLLER_EXTENSION_BLOCK).then(extension_screen)
    }

    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block == CONTROLLER_EXTENSION_BLOCK {
            controller_draw(event);
        }
    }
}

/// A tag's int-array payload, or None for another kind.
fn int_array(value: Option<&Tag>) -> Option<Vec<i32>> {
    match value {
        Some(Tag::IntArray(values)) => Some(values.clone()),
        _ => None,
    }
}

/// The linked drawer positions saved on a controller: a list of `[x, y, z]`,
/// in link order. A malformed entry is skipped, never misread as a position.
fn read_links(nbt: &Compound) -> Vec<[i32; 3]> {
    let Some(Tag::List(list)) = tag(nbt, KEY_LINKS) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| match entry {
            Tag::IntArray(values) if values.len() == 3 => Some([values[0], values[1], values[2]]),
            _ => None,
        })
        .collect()
}

/// Save the linked drawer positions, in link order.
fn write_links(nbt: &mut Compound, links: &[[i32; 3]]) {
    nbt.insert(
        KEY_LINKS.into(),
        Tag::List(
            links
                .iter()
                .map(|pos| Tag::IntArray(pos.to_vec()))
                .collect(),
        ),
    );
}

/// The controller an extension was linked to, saved as `[x, y, z]`. A
/// malformed entry is no controller, never a misread position.
fn controller_of(nbt: &Compound) -> Option<[i32; 3]> {
    int_array(tag(nbt, KEY_CONTROLLER))
        .filter(|place| place.len() == 3)
        .map(|place| [place[0], place[1], place[2]])
}

/// The linking range a controller saved (its tick writes it from the storage
/// upgrades); a fresh or unlinked one answers the base range.
fn saved_range(nbt: &Compound) -> i64 {
    match tag(nbt, KEY_RANGE) {
        Some(Tag::Int(range)) => i64::from(*range),
        _ => crate::runtime::CONTROLLER_BASE_RANGE,
    }
}

/// One readable linked drawer: where it is and the stacks its view slots hold.
struct Linked {
    pos: [i32; 3],
    stacks: Vec<Option<ItemStack>>,
}

/// What the controller aggregates: the entries, the drawers they came from (each
/// entry's `drawer` indexes this list) and the true total amount.
fn aggregate(
    host: &dyn Host,
    level: LevelRef,
    links: &[[i32; 3]],
) -> (Vec<ControllerEntry>, Vec<Linked>, u64) {
    let mut drawers = Vec::new();
    let mut read = Vec::new();
    for pos in links {
        let Some(block) = level.block(host, *pos) else {
            continue;
        };
        let block_id = block.id(host);
        if !is_drawer(&block_id) && !crate::runtime::is_fluid_drawer(&block_id) {
            continue;
        }
        let Some(entity) = host.block_entity(level, *pos) else {
            continue;
        };
        let Some(nbt) = entity.data(host) else {
            continue;
        };
        let (drawer, stacks) = read_for(host, &block_id, &nbt);
        let mut amounts = Vec::new();
        let mut max_stacks = Vec::new();
        for slot in 0..drawer.views() {
            amounts.push(drawer.amount(slot));
            max_stacks.push(
                stacks
                    .get(slot)
                    .and_then(Option::as_ref)
                    .map_or(64, |stack| max_stack_of(host, stack)),
            );
        }
        drawers.push(LinkedDrawer {
            amounts,
            max_stacks,
        });
        read.push(Linked { pos: *pos, stacks });
    }
    let entries = controller_entries(&drawers, CONTROLLER_ENTRIES);
    let total = controller_total(&entries);
    (entries, read, total)
}

/// The fluid tanks of the controller's linked fluid drawers, in link order
/// (upstream `ConnectedDrawers.getFluidHandlers`).
fn aggregate_fluids(host: &dyn Host, level: LevelRef, links: &[[i32; 3]]) -> Vec<FluidDrawer> {
    let mut drawers = Vec::new();
    for pos in links {
        let Some(block) = level.block(host, *pos) else {
            continue;
        };
        let Some(entity) = host.block_entity(level, *pos) else {
            continue;
        };
        let Some(nbt) = entity.data(host) else {
            continue;
        };
        if let Some(drawer) = drawer_fluids(&nbt, &block.id(host)) {
            drawers.push(drawer);
        }
    }
    drawers
}

/// The controller's fluid handler (upstream `ControllerFluidHandler`): one
/// entry per tank of every linked fluid drawer, in link order then tank order,
/// each reached through the drawer's own fluid capability so its lock, void and
/// creative rules still apply.
struct ControllerFluids {
    /// The controller whose linked tanks this handler aggregates. `None` is an
    /// extension with no controller saved: the handler exists but has no tanks
    /// (the pin's provider closure cannot decline once it has offered).
    controller: Option<[i32; 3]>,
}

/// The fluid side of the controller at `pos`: one (drawer position, tank)
/// selector per tank of every linked fluid drawer, in link order then tank
/// order, and the matching entries read from the drawers' saved compounds.
fn controller_fluid_side(
    host: &dyn Host,
    pos: [i32; 3],
) -> (Vec<([i32; 3], usize)>, Vec<ControllerFluidEntry>) {
    let Some(level) = host.level(host.dimension()) else {
        return (Vec::new(), Vec::new());
    };
    let Some(nbt) = host
        .block_entity(level, pos)
        .and_then(|entity| entity.data(host))
    else {
        return (Vec::new(), Vec::new());
    };
    let mut selectors = Vec::new();
    let mut drawers = Vec::new();
    for link in read_links(&nbt) {
        let Some(block) = level.block(host, link) else {
            continue;
        };
        let Some(nbt) = host
            .block_entity(level, link)
            .and_then(|entity| entity.data(host))
        else {
            continue;
        };
        let Some(drawer) = drawer_fluids(&nbt, &block.id(host)) else {
            continue;
        };
        for tank in 0..drawer.tanks.len() {
            selectors.push((link, tank));
        }
        drawers.push(drawer);
    }
    (selectors, controller_fluid_entries(&drawers))
}

/// The fluid capability a linked drawer answers, if any.
fn drawer_fluid_handler(
    host: &mut dyn ServerHost,
    pos: [i32; 3],
) -> Option<Capability<dyn ResourceHandler<FluidResource>>> {
    let level = host.level(host.dimension())?;
    level.capability(host, &FLUIDS, pos, None)
}

impl ControllerFluids {
    /// The (drawer position, tank) selectors behind the handler, in link order
    /// then tank order.
    fn selectors(&self, host: &mut dyn ServerHost) -> Vec<([i32; 3], usize)> {
        match self.controller {
            Some(pos) => controller_fluid_side(&*host, pos).0,
            None => Vec::new(),
        }
    }
}

impl ResourceHandler<FluidResource> for ControllerFluids {
    fn size(&self, host: &mut dyn ServerHost) -> usize {
        self.selectors(host).len()
    }

    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<FluidResource> {
        let (pos, tank) = *self.selectors(host).get(index)?;
        drawer_fluid_handler(host, pos)?.resource(host, tank)
    }

    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        let Some((pos, tank)) = self.selectors(host).get(index).copied() else {
            return 0;
        };
        drawer_fluid_handler(host, pos).map_or(0, |handler| handler.amount(host, tank))
    }

    fn capacity(&self, host: &mut dyn ServerHost, index: usize, resource: &FluidResource) -> u32 {
        let Some((pos, tank)) = self.selectors(host).get(index).copied() else {
            return 0;
        };
        drawer_fluid_handler(host, pos).map_or(0, |handler| handler.capacity(host, tank, resource))
    }

    fn is_valid(&self, host: &mut dyn ServerHost, index: usize, resource: &FluidResource) -> bool {
        let Some((pos, tank)) = self.selectors(host).get(index).copied() else {
            return false;
        };
        drawer_fluid_handler(host, pos)
            .is_some_and(|handler| handler.is_valid(host, tank, resource))
    }

    fn insert(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        index: usize,
        resource: &FluidResource,
        amount: u32,
    ) -> u32 {
        let Some((pos, tank)) = self.selectors(host).get(index).copied() else {
            return 0;
        };
        let Some(handler) = drawer_fluid_handler(host, pos) else {
            return 0;
        };
        handler.insert(host, tx, tank, resource, amount)
    }

    fn extract(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        index: usize,
        resource: &FluidResource,
        amount: u32,
    ) -> u32 {
        let Some((pos, tank)) = self.selectors(host).get(index).copied() else {
            return 0;
        };
        let Some(handler) = drawer_fluid_handler(host, pos) else {
            return 0;
        };
        handler.extract(host, tx, tank, resource, amount)
    }

    /// Upstream `fill`: a tank already holding the fluid first, then an empty one.
    fn insert_any(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        resource: &FluidResource,
        amount: u32,
    ) -> u32 {
        let Some(controller) = self.controller else {
            return 0;
        };
        let (selectors, entries) = controller_fluid_side(&*host, controller);
        if selectors.is_empty() {
            return 0;
        }
        let holds: Vec<bool> = selectors
            .iter()
            .map(|(pos, tank)| {
                drawer_fluid_handler(host, *pos)
                    .and_then(|handler| handler.resource(host, *tank))
                    .is_some_and(|held| held == *resource)
            })
            .collect();
        for index in fill_order(&entries, |index| holds[index]) {
            let (pos, tank) = selectors[index];
            let Some(handler) = drawer_fluid_handler(host, pos) else {
                continue;
            };
            let went = handler.insert(host, tx, tank, resource, amount);
            if went > 0 {
                return went;
            }
        }
        0
    }

    /// Upstream `drain(int)`: the first non-empty tank.
    fn extract_any(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        resource: &FluidResource,
        amount: u32,
    ) -> u32 {
        let Some(controller) = self.controller else {
            return 0;
        };
        let (selectors, entries) = controller_fluid_side(&*host, controller);
        let Some(index) = drain_target(&entries) else {
            return 0;
        };
        let (pos, tank) = selectors[index];
        let Some(handler) = drawer_fluid_handler(host, pos) else {
            return 0;
        };
        handler.extract(host, tx, tank, resource, amount)
    }
}

/// One server tick of a controller: save its linking range from the storage
/// upgrades in its menu slots, then run the aggregation.
fn controller_tick(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let Some(level) = level_in_place(&*host) else {
        return;
    };
    let Some(block) = level.block(&*host, pos) else {
        return;
    };
    if block.id(&*host) != CONTROLLER_BLOCK {
        return;
    }
    // The range is the storage upgrades' product (upstream `getStorageMultiplier`
    // over the controller's own storage slots); it is saved so the linking click
    // and the readout read it without the menu.
    let mults: Vec<u32> = event
        .entity
        .items
        .iter()
        .skip(CONTROLLER_ENTRIES)
        .filter_map(|stack| stack.as_ref())
        .filter_map(|stack| crate::runtime::storage_upgrade_mult(&stack.item().id(&*host)))
        .collect();
    let range = crate::runtime::controller_range(&mults);
    event.entity.nbt.insert(
        KEY_RANGE.into(),
        Tag::Int(i32::try_from(range).unwrap_or(i32::MAX)),
    );
    let links = read_links(&event.entity.nbt);
    aggregate_tick(host, event, &links, range);
}

/// The extension's tick: the aggregation of the controller it was linked to,
/// rendered into its own menu slots (upstream `StorageControllerExtensionTile`
/// returns its controller's storage, fluid handler and GUI).
fn extension_tick(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let Some(level) = level_in_place(&*host) else {
        return;
    };
    let Some(block) = level.block(&*host, pos) else {
        return;
    };
    if block.id(&*host) != CONTROLLER_EXTENSION_BLOCK {
        return;
    }
    let source = controller_of(&event.entity.nbt).and_then(|controller| {
        let entity = host.block_entity(level, controller)?;
        let nbt = entity.data(&*host)?;
        Some((read_links(&nbt), saved_range(&nbt)))
    });
    let Some((links, range)) = source else {
        // No controller (never linked, or it was removed): the extension shows nothing.
        let data = vec![
            0,
            0,
            i32::try_from(crate::runtime::CONTROLLER_BASE_RANGE).unwrap_or(i32::MAX),
            0,
            0,
        ];
        if event.entity.items.iter().all(Option::is_none) && event.entity.data == data {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        }
        event.entity.items.fill(None);
        event.entity.data = data;
        host.block_entity_sync(pos);
        return;
    };
    aggregate_tick(host, event, &links, range);
}

/// One tick of an aggregation menu (the controller's or its extension's):
/// reconcile a take the menu made since the last render into the drawer it
/// mirrors, aggregate the linked drawers into the menu slots, save the source
/// and shown count of each entry for the next reconcile, and answer `Unchanged`
/// while nothing moves.
fn aggregate_tick(
    host: &mut dyn ServerHost,
    event: &mut BlockEntityTickEvent<'_>,
    links: &[[i32; 3]],
    range: i64,
) {
    let pos = event.pos;
    let Some(level) = level_in_place(&*host) else {
        return;
    };
    let before_nbt = event.entity.nbt.clone();
    let before_items = event.entity.items.clone();
    let before_data = event.entity.data.clone();
    // 1. A take from an entry since the last render: the slot lost what the
    //    engine moved, so the drawer it mirrors loses it too. The last shown
    //    count is saved per entry (`v<i>`), never re-derived from the drawer:
    //    a drawer that grew meanwhile must not read as a take.
    let last: Vec<u32> = (0..CONTROLLER_ENTRIES)
        .map(|index| match tag(&event.entity.nbt, &format!("v{index}")) {
            Some(Tag::Int(n)) if *n > 0 => *n as u32,
            _ => 0,
        })
        .collect();
    let observed: Vec<Option<u32>> = (0..CONTROLLER_ENTRIES)
        .map(|index| {
            event
                .entity
                .items
                .get(index)
                .and_then(Option::as_ref)
                .map(ItemStack::count)
        })
        .collect();
    for take in take_deltas(&last, &observed) {
        let Some(place) = int_array(tag(&event.entity.nbt, &format!("e{}", take.index))) else {
            continue;
        };
        if place.len() != 4 {
            continue;
        }
        let drawer_pos = [place[0], place[1], place[2]];
        let Ok(view_slot) = usize::try_from(place[3]) else {
            continue;
        };
        let Some((drawer, stacks)) = read_state(&*host, drawer_pos) else {
            continue;
        };
        let max_stack = stacks
            .get(view_slot)
            .and_then(Option::as_ref)
            .map_or(64, |stack| max_stack_of(&*host, stack));
        let count = take.count.min(drawer.amount(view_slot));
        if count == 0 {
            continue;
        }
        let _ = mutate(host, drawer_pos, |drawer, _| {
            drawer.extract(view_slot, count, max_stack);
            Vec::new()
        });
    }
    // 2. Aggregate the linked drawers into the entries; an entry's source and
    //    shown count ride the compound so step 1 can name them next tick.
    let (entries, read, total) = aggregate(&*host, level, links);
    if event.entity.items.len() < CONTROLLER_ENTRIES {
        event.entity.items.resize(CONTROLLER_ENTRIES, None);
    }
    for index in 0..CONTROLLER_ENTRIES {
        let entry = entries.get(index).copied();
        let stack = entry.and_then(|entry| {
            if entry.view == 0 {
                return None;
            }
            let linked = read.get(entry.drawer)?;
            let stack = linked.stacks.get(entry.slot)?.as_ref()?;
            let mut view = stack.clone();
            let _ = view.set_count(entry.view);
            Some(view)
        });
        let shown = stack.as_ref().map_or(0, ItemStack::count);
        event.entity.items[index] = stack;
        let key = format!("e{index}");
        let shown_key = format!("v{index}");
        match entry {
            Some(entry) => {
                let place = read.get(entry.drawer).map_or([0; 3], |linked| linked.pos);
                let placed = Tag::IntArray(vec![place[0], place[1], place[2], entry.slot as i32]);
                event.entity.nbt.insert(key.as_str().into(), placed);
                event
                    .entity
                    .nbt
                    .insert(shown_key.as_str().into(), Tag::Int(shown as i32));
            }
            None => {
                event.entity.nbt.remove(&key.as_str().into());
                event.entity.nbt.remove(&shown_key.as_str().into());
            }
        }
    }
    let fluids = aggregate_fluids(&*host, level, links);
    let fluid_entries = controller_fluid_entries(&fluids);
    let tanks = fluid_entries
        .iter()
        .filter(|entry| entry.amount > 0)
        .count();
    let data = vec![
        total.min(i32::MAX as u64) as i32,
        read.len().min(i32::MAX as usize) as i32,
        i32::try_from(range).unwrap_or(i32::MAX),
        crate::runtime::controller_fluid_total(&fluid_entries).min(i32::MAX as u64) as i32,
        tanks.min(i32::MAX as usize) as i32,
    ];
    if event.entity.data != data {
        event.entity.data = data;
    }
    if event.entity.nbt == before_nbt
        && event.entity.items == before_items
        && event.entity.data == before_data
    {
        *event.reply = BlockEntityTickReply::Unchanged;
    } else {
        host.block_entity_sync(pos);
    }
}

/// The controller's and its extension's readout for `/functionalstorage info`:
/// the true total, how many linked drawers answered and the linking range. The
/// extension answers its controller's aggregation (upstream delegates the
/// whole storage to it).
fn controller_readout(host: &dyn ServerHost, pos: [i32; 3]) -> Option<String> {
    let level = host.level(host.dimension())?;
    let block = level.block(host, pos)?;
    let block_id = block.id(host);
    let entity = host.block_entity(level, pos)?;
    let nbt = entity.data(host)?;
    let (links, range) = if block_id == CONTROLLER_BLOCK {
        (read_links(&nbt), saved_range(&nbt))
    } else if block_id == CONTROLLER_EXTENSION_BLOCK {
        let controller = controller_of(&nbt)?;
        let controller_entity = host.block_entity(level, controller)?;
        let controller_nbt = controller_entity.data(host)?;
        (read_links(&controller_nbt), saved_range(&controller_nbt))
    } else {
        return None;
    };
    let (_, read, total) = aggregate(host, level, &links);
    let fluids = aggregate_fluids(host, level, &links);
    let fluid_entries = controller_fluid_entries(&fluids);
    let fluid = controller_fluid_text(&fluid_entries);
    let fluid = if fluid.is_empty() {
        String::new()
    } else {
        format!(", fluid {fluid}")
    };
    Some(format!(
        "{block_id}: {total} items in {} drawers{fluid}, range {range}",
        read.len()
    ))
}

/// A right click on the controller with the linking tool: the tool remembers it.
fn configure_controller(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    pos: [i32; 3],
    held: &ItemStack,
) {
    let mut stack = held.clone();
    let mut data = Compound::new();
    data.insert(KEY_CONTROLLER.into(), Tag::IntArray(pos.to_vec()));
    if stack.set(&LinkingData, data).is_err() {
        return;
    }
    if let Some(slot) = player.selected_slot(&*host) {
        let _ = player.set_inventory_slot(host, slot as u32, Some(stack));
    }
    let line = format!("Controller set to {} {} {}", pos[0], pos[1], pos[2]);
    let _ = player.action_bar(host, Text::literal(line));
}

/// A right click on a drawer with the linking tool: the drawer joins the
/// controller the tool remembers (upstream `addConnectedDrawers(ADD, …)`), when
/// it lies within the controller's linking range (its storage upgrades' product).
fn link_drawer(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3], held: &ItemStack) {
    let controller = held
        .get(&LinkingData)
        .and_then(|data| int_array(data.get(&KEY_CONTROLLER.into())))
        .filter(|place| place.len() == 3)
        .map(|place| [place[0], place[1], place[2]]);
    let Some(controller) = controller else {
        let _ = player.action_bar(host, Text::literal("Right-click a controller first"));
        return;
    };
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(block) = level.block(&*host, controller) else {
        return;
    };
    if block.id(&*host) != CONTROLLER_BLOCK {
        let _ = player.action_bar(host, Text::literal("The controller is gone"));
        return;
    }
    let Some(entity) = host.block_entity(level, controller) else {
        return;
    };
    let mut nbt = entity.data(&*host).unwrap_or_default();
    let range = saved_range(&nbt);
    if !crate::runtime::within_range(controller, pos, range) {
        let line = format!("Too far from the controller (range {range})");
        let _ = player.action_bar(host, Text::literal(line));
        return;
    }
    let mut links = read_links(&nbt);
    if !links.contains(&pos) {
        links.push(pos);
        write_links(&mut nbt, &links);
        let _ = entity.replace_data(host, nbt);
    }
    let line = format!("Linked: {} drawers", links.len());
    let _ = player.action_bar(host, Text::literal(line));
}

/// A right click on the controller extension with the linking tool: the
/// extension remembers the controller (upstream `StorageControllerExtensionTile`
/// is a `ControllableDrawerTile` whose `setControllerPos` names its controller),
/// when it lies within that controller's linking range.
fn link_extension(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3], held: &ItemStack) {
    let controller = held
        .get(&LinkingData)
        .and_then(|data| int_array(data.get(&KEY_CONTROLLER.into())))
        .filter(|place| place.len() == 3)
        .map(|place| [place[0], place[1], place[2]]);
    let Some(controller) = controller else {
        let _ = player.action_bar(host, Text::literal("Right-click a controller first"));
        return;
    };
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(block) = level.block(&*host, controller) else {
        return;
    };
    if block.id(&*host) != CONTROLLER_BLOCK {
        let _ = player.action_bar(host, Text::literal("The controller is gone"));
        return;
    }
    let Some(controller_entity) = host.block_entity(level, controller) else {
        let _ = player.action_bar(host, Text::literal("The controller is gone"));
        return;
    };
    let Some(controller_nbt) = controller_entity.data(&*host) else {
        return;
    };
    let range = saved_range(&controller_nbt);
    if !crate::runtime::within_range(controller, pos, range) {
        let line = format!("Too far from the controller (range {range})");
        let _ = player.action_bar(host, Text::literal(line));
        return;
    }
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let mut nbt = entity.data(&*host).unwrap_or_default();
    nbt.insert(KEY_CONTROLLER.into(), Tag::IntArray(controller.to_vec()));
    let _ = entity.replace_data(host, nbt);
    let line = format!(
        "Extension linked to {} {} {}",
        controller[0], controller[1], controller[2]
    );
    let _ = player.action_bar(host, Text::literal(line));
}

/// A held fluid container on the controller: the aggregated tanks move the fluid.
fn controller_fluid_click(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    hand: Hand,
    level: LevelRef,
    pos: [i32; 3],
    side: Option<Direction>,
) -> bool {
    mod_api::fluid_util::interact_with_fluid_handler(host, player, hand, level, pos, side)
}

/// The frequency the linking tool carries, when it carries one (upstream
/// `FSAttachments.ENDER_FREQUENCY`).
fn tool_frequency(held: &ItemStack) -> Option<String> {
    held.get(&LinkingData)
        .and_then(|data| match data.get(&"frequency".into()) {
            Some(Tag::String(frequency)) => Some(frequency.to_string_lossy()),
            _ => None,
        })
}

/// The frequency of the ender drawer at `pos`, writing its position-derived
/// default into the block entity when it has none yet.
fn ender_frequency_at(host: &mut dyn ServerHost, pos: [i32; 3]) -> Option<String> {
    let level = host.level(host.dimension())?;
    let entity = host.block_entity(level, pos)?;
    let nbt = entity.data(&*host)?;
    if let Some(frequency) = frequency_of(&nbt) {
        return Some(frequency);
    }
    let mut nbt = nbt;
    let frequency = ensure_frequency(host, &mut nbt, pos);
    let _ = entity.replace_data(host, nbt);
    Some(frequency)
}

/// A left click with the linking tool on an ender drawer stores its frequency in
/// the tool (upstream `LinkingToolItem`'s left-click handler). True when it did.
fn store_ender_frequency(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3]) -> bool {
    let Some(frequency) = ender_frequency_at(host, pos) else {
        return false;
    };
    let Some(slot) = player.selected_slot(&*host) else {
        return false;
    };
    let Some(held) = player
        .inventory_slots(&*host)
        .and_then(|slots| slots.into_iter().find(|(index, _)| *index as usize == slot))
        .map(|(_, stack)| stack)
    else {
        return false;
    };
    if held.item().id(&*host) != LINKING_TOOL {
        return false;
    }
    let mut stack = held;
    let mut data = stack.get(&LinkingData).unwrap_or_default();
    data.insert("frequency".into(), Tag::String(frequency.as_str().into()));
    if stack.set(&LinkingData, data).is_err() {
        return false;
    }
    let _ = player.set_inventory_slot(host, slot as u32, Some(stack));
    let _ = player.action_bar(host, Text::literal("Stored frequency in the tool"));
    true
}

/// A right click with the linking tool on an ender drawer: the drawer takes the
/// frequency the tool carries (upstream `LinkingToolItem.useOn`), unless it
/// holds items and the player is not sneaking (upstream's safety).
fn apply_ender_frequency(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    pos: [i32; 3],
    frequency: &str,
) {
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let Some(nbt) = entity.data(&*host) else {
        return;
    };
    let (drawer, _) = read_ender(host, &nbt);
    let sneaking = player.is_secondary_use_active(&*host).unwrap_or(false);
    if drawer.amount(0) > 0 && !sneaking {
        let _ = player.action_bar(
            host,
            Text::literal(
                "Cannot change frequency, there are items in the drawer. Sneak + Right Click again to ignore this safety",
            ),
        );
        return;
    }
    let mut nbt = nbt;
    nbt.insert(KEY_FREQUENCY.into(), Tag::String(frequency.into()));
    // The new frequency renders its own view on the next tick, not the old one's.
    nbt.remove(&KEY_LAST_VIEW.into());
    let _ = entity.replace_data(host, nbt);
    host.block_entity_sync(pos);
    let _ = player.action_bar(host, Text::literal("Changed drawer frequency"));
}

/// A right click on the controller with an ordinary stack: insert it into the
/// linked drawers, in link order, as a click on each drawer would.
fn insert_through_controller(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    pos: [i32; 3],
    held: ItemStack,
) {
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let links = entity
        .data(&*host)
        .map(|nbt| read_links(&nbt))
        .unwrap_or_default();
    let key = stack_key(&*host, &held);
    let max_stack = max_stack_of(&*host, &held);
    let mut left = held.count();
    for link in links {
        if left == 0 {
            break;
        }
        let mut inserted = 0;
        let _ = mutate(host, link, |drawer, stacks| {
            for slot in 0..drawer.views() {
                inserted = drawer.insert(slot, &key, left, max_stack);
                if inserted > 0 {
                    return if stacks.get(slot).and_then(Option::as_ref).is_none() {
                        let mut one = held.clone();
                        let _ = one.set_count(1);
                        vec![(slot, one)]
                    } else {
                        Vec::new()
                    };
                }
            }
            Vec::new()
        });
        left -= inserted;
    }
    if left == held.count() {
        let _ = player.action_bar(host, Text::literal("No linked drawer took it"));
        return;
    }
    let hand = remaining(&held, held.count() - left);
    if let Some(slot) = player.selected_slot(&*host) {
        let _ = player.set_inventory_slot(host, slot as u32, hand);
    }
    let line = format!("Stored {}", held.count() - left);
    let _ = player.action_bar(host, Text::literal(line));
}

/// One entry's slot position: eight to a row.
fn entry_slot(index: usize) -> [f32; 2] {
    [
        17.0 + (index % 8) as f32 * 18.0,
        20.0 + (index / 8) as f32 * 18.0,
    ]
}

/// The controller menu: its 16 entries, eight to a row, and four
/// storage-upgrade slots below them.
fn controller_screen() -> Screen {
    let mut slots: Vec<Option<[f32; 2]>> = (0..CONTROLLER_ENTRIES)
        .map(|index| Some(entry_slot(index)))
        .collect();
    for index in 0..CONTROLLER_UPGRADE_SLOTS {
        slots.push(Some([17.0 + index as f32 * 18.0, 56.0]));
    }
    Screen {
        width: 176.0,
        height: 196.0,
        slots,
        inventory_y: 112.0,
        inventory_x: 8.0,
        own_labels: false,
        own_background: false,
        ..Screen::default()
    }
}

/// The extension's menu: the same 16 entries (the controller's aggregation), and
/// no upgrade slots of its own.
fn extension_screen() -> Screen {
    let slots: Vec<Option<[f32; 2]>> = (0..CONTROLLER_ENTRIES)
        .map(|index| Some(entry_slot(index)))
        .collect();
    Screen {
        width: 176.0,
        height: 196.0,
        slots,
        inventory_y: 112.0,
        inventory_x: 8.0,
        own_labels: false,
        own_background: false,
        ..Screen::default()
    }
}

/// Draws the aggregate over the controller's (or its extension's) menu: the data
/// slots are `[total, linked drawers, range, fluid mB, fluid tanks]`.
fn controller_draw(event: &mut ScreenDrawEvent<'_>) {
    let total = event.data.first().copied().unwrap_or(0);
    let linked = event.data.get(1).copied().unwrap_or(0);
    let range = event.data.get(2).copied().unwrap_or(0);
    let fluid = event.data.get(3).copied().unwrap_or(0);
    let tanks = event.data.get(4).copied().unwrap_or(0);
    let [x, y] = event.origin;
    event.draw.text(
        &format!("{total} items"),
        [x + 8.0, y + 74.0],
        0xFF40_4040,
        false,
    );
    event.draw.text(
        &format!("{fluid} mB fluid"),
        [x + 88.0, y + 74.0],
        0xFF40_4040,
        false,
    );
    event.draw.text(
        &format!("{linked} drawers"),
        [x + 8.0, y + 86.0],
        0xFF40_4040,
        false,
    );
    event.draw.text(
        &format!("{tanks} tanks"),
        [x + 88.0, y + 86.0],
        0xFF40_4040,
        false,
    );
    event.draw.text(
        &format!("range {range}"),
        [x + 8.0, y + 98.0],
        0xFF40_4040,
        false,
    );
}

// ---------------------------------------------------------------------------
// Client side: the front item and the screen
// ---------------------------------------------------------------------------

/// Draws the stored item at the drawer's front (`BlockEntityRenderer.submit`).
fn submit(host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
    if matches!(tag(&event.entity.nbt, KEY_COMPACTING), Some(Tag::Byte(1))) {
        submit_compacting(host, event);
        return;
    }
    // Each big slot whose client copy carries an item draws it at the front; a 1x2
    // splits the front in halves (slot 0 left, slot 1 right in the front frame).
    let mut fronts: Vec<(ItemStack, Option<i32>, f32)> = Vec::new();
    for slot in 0..4 {
        let (item_key, amount_key) = slot_keys(slot);
        if !front_draws_item(front_amount_key(&event.entity.nbt, amount_key)) {
            continue;
        }
        if let Some(Tag::Compound(item)) = tag(&event.entity.nbt, item_key)
            && let Some(stack) = ItemStack::from_nbt(host, item)
        {
            fronts.push((stack, front_amount_key(&event.entity.nbt, amount_key), 0.0));
        }
    }
    if fronts.len() > 1 {
        // Spread the fronts across the panel: the proven 1x2 spacing for two,
        // a tighter step for three or four.
        let spacing = if fronts.len() == 2 { 0.44 } else { 0.22 };
        let n = fronts.len() as f32;
        for (index, front) in fronts.iter_mut().enumerate() {
            front.2 = (index as f32 - (n - 1.0) / 2.0) * spacing;
        }
    }
    if fronts.is_empty() {
        return;
    }
    let facing = {
        let states = host.block_states();
        event
            .state
            .property(&states, "facing")
            .ok()
            .flatten()
            .map(str::to_owned)
    };
    let facing = facing.as_deref().unwrap_or("north");
    let yaw = facing_yaw(facing);
    let offset = facing_offset(facing);
    let draw = &mut *event.draw;
    for (stack, amount, lateral) in &fronts {
        draw.push();
        draw.translate([
            0.5 + offset[0] as f32 * 0.47,
            0.5,
            0.5 + offset[2] as f32 * 0.47,
        ]);
        draw.rotate_about([0.0, 1.0, 0.0], yaw, [0.0, 0.0, 0.0]);
        if *lateral != 0.0 {
            draw.translate([*lateral, 0.0, 0.0]);
        }
        let _ = draw.item(stack, ItemDisplayContext::Fixed, Some(yaw), 0);
        draw.pop();
        // The true count above the item, on the front face: white and glowing (full
        // bright, as a glow ink sac's text), because the lit front renders near-black
        // and a lit line would vanish into it. An empty slot draws no line.
        if let Some(label) = front_count_text(*amount) {
            let text = Text::literal(label);
            draw.push();
            // Just outside the front face (the face itself is at 0.5 from centre):
            // a glyph plane inside it is occluded by the block.
            draw.translate([
                0.5 + offset[0] as f32 * 0.58,
                0.95,
                0.5 + offset[2] as f32 * 0.58,
            ]);
            draw.rotate_about([0.0, 1.0, 0.0], front_text_degrees(facing), [0.0, 0.0, 0.0]);
            if *lateral != 0.0 {
                draw.translate([*lateral, 0.0, 0.0]);
            }
            draw.scale([1.0 / 48.0, -1.0 / 48.0, 1.0 / 48.0]);
            let width = draw.text_width(&text).unwrap_or(0.0);
            let _ = draw.text(&text, [-width / 2.0, 0.0], 0xFFFF_FFFF, true, Some(0));
            draw.pop();
        }
    }
}

/// The compacting front: one item window per tier, stacked top to bottom, each
/// with its own count beside it (upstream's three-window compacting renderer).
fn submit_compacting(host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
    let mut fronts: Vec<(ItemStack, Option<i32>)> = Vec::new();
    for slot in 0..compacting_front_views(&event.entity.nbt) {
        let (item_key, amount_key) = slot_keys(slot);
        if !front_draws_item(front_amount_key(&event.entity.nbt, amount_key)) {
            continue;
        }
        if let Some(Tag::Compound(item)) = tag(&event.entity.nbt, item_key)
            && let Some(stack) = ItemStack::from_nbt(host, item)
        {
            fronts.push((stack, front_amount_key(&event.entity.nbt, amount_key)));
        }
    }
    if fronts.is_empty() {
        return;
    }
    let facing = {
        let states = host.block_states();
        event
            .state
            .property(&states, "facing")
            .ok()
            .flatten()
            .map(str::to_owned)
    };
    let facing = facing.as_deref().unwrap_or("north");
    let yaw = facing_yaw(facing);
    let offset = facing_offset(facing);
    let draw = &mut *event.draw;
    let n = fronts.len() as f32;
    for (index, (stack, amount)) in fronts.iter().enumerate() {
        let dy = (index as f32 - (n - 1.0) / 2.0) * 0.26;
        draw.push();
        draw.translate([
            0.5 + offset[0] as f32 * 0.47,
            0.5 + dy,
            0.5 + offset[2] as f32 * 0.47,
        ]);
        draw.rotate_about([0.0, 1.0, 0.0], yaw, [0.0, 0.0, 0.0]);
        let _ = draw.item(stack, ItemDisplayContext::Fixed, Some(yaw), 0);
        draw.pop();
        if let Some(label) = front_count_text(*amount) {
            let text = Text::literal(label);
            draw.push();
            draw.translate([
                0.5 + offset[0] as f32 * 0.58,
                0.5 + dy + 0.13,
                0.5 + offset[2] as f32 * 0.58,
            ]);
            draw.rotate_about([0.0, 1.0, 0.0], front_text_degrees(facing), [0.0, 0.0, 0.0]);
            draw.scale([1.0 / 64.0, -1.0 / 64.0, 1.0 / 64.0]);
            let width = draw.text_width(&text).unwrap_or(0.0);
            let _ = draw.text(&text, [-width / 2.0, 0.0], 0xFFFF_FFFF, true, Some(0));
            draw.pop();
        }
    }
}

/// The drawer's one-slot screen layout.
fn screen_for(block: &str) -> Screen {
    // Slot 0 is the view; the 1x2 adds its second view beside it, upgrades below.
    let slots = if crate::runtime::is_ender(block) {
        // The shared view and upstream's three utility slots.
        vec![
            Some([80.0, 20.0]),
            Some([44.0, 56.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
        ]
    } else if crate::runtime::is_fluid_drawer(block) {
        // No item view: the four upgrade slots alone.
        vec![
            Some([44.0, 56.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
            Some([98.0, 56.0]),
        ]
    } else if is_compacting(block) && crate::runtime::is_simple_compacting(block) {
        vec![
            Some([62.0, 20.0]),
            Some([80.0, 20.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
            Some([98.0, 56.0]),
        ]
    } else if is_compacting(block) {
        vec![
            Some([62.0, 20.0]),
            Some([80.0, 20.0]),
            Some([98.0, 20.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
            Some([98.0, 56.0]),
        ]
    } else if crate::runtime::is_drawer4(block) {
        vec![
            Some([26.0, 20.0]),
            Some([62.0, 20.0]),
            Some([98.0, 20.0]),
            Some([134.0, 20.0]),
            Some([44.0, 56.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
            Some([98.0, 56.0]),
        ]
    } else if is_drawer2(block) {
        vec![
            Some([62.0, 20.0]),
            Some([98.0, 20.0]),
            Some([44.0, 56.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
            Some([98.0, 56.0]),
        ]
    } else {
        vec![
            Some([80.0, 20.0]),
            Some([44.0, 56.0]),
            Some([62.0, 56.0]),
            Some([80.0, 56.0]),
            Some([98.0, 56.0]),
        ]
    };
    Screen {
        width: 176.0,
        height: 166.0,
        slots,
        inventory_y: 84.0,
        inventory_x: 8.0,
        own_labels: false,
        // Horizon draws the plain panel and the slot frames (the drawer has no GUI texture).
        own_background: false,
        ..Screen::default()
    }
}

/// Draws the true count and the lock state over the drawer menu.
fn draw_screen(event: &mut ScreenDrawEvent<'_>) {
    let amount = event.data.first().copied().unwrap_or(0);
    let limit = event.data.get(1).copied().unwrap_or(0);
    let locked = event.data.get(2).copied().unwrap_or(0) != 0;
    let [x, y] = event.origin;
    event.draw.text(
        &format!("{amount} / {limit}"),
        [x + 8.0, y + 40.0],
        0xFF40_4040,
        false,
    );
    if locked {
        event
            .draw
            .text("Locked", [x + 8.0, y + 52.0], 0xFF8B_0000, false);
    }
}

// ---------------------------------------------------------------------------
// Placement geometry
// ---------------------------------------------------------------------------

/// The horizontal `facing` a drawer takes when a placer with `yaw` places it: the direction toward
/// the placer (its front faces the player), as upstream's
/// `getNearestLookingDirection().getOpposite()` does.
pub fn facing_for_yaw(yaw: f32) -> &'static str {
    let quarter = ((f64::from(yaw) / 90.0 + 0.5).floor() as i64 & 3) as u8;
    match quarter {
        0 => "north",
        1 => "east",
        2 => "south",
        _ => "west",
    }
}

/// The placer's yaw at this pin: a player's view yaw, or a directional placer's direction as
/// the yaw that looks along it. The drawers' `facing` is horizontal, so a vertical placer takes
/// the default a yaw of 0 gives.
fn placement_yaw(context: &mod_api::PlacementContext) -> f32 {
    match context.source {
        PlacementSource::Player { yaw, .. } => yaw,
        PlacementSource::Directional { direction } => match direction {
            Direction::South => 0.0,
            Direction::West => 90.0,
            Direction::North => 180.0,
            Direction::East => 270.0,
            Direction::Up | Direction::Down => 0.0,
        },
        _ => 0.0,
    }
}

/// The block face a `facing` property names, as a unit offset.
pub fn facing_offset(facing: &str) -> [i32; 3] {
    match facing {
        "north" => [0, 0, -1],
        "south" => [0, 0, 1],
        "west" => [-1, 0, 0],
        "east" => [1, 0, 0],
        _ => [0, 0, -1],
    }
}

/// The yaw the front model turns through for a `facing` property.
fn facing_yaw(facing: &str) -> f32 {
    match facing {
        "east" => 90.0,
        "south" => 180.0,
        "west" => 270.0,
        _ => 0.0,
    }
}

/// Whether `state` is one of the drawer blocks.
fn is_ours(level: &dyn LevelHost, state: BlockState) -> bool {
    level
        .state_block(state)
        .is_some_and(|block| is_drawer(block) || crate::runtime::is_fluid_drawer(block))
}

// ---------------------------------------------------------------------------
// The armory cabinet
// ---------------------------------------------------------------------------

/// The armory cabinet's block entity type path.
const ARMORY_TYPE: &str = "armory_cabinet";

/// The armory cabinet's container: its 8x4 window of one-item slots, reached
/// from every face (upstream exposes its handler on every side), with its own
/// menu.
fn armory_container() -> ModContainer {
    let window: Vec<usize> = (0..crate::runtime::ARMORY_SLOTS).collect();
    ModContainer {
        slots: crate::runtime::ARMORY_SLOTS,
        faces: std::array::from_fn(|_| window.clone()),
        inputs: window.clone(),
        outputs: window,
        menu: Some(ARMORY_MENU.to_owned()),
    }
}

/// What the game says about `stack` for the armory's filter (upstream
/// `isCertifiedStack`): its stack size, tag membership, and the components
/// that make it gear or a container.
fn armory_facts(host: &dyn Host, stack: &ItemStack) -> crate::runtime::ArmoryFacts {
    let item = stack.item();
    let component = |id: &str| host.item_default_component(item, id);
    // Upstream's `AnimalArmorItem`: the animal armours equip on a body slot
    // (wolf, horse and nautilus armour), not on a player's armour slot.
    let equippable_on_animal = match component("minecraft:equippable") {
        Some(Tag::Compound(map)) => matches!(
            map.get(&"slot".into()),
            Some(Tag::String(slot)) if slot.to_string_lossy() == "body"
        ),
        _ => false,
    };
    crate::runtime::ArmoryFacts {
        max_stack: max_stack_of(host, stack),
        insertable: item_in_tag(host, item, "functionalstorage:armory_cabinet_insertable"),
        damageable: host.max_damage(item).is_some(),
        enchantable: component("minecraft:enchantable").is_some(),
        jukebox: component("minecraft:jukebox_playable").is_some(),
        animal_armor: equippable_on_animal,
        enchanted_book: item.id(host) == "minecraft:enchanted_book",
        // The vanilla nested containers; a modded item's own ITEM_ITEMS
        // handler is not queryable from a stack in this context (recorded gap).
        holds_items: component("minecraft:container").is_some()
            || component("minecraft:bundle_contents").is_some(),
    }
}

/// Whether `item` is in the item tag `tag`, over the merged tags.
fn item_in_tag(host: &dyn Host, item: ItemKey, tag: &str) -> bool {
    let Ok(tag) = Identifier::parse(tag) else {
        return false;
    };
    let tags: &dyn Tags = host.tags();
    tags.key(&tag)
        .and_then(|key| tags.is_in_tag(item, key))
        .unwrap_or(false)
}

/// The armory cabinet's Part: the block moment (it faces its placer) and the
/// block-entity moments (the tick that keeps one certified item per slot, the
/// screen and its draw).
pub struct ArmoryPart;

#[mod_api::horizon_part]
impl BlockPart for ArmoryPart {
    /// The cabinet faces its placer, like the drawers.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let block = level.state_block(event.state)?;
        if block != crate::runtime::ARMORY_BLOCK {
            return None;
        }
        let facing = facing_for_yaw(placement_yaw(event.context));
        Some(Some(
            level.block_state_id(&format!("{block}[facing={facing}]"))?,
        ))
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for ArmoryPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        armory_tick(host, event);
    }

    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        (event.block == crate::runtime::ARMORY_BLOCK).then(armory_screen)
    }

    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block == crate::runtime::ARMORY_BLOCK {
            armory_draw(event);
        }
    }
}

/// The armory cabinet's menu rules: every cabinet slot takes one certified
/// stack, and only into an empty slot (upstream `ArmorySlot.mayPlace` over
/// `isValid`; the pin's menu engine asks a `MenuPart` of the menu type).
pub struct ArmoryMenuPart;

#[mod_api::horizon_part]
impl MenuPart for ArmoryMenuPart {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.menu != ARMORY_MENU
            || event.container != MenuContainer::Main
            || event.slot >= crate::runtime::ARMORY_SLOTS
        {
            return;
        }
        let occupied = event
            .context
            .slot(MenuContainer::Main, event.slot)
            .is_some();
        event.may_place = crate::runtime::armory_accepts(occupied, armory_facts(host, event.stack));
        event.max_stack = 1;
    }
}

/// The armory cabinet's screen: its 8x4 window above the player inventory.
fn armory_screen() -> Screen {
    let slots: Vec<Option<[f32; 2]>> = (0..crate::runtime::ARMORY_SLOTS)
        .map(|index| {
            Some([
                8.0 + (index % 8) as f32 * 18.0,
                20.0 + (index / 8) as f32 * 18.0,
            ])
        })
        .collect();
    Screen {
        width: 176.0,
        height: 174.0,
        slots,
        inventory_y: 92.0,
        inventory_x: 8.0,
        own_labels: false,
        own_background: false,
        ..Screen::default()
    }
}

/// Draws the cabinet's filled count over its menu (data slot 0).
fn armory_draw(event: &mut ScreenDrawEvent<'_>) {
    let filled = event.data.first().copied().unwrap_or(0);
    let [x, y] = event.origin;
    event.draw.text(
        &format!("{filled} / {}", crate::runtime::ARMORY_SLOTS),
        [x + 8.0, y + 6.0],
        0xFF40_4040,
        false,
    );
}

/// One server tick of the armory cabinet: every slot keeps at most one
/// certified item (upstream's handler stores one and returns the rest), the
/// remainder is handed back to the world, and the menu's data slot carries how
/// many slots are filled.
fn armory_tick(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    let Some(level) = level_in_place(&*host) else {
        return;
    };
    let pos = event.pos;
    let ours = level
        .block(&*host, pos)
        .is_some_and(|block| block.id(&*host) == crate::runtime::ARMORY_BLOCK);
    if !ours {
        return;
    }
    if event.entity.items.len() < crate::runtime::ARMORY_SLOTS {
        event
            .entity
            .items
            .resize(crate::runtime::ARMORY_SLOTS, None);
    }
    let before = event.entity.items.clone();
    let mut handed_back: Vec<ItemStack> = Vec::new();
    for slot in 0..crate::runtime::ARMORY_SLOTS {
        let Some(stack) = event.entity.items.get(slot).and_then(Option::clone) else {
            continue;
        };
        let keeps = crate::runtime::certified(armory_facts(&*host, &stack));
        let (keep, rest) = crate::runtime::slot_keep(stack.count(), keeps);
        if keep == 0 {
            event.entity.items[slot] = None;
        } else if keep != stack.count() {
            let mut one = stack.clone();
            let _ = one.set_count(keep);
            event.entity.items[slot] = Some(one);
        }
        if rest > 0 {
            let mut left = stack;
            let _ = left.set_count(rest);
            handed_back.push(left);
        }
    }
    let filled = event.entity.items.iter().flatten().count() as i32;
    let data_changed = event.entity.data.first() != Some(&filled);
    if data_changed {
        event.entity.data = vec![filled];
    }
    for stack in handed_back {
        eject(host, level, pos, stack);
    }
    if event.entity.items == before && !data_changed {
        *event.reply = BlockEntityTickReply::Unchanged;
    }
}

/// The armory cabinet's stash: one item compound per filled slot, keyed by its
/// slot index (upstream saves its handler the same way into the tile).
fn stash_armory(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3]) {
    let Some(level) = host.level(dimension) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let mut data = Compound::new();
    for slot in 0..crate::runtime::ARMORY_SLOTS {
        if let Ok(Some(stack)) = entity.item_slot(&*host, slot as u32)
            && let Some(item_nbt) = stack.to_nbt(&*host)
        {
            data.insert(slot.to_string().as_str().into(), Tag::Compound(item_nbt));
        }
    }
    if data.is_empty() {
        return;
    }
    let dimension = dimension.to_owned();
    let mut guard = core();
    let state = guard.get_or_insert_with(Core::default);
    state
        .stash
        .retain(|entry| !(entry.dimension == dimension && entry.pos == pos));
    state.stash.push(Stash {
        dimension,
        pos,
        data,
        at: Instant::now(),
    });
}

/// A placed armory cabinet: its slots come back from the item's component.
fn armory_placed(host: &mut dyn ServerHost, contents: &Compound, pos: [i32; 3]) {
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    for slot in 0..crate::runtime::ARMORY_SLOTS {
        let key = slot.to_string();
        if let Some(Tag::Compound(item)) = contents.get(&key.as_str().into())
            && let Some(stack) = ItemStack::from_nbt(&*host, item)
        {
            let _ = host
                .transaction(|host, tx| entity.set_item_slot(host, tx, slot as u32, Some(stack)));
        }
    }
    host.block_entity_sync(pos);
}

/// The armory cabinet's readout: its block id, the filled count and each
/// filled slot.
fn armory_readout(host: &dyn ServerHost, pos: [i32; 3]) -> Option<String> {
    let level = host.level(host.dimension())?;
    let block = level.block(host, pos)?;
    let id = block.id(host);
    if id != crate::runtime::ARMORY_BLOCK {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let mut filled: Vec<String> = Vec::new();
    for slot in 0..crate::runtime::ARMORY_SLOTS {
        if let Ok(Some(stack)) = entity.item_slot(host, slot as u32) {
            filled.push(format!("{slot}={}", stack.item().id(host)));
        }
    }
    Some(format!(
        "{}: {}/{} [{}]",
        id,
        filled.len(),
        crate::runtime::ARMORY_SLOTS,
        filled.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ten_carried_blocks_are_declared_by_path() {
        let full: Vec<String> = DRAWER_PATHS
            .iter()
            .map(|path| format!("functionalstorage:{path}"))
            .collect();
        let mut expected: Vec<&str> = crate::runtime::DRAWER_BLOCKS.to_vec();
        expected.extend(crate::runtime::DRAWER2_BLOCKS);
        expected.extend(crate::runtime::DRAWER4_BLOCKS);
        expected.extend(crate::runtime::COMPACTING_BLOCKS);
        expected.extend(crate::runtime::SIMPLE_COMPACTING_BLOCKS);
        expected.extend(crate::runtime::FLUID_BLOCKS);
        expected.extend([crate::runtime::ENDER_BLOCK]);
        expected.extend(crate::runtime::FRAMED_BLOCKS);
        assert_eq!(full, expected);
    }

    #[test]
    fn the_compacting_container_is_three_views_and_three_upgrades() {
        let container = container_for("functionalstorage:compacting_drawer");
        assert_eq!(container.slots, 3 + 3, "upstream's three upgrade slots");
        assert_eq!(container.menu.as_deref(), Some(COMPACTING_MENU));
        assert_eq!(container.inputs, vec![0, 1, 2]);
        for face in container.faces {
            assert_eq!(face, vec![0, 1, 2], "every face reaches only the views");
        }
    }

    #[test]
    fn the_compacting_client_tag_carries_each_tier_and_its_count() {
        // 81 lowest units: 81 nuggets, 9 ingots, 1 block.
        let mut nbt = Compound::new();
        nbt.insert(KEY_AMOUNT.into(), Tag::Long(81));
        for (slot, (id, needed)) in [
            ("minecraft:iron_nugget", 1),
            ("minecraft:iron_ingot", 9),
            ("minecraft:iron_block", 81),
        ]
        .into_iter()
        .enumerate()
        {
            let mut item = Compound::new();
            item.insert("id".into(), Tag::String(id.into()));
            item.insert("count".into(), Tag::Int(1));
            let (item_key, _) = slot_keys(slot);
            nbt.insert(item_key.into(), Tag::Compound(item));
            nbt.insert(KEY_NEED[slot].into(), Tag::Int(needed));
        }
        let sent = client_tag(&nbt);
        assert_eq!(sent.get(&KEY_COMPACTING.into()), Some(&Tag::Byte(1)));
        for (slot, count) in [(0, 81), (1, 9), (2, 1)] {
            let (_, amount_key) = slot_keys(slot);
            assert_eq!(sent.get(&amount_key.into()), Some(&Tag::Int(count)));
        }
        // No disclosure: each tier item is only `id` + `count`.
        let Some(Tag::Compound(item)) = sent.get(&KEY_ITEM1.into()) else {
            panic!("the ingot tier rides: {sent:?}");
        };
        assert_eq!(item.len(), 2);
    }

    #[test]
    fn the_facing_of_a_drawer_turns_with_the_placer() {
        assert_eq!(facing_for_yaw(0.0), "north");
        assert_eq!(facing_for_yaw(90.0), "east");
        assert_eq!(facing_for_yaw(180.0), "south");
        assert_eq!(facing_for_yaw(-90.0), "west");
    }

    #[test]
    fn the_front_face_is_the_facing_direction() {
        assert_eq!(facing_offset("north"), [0, 0, -1]);
        assert_eq!(facing_offset("east"), [1, 0, 0]);
        assert_eq!(facing_yaw("south"), 180.0);
    }

    #[test]
    fn the_front_count_is_the_true_amount_when_the_drawer_holds_something() {
        // The front line is the drawer's true amount (not the 1..=64 view count):
        // 68 stone reads "68", matching the `/functionalstorage info` readout.
        assert_eq!(front_count_text(Some(68)).as_deref(), Some("68"));
        assert_eq!(front_count_text(Some(1)).as_deref(), Some("1"));
        assert_eq!(front_count_text(Some(2048)).as_deref(), Some("2048"));
    }

    #[test]
    fn an_emptied_drawer_sends_a_tombstone_the_client_merges_over_the_old_item() {
        // A client merges the update tag into its copy: absent keys keep the
        // old item drawn, present-but-empty keys overwrite it with nothing.
        let mut item = Compound::new();
        item.insert("id".into(), Tag::String("minecraft:stone".into()));
        item.insert("count".into(), Tag::Int(1));
        for amount in [0, -1] {
            let mut nbt = Compound::new();
            nbt.insert(KEY_ITEM.into(), Tag::Compound(item.clone()));
            nbt.insert(KEY_AMOUNT.into(), Tag::Int(amount));
            let sent = client_tag(&nbt);
            assert_eq!(
                sent.get(&KEY_ITEM.into()),
                Some(&Tag::Compound(Compound::new())),
                "amount {amount}: the item key must ride as an empty compound"
            );
            assert_eq!(
                sent.get(&KEY_AMOUNT.into()),
                Some(&Tag::Int(0)),
                "amount {amount}: the amount key must ride as 0"
            );
        }
        // No item at all, and an item with no amount key, are empty too.
        for nbt in [
            Compound::new(),
            Compound::from([(KEY_ITEM.into(), Tag::Compound(item))]),
        ] {
            let sent = client_tag(&nbt);
            assert_eq!(
                sent.get(&KEY_ITEM.into()),
                Some(&Tag::Compound(Compound::new()))
            );
            assert_eq!(sent.get(&KEY_AMOUNT.into()), Some(&Tag::Int(0)));
        }
    }

    #[test]
    fn a_filled_drawer_sends_its_item_and_true_amount() {
        let mut item = Compound::new();
        item.insert("id".into(), Tag::String("minecraft:stone".into()));
        item.insert("count".into(), Tag::Int(64));
        let mut nbt = Compound::new();
        nbt.insert(KEY_ITEM.into(), Tag::Compound(item));
        nbt.insert(KEY_AMOUNT.into(), Tag::Int(68));
        let sent = client_tag(&nbt);
        let Some(Tag::Compound(sent_item)) = sent.get(&KEY_ITEM.into()) else {
            panic!("a filled drawer sends its item: {sent:?}");
        };
        assert_eq!(
            sent_item.len(),
            2,
            "only `id` and `count` ride: {sent_item:?}"
        );
        assert_eq!(sent.get(&KEY_AMOUNT.into()), Some(&Tag::Int(68)));
    }

    #[test]
    fn the_front_draws_no_item_when_the_amount_is_zero() {
        assert!(
            !front_draws_item(Some(0)),
            "a kind standing at zero draws no item"
        );
        assert!(!front_draws_item(Some(-3)));
        assert!(front_draws_item(Some(1)));
        assert!(front_draws_item(Some(2048)));
        // A legacy copy with no amount key still draws its item.
        assert!(front_draws_item(None));
    }

    #[test]
    fn only_a_take_that_empties_the_drawer_syncs_the_front() {
        assert!(
            take_emptied(10, 10),
            "a sneaking take of the whole stack empties it"
        );
        assert!(take_emptied(1, 1));
        assert!(
            !take_emptied(68, 1),
            "an ordinary take leaves the drawer filled"
        );
        assert!(!take_emptied(10, 0), "a refused take empties nothing");
        assert!(!take_emptied(0, 0));
    }

    #[test]
    fn an_empty_drawer_draws_no_front_count() {
        // No item, or a kind standing at zero (a locked drawer emptied by a take):
        // the front shows no count line at all.
        assert_eq!(front_count_text(Some(0)), None);
        assert_eq!(front_count_text(None), None);
        assert_eq!(front_count_text(Some(-3)), None);
    }

    #[test]
    fn the_count_text_turns_to_face_out_of_each_front() {
        // Glyphs face their local +z; each front turns them outwards (the
        // computercraft monitor's proven table): south needs no turn.
        assert_eq!(front_text_degrees("south"), 0.0);
        assert_eq!(front_text_degrees("east"), 90.0);
        assert_eq!(front_text_degrees("west"), 270.0);
        assert_eq!(front_text_degrees("north"), 180.0);
        assert_eq!(front_text_degrees("up"), 180.0);
    }

    #[test]
    fn the_front_amount_reads_only_the_amount_key() {
        // The client copy of the block entity carries the item (for the model)
        // and the amount (for the count); nothing else is read for the front.
        let mut nbt = Compound::new();
        assert_eq!(front_amount(&nbt), None);
        nbt.insert(KEY_AMOUNT.into(), Tag::Int(68));
        assert_eq!(front_amount(&nbt), Some(68));
    }

    #[test]
    fn the_container_is_the_view_plus_four_menu_only_upgrade_slots() {
        let container = container();
        assert_eq!(container.slots, 1 + UPGRADE_SLOTS);
        assert_eq!(container.inputs, vec![0]);
        assert_eq!(container.outputs, vec![0]);
        assert_eq!(container.menu.as_deref(), Some(DRAWER_MENU));
        for face in container.faces {
            assert_eq!(face, vec![0], "every face reaches only the view slot");
        }
    }

    #[test]
    fn the_menu_data_slots_are_the_amount_limit_and_lock() {
        let mut drawer = Drawer::new(1);
        assert_eq!(menu_data(&drawer, 64), vec![0, 2048, 0]);
        drawer.insert(0, "minecraft:stone", 100, 64);
        drawer.toggle_locked();
        assert_eq!(menu_data(&drawer, 64), vec![100, 2048, 1]);
    }

    #[test]
    fn a_saved_compound_reads_back_the_amount_the_lock_and_the_view() {
        // The pure half of the codec: the keys a saved drawer carries, without a host.
        let mut nbt = Compound::new();
        nbt.insert(KEY_AMOUNT.into(), Tag::Int(100));
        nbt.insert(KEY_LOCKED.into(), Tag::Byte(1));
        nbt.insert(KEY_LIMIT.into(), Tag::Int(2048));
        assert_eq!(
            match tag(&nbt, KEY_AMOUNT) {
                Some(Tag::Int(n)) => *n,
                _ => 0,
            },
            100
        );
        assert!(matches!(tag(&nbt, KEY_LOCKED), Some(Tag::Byte(1))));
        assert_eq!(
            drawer_data(&nbt).len(),
            3,
            "only the drawer's own keys ride"
        );
        let mut drawer = Drawer::new(1);
        drawer.insert(0, "minecraft:stone", 1024, 64);
        assert_eq!(view_stack(&drawer, 0, None, 64), None);
    }

    #[test]
    fn the_left_click_takes_one_or_a_whole_stack_while_sneaking() {
        // `ItemControllableDrawerTile.onClicked`: 1, or the stored item's stack size while sneaking.
        assert_eq!(take_count(false, 64), 1);
        assert_eq!(take_count(true, 64), 64);
        assert_eq!(take_count(true, 16), 16);
        assert_eq!(take_count(true, 1), 1);
    }

    #[test]
    fn the_left_click_window_is_three_ticks() {
        assert!(take_ready(None, 100), "a drawer never clicked takes");
        assert!(!take_ready(Some(100), 100));
        assert!(!take_ready(Some(100), 102));
        assert!(take_ready(Some(100), 103), "three ticks after the click");
        assert!(take_ready(Some(100), 200));
        assert!(
            take_ready(Some(u64::MAX - 1), 1),
            "a wrapped tick counter must not lock a drawer out"
        );
    }

    #[test]
    fn the_info_command_needs_an_operator() {
        // The readout names a drawer's stored item and amount at any position the server has
        // loaded, so it is an operator's command (the source review's `support.rs:1006` item).
        let mut commands = Vec::new();
        declare_commands(&mut commands);
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].usage, "functionalstorage info <pos:block_pos>");
        assert_eq!(
            commands[0].level, 2,
            "a machine's contents are a game master's readout, not every player's"
        );
    }

    #[test]
    fn a_writeback_after_a_withdraw_does_not_restore_the_withdrawn_count() {
        // The source review's scenario: 1024 stone is a view of 32 in the slot. A menu takes the whole
        // view, and the block-entity tick has not run yet, so the saved amount still says 1024.
        let mut drawer = Drawer::new(1);
        drawer.insert(0, "minecraft:stone", 1024, 64);
        assert_eq!(drawer.view_count(0, 64), 32);
        // A click's write-back goes through `reconcile` first (the fix); without it the amount below
        // is still 1024 and the withdrawal is handed back.
        let sync = drawer.sync_view(0, None, 64);
        assert!(sync.changed, "the take is accounted for");
        assert_eq!(drawer.amount(0), 992, "1024 - the 32 that left the slot");
        // The click's own stack (64) is what the drawer then stores.
        assert_eq!(drawer.insert(0, "minecraft:stone", 64, 64), 64);
        assert_eq!(drawer.amount(0), 1056, "992 + the 64 the player stored");
    }

    #[test]
    fn a_matching_hopper_insert_is_accounted_for_before_the_writeback() {
        // The other direction: a hopper put one into the view (31 -> 32) before the tick saw it.
        let mut drawer = Drawer::new(1);
        drawer.insert(0, "minecraft:stone", 1000, 64); // view = ceil(1000*64/2048) = 32
        assert_eq!(drawer.view_count(0, 64), 32);
        let _ = drawer.sync_view(0, Some(("minecraft:stone", 33)), 64);
        assert_eq!(drawer.amount(0), 1001);
    }

    #[test]
    fn a_break_packs_the_whole_reconciled_amount() {
        // The break reconciles the drawer with its view slot first (a take the tick has not seen
        // yet already left it), then packs the whole amount: the container is kept, so no view
        // scatters beside the drop and nothing may be subtracted from it.
        let mut drawer = Drawer::new(1);
        drawer.insert(0, "minecraft:stone", 1024, 64);
        assert_eq!(drawer.view_count(0, 64), 32, "the slot shows 32 of 1024");
        let _ = drawer.sync_view(0, None, 64);
        assert_eq!(
            drawer.amount(0),
            992,
            "the withdrawn 32 is not packed into the drop a second time"
        );
        // And the view the drawer would render is not subtracted again: 992 rides the item, not
        // 992 - 31 with a loose 31 (the pre-kept accounting).
        assert_eq!(drawer.amount(0), 992, "the drop carries all 992");
    }

    #[test]
    fn a_re_placed_drawer_renders_views_its_first_tick_does_not_read_as_takes() {
        // The 2x2 item a break leaves carries each slot's bulk (`amount - view`), and the
        // fresh container is empty: without the matching views the first tick reads that
        // emptiness as a take of the rendered view, and a slot whose bulk equals its
        // view loses its kind.
        let mut drawer = Drawer::sized(4, 8);
        for (slot, key, amount) in [
            (0, "minecraft:stone", 8),
            (1, "minecraft:dirt", 4),
            (2, "minecraft:cobblestone", 1),
            (3, "minecraft:oak_planks", 6),
        ] {
            assert_eq!(drawer.insert(slot, key, amount, 64), amount);
        }
        let counts = restored_view_counts(&drawer, &[64; 4]);
        assert_eq!(
            counts,
            vec![1, 1, 1, 1],
            "each restored slot renders its proportional view"
        );
        for (slot, count) in counts.iter().enumerate() {
            let key = drawer.item(slot).map(str::to_owned);
            let observed = (*count > 0).then(|| (key.as_deref().unwrap_or_default(), *count));
            let sync = drawer.sync_view(slot, observed, 64);
            assert!(
                !sync.changed,
                "slot {slot}: the first tick read the rendered view as a take"
            );
        }
    }

    #[test]
    fn an_emptied_hand_is_none_not_a_zero_count_copy() {
        // `set_count(0)` is refused at this pin, so `held.set_count(held.count() - inserted)` left an
        // emptied hand holding the whole stack while the drawer had it: the source review's write-back
        // item, caught by the in-game leg as an item duplication (64 stored, 64 still in the hand).
        assert_eq!(kept_count(64, 64), None, "the emptied hand is empty");
        assert_eq!(kept_count(64, 10), Some(54));
        assert_eq!(
            kept_count(64, 0),
            Some(64),
            "a click that stored nothing leaves the stack alone"
        );
        assert_eq!(
            kept_count(64, 100),
            None,
            "more taken than there was leaves nothing, never a negative count"
        );
    }

    #[test]
    fn the_client_update_carries_only_what_the_front_draws() {
        // A written book in a drawer: its pages are components of the saved stack, and the
        // chunk-update tag reaches every viewer of the chunk.
        let mut book = Compound::new();
        book.insert("id".into(), Tag::String("minecraft:written_book".into()));
        book.insert("count".into(), Tag::Int(1));
        let mut components = Compound::new();
        components.insert(
            "minecraft:written_book_content".into(),
            Tag::String("the pages".into()),
        );
        book.insert("components".into(), Tag::Compound(components));
        let mut nbt = Compound::new();
        nbt.insert(KEY_ITEM.into(), Tag::Compound(book));
        nbt.insert(KEY_AMOUNT.into(), Tag::Int(16));

        let sent = render_item(&nbt).expect("the front still gets an item");
        assert_eq!(sent.len(), 2, "exactly `id` and `count` ride: {sent:?}");
        assert_eq!(
            sent.get(&"id".into()),
            Some(&Tag::String("minecraft:written_book".into())),
            "the model needs the item id"
        );
        assert_eq!(sent.get(&"count".into()), Some(&Tag::Int(1)));
        assert!(
            !sent.contains_key(&"components".into()),
            "book pages (and any nested container) stay on the server"
        );
        // An empty drawer sends no item at all.
        assert_eq!(render_item(&Compound::new()), None);
    }

    #[test]
    fn the_simple_compacting_container_is_two_views_and_three_upgrades() {
        // Upstream `SimpleCompactingDrawerTile`: `CompactingInventoryHandler(2)` and
        // `getStorageSlotAmount()` 3.
        let container = container_for("functionalstorage:simple_compacting_drawer");
        assert_eq!(container.inputs, vec![0, 1], "two tier views");
        assert_eq!(container.outputs, vec![0, 1]);
        assert_eq!(
            container.menu.as_deref(),
            Some(SIMPLE_COMPACTING_MENU),
            "its own menu, not the three-view one"
        );
        assert_eq!(container.slots, 2 + 3, "two views and three upgrade slots");
        for face in container.faces {
            assert_eq!(face, vec![0, 1], "every face reaches only the views");
        }
        // The 0.2.10 compacting drawer keeps its three views and its menu.
        let full = container_for("functionalstorage:compacting_drawer");
        assert_eq!(full.inputs, vec![0, 1, 2]);
        assert_eq!(full.menu.as_deref(), Some(COMPACTING_MENU));
    }

    #[test]
    fn the_simple_compacting_client_tag_carries_two_tiers() {
        // 9 packed ice: the lower view holds 9, the upper one blue ice.
        let mut nbt = Compound::new();
        nbt.insert(KEY_AMOUNT.into(), Tag::Long(9));
        for (slot, (id, needed)) in [("minecraft:packed_ice", 1), ("minecraft:blue_ice", 9)]
            .into_iter()
            .enumerate()
        {
            let mut item = Compound::new();
            item.insert("id".into(), Tag::String(id.into()));
            item.insert("count".into(), Tag::Int(1));
            let (item_key, _) = slot_keys(slot);
            nbt.insert(item_key.into(), Tag::Compound(item));
            nbt.insert(KEY_NEED[slot].into(), Tag::Int(needed));
        }
        let sent = client_tag(&nbt);
        assert_eq!(sent.get(&KEY_COMPACTING.into()), Some(&Tag::Byte(1)));
        let (_, amount0) = slot_keys(0);
        let (_, amount1) = slot_keys(1);
        let (_, amount2) = slot_keys(2);
        assert_eq!(sent.get(&amount0.into()), Some(&Tag::Int(9)));
        assert_eq!(sent.get(&amount1.into()), Some(&Tag::Int(1)));
        assert_eq!(
            sent.get(&amount2.into()),
            None,
            "the simple drawer has two views, so no third key rides"
        );
    }

    #[test]
    fn the_simple_compacting_front_reads_two_views() {
        let mut nbt = Compound::new();
        nbt.insert(KEY_COMPACTING.into(), Tag::Byte(1));
        let (_, amount0) = slot_keys(0);
        let (_, amount1) = slot_keys(1);
        let (_, amount2) = slot_keys(2);
        nbt.insert(amount0.into(), Tag::Int(9));
        nbt.insert(amount1.into(), Tag::Int(1));
        assert_eq!(compacting_front_views(&nbt), 2, "two views, not three");
        nbt.insert(amount2.into(), Tag::Int(0));
        assert_eq!(
            compacting_front_views(&nbt),
            3,
            "the compacting drawer has three"
        );
        assert_eq!(
            compacting_front_views(&Compound::new()),
            3,
            "a legacy copy with no amount keys keeps drawing all three"
        );
    }

    #[test]
    fn the_simple_compacting_screen_is_five_slots() {
        let screen = screen_for("functionalstorage:simple_compacting_drawer");
        assert_eq!(screen.slots.len(), 5, "two views and three upgrades");
        assert_eq!(screen.slots[0], Some([62.0, 20.0]), "first view");
        assert_eq!(screen.slots[1], Some([80.0, 20.0]), "second view beside it");
        assert_eq!(screen.slots[2], Some([62.0, 56.0]), "upgrades below");
    }

    #[test]
    fn the_redstone_and_void_upgrades_are_read_from_the_menu_slots() {
        // Upstream keeps storage upgrades and utility upgrades in separate
        // handlers; this port re-reads every upgrade slot and classifies it.
        let installed = installed_upgrades(
            [
                "functionalstorage:copper_upgrade",
                "functionalstorage:void_upgrade",
                "functionalstorage:redstone_upgrade",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        assert_eq!(
            installed.mults,
            vec![8],
            "the storage tier still multiplies"
        );
        assert!(installed.void, "the void upgrade is recognised");
        assert!(installed.redstone, "the redstone upgrade is recognised");
        assert_eq!(
            installed_upgrades(std::iter::empty()),
            Installed::default(),
            "no upgrades reads as none"
        );
    }

    #[test]
    fn the_creative_and_max_storage_upgrades_are_read_from_the_menu_slots() {
        // The creative upgrade is a STORAGE-type upgrade upstream: it sets
        // `isCreative`; the max-storage tier is the int-cap factor.
        let installed = installed_upgrades(
            [
                "functionalstorage:creative_vending_upgrade",
                "functionalstorage:max_storage_upgrade",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        assert!(installed.creative, "the creative upgrade is recognised");
        assert_eq!(
            installed.mults,
            vec![crate::runtime::MAX_LIMIT],
            "the max-storage tier is the int-cap factor"
        );
    }

    #[test]
    fn the_move_upgrades_are_read_from_the_menu_slots() {
        // Upstream's utility handler holds the behaviour upgrades beside the
        // storage ones; the port re-reads every upgrade slot and classifies it.
        let installed = installed_upgrades(
            [
                "functionalstorage:puller_upgrade",
                "functionalstorage:pusher_upgrade",
                "functionalstorage:collector_upgrade",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        assert!(installed.puller, "the puller upgrade is recognised");
        assert!(installed.pusher, "the pusher upgrade is recognised");
        assert!(installed.collector, "the collector upgrade is recognised");
    }

    #[test]
    fn a_fluid_drawer_container_is_upgrade_slots_without_item_views() {
        // Upstream's FluidDrawerTile answers a null IItemHandler: the menu is
        // the four upgrade slots, and no face reaches an item view.
        let container = container_for("functionalstorage:fluid_1");
        assert_eq!(container.slots, UPGRADE_SLOTS);
        assert_eq!(container.menu.as_deref(), Some(FLUID_MENU));
        assert!(container.inputs.is_empty());
        assert!(container.outputs.is_empty());
        for face in container.faces {
            assert!(face.is_empty(), "no item view is reached by a face");
        }
    }

    #[test]
    fn every_drawers_container_keeps_its_contents() {
        // Every drawer's container slots - the big views and the menu-only
        // upgrade slots - are carried in the mod's own drop (the break stash):
        // the engine scatters a declared container's slots on removal unless
        // the block is kept, and then one installed upgrade comes back as a
        // loose item AND stays installed in the drawer item (measured on run
        // 50418489029 for the fluid drawer before it was declared kept).
        for block in [
            "functionalstorage:oak_1",
            "functionalstorage:oak_2",
            "functionalstorage:oak_4",
            "functionalstorage:compacting_drawer",
            "functionalstorage:simple_compacting_drawer",
        ]
        .into_iter()
        .chain(crate::runtime::FLUID_BLOCKS.iter().copied())
        {
            assert!(keeps_contents(block), "{block} keeps its contents");
        }
        // The upgrade slots are inside the container that is kept, so the
        // declaration covers them (a kept block with upgrade slots outside
        // its container would still scatter them).
        let container = container_for("functionalstorage:oak_1");
        assert_eq!(
            container.slots,
            1 + UPGRADE_SLOTS,
            "the 1x1 container is its view plus the four upgrade slots"
        );
    }

    #[test]
    fn the_fluid_menu_data_names_the_whole_blocks_capacity() {
        let mut drawer = FluidDrawer::new(2, 16_000);
        drawer.tanks[0] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 16_000,
        };
        drawer.tanks[1] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 1_000,
        };
        assert_eq!(
            fluid_menu_data(&drawer, true),
            vec![17_000, 32_000, 1],
            "the menu shows the total against every tank's capacity"
        );
    }

    #[test]
    fn the_fluid_readout_names_each_tank() {
        let mut tank = Compound::new();
        tank.insert(KEY_FLUID.into(), Tag::String("minecraft:water".into()));
        tank.insert(KEY_FLUID_AMOUNT.into(), Tag::Int(1_000));
        let nbt = Compound::from([(KEY_FLUIDS.into(), Tag::List(vec![Tag::Compound(tank)]))]);
        let drawer = read_fluids(&nbt, 1, 32_000);
        assert_eq!(drawer.total(), 1_000);
        assert_eq!(
            fluid_chunks(&drawer),
            vec!["1000/32000 minecraft:water".to_owned()]
        );
        // An empty tank reads as empty, never as a zeroed fluid id.
        let empty = read_fluids(&Compound::new(), 1, 32_000);
        assert_eq!(fluid_chunks(&empty), vec!["0/32000 empty".to_owned()]);
    }

    #[test]
    fn the_lock_filters_read_back_and_fill_from_a_new_tank_fluid() {
        // The lock saves one filter per tank (upstream `filterStack`), and a
        // tank that took fluid while locked and unfiltered becomes filtered.
        let nbt = Compound::from([(
            KEY_LOCKED_FLUIDS.into(),
            Tag::List(vec![
                Tag::String("minecraft:water".into()),
                Tag::String("minecraft:empty".into()),
            ]),
        )]);
        assert_eq!(
            locked_filters(&nbt, 2),
            vec![Some("minecraft:water".to_owned()), None]
        );
        assert_eq!(locked_filters(&Compound::new(), 1), vec![None]);
        let mut drawer = FluidDrawer::new(2, 32_000);
        drawer.tanks[0].fluid = Some("minecraft:lava".to_owned());
        assert_eq!(
            filled_filters(&Compound::new(), &drawer, 2),
            Some(vec![Some("minecraft:lava".to_owned()), None])
        );
        assert_eq!(
            filled_filters(&nbt, &drawer, 2),
            None,
            "a filtered tank keeps its filter"
        );
    }

    #[test]
    fn a_linked_fluid_drawers_tanks_read_from_its_saved_compound() {
        // The controller's fluid side reads a linked drawer the same way the
        // drawer's own readout does: its shape's tank count and capacity, and
        // the game's `fluids` list.
        let mut tank = Compound::new();
        tank.insert(KEY_FLUID.into(), Tag::String("minecraft:water".into()));
        tank.insert(KEY_FLUID_AMOUNT.into(), Tag::Int(1000));
        let mut nbt = Compound::new();
        nbt.insert(KEY_FLUIDS.into(), Tag::List(vec![Tag::Compound(tank)]));
        let drawer = drawer_fluids(&nbt, "functionalstorage:fluid_1");
        let drawer = drawer.expect("a carried fluid drawer has tanks");
        assert_eq!(drawer.capacity, 32_000);
        assert_eq!(drawer.tanks.len(), 1);
        assert_eq!(drawer.tanks[0].amount, 1000);
        assert_eq!(drawer.tanks[0].fluid.as_deref(), Some("minecraft:water"));
        assert_eq!(drawer_fluids(&nbt, "functionalstorage:oak_1"), None);
    }

    #[test]
    fn the_controller_container_is_menu_only() {
        let container = controller_container();
        assert_eq!(
            container.slots,
            CONTROLLER_ENTRIES + CONTROLLER_UPGRADE_SLOTS
        );
        assert_eq!(container.menu.as_deref(), Some(CONTROLLER_MENU));
        for face in container.faces {
            assert!(face.is_empty(), "no face reaches the controller's slots");
        }
        assert!(container.inputs.is_empty() && container.outputs.is_empty());
    }

    #[test]
    fn the_extension_container_is_menu_only() {
        let container = extension_container();
        assert_eq!(container.slots, CONTROLLER_ENTRIES);
        assert_eq!(container.menu.as_deref(), Some(CONTROLLER_EXTENSION_MENU));
        for face in container.faces {
            assert!(face.is_empty(), "no face reaches the extension's entries");
        }
        assert!(container.inputs.is_empty() && container.outputs.is_empty());
    }

    #[test]
    fn the_linked_positions_round_trip() {
        let mut nbt = Compound::new();
        write_links(&mut nbt, &[[1, 2, 3], [-4, 5, -6]]);
        assert_eq!(read_links(&nbt), vec![[1, 2, 3], [-4, 5, -6]]);
        // A malformed entry is skipped, never read as a position.
        nbt.insert(
            KEY_LINKS.into(),
            Tag::List(vec![
                Tag::IntArray(vec![1, 2]),
                Tag::Int(7),
                Tag::IntArray(vec![7, 8, 9]),
            ]),
        );
        assert_eq!(read_links(&nbt), vec![[7, 8, 9]]);
        assert!(read_links(&Compound::new()).is_empty());
    }

    #[test]
    fn the_entry_map_round_trips() {
        let mut nbt = Compound::new();
        nbt.insert("e0".into(), Tag::IntArray(vec![10, 64, -3, 2]));
        assert_eq!(int_array(tag(&nbt, "e0")), Some(vec![10, 64, -3, 2]));
        assert_eq!(int_array(tag(&nbt, "e1")), None);
    }

    #[test]
    fn the_linking_component_carries_a_controller_position() {
        let mut data = Compound::new();
        data.insert(KEY_CONTROLLER.into(), Tag::IntArray(vec![4, 5, 6]));
        let encoded = LinkingData.encode(data.clone());
        assert_eq!(LinkingData.id(), LINKING_COMPONENT);
        assert_eq!(LinkingData.decode(&encoded), Some(data));
        assert_eq!(LinkingData.decode(&Tag::Int(1)), None);
    }

    #[test]
    fn the_controller_screen_has_one_slot_per_entry() {
        let screen = controller_screen();
        assert_eq!(
            screen.slots.len(),
            CONTROLLER_ENTRIES + CONTROLLER_UPGRADE_SLOTS
        );
        assert!(screen.slots.iter().all(Option::is_some));
    }

    #[test]
    fn the_extension_screen_has_one_slot_per_entry() {
        let screen = extension_screen();
        assert_eq!(screen.slots.len(), CONTROLLER_ENTRIES);
        assert!(screen.slots.iter().all(Option::is_some));
    }

    #[test]
    fn the_extension_saves_the_controller_it_delegates_to() {
        let mut nbt = Compound::new();
        assert_eq!(controller_of(&nbt), None);
        nbt.insert(KEY_CONTROLLER.into(), Tag::IntArray(vec![4, 5, 6]));
        assert_eq!(controller_of(&nbt), Some([4, 5, 6]));
        // A malformed entry is no controller, never a misread position.
        nbt.insert(KEY_CONTROLLER.into(), Tag::IntArray(vec![4, 5]));
        assert_eq!(controller_of(&nbt), None);
        nbt.insert(KEY_CONTROLLER.into(), Tag::Int(4));
        assert_eq!(controller_of(&nbt), None);
    }

    #[test]
    fn the_controller_range_reads_its_saved_key() {
        let mut nbt = Compound::new();
        assert_eq!(saved_range(&nbt), crate::runtime::CONTROLLER_BASE_RANGE);
        nbt.insert(KEY_RANGE.into(), Tag::Int(16));
        assert_eq!(saved_range(&nbt), 16);
        nbt.insert(KEY_RANGE.into(), Tag::Long(16));
        assert_eq!(
            saved_range(&nbt),
            crate::runtime::CONTROLLER_BASE_RANGE,
            "a wrongly typed key is the base range, never a guess"
        );
    }

    #[test]
    fn the_armory_container_is_its_window_with_its_menu() {
        // Upstream exposes the armory handler on every side; the pin's menu
        // shows every container slot, so the container is the visible window.
        let container = armory_container();
        let window: Vec<usize> = (0..crate::runtime::ARMORY_SLOTS).collect();
        assert_eq!(container.slots, crate::runtime::ARMORY_SLOTS);
        assert_eq!(container.menu.as_deref(), Some(ARMORY_MENU));
        assert_eq!(container.inputs, window.clone());
        assert_eq!(container.outputs, window);
        for face in container.faces {
            assert_eq!(
                face,
                (0..crate::runtime::ARMORY_SLOTS).collect::<Vec<_>>(),
                "every face reaches the whole window"
            );
        }
    }

    #[test]
    fn the_ender_container_is_one_view_with_three_utility_slots() {
        // Upstream `EnderDrawerTile`: `getStorageSlotAmount()` is 0, but the
        // inherited `getUtilitySlotAmount()` is 3 - the shared view plus three
        // utility slots, all menu-only (hoppers reach the view).
        let container = container_for(crate::runtime::ENDER_BLOCK);
        assert_eq!(
            container.slots,
            1 + crate::runtime::ENDER_UTILITY_SLOTS,
            "one shared view and three utility slots"
        );
        assert_eq!(container.menu.as_deref(), Some(ENDER_MENU));
        assert_eq!(container.inputs, vec![0]);
        assert_eq!(container.outputs, vec![0]);
        for face in container.faces {
            assert_eq!(face, vec![0]);
        }
        assert_eq!(
            upgrade_slots(crate::runtime::ENDER_BLOCK),
            crate::runtime::ENDER_UTILITY_SLOTS
        );
        assert_eq!(view_count(crate::runtime::ENDER_BLOCK), 1);
        assert!(keeps_contents(crate::runtime::ENDER_BLOCK));
    }

    #[test]
    fn the_ender_screen_is_its_view_and_three_utility_slots() {
        let screen = screen_for(crate::runtime::ENDER_BLOCK);
        assert_eq!(screen.slots.len(), 1 + crate::runtime::ENDER_UTILITY_SLOTS);
        assert!(screen.slots.iter().all(Option::is_some));
    }

    #[test]
    fn the_ender_store_round_trips_through_its_codec() {
        // Two frequencies, each a saved drawer compound; the codec is the
        // level attachment's on-disk form.
        let mut first = Compound::new();
        first.insert(KEY_AMOUNT.into(), Tag::Int(64));
        let mut second = Compound::new();
        second.insert(KEY_LOCKED.into(), Tag::Byte(1));
        let mut store = EnderStore::new();
        store.insert("alpha".to_owned(), first.clone());
        store.insert("beta".to_owned(), second.clone());
        let saved = encode_ender_store(&store).expect("the store encodes");
        assert_eq!(saved.get(&"alpha".into()), Some(&Tag::Compound(first)));
        let back = decode_ender_store(&saved).expect("the store decodes");
        assert_eq!(back, store);
        // A malformed entry is skipped, never a wrong drawer.
        let mut broken = Compound::new();
        broken.insert("gamma".into(), Tag::Int(3));
        assert!(decode_ender_store(&broken).expect("decodes").is_empty());
    }

    #[test]
    fn the_framed_container_is_its_shape_with_its_menu() {
        // Upstream framed_1/2/4 are the X_1/X_2/X_4 drawers with a framed
        // wood type: the same container and menu as their wooden twins.
        for (block, views, menu) in [
            ("functionalstorage:framed_1", 1, DRAWER_MENU),
            ("functionalstorage:framed_2", 2, DRAWER2_MENU),
            ("functionalstorage:framed_4", 4, DRAWER4_MENU),
        ] {
            let container = container_for(block);
            assert_eq!(
                container.slots,
                views + 4,
                "{block}: views plus four upgrades"
            );
            assert_eq!(container.menu.as_deref(), Some(menu), "{block}");
            assert_eq!(
                container.inputs.len(),
                views,
                "{block}: hoppers reach the views"
            );
            assert!(keeps_contents(block), "{block}: its contents ride the drop");
        }
    }

    #[test]
    fn the_framed_style_reads_in_upstreams_key_order() {
        let mut style = Compound::new();
        // Inserted out of order: the text follows FRAMED_STYLE_KEYS, not the map.
        style.insert("front".into(), Tag::String("minecraft:stone".into()));
        style.insert(
            "particle".into(),
            Tag::String("minecraft:oak_planks".into()),
        );
        style.insert("front_divider".into(), Tag::String("minecraft:dirt".into()));
        style.insert("side".into(), Tag::String("minecraft:oak_planks".into()));
        style.insert("unknown".into(), Tag::String("minecraft:air".into()));
        let mut nbt = Compound::new();
        nbt.insert(KEY_STYLE.into(), Tag::Compound(style));
        assert_eq!(
            style_text(&nbt).as_deref(),
            Some(
                "particle=minecraft:oak_planks side=minecraft:oak_planks \
                 front=minecraft:stone front_divider=minecraft:dirt"
            )
        );
        // No style key, an empty style and a non-compound value all read as none.
        assert_eq!(style_text(&Compound::new()), None);
        let mut empty = Compound::new();
        empty.insert(KEY_STYLE.into(), Tag::Compound(Compound::new()));
        assert_eq!(style_text(&empty), None);
        let mut wrong = Compound::new();
        wrong.insert(KEY_STYLE.into(), Tag::String("minecraft:stone".into()));
        assert_eq!(style_text(&wrong), None);
    }

    #[test]
    fn the_framed_style_round_trips_from_the_recipe_to_the_readout() {
        // What `FramedRecipeKind::assemble` writes is what the readout and the
        // break stash read: the layers nested under the style key.
        let mut nbt = Compound::new();
        nbt.insert(
            KEY_STYLE.into(),
            Tag::Compound(style_compound(
                "minecraft:oak_planks",
                "minecraft:stone",
                None,
            )),
        );
        assert_eq!(
            style_text(&nbt).as_deref(),
            Some(
                "particle=minecraft:oak_planks side=minecraft:oak_planks \
                 front=minecraft:stone front_divider=minecraft:oak_planks"
            )
        );
        // A layer key at the top level is not a style: the compound is the style.
        let mut flat = Compound::new();
        flat.insert("front".into(), Tag::String("minecraft:stone".into()));
        assert_eq!(style_text(&flat), None);
    }
}
