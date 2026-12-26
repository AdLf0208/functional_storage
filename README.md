# Functional Storage for Horizon

Port of **Functional Storage 1.5.8** (`Buuz135/FunctionalStorage`, MIT) to Horizon,
Minecraft Java 26.3. Clean-room Rust rewrite: the upstream source was read for
behaviour only. Local-only until the maintainer approves publishing; publishable
under MIT with this source.

## What is here

One flat Horizon SDK package (`api = "0.2"`, built by the Horizon launcher):

| Path | What it is |
|---|---|
| `horizon-mod.toml` | the only manifest and identity (`id = "functionalstorage"`, `version = "0.2.28"`, the `[native]` pin) |
| `Cargo.toml` | one crate; its only dependency is `horizon-mod-api` from the fetched `.horizon/sdk/` |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks` |
| `src/support.rs` | the game glue: the drawer's block entity, container and menu, the clicks, the break/place contents, the comparator and the readout |
| `src/runtime.rs` | the pure drawer engine (capacity, kind lock, view slot, comparator, upgrades, compacting chain, fluid tanks), unit-tested; the glue never holds a gameplay rule |
| `assets/`, `data/` | the carried content (drawers, upgrades, the fluid drawer and the storage controller: models, textures, blockstates, block declarations, recipes, loot, lang, creative tabs, the drawer and controller menus) |
| `tools/e2e.sh` | the in-game scenario (needs a game the launcher built with this package) |
| `functionalstorage.hmod` | the delivered package |

The retired `.hnmod` layout — the mixin plan, the 23 per-hook helper files, the
embedded content package — is history: `../_shared/evidence/functionalstorage/retired-hnmod-0.1.0/`.

## The drawers

The ten `<wood>_1` storage drawers: one item kind, capacity 2048 for a 64-stack
item, right-click insert (300 ms whole-inventory sweep), sneak-right-click lock,
a one-slot menu with the true count, hopper in/out, a comparator answer from
fullness, and contents that survive a break in the `functionalstorage:drawer`
item component and are restored on placement. A left click on the front takes
one item — a whole stack while sneaking — and hands it over; the front panel is
never dug (break the drawer from any other face). An emptied locked drawer keeps
its kind.

The pack's container slot is one stack, so the drawer's true amount lives in the
block entity and the slot is a proportional view; see `notes.md`.

The same package also carries the ten 1x2 drawers (two slots at 1024 each), the
ten 2x2 drawers (four slots at 512 each), the compacting drawer (three tier
views over one shared amount) and the simple compacting drawer (two tier views),
with their storage upgrades; a redstone upgrade makes a drawer emit its selected
view's signal to its neighbours, and a void upgrade discards what no longer
fits; the creative vending upgrade makes a drawer's views endless (a take never
lowers the stored amount) and the max-storage upgrade raises the capacity factor
to the Java int cap. The fluid drawers are the same block entity with the
pin's fluid tank capability: each tank holds one fluid kind (32,000 mB at the
base for a one-tank drawer, 16,000 for the two-tank and 8,000 for the four-tank
one), a bucket fills and drains them through the block's fluid handler, and
`/functionalstorage info` prints each tank as `mB/capacity fluid`; the
dripping and water generator upgrades fill them on their own (20 mB of lava
every 20 ticks, 2000 mB of water every tick); and the void, creative and lock
upgrades rule them as upstream's fluid handler does: a void tank consumes what
it cannot hold, a creative tank never lowers its amount through a bucket take,
and a locked tank takes only the fluid its filter saved. Every drawer's
container is declared kept (`block_container_keeps_contents`): a broken drawer
carries its whole amount and its installed upgrade stacks in its item, nothing
scatters beside the drop, and a placement restores all of it. `CONTENT.md` is
the inventory.

## The storage controller

The storage controller (`functionalstorage:storage_controller`) aggregates the
drawers linked to it into one menu: each linked drawer's view slot is one menu
entry, showing its item and true amount, and a take from an entry leaves the
drawer it mirrors. The linking tool (`functionalstorage:linking_tool`) links
them: right-click the controller to set the tool's target, then each drawer.
Right-clicking the controller with an ordinary stack inserts it into the linked
drawers; an empty hand opens the controller's menu, and
`/functionalstorage info` prints its aggregate (`N items in M drawers, range R`).

The controller's four storage-upgrade slots multiply its linking range (base
eight blocks; a copper upgrade doubles it, gold quadruples it, diamond is six
times, netherite eight; the factors multiply across slots). A drawer outside the
range is refused with `Too far from the controller`. A broken controller carries
its installed upgrades in its drop, and a placement restores them.

The controller is also a fluid handler (upstream's `ControllerFluidHandler`):
every tank of every linked fluid drawer, in link order, so a bucket on the
controller fills or drains the linked drawers. `/functionalstorage info` names
the held tanks beside the item aggregate (`..., fluid 1000 mB minecraft:water, ...`),
and the menu draws the fluid total and tank count.

The controller extension (`functionalstorage:controller_extension`) is an
access point: link it to a controller with the linking tool (right-click the
controller, then the extension, within range), and its own menu shows the same
aggregation and takes back into the same drawers. Right-clicking it with an
ordinary stack inserts through the controller, as upstream's extension delegates
every slot interaction to it. It is a fluid handler too: a bucket clicked on the
extension works the controller's aggregated tanks (an extension with no
controller answers no fluid handler, so the bucket stays in the hand).

The puller and pusher upgrades also move fluid: in a fluid drawer, the puller
moves 500 mB per operation from its north neighbour into the drawer and the
pusher moves 500 mB from the drawer into that neighbour, every four ticks.

## The armory cabinet

The armory cabinet (`functionalstorage:armory_cabinet`) is a wall of one-item slots for gear: each
slot holds one certified stack --- an item of the `functionalstorage:armory_cabinet_insertable`
tag, or a single-count item that is damageable, enchantable, a music disc, animal armour or the
enchanted book --- and refuses a stackable plain item or an item that holds items itself. The pin's
menu shows every container slot and a native screen has no scrollbar or search box, so the port
carries upstream's visible 8x4 window (32 slots) instead of its 4096-slot store. Its contents ride
the break drop in the `functionalstorage:drawer` component, and `/functionalstorage info` prints
the filled slots.

## The ender drawer

The ender drawer (`functionalstorage:ender_drawer`) is a drawer whose contents are not its own: they
live in a store shared by frequency, so every drawer of one frequency shows and moves the same items,
and its capacity is four times a plain 1x1 drawer (8,192 of a 64-stack item, upstream
`EnderInventoryHandler`). The store is the level's attachment (the pin's form of upstream's
`EnderSavedData`), so it saves with the world and a drawer broken and re-placed reconnects to its
frequency. The linking tool sets a frequency: left-click a drawer to store its frequency in the tool,
right-click another to apply it (a drawer holding items is only changed while sneaking, upstream's
safety). The lock is shared by frequency, and the drawer menu carries upstream's three utility
upgrade slots: a creative upgrade installed there keeps the shared amount through takes (its
limit stays the handler's 8,192 - upstream's ender handler is never creative), a void upgrade
consumed by its ten-tick utility pass makes the shared store discard overflow past the limit, and
the puller, pusher, collector and redstone upgrades rule the shared handler on the four-tick
behaviour pass (as upstream's `ControllableDrawerTile.serverTick` does). The upgrade stacks ride
the break drop. `/functionalstorage info` prints the shared amount from any drawer of the
frequency.

## The framed drawers

The framed drawers (`functionalstorage:framed_1/2/4`) are the 1x1, 1x2 and 2x2 drawers with a
frame instead of a wood colour: the same slots, capacities, menus, hoppers, comparator and
break/place contents. Their look is a style, and the framed recipe sets it: craft a framed drawer
with two block items (optionally a third) and the first item becomes the side and particle layer,
the second the front, the third the divider between the front's slots (upstream
`FramedDrawerRecipe` + `FramedDrawerBlock.fill`). The style is saved on the item and the block
entity, rides the break drop, and `/functionalstorage info` prints it (`style front=… side=… …`).
The style's texture swap is not drawn: it needs upstream's Java composite model loader, which does
not exist at 26.3, so the block draws the carried framed textures.

## Build and validate

The slice pipeline is hosted (owner ruling 2026-12-15): `ports/tools/gh-slice.sh`
prepares the `test/github-actions-functionalstorage` branch of the author
repository, dispatches the Actions workflow and mirrors the logs. The workflow
runs fmt / clippy / unit tests, the package build twice (byte-identical),
`cargo horizon-mod check` and `fits`, and the full e2e with an inverted SELFTEST
leg; `gh-slice.sh mirror` deploys the `hmod-package-<runid>` artifact to
`functionalstorage.hmod`. Local cargo/build/test/e2e runs are fallback-only
(there is no local slot pipeline at this pin).
