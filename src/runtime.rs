// Functional Storage for Horizon — the storage-drawer engine (pure).
//
// Ported from Functional Storage 1.5.8 (`Buuz135/FunctionalStorage`, MIT),
// Minecraft Java 1.21.1 NeoForge. The upstream source was read for behaviour
// only; this is a clean-room Rust rewrite.
//
// Slice 1: the 1x1 storage drawers (`<wood>_1`). A drawer stores one item
// kind in one big slot. Upstream's capacity is `64 * base`, where a 1x1
// drawer's base is 32, scaled by the item's own stack size
// (`BigInventoryHandler.getSlotLimit`: `floor(total * maxStack / 64)`), so a
// 64-stack item holds 2048 and a 16-stack item 512. The item kind is locked
// by the first item inserted; a locked empty drawer refuses new kinds.
//
// The pin's container slot is an `ItemStack` whose count is at most the
// item's stack size, while a drawer holds far more. The engine therefore
// keeps the true amount and exposes a *view*: the slot carries
// `ceil(amount * maxStack / limit)` (1..=maxStack) of the stored item. Every
// external change to that slot (a hopper, a menu take) is reconciled against
// the last view at the block entity's tick. This is the port's documented
// representation, not upstream's `IItemHandler` with a count of 2048.

/// The wood-coloured 1x1 drawers carried by this slice.
pub const DRAWER_BLOCKS: &[&str] = &[
    "functionalstorage:oak_1",
    "functionalstorage:spruce_1",
    "functionalstorage:birch_1",
    "functionalstorage:jungle_1",
    "functionalstorage:acacia_1",
    "functionalstorage:dark_oak_1",
    "functionalstorage:crimson_1",
    "functionalstorage:warped_1",
    "functionalstorage:mangrove_1",
    "functionalstorage:cherry_1",
];

/// `DrawerType.X_1.getSlotAmount()`: the 1x1 drawer's base multiplier.
pub const BASE_MULTIPLIER: u32 = 32;

/// The Java `int` cap a slot limit saturates at: upstream's limit is an `int`
/// (`BigInventoryHandler.getSlotLimit`), and a `(int)` cast of a larger double
/// is `Integer.MAX_VALUE`. Keeping the cap also keeps the saved and menu-data
/// limit fields non-negative.
pub const MAX_LIMIT: u32 = i32::MAX as u32;

/// Upstream `FunctionalStorageConfig.UPGRADE_TICK`: the drawer upgrades work
/// every fourth tick (`ExecuteEveryBehavior`).
pub const UPGRADE_TICK: u64 = 4;

/// Upstream `UPGRADE_PULL_ITEMS` / `UPGRADE_PUSH_ITEMS`: items one move
/// operation moves per source slot.
pub const MOVE_ITEMS_PER_OP: u32 = 4;

/// Upstream `UPGRADE_COLLECTOR_ITEMS`: items the collector takes from one
/// dropped stack per operation.
pub const COLLECTOR_ITEMS: u32 = 4;

/// Whether the drawer upgrades' work runs this tick (upstream
/// `ExecuteEveryBehavior(UPGRADE_TICK, …)` counts its own ticks down; the port
/// phases them on the server tick counter).
pub fn upgrade_due(tick: u64) -> bool {
    tick.is_multiple_of(UPGRADE_TICK)
}

/// The compacting drawer (`functionalstorage:compacting_drawer`): one amount
/// shared by a chain of tier views (upstream `CompactingInventoryHandler`).
pub const COMPACTING_BLOCKS: &[&str] = &["functionalstorage:compacting_drawer"];

/// The simple compacting drawer (`functionalstorage:simple_compacting_drawer`):
/// the same shared amount over two tier views (upstream
/// `SimpleCompactingDrawerTile` wraps `new CompactingInventoryHandler(2)`).
pub const SIMPLE_COMPACTING_BLOCKS: &[&str] = &["functionalstorage:simple_compacting_drawer"];

/// Whether `block` is the simple compacting drawer.
pub fn is_simple_compacting(block: &str) -> bool {
    SIMPLE_COMPACTING_BLOCKS.contains(&block)
}

/// Whether `block` is a compacting drawer (the full or the simple one): one
/// shared amount behind a chain of tier views.
pub fn is_compacting(block: &str) -> bool {
    COMPACTING_BLOCKS.contains(&block) || is_simple_compacting(block)
}

/// The view-slot count of a compacting drawer: three for the compacting
/// drawer, two for the simple one (each upstream tile constructs its handler
/// with its own size).
pub fn compacting_views(block: &str) -> usize {
    if is_simple_compacting(block) { 2 } else { 3 }
}

/// Whether `block` is a drawer this slice implements.
pub fn is_drawer(block: &str) -> bool {
    DRAWER_BLOCKS.contains(&block)
        || DRAWER2_BLOCKS.contains(&block)
        || DRAWER4_BLOCKS.contains(&block)
        || is_compacting(block)
        || is_ender(block)
        || is_framed(block)
}

/// The ten wood-coloured 1x2 drawers (`<wood>_2`): two big slots each.
pub const DRAWER2_BLOCKS: &[&str] = &[
    "functionalstorage:oak_2",
    "functionalstorage:spruce_2",
    "functionalstorage:birch_2",
    "functionalstorage:jungle_2",
    "functionalstorage:acacia_2",
    "functionalstorage:dark_oak_2",
    "functionalstorage:crimson_2",
    "functionalstorage:warped_2",
    "functionalstorage:mangrove_2",
    "functionalstorage:cherry_2",
];

/// Whether `block` is a 1x2 drawer.
pub fn is_drawer2(block: &str) -> bool {
    DRAWER2_BLOCKS.contains(&block)
}

/// The ten wood-coloured 2x2 drawers (`<wood>_4`): four big slots each.
pub const DRAWER4_BLOCKS: &[&str] = &[
    "functionalstorage:oak_4",
    "functionalstorage:spruce_4",
    "functionalstorage:birch_4",
    "functionalstorage:jungle_4",
    "functionalstorage:acacia_4",
    "functionalstorage:dark_oak_4",
    "functionalstorage:crimson_4",
    "functionalstorage:warped_4",
    "functionalstorage:mangrove_4",
    "functionalstorage:cherry_4",
];

/// Whether `block` is a 2x2 drawer.
pub fn is_drawer4(block: &str) -> bool {
    DRAWER4_BLOCKS.contains(&block)
}

/// The ender drawer (`functionalstorage:ender_drawer`): one big slot whose
/// contents live in a frequency-keyed shared store (upstream `EnderDrawerTile`
/// over `EnderInventoryHandler` in `EnderSavedData`).
pub const ENDER_BLOCK: &str = "functionalstorage:ender_drawer";

/// The ender drawer's per-slot base. Upstream `EnderInventoryHandler.getSlotLimit`
/// is `min(Integer.MAX_VALUE, DrawerType.X_1.getSlotAmount() * 64 * 4)` scaled by
/// the item's stack size: four times a plain 1x1 drawer, so `32 * 4`.
pub const ENDER_BASE: u32 = BASE_MULTIPLIER * 4;

/// The ender drawer's utility upgrade slots. Upstream `EnderDrawerTile` has no
/// storage slots (`getStorageSlotAmount()` is 0) but inherits
/// `ControllableDrawerTile.getUtilitySlotAmount()`, which answers 3.
pub const ENDER_UTILITY_SLOTS: usize = 3;

/// Whether `block` is the ender drawer.
pub fn is_ender(block: &str) -> bool {
    block == ENDER_BLOCK
}

/// Upstream `EnderDrawerTile.serverTick` reads its utility slots every 10 ticks
/// (`level.getGameTime() % 10 == 0`) to rule the shared handler.
pub const ENDER_UPGRADE_TICK: u64 = 10;

/// Whether the ender drawer's utility-slot pass runs this tick (upstream's
/// ten-tick period).
pub fn ender_upgrade_due(tick: u64) -> bool {
    tick.is_multiple_of(ENDER_UPGRADE_TICK)
}

/// How many of one utility slot's void upgrades a pass consumes: one while the
/// shared handler is not void yet (upstream sets `voidItems` then shrinks the
/// stack by one), none once it is.
pub fn void_consumed(already_void: bool, held: u32) -> u32 {
    if already_void || held == 0 { 0 } else { 1 }
}

/// A utility upgrade installed in an ender drawer's three utility slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnderUtility {
    /// The shared handler is not void yet: the ten-tick pass consumes one.
    VoidConsume,
    /// Pulls from the neighbour's item container into the shared handler.
    Puller,
    /// Pushes from the shared handler into the neighbour's item container.
    Pusher,
    /// Picks dropped item entities up into the shared handler.
    Collector,
}

/// Which of the ender drawer's two utility passes are due on a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EnderUtilityPass {
    /// The ten-tick consume-one-void-upgrade pass (`EnderDrawerTile.serverTick`).
    pub void_consume: bool,
    /// The four-tick `FUNCTIONAL_BEHAVIOR` pass (`ControllableDrawerTile.serverTick`).
    pub behaviour_move: bool,
}

/// The two utility passes upstream runs on an ender drawer at `tick`.
///
/// `EnderDrawerTile.serverTick` calls `super.serverTick` (the four-tick
/// `FUNCTIONAL_BEHAVIOR` pass of `ControllableDrawerTile`) and then its own
/// ten-tick void-consume pass. Both act on the same shared handler.
pub fn ender_utility_pass(tick: u64, installed: &[EnderUtility]) -> EnderUtilityPass {
    EnderUtilityPass {
        void_consume: ender_upgrade_due(tick) && installed.contains(&EnderUtility::VoidConsume),
        behaviour_move: upgrade_due(tick)
            && installed.iter().any(|utility| {
                matches!(
                    utility,
                    EnderUtility::Puller | EnderUtility::Pusher | EnderUtility::Collector
                )
            }),
    }
}

/// The frequency a fresh ender drawer starts with. Upstream draws a random UUID
/// in the tile's constructor; a key derived from the drawer's position is unique
/// per drawer without a random source in the pure engine, and stable across a
/// reload of that drawer.
pub fn default_frequency(dimension: &str, pos: [i32; 3]) -> String {
    format!("{dimension}:{}:{}:{}", pos[0], pos[1], pos[2])
}

/// The framed drawers (`functionalstorage:framed_1/2/4`): the same big slots as
/// the wooden drawers, with a style (the block items its model is built from)
/// that travels on the item and the block entity (upstream `FramedDrawerTile`).
pub const FRAMED_BLOCKS: &[&str] = &[
    "functionalstorage:framed_1",
    "functionalstorage:framed_2",
    "functionalstorage:framed_4",
];

/// Whether `block` is a framed drawer.
pub fn is_framed(block: &str) -> bool {
    FRAMED_BLOCKS.contains(&block)
}

/// The framed drawer's (big slots, base multiplier): framed_1/2/4 are upstream's
/// X_1/X_2/X_4 drawer types with the framed wood type, so their slots are their
/// wooden twin's.
fn framed_shape(block: &str) -> Option<(usize, u32)> {
    match block {
        "functionalstorage:framed_1" => Some((1, BASE_MULTIPLIER)),
        "functionalstorage:framed_2" => Some((2, 16)),
        "functionalstorage:framed_4" => Some((4, 8)),
        _ => None,
    }
}

/// The style keys upstream `FramedDrawerModelData.serializeNBT` saves, in its
/// map order: the block item behind the front's particles and the sides, the
/// front, and the strip between the front's slots.
pub const FRAMED_STYLE_KEYS: [&str; 4] = ["particle", "side", "front", "front_divider"];

/// The style a framed drawer gets from two block items and an optional
/// divider: upstream `FramedDrawerBlock.fill` puts the first item on the
/// particle and side layers, the second on the front, and the divider (or the
/// first item) between the front's slots.
pub fn framed_style(side: &str, front: &str, divider: Option<&str>) -> [(&'static str, String); 4] {
    [
        ("particle", side.to_owned()),
        ("side", side.to_owned()),
        ("front", front.to_owned()),
        ("front_divider", divider.unwrap_or(side).to_owned()),
    ]
}

/// A drawer block's shape: (big slots, base multiplier per slot). Upstream
/// `DrawerType`: X_1 is (1, 32), X_2 is (2, 16) — capacity per slot is
/// `base * max_stack`, so a 1x2 slot holds 1024 of a 64-stack item.
pub fn drawer_shape(block: &str) -> (usize, u32) {
    if let Some(shape) = framed_shape(block) {
        shape
    } else if is_drawer4(block) {
        (4, 8)
    } else if is_drawer2(block) {
        (2, 16)
    } else if is_ender(block) {
        (1, ENDER_BASE)
    } else {
        (1, BASE_MULTIPLIER)
    }
}

/// The capacity of one slot for an item whose stack size is `max_stack`:
/// upstream's `floor(64 * base * maxStack / 64)`.
pub fn capacity(max_stack: u32) -> u32 {
    BASE_MULTIPLIER * max_stack.max(1)
}

/// The capacity multiplier a storage-upgrade item carries, by item id:
/// upstream's `FunctionalStorageConfig` level factors (copper 8, gold 16,
/// diamond 24, netherite 32), applied over the base capacity.
pub fn storage_upgrade_mult(item: &str) -> Option<u32> {
    match item {
        "functionalstorage:copper_upgrade" => Some(8),
        "functionalstorage:gold_upgrade" => Some(16),
        "functionalstorage:diamond_upgrade" => Some(24),
        "functionalstorage:netherite_upgrade" => Some(32),
        // `StorageTier.MAX_STORAGE` is level -1; `getLevelMult(-1)` answers
        // `Integer.MAX_VALUE`, the factor whose product saturates at the cap.
        "functionalstorage:max_storage_upgrade" => Some(MAX_LIMIT),
        _ => None,
    }
}

/// What an upgrade item does in a drawer's upgrade slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeKind {
    /// A storage tier: its capacity multiplier.
    Storage(u32),
    /// The void upgrade: accept and discard what does not fit (upstream
    /// `ControllableDrawerTile.isVoid`).
    Void,
    /// The redstone upgrade: emit the selected view's signal (upstream
    /// `EmitRedstoneBehavior`).
    Redstone,
    /// The creative vending upgrade: an endless slot (upstream
    /// `ControllableDrawerTile.isCreative`).
    Creative,
    /// The puller upgrade: move items from the neighbour into the drawer
    /// (upstream `MoveItemsBehavior(false, …)`).
    Puller,
    /// The pusher upgrade: move items from the drawer into the neighbour
    /// (upstream `MoveItemsBehavior(true, …)`).
    Pusher,
    /// The collector upgrade: pick dropped item entities up
    /// (upstream `CollectItemEntitiesBehavior`).
    Collector,
    /// The dripping upgrade: make lava in the drawer's own tank (upstream
    /// `GenerateFluidBehavior` inside `ExecuteEveryBehavior(20)`).
    Dripping,
    /// The water generator upgrade: make water in the drawer's own tank
    /// (upstream `GenerateFluidBehavior` inside `ExecuteEveryBehavior(1)`).
    Water,
}

/// Classifies an upgrade item by id: the storage tiers and the behaviour
/// upgrades.
pub fn upgrade_kind(item: &str) -> Option<UpgradeKind> {
    match item {
        "functionalstorage:creative_vending_upgrade" => Some(UpgradeKind::Creative),
        "functionalstorage:void_upgrade" => Some(UpgradeKind::Void),
        "functionalstorage:redstone_upgrade" => Some(UpgradeKind::Redstone),
        "functionalstorage:puller_upgrade" => Some(UpgradeKind::Puller),
        "functionalstorage:pusher_upgrade" => Some(UpgradeKind::Pusher),
        "functionalstorage:collector_upgrade" => Some(UpgradeKind::Collector),
        "functionalstorage:dripping_upgrade" => Some(UpgradeKind::Dripping),
        "functionalstorage:water_generator_upgrade" => Some(UpgradeKind::Water),
        _ => storage_upgrade_mult(item).map(UpgradeKind::Storage),
    }
}

