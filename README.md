# Functional Storage for Horizon

Port of **Functional Storage 1.5.8** (`Buuz135/FunctionalStorage`, MIT) to Horizon,
Minecraft Java 26.3. Clean-room Rust rewrite: the upstream source was read for
behaviour only. Local-only until the maintainer approves publishing; publishable
under MIT with this source.

## What is here

One flat Horizon SDK package (`api = "0.2"`, built by the Horizon launcher):

| Path | What it is |
|---|---|
| `horizon-mod.toml` | the only manifest and identity (`id = "functionalstorage"`, `version = "0.2.23"`, the `[native]` pin) |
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

The controller extension (`functionalstorage:controller_extension`) is an
access point: link it to a controller with the linking tool (right-click the
controller, then the extension, within range), and its own menu shows the same
aggregation and takes back into the same drawers. Right-clicking it with an
ordinary stack inserts through the controller, as upstream's extension delegates
every slot interaction to it.

## Build and validate

The slice pipeline is hosted (owner ruling 2026-12-15): `ports/tools/gh-slice.sh`
prepares the `test/github-actions-functionalstorage` branch of the author
repository, dispatches the Actions workflow and mirrors the logs. The workflow
runs fmt / clippy / unit tests, the package build twice (byte-identical),
`cargo horizon-mod check` and `fits`, and the full e2e with an inverted SELFTEST
leg; `gh-slice.sh mirror` deploys the `hmod-package-<runid>` artifact to
`functionalstorage.hmod`. Local cargo/build/test/e2e runs are fallback-only
(there is no local slot pipeline at this pin).