/// The fluid a generating upgrade makes, in millibuckets, and how often
/// (ticks): upstream `GenerateFluidBehavior` inside `ExecuteEveryBehavior` --
/// the dripping upgrade 20 mB of lava every 20 ticks, the water generator
/// 2000 mB of water every tick.
pub fn generated_fluid(item: &str) -> Option<(&'static str, u32, u64)> {
    match item {
        "functionalstorage:dripping_upgrade" => Some(("minecraft:lava", 20, 20)),
        "functionalstorage:water_generator_upgrade" => Some(("minecraft:water", 2000, 1)),
        _ => None,
    }
}

/// Whether `period`-tick work is due at `tick` (upstream `ExecuteEveryBehavior`:
/// `level.getGameTime() % ticks == 0`).
pub fn generate_due(tick: u64, period: u64) -> bool {
    period != 0 && tick.is_multiple_of(period)
}

/// Upstream `UPGRADE_PULL_FLUID` / `UPGRADE_PUSH_FLUID`: millibuckets one move
/// operation moves per tank (the puller and pusher upgrades' fluid half,
/// `MoveFluidsBehavior.fluidPerOperation`).
pub const MOVE_FLUID_PER_OP: u32 = 500;

/// The tanks a pusher upgrade offers to its neighbour, in upstream
/// `MoveFluidsBehavior(drawerIsSource = true)` order: every held tank, with the
/// millibuckets one operation takes from it.
#[must_use]
pub fn push_fluid_sources(drawer: &FluidDrawer) -> Vec<(usize, u32)> {
    drawer
        .tanks
        .iter()
        .enumerate()
        .filter(|(_, tank)| tank.amount > 0)
        .map(|(index, tank)| (index, tank.amount.min(MOVE_FLUID_PER_OP)))
        .collect()
}

/// The tanks a puller upgrade may fill with a fluid, in upstream
/// `MoveFluidsBehavior(drawerIsSource = false)` order: every tank that is empty
/// or already holds it, with room. `matches` answers whether a tank's fluid id
/// is the offered fluid (the glue compares it component-aware).
#[must_use]
pub fn pull_fluid_targets(drawer: &FluidDrawer, matches: impl Fn(&str) -> bool) -> Vec<usize> {
    drawer
        .tanks
        .iter()
        .enumerate()
        .filter(|(_, tank)| tank.amount < drawer.capacity)
        .filter(|(_, tank)| match tank.fluid.as_deref() {
            Some(held) => matches(held),
            None => true,
        })
        .map(|(index, _)| index)
        .collect()
}

/// Millibuckets in one bucket: the unit a fluid drawer's tanks count in.
pub const FLUID_MB_PER_UNIT: u32 = 1000;

/// The fluid drawer blocks this port carries (upstream `fluid_<slots>`): the
/// three plain shapes, one/two/four tanks. The framed variants are a separate
/// blockstyle and stay out.
pub const FLUID_BLOCKS: &[&str] = &[
    "functionalstorage:fluid_1",
    "functionalstorage:fluid_2",
    "functionalstorage:fluid_4",
];

/// Whether `block` is a fluid drawer.
pub fn is_fluid_drawer(block: &str) -> bool {
    FLUID_BLOCKS.contains(&block)
}

/// A fluid drawer's (tank count, base multiplier) by shape: upstream
/// `DrawerType` gives X_1 one tank at 32, X_2 two at 16 and X_4 four at 8.
pub fn fluid_shape(block: &str) -> Option<(usize, u32)> {
    match block {
        "functionalstorage:fluid_1" => Some((1, BASE_MULTIPLIER)),
        "functionalstorage:fluid_2" => Some((2, 16)),
        "functionalstorage:fluid_4" => Some((4, 8)),
        _ => None,
    }
}

/// One tank's capacity in millibuckets: upstream
/// `getTankCapacity(mult) = min(Integer.MAX_VALUE, floor(mult * 1000))`.
pub fn fluid_capacity(base: u32) -> u32 {
    base.saturating_mul(FLUID_MB_PER_UNIT).min(MAX_LIMIT)
}

/// One tank of a fluid drawer: its fluid and the millibuckets held.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidSlot {
    pub fluid: Option<String>,
    pub amount: u32,
}

/// A fluid drawer's tanks: one per view slot, each with the same capacity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidDrawer {
    pub tanks: Vec<FluidSlot>,
    pub capacity: u32,
}

impl FluidDrawer {
    /// A fluid drawer with `tanks` empty tanks of `capacity` millibuckets each.
    pub fn new(tanks: usize, capacity: u32) -> Self {
        Self {
            tanks: vec![FluidSlot::default(); tanks],
            capacity,
        }
    }

    /// The millibuckets held across every tank.
    pub fn total(&self) -> u64 {
        self.tanks.iter().map(|tank| u64::from(tank.amount)).sum()
    }

    /// Fills the tanks with `amount` millibuckets of `fluid`: each tank that is
    /// empty or holds it takes up to `capacity`, the remainder carrying to the
    /// next tank; a tank holding another fluid is skipped, as the game's tank
    /// refuses it. Returns the millibuckets stored.
    pub fn fill(&mut self, fluid: &str, amount: u32) -> u32 {
        let mut left = amount;
        for tank in &mut self.tanks {
            if left == 0 {
                break;
            }
            if tank.fluid.as_deref().is_some_and(|held| held != fluid) {
                continue;
            }
            let taken = left.min(self.capacity.saturating_sub(tank.amount));
            if taken > 0 {
                tank.fluid = Some(fluid.to_owned());
                tank.amount += taken;
                left -= taken;
            }
        }
        amount - left
    }

    /// The block's fluid capacity in millibuckets.
    pub fn capacity_total(&self) -> u64 {
        u64::from(self.capacity) * self.tanks.len() as u64
    }

    /// `DrawerBlock.getAnalogOutputSignal` over the tanks: the average
    /// fullness, `floor(fullness * 14) + 1`, 0 when empty.
    pub fn signal(&self) -> i32 {
        if self.tanks.is_empty() {
            return 0;
        }
        let mut fullness = 0.0f64;
        let mut has_contents = false;
        for tank in &self.tanks {
            if tank.amount > 0 {
                has_contents = true;
                let capacity = self.capacity.max(1);
                fullness += f64::from(tank.amount.min(capacity)) / f64::from(capacity);
            }
        }
        if !has_contents {
            return 0;
        }
        let average = fullness / self.tanks.len() as f64;
        ((average * 14.0).floor() as i32 + 1).min(15)
    }
}

/// The fluid upgrade rules of one fluid drawer, as upstream's `BigFluidHandler`
/// applies them: the lock's per-tank filters plus the void and creative upgrades.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidRules {
    /// The drawer is locked: each tank takes only its saved filter.
    pub locked: bool,
    /// One filter per tank (upstream `filterStack`): the fluid the lock keeps.
    pub filters: Vec<Option<String>>,
    /// A void upgrade is installed: what the tanks cannot hold is consumed.
    pub void: bool,
    /// A creative vending upgrade is installed: a take never lowers the amount.
    pub creative: bool,
}

impl FluidRules {
    /// The filter the lock saved for tank `index`, if any.
    fn filter(&self, index: usize) -> Option<&str> {
        self.filters.get(index).and_then(|filter| filter.as_deref())
    }

    /// Whether the lock admits `fluid` into tank `index` (upstream's
    /// `CustomFluidTank` validator): unlocked, always; locked, only the tank's
    /// filter, or an empty unfiltered tank (the first fluid clicked into a
    /// locked drawer becomes its filter, `FluidDrawerTile.onSlotActivated`).
    /// `matches` answers whether a saved filter is `fluid`.
    pub fn admits(
        &self,
        drawer: &FluidDrawer,
        index: usize,
        matches: impl FnOnce(&str) -> bool,
    ) -> bool {
        if !self.locked {
            return true;
        }
        match self.filter(index) {
            Some(filter) => matches(filter),
            None => drawer.tanks.get(index).is_none_or(|tank| tank.amount == 0),
        }
    }

    /// Whether any tank admits `fluid` under the lock (the bucket click's gate).
    pub fn admits_any(&self, drawer: &FluidDrawer, matches: impl Fn(&str) -> bool) -> bool {
        (0..drawer.tanks.len()).any(|index| self.admits(drawer, index, &matches))
    }

    /// Whether the generating upgrades may fill `fluid` into a locked drawer: a
    /// generator makes no click, so only a tank already filtered to it takes.
    pub fn admits_generated(&self, matches: impl Fn(&str) -> bool) -> bool {
        !self.locked || self.filters.iter().flatten().any(|filter| matches(filter))
    }

    /// Whether a void upgrade consumes `fluid` the tanks cannot hold (upstream
    /// `CustomFluidTank.fill` claims the whole amount when the tank is locked
    /// and accepts it, or already holds it).
    pub fn voids(&self, drawer: &FluidDrawer, matches: impl Fn(&str) -> bool) -> bool {
        if !self.void {
            return false;
        }
        let holds = drawer
            .tanks
            .iter()
            .filter_map(|tank| tank.fluid.as_deref())
            .any(&matches);
        let filter_matches = self.filters.iter().flatten().any(|filter| matches(filter));
        (self.locked && filter_matches) || holds
    }

    /// Whether a creative drawer keeps its amount after a container took from
    /// it: upstream's creative drain answers without touching the tank, so a
    /// take that lowered the total is undone; a fill is kept.
    pub fn keeps_on_take(&self, before: &FluidDrawer, after: &FluidDrawer) -> bool {
        self.creative && after.total() < before.total()
    }
}

/// One tier of a compacting chain: the item at this level and how many of the
/// chain's lowest unit make one of it (upstream `CompactingUtil.Result`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tier {
    pub item: Option<String>,
    pub needed: u32,
}

impl Default for Tier {
    fn default() -> Self {
        Self {
            item: None,
            needed: 1,
        }
    }
}

/// A compacting drawer's chain, built the way upstream's `CompactingUtil.autoSetup`
/// does: the seed item first, then as many upper tiers as `result_amount` allows
/// (each one `needed` times the last), then as many lower tiers as fit, each one
/// multiplying every tier above it. Missing fronts are padded with empty tiers so
/// the chain always has one entry per view slot.
///
/// `upper` answers "one of this item compacts into (item, n)": `n` of it per
/// higher item. `lower` answers the reverse: "n of (item) make one of this".
pub fn chain_from_edges(
    seed: &str,
    result_amount: usize,
    mut upper: impl FnMut(&str) -> Option<(String, u32)>,
    mut lower: impl FnMut(&str) -> Option<(String, u32)>,
) -> Vec<Tier> {
    let mut results: Vec<(String, u32)> = vec![(seed.to_owned(), 1)];
    if let Some((item, n)) = upper(seed) {
        results.push((item.clone(), n));
        if results.len() < result_amount
            && let Some((item2, n2)) = upper(&item)
        {
            let last = results.last().map_or(1, |entry| entry.1);
            results.push((item2, n2.saturating_mul(last)));
        }
    }
    let mut can_find = true;
    while can_find && results.len() < result_amount {
        match lower(&results[0].0) {
            Some((item, n)) => {
                for entry in &mut results {
                    entry.1 = entry.1.saturating_mul(n);
                }
                results.insert(0, (item, 1));
            }
            None => can_find = false,
        }
    }
    while results.len() < result_amount {
        results.insert(0, (String::new(), 1));
    }
    results
        .into_iter()
        .map(|(item, needed)| Tier {
            item: (!item.is_empty()).then_some(item),
            needed,
        })
        .collect()
}

/// One big slot: the item kind (an identity key, item id plus its components)
/// and the true amount stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BigSlot {
    pub item: Option<String>,
    pub amount: u32,
}

/// How many storage-upgrade slots a 1x1 drawer carries (upstream
/// `DrawerTile.getStorageSlotAmount`), one upgrade per slot.
pub const UPGRADE_SLOTS: usize = 4;

/// A drawer's stored state: its big slots, whether it is locked, and the
/// storage upgrades it carries (one multiplier per occupied upgrade slot).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drawer {
    pub slots: Vec<BigSlot>,
    pub locked: bool,
    pub upgrades: Vec<u32>,
    /// Per-slot base multiplier (32 for 1x1, 16 for 1x2; 0 = unset, reads as 32).
    pub base: u32,
    /// A compacting drawer's tier chain (ascending); empty for a plain drawer.
    /// Its length is the view-slot count.
    pub chain: Vec<Tier>,
    /// A compacting drawer's amount, in the chain's lowest unit.
    pub low: u64,
    /// The container counts the compacting drawer last rendered per view slot:
    /// one shared amount makes a freshly derived count from one slot ambiguous
    /// after another slot moved it, so the reconcile compares what was shown.
    pub last_views: Vec<u32>,
    /// A void upgrade is installed: the remainder past the limit is consumed
    /// and discarded (upstream `isVoid`).
    pub void: bool,
    /// A redstone upgrade is installed, reading this view slot (upstream
    /// `EmitRedstoneBehavior`; the item's SLOT component is not carried yet).
    pub redstone: Option<usize>,
    /// A creative vending upgrade is installed: the slot is endless
    /// (upstream `ControllableDrawerTile.isCreative`).
    pub creative: bool,
    /// The creative take rule without the endless limit: an ender drawer's
    /// shared handler keeps its amount through takes, but its slot limit stays
    /// the handler's own 8,192 (upstream `EnderInventoryHandler.isCreative()` is
    /// false and its `getSlotLimit` ignores upgrades).
    pub creative_take: bool,
}

/// What an external change to the view slot was, and what to hand back when
/// the drawer refused it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sync {
    /// An item stack the drawer would not keep: the caller returns it to the
    /// player or drops it.
    pub rejected: Option<(String, u32)>,
    /// Whether the stored amount changed (so the comparator may need an
    /// update).
    pub changed: bool,
}

impl Drawer {
    pub fn new(slot_count: usize) -> Self {
        Self {
            slots: vec![BigSlot::default(); slot_count],
            locked: false,
            upgrades: Vec::new(),
            base: BASE_MULTIPLIER,
            chain: Vec::new(),
            low: 0,
            last_views: Vec::new(),
            void: false,
            redstone: None,
            creative: false,
            creative_take: false,
        }
    }

    /// A drawer of the given shape: `slots` big slots at `base` each.
    pub fn sized(slots: usize, base: u32) -> Self {
        Self {
            base,
            ..Self::new(slots)
        }
    }

    /// This drawer's per-slot base multiplier (an unset 0 reads as the 1x1 base).
    pub fn base_mult(&self) -> u32 {
        if self.base == 0 {
            BASE_MULTIPLIER
        } else {
            self.base
        }
    }

    pub fn amount(&self, slot: usize) -> u32 {
        if self.is_compacting() {
            return self.tier_count(slot);
        }
        self.slots.get(slot).map_or(0, |s| s.amount)
    }

    pub fn item(&self, slot: usize) -> Option<&str> {
        if self.is_compacting() {
            return self.chain.get(slot).and_then(|t| t.item.as_deref());
        }
        self.slots.get(slot).and_then(|s| s.item.as_deref())
    }

    /// The item's limit in `slot`, or 0 for a slot that does not exist.
    pub fn limit(&self, slot: usize, max_stack: u32) -> u32 {
        if self.is_compacting() {
            return self.tier_limit(slot);
        }
        if slot >= self.slots.len() {
            0
        } else if self.creative {
            // Upstream `BigInventoryHandler.getSlotLimit` answers
            // `Integer.MAX_VALUE` for a creative drawer.
            MAX_LIMIT
        } else {
            self.base_mult()
                .saturating_mul(max_stack.max(1))
                .saturating_mul(self.upgrade_mult())
                .min(MAX_LIMIT)
        }
    }

    /// The capacity multiplier the carried upgrades multiply to (1 = none):
    /// upstream's per-slot factors multiply (`SizeProvider.calculateAsFactor`).
    pub fn upgrade_mult(&self) -> u32 {
        self.upgrades
            .iter()
            .fold(1u32, |acc, mult| acc.saturating_mul((*mult).max(1)))
    }

    /// Whether a take never lowers this drawer's amount: a creative vending
    /// upgrade (whose slot is endless), or an ender drawer's creative utility
    /// upgrade (which vends without raising the limit).
    fn vends(&self) -> bool {
        self.creative || self.creative_take
    }

    /// Installs a storage upgrade of the given multiplier into the first free
    /// upgrade slot. Whether it was installed (false when all slots are full).
    pub fn insert_upgrade(&mut self, mult: u32) -> bool {
        if mult == 0 || self.upgrades.len() >= UPGRADE_SLOTS {
            return false;
        }
        self.upgrades.push(mult);
        true
    }

    /// Removes the upgrade in upgrade slot `index`, returning its multiplier.
    pub fn remove_upgrade(&mut self, index: usize) -> Option<u32> {
        if index < self.upgrades.len() {
            Some(self.upgrades.remove(index))
        } else {
            None
        }
    }

    /// How many of `key` fit in `slot` right now: 0 when the drawer is locked
    /// empty or holds another kind.
    pub fn room(&self, slot: usize, key: &str, max_stack: u32) -> u32 {
        if self.is_compacting() {
            // `CompactingStackItemHandler.insertItem` takes its own tier's item only;
            // the room is `limit * needed - amount` in the shared lowest unit.
            let Some(tier) = self.chain.get(slot) else {
                return 0;
            };
            if tier.item.as_deref() != Some(key) {
                return 0;
            }
            let needed = u64::from(tier.needed.max(1));
            let room_units = u64::from(self.tier_limit(slot))
                .saturating_mul(needed)
                .saturating_sub(self.low);
            return (room_units / needed).min(u64::from(u32::MAX)) as u32;
        }
        let Some(big) = self.slots.get(slot) else {
            return 0;
        };
        match big.item.as_deref() {
            Some(held) if held != key => 0,
            Some(_) => self.limit(slot, max_stack).saturating_sub(big.amount),
            None if self.locked => 0,
            None => self.limit(slot, max_stack),
        }
    }

    /// The first view slot that would take `key`, and how many of it fit there
    /// within `budget`: upstream's destination-slot scan for a pull or a
    /// collector pickup (`insertItem(destinationSlot, pulledStack, true)` on the
    /// first slot that accepts).
    pub fn accept_offer(&self, key: &str, max_stack: u32, budget: u32) -> Option<(usize, u32)> {
        (0..self.views()).find_map(|slot| {
            let room = self.room(slot, key, max_stack);
            (room > 0).then(|| (slot, room.min(budget)))
        })
    }

    /// What a pusher offers the neighbour from each filled view this period:
    /// upstream extracts up to `itemsPerOperation` from every source slot.
    pub fn push_offers(&self, budget: u32) -> Vec<(usize, u32)> {
        (0..self.views())
            .filter_map(|slot| {
                let amount = self.amount(slot);
                (amount > 0).then(|| (slot, amount.min(budget)))
            })
            .collect()
    }

    /// Inserts up to `count` of `key`; returns how many were taken. A void
    /// upgrade takes the whole stack while storing only what fits (upstream's
    /// `insertItem` returns EMPTY when `isVoid()`).
    pub fn insert(&mut self, slot: usize, key: &str, count: u32, max_stack: u32) -> u32 {
        if self.is_compacting() {
            return self.insert_tier(slot, key, count);
        }
        if self.slots.get(slot).is_none() {
            return 0;
        }
        // Upstream `insertItem`: a creative drawer discards a stack of a kind it
        // already stores (`isVoidValid(stack) && isCreative()` answers EMPTY).
        if self.creative
            && self
                .slots
                .iter()
                .any(|big| big.item.as_deref() == Some(key))
        {
            return count;
        }
        let Some(big) = self.slots.get(slot) else {
            return 0;
        };
        let accepted = match big.item.as_deref() {
            Some(held) => held == key,
            None => !self.locked,
        };
        if !accepted {
            return 0;
        }
        let room = self.limit(slot, max_stack).saturating_sub(big.amount);
        let stored = room.min(count);
        let consumed = if self.void { count } else { stored };
        if consumed == 0 {
            return 0;
        }
        let Some(big) = self.slots.get_mut(slot) else {
            return 0;
        };
        if big.item.is_none() {
            big.item = Some(key.to_owned());
        }
        big.amount += stored;
        consumed
    }

    /// Takes up to `count` out of `slot`; returns how many were taken.
    pub fn extract(&mut self, slot: usize, count: u32, max_stack: u32) -> u32 {
        if self.is_compacting() {
            return self.extract_tier(slot, count);
        }
        let limit = self.limit(slot, max_stack);
        let vends = self.vends();
        let Some(big) = self.slots.get_mut(slot) else {
            return 0;
        };
        if big.item.is_none() {
            return 0;
        }
        if vends {
            // Upstream `extractItem`: the creative drawer answers the ask
            // without lowering the stored amount.
            return count.min(limit);
        }
        let taken = big.amount.min(count).min(limit);
        big.amount -= taken;
        if big.amount == 0 && !self.locked {
            big.item = None;
        }
        taken
    }

    /// The count the container slot shows: `ceil(amount * maxStack / limit)`,
    /// clamped to `1..=maxStack`, or 0 when empty.
    pub fn view_count(&self, slot: usize, max_stack: u32) -> u32 {
        if self.is_compacting() {
            return self.view_tier(slot, max_stack);
        }
        let amount = self.amount(slot);
        if amount == 0 {
            return 0;
        }
        let max = max_stack.max(1);
        if self.vends() {
            // Upstream `getStackInSlot` answers `Integer.MAX_VALUE` for a
            // creative drawer; the view is the item's whole stack.
            return max;
        }
        let limit = self.limit(slot, max_stack).max(1);
        let scaled = (u64::from(amount) * u64::from(max)).div_ceil(u64::from(limit));
        (scaled as u32).clamp(1, max)
    }

    /// Reconciles the container slot after an external change. `observed` is
    /// the slot's stack now (`key`, count) or `None` when it is empty; the
    /// last view the drawer wrote is its current `view_count`.
    ///
    /// A take lowers the amount by the old view; a matching insert raises it
    /// by the difference. A different kind (a swap the menu should not allow)
    /// is refused and returned in `rejected`.
    pub fn sync_view(
        &mut self,
        slot: usize,
        observed: Option<(&str, u32)>,
        max_stack: u32,
    ) -> Sync {
        if self.is_compacting() {
            return self.sync_tier(slot, observed);
        }
        let view = self.view_count(slot, max_stack);
        self.sync_view_seen(slot, observed, max_stack, view)
    }

    /// [`Drawer::sync_view`] against an explicit last-rendered view. A drawer
    /// whose contents are shared by frequency has several container views of
    /// one amount; another drawer may have moved the amount since this view was
    /// drawn, so the count it last rendered is the only honest baseline - never
    /// the current amount, which would read a stale view as a phantom insert.
    pub fn sync_view_seen(
        &mut self,
        slot: usize,
        observed: Option<(&str, u32)>,
        max_stack: u32,
        view: u32,
    ) -> Sync {
        let limit = self.limit(slot, max_stack);
        let locked = self.locked;
        let creative = self.vends();
        let Some(big) = self.slots.get_mut(slot) else {
            return Sync::default();
        };
        let before = big.amount;
        if creative {
            // Upstream `extractItem` never lowers a creative drawer's amount: an
            // observed take is simply re-rendered by the next write, while a
            // matching insert above the shown view may still raise it.
            match (big.item.clone(), observed) {
                (None, None) => {}
                (None, Some((key, count))) => {
                    if locked {
                        return Sync {
                            rejected: Some((key.to_owned(), count)),
                            changed: false,
                        };
                    }
                    big.item = Some(key.to_owned());
                    big.amount = count.min(limit);
                }
                (Some(held), Some((key, count))) => {
                    if key != held {
                        return Sync {
                            rejected: Some((key.to_owned(), count)),
                            changed: false,
                        };
                    }
                    // The creative view is a full stack whatever the amount
                    // (upstream `getStackInSlot` answers MAX): a matching
                    // observed slot is neither a take nor an insert, so the
                    // amount stays. The old `amount - view + count` formula
                    // raised it whenever the amount was below the view.
                }
                (Some(_), None) => {}
            }
            return Sync {
                rejected: None,
                changed: big.amount != before,
            };
        }
        match (big.item.clone(), observed) {
            (None, None) => {}
            (None, Some((key, count))) => {
                if locked {
                    return Sync {
                        rejected: Some((key.to_owned(), count)),
                        changed: false,
                    };
                }
                big.item = Some(key.to_owned());
                big.amount = count.min(limit);
            }
            (Some(_held), None) => {
                big.amount = big.amount.saturating_sub(view);
                if big.amount == 0 && !locked {
                    big.item = None;
                }
            }
            (Some(held), Some((key, count))) => {
                if key == held {
                    let adjusted = big.amount as i64 - i64::from(view) + i64::from(count);
                    big.amount = adjusted.clamp(0, i64::from(limit)) as u32;
                    if big.amount == 0 && !locked {
                        big.item = None;
                    }
                } else {
                    // A swap: the old view left and another kind arrived. The
                    // menu's result slot makes this unreachable for players;
                    // a pipe that bypassed the same-item check gets the stack
                    // back.
                    big.amount = big.amount.saturating_sub(view);
                    if big.amount == 0 {
                        if !locked {
                            big.item = None;
                        }
                        return Sync {
                            rejected: Some((key.to_owned(), count)),
                            changed: before != 0,
                        };
                    }
                    return Sync {
                        rejected: Some((key.to_owned(), count)),
                        changed: false,
                    };
                }
            }
        }
        Sync {
            rejected: None,
            changed: big.amount != before,
        }
    }

    /// `DrawerBlock.getAnalogOutputSignal`: the average fullness over the
    /// slots, `floor(fullness * 14) + 1`, 0 when empty.
    pub fn signal(&self, max_stack: u32) -> i32 {
        if self.is_compacting() {
            return self.signal_tier();
        }
        if self.slots.is_empty() {
            return 0;
        }
        let mut fullness = 0.0f64;
        let mut has_contents = false;
        for (index, big) in self.slots.iter().enumerate() {
            if big.amount > 0 {
                has_contents = true;
                let limit = self.limit(index, max_stack).max(1);
                fullness += f64::from(big.amount.min(limit)) / f64::from(limit);
            }
        }
        if !has_contents {
            return 0;
        }
        let average = fullness / self.slots.len() as f64;
        ((average * 14.0).floor() as i32 + 1).min(15)
    }

    /// Sneak-right-click with an empty hand toggles the lock; returns the new
    /// state.
    pub fn toggle_locked(&mut self) -> bool {
        self.locked = !self.locked;
        self.locked
    }

    /// The block signal a redstone upgrade emits (upstream
    /// `EmitRedstoneBehavior.getRedstoneSignal`): the selected view slot's
    /// `floor(count*14/limit) + (count>0 ? 1 : 0)`, or `None` when the drawer
    /// carries no redstone upgrade or the slot does not exist.
    pub fn signal_upgrade(&self, max_stack: u32) -> Option<i32> {
        let slot = self.redstone?;
        if slot >= self.views() {
            return None;
        }
        let (count, limit) = if self.is_compacting() {
            (self.tier_count(slot), self.tier_limit(slot))
        } else {
            (self.amount(slot), self.limit(slot, max_stack))
        };
        if limit == 0 {
            return None;
        }
        let answer = (u64::from(count) * 14 / u64::from(limit)).min(14) as i32;
        Some(answer + i32::from(answer > 0))
    }
}

/// The compacting drawer's engine (upstream `CompactingInventoryHandler`): one
/// amount shared by a chain of tier views.
impl Drawer {
    /// A compacting drawer with `views` view slots and an unconfigured chain.
    pub fn compacting(views: usize) -> Self {
        Self {
            chain: vec![Tier::default(); views],
            ..Self::new(0)
        }
    }

    /// Whether this drawer stores through a compacting chain.
    pub fn is_compacting(&self) -> bool {
        !self.chain.is_empty()
    }

    /// The view-slot count: the chain length for a compacting drawer.
    pub fn views(&self) -> usize {
        if self.is_compacting() {
            self.chain.len()
        } else {
            self.slots.len()
        }
    }

    /// Whether the chain has any item (upstream `CompactingInventoryHandler.isSetup`).
    pub fn is_setup(&self) -> bool {
        self.chain.iter().any(|tier| tier.item.is_some())
    }

    /// Installs a built chain (one entry per view slot, ascending).
    pub fn configure(&mut self, chain: Vec<Tier>) {
        self.last_views = vec![0; chain.len()];
        self.chain = chain;
    }

    /// The drawer's capacity in its lowest unit: upstream's
    /// `64 * 9 * 9` (or `64 * 9` for a two-tier chain) times the upgrades.
    pub fn total(&self) -> u64 {
        if !self.is_compacting() {
            return 0;
        }
        let configured = self.chain.iter().filter(|tier| tier.item.is_some()).count();
        let base: u64 = if configured == 2 { 64 * 9 } else { 64 * 9 * 9 };
        base.saturating_mul(u64::from(self.upgrade_mult()))
    }

    /// How many of the slot's tier the drawer holds (upstream `amount / needed`).
    fn tier_count(&self, slot: usize) -> u32 {
        let Some(tier) = self.chain.get(slot) else {
            return 0;
        };
        if tier.item.is_none() {
            return 0;
        }
        let needed = u64::from(tier.needed.max(1));
        (self.low / needed).min(u64::from(u32::MAX)) as u32
    }

    /// The slot's tier limit (upstream `total / needed`, capped like an `int`).
    fn tier_limit(&self, slot: usize) -> u32 {
        let Some(tier) = self.chain.get(slot) else {
            return 0;
        };
        let needed = u64::from(tier.needed.max(1));
        (self.total() / needed).min(u64::from(MAX_LIMIT)) as u32
    }

    /// Inserts `count` of `key` into tier `slot`; returns the items accepted
    /// (the whole count when a void upgrade discards the overflow).
    fn insert_tier(&mut self, slot: usize, key: &str, count: u32) -> u32 {
        let Some(tier) = self.chain.get(slot) else {
            return 0;
        };
        // Upstream `CompactingStackItemHandler.insertItem`: a creative drawer
        // discards a stack of a kind it already stores.
        if self.creative
            && self
                .chain
                .iter()
                .any(|tier| tier.item.as_deref() == Some(key))
        {
            return count;
        }
        if tier.item.as_deref() != Some(key) {
            return 0;
        }
        let needed = u64::from(tier.needed.max(1));
        let limit = u64::from(self.tier_limit(slot));
        let room = limit.saturating_mul(needed).saturating_sub(self.low);
        let want = u64::from(count).saturating_mul(needed);
        let inserted = room.min(want) / needed * needed;
        self.low = (self.low + inserted).min(self.total());
        if self.void {
            // Upstream's CompactingStackItemHandler also answers EMPTY when
            // `isVoid()`, whatever part of the stack fit.
            return count;
        }
        (inserted / needed) as u32
    }

    /// Takes up to `count` items out of tier `slot`.
    fn extract_tier(&mut self, slot: usize, count: u32) -> u32 {
        let Some(tier) = self.chain.get(slot) else {
            return 0;
        };
        if tier.item.is_none() || count == 0 {
            return 0;
        }
        let needed = u64::from(tier.needed.max(1));
        let ask = u64::from(count).min(u64::from(self.tier_limit(slot)));
        if self.creative {
            // Upstream `CompactingInventoryHandler.extractItem` skips the
            // amount change when `isCreative()`.
            return ask as u32;
        }
        let units = needed.saturating_mul(ask);
        if units >= self.low {
            let out = (self.low / needed) as u32;
            self.low -= u64::from(out).saturating_mul(needed);
            out
        } else {
            self.low -= units;
            ask as u32
        }
    }

    /// The container count of tier `slot`, capped at one stack.
    fn view_tier(&self, slot: usize, max_stack: u32) -> u32 {
        let count = u64::from(self.tier_count(slot));
        if count == 0 {
            return 0;
        }
        count.min(u64::from(max_stack.max(1))) as u32
    }

    /// Reconciles one tier view against what the container holds now: the
    /// change in units is the shown-count delta times the tier's factor.
    fn sync_tier(&mut self, slot: usize, observed: Option<(&str, u32)>) -> Sync {
        let Some(tier) = self.chain.get(slot) else {
            return Sync::default();
        };
        let needed = i64::from(tier.needed.max(1));
        let shown = i64::from(self.last_views.get(slot).copied().unwrap_or(0));
        let before = self.low;
        let Some(item) = tier.item.as_deref() else {
            return match observed {
                Some((key, count)) => Sync {
                    rejected: Some((key.to_owned(), count)),
                    changed: false,
                },
                None => Sync::default(),
            };
        };
        let delta = match observed {
            Some((key, count)) if key == item => i64::from(count) - shown,
            Some((key, count)) => {
                return Sync {
                    rejected: Some((key.to_owned(), count)),
                    changed: false,
                };
            }
            None => -shown,
        };
        if self.creative {
            // Upstream `CompactingInventoryHandler.extractItem` never lowers a
            // creative drawer's shared amount.
            return Sync {
                rejected: None,
                changed: false,
            };
        }
        let units = delta.saturating_mul(needed);
        let total = self.total().min(i64::MAX as u64) as i64;
        self.low = (self.low as i64 + units).clamp(0, total) as u64;
        Sync {
            rejected: None,
            changed: self.low != before,
        }
    }

    /// The comparator answer from the shared amount's share of the total.
    fn signal_tier(&self) -> i32 {
        if self.low == 0 {
            return 0;
        }
        let total = self.total().max(1);
        let fullness = self.low as f64 / total as f64;
        ((fullness * 14.0).floor() as i32 + 1).min(15)
    }
}

/// One linked drawer as the controller aggregates it: the stored amount and the
/// item's own stack size of each of its view slots, in slot order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkedDrawer {
    pub amounts: Vec<u32>,
    pub max_stacks: Vec<u32>,
}

/// One slot of the controller menu: the linked drawer's view slot it mirrors,
/// the amount behind it and the count the slot shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerEntry {
    /// The index into the linked drawers, in link order.
    pub drawer: usize,
    /// The drawer's view slot.
    pub slot: usize,
    /// The true amount stored there.
    pub amount: u32,
    /// The count the menu slot shows: the amount, at most one stack.
    pub view: u32,
}

/// How many entries the controller menu has (its container slots).
pub const CONTROLLER_ENTRIES: usize = 16;

/// Flattens the linked drawers' view slots into the controller's entries, in
/// link order then slot order, at most `capacity` of them.
///
/// Every view slot keeps its index whether or not it holds anything: a take
/// names the slot it came from, so the list must not shift under it when a
/// drawer empties.
#[must_use]
pub fn controller_entries(drawers: &[LinkedDrawer], capacity: usize) -> Vec<ControllerEntry> {
    let mut entries = Vec::with_capacity(capacity.min(CONTROLLER_ENTRIES));
    for (drawer_index, drawer) in drawers.iter().enumerate() {
        for (slot, &amount) in drawer.amounts.iter().enumerate() {
            if entries.len() == capacity {
                return entries;
            }
            let max_stack = drawer.max_stacks.get(slot).copied().unwrap_or(64).max(1);
            entries.push(ControllerEntry {
                drawer: drawer_index,
                slot,
                amount,
                view: amount.min(max_stack),
            });
        }
    }
    entries
}

/// The true amount the controller aggregates, over every entry.
#[must_use]
pub fn controller_total(entries: &[ControllerEntry]) -> u64 {
    entries.iter().map(|entry| u64::from(entry.amount)).sum()
}

/// One take the controller menu saw since its last render: the entry slot and
/// how many left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryTake {
    pub index: usize,
    pub count: u32,
}

/// The takes that happened since the last render: for each entry, what its slot
/// showed (`last`) against what it shows now (`observed`, `None` when it
/// emptied). A slot that grew or did not move is no take.
#[must_use]
pub fn take_deltas(last: &[u32], observed: &[Option<u32>]) -> Vec<EntryTake> {
    last.iter()
        .zip(observed)
        .enumerate()
        .filter_map(|(index, (&last, observed))| {
            let count = last.saturating_sub(observed.unwrap_or(0));
            (count > 0).then_some(EntryTake { index, count })
        })
        .collect()
}

/// The controller's linking range in blocks before any storage upgrade
/// (upstream `FunctionalStorageConfig.DRAWER_CONTROLLER_LINKING_RANGE`).
pub const CONTROLLER_BASE_RANGE: i64 = 8;

/// What upstream divides a storage upgrade's level by to get its range factor
/// (`FunctionalStorageConfig.RANGE_DIVISOR`).
pub const RANGE_DIVISOR: u32 = 4;

/// The controller's linking range: the base times every storage upgrade's range
/// factor (`level / RANGE_DIVISOR`), at the Java `int` cap the range is held in
/// upstream.
///
/// Upstream computes it as a float multiplier on the controller tile
/// (`getStorageMultiplier`); the factors are exact small integers (copper 2,
/// gold 4, diamond 6, netherite 8), so integer arithmetic gives the same range.
#[must_use]
pub fn controller_range(upgrade_mults: &[u32]) -> i64 {
    let range = upgrade_mults
        .iter()
        .fold(CONTROLLER_BASE_RANGE, |range, mult| {
            let factor = i64::from((*mult / RANGE_DIVISOR).max(1));
            range.saturating_mul(factor)
        });
    range.min(i64::from(i32::MAX))
}

/// Whether `target` is within `range` blocks of `controller` on every axis:
/// upstream checks `new AABB(controllerPos).inflate(range).contains(Vec3.atCenterOf(target))`.
#[must_use]
pub fn within_range(controller: [i32; 3], target: [i32; 3], range: i64) -> bool {
    (0..3).all(|axis| (i64::from(target[axis]) - i64::from(controller[axis])).abs() <= range)
}

/// One tank of a linked fluid drawer as the controller's fluid handler exposes
/// it (upstream `ControllerFluidHandler`'s `HandlerTankSelector`): which drawer
/// and tank it is, what it holds and the tank's capacity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerFluidEntry {
    /// The index into the linked fluid drawers, in link order.
    pub drawer: usize,
    /// The drawer's tank.
    pub tank: usize,
    /// The fluid it holds, if any.
    pub fluid: Option<String>,
    /// The millibuckets held.
    pub amount: u32,
    /// The tank's capacity in millibuckets.
    pub capacity: u32,
}

/// Flattens the linked fluid drawers' tanks into the controller's fluid handler
/// entries, in link order then tank order: upstream `ControllerFluidHandler`
/// keeps one `HandlerTankSelector` per tank of every connected fluid drawer.
#[must_use]
pub fn controller_fluid_entries(drawers: &[FluidDrawer]) -> Vec<ControllerFluidEntry> {
    let mut entries = Vec::new();
    for (drawer, fluid) in drawers.iter().enumerate() {
        for (tank, slot) in fluid.tanks.iter().enumerate() {
            entries.push(ControllerFluidEntry {
                drawer,
                tank,
                fluid: slot.fluid.clone(),
                amount: slot.amount,
                capacity: fluid.capacity,
            });
        }
    }
    entries
}

/// The millibuckets the controller aggregates over every fluid entry.
#[must_use]
pub fn controller_fluid_total(entries: &[ControllerFluidEntry]) -> u64 {
    entries.iter().map(|entry| u64::from(entry.amount)).sum()
}

/// The entries a fill of a fluid tries, in upstream `ControllerFluidHandler.fill`'s
/// order: every tank that already `holds` it first, then every empty tank, each
/// pass in entry order, and only tanks with room. `holds` answers, by entry
/// index, whether that tank's fluid is the filled one (the glue compares it
/// component-aware).
#[must_use]
pub fn fill_order(entries: &[ControllerFluidEntry], holds: impl Fn(usize) -> bool) -> Vec<usize> {
    let matching = entries
        .iter()
        .enumerate()
        .filter(|(index, entry)| holds(*index) && entry.amount < entry.capacity);
    let empty = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.fluid.is_none() && entry.capacity > 0);
    matching.chain(empty).map(|(index, _)| index).collect()
}

/// The entry a drain with no fluid named takes from (upstream
/// `ControllerFluidHandler.drain(int)`): the first non-empty tank.
#[must_use]
pub fn drain_target(entries: &[ControllerFluidEntry]) -> Option<usize> {
    entries.iter().position(|entry| entry.amount > 0)
}

/// The controller's fluid readout: one `mB fluid` chunk per non-empty tank, in
/// entry order, joined by commas; empty when the controller holds no fluid.
#[must_use]
pub fn controller_fluid_text(entries: &[ControllerFluidEntry]) -> String {
    let chunks: Vec<String> = entries
        .iter()
        .filter(|entry| entry.amount > 0)
        .map(|entry| {
            let fluid = entry.fluid.as_deref().unwrap_or("empty");
            format!("{} mB {fluid}", entry.amount)
        })
        .collect();
    chunks.join(", ")
}

// ---------------------------------------------------------------------------
// The armory cabinet
// ---------------------------------------------------------------------------

/// The armory cabinet (`functionalstorage:armory_cabinet`): a wall of
/// single-item slots, each holding one certified stack (upstream
/// `ArmoryCabinetInventoryHandler`).
pub const ARMORY_BLOCK: &str = "functionalstorage:armory_cabinet";

/// The armory cabinet's carried slots: upstream's visible 8x4 window.
///
/// Upstream keeps `FunctionalStorageConfig.ARMORY_CABINET_SIZE` (4096) slots
/// behind an 8x4 window with a scrollbar and a search box
/// (`ArmoryCabinetMenu`). The pin's mod menu shows every container slot and a
/// native screen has no scrollbar or text box widgets, so the port carries
/// the window itself: the same 8x4 shape, every slot visible.
pub const ARMORY_SLOTS: usize = 32;

/// What the game says about a stack the armory's filter judges: the facts
/// upstream `ArmoryCabinetInventoryHandler.isCertifiedStack` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmoryFacts {
    /// The item's max stack size (`Item.getDefaultMaxStackSize`).
    pub max_stack: u32,
    /// In the `functionalstorage:armory_cabinet_insertable` tag.
    pub insertable: bool,
    /// Has a max damage (`isDamageableItem`).
    pub damageable: bool,
    /// Has an enchantable component (`isEnchantable`).
    pub enchantable: bool,
    /// Has a jukebox playable component.
    pub jukebox: bool,
    /// Equippable on an animal (`AnimalArmorItem`).
    pub animal_armor: bool,
    /// The enchanted book item.
    pub enchanted_book: bool,
    /// Holds an item handler of its own (a shulker box, a bundle).
    pub holds_items: bool,
}

/// Whether the armory cabinet may store a stack with these facts (upstream
/// `isCertifiedStack`, in its order): a stack that holds items is refused,
/// the insertable tag accepts, and otherwise only a single-count gear item.
#[must_use]
pub fn certified(facts: ArmoryFacts) -> bool {
    if facts.holds_items {
        return false;
    }
    if facts.insertable {
        return true;
    }
    facts.max_stack <= 1
        && (facts.damageable
            || facts.enchantable
            || facts.jukebox
            || facts.animal_armor
            || facts.enchanted_book)
}

/// Whether armory slot `occupied` accepts a stack with these facts: the slot
/// must be empty and the stack certified (upstream `isValid`).
#[must_use]
pub fn armory_accepts(occupied: bool, facts: ArmoryFacts) -> bool {
    !occupied && certified(facts)
}

/// What the armory tick leaves in a slot holding `count` of a stack, and how
/// many it hands back: one certified item stays (upstream's handler stores
/// `copyWithCount(1)` and returns the rest), anything else leaves whole.
#[must_use]
pub fn slot_keep(count: u32, keeps: bool) -> (u32, u32) {
    if keeps {
        (count.min(1), count.saturating_sub(1))
    } else {
        (0, count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawer() -> Drawer {
        Drawer::new(1)
    }

    #[test]
    fn a_1x1_drawer_holds_2048_of_a_64_stack_item() {
        assert_eq!(capacity(64), 2048);
        assert_eq!(capacity(16), 512);
        assert_eq!(capacity(1), 32);
        assert_eq!(drawer().limit(0, 64), 2048);
        assert_eq!(drawer().limit(1, 64), 0);
    }

    #[test]
    fn a_1x2_drawer_holds_two_kinds_at_1024_each() {
        // Upstream X_2: two slots, base 16 -> 1024 of a 64-stack item per slot.
        let mut d = Drawer::sized(2, 16);
        assert_eq!(d.limit(0, 64), 1024);
        assert_eq!(d.limit(1, 64), 1024);
        assert_eq!(d.limit(1, 16), 256);
        assert_eq!(d.insert(0, "minecraft:stone", 2000, 64), 1024);
        assert_eq!(d.insert(1, "minecraft:dirt", 10, 64), 10);
        assert_eq!(
            d.insert(0, "minecraft:dirt", 1, 64),
            0,
            "slot 0 keeps its kind"
        );
        assert_eq!(
            d.insert(1, "minecraft:stone", 1, 64),
            0,
            "slot 1 keeps its kind"
        );
        assert_eq!(d.amount(0), 1024);
        assert_eq!(d.amount(1), 10);
        // Upgrades multiply per-slot limits on a 1x2 too.
        assert!(d.insert_upgrade(8));
        assert_eq!(d.limit(1, 64), 8192);
    }

    #[test]
    fn the_1x2_blocks_are_recognised_by_shape() {
        assert_eq!(DRAWER2_BLOCKS.len(), 10);
        assert!(is_drawer2("functionalstorage:oak_2"));
        assert!(is_drawer2("functionalstorage:cherry_2"));
        assert!(!is_drawer2("functionalstorage:oak_1"));
        assert!(is_drawer("functionalstorage:oak_2"), "a 1x2 is a drawer");
        assert!(
            is_drawer("functionalstorage:oak_4"),
            "the 2x2s are drawers too"
        );
        assert!(is_drawer("functionalstorage:oak_1"));
        assert_eq!(drawer_shape("functionalstorage:oak_2"), (2, 16));
        assert_eq!(drawer_shape("functionalstorage:oak_1"), (1, 32));
        assert_eq!(drawer_shape("minecraft:barrel"), (1, 32));
    }

    #[test]
    fn a_2x2_drawer_holds_four_kinds_at_512_each() {
        // Upstream X_4: four slots, base 8 -> 512 of a 64-stack item per slot.
        assert_eq!(drawer_shape("functionalstorage:oak_4"), (4, 8));
        let mut d = Drawer::sized(4, 8);
        assert_eq!(d.limit(0, 64), 512);
        assert_eq!(d.limit(3, 64), 512);
        assert_eq!(d.limit(3, 16), 128);
        assert_eq!(d.insert(0, "minecraft:stone", 600, 64), 512);
        assert_eq!(d.insert(1, "minecraft:dirt", 5, 64), 5);
        assert_eq!(d.insert(2, "minecraft:cobblestone", 3, 64), 3);
        assert_eq!(d.insert(3, "minecraft:sand", 1, 64), 1);
        assert_eq!(
            d.insert(2, "minecraft:stone", 1, 64),
            0,
            "slot 2 keeps its kind"
        );
        assert_eq!(d.amount(3), 1);
    }

    #[test]
    fn the_2x2_blocks_are_recognised_by_shape() {
        assert_eq!(DRAWER4_BLOCKS.len(), 10);
        assert!(is_drawer4("functionalstorage:oak_4"));
        assert!(!is_drawer4("functionalstorage:oak_2"));
        assert!(is_drawer("functionalstorage:oak_4"), "a 2x2 is a drawer");
        assert_eq!(drawer_shape("functionalstorage:cherry_4"), (4, 8));
        assert_eq!(drawer_shape("functionalstorage:oak_2"), (2, 16));
    }

    #[test]
    fn the_first_item_kinds_the_drawer_and_others_are_refused() {
        let mut d = drawer();
        assert_eq!(d.insert(0, "minecraft:stone", 100, 64), 100);
        assert_eq!(d.insert(0, "minecraft:dirt", 10, 64), 0);
        assert_eq!(d.insert(0, "minecraft:stone", 10, 64), 10);
        assert_eq!(d.amount(0), 110);
        assert_eq!(d.item(0), Some("minecraft:stone"));
    }

    #[test]
    fn a_copper_upgrade_multiplies_the_capacity_by_eight() {
        // Upstream copper factor 8 over the 2048 base (64-stack), 512 base (16-stack).
        let mut d = drawer();
        assert!(d.insert_upgrade(8), "a first upgrade must install");
        assert_eq!(d.limit(0, 64), 16384);
        assert_eq!(d.limit(0, 16), 4096);
        assert_eq!(d.limit(0, 1), 256);
    }

    #[test]
    fn two_copper_upgrades_stack_multiplicatively() {
        // Upstream: the per-slot factors multiply — two coppers are x64.
        let mut d = drawer();
        assert!(d.insert_upgrade(8));
        assert!(
            d.insert_upgrade(8),
            "a second copper stacks in its own slot"
        );
        assert_eq!(d.limit(0, 64), 131072);
        assert!(d.insert_upgrade(16), "gold stacks on top");
        assert_eq!(d.limit(0, 64), 2097152);
    }

    #[test]
    fn the_upgrade_slots_are_capped_at_four() {
        let mut d = drawer();
        for _ in 0..UPGRADE_SLOTS {
            assert!(d.insert_upgrade(8));
        }
        assert!(!d.insert_upgrade(8), "a fifth upgrade has no slot");
        assert_eq!(d.upgrade_mult(), 4096);
    }

    #[test]
    fn removing_an_upgrade_returns_it_and_lowers_the_capacity() {
        let mut d = drawer();
        assert!(d.insert_upgrade(8));
        assert!(d.insert_upgrade(16));
        assert_eq!(d.limit(0, 64), 262144);
        assert_eq!(d.remove_upgrade(0), Some(8), "the copper comes back out");
        assert_eq!(d.limit(0, 64), 32768);
        assert_eq!(d.remove_upgrade(9), None, "no such slot");
        assert_eq!(d.remove_upgrade(0), Some(16));
        assert_eq!(d.limit(0, 64), 2048, "bare again");
        assert_eq!(d.remove_upgrade(0), None, "nothing left to remove");
    }

    #[test]
    fn insertion_is_capped_by_the_upgraded_limit() {
        let mut d = drawer();
        assert!(d.insert_upgrade(24), "diamond installs");
        assert_eq!(d.insert(0, "minecraft:stone", 60000, 64), 49152);
        assert_eq!(d.insert(0, "minecraft:stone", 1, 64), 0);
        assert_eq!(d.amount(0), 49152);
    }

    #[test]
    fn the_storage_upgrade_tiers_are_upstreams_multipliers() {
        // FunctionalStorageConfig level factors; anything else carries none.
        assert_eq!(
            storage_upgrade_mult("functionalstorage:copper_upgrade"),
            Some(8)
        );
        assert_eq!(
            storage_upgrade_mult("functionalstorage:gold_upgrade"),
            Some(16)
        );
        assert_eq!(
            storage_upgrade_mult("functionalstorage:diamond_upgrade"),
            Some(24)
        );
        assert_eq!(
            storage_upgrade_mult("functionalstorage:netherite_upgrade"),
            Some(32)
        );
        assert_eq!(storage_upgrade_mult("functionalstorage:oak_1"), None);
        assert_eq!(storage_upgrade_mult("minecraft:stone"), None);
        assert_eq!(storage_upgrade_mult("functionalstorage:void_upgrade"), None);
    }

    #[test]
    fn insertion_is_capped_by_the_limit_and_returns_the_rest() {
        let mut d = drawer();
        assert_eq!(d.insert(0, "minecraft:stone", 3000, 64), 2048);
        assert_eq!(d.insert(0, "minecraft:stone", 1, 64), 0);
        assert_eq!(d.amount(0), 2048);
        // A 16-stack item has a quarter of the capacity.
        let mut d = drawer();
        assert_eq!(d.insert(0, "minecraft:snowball", 600, 16), 512);
    }

    #[test]
    fn a_locked_empty_drawer_refuses_new_items_but_a_locked_full_one_keeps_its_kind() {
        let mut d = drawer();
        d.toggle_locked();
        assert!(d.locked);
        assert_eq!(d.insert(0, "minecraft:stone", 5, 64), 0);
        d.toggle_locked();
        assert_eq!(d.insert(0, "minecraft:stone", 5, 64), 5);
        d.toggle_locked();
        assert_eq!(d.insert(0, "minecraft:stone", 5, 64), 5);
        assert_eq!(d.insert(0, "minecraft:dirt", 5, 64), 0);
        assert_eq!(d.amount(0), 10);
    }

    #[test]
    fn extraction_takes_what_is_asked_and_clears_the_kind_at_zero() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 10, 64);
        assert_eq!(d.extract(0, 4, 64), 4);
        assert_eq!(d.amount(0), 6);
        assert_eq!(d.extract(0, 64, 64), 6);
        assert_eq!(d.amount(0), 0);
        assert_eq!(d.item(0), None);
        assert_eq!(d.extract(0, 1, 64), 0);
    }

    #[test]
    fn a_locked_drawer_keeps_its_kind_when_it_is_emptied() {
        // Upstream `BigInventoryHandler.extractItem` clears the stored stack only when the drawer is
        // unlocked (`if (!isLocked()) bigStack.setStack(EMPTY)`), so a locked drawer still shows its
        // item at zero and still refuses another kind.
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 3, 64);
        d.toggle_locked();
        assert_eq!(d.extract(0, 8, 64), 3);
        assert_eq!(d.amount(0), 0);
        assert_eq!(
            d.item(0),
            Some("minecraft:stone"),
            "a locked drawer keeps its kind"
        );
        assert_eq!(
            d.insert(0, "minecraft:dirt", 1, 64),
            0,
            "another kind is still refused"
        );
        assert_eq!(
            d.insert(0, "minecraft:stone", 5, 64),
            5,
            "its own kind comes back"
        );
    }

    #[test]
    fn a_locked_drawer_keeps_its_kind_when_the_view_empties_it() {
        // The container path (a hopper or the menu taking the last item) applies the same rule.
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 1, 64);
        d.toggle_locked();
        let sync = d.sync_view(0, None, 64);
        assert!(sync.changed);
        assert_eq!(sync.rejected, None);
        assert_eq!(d.amount(0), 0);
        assert_eq!(d.item(0), Some("minecraft:stone"));
    }

    #[test]
    fn the_view_slot_shows_a_proportional_count_at_most_a_stack() {
        let mut d = drawer();
        assert_eq!(d.view_count(0, 64), 0);
        d.insert(0, "minecraft:stone", 1, 64);
        assert_eq!(d.view_count(0, 64), 1);
        d.insert(0, "minecraft:stone", 1023, 64); // 1024/2048
        assert_eq!(d.view_count(0, 64), 32);
        d.insert(0, "minecraft:stone", 1024, 64); // full
        assert_eq!(d.view_count(0, 64), 64);
        let mut d = drawer();
        d.insert(0, "minecraft:snowball", 256, 16); // half of 512
        assert_eq!(d.view_count(0, 16), 8);
    }

    #[test]
    fn a_take_through_the_view_lowers_the_true_amount() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 100, 64);
        let view = d.view_count(0, 64); // ceil(100*64/2048) = 4
        assert_eq!(view, 4);
        let sync = d.sync_view(0, None, 64);
        assert!(sync.changed);
        assert_eq!(sync.rejected, None);
        assert_eq!(d.amount(0), 96);
    }

    #[test]
    fn a_matching_insert_through_the_view_raises_the_amount_by_the_delta() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 100, 64); // view 4
        let sync = d.sync_view(0, Some(("minecraft:stone", 10)), 64);
        assert!(sync.changed);
        assert_eq!(d.amount(0), 106);
    }

    #[test]
    fn a_hopper_take_of_one_from_a_large_drawer_lowers_it_by_one() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 2000, 64); // view 63
        let sync = d.sync_view(0, Some(("minecraft:stone", 62)), 64);
        assert_eq!(sync.rejected, None);
        assert_eq!(d.amount(0), 1999);
    }

    #[test]
    fn an_empty_slot_adopts_the_first_hopper_item() {
        let mut d = drawer();
        let sync = d.sync_view(0, Some(("minecraft:dirt", 7)), 64);
        assert_eq!(sync.rejected, None);
        assert_eq!(d.item(0), Some("minecraft:dirt"));
        assert_eq!(d.amount(0), 7);
    }

    #[test]
    fn a_locked_empty_drawer_hands_a_hopper_item_back() {
        let mut d = drawer();
        d.toggle_locked();
        let sync = d.sync_view(0, Some(("minecraft:dirt", 7)), 64);
        assert_eq!(sync.rejected, Some(("minecraft:dirt".to_owned(), 7)));
        assert_eq!(d.amount(0), 0);
        assert_eq!(d.item(0), None);
    }

    #[test]
    fn a_swap_keeps_the_bulk_and_hands_the_other_kind_back() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 100, 64); // view 4
        let sync = d.sync_view(0, Some(("minecraft:dirt", 3)), 64);
        assert_eq!(sync.rejected, Some(("minecraft:dirt".to_owned(), 3)));
        assert_eq!(d.item(0), Some("minecraft:stone"));
        assert_eq!(d.amount(0), 96);
    }

    #[test]
    fn the_comparator_signal_follows_fullness() {
        let mut d = drawer();
        assert_eq!(d.signal(64), 0);
        d.insert(0, "minecraft:stone", 1, 64);
        assert_eq!(d.signal(64), 1);
        d.insert(0, "minecraft:stone", 1023, 64); // half
        assert_eq!(d.signal(64), 8);
        d.insert(0, "minecraft:stone", 1024, 64); // full
        assert_eq!(d.signal(64), 15);
    }

    #[test]
    fn the_lock_toggles() {
        let mut d = drawer();
        assert!(!d.locked);
        assert!(d.toggle_locked());
        assert!(!d.toggle_locked());
    }

    #[test]
    fn a_take_is_not_undone_by_the_same_ticks_view_sync() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 64, 64);
        // The view the slot held before our own take.
        let old_view = d.view_count(0, 64);
        assert_eq!(old_view, 2);
        // 1. the external sync runs first.
        let sync = d.sync_view(0, Some(("minecraft:stone", old_view)), 64);
        assert_eq!(sync.rejected, None);
        // 2. the queued take decrements exactly once.
        assert_eq!(d.extract(0, 1, 64), 1);
        assert_eq!(d.amount(0), 63);
        // 3. the next tick's fresh view does not restore the old amount.
        let next_view = d.view_count(0, 64);
        let sync = d.sync_view(0, Some(("minecraft:stone", next_view)), 64);
        assert!(!sync.changed);
        assert_eq!(d.amount(0), 63);
    }

    #[test]
    fn taking_the_last_item_leaves_the_slot_empty() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 1, 64);
        assert_eq!(d.view_count(0, 64), 1);
        assert_eq!(d.extract(0, 1, 64), 1);
        assert_eq!(d.amount(0), 0);
        assert_eq!(d.item(0), None);
        assert_eq!(d.view_count(0, 64), 0);
        let sync = d.sync_view(0, None, 64);
        assert!(!sync.changed);
        assert_eq!(d.amount(0), 0);
    }

    #[test]
    fn a_take_of_a_stack_keeps_the_true_amount() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 100, 64);
        assert_eq!(d.extract(0, 64, 64), 64);
        assert_eq!(d.amount(0), 36);
        d.insert(0, "minecraft:stone", 64, 64);
        assert_eq!(d.amount(0), 100);
        assert_eq!(d.extract(0, 64, 64), 64);
        assert_eq!(d.amount(0), 36);
    }

    #[test]
    fn every_carried_block_is_a_drawer() {
        assert!(is_drawer("functionalstorage:oak_1"));
        assert!(is_drawer("functionalstorage:cherry_1"));
        assert!(
            is_drawer("functionalstorage:oak_2"),
            "the 1x2s are drawers too"
        );
        assert!(!is_drawer("minecraft:barrel"));
        assert_eq!(DRAWER_BLOCKS.len(), 10);
    }

    // The compacting drawer (upstream `CompactingInventoryHandler` +
    // `CompactingUtil`): one amount shared by a chain of tier views.

    fn iron_chain() -> Drawer {
        let mut d = Drawer::compacting(3);
        d.configure(vec![
            Tier {
                item: Some("minecraft:iron_nugget".into()),
                needed: 1,
            },
            Tier {
                item: Some("minecraft:iron_ingot".into()),
                needed: 9,
            },
            Tier {
                item: Some("minecraft:iron_block".into()),
                needed: 81,
            },
        ]);
        d
    }

    #[test]
    fn the_compacting_block_is_a_drawer() {
        assert!(is_compacting("functionalstorage:compacting_drawer"));
        assert!(is_drawer("functionalstorage:compacting_drawer"));
        assert!(!is_compacting("functionalstorage:oak_1"));
        assert!(!is_compacting("minecraft:barrel"));
    }

    #[test]
    fn a_simple_compacting_drawer_has_two_tier_views() {
        // Upstream `SimpleCompactingDrawerTile` wraps `CompactingInventoryHandler(2)`
        // while the compacting drawer's handler has three slots.
        assert!(is_simple_compacting(
            "functionalstorage:simple_compacting_drawer"
        ));
        assert!(is_compacting("functionalstorage:simple_compacting_drawer"));
        assert!(is_drawer("functionalstorage:simple_compacting_drawer"));
        assert_eq!(
            compacting_views("functionalstorage:simple_compacting_drawer"),
            2,
            "two tier views"
        );
        assert_eq!(compacting_views("functionalstorage:compacting_drawer"), 3);
        assert!(!is_simple_compacting("functionalstorage:compacting_drawer"));
        assert!(!is_simple_compacting("functionalstorage:oak_1"));
    }

    #[test]
    fn a_two_tier_compacting_chain_holds_576_lowest_units() {
        // Upstream `CompactingInventoryHandler.getTotalAmount`: `64 * 9` when the
        // chain is configured with exactly two tiers (a simple drawer's maximum).
        let mut d = Drawer::compacting(compacting_views(
            "functionalstorage:simple_compacting_drawer",
        ));
        assert_eq!(d.views(), 2, "the simple drawer has two view slots");
        d.configure(vec![
            Tier {
                item: Some("minecraft:packed_ice".into()),
                needed: 1,
            },
            Tier {
                item: Some("minecraft:blue_ice".into()),
                needed: 9,
            },
        ]);
        assert_eq!(d.total(), 576, "64 blue ice of 9 packed ice each");
        assert_eq!(d.limit(0, 64), 576);
        assert_eq!(d.limit(1, 64), 64);
        assert_eq!(d.insert(0, "minecraft:packed_ice", 9, 64), 9);
        assert_eq!(d.amount(0), 9);
        assert_eq!(d.amount(1), 1, "nine packed ice are one blue ice");
        assert_eq!(d.insert(0, "minecraft:packed_ice", 9, 64), 9);
        assert_eq!(d.amount(1), 2);
        assert_eq!(d.extract(1, 1, 64), 1, "the upper view gives one blue ice");
        assert_eq!(d.amount(0), 9, "back to nine packed ice");
        assert_eq!(d.amount(1), 1);
    }

    #[test]
    fn a_compacting_chain_builds_from_upper_and_lower_edges() {
        let mut upper = |item: &str| match item {
            "minecraft:iron_ingot" => Some(("minecraft:iron_block".to_owned(), 9)),
            "minecraft:melon_slice" => Some(("minecraft:melon".to_owned(), 9)),
            _ => None,
        };
        let mut lower = |item: &str| match item {
            "minecraft:iron_ingot" => Some(("minecraft:iron_nugget".to_owned(), 9)),
            _ => None,
        };
        assert_eq!(
            chain_from_edges("minecraft:iron_ingot", 3, &mut upper, &mut lower),
            vec![
                Tier {
                    item: Some("minecraft:iron_nugget".into()),
                    needed: 1,
                },
                Tier {
                    item: Some("minecraft:iron_ingot".into()),
                    needed: 9,
                },
                Tier {
                    item: Some("minecraft:iron_block".into()),
                    needed: 81,
                },
            ]
        );
    }

    #[test]
    fn a_chain_that_stops_at_one_tier_is_padded_with_empty_fronts() {
        let mut upper = |_: &str| None;
        let mut lower = |_: &str| None;
        let chain = chain_from_edges("minecraft:stick", 3, &mut upper, &mut lower);
        assert_eq!(chain.len(), 3);
        assert_eq!(
            chain[2],
            Tier {
                item: Some("minecraft:stick".into()),
                needed: 1,
            }
        );
        assert_eq!(chain[0].item, None);
        assert_eq!(chain[1].item, None);
    }

    #[test]
    fn a_compacting_drawer_converts_nine_ingots_into_one_block() {
        let mut d = iron_chain();
        assert_eq!(d.total(), 5184, "64 blocks of the top tier");
        assert_eq!(d.limit(2, 64), 64);
        assert_eq!(d.insert(1, "minecraft:iron_ingot", 9, 64), 9);
        assert_eq!(d.amount(2), 1, "nine ingots are one block");
        assert_eq!(d.amount(1), 9);
        assert_eq!(d.amount(0), 81);
        assert_eq!(
            d.extract(1, 9, 64),
            9,
            "the reverse withdrawal gives nine ingots"
        );
        assert_eq!(d.low, 0);
    }

    #[test]
    fn a_compacting_drawer_caps_at_its_total() {
        let mut d = iron_chain();
        assert_eq!(d.insert(1, "minecraft:iron_ingot", 10_000, 64), 576);
        assert_eq!(d.amount(2), 64);
        assert_eq!(d.insert(2, "minecraft:iron_block", 1, 64), 0);
    }

    #[test]
    fn an_upgrade_multiplies_the_compacting_capacity() {
        let mut d = iron_chain();
        assert!(d.insert_upgrade(8));
        assert_eq!(d.total(), 5184 * 8);
        assert_eq!(d.limit(2, 64), 512);
    }

    #[test]
    fn the_compacting_views_never_exceed_a_stack() {
        let mut d = iron_chain();
        d.insert(1, "minecraft:iron_ingot", 9, 64); // 81 nuggets
        assert_eq!(
            d.view_count(0, 64),
            64,
            "81 nuggets render as one capped stack"
        );
        assert_eq!(d.view_count(1, 64), 9);
        assert_eq!(d.view_count(2, 64), 1);
        assert_eq!(d.view_count(2, 16), 1);
        assert_eq!(d.view_count(2, 1), 1);
    }

    #[test]
    fn a_compacting_view_take_lowers_the_shared_amount() {
        let mut d = iron_chain();
        d.insert(1, "minecraft:iron_ingot", 9, 64);
        // What the container was last written with.
        d.last_views = vec![64, 9, 1];
        // A hopper takes one nugget from the first view.
        let sync = d.sync_view(0, Some(("minecraft:iron_nugget", 63)), 64);
        assert_eq!(sync.rejected, None);
        assert!(sync.changed);
        assert_eq!(d.low, 80);
        // The other views did not move: their observed counts still match what was shown.
        let sync = d.sync_view(1, Some(("minecraft:iron_ingot", 9)), 64);
        assert!(!sync.changed);
        assert_eq!(d.low, 80);
    }

    #[test]
    fn a_stick_in_a_compacting_drawer_does_not_convert() {
        let mut d = Drawer::compacting(3);
        let mut upper = |_: &str| None;
        let mut lower = |_: &str| None;
        d.configure(chain_from_edges(
            "minecraft:stick",
            3,
            &mut upper,
            &mut lower,
        ));
        assert_eq!(d.insert(2, "minecraft:stick", 9, 64), 9);
        assert_eq!(d.amount(2), 9);
        assert_eq!(d.amount(1), 0, "a stick has no compacting tier above it");
        assert_eq!(d.amount(0), 0);
    }

    #[test]
    fn a_compacting_drawers_signal_follows_its_fullness() {
        let mut d = iron_chain();
        assert_eq!(d.signal(64), 0);
        d.insert(1, "minecraft:iron_ingot", 9, 64); // 81 of 5184
        assert_eq!(d.signal(64), 1);
        d.insert(1, "minecraft:iron_ingot", 567, 64); // full
        assert_eq!(d.signal(64), 15);
    }

    #[test]
    fn the_upgrade_items_are_classified_by_kind() {
        assert_eq!(
            upgrade_kind("functionalstorage:copper_upgrade"),
            Some(UpgradeKind::Storage(8))
        );
        assert_eq!(
            upgrade_kind("functionalstorage:netherite_upgrade"),
            Some(UpgradeKind::Storage(32))
        );
        assert_eq!(
            upgrade_kind("functionalstorage:void_upgrade"),
            Some(UpgradeKind::Void)
        );
        assert_eq!(
            upgrade_kind("functionalstorage:redstone_upgrade"),
            Some(UpgradeKind::Redstone)
        );
        assert_eq!(upgrade_kind("minecraft:stone"), None);
    }

    #[test]
    fn a_fluid_drawer_is_a_drawer_with_fluid_tanks() {
        // The carried shape and the family's shapes: upstream DrawerType's
        // slot amount is the base multiplier, its slot count the tank count.
        assert!(is_fluid_drawer("functionalstorage:fluid_1"));
        assert!(!is_fluid_drawer("functionalstorage:oak_1"));
        assert_eq!(
            fluid_shape("functionalstorage:fluid_1"),
            Some((1, BASE_MULTIPLIER))
        );
        assert_eq!(fluid_shape("functionalstorage:oak_1"), None);
        assert_eq!(
            fluid_shape("functionalstorage:fluid_2"),
            Some((2, 16)),
            "1x2: two tanks at 16"
        );
        assert_eq!(
            fluid_shape("functionalstorage:fluid_4"),
            Some((4, 8)),
            "2x2: four tanks at 8"
        );
    }

    #[test]
    fn the_plain_fluid_shapes_are_fluid_drawers() {
        // The jar's plain fluid family is fluid_1/2/4; the framed variants are
        // a separate blockstyle and stay out.
        for block in ["functionalstorage:fluid_2", "functionalstorage:fluid_4"] {
            assert!(is_fluid_drawer(block), "{block} is carried");
        }
    }

    #[test]
    fn a_fluid_tank_capacity_counts_millibuckets() {
        assert_eq!(fluid_capacity(32), 32_000, "one bucket per unit");
        assert_eq!(fluid_capacity(16), 16_000);
        assert_eq!(fluid_capacity(8), 8_000);
        assert_eq!(
            fluid_capacity(u32::MAX),
            MAX_LIMIT,
            "upstream caps at Integer.MAX_VALUE"
        );
    }

    #[test]
    fn a_fluid_drawers_total_sums_its_tanks() {
        let mut drawer = FluidDrawer::new(2, 16_000);
        drawer.tanks[0] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 1_000,
        };
        drawer.tanks[1] = FluidSlot {
            fluid: Some("minecraft:lava".to_owned()),
            amount: 500,
        };
        assert_eq!(drawer.total(), 1_500);
        assert_eq!(drawer.capacity_total(), 32_000);
    }

    #[test]
    fn a_fluid_drawers_signal_follows_its_fill() {
        let mut drawer = FluidDrawer::new(1, 32_000);
        assert_eq!(drawer.signal(), 0, "an empty drawer is 0");
        drawer.tanks[0] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 16_000,
        };
        assert_eq!(drawer.signal(), 8, "half full: floor(0.5 * 14) + 1");
        drawer.tanks[0].amount = 32_000;
        assert_eq!(drawer.signal(), 15, "full is the strongest");
    }

    #[test]
    fn a_void_upgrade_consumes_what_the_drawer_cannot_store() {
        let mut d = drawer();
        d.void = true;
        // Upstream `BigInventoryHandler.insertItem`: the stored amount is capped
        // at the limit and the handler returns EMPTY when `isVoid()`.
        assert_eq!(
            d.insert(0, "minecraft:stone", 3000, 64),
            3000,
            "the void upgrade takes the whole stack"
        );
        assert_eq!(d.amount(0), 2048, "and stores only the limit");
        assert_eq!(
            d.insert(0, "minecraft:dirt", 64, 64),
            0,
            "another kind is still refused"
        );
    }

    #[test]
    fn a_void_compacting_upgrade_keeps_the_shared_amount_at_its_total() {
        let mut d = iron_chain();
        d.void = true;
        let total = d.total();
        assert_eq!(d.insert(2, "minecraft:iron_block", 64, 64), 64);
        assert_eq!(d.low, total, "the first blocks fill it exactly");
        assert_eq!(
            d.insert(2, "minecraft:iron_block", 64, 64),
            64,
            "the overflow is consumed"
        );
        assert_eq!(d.low, total, "never past the total");
    }

    #[test]
    fn the_redstone_upgrade_signals_the_selected_slot() {
        // Upstream `EmitRedstoneBehavior.getRedstoneSignal`: per view slot,
        // `floor(count*14/limit) + (count > 0 ? 1 : 0)`.
        let mut d = Drawer::sized(2, 16);
        d.insert(1, "minecraft:stone", 512, 64); // half of the 1024 limit
        d.redstone = Some(1);
        assert_eq!(d.signal_upgrade(64), Some(8), "floor(512*14/1024)+1");
        d.redstone = Some(0);
        assert_eq!(d.signal_upgrade(64), Some(0), "an empty selected slot is 0");
        d.redstone = Some(2);
        assert_eq!(d.signal_upgrade(64), None, "no such view slot");
        d.redstone = None;
        assert_eq!(d.signal_upgrade(64), None, "no redstone upgrade");
        let mut full = drawer();
        full.insert(0, "minecraft:stone", 2048, 64);
        full.redstone = Some(0);
        assert_eq!(full.signal_upgrade(64), Some(15), "full is the strongest");
    }

    #[test]
    fn the_creative_and_max_storage_upgrades_are_classified() {
        // Upstream `FunctionalStorage.CREATIVE_UPGRADE` (a STORAGE-type
        // `UpgradeItem`) and `StorageUpgradeItem.StorageTier.MAX_STORAGE`
        // (level -1, `Integer.MAX_VALUE`).
        assert_eq!(
            upgrade_kind("functionalstorage:creative_vending_upgrade"),
            Some(UpgradeKind::Creative)
        );
        assert_eq!(
            upgrade_kind("functionalstorage:max_storage_upgrade"),
            Some(UpgradeKind::Storage(MAX_LIMIT))
        );
        assert_eq!(
            storage_upgrade_mult("functionalstorage:max_storage_upgrade"),
            Some(MAX_LIMIT)
        );
    }

    #[test]
    fn the_max_storage_upgrade_saturates_the_limit_at_the_int_cap() {
        // `SizeProvider` computes in float and the handler casts to int, so
        // `2048 * Integer.MAX_VALUE` is the Java int cap, not a wrapped value.
        let mut d = drawer();
        assert_eq!(d.limit(0, 64), 2048);
        assert!(d.insert_upgrade(MAX_LIMIT));
        assert_eq!(
            d.limit(0, 64),
            MAX_LIMIT,
            "2048 x the max factor saturates at the int cap"
        );
        assert!(d.insert_upgrade(8), "a second upgrade still installs");
        assert_eq!(d.limit(0, 64), MAX_LIMIT, "past the cap stays the cap");
        assert_eq!(d.limit(0, 16), MAX_LIMIT, "every stack size caps");
    }

    #[test]
    fn a_creative_upgrade_vends_without_lowering_the_stored_amount() {
        // Upstream `BigInventoryHandler` with `isCreative()`: the slot limit is
        // `Integer.MAX_VALUE`, the view is a maximal stack and `extractItem`
        // answers without changing the stored amount.
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 64, 64);
        d.creative = true;
        assert_eq!(d.limit(0, 64), MAX_LIMIT);
        assert_eq!(d.view_count(0, 64), 64, "the creative view is a full stack");
        assert_eq!(d.extract(0, 64, 64), 64);
        assert_eq!(d.amount(0), 64, "the take never lowers it");
        assert_eq!(d.extract(0, 64, 64), 64, "and it vends again");
        assert_eq!(d.amount(0), 64);
    }

    #[test]
    fn a_menu_take_from_a_creative_drawer_keeps_the_amount() {
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 64, 64);
        d.creative = true;
        let sync = d.sync_view(0, None, 64);
        assert_eq!(sync.rejected, None);
        assert!(!sync.changed, "the observed take is not applied");
        assert_eq!(d.amount(0), 64);
        let sync = d.sync_view(0, Some(("minecraft:stone", 1)), 64);
        assert_eq!(sync.rejected, None);
        assert!(!sync.changed, "a smaller observed view is a take too");
        assert_eq!(d.amount(0), 64);
    }

    #[test]
    fn a_creative_take_keeps_the_amount_without_the_endless_limit() {
        // An ender drawer's shared handler takes the creative rule from its
        // utility slots, but upstream `EnderInventoryHandler` is never
        // creative and answers a fixed `X_1 * 64 * 4` limit: the amount is
        // kept through a take, the limit is not raised.
        let mut d = Drawer::sized(1, ENDER_BASE);
        d.insert(0, "minecraft:stone", 16, 64);
        d.creative_take = true;
        assert_eq!(
            d.limit(0, 64),
            8192,
            "the ender handler's limit ignores upgrades"
        );
        assert_eq!(d.view_count(0, 64), 64, "the view is a full stack");
        assert_eq!(d.extract(0, 1, 64), 1, "the take answers");
        assert_eq!(d.amount(0), 16, "the take never lowers the amount");
        // A menu take is re-rendered by the next write, not subtracted.
        let sync = d.sync_view_seen(0, None, 64, 64);
        assert_eq!(sync.rejected, None);
        assert_eq!(d.amount(0), 16);
        // A matching full view (what a creative drawer renders) is neither a
        // take nor an insert: the amount must not jump to the view's count.
        let sync = d.sync_view_seen(0, Some(("minecraft:stone", 64)), 64, 64);
        assert_eq!(sync.rejected, None);
        assert_eq!(d.amount(0), 16, "a full creative view is not an insert");
        // A matching insert still stores: the endless limit's discard is the
        // full creative rule, which the ender handler does not have.
        assert_eq!(d.insert(0, "minecraft:stone", 5, 64), 5);
        assert_eq!(d.amount(0), 21);
    }

    #[test]
    fn a_matching_insert_into_a_creative_drawer_is_discarded() {
        // Upstream `insertItem`: `isVoidValid(stack) && isCreative()` answers EMPTY.
        let mut d = drawer();
        d.insert(0, "minecraft:stone", 10, 64);
        d.creative = true;
        assert_eq!(
            d.insert(0, "minecraft:stone", 5, 64),
            5,
            "the stack is consumed"
        );
        assert_eq!(d.amount(0), 10, "and not stored");
        assert_eq!(
            d.insert(0, "minecraft:dirt", 5, 64),
            0,
            "another kind is still refused"
        );
    }

    #[test]
    fn a_creative_compacting_drawer_vends_without_lowering_the_shared_amount() {
        // Upstream `CompactingInventoryHandler.extractItem` skips the amount
        // change when `isCreative()`.
        let mut d = iron_chain();
        assert_eq!(d.insert(1, "minecraft:iron_ingot", 9, 64), 9);
        d.creative = true;
        let before = d.low;
        assert_eq!(d.extract(1, 9, 64), 9);
        assert_eq!(d.low, before, "the shared amount is untouched");
        assert_eq!(d.extract(1, 9, 64), 9, "and it vends again");
        assert_eq!(d.low, before);
    }

    #[test]
    fn the_move_upgrades_are_classified_by_kind() {
        // Upstream registers these as `UpgradeItem`s carrying a functional
        // behaviour: `MoveItemsBehavior` for the puller and the pusher, the
        // collector's `CollectItemEntitiesBehavior`.
        assert_eq!(
            upgrade_kind("functionalstorage:puller_upgrade"),
            Some(UpgradeKind::Puller)
        );
        assert_eq!(
            upgrade_kind("functionalstorage:pusher_upgrade"),
            Some(UpgradeKind::Pusher)
        );
        assert_eq!(
            upgrade_kind("functionalstorage:collector_upgrade"),
            Some(UpgradeKind::Collector)
        );
    }

    #[test]
    fn the_upgrade_work_runs_every_four_ticks() {
        // `ExecuteEveryBehavior(FunctionalStorageConfig.UPGRADE_TICK, …)`, tick 4.
        assert!(upgrade_due(0));
        assert!(!upgrade_due(1));
        assert!(!upgrade_due(3));
        assert!(upgrade_due(4));
        assert!(upgrade_due(8));
        assert!(!upgrade_due(9));
    }

    #[test]
    fn a_puller_offer_fills_the_first_slot_with_room() {
        let mut d = Drawer::sized(2, 16);
        assert_eq!(
            d.accept_offer("minecraft:stone", 64, 4),
            Some((0, 4)),
            "an empty slot takes the whole operation"
        );
        assert_eq!(d.insert(0, "minecraft:stone", 1024, 64), 1024);
        assert_eq!(
            d.accept_offer("minecraft:stone", 64, 4),
            Some((1, 4)),
            "a full slot is skipped"
        );
        assert_eq!(
            d.accept_offer("minecraft:dirt", 64, 4),
            Some((1, 4)),
            "another kind goes to the empty slot"
        );
        let mut locked = Drawer::new(1);
        locked.toggle_locked();
        assert_eq!(
            locked.accept_offer("minecraft:stone", 64, 4),
            None,
            "a locked empty drawer takes nothing"
        );
    }

    #[test]
    fn a_pusher_offers_each_filled_view_up_to_four() {
        let mut d = Drawer::sized(2, 16);
        assert!(d.push_offers(4).is_empty(), "nothing to offer when empty");
        d.insert(0, "minecraft:stone", 100, 64);
        d.insert(1, "minecraft:dirt", 3, 64);
        assert_eq!(
            d.push_offers(4),
            vec![(0, 4), (1, 3)],
            "each filled view offers up to the operation size"
        );
        assert_eq!(d.push_offers(2), vec![(0, 2), (1, 2)]);
    }

    #[test]
    fn a_compacting_drawer_offers_room_per_tier() {
        // `CompactingStackItemHandler.insertItem` takes its own tier's item only;
        // the room is `limit * needed - amount` in the shared lowest unit.
        let mut d = iron_chain();
        assert_eq!(d.accept_offer("minecraft:iron_ingot", 64, 4), Some((1, 4)));
        assert_eq!(d.accept_offer("minecraft:iron_nugget", 64, 4), Some((0, 4)));
        assert_eq!(
            d.accept_offer("minecraft:stone", 64, 4),
            None,
            "a compacting drawer takes only its tier kinds"
        );
        assert_eq!(d.insert(2, "minecraft:iron_block", 64, 64), 64);
        assert_eq!(
            d.accept_offer("minecraft:iron_block", 64, 4),
            None,
            "the top tier is full"
        );
    }

    #[test]
    fn the_fluid_generating_upgrades_are_classified_by_kind() {
        // Upstream registers both as plain items carrying `GenerateFluidBehavior`
        // inside `ExecuteEveryBehavior` (not `UpgradeItem`s).
        assert_eq!(
            upgrade_kind("functionalstorage:dripping_upgrade"),
            Some(UpgradeKind::Dripping)
        );
        assert_eq!(
            upgrade_kind("functionalstorage:water_generator_upgrade"),
            Some(UpgradeKind::Water)
        );
    }

    #[test]
    fn a_dripping_upgrade_makes_lava_every_twenty_ticks() {
        // `ExecuteEveryBehavior(20, GenerateFluidBehavior(new FluidStack(Fluids.LAVA, 20)))`.
        assert_eq!(
            generated_fluid("functionalstorage:dripping_upgrade"),
            Some(("minecraft:lava", 20, 20))
        );
        assert!(generate_due(0, 20));
        assert!(!generate_due(1, 20));
        assert!(!generate_due(19, 20));
        assert!(generate_due(20, 20));
        assert!(generate_due(40, 20));
        assert_eq!(generated_fluid("functionalstorage:void_upgrade"), None);
    }

    #[test]
    fn a_water_generator_upgrade_makes_water_every_tick() {
        // `ExecuteEveryBehavior(1, GenerateFluidBehavior(new FluidStack(Fluids.WATER, 2000)))`.
        assert_eq!(
            generated_fluid("functionalstorage:water_generator_upgrade"),
            Some(("minecraft:water", 2000, 1))
        );
        assert!(generate_due(0, 1));
        assert!(generate_due(7, 1));
    }

    #[test]
    fn a_generated_fluid_fills_the_tanks_up_to_capacity() {
        // The saved tank list is the tank state (`native_fluids.rs`), so the fill
        // is this rule: same-fluid or empty tanks, up to capacity, remainder on.
        let mut drawer = FluidDrawer::new(1, 32_000);
        assert_eq!(drawer.fill("minecraft:water", 2000), 2000);
        assert_eq!(drawer.tanks[0].fluid.as_deref(), Some("minecraft:water"));
        assert_eq!(drawer.fill("minecraft:water", 2000), 2000);
        assert_eq!(drawer.total(), 4000);
        assert_eq!(
            drawer.fill("minecraft:lava", 20),
            0,
            "another fluid is refused"
        );
        assert_eq!(drawer.tanks[0].fluid.as_deref(), Some("minecraft:water"));
        assert_eq!(
            drawer.fill("minecraft:water", 30_000),
            28_000,
            "the rest overflows"
        );
        assert_eq!(drawer.total(), 32_000);
        assert_eq!(
            drawer.fill("minecraft:water", 2000),
            0,
            "a full tank takes nothing"
        );
    }

    #[test]
    fn a_generated_fluid_carries_the_remainder_to_the_next_tank() {
        let mut drawer = FluidDrawer::new(2, 1000);
        assert_eq!(drawer.fill("minecraft:water", 600), 600);
        assert_eq!(drawer.fill("minecraft:water", 600), 600);
        assert_eq!(
            drawer.tanks,
            vec![
                FluidSlot {
                    fluid: Some("minecraft:water".to_owned()),
                    amount: 1000
                },
                FluidSlot {
                    fluid: Some("minecraft:water".to_owned()),
                    amount: 200
                }
            ]
        );
    }

    #[test]
    fn a_fluid_push_offers_each_held_tank_at_its_rate() {
        // Upstream `MoveFluidsBehavior(true, UPGRADE_PUSH_FLUID)`: each held
        // tank in turn is drained by what the neighbour takes, 500 mB a try.
        let mut drawer = FluidDrawer::new(2, 32_000);
        assert_eq!(push_fluid_sources(&drawer), Vec::<(usize, u32)>::new());
        let _ = drawer.fill("minecraft:water", 1_200);
        let _ = drawer.fill("minecraft:lava", 200);
        assert_eq!(
            push_fluid_sources(&drawer),
            vec![(0, MOVE_FLUID_PER_OP), (1, 200)],
            "each held tank in order, capped at 500 mB per operation"
        );
    }

    #[test]
    fn a_fluid_pull_fills_a_matching_or_empty_tank_with_room() {
        // Upstream `MoveFluidsBehavior(false, UPGRADE_PULL_FLUID)`: every tank
        // that is empty or holds the offered fluid, with room, in index order.
        let mut drawer = FluidDrawer::new(3, 1_000);
        drawer.tanks[0] = FluidSlot {
            fluid: Some("minecraft:lava".to_owned()),
            amount: 400,
        };
        drawer.tanks[1] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 500,
        };
        assert_eq!(
            pull_fluid_targets(&drawer, |id| id == "minecraft:water"),
            vec![1, 2],
            "the matching tank then the empty one; the lava tank is skipped"
        );
        assert_eq!(
            pull_fluid_targets(&drawer, |id| id == "minecraft:lava"),
            vec![0, 2],
            "the lava tank accepts lava, the empty one follows"
        );
        drawer.tanks[1].amount = 1_000;
        assert_eq!(
            pull_fluid_targets(&drawer, |id| id == "minecraft:water"),
            vec![2],
            "a full tank has no room"
        );
        drawer.tanks[2] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 1_000,
        };
        assert_eq!(
            pull_fluid_targets(&drawer, |id| id == "minecraft:water"),
            Vec::<usize>::new(),
            "no tank can take it"
        );
    }

    #[test]
    fn a_locked_fluid_tank_admits_only_its_filter() {
        // `BigFluidHandler`: a locked tank's validator is
        // `isSameFluidSameComponents(resource, filterStack[tank])`, and
        // `FluidDrawerTile.onSlotActivated` sets an empty tank's filter from the
        // first fluid container clicked into it.
        let mut drawer = FluidDrawer::new(2, 32_000);
        drawer.tanks[0] = FluidSlot {
            fluid: Some("minecraft:water".to_owned()),
            amount: 1000,
        };
        let water = |fluid: &str| fluid == "minecraft:water";
        let locked = FluidRules {
            locked: true,
            filters: vec![Some("minecraft:water".to_owned()), None],
            ..FluidRules::default()
        };
        assert!(locked.admits(&drawer, 0, water), "its own filter passes");
        assert!(
            !locked.admits(&drawer, 0, |fluid| fluid == "minecraft:lava"),
            "another fluid is refused by the lock"
        );
        assert!(
            locked.admits(&drawer, 1, |fluid| fluid == "minecraft:lava"),
            "an empty unfiltered tank takes the first fluid clicked into it"
        );
        // A generator makes no click: it cannot set a filter.
        assert!(locked.admits_generated(water));
        assert!(!locked.admits_generated(|fluid| fluid == "minecraft:lava"));
        // Unlocked: any empty tank takes any fluid.
        let open = FluidRules::default();
        assert!(open.admits_any(&drawer, |fluid| fluid == "minecraft:lava"));
        assert!(open.admits_generated(|fluid| fluid == "minecraft:lava"));
    }

    #[test]
    fn a_void_fluid_upgrade_claims_what_the_tanks_cannot_hold() {
        // `CustomFluidTank.fill` returns `resource.getAmount()` when the tank
        // is void and (locked with a valid resource, or already holds it): the
        // overflow is consumed even though nothing is stored.
        let mut drawer = FluidDrawer::new(1, 32_000);
        assert_eq!(drawer.fill("minecraft:water", 32_000), 32_000);
        let plain = FluidRules::default();
        assert!(!plain.voids(&drawer, |fluid| fluid == "minecraft:water"));
        let void = FluidRules {
            void: true,
            ..FluidRules::default()
        };
        assert!(
            void.voids(&drawer, |fluid| fluid == "minecraft:water"),
            "the tank holds it: the overflow is consumed"
        );
        assert!(
            !void.voids(&drawer, |fluid| fluid == "minecraft:lava"),
            "another fluid is refused, not consumed"
        );
        // Locked: the filter admits it even into a tank holding another fluid
        // (the validator passes, the tank refuses, the void claims it).
        let locked = FluidRules {
            locked: true,
            filters: vec![Some("minecraft:lava".to_owned())],
            void: true,
            ..FluidRules::default()
        };
        assert!(locked.voids(&drawer, |fluid| fluid == "minecraft:lava"));
    }

    #[test]
    fn a_creative_fluid_take_keeps_the_amount() {
        // Upstream's creative `drain` answers the resource without touching the
        // tank; a fill is still a fill.
        let mut before = FluidDrawer::new(1, 32_000);
        before.fill("minecraft:water", 1000);
        let mut after = before.clone();
        after.tanks[0] = FluidSlot::default();
        let creative = FluidRules {
            creative: true,
            ..FluidRules::default()
        };
        assert!(
            creative.keeps_on_take(&before, &after),
            "a creative take is undone"
        );
        assert!(!FluidRules::default().keeps_on_take(&before, &after));
        let mut filled = before.clone();
        assert_eq!(filled.fill("minecraft:water", 500), 500);
        assert!(!creative.keeps_on_take(&before, &filled), "a fill is kept");
    }

    #[test]
    fn a_controller_lists_each_linked_drawers_view_slots_in_order() {
        let drawers = [
            LinkedDrawer {
                amounts: vec![10],
                max_stacks: vec![64],
            },
            LinkedDrawer {
                amounts: vec![5],
                max_stacks: vec![64],
            },
        ];
        let entries = controller_entries(&drawers, CONTROLLER_ENTRIES);
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0],
            ControllerEntry {
                drawer: 0,
                slot: 0,
                amount: 10,
                view: 10
            }
        );
        assert_eq!(
            entries[1],
            ControllerEntry {
                drawer: 1,
                slot: 0,
                amount: 5,
                view: 5
            }
        );
        assert_eq!(controller_total(&entries), 15);
    }

    #[test]
    fn a_controller_keeps_an_empty_slot_in_place() {
        // A 1x2 drawer with only its second slot filled still occupies two entries: a
        // take from entry 1 must keep naming slot 1.
        let drawers = [
            LinkedDrawer {
                amounts: vec![0, 7],
                max_stacks: vec![64, 64],
            },
            LinkedDrawer {
                amounts: vec![3],
                max_stacks: vec![64],
            },
        ];
        let entries = controller_entries(&drawers, CONTROLLER_ENTRIES);
        assert_eq!(entries.len(), 3);
        assert_eq!(
            entries[1],
            ControllerEntry {
                drawer: 0,
                slot: 1,
                amount: 7,
                view: 7
            }
        );
        assert_eq!(
            entries[2],
            ControllerEntry {
                drawer: 1,
                slot: 0,
                amount: 3,
                view: 3
            }
        );
    }

    #[test]
    fn a_controller_menu_shows_at_most_one_stack_per_entry() {
        let drawers = [LinkedDrawer {
            amounts: vec![100],
            max_stacks: vec![64],
        }];
        let entries = controller_entries(&drawers, CONTROLLER_ENTRIES);
        assert_eq!(
            entries[0],
            ControllerEntry {
                drawer: 0,
                slot: 0,
                amount: 100,
                view: 64
            }
        );
        assert_eq!(controller_total(&entries), 100);
    }

    #[test]
    fn a_controller_stops_at_its_capacity() {
        let drawers = [
            LinkedDrawer {
                amounts: vec![1, 2],
                max_stacks: vec![64, 64],
            },
            LinkedDrawer {
                amounts: vec![3],
                max_stacks: vec![64],
            },
        ];
        let entries = controller_entries(&drawers, 2);
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[1],
            ControllerEntry {
                drawer: 0,
                slot: 1,
                amount: 2,
                view: 2
            }
        );
        assert!(controller_entries(&drawers, 0).is_empty());
    }

    #[test]
    fn a_controller_take_is_what_left_its_slot() {
        // A partial take, an emptied slot, a slot that grew (a hopper, not a
        // take) and an unchanged one.
        let last = [10, 10, 5, 7];
        let observed = [Some(5), None, Some(8), Some(7)];
        let takes = take_deltas(&last, &observed);
        assert_eq!(takes.len(), 2);
        assert_eq!((takes[0].index, takes[0].count), (0, 5));
        assert_eq!((takes[1].index, takes[1].count), (1, 10));
        assert!(take_deltas(&last, &[Some(10), Some(10), Some(5), Some(7)]).is_empty());
        // A slot the menu never rendered (no last count) is no take.
        assert!(take_deltas(&[0], &[None]).is_empty());
    }

    #[test]
    fn a_controller_range_starts_at_eight_and_grows_with_the_storage_upgrades() {
        // Upstream: range = 8, a storage upgrade multiplies it by level / 4
        // (copper 8/4 = 2, gold 4, diamond 6, netherite 8).
        assert_eq!(controller_range(&[]), 8);
        assert_eq!(controller_range(&[8]), 16, "a copper upgrade doubles it");
        assert_eq!(controller_range(&[16]), 32, "gold is four times");
        assert_eq!(controller_range(&[24]), 48, "diamond is six times");
        assert_eq!(controller_range(&[32]), 64, "netherite is eight times");
        assert_eq!(controller_range(&[8, 8]), 32, "two coppers multiply");
        assert_eq!(
            controller_range(&[MAX_LIMIT]),
            i64::from(i32::MAX),
            "the max-storage upgrade saturates at the Java int cap"
        );
    }

    #[test]
    fn a_link_is_within_the_controllers_range_on_every_axis() {
        let controller = [10, 20, -5];
        assert!(within_range(controller, [18, 20, -5], 8));
        assert!(
            within_range(controller, [10, 28, -5], 8),
            "the vertical distance counts too"
        );
        assert!(
            within_range(controller, [2, 20, -5], 8),
            "the negative direction is the same distance"
        );
        assert!(
            !within_range(controller, [19, 20, -5], 8),
            "nine blocks away is outside the base range"
        );
        assert!(
            within_range(controller, [19, 20, -5], 16),
            "the raised range reaches the same drawer"
        );
        assert!(
            within_range(controller, [10, 20, -5], 0),
            "the controller's own cell is always in range"
        );
        assert!(
            !within_range(controller, [11, 20, -5], 0),
            "one block away is outside a zero range"
        );
    }

    fn fluid_tank(
        drawer: usize,
        tank: usize,
        fluid: Option<&str>,
        amount: u32,
        capacity: u32,
    ) -> ControllerFluidEntry {
        ControllerFluidEntry {
            drawer,
            tank,
            fluid: fluid.map(str::to_owned),
            amount,
            capacity,
        }
    }

    #[test]
    fn a_controller_lists_each_linked_fluid_tank_in_order() {
        // Upstream `ControllerFluidHandler.invalidateSlots`: one selector per
        // tank of every connected fluid drawer, in handler order.
        let mut first = FluidDrawer::new(2, 16_000);
        assert_eq!(first.fill("minecraft:water", 1000), 1000);
        let mut second = FluidDrawer::new(1, 32_000);
        assert_eq!(second.fill("minecraft:lava", 20), 20);
        let entries = controller_fluid_entries(&[first, second]);
        assert_eq!(entries.len(), 3);
        assert_eq!(
            entries[0],
            fluid_tank(0, 0, Some("minecraft:water"), 1000, 16_000)
        );
        assert_eq!(
            entries[1],
            fluid_tank(0, 1, None, 0, 16_000),
            "an empty tank keeps its place, so a fill index stays stable"
        );
        assert_eq!(
            entries[2],
            fluid_tank(1, 0, Some("minecraft:lava"), 20, 32_000)
        );
        assert_eq!(controller_fluid_total(&entries), 1020);
        assert_eq!(controller_fluid_total(&[]), 0);
    }

    #[test]
    fn a_controller_fills_a_matching_tank_before_an_empty_one() {
        // Upstream `fill`: a tank already holding the fluid first, then an
        // empty one; a full tank has no room.
        let entries = [
            fluid_tank(0, 0, None, 0, 32_000),
            fluid_tank(0, 1, Some("minecraft:water"), 500, 32_000),
            fluid_tank(1, 0, Some("minecraft:water"), 32_000, 32_000),
        ];
        assert_eq!(
            fill_order(&entries, |i| entries[i].fluid.as_deref()
                == Some("minecraft:water")),
            vec![1, 0],
            "the half tank first, then the empty one; the full tank is skipped"
        );
        assert_eq!(
            fill_order(&entries, |i| entries[i].fluid.as_deref()
                == Some("minecraft:lava")),
            vec![0]
        );
        assert!(fill_order(&entries[2..], |_| true).is_empty());
        assert!(fill_order(&[], |_| true).is_empty());
    }

    #[test]
    fn a_controller_drains_the_first_held_tank() {
        // Upstream `drain(int)`: the first selector that is not empty.
        let entries = [
            fluid_tank(0, 0, None, 0, 32_000),
            fluid_tank(0, 1, Some("minecraft:lava"), 20, 32_000),
            fluid_tank(1, 0, Some("minecraft:water"), 1000, 32_000),
        ];
        assert_eq!(drain_target(&entries), Some(1));
        assert_eq!(drain_target(&entries[..1]), None);
        assert_eq!(drain_target(&[]), None);
    }

    #[test]
    fn the_controller_fluid_text_names_each_held_tank() {
        let entries = [
            fluid_tank(0, 0, Some("minecraft:water"), 1000, 32_000),
            fluid_tank(0, 1, None, 0, 32_000),
            fluid_tank(1, 0, Some("minecraft:lava"), 20, 32_000),
        ];
        assert_eq!(
            controller_fluid_text(&entries),
            "1000 mB minecraft:water, 20 mB minecraft:lava",
            "an empty tank is not named"
        );
        assert_eq!(controller_fluid_text(&entries[1..2]), "");
        assert_eq!(controller_fluid_text(&[]), "");
    }

    #[test]
    fn an_armory_slot_takes_only_a_certified_stack() {
        // Upstream `isCertifiedStack`: no nested item handler, the insertable
        // tag, or a single-count gear item; `isValid` also needs an empty slot.
        let sword = ArmoryFacts {
            max_stack: 1,
            damageable: true,
            ..ArmoryFacts::default()
        };
        assert!(certified(sword), "a sword is gear");
        assert!(
            certified(ArmoryFacts {
                max_stack: 1,
                enchantable: true,
                ..ArmoryFacts::default()
            }),
            "an enchantable single item is gear"
        );
        assert!(
            certified(ArmoryFacts {
                max_stack: 1,
                jukebox: true,
                ..ArmoryFacts::default()
            }),
            "a music disc is gear"
        );
        assert!(
            certified(ArmoryFacts {
                max_stack: 1,
                animal_armor: true,
                ..ArmoryFacts::default()
            }),
            "animal armour is gear"
        );
        assert!(
            certified(ArmoryFacts {
                max_stack: 1,
                enchanted_book: true,
                ..ArmoryFacts::default()
            }),
            "the enchanted book is gear"
        );
        assert!(
            !certified(ArmoryFacts {
                max_stack: 64,
                ..ArmoryFacts::default()
            }),
            "a stackable plain item is refused"
        );
        assert!(
            certified(ArmoryFacts {
                max_stack: 64,
                insertable: true,
                ..ArmoryFacts::default()
            }),
            "the insertable tag accepts before the stack size is read"
        );
        assert!(
            !certified(ArmoryFacts {
                max_stack: 1,
                damageable: true,
                holds_items: true,
                ..ArmoryFacts::default()
            }),
            "an item that holds items is refused even when it is gear"
        );
        assert!(armory_accepts(false, sword));
        assert!(
            !armory_accepts(true, sword),
            "an occupied slot takes nothing"
        );
        let plain = ArmoryFacts {
            max_stack: 64,
            ..ArmoryFacts::default()
        };
        assert!(!armory_accepts(false, plain), "a stack of stone is refused");
    }

    #[test]
    fn the_armory_tick_keeps_one_and_hands_back_the_rest() {
        // Upstream stores `copyWithCount(1)` and returns the remainder; a
        // refused stack leaves whole.
        assert_eq!(slot_keep(64, true), (1, 63));
        assert_eq!(slot_keep(1, true), (1, 0));
        assert_eq!(slot_keep(5, false), (0, 5));
        assert_eq!(slot_keep(0, true), (0, 0));
    }

    #[test]
    fn an_ender_drawer_holds_four_times_a_plain_one() {
        // Upstream `EnderInventoryHandler.getSlotLimit`: the X_1 slot amount
        // times 64 times 4, scaled by the item's stack size.
        assert!(is_ender(ENDER_BLOCK));
        assert!(is_drawer(ENDER_BLOCK), "the ender drawer is a drawer");
        assert_eq!(drawer_shape(ENDER_BLOCK), (1, ENDER_BASE));
        let drawer = Drawer::sized(1, ENDER_BASE);
        assert_eq!(drawer.limit(0, 64), 8192, "32 * 4 * 64");
        assert_eq!(drawer.limit(0, 16), 2048, "scaled by the stack size");
        assert_eq!(drawer.limit(0, 1), 128);
        assert_eq!(drawer.limit(0, 64), 4 * capacity(64));
    }

    #[test]
    fn a_fresh_ender_drawers_frequency_is_unique_per_position() {
        // Upstream's constructor draws a random UUID per tile: two drawers never
        // share a frequency until a player links them. A position-derived key is
        // unique in the same way, and stable across a reload of that drawer.
        assert_eq!(
            default_frequency("minecraft:overworld", [10, 101, -3]),
            "minecraft:overworld:10:101:-3"
        );
        assert_ne!(
            default_frequency("minecraft:overworld", [10, 101, -3]),
            default_frequency("minecraft:overworld", [10, 101, -2])
        );
        assert_ne!(
            default_frequency("minecraft:overworld", [10, 101, -3]),
            default_frequency("minecraft:the_nether", [10, 101, -3])
        );
    }

    #[test]
    fn the_ender_utility_pass_runs_every_ten_ticks() {
        // Upstream `EnderDrawerTile.serverTick`: `level.getGameTime() % 10 == 0`.
        assert_eq!(ENDER_UPGRADE_TICK, 10);
        assert!(ender_upgrade_due(0));
        assert!(!ender_upgrade_due(1));
        assert!(!ender_upgrade_due(9));
        assert!(ender_upgrade_due(10));
        assert!(ender_upgrade_due(400));
    }

    #[test]
    fn a_void_upgrade_is_consumed_once_into_the_shared_handler() {
        // Upstream consumes one void upgrade from the first utility slot while
        // the handler is not void; the flag then stays and nothing more is
        // consumed.
        assert_eq!(void_consumed(false, 1), 1);
        assert_eq!(void_consumed(false, 64), 1, "one per pass, not the stack");
        assert_eq!(void_consumed(true, 64), 0, "a void handler consumes none");
        assert_eq!(void_consumed(false, 0), 0);
    }

    #[test]
    fn the_ender_drawer_runs_its_behaviour_upgrades_every_four_ticks() {
        // Upstream `EnderDrawerTile.serverTick` calls `super.serverTick`, which
        // runs `ControllableDrawerTile`'s FUNCTIONAL_BEHAVIORs every UPGRADE_TICK
        // (4) ticks, on the shared EnderInventoryHandler.
        let puller = [EnderUtility::Puller];
        assert_eq!(ender_utility_pass(1, &puller), EnderUtilityPass::default());
        assert_eq!(
            ender_utility_pass(4, &puller),
            EnderUtilityPass {
                behaviour_move: true,
                ..EnderUtilityPass::default()
            }
        );
        assert_eq!(
            ender_utility_pass(8, &[EnderUtility::Pusher, EnderUtility::Collector]),
            EnderUtilityPass {
                behaviour_move: true,
                ..EnderUtilityPass::default()
            }
        );
        assert_eq!(
            ender_utility_pass(8, &[EnderUtility::VoidConsume]),
            EnderUtilityPass::default(),
            "a void upgrade alone moves nothing"
        );
    }

    #[test]
    fn the_enders_void_and_behaviour_passes_have_distinct_cadences() {
        let both = [EnderUtility::VoidConsume, EnderUtility::Puller];
        assert_eq!(
            ender_utility_pass(10, &both),
            EnderUtilityPass {
                void_consume: true,
                behaviour_move: false
            },
            "tick 10 is the ten-tick consume pass only"
        );
        assert_eq!(
            ender_utility_pass(20, &both),
            EnderUtilityPass {
                void_consume: true,
                behaviour_move: true
            },
            "tick 20 is both passes"
        );
        assert_eq!(
            ender_utility_pass(20, &[]),
            EnderUtilityPass::default(),
            "no installed utility means no pass"
        );
    }

    #[test]
    fn a_void_ender_drawer_consumes_a_stack_past_its_limit() {
        let mut drawer = Drawer::sized(1, ENDER_BASE);
        assert_eq!(
            drawer.insert(0, "minecraft:stone", 8192, 64),
            8192,
            "the ender drawer holds 8,192 of a 64-stack"
        );
        drawer.void = true;
        assert_eq!(
            drawer.insert(0, "minecraft:stone", 64, 64),
            64,
            "the void upgrade takes the whole stack"
        );
        assert_eq!(drawer.amount(0), 8192, "and stores none of it");
    }

    #[test]
    fn a_framed_drawer_has_the_shape_of_its_wooden_twin() {
        // Upstream framed_1/2/4 are DrawerType X_1/X_2/X_4 with the framed wood
        // type: the same big slots as oak_1/2/4, only the model differs.
        assert_eq!(FRAMED_BLOCKS.len(), 3);
        assert!(is_framed("functionalstorage:framed_1"));
        assert!(!is_framed("functionalstorage:oak_1"));
        assert!(
            is_drawer("functionalstorage:framed_2"),
            "a framed 1x2 is a drawer"
        );
        assert_eq!(
            drawer_shape("functionalstorage:framed_1"),
            drawer_shape("functionalstorage:oak_1")
        );
        assert_eq!(
            drawer_shape("functionalstorage:framed_2"),
            drawer_shape("functionalstorage:oak_2")
        );
        assert_eq!(
            drawer_shape("functionalstorage:framed_4"),
            drawer_shape("functionalstorage:oak_4")
        );
    }

    #[test]
    fn a_framed_style_names_its_layers() {
        assert_eq!(
            FRAMED_STYLE_KEYS,
            ["particle", "side", "front", "front_divider"]
        );
        assert_eq!(
            framed_style("minecraft:oak_planks", "minecraft:stone", None),
            [
                ("particle", "minecraft:oak_planks".to_owned()),
                ("side", "minecraft:oak_planks".to_owned()),
                ("front", "minecraft:stone".to_owned()),
                ("front_divider", "minecraft:oak_planks".to_owned()),
            ]
        );
        // An explicit divider replaces the first item between the front's slots.
        assert_eq!(
            framed_style(
                "minecraft:oak_planks",
                "minecraft:stone",
                Some("minecraft:dirt")
            )[3],
            ("front_divider", "minecraft:dirt".to_owned())
        );
    }

    #[test]
    fn a_shared_view_is_reconciled_against_what_it_last_rendered() {
        // Two ender drawers of one frequency share the amount; each shows its
        // own view. When another drawer moved the amount, this view's last
        // rendered count is the baseline - the current amount would read the
        // unchanged stale view as a phantom insert.
        let mut drawer = Drawer::sized(1, ENDER_BASE);
        drawer.insert(0, "minecraft:stone", 36, 64);
        assert_eq!(drawer.view_count(0, 64), 1, "the current view of 36");
        let sync = drawer.sync_view_seen(0, Some(("minecraft:stone", 8)), 64, 8);
        assert_eq!(drawer.amount(0), 36, "an unchanged view is not an insert");
        assert!(!sync.changed);
        // A real external insert (the view grew past what it showed) is taken.
        let sync = drawer.sync_view_seen(0, Some(("minecraft:stone", 16)), 64, 8);
        assert_eq!(drawer.amount(0), 44, "the 8 more the view shows");
        assert!(sync.changed);
        // A take (the view emptied) lowers the amount by the view it showed.
        let _ = drawer.sync_view_seen(0, None, 64, 12);
        assert_eq!(drawer.amount(0), 32);
    }
}
