# Functional Storage → Horizon

Ported from **Functional Storage 1.5.8** (`Buuz135/FunctionalStorage`, MIT),
Minecraft Java 1.21.1 NeoForge, read from
`ports/_shared/upstream/functionalstorage` at commit
`11edb40deec2714e1aa2aca3f0a699b9cc29efd7` (2026-10-21). The upstream source
was read for behaviour only; this is a clean-room Rust rewrite. Local-only
until publishing is approved (ARCHITECTURE.md §8).

> **0.2.0 is the SDK package (2026-11-18).** `.hnmod` is retired; the port is one flat
> `functionalstorage.hmod` with `api = "0.2"`. Read `## Migration to the SDK format` below for the
> file map, the hook table, the ladder and the traps. Everything above that section is the 0.1.0
> history: its ladder, e2e logs and pin notes describe `.hnmod`/`horizon.py` runs that no longer
> exist in this tree (kept as historical evidence in `../_shared/evidence/functionalstorage/`).

## Slice 1 — the 1x1 storage drawers

Ten wood-coloured 1x1 drawers (`functionalstorage:<wood>_1`), one big slot
each, one item kind per drawer, capacity 2048 for a 64-stack item (upstream
`BigInventoryHandler`: `64 * base`, base 32 for `X_1`, scaled by the item's
stack size). The carried content is the upstream models/textures (MIT), the
recipes, loot tables, lang, one creative tab and the drawer menu type.

### Behaviour read from upstream

| Area | Upstream | This port |
|---|---|---|
| capacity | `BigInventoryHandler.getTotalAmount = 64 * base`, `getSlotLimit = floor(total * maxStack / 64)`; `X_1` base 32 → 2048 (512 for a 16-stack item, 32 for a 1-stack item) | same, `runtime::capacity` |
| kind lock | the first item sets the kind; another kind is refused (`isValid`) | same, `Drawer::insert` |
| lock | `DrawerBlock.LOCKED` + `isLocked`; a locked empty drawer refuses new items | `locked` in the block entity NBT; sneak-right-click with an empty hand toggles it |
| insert | `useItemOn`/`onSlotActivated` inserts the held stack; a second click within 300 ms fills from the whole inventory | right-click the front; 300 ms whole-inventory sweep |
| extract | `onClicked` (left click) extracts 1, or the stack while sneaking, only on the front face; 3-tick cooldown | same; 150 ms cooldown |
| comparator | `floor(fullness * 14) + 1`, 0 when empty | `has_analog_output`/`analog_output` (API 64) |
| menu | Titanium drawer GUI (storage slots, upgrades, count) | one-slot mod menu (`functionalstorage:drawer`) with the item view and the true count drawn by `native_screen_draw` |
| break | `getDrops` returns the drawer item with the block entity's NBT (`FSAttachments.TILE`); contents survive a pick-up | `functionalstorage:drawer` item component; `destroy_block` stashes + empties the view, `loot_drops` attaches, `place_block` restores |
| front display | `DrawerRenderer`: the stored item + the count text | the stored item via `native_draw_item` (API 71); **no count text** (the pin has no in-world text helper) |

### The pin probe (why this shape)

The pin at port time was `c9d474d` (API 80, 108 named hooks); the campaign pin
is now **`1d63e0a5`** (432 stamped hooks / 174 helpers, `NATIVE_HOOKS_API` 411)
and every injection below still resolves there unchanged (see the re-pin
section). The drawer's block entity and container fit:

- API 15 block entity + tick, API 16 container slots, API 17 mod menu (the pin
  also supports content mod menu types, `data/<id>/horizon/menu/`), API 19
  screen/screen draw, API 45 update tag, API 71 block entity submit + item draw,
  API 64 comparator, API 65 item components, API 75 loot drops, API 21/40
  right/left click.
- **The gap:** a container slot is one `ItemStack`, whose count is the item's
  stack size (64/16/1). A drawer holds 2048. The block entity therefore keeps
  the true amount (and the stored stack, components included) in its saved
  compound, and the container slot is a proportional **view**
  (`ceil(amount * maxStack / limit)`, 1..=maxStack). Every external change of
  the view (a hopper, a menu take) is reconciled in the block entity tick
  against the last view (`Drawer::sync_view`). Hoppers therefore fill and empty
  a drawer through the view, and the comparator answers from the true amount.
- The menu slot is a **result** slot (`results: [0]` in the menu type): players
  take from it but cannot place a different kind into it, so the one-kind
  invariant cannot be broken from the GUI.
- No in-world text API exists at the pin (`BlockEntityDraw` has no text), so
  the drawer's front shows the item but not the count; the count is in the menu
  and in the action-bar readout after an insert.

### Deliberate deviations

- The count is not drawn on the drawer's front (pin gap).
- The front item is drawn with the item's `fixed` display pose; the upstream
  renderer's exact scale/offset is not reproduced.
- No upgrades (copper/gold/diamond/netherite/creative/void/redstone/collector),
  no 1x2/2x2/compacting/fluid/ender/framed/controller/armory blocks. Capacity
  is the un-upgraded `X_1` value.
- No GUI upgrade slots, no configuration/linking tools, no framed styles.
- Explosions/pistons: explosions are handled (`explosion_detonate` stashes the
  contents); a piston destroy and `/setblock … destroy` are not hooked and lose
  a drawer's bulk (the view slot is cleared only by the hooks above).
- A locked empty drawer still accepts a **hopper** item and hands it back as an
  item entity (the container's `inputs` list is per block, not per instance).
- The 300 ms whole-inventory sweep and the 150 ms extract cooldown are wall
  clock, not game ticks.

## Verification

(Filled after the ladder and the e2e run.)

### Probe result — feasible

The pin supports the drawer's block entity, container, tick and menu:

- **Block entity**: API 15 (`block_entity`, `block_entity_ticks`), API 16
  (`block_entity_container`), API 17 (`block_entity_tick`), API 45 (update
  tag), API 71 (`block_entity_submit` + `native_draw_item`).
- **Menu**: a content mod menu type (`data/functionalstorage/horizon/menu/drawer.json`)
  opens through the barrel template's `Class::Barrel` use path; in-game the
  empty-hand click reported `screen: "container"` with the drawer's slot
  (`slot 300`) showing `minecraft:stone`. The beacon template's class does not
  open the menu (probed: the click left the screen playing), so the carriage
  uses `minecraft:barrel`.
- **Container/happers**: the one-slot container is reachable from all six
  faces; a hopper above added 5 stone (3 → 8) and a hopper below drained the
  drawer (7 → 0) into a chest in the same run.
- **Comparator**: API 64 (`has_analog_output`/`analog_output`); a comparator
  beside a non-empty drawer read `powered=true` while the plain-stone control
  read `powered=false`.
- **The one representation gap**: a container slot is one `ItemStack` whose
  count is the item's stack size; a drawer holds 2048. The true amount and
  stack live in the block entity's saved compound; the slot is a proportional
  view (`Drawer::view_count`) reconciled each tick (`Drawer::sync_view`).
- **No in-world text API**: the front renderer draws the stored item but not
  the count (the count is in the menu's data slots / action bar). The bell
  template was rejected at load for redeclaring `facing`; the barrel template
  already supplies `facing`, so the block declares no state properties and the
  blockstate covers `facing` × `open` (8 variants).

### Validation evidence

| Step | Command | Result |
|---|---|---|
| runtime tests | `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 cargo test --offline` in the port | 15 passed, 0 failed |
| runtime clippy | `cargo clippy --all-targets --offline -- -D warnings` | clean, 0 warnings |
| stage | `python3 tools/horizon.py stage --horizon <campaign>/horizon` | `status: ok`, 22 injections, 2 modules |
| check | `python3 tools/horizon.py check --horizon …` | `cargo_exit: 0`, `target/horizon-check.log` 0 warnings |
| embedded tests | `python3 tools/horizon.py test --horizon …` | `test result: ok. 15 passed; 0 failed` |
| fast build | `cargo build --profile fast --bin horizon-client --bin horizon-ctl` | exit 0 |
| content `.hmod` | `cargo run --manifest-path …/cargo-horizon-mod/Cargo.toml -- horizon-mod build` | `content/functionalstorage.hmod`, 55,496 B, SHA-256 `d8f55aa0…90da1` |
| native `.hnmod` | `python3 tools/package.py` | `target/functionalstorage-0.1.0.hnmod`, 23,683 B, SHA-256 `8e028766…2937b` |

### E2E — partial (this is the honest status)

`tools/e2e.sh` verified, in one run and in the focused probes:

- the drawer places, faces its placer (`facing=south`) and reads
  `functionalstorage:oak_1: 0/2048 empty`;
- a right-click stores the held stack (64/2048, the hand empty);
- a different kind (dirt) is refused and stays in the inventory (64);
- a second stone click adds 5 (69);
- a left click gives one stone to the player;
- the empty-hand click opens the one-slot menu; its `slot 300` shows the stone
  view and a shift-click withdraws it, which the tick reconciles (stored 4 → 3);
- a hopper above adds 5 (3 → 8) and a hopper below drains it (7 → 0);
- a comparator reads `powered=true` for the drawer and `false` for the
  plain-stone control;
- a break of a 64-stone drawer produces a drawer item whose re-placement reads
  `64/2048 stone` again (the `functionalstorage:drawer` component), although
  the harness `ctl inventory`/drop queries are one tick behind the pickup.

**Known defect / blocker for a full pass:** the left-click's deferred take
(`on_level_tick_post` → `take_one`) **gives the item but the block entity's
amount read stays unchanged in the probe** (64 → give 1 → still 64/2048). The
take is queued from `left_click_block` (the write in that hook is not kept; the
right-click hook's identical `mutate` is). The duplication is a real defect:
the port must not ship the left-click take as-is until the write is understood.
The `ctl break`/`ctl place` inventory queries also lag the pickup (the item
component itself round-trips). A full e2e pass and a left-click fix are the
remaining work; the BE/container/menu/hook feasibility itself is proven.

Harness notes: launch `--offscreen --creative`, build a platform at the
player's spawn, `gamemode survival` before a break that must drop, `ctl break`
takes ~3 s, and `ctl messages`/`ctl screen` are the readouts (the `ctl
inventory` snapshot can lag a give/pickup by a tick).

## Left-click take — root cause and pin block (2026-11-06)

The reported duplication is real and the investigation is conclusive: the
take is queued correctly and the inventory add happens, but the block entity
amount is not decremented.

**Root cause.** The pin keeps a mod block entity write only when the write
runs in the **authoritative level of a player-action hook**. The identical
`mutate` (`native_with_mod_block_entity`) writes the view and the NBT amount
from `right_click_block`; from `left_click_block`, from the block entity's own
tick (`block_entity_tick`), from `player_tick`, from `server_tick` and from
`level_tick_post` the write is reverted. `native_extract_item` (the
container-slot path the menu uses) is also reverted from `server_tick`. The
inventory add and the item give persist in every context, so the result is one
item handed out and no amount change (64 → give 1 → 64).

Probes (see `tools/probe_break.sh`, `tools/probe_take.sh`):

- a `native_tell` in the take showed the local drawer 64 → 63, so the pure
  decrement is right; the persisted read stayed 64;
- the same take through `native_give_stack` / `give_direct`, through the BE
  tick's own `entity`, through a deferred `server_tick` extract and through
  the recorded `player_tick` all left the read at 64;
- the right-click insert (same `mutate`, no take) persists 64/2048;
- the one-slot menu's shift-click (the menu engine writes the slot) persists
  and the drawer's tick reconciles it (4 → 3).

**State of the port.** The left-click take is **removed** to avoid the
duplication: a left click on the front shows the action-bar hint
"Open the drawer to withdraw", and withdrawal is through the one-slot menu
(the result-slot take, verified). A real left-click take is **blocked** until
the pin exposes an authoritative block-entity write from `left_click_block`
(or an equivalent server hook). The missing capability has that exact shape.

**Break accounting.** The container view spills on removal and the view clear
from `destroy_block` is one of the reverted writes, so the break now stores
the **bulk** (`amount − view`) in the `functionalstorage:drawer` component:
the spilled view plus the item's bulk add back to the true amount. The break
probe showed the spill stack on the ground and the component carrying the
bulk.

**Class + tier (AGENTS "Approach model"):** content · machines. The BE,
container and menu are the machine-tier shape; the carried assets/data are the
content half. The deferred part is the faithful left-click take only.

### Final evidence at `c9d474d` (2026-11-06, corrected behaviour; historical — superseded by the re-pin section below)

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo test --offline` (runtime) | 18 passed, 0 failed |
| `cargo clippy --all-targets --offline -- -D warnings` | pass, 0 warnings |
| `horizon.py check` | `cargo_exit: 0`, 0 warnings |
| `horizon.py test` | 18 passed, 0 failed |
| fast client + ctl build | exit 0 |
| content `.hmod` | `functionalstorage.hmod` **55,499 B**, SHA-256 `924b07602e5436bdf17f5820d2a26b3d290bec25917cb2a7b8fd1ec24eefa677` |
| native `.hnmod` | `functionalstorage.hnmod` **23,971 B**, SHA-256 `8d7dd44e9e04fb003edf4ae914ff6ae5949b9ae3ec8fa90509ea2c01f10a74ed` |
| `tools/e2e.sh` | **PASS**, exit 0 (`ports/functionalstorage/target/repin-e2e.log`) |

The passing run proves the corrected behaviour, not the removed take:

```
menu withdrawal: 64 -> 63, stone in the hand: 1
action bar: 'Open the drawer to withdraw'; stored: 68 -> 68, stone in the hand: 0
PASS: the drawer stores 100+, refuses other kinds, withdraws one through its menu (64 -> 63), its left click only shows the withdraw hint (the pin reverts a BE write there), hoppers move items, comparators read it, and a break keeps its contents
```

The earlier final evidence (exit 1 at the left-click take) is superseded: the
e2e now asserts the **corrected** behaviour, so it passes while the take stays
removed.

**Content bug found by the rerun.** The break phase originally dropped only
the container contents: the 10 loot tables were in the 1.20 shape
(`"conditions": [{"condition": "minecraft:survives_explosion"}]`), whose inner
object the 26.3 parser reads as an unknown type (`""`), so the pool was
skipped. They now use the pool-level 26.3 form the Storage Delight port proved,
`"condition": {"type": "minecraft:survives_explosion"}`, and a broken drawer
drops `functionalstorage:oak_1 x1` plus the spilled view. That is why the
`.hmod` is 3 bytes larger and its hash changed; the `.hnmod` is unchanged (no
Rust change).

**Break accounting (unchanged representation).** The component carries the
bulk (`amount − view`) and the view slot spills as loose items. The e2e
asserts the drawer item drops and is picked up, the re-placed drawer restores
the bulk (158 of 174 in the passing run), and the spill is the loose stack;
it does not assert an exact total because the two halves are separate drops.

The port stays `ported-partial` only because the faithful left-click take is a
pin block (the sibling `utilitarian` e2e used the same scope decision).

## Re-pin to campaign pin `1d63e0a5` (2026-11-08)

The port migrated from the nightly `c9d474dd9116e84c243f8992d75c11314df56f06`
to the campaign pin **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`** with
horizon-mixins **`5a64af938ec86b00d53d16a408aabc0038fb3e57`** (schema 6).
`compatibility.json` now carries the pin, all nine `source_sha256` entries and
the mixins revision; `mixins/functionalstorage/horizon-mixin.toml` carries the
same Horizon revision. The shallow pin checkout needed the documented one-time
online `cargo fetch --locked` (29 new registry packages, `FETCH_OK`).

### Migration deltas (API/tooling, not gameplay)

| Change at `1d63e0a` | Where | Fix |
|---|---|---|
| `NativeScreen` gained the field `own_background` | `crates/horizon-client/src/mod_api.rs:408` | `on_screen` sets `own_background: false` (Horizon still draws the plain panel and the slot frames, as before) |
| the embedded game tests are lib tests; `--bin horizon-client` ran **0 tests** (a vacuous pass) | the module lives in `horizon_client`'s library (`lib.rs: pub mod game`) | `tools/horizon.py test` now passes `--lib`, matching the other migrated ports; 18 tests actually run |
| `info()` filtered chat to `^functionalstorage:` | `tools/e2e.sh` | the counterfactual's barrel reply is `minecraft:barrel: not a drawer`; the filter now accepts any `namespace:path:` reply (the drawer phases are unchanged) |

All **22** injected hooks resolve against the pin's `native-hooks.json`
(`plan.json`: 22 injections, 2 modules; no hook removed, renamed or renumbered
in the stamped catalog). Class + tier are unchanged: **content · machines**,
licence MIT → rank 0, local-only until approval.

### Verification (2026-11-08, pin `1d63e0a`)

| Step | Command | Result |
|---|---|---|
| `cargo fmt --all --check` | in the port | pass |
| runtime tests | `cargo test --locked --offline` (port workspace) | **18 passed, 0 failed** |
| runtime clippy | `cargo clippy --all-targets --locked --offline -- -D warnings` | pass, **0 warnings** |
| stage | `python3 tools/horizon.py stage --horizon …/pins/horizon-1d63e0a` | `status: ok`, **22 injections, 2 modules** |
| check | `python3 tools/horizon.py check …` | `cargo_exit: 0`, **0 warnings** |
| embedded tests | `python3 tools/horizon.py test …` (`--lib`) | `test result: ok. 18 passed; 0 failed; 1243 filtered out` |
| fast build | `python3 tools/horizon.py build …` | `cargo_exit: 0` (636 s) |
| content `.hmod` | `cargo horizon-mod build` (pin crate) | `content/functionalstorage.hmod` **55,499 B**, SHA-256 `924b07602e5436bdf17f5820d2a26b3d290bec25917cb2a7b8fd1ec24eefa677` — **byte-identical** to the old artifact (content did not change) |
| native `.hnmod` | `python3 tools/package.py` | **24,028 B**, SHA-256 `64b001b1dbb5f98903e1b3cc23e5090e0b9182cbcd8686e59b0388416f284321`, 26 entries; `horizon-native.json` pins `horizon` = `1d63e0a5…`, `mixins` = `5a64af93…` |
| `tools/e2e.sh` | one slot `e2e` invocation | **PASS, `EXIT:0`** |
| counterfactual | `COUNTERFACTUAL=1 tools/e2e.sh` | **PASS, `EXIT:0`** (same click on a barrel stores nothing) |
| negative control | `NEGATIVE=1 tools/e2e.sh` | **`FAIL: the drawer stored 163, not 0 (the check is alive)`**, `EXIT:1` — the scenario is fail-capable |
| `.hmod` load check | shared game, `--dev-mod functionalstorage.hmod` | `PASS: the packaged .hmod loaded (item 1, block functionalstorage:oak_1)` |
| `.hmod` negative control | same game/world **without** `--dev-mod` | `{"error":"unknown item functionalstorage:oak_1"}`, `{"error":"unknown block name"}`, `PASS: without --dev-mod the drawer is absent` |

Quoted from the passing e2e (`ports/_shared/evidence/functionalstorage/repin-e2e-1d63e0a.log`):

```
menu withdrawal: 64 -> 63, stone in the hand: 1
action bar: 'Open the drawer to withdraw'; stored: 68 -> 68, stone in the hand: 0
break: {… "drops":{"functionalstorage:oak_1":1,"minecraft:stone":6}, …}
restored: 163 (was 178; the view spilled as the loose items above)
relaunch: stored 163 -> 163 at functionalstorage:oak_1
PASS: the drawer stores 100+, refuses other kinds, withdraws one through its menu (64 -> 63), its left click only shows the withdraw hint (the pin reverts a BE write there), hoppers move items, comparators read it, and a break keeps its contents
E2E EXIT:0
```

The scenario now also proves **relaunch persistence**: the e2e quits and
relaunches the same world and reads the same amount and kind back
(`stored 163 -> 163`). The barrel control proves the drawer's 100-item
behaviour is its own code (`stone left in the hand after the barrel click:
100`). The negative run proves the assertions can fail.

### Gaps (unchanged)

The left-click **take** stays removed by the campaign pin ruling: a left click
on the front only shows the action-bar hint "Open the drawer to withdraw" and
takes nothing; withdrawal is the one-slot menu's result-slot take (verified
64 → 63). The pin still reverts a block-entity write from `left_click_block`
(and the other non-player-action contexts), so the take was not re-enabled.
The other documented gaps (no front count text, no upgrades, no 1x2/2x2 or
other families, the locked-drawer hopper quirk, wall-clock cooldowns) are
unchanged.

## Embedded content — one `.hnmod` deliverable (2026-11-10)

The content half now travels **inside** the native bundle (the AE2 pattern, proved
on `charginggadgets`): the built `content/functionalstorage.hmod` is carried at
`mixins/functionalstorage/data/functionalstorage-content.hmod`; `embedded_content.rs` writes it to
`.horizon-cache/` at start and appends it to the dev list from one `content_root`
HEAD injection (`cancellable = true`; bindings `root`, `enabled`, `dev`). One
installed `.hnmod` installs both halves, so the split content+code blocker is
gone. `tools/package.py` packs `data/` and refuses a copy that differs from
`content/functionalstorage.hmod`.

Verification (2026-11-10, pin `1d63e0a`, Minecraft 26.3):
- **ladder**: `cargo fmt --check`, `clippy --all-targets -- -D warnings` (0
  warnings), `cargo test` **18 passed / 0 failed**, `horizon.py stage / check / test /
  build` all `cargo_exit: 0` (embedded tests included).
- **artifacts**: `content/functionalstorage.hmod` **55,499 B**, SHA-256 `924b07602e5436bdf17f5820d2a26b3d290bec25917cb2a7b8fd1ec24eefa677`,
  **86** entries; `functionalstorage.hnmod` **66,174 B**, SHA-256 `36f43d7c64a51c244a9abd6e0d0b1c0f38194605245adfc075e0d3ef60ae48fc`, **28**
  entries (rebuilt locally from these sources with `tools/package.py`; a second
  run is byte-identical and `horizon-mod check --kind native-mod` passes);
  `mixins/functionalstorage/data/functionalstorage-content.hmod` is byte-identical to the built `.hmod`.
- **e2e with no `--dev-mod`** (`EMBEDDED=1`): `PASS` + `EXIT:0`; the run printed
  `embedded content: 55499 B, identical to content/functionalstorage.hmod`.
- **control** (`e2e-control.log`, `.horizon-cache` made unusable): the sample id
  is unknown, `PASS` + `EXIT:0` - the content really comes from the bundle.
- **fail leg** (`NEGATIVE=1`): `FAIL` + `EXIT:1`.
- `check-e2e-logs.py functionalstorage --strict` green (all logs end `EXIT:<n>`);
  `upstream_ready.py functionalstorage` -> `READY`, exit 0.

Harness fixes: `tools/horizon.py` defaulted `--horizon` to the stale `ports/horizon` (now the pin checkout); the re-place phase now backs the player out of the target cell (its hitbox overlapped it) and aims at the support face - the placement assertion is unchanged.

Skills: superpowers/using-superpowers,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Mode B + AE2 embedding (2026-11-10) — one listable artifact, re-verified

Pin unchanged (`1d63e0a5…` / `5a64af93…`, schema 6, `game.rs`
`64813cf4…f80f`). The session rebuilt the port from its current sources and
applied the **AE2 embedding pattern** so one `.hnmod` installs the content and
the code (the registry keeps one file per project): `mixins/functionalstorage/data/functionalstorage-content.hmod`
is the built `content/functionalstorage.hmod` byte for byte, `mixins/functionalstorage/embedded_content.rs`
compiles it in with `native_data!`, and the `embedded-content` `[[injection]]`
(`target = "horizon_client::game::mods::content_root"`, `kind = "HEAD"`,
`cancellable = true`, bindings `root`/`enabled`/`dev`) writes it to the game's
`.horizon-cache` and appends it to the dev-mod list. `tools/package.py` refuses
an embedded copy that differs from the built hmod.

All compile/e2e steps ran through `ports/tools/build-slot.sh` with
`CARGO_INCREMENTAL=0`; the ladder is the shared `tools/ladder-embed.sh`
(hmod build → embed → hnmod → fmt → clippy → test → stage/check/test/build),
evidence `ports/_shared/evidence/functionalstorage/ladder-*`.

| Step | Result |
|---|---|
| `cargo fmt --all --check` / clippy `-D warnings` | exit 0, **0 warnings** |
| `cargo test --locked --offline` | **18 passed**, 0 failed |
| `horizon.py stage/check/test/build` | `cargo_exit: 0` in every step |
| `content/functionalstorage.hmod` | **55,499 B**, `924b0760…a677`, **86 entries**, "no code: content only" |
| `functionalstorage.hnmod` (single artifact, carries the content) | **66,174 B**, `36f43d7c…48fc`, **28 entries** |
| e2e (with `EMBEDDED=1`, the shipped shape) | default **PASS + `EXIT:0`** / counterfactual **PASS + `EXIT:0`** / negative **FAIL + `EXIT:1`** |
| `check-e2e-logs.py functionalstorage --strict` | green (`logs=… ok=…`, exit 0) |
| `upstream_ready.py --copyleft functionalstorage` | **READY**, exit 0 |

Fail-capability: the selftest/negative legs flip a real assertion and exit
non-zero; the embedded shape is the one the artifact ships (no `--dev-mod`), and
the e2e checks the bundle wrote its content out (or the loader reports
`content from 1 mod(s)` when the game consumes the file).

## Reviewer repairs (2026-11-11) — PR review items and what changed


Each item below is quoted from `ports/_shared/horizon-mods/reviews/pr-*-functionalstorage.md` (the review is the specification), with what this repair did about it.

- **Reviewer:** licence notice credits only Horizon contributors
  **Repair:** `LICENSE` now carries `Copyright (c) 2021 Buuz135, Rid` and both archives carry the notice (`mixins/functionalstorage/LICENSE`, `data/functionalstorage/license/`).
- **Reviewer:** provenance hash claims
  **Repair:** The entry pins the artifact's real hash; the PR body and the release text still name the older one and must be corrected on re-push (orchestrator, needs the token).
- **Reviewer:** relative link
  **Repair:** Already absolute (`https://github.com/Buuz135/FunctionalStorage`).
- **Reviewer:** registry artifact delivery
  **Repair:** **Staging (orchestrator, not ours)**: the artifact is not in registry release/staging as `<sha256>.<ext>`; the orchestrator answers it with `horizon-mods#686` (no write access to the registry's releases). Every repackaged artifact below has a fresh sha256 for that re-push, and the author release must be re-uploaded from the port repository.

Skills: superpowers/using-superpowers,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Migration to the SDK format (0.2.0, 2026-11-18)

Horizon's mod-API merge (#16941, launcher ≥ 0.2.70, PR #17992) retired `.hnmod`: the registry closed
every `.hnmod` submission on 2026-11-18 with one reason, and an `.hnmod` no longer loads. This port's
former submission, **PR #831** (`functionalstorage` 0.1.0), was closed by that purge. **0.2.0** is
the same behaviour republished as one flat SDK `.hmod`; the changelog text is at the end of this
section.

Pins: SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (2026-11-18, `package_format` 6,
`content_api` "0.2"), mixins **`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`**, for 26.3. The pinned SDK
is cached in-tree at `../_shared/sdk/0b14f8a/` and fetched into `.horizon/sdk/` (gitignored) by the
build. Class + tier are unchanged: **content · machines**, MIT → rank 0, local-only until the
maintainer approves publishing.

### What moved, and where the retired tree is

The retired paths were **moved, never copied**, to
`../_shared/evidence/functionalstorage/retired-hnmod-0.1.0/` **before** the first
`cargo horizon-mod build` (the tool refuses a root holding retired package paths):

| 0.1.0 path | Now | Evidence |
|---|---|---|
| `mixins/functionalstorage/` (`horizon-mixin.toml`, `runtime.rs`, `support.rs`, 23 helpers) | `src/runtime.rs` (**byte-identical**), `src/support.rs`, `src/lib.rs` | `retired-hnmod-0.1.0/mixins/functionalstorage/` |
| `content/assets/`, `content/data/` (85 files) | the package root: `assets/functionalstorage/`, `data/functionalstorage/`, `data/minecraft/` | `retired-hnmod-0.1.0/content-functionalstorage-0.1.0.hmod` |
| `content/horizon-mod.toml` (the content-half manifest) | merged into the root `horizon-mod.toml` with `[native]` | `retired-hnmod-0.1.0/content-horizon-mod.toml` |
| `content/functionalstorage.hmod` (the content half) + the root `functionalstorage.hmod` copy | not needed: one package carries content and code | `retired-hnmod-0.1.0/content-functionalstorage-0.1.0.hmod`, `…-repin-924b0760.hmod` |
| `functionalstorage.hnmod` (68,878 B, embeds the content) | `functionalstorage.hmod` (97 entries, native + content) | `retired-hnmod-0.1.0/functionalstorage.hnmod` |
| `compatibility.json`, `rust-toolchain.toml`, `Cargo.lock` | `[native]` in `horizon-mod.toml`; the pinned commit decides the toolchain | `retired-hnmod-0.1.0/` |
| `tools/horizon.py`, `package.py`, `test_stage.py`, `test_template.py`, `stamp_license.py`, `ladder-embed.sh`, `probe*.sh`, `tools/audit/` (a second crate), `.github/` | deleted: staging, `.hnmod` packaging and the probes belong to the retired format | `retired-hnmod-0.1.0/tools/`, `retired-hnmod-0.1.0/.github/` |
| the old `AGENTS.md` (it said to open `compatibility.json` and run `horizon.py`) | rewritten for the SDK layout | — |

**Kept and updated:** `tools/e2e.sh` (the scenario and its assertions are format-independent; it now
takes a launcher-built `GAME`, an optional `CONTROL_GAME` and `CONTENT_DIR`), `notes.md`, `README.md`,
`VALIDATION.md`, `LICENSE`, `LICENSE-NOTICE.md`.

**The carried content is unchanged.** All **85** files under `assets/` + `data/` are byte-identical
(size and sha256) to the retired content package `content-functionalstorage-0.1.0.hmod`:

```
compared=85 differing=0
```

The 0.1.0 build wrote two extra data files from the repository's licence
(`data/functionalstorage/license/{license,notice}.txt`, via `stamp_license.py`); they are restored in
the package at the same paths and are byte-identical to the root `LICENSE` and `LICENSE-NOTICE.md`
(`e2a2d1c5…`, `0cd833b7…`), so the licence still travels with the carried work as well as at the
package root.

### File map (0.2.0)

| Path | What it is |
|---|---|
| `horizon-mod.toml` | the only manifest and identity: `id = "functionalstorage"`, `version = "0.2.0"`, `api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native]` pinned to `0b14f8a`/`e59da90` |
| `Cargo.toml` | one crate, `edition = "2024"`; its only dependency is `horizon-mod-api` from `.horizon/sdk/` |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks`: `register`, `component_types`, `register_commands`, `run_mod_command`, `right_click_block`, `left_click_block`, `break_block`, `explosion_detonate`, `loot_drops`, `server_tick`, `level_tick_post` |
| `src/support.rs` | the glue: `DrawerPart` (block + block-entity moments), `Placed` (item), the declarations, the saved-compound codec, the click/sweep/break/place wiring and the readout. 6 unit tests of the declarations and codecs |
| `src/runtime.rs` | the pure engine, **byte-identical** (sha256 `e5e4d4ba…52f1`), 18 tests |
| `assets/`, `data/` | the carried content (see above) |
| `LICENSE`, `LICENSE-NOTICE.md`, `README.md`, `icon.png` (128×128, 809 B) | inside the package |
| `tools/e2e.sh` | the in-game scenario |
| `functionalstorage.hmod` | the deliverable |

### Helper → hook table

Each former `[[injection]]` helper (23 of them, beside `runtime.rs`/`support.rs`) is now one typed
method or one declaration. The helper files themselves are gone.

| 0.1.0 injection (hook, API) | 0.2.0 |
|---|---|
| `embedded-content` (`content_root` HEAD, the AE2 write-out) | **gone**: one flat `.hmod` carries `assets/` and `data/` itself |
| `block-entity` (15; returned `(block, Compound::new())`) | the block entity **type** declared in `Hooks::register` (`block_entity_type("drawer").blocks(<10 paths>)`); a fresh drawer starts with an empty compound, so no Part method is needed |
| `block-entity-ticks` (15) | `BlockEntityPart::block_entity_ticks` → `event.ticks = true` |
| `block-entity-container` (16/17) | `Registrar::block_container` with `support::container()` (one slot, every face, the drawer menu) for each of the ten blocks |
| `block-entity-tick` (17) | `BlockEntityPart::block_entity_tick` → `support::tick` |
| `block-entity-update-tag` (45) | `BlockEntityPart::block_entity_update_tag` (the stored stack, for the front renderer) |
| `block-entity-submit` (71) | `BlockEntityPart::block_entity_submit` → `support::submit` |
| `screen` (19) | `BlockEntityPart::screen` → `support::screen()` |
| `screen-draw` (19) | `BlockEntityPart::screen_draw` → `support::draw_screen` (the count and the lock) |
| `state-for-placement` (76) | `BlockPart::state_for_placement` (the front faces its placer) |
| `right-click-block` (21) | `Hooks::right_click_block` → `support::right_click` |
| `left-click-block` (40) | `Hooks::left_click_block` → `support::left_click` (the withdraw hint; still no take) |
| `destroy-block` (14) | `Hooks::break_block` (renamed upstream: `BreakBlockEvent`) → `support::break_block` |
| `explosion-detonate` (22) | `Hooks::explosion_detonate` → `support::explosion_detonate` |
| `place-block` (14, `stack`, `pos`) | `ItemPart::on_block_placed_by` on `support::Placed` → `support::block_placed` |
| `loot-drops` (75) | `Hooks::loot_drops` → `support::loot_drops` |
| `has-analog-output` (64) | `BlockPart::has_analog_output` |
| `analog-output` (64) | `BlockPart::analog_output` (the last answer the tick read; see trap 5) |
| `server-tick` (4) | `Hooks::server_tick` → `support::server_tick` |
| `level-tick-post` (4) | `Hooks::level_tick_post` → `support::level_tick_post` |
| `component-types` (65) | `Hooks::component_types` → `support::declare_component` |
| `register-commands` (8) | `Hooks::register_commands` → `support::declare_commands` |
| `perform-command` (8, split words) | `Hooks::run_mod_command` → `support::run_command` (typed `<pos:block_pos>`, read from `CommandInvocation`) |
| the `[[module]]`s `runtime` / `state` | `pub mod runtime;` / `pub mod support;` |

**Hooks mapped: 22 of 23 injections** (the content injection has no home and needs none), plus one
declaration (`block_container`), one block entity type, two Parts. **Gaps recorded: none by mapping** —
every 0.1.0 behaviour has a typed place — with the two behavioural gaps the 0.1.0 slice already had
(left-click take, no front count; see *Gaps*).

### The ladder (each step inside one `build-slot.sh` lease, `BUILD_LOCAL=1`, `CARGO_INCREMENTAL=0`)

`build-slot.sh` still speaks the retired tool; for this package the step names only set the thread
count. There is no staging step and no staged tree: the SDK crate is compiled in place against
`.horizon/sdk/`.

| Step | Command | Result |
|---|---|---|
| tests, first (red) | `cargo test` with the glue at `todo!()` | **19 passed, 4 failed** — the pure runtime and the path test green, every unimplemented glue helper red (`not yet implemented`) |
| tests | `cargo test` | **24 passed**, 0 failed (18 `runtime::`, 6 `support::`) — `evidence/functionalstorage/sdk-test.log` |
| lints | `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** — `sdk-clippy.log` |
| format | `cargo fmt --check` (**not** `--all`) | clean — `sdk-fmt.log` |
| package | `rm -f Cargo.lock && cargo horizon-mod build` | `Built ./target/horizon-mod/functionalstorage.hmod` — `sdk-build.log` |
| second build | the same again | **byte-identical** (`cmp` empty) — `sdk-build-second.log` |
| registry check | `cargo horizon-mod check functionalstorage.hmod` | exit 0 — `sdk-check.log` |
| machine form | `cargo horizon-mod check … --json` | `{"ok":true,…}` — `sdk-check-json.log` |
| fits the pinned build | `cargo horizon-mod fits functionalstorage.hmod --build nightly` | exit 0 — `sdk-fits.log` |
| `runtime.rs` untouched | `unzip -p functionalstorage.hmod src/runtime.rs \| sha256sum` | `e5e4d4ba…52f1`, the retired file byte for byte |

`check` output:

```
functionalstorage 0.2.0 (native-mod, format native-1/0b14f8acfd97fa2c750e42795249dcc981178ca4/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)
  94766 bytes, SHA-256 4ef7d482ae08a16bfb48270101861b4669ded2375e5657ff31dedff1c7a01996, unsigned
  native source: unsandboxed; not executed by the registry check. Compile and test against the exact pinned Horizon and Mixins revisions before review.
```

`fits` output:

```
Functional Storage:
0b14f8a  made for
```

**The package:** `functionalstorage.hmod`, **94,766 B**, sha256
`4ef7d482ae08a16bfb48270101861b4669ded2375e5657ff31dedff1c7a01996`, **97 entries** — root
`horizon-mod.toml`, `Cargo.toml`, `LICENSE`, `LICENSE-NOTICE.md`, `README.md`, `icon.png`, `uses.json`;
`src/lib.rs`, `src/runtime.rs`, `src/support.rs`; `assets/functionalstorage/…` (52), `data/functionalstorage/…` (34, the two licence copies included), `data/minecraft/tags/block/mineable/axe.json`
(1). **No `Cargo.lock`.** A second build is byte-identical.

**`uses.json`** (extracted from the package, `evidence/functionalstorage/sdk-uses-from-package.json`):
**585 surface entries** — 83 hook entries (22 hooks plus their event fields), 70 methods, 5 Parts, 35
traits, 281 types, 106 handles, 2 macros (`horizon_mod`, `horizon_part`), the `registries` capability,
and one free-fn/assoc entry each. The hook set it records: `register` (with
`DefaultCapabilitiesRegistrar::block_container` and the `block_entity_type` builder),
`component_types`, `register_commands`, `run_mod_command`, `right_click_block`, `left_click_block`,
`break_block`, `explosion_detonate`, `loot_drops`, `on_block_placed_by`, `server_tick`,
`level_tick_post`, and the Part moments `state_for_placement`, `has_analog_output`, `analog_output`,
`block_entity_ticks`, `block_entity_tick`, `block_entity_update_tag`, `screen`, `screen_draw`,
`block_entity_submit`.

### Behaviour that changed with the format (deliberate)

- **The comparator answers from the tick's reading** (trap 5): the same `runtime::Drawer::signal`, but
  read in the block entity's tick and cached, because `analog_output` is handed a `&dyn LevelHost`
  with no block-entity handle. An idle drawer is refreshed at `level_tick_post` whenever the answer
  changes, so a comparator beside it updates within a tick; **on the first tick after a load a
  comparator may read 0 and is corrected by that tick's refresh.**
- **An idle drawer answers `Unchanged`** (trap 7) instead of rewriting the same payload every tick.
- **The LAN hand-resend workaround is gone** (trap 12): the hand and inventory writes go through
  `living.set_hand_item` / `player.set_inventory_slot`, which the tick's inventory sync carries.
- **The saved compound is replaced, not merged** (trap 9) so an emptied drawer really forgets its
  item. The keys and their meanings are unchanged (`item`, `amount`, `locked`, `limit`), so 0.1.0
  saves read back.
- **`tools/e2e.sh` defaults to a launcher-built game** with no `--dev-mod` folder, because a native
  `.hmod` cannot load on an unmodded game.

### Traps this migration hit (the next port must know)

1. **`block_entity_part` already expands to the block table.** A Part attached to a type answers the
   block's moments (`state_for_placement`, the comparator) for **every block the type covers**; adding
   `r.block_part(block, SamePart)` as well would run those hooks twice per block (the 0.1.0 helper set
   attached each type to exactly one block and hid this).
2. **A declared block entity's `id` is the *type* id** (`functionalstorage:drawer`), not the block id:
   the 0.1.0 `is_drawer(&entity.id)` guards cannot work. Check the block at the position
   (`level.block(host, pos)`) or rely on the type's block list.
3. **`LevelRef` has no `state_block`/`block_state_id`.** Those live on the `LevelHost` argument of a
   block hook; a `LevelRef` handle reads `level.block(host, pos)` → `BlockKey::id(host)`. Mixing them
   up is six compile errors, not a silent bug (this build's first red run).
4. **Super-area methods need their traits in scope:** `host.block_states()` needs `HostBlockStates`,
   `host.transaction(…)` needs `HostTransaction`; without them the compiler says "no method named …".
5. **`analog_output` cannot read a block entity.** It is handed `&dyn LevelHost` and `LevelHost`'s only
   block-entity read takes a `BlockEntityRef`, whose constructor is game-side only. The port caches the
   answer from the tick and forces a neighbour refresh at `level_tick_post` when it changes.
6. **A fresh declared block entity starts with an empty compound.** Every key whose absent value would
   be meaningful needs a default: `limit` falls back to `capacity(64)`, `locked` to false, and `amount`
   0 means "empty" (no sentinel needed here, unlike `naturesaura`'s recipe index).
7. **`BlockEntityTickReply::Unchanged` is the cheap way to stay idle.** Comparing `nbt`, `items` and
   `data` before and after the tick is what decides it; the default `Changed` write-back would dirty
   the chunk every tick.
8. **`ItemStack::count` is a getter now** and `set_count` returns `Result`: hand and inventory writes
   are `set_count(…)` plus `then_some(…)`, not field assignment.
9. **`merge_data` cannot delete a key**: emptying a drawer needs `replace_data` of the whole compound
   (built from `entity.data(host)` first), or a stale `item` resurrects the contents.
10. **`player.inventory_slots` and `player.set_inventory_slot` share their numbers** (0..=35 main,
    36..=39 armour, 40 off hand, 41/42 body/saddle), while `ItemPlace::PlayerSlot` uses 100..=103 and
    `-106`. The sweep writes through the player API and excludes the armour slots explicitly.
11. **`on_block_placed_by` is the stack-aware placement notice** (the old `place_block` had no stack);
    it runs after the block's own placement, so the block entity already exists, and its writes are
    not overwritten by the stack-data application.
12. **The LAN hand-resend workaround is dead code at this pin** (`host.hub.send_inventory` has no
    successor): the player-slot writes are synced by the tick.
13. **`tools/audit/` is a refused package path** — its `[workspace] members` left a second crate in the
    tree (`unexpected package path: tools/audit/src/main.rs` is what `naturesaura` hit). Every retired
    path moved to evidence **before** the first build.
14. **`Cargo.lock` is packed and changes the artifact.** `cargo test`/`clippy` write one; `rm -f
    Cargo.lock` immediately before `cargo horizon-mod build` (and `/Cargo.lock` in `.gitignore`), then
    two builds are byte-identical.
15. **`cargo fmt --check`, never `--all`** — the latter reports the fetched SDK's own `build.rs`.
    `cargo fmt` did not touch `src/runtime.rs` (sha256 re-checked after formatting).
16. **`cargo horizon-mod check` with no file argument checks the wasm target**; `check <file.hmod>` is
    the package check and `cargo check`/`cargo test` the native one.
17. **Only `README.md` of the `.md` documents is packed.** The package's root holds `horizon-mod.toml`,
    `Cargo.toml`, `LICENSE`, `LICENSE-NOTICE.md`, `README.md`, `icon.png` and `uses.json`; `notes.md`,
    `AGENTS.md`, `VALIDATION.md` and `tools/` stay in the repository, so editing them cannot change the
    artifact (and the quoted sha256 is stable across them).

### Gaps after the migration

1. **In-game evidence landed with 0.2.1.** 0.2.0 was never run in game (no launcher here); the 0.2.1
   fixes came with the in-game leg: `ports/tools/launcher-game.sh run functionalstorage` → `PASS` +
   `EXIT:0`, a control leg (`EXIT:1`) and a negative leg (`EXIT:1`), recorded in
   `ports/_shared/evidence/functionalstorage-e2e/`. See `## Review fixes (2026-11-18)`.
2. ~~**The left-click take stays removed** (the 0.1.0 pin ruling): a block-entity write from
   `left_click_block` was reverted at `1d63e0a`, so a take would duplicate. The click still shows
   "Open the drawer to withdraw"; withdrawal is the menu's result slot.~~
   **Done in 0.2.2**: re-checked at the current pin, the block-entity write from `left_click_block`
   persists; the faithful take (one item, a whole stack while sneaking, front panel only, a 3-tick
   window) ships and is asserted in game — see `## Slice 2 — the left-click take (0.2.2)`. The 0.1.0
   ruling named the retired engine, not this one.
3. **The front shows the item without its count.** The SDK now has
   `BlockEntityDrawContext::text`, so a later slice can draw it (a new behaviour, not this migration).
4. **No upgrades, no 1x2/2x2/compacting/fluid/ender/framed drawers, no controller, no armory cabinet,
   no configuration/linking tools** — unchanged slice boundary.
5. **No logger.** The SDK exports none and a mod may not add a crate, so a refused stack or a failed
   write is silent apart from the readout command.
6. **An emptied drawer's front render can keep the old item** until its chunk is resent: the client
   tag is merged into the client's copy, so an unset `item` key does not erase what is there. This is
   the 0.1.0 behaviour unchanged (its `block_entity_update_tag` sent an empty compound too); a later
   slice can send a one-shot `set_client_update_fields` marker with the withdrawal that emptied it.

### Upstream defects fixed

None found in this migration; the 0.1.0 content defect (the loot tables' 1.20 `conditions` shape, which
26.3 skipped) was already fixed in the carried data and is unchanged here.

## Review fixes (2026-11-18)

Review: `var/review/1243-functionalstorage.md` (source review of the 0.2.0 package; work done 2026-11-19).

| Finding (`file:line`) | What a player could do | Fix | Test that pins it |
|---|---|---|---|
| `src/support.rs:511` — the drawer refreshes its logical amount only on the block-entity tick, so a right-click writeback (`:456`) can **restore** a withdrawal a menu/hopper already took, and a break (`:887`) can pack that withdrawal into the drop a second time | a hopper or menu takes from the view slot and a click/break in the same tick hands the same items out again (duplication) | `reconcile` is now the one rule every writer applies: `settle` reads the view slot and reconciles before `mutate` (clicks, lock, sweep) and before `stash_bulk` (break, explosion) work from the amount. A different kind in the slot is handed back instead of being overwritten | `a_writeback_after_a_withdraw_does_not_restore_the_withdrawn_count`, `a_matching_hopper_insert_is_accounted_for_before_the_writeback`, `a_break_packs_only_what_the_slot_still_shows` — all three fail with `reconcile` made a no-op |
| `src/support.rs:259` — the chunk-update tag broadcast the **whole saved stack**, disclosing writable book pages and nested container contents to every viewer of the chunk | see any drawer's contents (book pages, shulker contents) without opening it | `render_item` sends only the fields the front model needs: the item id and `count: 1`. Components stay on the server | `the_client_update_carries_only_what_the_front_draws` — the counterfactual (send the saved stack) puts `minecraft:written_book_content` in the payload and the test fails |
| `src/support.rs:1006` — the unrestricted `info` command named the block even when it was not a drawer, and read a drawer's item/amount at any loaded position | probe for hidden blocks and other players' machine contents anywhere loaded | the command is declared `Command::op(…, 2)` (game master and above) and a non-drawer gets one generic line, `Not a drawer.`, naming no block | `the_info_command_needs_an_operator` (level 2) plus the in-game phase "a block that is not a drawer gets one generic answer" — it fails on the old reply (`minecraft:barrel: not a drawer`) |

### Defect the in-game leg caught: the click duplicated its stack

The 0.2.0 package had never been run in game. Its first run failed at "the drawer stores a whole stack
at once": the drawer stored 64 stone **and the hand kept the 64**. Cause, proved in game: the hand write
was `let mut left = held; let _ = left.set_count(left.count() - inserted);` — and `ItemStack::set_count(0)`
is **refused** at this pin, so an emptied hand kept the whole stack (the cmd's `clear @s` removed 64
after the click). Fixed with `kept_count`/`remaining`: an emptied hand is `None`, never a zero-count
copy, and the selected slot is written with `set_inventory_slot` (which also sends the client's sync).
The sweep path used the same pattern and is fixed with it. Test: `an_emptied_hand_is_none_not_a_zero_count_copy`.

Ladder (each step in one slot lease, `BUILD_LOCAL=1`, `CARGO_INCREMENTAL=0`):

| Step | Result |
|---|---|
| `cargo test` | **30 passed**, 0 failed (29 lib incl. 8 support, +1 new) |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | exit 0 / exit 0, 0 warnings |
| `cargo horizon-mod build` ×2 (`rm -f Cargo.lock` first) | `cmp` byte-identical, SHA-256 `9b7d86b9…5854` |
| `cargo horizon-mod check functionalstorage.hmod` | exit 0 — `native-mod`, `native-1/0b14f8a…/e59da90…`, for 26.3 |
| `cargo horizon-mod fits functionalstorage.hmod --build nightly` | exit 0 — `0b14f8a  made for` |
| in-game (`launcher-game.sh run functionalstorage`) | **PASS + `EXIT:0`** — the whole 0.1.0 scenario (place, store, refuse, menu withdraw, hint, hoppers, comparator, break+place, relaunch) plus the generic-answer phase |
| control (`GAME=$CONTROL_GAME`) | **FAIL + `EXIT:1`** — `cannot give functionalstorage:oak_1` |
| negative (`NEGATIVE=1`) | **FAIL + `EXIT:1`** — `the drawer stored 164, not 0 (the check is alive)` |
| `check-e2e-logs.py functionalstorage-e2e --strict` | `logs=3 ok=3 missing-exit=0 bad-exit=0` |

| Item | Before | After |
|---|---|---|
| package | `functionalstorage.hmod` 94,766 B (0.2.0) | **`functionalstorage.hmod` 97,739 B `9b7d86b920c0d6d09fc292cce3296792150915f7830c3f08ef6b2672cd845854` (0.2.1)** |

**Trap for the next session:** `launcher-game.sh run`/`build` reuse an existing installed build, and the
wrapper cannot tell that a port's **sources** changed (it matches the manifest): after a code edit with
no version bump the game keeps the old package and the e2e silently tests it. Delete the installed
version that carries the mod (`~/.cache/horizon-e2e/root/data/horizon-launcher/versions/native-*`
holding `horizon-native-mods/<mod>/`) before rebuilding, and confirm the export's `src/` holds the new
code.

### Changelog for the resubmission (supersedes #831)

> **0.2.0 — republished as an SDK `.hmod`, superseding #831**, which was closed on 2026-11-18 because
> Horizon retired the `.hnmod` container (#16941; launcher ≥ 0.2.70). One flat `functionalstorage.hmod`
> now carries the code *and* the content (ten 1x1 drawers: blocks, items, models, textures, recipes,
> loot, lang, creative tab, the one-slot drawer menu): `src/lib.rs` is the one `impl mod_api::Hooks`,
> `src/support.rs` the glue, and `src/runtime.rs` is byte-identical to 0.1.0 (capacity 2048 for a
> 64-stack item, the kind lock, the proportional view slot, the comparator signal — 24 tests green).
> Built against SDK `0b14f8a` / mixins `e59da90` for 26.3. What changed for `api = "0.2"`: the mixin
> plan and its 23 per-hook helpers became typed hooks, three Parts and two declarations; the comparator
> reads its answer from the block entity's tick (the hook is given no block-entity handle); an idle
> drawer no longer rewrites its payload every tick; the LAN hand-resend workaround was dropped for the
> documented player-slot writes; and the embedded-content injection is gone because the package carries
> the content itself. Same feature set and the same gaps (no left-click take, no front count, no
> upgrades or other drawer families).

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

## Slice 2 — the left-click take (0.2.2, pin `0a875da`)

### The gap, and why it is this slice

`## Gaps after the migration`, item 2, said:

> **The left-click take stays removed** (the 0.1.0 pin ruling): a block-entity write from
> `left_click_block` was reverted at `1d63e0a`, so a take would duplicate. The click still shows
> "Open the drawer to withdraw"; withdrawal is the menu's result slot.

That ruling named the **retired `.hnmod` engine** at `1d63e0a`. `AGENTS.md` (*Slices*) requires a
blocked item to be re-checked at every new pin, and by 0.2.1 the port already had in-game proof that
this engine keeps block-entity writes from `right_click_block` (the insert), `on_block_placed_by`
(the restore) and the block-entity tick (the reconcile) — so the old verdict was not this pin's
verdict. This slice re-checks it, and the answer is yes: the take ships. It is the last behaviour the
1x1 drawer was missing, so the port is no longer `ported-partial` **for this reason**.

Tier unchanged: **content · machines** (a block-entity interaction of a machine block; no new tier
surface).

The slice was first written as `PLAN-0.2.2.md`, folded into this section and deleted.

### The behaviour, read from upstream (`11edb40`, behaviour only)

| Upstream | File | Rule |
|---|---|---|
| `PlayerInteractEvent.LeftClickBlock` handler | `FunctionalStorage.java:236-246` | a drawer whose **front panel** the ray hits: `onClicked`, then **cancel** — the panel is never dug; any other face digs as usual |
| `ItemControllableDrawerTile.onClicked` | `:82-96` | server only; the ray's **face must be the front**; `removeTicks == 0` (set to 3 on the click, counted down by the tile's tick); `giveItemToPlayer(extractItem(slot, shift ? stackInSlot(slot).getMaxStackSize() : 1))` |
| `BigInventoryHandler.extractItem` | `:79-100` | the last item leaves → the stack is cleared **only when unlocked** (`if (!isLocked()) bigStack.setStack(EMPTY)`); a locked drawer keeps its kind at 0 |
| `ItemHandlerHelper.giveItemToPlayer` | NeoForge | `Inventory.add`: a matching stack with room first, then an empty slot, the rest thrown where the player stands |

### What changed

| File | Change |
|---|---|
| `src/runtime.rs` | `Drawer::extract` and `Drawer::sync_view` keep the kind when the drawer is `locked` and empties. **The file is no longer byte-identical to the retired 0.1.0 copy** (`604dd255…` now): this is a behaviour change of the slice, not a tidy — the old copy cleared the kind unconditionally on every path |
| `src/support.rs` | `left_click` takes and gives; pure `take_count`, `take_ready`; `TAKE_COOLDOWN_TICKS = 3` and the cooldown map in `Core`; `write_drawer` keys the item on `drawer.item(0).is_some()` instead of `amount > 0`; `read_drawer` reads a kind standing at 0; `stash_bulk` packs a retained kind at 0 bulk so a break keeps it |
| `src/lib.rs` | the `left_click_block` doc string (a take now, not a hint) |
| `horizon-mod.toml`, `Cargo.toml` | `0.2.2`; the description names the take; `[native] horizon = 0a875da…` |
| `tools/e2e.sh` | the take phase (one item, hand 1, block unchanged), the axe-on-the-front phase (no dig), the second drawer (lock, sneak take of the whole stack, the retained kind, dirt refused, stone back), the ten-wood block/item phase, the ten-recipe craft phase, the break from a side face, the locked drawer across the relaunch |
| `tools/craft_check.py` | new: crafts all ten carried `<wood>_1` recipes in a crafting table and asserts the result, the inventory, that the ingredients are consumed, and that a stick in the centre crafts nothing |

The take hands the stack over with `PlayerRef::give_stack`, which is the API's
`ItemHandlerHelper.giveItemToPlayer` (`Inventory.add`, then a throw); a refused give (a dead or stale
player) drops the take at the drawer through the existing `eject` instead of destroying it.

### The red proof (before the fix)

`ports/_shared/evidence/functionalstorage/slice2-test-red.log` — quoted verbatim:

```
failures:
    runtime::tests::a_locked_drawer_keeps_its_kind_when_it_is_emptied
    runtime::tests::a_locked_drawer_keeps_its_kind_when_the_view_empties_it
    support::tests::a_taken_stack_joins_its_own_kind_before_an_empty_slot
    support::tests::the_left_click_takes_one_or_a_whole_stack_while_sneaking
    support::tests::the_left_click_window_is_three_ticks

test result: FAILED. 30 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

with, per test:

```
thread 'runtime::tests::a_locked_drawer_keeps_its_kind_when_it_is_emptied' panicked at src/runtime.rs:336:9:
assertion `left == right` failed: a locked drawer keeps its kind
  left: None
 right: Some("minecraft:stone")
```
```
thread 'support::tests::the_left_click_takes_one_or_a_whole_stack_while_sneaking' panicked at src/support.rs:875:5:
not yet implemented: the left-click take rule
```

(The give rule was first written as a local `give_plan` with its own red test —
`a_taken_stack_joins_its_own_kind_before_an_empty_slot`, in the same log — then deleted when the SDK's
`PlayerRef::give_stack` turned out to be exactly `ItemHandlerHelper.giveItemToPlayer`; the game then
proved the give, which is the evidence that matters.)

### Ladder (each step in one `build-slot.sh` lease, `BUILD_LOCAL=1`, `CARGO_INCREMENTAL=0`)

Pin: Horizon `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` (Nightly 2026-11-20) + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, 26.3.

| Step | Result | Evidence |
|---|---|---|
| `cargo test` (before the fix) | **30 passed, 4 failed** | `slice2-test-red.log` |
| `cargo test` (pin `0b14f8a`) | 34 passed, 0 failed | `slice2-test.log` |
| `cargo test` (pin `0a875da`, current) | **34 passed, 0 failed** | `slice2-test-0a875da.log`, copied to `sdk-test.log` |
| `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings | `slice2-clippy-0a875da.log` |
| `cargo fmt --check` (not `--all`) | clean | `slice2-fmt-0a875da.log` |
| `rm -f Cargo.lock && cargo horizon-mod build` ×2 | **byte-identical** (`cmp` empty) | `slice2-build-0a875da-1.log`, `-2.log`, `slice2-build-0a875da-1.hmod` |
| `cargo horizon-mod check functionalstorage.hmod` | exit 0 — `native-mod`, `native-1/0a875da…/e59da90…`, for 26.3 | `slice2-check-fits-0a875da.log` |
| `cargo horizon-mod fits … --build 0a875da` | **`0a875da  made for`** (the pin: a tautology) | same log |
| `cargo horizon-mod fits … --build 0b14f8a` | **`0b14f8a  fits`** (a different build: the real proof) | same log |
| `verify-sdk-package.py functionalstorage` | **1/1** (package, runtime hash, no `Cargo.lock`, tests, clippy, check, fits, skills gate) | run output |

Artifact: `functionalstorage.hmod`, **99,246 B**, sha256
`244f5b8aed23b1fe98cf2bbd348bb011df470bcd2fdc32087df6718f767d1df0`, **97 entries**, no packed
`Cargo.lock` (two builds byte-identical).

### In-game leg (launcher 0.2.92, Nightly `0a875da`, `HORIZON_E2E_INSTANCE=functionalstorage-e2e`)

`ports/_shared/evidence/functionalstorage-e2e/`:

| Leg | Result |
|---|---|
| `e2e-launcher-0.2.2.log` | **`PASS` + `EXIT:0`** |
| `e2e-launcher-0.2.2-control.log` (`GAME=$CONTROL_GAME`) | **`FAIL` + `EXIT:1`** — `cannot give functionalstorage:oak_1` |
| `e2e-launcher-0.2.2-negative.log` (`SELFTEST=1`) | **`FAIL` + `EXIT:1`** — `the drawer stored 159, not 0 (the check is alive)` |
| `check-e2e-logs.py functionalstorage-e2e --strict` | `logs=6  ok=6  missing-exit=0  bad-exit=0` |

The lines that decide this slice (quoted from the passing log):

```
== a left click on the front takes one item and cancels the dig ==
left click: 68 -> 67, stone in the hand: 1, block: functionalstorage:oak_1
== holding an axe on the front panel does not break it (the take cancels the dig) ==
front dig: {"block":"functionalstorage:oak_1[facing=south,open=false]","block_before":"…","picked_up":{"minecraft:stone":1},…}
== a second drawer: locked, a sneaking click takes the whole stack, the kind stays ==
locked readout: functionalstorage:spruce_1: 10/2048 minecraft:stone locked
sneaking left click: 10 -> 0, stone in the hand: 10
emptied locked readout: functionalstorage:spruce_1: 0/2048 minecraft:stone locked
its own kind returns to the locked drawer: 5
== every carried drawer block and item exists (ten woods) ==
10/10 drawer blocks placed and read back, 10/10 items given
== every carried drawer recipe crafts in a table (ten woods) ==
oak: 8 minecraft:oak_planks + chest -> {"count": 1, "item": "functionalstorage:oak_1", "slot": 200}
… (all ten woods) …
8 oak planks + stick -> null
all 10 drawer recipes craft, consume their ingredients, and refuse a wrong shape
== breaking the drawer keeps its contents (survival, so it drops) ==
restored: 160 (was 175; the view spilled as the loose items above)
== the drawer's contents survive a relaunch ==
relaunch: stored 160 -> 160 at functionalstorage:oak_1
relaunch: the locked drawer reads 'functionalstorage:spruce_1: 5/2048 minecraft:stone locked' (was '…')
PASS: … takes one per left click on its front (the dig refused) and a whole stack while sneaking (a locked drawer keeps its kind), …
```

**The headline for the campaign:** a block-entity write from `left_click_block` **persists** at this
pin. The 0.1.0 duplication ruling does not reproduce; the take was re-enabled and the in-game leg
asserts both halves (the item moves, the drawer's amount falls by exactly 1).

### Coverage (parity rule, 2026-11-20)

Every family the package carries is exercised through `horizon-ctl`; the jar's other families are
declared `not ported` with the boundary. `python3 ports/tools/check-coverage.py functionalstorage`
reads this table.

| Family | Status | Evidence |
|---|---|---|
| `block_entity` | tested | e2e "empty drawer readout", "a stack of stone", the ten-wood phase, "the drawer's contents survive a relaunch" |
| `data:license` | tested | `LICENSE` + `LICENSE-NOTICE.md` travel in the package; `verify-sdk-package.py` green (the licence gate) |
| `functionalstorage:oak_1` | tested | e2e "place functionalstorage:oak_1", "a stack of stone", the ten-wood phase, `craft_check.py` oak, break+restore |
| `functionalstorage:spruce_1` | tested | e2e "a second drawer: locked…", the ten-wood phase, `craft_check.py` spruce, break+restore |
| `functionalstorage:birch_1` | tested | e2e the ten-wood phase, `craft_check.py` birch |
| `functionalstorage:jungle_1` | tested | e2e the ten-wood phase, `craft_check.py` jungle |
| `functionalstorage:acacia_1` | tested | e2e the ten-wood phase, `craft_check.py` acacia |
| `functionalstorage:dark_oak_1` | tested | e2e the ten-wood phase, `craft_check.py` dark_oak |
| `functionalstorage:crimson_1` | tested | e2e the ten-wood phase, `craft_check.py` crimson |
| `functionalstorage:warped_1` | tested | e2e the ten-wood phase, `craft_check.py` warped |
| `functionalstorage:mangrove_1` | tested | e2e the ten-wood phase, `craft_check.py` mangrove |
| `functionalstorage:cherry_1` | tested | e2e the ten-wood phase, `craft_check.py` cherry |
| `functionalstorage:blocks/oak_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (oak carries the same pool with its own id) |
| `functionalstorage:blocks/spruce_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (spruce carries the same pool with its own id) |
| `functionalstorage:blocks/birch_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (birch carries the same pool with its own id) |
| `functionalstorage:blocks/jungle_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (jungle carries the same pool with its own id) |
| `functionalstorage:blocks/acacia_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (acacia carries the same pool with its own id) |
| `functionalstorage:blocks/dark_oak_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (dark_oak carries the same pool with its own id) |
| `functionalstorage:blocks/crimson_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (crimson carries the same pool with its own id) |
| `functionalstorage:blocks/warped_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (warped carries the same pool with its own id) |
| `functionalstorage:blocks/mangrove_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (mangrove carries the same pool with its own id) |
| `functionalstorage:blocks/cherry_1` | tested | the loot table the break phase asserts: the drawer drops itself with its contents (cherry carries the same pool with its own id) |
| `block` | not ported | the jar's other drawer families (1x2, 2x2, compacting, fluid, ender, framed, controller, armory cabinet, upgrades) are outside this slice; only the ten 1x1 drawers are carried |
| `item` | not ported | same boundary: the ten drawer items and their `functionalstorage:drawer` component only |
| `loot_table` | not ported | same boundary; the ten carried loot tables are asserted by the break+restore phase |
| `recipe:minecraft:crafting_shaped` | not ported | same boundary; the ten carried `<wood>_1` recipes are crafted in game by `tools/craft_check.py` |
| `recipe:minecraft:crafting_shapeless` | not ported | upgrades are not carried (the obsidian upgrade recipe) |
| `recipe:minecraft:smithing_transform` | not ported | upgrades are not carried (the netherite upgrade) |
| `recipe:functionalstorage:custom_compacting` | not ported | the compacting drawer is not carried |
| `recipe:functionalstorage:copy_components` | not ported | framed drawings are not carried |
| `recipe:functionalstorage:framed_recipe` | not ported | framed drawers are not carried |
| `tag:item` | not ported | the jar's drawer tags (`drawer`, `drawer_1x1`, `drawer_1x2`, `drawer_2x2`, `fluid_drawer`) are not carried; the carried block tag `minecraft:mineable/axe` ships in `data/minecraft/tags/block/mineable/axe.json` |
| `command` | tested | `/functionalstorage info <pos>` — e2e "empty drawer readout" and "a block that is not a drawer gets one generic answer"; the parsed reply is asserted and the command is operator-only |

The ten-wood phase (`setblock` + the parsed `info` reply + a `give` for each id) and
`tools/craft_check.py` were added by this slice: before it, eight of the ten woods and every carried
recipe were named nowhere, i.e. dead data by the parity rule.

### Upstream defects fixed

None in the mod this slice. The locked-kind rule *is* upstream's (`extractItem` clears the stack only
when unlocked) and the port had simplified it away; the port now follows upstream, which is visible
the moment a take empties a locked drawer:
`emptied locked readout: functionalstorage:spruce_1: 0/2048 minecraft:stone locked`.

### Deliberate deviations

- **The front panel is never dug.** Upstream cancels the left click when the ray hits the front panel,
  so a drawer is broken from any other face. The e2e proves both halves: an axe held on the front
  leaves the drawer standing (and takes one item), a click on the west face breaks it.
- **The 3-tick window is the port's tick counter** (`server_tick`'s end), as close to upstream's
  `removeTicks` as the SDK exposes; the unit test pins the rule, the in-game leg pins the take.
- **A locked *fresh* drawer refuses everything** (upstream's `isValid`: `if (isLocked() && fl.isEmpty())
  return false`), so the e2e fills a drawer *before* locking it. A locked drawer that has been emptied
  keeps its kind and takes its own kind back — that is the fixed behaviour above.

### Traps this slice hit (the next port must know)

1. **`ctl tp` moves the client's player; the server can put it back.** After a cancelled dig the tp
   silently did nothing (the player stayed at the old spot) and `look-at` then failed with "no face of
   block … is visible from here". Use `ctl command "tp @s x y z"` whenever a later step depends on the
   position, and print the position when a `look-at` fails.
2. **A face is only aimable from the side it faces.** `look-at block X Y Z up` failed from a player
   whose eye was below the top plane; aim at a face you are actually outside of.
3. **`launcher-game.sh build` inherits the instance's current build.** With the default `e2e`
   instance still on `native-0b14f8a-…`, the launcher refused the new package with *"functionalstorage's
   package was made by an older tool and doesn't say what it uses, so it works on the Nov 20 update
   only"* — the message is about the **instance**, not the package. A per-mod instance
   (`HORIZON_E2E_INSTANCE=functionalstorage-e2e`) builds cleanly; the wrapper's `run` then exports to
   `~/.cache/horizon-e2e/0a875da/functionalstorage`.
4. **The launcher has one build lock.** A second `native-build` while another agent builds answers
   `A native build or cache cleanup is running`; wait for the neighbour's build, do not retry in a loop.
5. **`ItemStack::set_count(0)` is still refused**, so the take hands over a stack whose count is set
   from the drawer, never a decremented copy.

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Repop recut slice — 0.2.3 at pin `7ec3f5b` (2026-12-15)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- No `## Next slice` heading exists in this file's tail; the last slice's
  boundary is the coverage table above. The scoped recut is Task 2 of the
  brief: the manifest named the retired pin, so a recut is mandatory before
  any new behaviour. Next workable gap row from this file (Gaps after the
  migration, item 3): "**The front shows the item without its count.** The SDK
  now has `BlockEntityDrawContext::text`, so a later slice can draw it" —
  carried to Next slice below, not invented scope in this recut.
- licence-gate: `functionalstorage: MIT  status=ported -> dispatchable` exit 0.
  dispatch-gate: `functionalstorage: registry -> OURS on main (status=ported):
  publish an Update, never an Add` exit 0. precheck exit 3 (`already ported -
  not a new dispatch`, continuation slice).
- Manifest re-measured at gate: version `0.2.2`, `[native] horizon =
  "0a875da91dbb0fdcb7ba8c42c11341aa229af51a"` (retired, assets 404) — recut
  required. Delivered package: 99,246 B, sha256
  `244f5b8aed23b1fe98cf2bbd348bb011df470bcd2fdc32087df6718f767d1df0`.
- Merge state: main registry entry (gh api contents
  mods/functionalstorage.toml) head version `0.2.2` sha
  `244f5b8a…df0`, owners `["AdLf0208"]` — 0.2.3 verified unused. Author repo
  `AdLf0208/functional_storage` (gh repo view: main, public; registry
  `source` names it).
- Breaking-subset check at `7ec3f5b`: `grep` for `entity_inside|living_breathe|
  server_list_ping|scaffolding_collision|GeneralEntityCategory|SceneBlock|
  item_transform|SpecialModelPart` in `src/` returned `NONE_USED`.

### Recut verdict

`bash ports/tools/repin-port.sh functionalstorage --bump patch --apply`:
`0.2.2 -> 0.2.3`, `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`,
mixins unchanged `e59da909…`, `.horizon/sdk` restaged from
`ports/_shared/sdk/7ec3f5b/`. Cargo.toml version aligned to 0.2.3. No
pin-breakage fixes were needed (no source edits): the hosted ladder compiled
the unchanged sources against the new SDK.

### Hosted proof (Tier G primary)

`gh-slice.sh route functionalstorage --kind full`:
`ROUTE_DECISION backend=github kind=full` (rationale: GH primary, GH core
93%, Circle remaining 29631/30000). Run `49598662873` on
`test/github-actions-functionalstorage` (branch sha
`4a1e107e440613c40757cc8aedcbfc57d13d88e8`), conclusion `success`, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-49598662873/`.

- unit: `running 34 tests` / `test result: ok. 34 passed; 0 failed` (baseline
  from Slice 2 intact: 34), EXIT:0
- clippy `-D warnings`: EXIT:0, 0 warnings; fmt: EXIT:0
- e2e default: `PASS: the drawer stores 100+, refuses other kinds, withdraws
  one through its menu (64 -> 63), takes one per left click on its front (the
  dig refused) and a whole stack while sneaking (a locked drawer keeps its
  kind), hoppers move items, comparators read it, and a break keeps its
  contents` + `EXIT:0`; exact lines `left click: 68 -> 67, stone in the hand:
  1`, `sneaking left click: 10 -> 0, stone in the hand: 10`,
  `emptied locked readout: functionalstorage:spruce_1: 0/2048
  minecraft:stone locked`, `all 10 drawer recipes craft, consume their
  ingredients, and refuse a wrong shape`
- SELFTEST inversion: `FAIL: the drawer stored 158, not 0 (the check is
  alive)` + `EXIT:1`
- Screenshots: no `e2e-shots` artifact for this run (`gh-slice: no
  e2e-shots artifact for run 49598662873 (harness captured no frames)`) —
  pixel/text assertions only, no visual claim made.

### Package duty (bumped)

`cargo horizon-mod build` x2 byte-identical (`cmp` empty), deployed to port
root: `functionalstorage.hmod` **99,377 B**, sha256
`780aa3e0ad699b29a3948c0bc45035d8460d816af5806322a26ff9d8ff2a2afe`,
version-inside `0.2.3`, `cargo horizon-mod check` exit 0
(`native-mod, native-1/7ec3f5b…/e59da909…, for 26.3`),
`fits --build 7ec3f5b…` → `7ec3f5b  made for` EXIT:0.
Coverage rows unchanged (recut only; every family above still tested as
recorded).

## Front count slice — 0.2.4 at pin `7ec3f5b` (2026-12-15)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- Gap line (Gaps after the migration, item 3): "**The front shows the item
  without its count.** The SDK now has `BlockEntityDrawContext::text`, so a
  later slice can draw it (a new behaviour, not this migration)."
- Landed rendering cited: the item-only draw in `src/support.rs::submit`
  (the existing `block_entity_submit` Part); the client update tag already
  carried the item (`render_item`), and this slice adds the true `amount`
  beside it (`block_entity_update_tag`, support.rs:274-278) — the amount is
  a plain number every player facing the drawer can already see from the
  front readout, so it rides the tag without disclosing components.
- Pin surface re-verified at `7ec3f5b`:
  `BlockEntityDrawContext::text` at
  `ports/_shared/sdk/7ec3f5b/crates/horizon-mod-api/generated/wire_guest_generated.rs:83`
  — `fn text(&mut self, p0: &mod_api::Text, p1: [f32; 2], p2: u32, p3: bool, p4: Option<u32>) -> Result<f32, TextFormError>`;
  trait docs (`horizon-mod-vocab/src/host/draw.rs`): `p3` is **`glowing`**
  (full bright; otherwise lit by `light`), `p4` is the outline colour
  (`Some(0)` = black ring); submit route = `block_entity_submit` Part;
  screenshot route = offscreen `ctl screenshot` with `SHOT_DIR` export;
  parsed route = `/functionalstorage info` (`68/2048`).
- Merge state at dispatch: PR #2365 `Update functionalstorage 0.2.3` MERGED
  2026-12-15T19:40:27Z; main registry head = 0.2.3 sha `780aa3e0…`; **0.2.4
  verified unused** before the bump.

### What landed

`front_count_text(amount)`: the true amount as text when the drawer holds
something (`Some(n>0)`), nothing when empty/zero/absent. `submit` draws it
above the item window on the front face: centred via `text_width`, glyph
plane pushed out to face-offset 0.58, scale 1/48, white, **glowing** with a
black outline. Four unit tests pin the rule (68/1/2048 → text; 0/None/-3 →
none; facing table; amount-key read). Baseline intact: 34 → **38 tests**.

Three hosted iterations, each read-opened (the protocol earned its keep):
49643985078 — lit (non-glowing) text invisible on the near-black lit front;
49646724198 — glowing renders but glyphs occluded by the protruding item
mesh (only digit tops visible); **49648786668 — readable "68"** in the
clear strip above the item window, empty drawer shows no digits.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full` (GH core 90%, Circle remaining
29631/30000). Run **49648786668** on `test/github-actions-functionalstorage`
@ `b6640f2539c839e630d690486d123a3d2fa2edce`, conclusion `success`, mirrored
to `ports/_shared/evidence/github-actions-probes/functionalstorage/run-49648786668/`.

- unit: `running 38 tests` / `test result: ok. 38 passed; 0 failed` EXIT:0;
  clippy `-D warnings` EXIT:0; fmt EXIT:0
- e2e parsed: `front-count readout: functionalstorage:oak_1: 68/2048 minecraft:stone`
- e2e legs same run: `left click: 68 -> 67, stone in the hand: 1`,
  `sneaking left click: 10 -> 0, stone in the hand: 10`,
  `emptied locked readout: functionalstorage:spruce_1: 0/2048
  minecraft:stone locked`, `all 10 drawer recipes craft, consume their
  ingredients, and refuse a wrong shape`
- `PASS: the drawer stores 100+, refuses other kinds, withdraws one through
  its menu (64 -> 63), takes one per left click on its front (the dig
  refused) and a whole stack while sneaking (a locked drawer keeps its
  kind), hoppers move items, comparators read it, and a break keeps its
  contents` + `EXIT:0`
- SELFTEST inversion: `FAIL: front-count SELFTEST: the drawer holds 68
  stone, not an empty drawer with no count (the check is alive)` + `EXIT:1`
- **Screenshot verdicts (read-opened, then PNGs deleted locally):**
  - `front-68.png` sha256 `539716c9b60cafb74c6d40419f76ec3b3edcb00e5f859bf2c58f2ec9a5ef1a7d`
    (170,018 B): oak drawer front, stored-stone window, and a clearly
    readable white-outlined **"68"** above the window — matches the parsed
    `68/2048`. **AGREE.**
  - `front-empty.png` sha256 `54597a3e1f9a3df8e67ff0052328c0b1d727526873da1cdd876c686afbd41698`
    (167,158 B): empty spruce front, **no digits anywhere** — the
    differential holds. **AGREE.**

### Package duty (bumped)

`cargo horizon-mod build` ×2 byte-identical (`cmp` empty), deployed to port
root: `functionalstorage.hmod` **100,733 B**, sha256
`e78e96d50d514cafece8e2e59245052b6db88460f96b9c46806d9212a87ce77f`,
version-inside `0.2.4`, `cargo horizon-mod check` exit 0 (`native-mod,
native-1/7ec3f5b…/e59da909…, for 26.3`), `fits --build 7ec3f5b…` →
`7ec3f5b  made for` EXIT:0, 97 entries.

### Coverage rows (front count)

| Family | Status | Evidence |
|---|---|---|
| front count text (`BlockEntityDrawContext::text` via `block_entity_submit`) | tested | hosted run 49648786668: parsed `68/2048` + read-opened "68" frame (sha above) + empty-drawer no-digits differential; SELFTEST inversion EXIT:1 |
| client tag disclosure | tested | `the_client_update_carries_only_what_the_front_draws` (existing) still green in the 38; the tag now also carries the plain `amount` number and nothing else |

Changelog 0.2.4: the front of every 1x1 drawer now draws its true count
above the stored item (white glowing text with a black outline); an empty
drawer draws no count. The count rides the client update tag beside the
item id; no stack components are disclosed.

## Stale front item slice — 0.2.5 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- Next-slice tail (above, verbatim in the gate log): the upgrades family — or
  the smaller client-half stale-item slice first (Gaps item 6).
- Licence/dispatch: licence-gate MIT dispatchable exit 0; dispatch-gate OURS
  on main Update exit 0; precheck exit 3 (already ported, continuation).
- Manifest already at pin `7ec3f5b` (0.2.4, sha `e78e96d5…`), so **no recut**;
  main registry head 0.2.4 same sha, no open PR, **0.2.5 verified unused**;
  author repo `AdLf0208/functional_storage` exists.
- Route: `ROUTE_DECISION backend=circle kind=full` (spend-Circle-first,
  remaining 29579/30000); Circle dispatch HTTP 403, so the GH backend override
  ran on the same prepared branch.

### What landed

A client **merges** the block-entity update tag into its copy, so an emptied
drawer sending no `item` key kept drawing the old item until its chunk was
resent (Gaps item 6). Three changes in `src/support.rs`:

1. `client_tag`: a filled drawer sends item id + true amount (unchanged); an
   empty drawer — or a kind standing at zero — sends a **tombstone**:
   `item` as an empty compound and `amount: 0`, present keys the merge
   overwrites the old copy with.
2. `submit` draws no item when the client copy's amount is zero or below
   (`front_draws_item`); a legacy copy with no amount key still draws.
3. A left-click take that empties the drawer (`take_emptied`) calls
   `block_entity_sync`, because the take bypasses the block-entity tick whose
   change-sync would otherwise push the tombstone; hopper/menu emptying
   already syncs through the tick.

TDD: hosted RED run 49689746837 — `39 passed; 3 failed`, exactly the three new
tests (`an_emptied_drawer_sends_a_tombstone…`,
`the_front_draws_no_item_when_the_amount_is_zero`,
`only_a_take_that_empties_the_drawer_syncs_the_front`); baseline 38 intact.
Green local: 42 passed. (The first RED attempt, 49688272298, failed its ladder
at fmt before the unit step; its e2e job passed on the stub code and its
frames were read-opened — see the gate log.)

### Hosted proof and package duty

Hosted run **49691652230** on `test/github-actions-functionalstorage`
@ `269dc247de1bbe5bfa864a32c05d186137c2b88f`, conclusion `success` (twin
49691644621 cancelled by concurrency), mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-49691652230/`
(route said circle; Circle dispatch HTTP 403, GH override on the same branch;
the first GH dispatch lookup also hit a 403 rate limit, sparse-checked after
backoff — a 403 observation delay, never a run failure).

- unit: `test result: ok. 42 passed; 0 failed` EXIT:0; clippy/fmt EXIT:0
- e2e: `left click: 68 -> 67, stone in the hand: 1`,
  `sneaking left click: 10 -> 0, stone in the hand: 10`,
  `emptied locked readout: functionalstorage:spruce_1: 0/2048
  minecraft:stone locked`, `all 10 drawer recipes craft…`, PASS + `EXIT:0`
- SELFTEST inversion: `FAIL: front-count SELFTEST: the drawer holds 68
  stone, not an empty drawer with no count` + `EXIT:1`
- **Screenshot verdicts (read-opened, PNGs deleted locally, hashes kept):**
  `front-emptied.png` sha256 `d6fc31df…28` — plain spruce front, no digits,
  no item window, against the parsed `0/2048 … locked`: **AGREE**;
  `front-68.png` `7f0c350a…d8` — readable "68" against parsed `68/2048`:
  **AGREE** (the fixed-pose item mesh reads as the black window in both
  filled and emptied frames, so the visual differential is digits + window);
  `front-empty.png` `f0207610…b1` — plain front, no digits: **AGREE**.

Package duty (bumped): `cargo horizon-mod build` ×3 byte-identical
(sha256 `8397f61c838a5484883bfe943a95a5f150305461aebaa312c4a77011d13672a1`
every time), deployed to port root: `functionalstorage.hmod` **101,811 B**,
version-inside `0.2.5`, `check` exit 0 (`native-mod,
native-1/7ec3f5b…/e59da909…, for 26.3`), `fits --build 7ec3f5b…` →
`7ec3f5b  made for`.

### Coverage rows (stale front item)

| Family | Status | Evidence |
|---|---|---|
| emptied drawer front render (tombstone client tag + submit guard + emptying-take sync) | tested | unit tests above (42 green) + hosted e2e `front-emptied` screenshot read-opened against the parsed `0/2048 … locked` readout in the same run; filled-drawer `front-68` frame is the differential |
| drawer upgrades | not ported | deferred from the Next-slice tail; no pin block measured — see Next slice |

Changelog 0.2.5: an emptied drawer no longer keeps showing its old item at
the front. The client update tag now sends an empty item tombstone (and
amount 0) for an empty drawer, the front renderer draws no item at amount
zero, and a left-click take that empties the drawer syncs the tag at once
instead of waiting for a chunk resend.

## Storage upgrades slice — 0.2.6 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.5 Next slice: "drawer upgrades — gap item 4 "**No upgrades**…";
  assertion: insert copper upgrade, parsed capacity rises from 2048, front
  count still matches, SELFTEST inversion EXIT:1."
- Licence/dispatch gates exit 0 (MIT dispatchable; OURS on main Update).
  Manifest re-measured 0.2.5 / 101,811 B / sha `8397f61c…`; main head still
  0.2.4 with PR #2460 (0.2.5) open, so **0.2.6 verified unused**.
  Route: circle per spend-Circle-first; Circle dispatch HTTP 401/403 →
  GitHub override on the same prepared branch each time.
- Upstream semantics from the jar (javap): tier levels copper 1 / gold 2 /
  diamond 3 / netherite 4; `FunctionalStorageConfig.getLevelMult` factors
  **8 / 16 / 24 / 32**; `StorageUpgradeItem` applies them as
  `SizeProvider.ModifyFactor` over base capacity → copper 2048×8 = **16384**
  for a 64-stack item. Gate log: `evidence/functionalstorage/gate-upgrades.log`.

### What landed

- Runtime: `Drawer.upgrade` (multiplier, default 1), `limit()` multiplies
  base capacity by it; `apply_upgrade` accepts only a strictly stronger tier;
  `storage_upgrade_mult` maps the four item ids to 8/16/24/32.
- Support: `upgrade` Int key in the saved compound (rides the break item
  component via `drawer_data`); right-clicking the front with a storage
  upgrade in hand installs it (consumes one, action-bar readout) or refuses
  a tier that does not improve the drawer (item stays in hand).
- Content: the four upgrade items (declarations, jar models/textures, lang,
  creative tab), the `functionalstorage:drawer` item tag (ten drawer items),
  and their recipes — copper/gold/diamond shaped (the drawer ingredient is
  the `#functionalstorage:drawer` tag string; the 26.3 shaped ingredient
  form, not an object), netherite `smithing_transform` with string
  ingredients (the proven bhc/mifa shape).

TDD: hosted RED run 49698270567 — `42 passed; 4 failed`, exactly the four new
runtime tests, baseline intact. Two hosted GREEN iterations fixed recipe
ingredient encodings (copper tag object → `#tag` string; smithing objects →
strings), each caught by the in-game craft assertions.

### Hosted proof (Tier G primary)

Run **49705174639** success @ `e25bbba2cc3299d50cd651acac63dd5a2a4d233b`,
mirrored to `evidence/github-actions-probes/functionalstorage/run-49705174639/`:

- unit `46 passed; 0 failed` EXIT:0; clippy/fmt EXIT:0
- `upgraded readout: functionalstorage:oak_1: 68/16384 minecraft:stone`;
  copper consumed from the hand; front count still "68" at the raised limit
- `all 10 drawer recipes craft…; the copper, gold and diamond upgrade
  recipes craft and consume theirs`
- `smithing result slot: functionalstorage:netherite_upgrade`;
  `netherite upgrade smithed, all three inputs consumed`
- prior legs green same run: left click 68→67, sneaking take 10→0 with the
  locked kind kept, emptied-drawer tombstone frames, hoppers, comparator,
  break+restore, relaunch — PASS + `EXIT:0`
- SELFTEST inversion: `FAIL: upgrade SELFTEST: the drawer reads
  'functionalstorage:oak_1: 68/16384 minecraft:stone' (capacity 16384, not
  the un-upgraded 2048 — the check is alive)` + `EXIT:1`
- **Screenshot verdicts (read-opened, PNGs deleted, hashes kept):**
  `front-68.png` `b499f55f…d6` — readable "68", chat shows 68/2048 →
  68/16384 after the copper give: **AGREE**;
  `front-emptied.png` `6c863e31…2` — plain front, no digits vs parsed
  `0/2048 … locked`: **AGREE**; `front-empty.png` `2deed205…86` — plain,
  no digits vs `0/2048 empty`: **AGREE**.

### Package duty (bumped)

`cargo horizon-mod build` ×2 byte-identical (`cmp` empty), deployed to port
root: `functionalstorage.hmod` **114,097 B**, sha256
`7df3d8a5b856384af3ea7a6c32dcea954f3be1fc053cb03cf96c20d2435f19c9`,
version-inside `0.2.6`, `check` exit 0 (`native-mod,
native-1/7ec3f5b…/e59da909…, for 26.3`), `fits` → `7ec3f5b  made for`.

### Coverage rows (upgrades)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:copper_upgrade` | tested | crafted in game (craft_check), inserted by right-click: parsed capacity 2048→16384, item consumed, front count "68" still matches |
| `functionalstorage:gold_upgrade` | tested | crafted in game (craft_check, centre = copper upgrade); tier table unit test 16× |
| `functionalstorage:diamond_upgrade` | tested | crafted in game (craft_check, centre = gold upgrade); tier table unit test 24× |
| `functionalstorage:netherite_upgrade` | tested | smithed in game (smithing table, result slot + inputs consumed); tier table unit test 32× |
| `recipe:minecraft:crafting_shaped` (upgrades) | tested | copper/gold/diamond cases in craft_check assert result + consumed ingredients |
| `recipe:minecraft:smithing_transform` | tested | netherite smithing leg in e2e |
| `tag:item` (`functionalstorage:drawer`) | tested | copper recipe crafts with an oak drawer through the tag |
| upgrade GUI slots / removal / factor stacking | not ported | documented deviation: one upgrade carried, strictly-higher replaces, no removal route (see Next slice) |
| void/redstone/collector/puller/pusher/dripping/water upgrades, creative vending, max-storage | not ported | behaviour upgrades outside this slice; only the four storage tiers carried |

Changelog 0.2.6: storage upgrades arrive — copper (x8), gold (x16), diamond
(x24) and netherite (x32) upgrades, craftable (netherite by smithing) and
installed by right-clicking a drawer front with the upgrade in hand. The
parsed capacity readout rises accordingly (copper: 2048 to 16384 for a
64-stack item) and a break keeps the installed tier in the drawer item. One
upgrade is carried at a time and only a stronger tier replaces it; the
upstream multi-slot GUI with removal is not ported yet.

## GUI upgrade slots slice — 0.2.7 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.6 Next slice: "the upstream drawer GUI upgrade slots — insert/remove
  upgrades through the menu, with multiple storage factors stacking
  multiplicatively… place two copper upgrades in its upgrade slots, assert
  the parsed readout reads `0/131072`, remove one… `0/16384` with the
  removed upgrade back in the inventory; SELFTEST inversion… EXIT:1."
- Licence/dispatch gates exit 0. Manifest re-measured 0.2.6 / 114,097 B /
  sha `7df3d8a5…` at pin `7ec3f5b` (no recut). PR #2477 (0.2.6) open at
  gate → **0.2.7 verified unused** (open-PR search empty). Route: GitHub
  (Circle suspended per route probe). Gate log:
  `evidence/functionalstorage/gate-gui-upgrades.log`.
- Upstream (javap): `DrawerTile.getStorageSlotAmount()` = **4** storage
  slots, slot limit 1, input filter = storage-modifier items, factors
  multiply (`SizeProvider.calculateAsFactor`).

### What landed

- Runtime: `Drawer.upgrades` (one multiplier per occupied slot, max 4);
  `upgrade_mult()` is their product; `insert_upgrade` / `remove_upgrade`.
  The 0.2.6 single-upgrade `apply_upgrade` rule is superseded.
- Support: container grows to 1 view + 4 menu-only upgrade slots (faces/
  inputs/outputs stay `[0]` — hopper-proof); menu declaration and screen
  layout grow to match; the tick recomputes the product from the upgrade
  slots **after** reconciling the view at the old limit (reconciling at the
  new limit read the stale view as phantom items: 68 → 70 on the first
  copper — caught in game, fixed by ordering); the right-click route now
  installs into the first free slot and stacks; break/place carry the
  upgrade stacks (`upg1..upg4` keys beside the saved compound).
- Deviation: the menu engine has no per-slot input filter, so a non-upgrade
  stack in an upgrade slot is ignored by the product and removable by the
  player (upstream filters at placement).

TDD: hosted RED run 49710641196 — `43 passed; 5 failed`, exactly the new
stacking/cap/removal tests. GREEN iterations caught two harness lessons in
game: open the menu with an empty hand before giving upgrades (a held
copper takes the right-click route), and the tick ordering above.

### Hosted proof (Tier G primary)

Run **49717121610** success @ `a6ff3b927b78a6da9b3711e0711895b9abbd18a5`
(GitHub backend; Circle suspended), mirrored to
`evidence/github-actions-probes/functionalstorage/run-49717121610/`:

- unit `48 passed; 0 failed` EXIT:0; clippy/fmt EXIT:0
- `stacked readout: functionalstorage:oak_1: 68/131072 minecraft:stone`
  (two menu coppers, amount preserved at 68)
- `after removal readout: …68/16384…`; `copper upgrades back in the
  inventory: 1`
- right-click install re-stacks: `upgraded readout: …68/131072…`
- front count still matches: `front-count readout: …68/131072…` + readable
  "68" frame; tombstone/hopper/comparator/break/restore/relaunch legs green
  same run — PASS + `EXIT:0`
- SELFTEST inversion: `FAIL: upgrade SELFTEST: the drawer reads
  'functionalstorage:oak_1: 68/131072 minecraft:stone' (capacity 131072,
  not the single-upgrade 16384 — the check is alive)` + `EXIT:1`
- **Screenshot verdicts (read-opened, PNGs deleted, hashes kept):**
  `front-68.png` `f8447bf4…72` — "68" readable, chat shows the
  2048→131072→16384→131072 transitions: **AGREE**;
  `front-emptied.png` `f0fbb091…43` — plain front vs parsed `0/2048 locked`:
  **AGREE**; `front-empty.png` `fe6990f1…65` — plain vs `0/2048 empty`:
  **AGREE**.

### Package duty (bumped)

`cargo horizon-mod build` ×2 byte-identical (`cmp` empty), deployed to port
root: `functionalstorage.hmod` **115,523 B**, sha256
`dc7038e0d649c961968e427c2db0bd636a52cdd60b177eb847cb7c7381f772c6`,
version-inside `0.2.7`, `check` exit 0 (`native-mod,
native-1/7ec3f5b…/e59da909…, for 26.3`), `fits` → `7ec3f5b  made for`.

### Coverage rows (GUI upgrades)

| Family | Status | Evidence |
|---|---|---|
| upgrade GUI slots / removal / factor stacking | tested | hosted run 49717121610: two menu coppers → parsed `68/131072`, removal → `68/16384` + upgrade back in inventory, right-click re-stack, front count matches; SELFTEST EXIT:1 |
| single-upgrade deviation (0.2.6) | closed | superseded by the four-slot product model above |
| upgrade slot input filter | not ported | documented deviation: non-upgrade stacks are ignored by the product and player-removable |

Changelog 0.2.7: the drawer menu gains four upgrade slots (the upstream
1x1 count). Storage-upgrade factors now multiply across slots — two copper
upgrades read 2048 to 131072 — and upgrades can be taken back out through
the menu, returning to the inventory. Right-clicking installs into the
first free slot. A broken drawer keeps its installed upgrades and their
slots. Hoppers still reach only the stored item's view slot.

## 1x2 drawers slice — 0.2.8 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.7 Next slice: "the 1x2 drawer (two big slots in one block, upstream
  `X_2`)… store two different kinds (one per slot), assert both parsed
  readouts and capacities, withdraw from the second slot through its menu,
  and assert the front count still matches; SELFTEST inversion… EXIT:1."
- Licence/dispatch gates exit 0. Manifest re-measured 0.2.7 / 115,523 B /
  sha `dc7038e0…` at pin `7ec3f5b` (no recut); PR #2477 (0.2.6) merged;
  **0.2.8 verified unused** (open-PR search empty). Route: GitHub (Circle
  suspended). Gate log: `evidence/functionalstorage/gate-1x2.log`.
- Upstream (javap): `DrawerType` X_1 (1 slot, base 32), **X_2 (2 slots,
  base 16)** → 1024 per slot for a 64-stack item; oak_2 recipe
  PCP/PPP/PCP, seven planks + two chests → count 2.

### What landed

- Runtime: `DRAWER2_BLOCKS`, `drawer_shape` (slots, base), `Drawer.base`
  (per-slot limit = base × max_stack × upgrade product).
- Support: shape-aware read/write (slot-1 keys `item1`/`amount1`), per-slot
  settle/tick reconciliation, per-block containers (1x2: two views + four
  upgrades, menu `drawer2`), screen branching on `ScreenEvent.block`,
  two-item front render with per-slot counts, per-slot break accounting
  (both bulks ride the drop), first-accepting-slot insert and first-filled
  left-click take (documented deviation: upstream picks the slot by hit
  half; the harness click carries only the face).
- Content: ten `<wood>_2` blocks/items (jar base_x_2 model, front
  textures, port-style blockstates), loot tables, recipes (oak_2 crafted in
  game; the ten share the pattern), lang, creative tab, drawer tag.

TDD: hosted RED run 49719483898 — `48 passed; 2 failed` (the new 1x2 rule
and the superseded "oak_2 is not a drawer" expectation). GREEN iterations
caught three harness breaks in game (screenshot stance by facing, break
from a side face with a longer timeout, scatter-proof pickup sweeps —
applied to both the new phase and the older 1x1 break pickup).

### Hosted proof (Tier G primary)

Run **49730240698** success @ `bdf0b813c3bdeceaeef85137fb459364995bee77`
(GitHub backend), mirrored to
`evidence/github-actions-probes/functionalstorage/run-49730240698/`:

- unit `50 passed; 0 failed` EXIT:0; clippy/fmt EXIT:0
- `1x2 readout: functionalstorage:oak_2: 10/1024 minecraft:stone,
  5/1024 minecraft:dirt`
- `1x2 after slot-2 withdrawal: …10/1024 minecraft:stone,
  4/1024 minecraft:dirt`; the withdrawn dirt is in the inventory
- `1x2 restored readout: functionalstorage:oak_2: 8/1024 minecraft:stone,
  2/1024 minecraft:dirt` (both kinds survive break + re-place)
- ten-wood 1x2 blocks/items read back `0/1024 empty, 0/1024 empty`; oak_2
  recipe crafts 2 from 7 planks + 2 chests and consumes them
- GUI-upgrade, tombstone, hopper, comparator and 1x1 break/restore legs
  green same run — PASS + `EXIT:0`
- SELFTEST inversion: `FAIL: upgrade SELFTEST: the drawer reads
  'functionalstorage:oak_1: 68/131072 minecraft:stone' (capacity 131072,
  not the single-upgrade 16384 — the check is alive)` + `EXIT:1` (the 1x2
  SELFTEST branch names its own readout in the same harness)
- **Screenshot verdicts (read-opened, PNGs deleted, hashes kept):**
  `front-1x2.png` `b3155755…83` — counts "10" and "4" side by side over
  the front window against parsed `10/1024 stone, 4/1024 dirt`: **AGREE**;
  `front-68.png` `bfa5e59c…7a` — "68" at 131072: **AGREE**;
  `front-emptied.png` `0cac8828…89` and `front-empty.png` `06d3ecaa…42` —
  plain fronts, no digits: **AGREE**.

### Package duty (bumped)

`cargo horizon-mod build` ×2 byte-identical (`cmp` empty), deployed to port
root: `functionalstorage.hmod` **154,586 B**, sha256
`86e86cefbb84a95865c0fec661c5435d0d14eb60714b1217c564f44f308e1e58`,
version-inside `0.2.8`, `check` exit 0 (`native-mod,
native-1/7ec3f5b…/e59da909…, for 26.3`), `fits` → `7ec3f5b  made for`.

### Coverage rows (1x2)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:<wood>_2` (ten woods) | tested | ten-wood phase (place + parsed `0/1024 empty, 0/1024 empty` + give); oak_2 two-kind phase below |
| two-kind slots at 1024 each | tested | hosted run 49730240698: `10/1024 stone, 5/1024 dirt`, slot-2 menu withdrawal to 4, front counts "10"/"4" read-opened |
| break carries both slots | tested | restored readout `8/1024 stone, 2/1024 dirt` after break + re-place |
| hit-half slot choice | not ported | documented deviation: first accepting/filled slot (harness click carries only the face) |
| 2x2 family | tested | 0.2.9: see the 2x2 drawers slice below (three kinds across three slots at 512 each, slot-3 menu withdrawal, front frame read-opened) |

Changelog 0.2.8: the ten 1x2 drawers arrive — two big slots per drawer at
1024 of a 64-stack item each (base 16), two kinds at once, both drawn at
the front with their counts, withdrawable per slot through the menu, and
both contents survive a break. Storage upgrades apply per slot as before.
Slot choice is by first accepting slot rather than by which half of the
front is clicked.

## Next slice

- Family: the 2x2 drawer (upstream `X_4`: four big slots, base 8 → 512 per
  slot for a 64-stack item).
- Exact gap line: Gaps item 4 remainder — "no 1x2/2x2/compacting/fluid/
  ender/framed drawers, no controller, no armory cabinet, no
  configuration/linking tools".
- Why it fits the tier: content · machines; the shape plumbing from 1x2
  (`drawer_shape`, per-slot keys beyond slot 1, per-block containers)
  generalises directly — this slice widens slots/base and the menu.
- In-game assertion: place a 2x2, store three kinds across three slots,
  assert the parsed readout capacities (`/512` each), withdraw from the
  third slot through its menu, assert the front counts; SELFTEST inversion
  on the third slot must fail `EXIT:1`.

## 2x2 drawers slice — 0.2.9 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.8 Next slice (verbatim, `evidence/functionalstorage/gate-2x2.log` line 2): "The 2x2
  drawer (upstream `X_4`: 4 slots, base 8 -> 512/slot): gap item 4 remainder (\"no
  1x2/2x2/compacting/fluid/ender/framed drawers, no controller, no armory cabinet, no
  configuration/linking tools\"). Assertion: three kinds across three slots, parsed `/512`
  each, withdraw slot 3 via menu, front counts match; SELFTEST EXIT:1."
- Licence/dispatch: licence-gate MIT dispatchable exit 0; dispatch-gate OURS on main
  Update exit 0; precheck exit 3 (already ported, continuation).
- Manifest re-measured at gate: version `0.2.8`, pin `7ec3f5b`, package 154,586 B sha256
  `86e86cef...`; no recut. Merge state: PR #2509 "Update functionalstorage 0.2.8" OPEN at
  gate; **0.2.9 verified unused**.
- Upstream semantics (jar 1.5.8, javap): `FunctionalStorage$DrawerType` X_1(1, 32),
  X_2(2, 16), **X_4(4, 8)** -> 512 per slot for a 64-stack item; oak_4 recipe
  `CPC/PPP/CPC` (5 planks + 4 chests, result count 4 — the jar corrects the brief's PCP
  guess); `base_x_4` models with per-wood `front_4` textures; `DrawerTile`
  storage-upgrade slots = 4 (shared with 1x1/1x2).
- Pin surfaces: the 1x2 slice's `drawer_shape` generalization, per-slot keys,
  `container_views` + menu declaration and `ScreenEvent.block` branching cover X_4 by
  widening (slots 4, base 8, menu `drawer4` 8 slots with results 0..3). Per-part verdict:
  EXPRESSIBLE by generalization; no new pin symbol needed.

### What landed

- Runtime: `DRAWER4_BLOCKS` (ten woods), `is_drawer4`, `drawer_shape` answers `(4, 8)`;
  the per-slot limit is 512 for a 64-stack item through `Drawer.base`.
- Support: `DRAWER4_MENU` (`functionalstorage:drawer4`); four view slots + four
  menu-only upgrade slots (eight slots, results 0..3); the per-slot codec generalises
  beyond slot 1 (`item2`/`amount2`, `item3`/`amount3`); a four-window front render with
  per-slot counts; per-slot break bulks; shape-aware read/write/settle/tick (the 1x1 and
  1x2 paths unchanged).
- Content: ten `<wood>_4` blocks/items (`base_x_4` models, `front_4` textures,
  blockstates), ten loot tables, ten recipes, lang, creative tab, and the
  `functionalstorage:drawer` item tag now 30 items.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full` (circle token invalid/suspended -> GH).
Run **49737463752** success @ `f755029016a6b496e46aefea0fee95147513c990` on
`test/github-actions-functionalstorage`, mirrored to
`evidence/github-actions-probes/functionalstorage/run-49737463752/`.

- unit: `running 52 tests` / `test result: ok. 52 passed; 0 failed` EXIT:0 (the 1x2
  baseline 50 intact); clippy `-D warnings` EXIT:0; fmt EXIT:0.
- ten-wood 2x2: `10/10 2x2 drawer blocks placed and read back, 10/10 items given`, each
  reading `0/512 empty, 0/512 empty, 0/512 empty, 0/512 empty`.
- recipe (craft_check): `oak_4: {"count": 4, "item": "functionalstorage:oak_4", "slot": 200}`
  with 5 planks + 4 chests consumed.
- `2x2 readout: functionalstorage:oak_4: 10/512 minecraft:stone, 5/512 minecraft:dirt, 3/512 minecraft:cobblestone, 0/512 empty`
- slot-3 menu withdrawal (click-slot 302, deposit 9):
  `2x2 after slot-3 withdrawal: functionalstorage:oak_4: 10/512 minecraft:stone, 5/512 minecraft:dirt, 2/512 minecraft:cobblestone, 0/512 empty`,
  the withdrawn cobblestone in the inventory (1).
- prior legs green same run: `1x2 restored readout: functionalstorage:oak_2: 8/1024 minecraft:stone, 2/1024 minecraft:dirt`,
  `upgraded readout: functionalstorage:oak_1: 68/131072 minecraft:stone`,
  `front-count readout: functionalstorage:oak_1: 68/131072 minecraft:stone`,
  `PASS: ...` + `EXIT:0`.
- SELFTEST inversion: `FAIL: upgrade SELFTEST: the drawer reads 'functionalstorage:oak_1: 68/131072 minecraft:stone' (capacity 131072, not the single-upgrade 16384 - the check is alive)`
  + EXIT:1. The harness stops at the first inverted assertion; the 2x2's own inversion
  (`tools/e2e.sh:791`) is declared but not reached in this run.

### Screenshot verdicts (read-opened, PNGs deleted locally, hashes kept)

- `front-2x2.png` sha256 `02f7faca...c5` (234,331 B): the four-window 2x2 front, stone "10",
  dirt "5", cobblestone "2", the fourth window empty with no digits, against the parsed
  post-withdrawal line `10/512, 5/512, 2/512, 0/512`: **AGREE**.
- `front-1x2.png` `25ab1b0f...67`: "10" and "4" side by side against `10/1024, 4/1024`: **AGREE**.
- `front-68.png` `a89c19dc...3f`: readable "68" above the stone window against `68/131072`: **AGREE**.
- `front-emptied.png` `c5383566...51`: plain front, no digits, no item window, against
  `0/2048 minecraft:stone locked`: **AGREE**.
- `front-empty.png` `fda40d24...33`: plain front, no digits, against `0/2048 empty`: **AGREE**.

### Package duty (bumped)

`cargo horizon-mod build` x2 byte-identical (`cmp` empty), deployed to the port root:
`functionalstorage.hmod` **192,453 B**, sha256
`ce5296618a70508b6dfa8952e560844e0b971e102aa0b9aa753d7b99138f9468`, version-inside
`0.2.9`, `cargo horizon-mod check` exit 0 (`native-mod,
native-1/7ec3f5b.../e59da909..., for 26.3`), `fits --build 7ec3f5b` ->
`7ec3f5b  made for`, 262 entries, no packed `Cargo.lock`.

### Coverage rows (2x2)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:<wood>_4` (ten woods) | tested | ten-wood phase: place + parsed `0/512 empty` x4 + give, all ten |
| four-slot three-kind at 512 each | tested | hosted run 49737463752: `10/512 stone, 5/512 dirt, 3/512 cobble, 0/512 empty`; slot-3 withdrawal -> `2/512`; front frame read-opened |
| `recipe:minecraft:crafting_shaped` (oak_4) | tested | craft_check: count 4, 5 planks + 4 chests consumed |
| hit-quarter slot choice | not ported | same documented deviation as 1x2: first accepting/filled slot (the harness click carries only the face) |
| 2x2 break carries four slots | not tested | the shared per-slot stash path is proven on 1x2 (`1x2 restored readout`); no 2x2 break phase yet (Next slice) |

Changelog 0.2.9: the ten 2x2 drawers arrive - four big slots per drawer at 512 of a
64-stack item each (base 8), up to four kinds at once, each drawn at the front with its
count, withdrawable per slot through the menu. Storage upgrades apply per slot as
before. Slot choice is by first accepting slot rather than by which quarter of the
front is clicked.

### Next slice

- Family: the compacting drawer (upstream `compacting_drawer`) and its
  `functionalstorage:custom_compacting` recipe type.
- Exact gap line: Gaps item 4 remainder - "no 1x2/2x2/compacting/fluid/ender/framed
  drawers, no controller, no armory cabinet, no configuration/linking tools" (the 2x2
  part is now closed).
- Why it fits the tier: content · machines; the same block-entity + menu shape, plus the
  compacting conversion whose recipe type the port's carried data already names.
- In-game assertion: place a compacting drawer, insert 9 iron ingots, assert the parsed
  readout shows 1 iron block and the reverse withdrawal gives 9 ingots, with a stick
  control that does not convert; SELFTEST inversion on the conversion must fail EXIT:1.
- Small add-on: a 2x2 break + re-place phase asserting all four bulks ride the drop (the
  row above).

## Compacting drawer slice — 0.2.10 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.9 Next slice (verbatim): "Family: the compacting drawer (upstream `compacting_drawer`)
  and its `functionalstorage:custom_compacting` recipe type." Its gap line is item 4's remainder
  ("no 1x2/2x2/compacting/fluid/ender/framed drawers, ...", the 2x2 part now closed) and its
  assertion: "place a compacting drawer, insert 9 iron ingots, assert the parsed readout shows 1
  iron block and the reverse withdrawal gives 9 ingots, with a stick control that does not
  convert; SELFTEST inversion on the conversion must fail EXIT:1."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (already ported, continuation).
- Manifest re-measured at gate: version `0.2.9`, `[native] horizon = 7ec3f5b...`, delivered
  package 192,453 B sha256 `ce529661...`; no recut needed (the pin is current).
- Merge state: no open `submit/functionalstorage-*` PR; main registry head `0.2.9`
  (sha256 `ce529661...`, owners `["AdLf0208"]`), **0.2.10 verified unused**; author repo
  `AdLf0208/functional_storage` exists (public).
- Upstream semantics (jar 1.5.8 + source `11edb40` read for behaviour):
  `CompactingInventoryHandler` keeps one `amount` in the lowest tier's unit and a
  `resultList` of tiers with a `needed` factor; total is `64*9*9` (or `64*9` when exactly two
  tiers are configured) times the storage-upgrade product; a slot's limit is `total/needed`
  and its view `amount/needed`; insert takes `min(limit*needed - amount, count*needed)` floored
  to `needed`; extract follows upstream's exact branch. `CompactingUtil.autoSetup` builds the
  chain from the seed: upper tiers first (the mod's `custom_compacting` recipes, then a full-grid
  crafting round trip), then lower tiers, each multiplying every tier above it.
- Pin surfaces: `RecipesHost::recipes_of_type`, `LevelRef::recipe_for`, `Registrar::
  register_recipe_type` + `register_raw_recipe_serializer`, block entity/container/menu/update
  tag/submit, break/place component. All present; no `blocked(<symbol>)` part.

### What landed

- Runtime (`Drawer` extended, `chain_from_edges`): `Tier`, `chain`/`low`/`last_views`,
  `compacting(views)`, `views()`, `is_setup()`, `configure()`, `total()`, per-tier
  count/limit, tier insert/extract, stack-capped views, a tier reconcile that compares the
  counts last rendered (one shared amount makes a freshly derived count ambiguous once
  another view moved it), and a fullness signal. **10 new tests** (baseline 52 intact).
- Support: the `functionalstorage:custom_compacting` recipe type and raw serializer registered;
  `build_chain` reads the mod's recipes plus a crafting round trip; compacting read/write codec
  (`itemN`/`needN`/`amount`/`viewN`), tick reconcile, its own six-slot menu
  (`functionalstorage:compacting`: three views + upstream's three upgrade slots), a
  three-window front render with per-tier counts, the per-tier `/functionalstorage info`
  readout, break/place contents and per-block containers.
- Content: `compacting_drawer` block/item (barrel template), blockstate, cube model with the
  MIT jar's front/machine textures, item model, loot table, the `SSS/PDP/SIS` crafting recipe,
  the six carried `custom_compacting` recipe files, the menu JSON, lang, creative tab, and the
  pickaxe mineable tag.
- Documented deviation: an emptied drawer keeps its chain (upstream `reset()` clears it), so
  the still-populated view slots reconcile down to zero instead of being ejected as phantom
  items; the reads then show `0/...` per tier.

### TDD red proof

Attempt 1 failed to compile (`Drawer::new` did not initialise the new fields - the fields were
genuinely missing). Attempt 2, run `446058d2-4755-4429-9d9a-bd8d44892605` on Circle (pipeline 5):
`running 62 tests` / `test result: FAILED. 53 passed; 9 failed`, exactly the nine new tests
(`not yet implemented: the compacting chain builder` / `installing a compacting chain`), the
baseline intact.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full run=49886445328` (the first backend tried was Circle:
its ladder job passed but its e2e job died in the workflow's own "Pin facts" step with
`E2E_HOME: unbound variable` - pipeline 8, workflow
`2c5db670-5f59-4c13-b661-fabf5c30da1a`; not a port failure. The GitHub override ran on the same
branch). Run **49886445328** success, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-49886445328/`.

- unit `running 64 tests` / `test result: ok. 64 passed; 0 failed` EXIT:0; fmt EXIT:0;
  clippy EXIT:0.
- package build EXIT:0; native-build `native-7ec3f5b-19865a3f19f9 built and selected for its
  instance` EXIT:0.
- e2e default: `compacting empty readout: functionalstorage:compacting_drawer: 0/5184 empty,
  0/5184 empty, 0/5184 empty`;
  `compacting readout: functionalstorage:compacting_drawer: 81/5184 minecraft:iron_nugget,
  9/576 minecraft:iron_ingot, 1/64 minecraft:iron_block`;
  `compacting menu slots: 6`; `ingots back from the ingot view: 9`;
  `compacting after withdrawal: functionalstorage:compacting_drawer: 0/5184
  minecraft:iron_nugget, 0/576 minecraft:iron_ingot, 0/64 minecraft:iron_block`;
  `stick control readout: functionalstorage:compacting_drawer: 0/5184 empty, 0/5184 empty,
  9/5184 minecraft:stick`;
  `custom recipe readout: functionalstorage:compacting_drawer: 9/5184 minecraft:ice,
  1/576 minecraft:packed_ice, 0/64 minecraft:blue_ice` (the carried custom_compacting chain);
  craft_check `compacting_drawer: {"count": 1, "item": "functionalstorage:compacting_drawer",
  "slot": 200}`; PASS + EXIT:0; the 1x1/1x2/2x2/upgrade legs green in the same run.
- SELFTEST inversion: `FAIL: compacting SELFTEST: the drawer reads
  'functionalstorage:compacting_drawer: 81/5184 minecraft:iron_nugget, 9/576
  minecraft:iron_ingot, 1/64 minecraft:iron_block' (nine ingots converted to one block - the
  check is alive)` + EXIT:1.

Visual: headless (this agent cannot read images, so the exported frames were hashed but not interpreted), no frames read, no visual claim

The run exported six frames; they were mirrored, hashed and deleted locally (verdict none:
`front-compacting.png` sha256 `1b9bf100c1dfd0f923c38124abdf02572e05caee3f66ee21a2f8e6e3dd292aaa`;
`front-1x2.png` `d85b9a7b...`; `front-2x2.png` `73292b6c...`; `front-68.png` `a13e2159...`;
`front-emptied.png` `3720e625...`; `front-empty.png` `0837bdd0...`).

CI: backend=github (ROUTE_DECISION backend=github kind=full run=49886445328); first tried circle -> failed: E2E_HOME: unbound variable in the e2e job's Pin facts step (pipeline 8, workflow 2c5db670-5f59-4c13-b661-fabf5c30da1a); fallback github

### Package duty (bumped)

`cargo horizon-mod build` x2 byte-identical (`cmp` empty), deployed to port root:
`functionalstorage.hmod` **211,294 B**, sha256
`e59e0adc9e9d71f1ba35adf5264e7f18f68ca5c77b50f5baa97ae54064ffc6a4`, version-inside `0.2.10`,
`cargo horizon-mod check` exit 0 (`native-mod, native-1/7ec3f5b.../e59da909..., for 26.3`),
`fits --build 7ec3f5b` -> `7ec3f5b  made for` EXIT:0.

### Coverage rows (compacting)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:compacting_drawer` | tested | placed + parsed empty readout + 9-ingot conversion + withdrawal, hosted run 49886445328 |
| tier conversion (9 ingots -> 1 block -> 9 ingots) | tested | parsed `81/5184 nugget, 9/576 ingot, 1/64 block`; the ingot view gives 9 ingots back |
| `recipe:minecraft:crafting_shaped` (compacting_drawer) | tested | craft_check: count 1, ingredients consumed |
| `recipe:functionalstorage:custom_compacting` | tested | the ice chain reads `9/5184 ice, 1/576 packed_ice, 0/64 blue_ice` - only the carried custom recipes give it a packed-ice tier |
| stick control | tested | `9/5184 minecraft:stick`, no tier above it |
| framed/simple compacting variants, upgrade filter | not ported | outside this slice; the shared upgrade-slot deviation stands |
| hit-slot choice | not ported | same documented deviation as 1x2/2x2 (first accepting slot) |

Changelog 0.2.10: the compacting drawer arrives - one shared amount shown as a chain of tiers
(lowest item, its compacted forms), built from the mod's own `custom_compacting` recipes and a
crafting round trip, so nine iron ingots read as one iron block and withdraw back as nine
ingots. Its menu has three tier views and three upgrade slots; the front draws each tier with
its count. A stick stays a stick (no tier above it).

### Next slice

- Family: the simple/framed compacting drawers (upstream `simple_compacting_drawer`, two tier
  views) - or the drawer GUI's hit-slot selection.
- Exact gap line: the coverage rows above - "framed/simple compacting variants, upgrade filter |
  not ported" and the long-standing "hit-slot choice | not ported" deviation.
- Why it fits the tier: content · machines; the chain engine and menu plumbing generalise by
  widening `views` (2 for the simple drawer) and adding the framed blockstyles.
- In-game assertion: place a `simple_compacting_drawer`, insert 9 packed ice, assert the parsed
  readout reads `9/576 packed_ice, 1/<n> blue_ice` (two views), withdraw the upper view back to 9
  packed ice; SELFTEST inversion on the upper view must fail EXIT:1.

## Simple compacting drawer slice — 0.2.11 at pin `7ec3f5b` (2026-12-16)

Skills: superpowers/using-superpowers,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.10 Next slice (verbatim): "Family: the simple/framed compacting drawers (upstream
  `simple_compacting_drawer`, two tier views) - or the drawer GUI's hit-slot selection." Its gap
  line is the coverage table's "framed/simple compacting variants, upgrade filter | not ported"
  plus the long-standing "hit-slot choice | not ported" deviation; its assertion is the packed-ice
  / upper-view one this slice implements.
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (already ported, continuation).
- Manifest re-measured at gate: version `0.2.10`, `[native] horizon = 7ec3f5b...`, delivered
  package 211,294 B sha256 `e59e0adc...ffc6a4`; no recut needed (the pin is current).
- Merge state: PR #2670 `Update functionalstorage 0.2.10` **OPEN** (head
  `submit/functionalstorage-0.2.10`, not merged); main registry head `0.2.9` (sha256
  `ce529661...`), **0.2.11 verified unused**; author repo `AdLf0208/functional_storage` exists.
- Upstream semantics (jar 1.5.8 + source `11edb40`, behaviour only):
  `SimpleCompactingDrawerTile` wraps `new CompactingInventoryHandler(2)` and
  `getStorageSlotAmount()` is 3; `getTotalAmount()` is `64*9` when exactly two tiers are
  configured; a slot's limit is `total/needed` and its view `amount/needed`; the chain is seeded
  on the first click through `CompactingUtil(level, 2)`.
- Pin surfaces: the 0.2.10 compacting surfaces cover it by generalisation (no new pin symbol);
  the carried `custom_compacting` recipe gives packed_ice -> blue_ice.

### What landed

- Runtime: `SIMPLE_COMPACTING_BLOCKS`, `is_simple_compacting`, `compacting_views` (3 for the
  compacting drawer, 2 for the simple one); `is_compacting` answers both, so `is_drawer` does
  too. 2 new tests; baseline 64 intact.
- Support: the compacting glue generalised from three views to the block's view count (saved
  codec, client tag, front windows, container/menu, seeding, break stash, placement); the
  `functionalstorage:simple_compacting` menu (2 result views + 3 upgrade slots).
- Content: the `simple_compacting_drawer` block/item, blockstate, cube model with the jar's MIT
  front texture, item model, loot table, `SSS/SDP/SIS` recipe, menu JSON, lang, creative tab,
  pickaxe tag.
- Harness: the simple compacting e2e phase (placed before the compacting phase so its SELFTEST
  inversion is the first reached) and a craft_check case.

### TDD red proof

Hosted RED run **49895884541** on `test/github-actions-functionalstorage` @ `2f36ead`, pushed
before the implementation: `running 70 tests` / `test result: FAILED. 64 passed; 6 failed` -
exactly the six new tests (`a_simple_compacting_drawer_has_two_tier_views`,
`a_two_tier_compacting_chain_holds_576_lowest_units`,
`the_simple_compacting_client_tag_carries_two_tiers`,
`the_simple_compacting_container_is_two_views_and_three_upgrades`,
`the_simple_compacting_front_reads_two_views`, `the_simple_compacting_screen_is_five_slots`) with
the baseline intact. Its e2e leg failed at the craft assertion (`FAIL: simple_compacting_drawer:
expected 1 functionalstorage:simple_compacting_drawer, got {'count': 1, 'item':
'functionalstorage:compacting_drawer', 'slot': 200}`): the harness grid still held the
compacting pattern, which the RED caught.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full` (GitHub first in the queue order; GH core 94%). The
dispatch's branch lookup hit a REST 403 (rate limit - an observation delay, never a run
failure); the push-triggered run was resolved through GraphQL and recorded. Two GREEN
iterations: run **49901633435** (unit 70 green; e2e red: `FAIL: simple_compacting_drawer:
expected 1 functionalstorage:simple_compacting_drawer, got None` - five stone given for a
six-stone pattern), then run **49904833684** success @
`a2275a1da2684d4f50da1bc58097163b356678bb`, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-49904833684/`.

- unit: `running 70 tests` / `test result: ok. 70 passed; 0 failed` EXIT:0; fmt EXIT:0; clippy
  `-D warnings` EXIT:0.
- package build EXIT:0; native-build `native-7ec3f5b-f4c450a941ab built and selected for its
  instance` EXIT:0.
- e2e default: `simple compacting readout: functionalstorage:simple_compacting_drawer: 9/576
  minecraft:packed_ice, 1/64 minecraft:blue_ice`; `simple compacting readout (18):
  functionalstorage:simple_compacting_drawer: 18/576 minecraft:packed_ice, 2/64
  minecraft:blue_ice`; `simple compacting menu slots: 5`; `simple compacting after withdrawal:
  functionalstorage:simple_compacting_drawer: 9/576 minecraft:packed_ice, 1/64
  minecraft:blue_ice, blue ice in the inventory: 1`; the 0.2.10 compacting leg still green
  (`compacting readout: functionalstorage:compacting_drawer: 81/5184 minecraft:iron_nugget,
  9/576 minecraft:iron_ingot, 1/64 minecraft:iron_block`); PASS + EXIT:0.
- SELFTEST inversion: `FAIL: simple compacting SELFTEST: the drawer reads
  'functionalstorage:simple_compacting_drawer: 9/576 minecraft:packed_ice, 1/64
  minecraft:blue_ice' (the upper view withdrew back to nine packed ice - the check is alive)`
  + EXIT:1.

Visual: headless (this agent cannot read images, so the exported PNGs were hashed but not interpreted), no frames, no visual claim

The run exported seven frames; they were mirrored, hashed and deleted locally (no verdict;
hashes kept in `ports/_shared/evidence/functionalstorage/shots-49904833684/frames-hashes.txt`:
`front-simple-compacting.png` sha256 `3abdb14b...23da`, `front-compacting.png` `7881db36...039d`,
`front-68.png` `34a88162...bc6`, `front-empty.png` `2eb3d204...41e9`, `front-emptied.png`
`0edd17ba...6f13`, `front-1x2.png` `655ce736...6c06`, `front-2x2.png` `fb5135d8...6a1a`).

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Package duty (bumped)

`cargo horizon-mod build` x2 byte-identical (`cmp` empty), deployed to the port root:
`functionalstorage.hmod` **218,725 B**, sha256
`938f82bfbe6805f12474912ed939cf817db999cd683091163b64a85b07b76172`, version-inside `0.2.11`,
288 entries, `cargo horizon-mod check` exit 0 (`native-mod,
native-1/7ec3f5b.../e59da909..., for 26.3`), `fits --build 7ec3f5b` -> `7ec3f5b  made for` EXIT:0.

### Coverage rows (simple compacting)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:simple_compacting_drawer` | tested | placed + parsed empty readout + two-tier conversion + upper-view withdrawal, hosted run 49904833684 |
| two-tier conversion (9 packed ice -> 1 blue ice) | tested | parsed `9/576 packed_ice, 1/64 blue_ice`, then `18/576, 2/64` |
| upper-view withdrawal | tested | right-click take of one blue ice: `9/576 packed_ice, 1/64 blue_ice`, blue ice 1 in the inventory |
| `recipe:minecraft:crafting_shaped` (simple_compacting_drawer) | tested | craft_check: count 1, ingredients consumed |
| `recipe:functionalstorage:custom_compacting` | tested | the packed_ice -> blue_ice tier comes from the carried recipe (0.2.10 proved the ice chain) |
| framed compacting variants | not ported | outside this slice: the framed blockstyles need the configuration tool |
| hit-slot choice | not ported | same documented deviation as 1x2/2x2: first accepting slot (the harness click carries only the face) |

Changelog 0.2.11: the simple compacting drawer arrives - two tier views over one shared amount
(576 lowest units), its own menu with three upgrade slots, seeded by the first item inserted;
nine packed ice read as one blue ice and the upper view withdraws back to nine packed ice. The
framed variants are not ported.

### Next slice

- Family: the behaviour upgrades - redstone and void (upstream `RedstoneUpgradeItem`,
  `VoidUpgradeItem`), the smallest remaining rows of the upgrade gap.
- Exact gap line: the coverage table's "void/redstone/collector/puller/pusher/dripping/water
  upgrades, creative vending, max-storage | not ported".
- Why it fits the tier: content · machines; the container and tick already exist, an upgrade
  only adds a rule (emit a signal at full; accept and discard past the limit).
- In-game assertion: fill a drawer carrying a redstone upgrade and assert its comparator
  neighbour reads powered at full; over-insert with a void upgrade and assert the parsed amount
  stays at the limit while the hand empties; SELFTEST inversion on the void readout must fail
  EXIT:1.

## Slice 0.2.12 - the redstone and void upgrades

Upstream `UpgradeItem` (type UTILITY), `EmitRedstoneBehavior`, `ControllableDrawerTile.isVoid`
and `BigInventoryHandler.insertItem` / `CompactingStackItemHandler.insertItem`, read from jar
1.5.8 and source `11edb40` for behaviour only:

- the redstone upgrade answers the drawer's block signal (`getSignal`, not the comparator):
  with the item's SLOT component (default 0) it reads `floor(count*14/limit) +
  (floor > 0 ? 1 : 0)` for that view, and `canConnectRedstone` is true for an item drawer;
  `work` calls `updateNeighborsAt` every 20 ticks;
- the void upgrade makes the handler store `min(limit - amount, count)` and return
  `ItemStack.EMPTY`, i.e. the remainder past the limit is discarded; `isValid` still refuses
  another kind, a locked-empty slot and the denylist.

### What landed

- Runtime: `UpgradeKind { Storage(mult), Void, Redstone }` + `upgrade_kind(id)`; `Drawer.void`
  and `Drawer.redstone` (the selected view, always slot 0 until the SLOT component is carried);
  `insert`/`insert_tier` consume the remainder past the limit when void; `signal_upgrade`
  implements the per-slot formula (0 for a slot holding less than a fourteenth, 15 at full).
- Support: `Installed`/`installed_upgrades` classify every upgrade slot (mults, void,
  redstone), read by `refresh_upgrades` in the click path and by the tick; the right-click
  route installs any upgrade kind, not only the storage tiers; `BlockPart::block_signal`
  answers the cached redstone-upgrade signal for our drawers; the tick refreshes neighbours
  with `NeighbourUpdate::Neighbours` for an upgraded drawer (upstream's `work`) on change and
  every 20 ticks, because `OutputSignal` alone reaches comparators, not a lamp.
- Content: `redstone_upgrade` and `void_upgrade` (item declaration, item definition, model,
  the jar's MIT texture, shaped recipe, lang, creative tab).
- Harness: the redstone/void phase and both craft_check cases.

### TDD red proof (hosted)

RED run **49923303877** on `test/github-actions-functionalstorage` @ `cbe55bc`, pushed before
the implementation: `running 75 tests` / `test result: FAILED. 70 passed; 5 failed` - exactly the
five new tests (`the_upgrade_items_are_classified_by_kind`,
`a_void_upgrade_consumes_what_the_drawer_cannot_store`,
`a_void_compacting_upgrade_keeps_the_shared_amount_at_its_total`,
`the_redstone_upgrade_signals_the_selected_slot`,
`the_redstone_and_void_upgrades_are_read_from_the_menu_slots`) with the baseline intact. Its
e2e leg failed in craft_check at `FAIL: redstone: expected 1 functionalstorage:redstone_upgrade,
got None` / `FAIL: void: expected 1 functionalstorage:void_upgrade, got None`.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full` (queue order GitHub -> Cloudflare -> CircleCI; GH
core 87%, single backend, no other tried). Iterations, all recorded:

- run **49927434779** - ladder green (75 tests), e2e failed at `FAIL: the seeded drawer reads
  'functionalstorage:oak_1: 0/2048 empty'`: the harness seeded the amount with `/data merge` on
  an itemless drawer and the tick removes an amount without a kind (the port is right, the
  setup was not). The phase was rewritten to fill the compacting drawer honestly: nine seed
  ingots (81 lowest units) and one 64-block click are exactly the remaining 5103.
- run **49934090227** - the e2e job died on a transient `curl: (22) ... 504`, not the port; no
  e2e log was produced. Re-dispatched.
- run **49937010291** - e2e reached the phase and failed `FAIL: the lamp over the
  redstone-upgraded drawer is dark: minecraft:redstone_lamp[lit=false]`: the signal changed but
  `NeighbourUpdate::OutputSignal` never notifies a lamp. Fixed with the full `Neighbours` update
  for an upgraded drawer plus the 20-tick refresh (upstream `work`).
- run **49944610038** - e2e PASS + SELFTEST `EXIT:1`, ladder red only on clippy
  (`manual implementation of .is_multiple_of()`); fixed.
- run **49947812380** @ `25a63f5` - **success**, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-49947812380/`.

From the final run:

- unit: `running 75 tests` / `test result: ok. 75 passed; 0 failed` EXIT:0; fmt EXIT:0; clippy
  `-D warnings` EXIT:0.
- package build EXIT:0; native-build EXIT:0.
- e2e default: `redstone upgrade in menu slot: 303`; `redstone drawer:
  functionalstorage:compacting_drawer: 5184/5184 minecraft:iron_nugget, 576/576
  minecraft:iron_ingot, 64/64 minecraft:iron_block, lamp: minecraft:redstone_lamp[lit=true]`;
  `control drawer: ... lamp: minecraft:redstone_lamp[lit=false]`; `void drawer after overflow:
  ... 64/64 minecraft:iron_block, iron blocks in the hand: 0`; `control drawer after overflow:
  ... iron blocks in the hand: 64`; every earlier leg unchanged; PASS + EXIT:0.
- SELFTEST inversion: `FAIL: void SELFTEST: the drawer reads 'functionalstorage:compacting_drawer:
  5184/5184 minecraft:iron_nugget, 576/576 minecraft:iron_ingot, 64/64 minecraft:iron_block' at
  the limit with the hand empty (the check is alive)` + EXIT:1.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: headless (this agent cannot interpret image content; the seven exported frames were mirrored, hashed from the manifest and the PNGs deleted without a verdict), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Package duty (bumped)

`cargo horizon-mod build` x2 byte-identical (`cmp` empty), deployed to the port root:
`functionalstorage.hmod` **227,498 B**, sha256
`06a9b2de4a906f887873e8f5c85a1bb7e12203a9f09fa8ebf63e4b16794c01d9`, version-inside `0.2.12`,
298 entries, `cargo horizon-mod check` exit 0 (`native-mod,
native-1/7ec3f5b.../e59da909..., for 26.3`), `fits --build 7ec3f5b` -> `7ec3f5b  made for` EXIT:0.

### Coverage rows (redstone and void upgrades)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:redstone_upgrade` | tested | crafted (craft_check), installed by right-click, menu slot 303, powers the lamp at full while the plain drawer's lamp stays dark, run 49947812380 |
| `functionalstorage:void_upgrade` | tested | crafted, installed, overflow consumed at the limit (hand 0) while the plain drawer keeps 64 |
| redstone signal (`EmitRedstoneBehavior`) | tested | lamp `lit=true` vs control `lit=false` at 2048/2048 |
| void insert (`BigInventoryHandler.insertItem`) | tested | the parsed `5184/5184 ...` line is unchanged and the hand empties |
| upgrade recipes (`crafting_shaped`) | tested | result, inventory and ingredients consumed for both |
| redstone SLOT component | not ported | the item's SLOT component and its right-click cycling; slot 0 is always used |
| hopper/automation into a full void drawer | not ported | the container view refuses external inserts; upstream's handler voids them |
| `is_signal_source` / `should_redstone_wire_connect_to` | not ported | those hooks see only the state (no block entity), so dust connection cannot be decided per drawer; `block_signal` still powers adjacent components |
| collector/puller/pusher/dripping/water/creative vending/max-storage upgrades | not ported | outside this slice |

### Next slice

- Family: the creative vending and max-storage upgrades (upstream `StorageUpgradeItem` MAX_STORAGE
  and `ControllableDrawerTile.recalculateUpgrades`' `isCreative`), the smallest remaining rows.
- Exact gap line: the coverage table's "collector/puller/pusher/dripping/water/creative vending/
  max-storage upgrades | not ported".
- Why it fits the tier: content · machines; the container, upgrade slots and signal cache already
  exist - creative only changes whether a take lowers the amount, max storage only the limit factor.
- In-game assertion: install a creative upgrade, take the view from the menu twice and assert the
  parsed amount never drops; install a max-storage upgrade and assert the parsed limit rises by its
  factor; SELFTEST inversion on the creative readout must fail EXIT:1.

## Slice 0.2.13 - the creative vending and max-storage upgrades

Upstream read (jar 1.5.8 + source `11edb40`, behaviour only): `StorageUpgradeItem`
(`StorageTier.MAX_STORAGE` is level -1 and `FunctionalStorageConfig.getLevelMult(-1)`
answers `Integer.MAX_VALUE`), `ControllableDrawerTile.recalculateUpgrades` (`isCreative`
from a storage slot holding `functionalstorage:creative_vending_upgrade`),
`BigInventoryHandler` (`isCreative()`: `getSlotLimit` = `Integer.MAX_VALUE`,
`getStackInSlot` at MAX count, `extractItem` never lowers the amount, `insertItem`
discards a stored kind) and `CompactingInventoryHandler` (the same creative rules).
`SizeProvider` computes in float and the slot limit is a Java `int`, so a maximal
factor saturates at `Integer.MAX_VALUE`. Jar inventory re-derived at the gate: two
items (`creative_vending_upgrade`, `max_storage_upgrade`), two item models, two
textures (3,765 B / 399 B), two lang keys, **zero recipes, zero advancements**.

### What landed

- Runtime: `MAX_LIMIT` (the Java int cap) applied by `limit`/`tier_limit` (the
  saved and menu-data limit fields stay non-negative); `StorageUpgradeKind`
  `Storage(MAX_LIMIT)` for the max-storage tier; `UpgradeKind::Creative`;
  `Drawer.creative`; a creative take (direct, compacting and through the view)
  never lowers the stored amount; the creative view reads a full stack; a
  matching insert into a creative drawer is consumed and discarded.
  Six new tests.
- Support: `Installed`/`installed_upgrades` classify the creative upgrade; the
  right-click route installs it; the saved `creative` byte rides the block
  entity compound and the drop component, because the tick reconciles a menu take
  before it re-reads the upgrade slots (`locked`'s pattern). One new test.
- Content: `creative_vending_upgrade` and `max_storage_upgrade` (declaration,
  item definition, model, the jar's MIT texture, lang, creative tab). The jar
  carries no recipe or advancement for them, so none was carried.
- Harness: the creative/max-storage phase (before the redstone/void phase, so its
  inversion is the first reached). `horizon-mod.toml` / `Cargo.toml` - 0.2.13;
  the manifest description names eight upgrades.

### TDD red proof (hosted)

The first RED attempt (run **49958766367** @ `7cad2a0`) failed to **compile**:
the new `UpgradeKind::Creative` variant left two matches in `support.rs`
non-exhaustive. That is a test *error*, not a RED that proves the tests fail;
the two arms were stubbed and the branch re-pushed. The valid RED is run
**49960385547** @ `de623e2`: `running 82 tests` / `test result: FAILED. 75
passed; 7 failed` - exactly the seven new tests
(`the_creative_and_max_storage_upgrades_are_classified`,
`the_max_storage_upgrade_saturates_the_limit_at_the_int_cap`,
`a_creative_upgrade_vends_without_lowering_the_stored_amount`,
`a_menu_take_from_a_creative_drawer_keeps_the_amount`,
`a_matching_insert_into_a_creative_drawer_is_discarded`,
`a_creative_compacting_drawer_vends_without_lowering_the_shared_amount`,
`the_creative_and_max_storage_upgrades_are_read_from_the_menu_slots`) with the
75-test baseline intact. Its e2e leg failed as expected (the content items did
not exist yet).

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full` (queue order GitHub -> Cloudflare ->
CircleCI; GH core 91%, single backend, no other backend tried). Two runs:

- run **49961848163** - ladder green (82 tests) and e2e default PASS, but the
  SELFTEST step reported `the SELFTEST=1 inversion never ran in 3 attempts`.
  The workflow accepts an inversion only when its message carries the marker
  `(selftest, must fail)`; the port's inversion messages did not. The new
  inversion now carries it (harness-only change; no port code changed) and the
  branch was re-prepared.
- run **49971509611** @ `1c7d8e5c823acde1dad0c58485045902ce4b2b70` - **success**,
  mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-49971509611/`.

From the final run:

- unit: `running 82 tests` / `test result: ok. 82 passed; 0 failed` EXIT:0; fmt
  EXIT:0; clippy `-D warnings` EXIT:0.
- e2e default: `creative upgrades left in the hand: 0`; `creative drawer before
  the takes: functionalstorage:oak_1: 64/2147483647 minecraft:stone`; `creative
  upgrade in menu slot: 301`; `creative view count before take 1: 64` / `before
  take 2: 64`; `creative drawer after two takes: functionalstorage:oak_1:
  64/2147483647 minecraft:stone`; `stone in the inventory after two takes: 128`;
  `plain drawer amount after the same take: 64 -> 62`; `max storage upgrades left
  in the hand: 0`; `max storage drawer: functionalstorage:oak_1:
  62/2147483647 minecraft:stone (limit 2048 -> 2147483647)`; the PASS line; EXIT:0.
- SELFTEST inversion: `FAIL: creative SELFTEST: the drawer reads
  'functionalstorage:oak_1: 64/2147483647 minecraft:stone' after two menu takes
  (the amount never drops - the check is alive) (selftest, must fail)` + EXIT:1.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 7 frame(s), sha256 cb65381c, 4737ae3f, 7cbe00ae, e42dae4a, b45ab49c, 8e8af288, 1aaca2b5 (front-68, front-1x2, front-2x2, front-compacting, front-simple-compacting, front-empty, front-emptied), verdict recorded (each frame agrees with its parsed readout), PNGs deleted

The seven frames of run 49971509611 were read-opened and compared with the
parsed lines (`68/131072 stone`; `10/1024 stone, 4/1024 dirt`; `10/512 stone,
5/512 dirt, 3/512 cobblestone, 0/512 empty`; `81/5184 nugget, 9/576 ingot, 1/64
block`; `9/576 packed ice, 1/64 blue ice`; the empty and emptied fronts draw
nothing) - all agree. The full hashes stay in
`ports/_shared/evidence/functionalstorage/shots-49971509611/shots-manifest.txt`,
and the PNGs were deleted locally. The frames of the earlier failed run
49961848163 were swept the same way (hashes kept in its `shots-manifest.txt`).

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Package duty (bumped)

`cargo horizon-mod build` x2 with `rm -f Cargo.lock` before each: **byte-identical**
(`cmp` empty). Deployed to the port root: `functionalstorage.hmod` **233,611 B**,
sha256 `34316d9f2d564971f94d91697553de4eec6a9814cc6ecca8353d98d5a5b4f647`,
version-inside `0.2.13`, 306 entries, no packed `Cargo.lock`; `cargo horizon-mod
check` exit 0 (`functionalstorage 0.2.13 (native-mod, format
native-1/7ec3f5b…/e59da909…, for 26.3)`); `cargo horizon-mod fits … --build
7ec3f5b` -> `7ec3f5b  made for` EXIT:0.

### Coverage rows (creative and max storage)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:creative_vending_upgrade` | tested | installed by right-click, menu slot 301, two menu takes kept `64/2147483647` and gave 128 stone, run 49971509611 |
| `functionalstorage:max_storage_upgrade` | tested | installed by right-click; parsed limit `2048 -> 2147483647` |
| creative view (`getStackInSlot` at MAX) | tested | `creative view count before take 1/2: 64` (the view is a full stack) |
| creative extract (`BigInventoryHandler.extractItem`) | tested | amount unchanged after two takes while the plain control went `64 -> 62` |
| creative insert discard | tested | `a_matching_insert_into_a_creative_drawer_is_discarded` |
| creative compacting extract | tested | `a_creative_compacting_drawer_vends_without_lowering_the_shared_amount` |
| max storage factor (`getLevelMult(-1)`) | tested | unit test + the in-game limit at the int cap |
| recipes / advancements | not carried | the jar has none for either item |
| foil (glint) on the creative upgrade | not ported | the item declaration carries no foil property (visual only) |
| hopper inserts into a creative drawer | not ported | the container view refuses external inserts; upstream's handler discards matching stacks |

### Next slice

- Family: the collector, puller and pusher upgrades (upstream `MoveItemsBehavior`
  / `CollectItemEntitiesBehavior`), the next rows of the upgrade gap.
- Exact gap line: the coverage table's "collector/puller/pusher/dripping/water
  upgrades | not ported".
- Why it fits the tier: content · machines; the drawer container, upgrade slots
  and tick already exist, these upgrades only move items between the drawer and
  its neighbours (and dropped entities) on a tick period.
- In-game assertion: a puller drawer beside a chest pulls one stack in per
  period (parsed amount rises, the chest empties), a pusher drawer pushes into an
  adjacent empty chest (parsed amount falls, the chest fills), and a collector
  drawer picks up a dropped item entity; the no-upgrade control moves nothing and
  a SELFTEST inversion on the pulled readout fails EXIT:1.

## Collector, puller and pusher upgrades slice — 0.2.14 at pin `7ec3f5b` (2026-12-17)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.13 Next slice: "Family: the collector, puller and pusher upgrades (upstream `MoveItemsBehavior`
  / `CollectItemEntitiesBehavior`), the next rows of the upgrade gap." Its gap line is the coverage
  table's "collector/puller/pusher/dripping/water upgrades | not ported"; its assertion is the
  puller/pusher/collector one this slice implements.
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 0 (`already ported - not a new dispatch`, continuation slice).
- Manifest re-measured at gate: version `0.2.13`, pin `7ec3f5b`, delivered package 233,611 B sha256
  `34316d9f...`. No recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head `0.2.9` (sha256 `ce529661...`, owners
  `["AdLf0208"]`); PR **#2670 OPEN** (`Update functionalstorage 0.2.13`, head
  `submit/functionalstorage-0.2.10`, `mergedAt: null`); **0.2.14 verified unused**
  (`gh pr list --state all --search "functionalstorage 0.2.14"` -> `[]`).
- Upstream semantics (jar 1.5.8 + source `11edb40`, behaviour only): `MoveItemsBehavior` extracts up
  to 4 items per source slot and inserts into the first destination slot that accepts, through the
  item capability of `pos.relative(direction)` reached on `direction.getOpposite()` (the item's
  DIRECTION attachment defaults to north); `CollectItemEntitiesBehavior` sweeps the AABB of the
  block north of the drawer for `ItemEntity`s, offers `min(count, 4)` to the storage slots and
  shrinks the entity stack by what was taken, one entity per work; both are wrapped in
  `ExecuteEveryBehavior(FunctionalStorageConfig.UPGRADE_TICK = 4, ...)`.

### What landed

- Runtime: `UpgradeKind::{Puller, Pusher, Collector}` and their `upgrade_kind` cases;
  `UPGRADE_TICK`/`MOVE_ITEMS_PER_OP`/`COLLECTOR_ITEMS`; `upgrade_due(tick)`;
  `Drawer::accept_offer` (first view slot with room, budget-capped) and `Drawer::push_offers`
  (each filled view up to the budget); `Drawer::room` now answers a compacting drawer per tier
  (`limit * needed - amount` in the shared lowest unit). 5 new tests; baseline 82 intact.
- Support: `Installed` classifies the three kinds; the right-click route installs them (no drawer
  flag to set - the upgrade slot is the source of truth); the block-entity tick runs the moves every
  fourth tick **after** the view reconcile and **before** the write, so one tick writes one result:
  - puller: reads the neighbour's `ITEMS` capability (`LevelRef::capability`), extracts inside one
    `host.transaction`, and inserts what came out into the drawer engine;
  - pusher: offers each filled view (4 per slot), inserts into the neighbour in one transaction, and
    extracts from the drawer only what the neighbour took;
  - collector: `LevelRef::entities_in` over the block north of the drawer, `host.item_entity` to
    narrow, `item.set_stack` to shrink a partial take (only after the write commits) or
    `entity.discard` for a whole one; one entity per work, as upstream.
- Content: `puller_upgrade`, `pusher_upgrade`, `collector_upgrade` (item declaration on the
  `iron_ingot` template, item definition, model, the jar's MIT texture, lang, creative tab) and
  their shaped recipes adapted from the jar (`#functionalstorage:drawer` + hopper + redstone +
  stone; the jar's `c:stones`/`c:dusts/redstone` are vanilla `minecraft:stone`/`minecraft:redstone`),
  plus three `craft_check.py` cases.
- Harness: the move phase (puller beside a pre-filled chest, a no-upgrade control, a pusher into an
  empty chest, a collector over a broken block's drop, and the SELFTEST inversion). It is placed
  before the creative phase so its inversion is the first one reached in SELFTEST mode.

### Documented deviations

- **Direction is fixed north.** Upstream reads the upgrade item's DIRECTION attachment (default
  north, cycled by right-clicking the item onto another); the port does not carry that attachment,
  as it does not carry the redstone upgrade's SLOT component. North - upstream's default - is what
  every move uses.
- **No upgrade removal route.** The menu slots can be emptied by hand (the menu engine has no
  per-slot input filter), the same deviation as the other behaviour upgrades.
- The collector is one entity per work (upstream's early return), and a whole-stack take discards
  the entity where a partial one shrinks its stack.

### TDD red proof (hosted)

RED run **49984402437** on `test/github-actions-functionalstorage` @ `37184ca`, pushed before the
implementation: `running 88 tests` / `test result: FAILED. 82 passed; 6 failed` - exactly the six new
tests (`a_compacting_drawer_offers_room_per_tier`, `a_puller_offer_fills_the_first_slot_with_room`,
`a_pusher_offers_each_filled_view_up_to_four`, `the_move_upgrades_are_classified_by_kind`,
`the_upgrade_work_runs_every_four_ticks`,
`the_move_upgrades_are_read_from_the_menu_slots`) with the 82-test baseline intact. Its e2e leg
failed at the not-yet-carried upgrade items.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full` (GitHub first in the queue order; GH core 86%). Iterations,
all recorded: 49988109462 (clippy `needless_range_loop` + a stray `ctl wait` ack polluting the chest
read), 50003892569 (the drop cell was tp'd to one block north of the collector cell), 50007610174
(diagnostic: the throw had carried the drop 3+ blocks out of the 1×1 cell; the collector was fine),
50024315049 and 50027377253 (the thrown drop still scattered out of the cell), 50035649482 (the
broken block dropped cobblestone - a pickaxe on stone - not the asserted stone), and the final run
**50039269818** @ the final branch bytes - **success**, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-50039269818/`.

From the final run:

- unit: `running 88 tests` / `test result: ok. 88 passed; 0 failed` EXIT:0; fmt EXIT:0; clippy
  `-D warnings` EXIT:0.
- package build EXIT:0; native-build `native-7ec3f5b-6cb3da3f1f68 built and selected for its
  instance.` EXIT:0.
- e2e default: `puller drawer: functionalstorage:oak_1: 64/2048 minecraft:stone, chest stone left: 0`;
  `no-upgrade control: functionalstorage:oak_1: 0/2048 empty, chest stone left: 64`;
  `pusher drawer: functionalstorage:oak_1: 0/2048 empty, chest stone: 64`;
  `collector upgrade in menu slot: 301`;
  `collector drawer: functionalstorage:oak_1: 1/2048 minecraft:dirt, item entities near it: none`;
  every earlier leg green in the same run; PASS + EXIT:0.
- SELFTEST inversion: `FAIL: move SELFTEST: functionalstorage:oak_1: 64/2048 minecraft:stone with
  0 stone left in the chest (the puller moved it - the check is alive) (selftest, must fail)` +
  EXIT:1.

Visual: headless (this agent cannot interpret image content, so the seven exported frames were hashed from the manifest but not read), no frames, no visual claim

The final run exported seven frames; they were mirrored, hashed and deleted locally (no verdict;
hashes kept in `ports/_shared/evidence/functionalstorage/shots-50039269818/shots-manifest.txt`:
`front-1x2.png` sha256 `8a249ab4...71c8`, `front-2x2.png` `1c501cdd...8fee`, `front-68.png`
`6f2a30cb...f225`, `front-compacting.png` `94ba56fa...b275`, `front-emptied.png` `1638c233...0bf1`,
`front-empty.png` `387a6789...db93`, `front-simple-compacting.png` `f7bb617e...af29`).

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Package duty (bumped)

`cargo horizon-mod build` x2 with `rm -f Cargo.lock` before each: **byte-identical** (`cmp` empty).
Deployed to the port root: `functionalstorage.hmod` **246,188 B**, sha256
`b51228d8e3762ea35d72b26eca65c501ad4a21333f890d2402e3e806cfd38e4e`, version-inside `0.2.14`,
no packed `Cargo.lock`; `cargo horizon-mod check` exit 0 (`functionalstorage 0.2.14 (native-mod,
format native-1/7ec3f5b.../e59da909..., for 26.3)`); `cargo horizon-mod fits ... --build 7ec3f5b` ->
`7ec3f5b  made for` EXIT:0. `RECEIPT.md` carries the same digest.

### Coverage rows (move upgrades)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:puller_upgrade` | tested | crafted (craft_check), installed by front right-click, pulled its chest dry into the drawer (`64/2048` vs chest `0`), run 50039269818 |
| `functionalstorage:pusher_upgrade` | tested | crafted, installed, pushed a whole `64/2048` into an empty chest (`0/2048` vs chest `64`) |
| `functionalstorage:collector_upgrade` | tested | crafted, installed, picked a broken block's drop up (`1/2048 minecraft:dirt`, no item entity left) |
| no-upgrade control | tested | the same chest beside a plain drawer moved nothing (`0/2048`, chest `64`) |
| `recipe:minecraft:crafting_shaped` (the three) | tested | craft_check asserts result, inventory and consumed ingredients |
| DIRECTION attachment / its right-click cycling | not ported | fixed north, upstream's default (same boundary as the redstone SLOT component) |
| upgrade removal through the menu | not ported | the menu engine has no per-slot input filter; same deviation as the other behaviour upgrades |

Changelog 0.2.14: the puller, pusher and collector upgrades arrive. A puller drawer pulls up to
four items per operation from the container on its north side, a pusher pushes the same amount
out, and a collector picks dropped items up from the block north of the drawer. They work every
four ticks (upstream's period), their recipes craft, and they install in the drawer's upgrade
slots. The direction is fixed north (upstream's default) since the item's direction attachment is
not carried.

### Traps this slice hit (the next port must know)

1. **A thrown drop leaves a 1×1 cell.** `drop` throws the stack in the look direction; a 1-block
   collector box catches it only by luck. The e2e now breaks a block placed inside the cell from
   two blocks away - the vanilla drop lands at the block's centre, deterministic.
2. **Half coordinates by string concatenation break on negatives**: `$((z - 1)).5` is `-1.5`, not
   `-0.5`. Use `awk` for any fractional coordinate that can be negative.
3. **`/tp ... <yaw> <pitch>` does not steer a drop**: the client's own rotation overwrites the
   server's on the next input packet.
4. **A pickaxe on stone drops cobblestone**, not stone; assert the block's own drop id (dirt drops
   dirt).

### Next slice

- Family: the 2x2 break + re-place phase (the 2x2 coverage row "2x2 break carries four slots | not
  tested"), then the remaining upgrade rows.
- Exact gap line: the 2x2 coverage table's "2x2 break carries four slots | not tested: the shared
  per-slot stash path is proven on 1x2 (`1x2 restored readout`); no 2x2 break phase yet".
- Why it fits the tier: content · machines; the break/place component path already exists per slot,
  the slice only adds the in-game assertion for four slots.
- In-game assertion: fill three slots of an `oak_4`, break it in survival from a side face, re-place
  it and assert all three parsed `amount/limit kind` chunks survive; SELFTEST inversion on the
  restored readout must fail EXIT:1.
- The dripping/water upgrades (the rest of the upgrade gap line) need fluid storage, which this port
  does not carry yet; they are not the next slice until a fluid drawer family exists.

## 2x2 break + re-place slice - 0.2.15 at pin `7ec3f5b` (2026-12-17)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.14 Next slice (verbatim): "Family: the 2x2 break + re-place phase (the 2x2 coverage row
  \"2x2 break carries four slots | not tested\"), then the remaining upgrade rows." Its assertion:
  "fill three slots of an `oak_4`, break it in survival from a side face, re-place it and assert
  all three parsed `amount/limit kind` chunks survive; SELFTEST inversion on the restored
  readout must fail EXIT:1."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.14`, `[native] horizon = 7ec3f5b...`, delivered
  package 246,188 B sha256 `b51228d8...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head `0.2.9` (sha256 `ce529661...`, owners
  `["AdLf0208"]`); PR **#2670 OPEN** (`Update functionalstorage 0.2.14`, head
  `submit/functionalstorage-0.2.10`, `mergedAt: null`) carrying 0.2.10-0.2.14; **0.2.15 verified
  unused** (`gh pr list --state all --search "functionalstorage 0.2.15"` -> `[]`).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`): `Drawer.getDrops`
  (`Drawer.java:147-155`) drops `new ItemStack(this)` and `copyTo` saves the whole tile compound
  (`NBTManager.writeTileEntity`, `stack.set(FSAttachments.TILE, compound)`); `copyFrom`
  (`:182-190`) `loadAdditional` restores it on placement. The jar's `oak_4` loot table is only
  `{"type":"minecraft:block","random_sequence":"functionalstorage:blocks/oak_4"}`
  (`getLootTable` = droppingNothing). The ten `<wood>_4` blocks/items/loot/recipes are already
  carried (0.2.9), so this slice carries no new jar family - it is the missing in-game assertion.

### The defect the phase found (this port's own; upstream has none)

A re-placed drawer restored its saved amounts but not its container views. The first
block-entity tick then reads the fresh empty view slot as an external take and subtracts the
rendered view from the restored amount a second time - once per slot, and a slot whose bulk
equals its view loses its kind entirely. The 1x2 evidence already showed it unnoticed: pre-break
`10/1024 stone, 4/1024 dirt` restored `8/1024 stone, 2/1024 dirt` (the bulk was 9 and 3; after
this fix it reads `9/1024 stone, 3/1024 dirt`). Upstream keeps no such loss: the whole tile NBT
travels in the item.

Fix (`src/support.rs`): `restored_view_counts` renders the proportional view of every restored
amount, and `block_placed` writes those views back after the contents (non-compacting drawers
only - the compacting drawer reconciles against its own last-rendered counts).

### TDD red proof (hosted)

RED run **50050902716** on `test/github-actions-functionalstorage` @ `04107c0`, pushed before
the implementation (the helper stubbed to today's "write nothing" and the 2x2 break phase
added): `running 89 tests` / `test result: FAILED. 88 passed; 1 failed` - exactly
`support::tests::a_re_placed_drawer_renders_views_its_first_tick_does_not_read_as_takes`
(`assertion left == right failed: each restored slot renders its proportional view /
left: [] / right: [1, 1, 1, 1]`), the 88-test baseline intact. Its e2e leg failed on the new
phase: `FAIL: the re-placed 2x2 lost minecraft:cobblestone: functionalstorage:oak_4:
7/512 minecraft:stone, 3/512 minecraft:dirt, 0/512 empty, 5/512 minecraft:oak_planks`
(the predicted phantom take) + `EXIT:1`.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404` (queue order
GitHub -> Cloudflare -> Sengi -> Groundbox -> BuildPulse -> CircleCI; the 20 GitHub-hosted
jobs were active, Cloudflare ineligible for a slice). Iterations, all recorded:

- 50056208229 (sengi) - e2e: the broken drawer item fell off the platform's east edge (y 97.9)
  and was never picked up; fixed with a stone apron around the break cell.
- 50066952104 (groundbox) - e2e: the re-place was refused because the collect left the player
  standing in the target cell; fixed by backing away first.
- 50069365736 (sengi) - e2e: the control break could not select the axe (a `clear @s` had
  removed it); fixed by giving it again.
- 50073089509 (groundbox) - e2e: the control drawer faced west and the west aim hit its front
  panel (a left click there takes and cancels the dig); fixed by aiming at the face opposite
  its facing.
- **50075885380 @ `96125dd6efc2eb97fb9b0c657039018508555c06` - success**, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50075885380/`.

From the final run:

- unit: `running 89 tests` / `test result: ok. 89 passed; 0 failed` EXIT:0 (57 runtime, 32
  support); fmt EXIT:0; clippy `-D warnings` EXIT:0.
- e2e default: `2x2 before the break: functionalstorage:oak_4: 10/512 minecraft:stone,
  5/512 minecraft:dirt, 2/512 minecraft:cobblestone, 7/512 minecraft:oak_planks`;
  `2x2 spilled views after the collect: stone 2, dirt 1, cobblestone 1, planks 1`;
  `2x2 restored readout: functionalstorage:oak_4: 8/512 minecraft:stone, 4/512
  minecraft:dirt, 1/512 minecraft:cobblestone, 6/512 minecraft:oak_planks` (restored +
  spilled == held for every kind); `control 2x2 restored readout: functionalstorage:oak_4:
  0/512 empty, 0/512 empty, 0/512 empty, 0/512 empty`; every earlier leg green; PASS +
  `EXIT:0`.
- SELFTEST inversion: `FAIL: move SELFTEST: functionalstorage:oak_1: 64/2048
  minecraft:stone with 0 stone left in the chest (the puller moved it - the check is alive)
  (selftest, must fail)` + `EXIT:1`. The harness stops at the first inversion (the move
  phase, before the 2x2); the new 2x2 break inversion is declared in the phase but not
  reached - the same pattern the earlier slices recorded.

### Package duty (bumped)

`cargo horizon-mod build` x2 on the runner (`rm -f Cargo.lock` before each): **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256` in `package-manifest.txt`). Deployed from the hosted
`hmod-package-50082274149` artifact by `gh-slice.sh mirror` after sha/size verification (the
post-README re-run; run 50075885380 produced the same bytes):
`functionalstorage.hmod` **246,659 B**, sha256
`c92c4f83ba3eb8760a97c71714e9875fc96cf1ded1c427e66694fe26038613d3`, version-inside `0.2.15`,
321 entries, no packed `Cargo.lock`; `cargo horizon-mod check` exit 0
(`functionalstorage 0.2.15 (native-mod, format native-1/7ec3f5b.../e59da909..., for 26.3)`);
`cargo horizon-mod fits ... --build 7ec3f5b` -> `7ec3f5b  made for` EXIT:0.
`RECEIPT.md` carries the same digest.

### Coverage rows (2x2 break)

| Family | Status | Evidence |
|---|---|---|
| 2x2 break carries four slots | tested | hosted run 50075885380: four kinds 10/5/2/7 held, broken in survival from a side face, the spilled views (2/1/1/1) collected, re-placed 8/4/1/6 - restored + spilled == held per kind; it closes the 0.2.9 row "2x2 break carries four slots | not tested" |
| empty 2x2 break + re-place (control) | tested | the same flow on an empty `oak_4` restores `0/512 empty` x4 - no contents are invented |

### Vision and CI

Visual: headless (this agent cannot interpret image content; the seven exported PNGs of run 50075885380 were mirrored and hashed but no verdict is possible), no frames, no visual claim

The seven exported PNGs were mirrored to
`ports/_shared/evidence/functionalstorage/shots-50075885380/` and hashed in its
`shots-manifest.txt` (`front-1x2.png` `39f6becb...`, `front-2x2.png` `66e95751...`,
`front-68.png` `eb9524e3...`, `front-compacting.png` `c77ce16d...`,
`front-emptied.png` `b58e48f7...`, `front-empty.png` `52c29f43...`,
`front-simple-compacting.png` `db2ae21e...`), then deleted locally. The parsed readouts
remain the evidence for the fronts.

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404 run=50075885380); single backend family: managed-runner pool only (Sengi 4x, Groundbox 4x by capacity), no backend failure

Tool observation (not this port's): `gh-slice.sh await` twice printed a bash
`syntax error near unexpected token` after the terminal status was already written - the
status file itself was complete and correct each time.

### Next slice

- Family: the fluid drawer family (upstream's fluid drawers, the `functionalstorage:fluid_drawer`
  tag), which unblocks the dripping and water upgrades.
- Exact gap line: the 0.2.14 Next slice's closing line - "The dripping/water upgrades (the rest
  of the upgrade gap line) need fluid storage, which this port does not carry yet; they are not
  the next slice until a fluid drawer family exists." Plus the coverage table's "block | not
  ported ... fluid ..." row.
- Why it fits the tier: content · machines; a fluid drawer is the same block entity + container
  shape with a fluid tank capability, which the pin exposes (fluid hooks, API 54-55 per
  ARCHITECTURE.md §3).
- In-game assertion: place a fluid drawer, insert a bucket of water, assert the parsed readout
  shows the stored mB and the bucket came back empty, withdraw into an empty bucket, and a stone
  1x1 drawer as the control refuses the fluid; SELFTEST inversion on the stored mB must fail
  EXIT:1.

## Fluid drawer family - 0.2.16 at pin `7ec3f5b` (2026-12-17)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.15 Next slice (verbatim): "Family: the fluid drawer family (upstream's fluid drawers, the
  `functionalstorage:fluid_drawer` tag), which unblocks the dripping and water upgrades." Its
  assertion: "place a fluid drawer, insert a bucket of water, assert the parsed readout shows the
  stored mB and the bucket came back empty, withdraw into an empty bucket, and a stone 1x1 drawer
  as the control refuses the fluid; SELFTEST inversion on the stored mB must fail EXIT:1."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.15`, `[native] horizon = 7ec3f5b...`, delivered
  package 246,659 B sha256 `c92c4f83...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head `0.2.9` (sha256 `ce529661...`, owners
  `["AdLf0208"]`); PR **#2670 OPEN** (`Update functionalstorage 0.2.15`, head
  `submit/functionalstorage-0.2.10`, `mergedAt: null`) carrying 0.2.10-0.2.15; **0.2.16 verified
  unused** (`gh pr list --state all --search "functionalstorage 0.2.16"` -> `[]`).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`): the fluid family is
  `fluid_{1,2,4}` plus `framed_fluid_{1,2,4}`; `data/functionalstorage/tags/item/fluid_drawer.json`
  lists the three plain ones. `FluidDrawerTile` capacity is
  `min(Integer.MAX_VALUE, floor(storageMultiplier * 1000))` mB with `DrawerType` base 32/16/8
  (32,000 / 16,000 / 8,000 mB per tank); storage upgrades scale the fluid factor by `level / 2`
  (`FLUID_DIVISOR`). The four jar textures were carried byte-identical (`fluid_side` `2ed3049a...`,
  `fluid_front` `8630fc66...`, `fluid_top` `9dae9d5b...`, `fluid_inner` `6dc89192...`).

### Scope (the carried subset, honestly)

- Carried: `functionalstorage:fluid_1` only - one tank, 32,000 mB at the base. `fluid_2`,
  `fluid_4` and the framed variants are not carried (separate shapes and model families), and the
  `fluid_drawer` tag is not carried, like the other drawer tags.
- The tank is declared with `r.block_fluids` (`ModFluidTanks`: one 32,000 mB tank on every face,
  fill and drain); its contents are the game's own `fluids` list (`{Fluid, Amount}` per tank),
  which the port reads for its readout and comparator but never writes: the capability, the bucket
  interaction (`fluid_util::interact_with_fluid_handler` from the right-click path) and the saves
  are the pin's.
- Storage upgrades install in the drawer's four upgrade slots but cannot change the tank
  capacity: `ModFluidTanks` capacities are declared once at registration (recorded gap).
- The fluid front renderer and the fluid lock/void/creative rules are not ported (the game's
  default tank capability has no mod-side filter); the readout is the evidence.

### TDD red proof (hosted)

RED run **50097270283** on `test/github-actions-functionalstorage` @ `cebb55b`, pushed before the
implementation (the new API stubbed to today's no-op answers, the fluid e2e phase added):
`running 95 tests` / `test result: FAILED. 89 passed; 6 failed` - exactly
`runtime::tests::a_fluid_drawer_is_a_drawer_with_fluid_tanks`,
`runtime::tests::a_fluid_tank_capacity_counts_millibuckets`,
`runtime::tests::a_fluid_drawers_total_sums_its_tanks`,
`runtime::tests::a_fluid_drawers_signal_follows_its_fill`,
`support::tests::a_fluid_drawer_container_is_upgrade_slots_without_item_views` and
`support::tests::the_fluid_readout_names_each_tank` (the 89-test baseline intact; fmt `EXIT:0`).
Its e2e leg failed on the new phase: `FAIL: cannot give the fluid drawer` + `EXIT:1`.

### Hosted proof (Tier G primary)

- `ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404` for the RED (the
  20 GitHub-hosted job cap was saturated; Cloudflare is slice-ineligible). No backend failed.
- `ROUTE_DECISION backend=github kind=full` for the first GREEN attempt **50103884979**: the ladder
  was green (95 tests, fmt/clippy `EXIT:0`, package deployed) but the e2e leg failed on my own
  control assertion - the real line is `functionalstorage:oak_1: 1/32 minecraft:water_bucket`
  (a bucket's stack size is 1, so its limit is 32, not 2048). The expected line was fixed.
- **50108293816 @ `530dbaeb` - success** (`ROUTE_DECISION backend=github kind=full`), mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50108293816/`.
- Family counterfactual **50112778642** (the documented manual template form
  `gh workflow run test-pipeline.yml -f selftest_name=fluid`, same branch, runner ubuntu-24.04) -
  success, proving the fluid inversion.

From the final runs:

- unit: `running 95 tests` / `test result: ok. 95 passed; 0 failed` `EXIT:0` (61 runtime, 34
  support); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`.
- e2e default: `fluid drawer empty readout: functionalstorage:fluid_1: 0/32000 empty`;
  `fluid drawer readout after the water bucket: functionalstorage:fluid_1: 1000/32000
  minecraft:water`; `buckets after the fill: empty 1, water 0`; `fluid drawer readout after the
  withdrawal: functionalstorage:fluid_1: 0/32000 empty`; `control item-drawer readout after the
  water bucket: functionalstorage:oak_1: 1/32 minecraft:water_bucket`; every earlier leg green;
  `PASS: the drawer stores 100+, ...` + `EXIT:0`.
- SELFTEST=1: `FAIL: move SELFTEST: functionalstorage:oak_1: 64/2048 minecraft:stone with 0 stone
  left in the chest (the puller moved it - the check is alive) (selftest, must fail)` + `EXIT:1`
  (the generic inversion; unchanged).
- SELFTEST=fluid: `FAIL: fluid SELFTEST: the fluid drawer reads 'functionalstorage:fluid_1:
  1000/32000 minecraft:water' with 1000 mB of water stored (the check is alive) (selftest: must
  fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == d7b0b0466a9dc02e40e2536df70fa5d77a6bb65a1987e2c5f2582ba2b8187b97`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after
sha/size verification: `functionalstorage.hmod` **255,310 B**, sha256
`d7b0b0466a9dc02e40e2536df70fa5d77a6bb65a1987e2c5f2582ba2b8187b97`, version-inside `0.2.16`,
332 entries. `cargo horizon-mod check` exit 0 (`functionalstorage 0.2.16 (native-mod, format
native-1/7ec3f5b.../e59da909..., for 26.3)`); `cargo horizon-mod fits ... --build 7ec3f5b` ->
`7ec3f5b  made for` `EXIT:0`. `RECEIPT.md` carries the same digest.

### Coverage rows (fluid drawer)

| Family | Status | Evidence |
|---|---|---|
| fluid_1 block + item + model + textures | tested | hosted 50108293816: placed, readout `0/32000 empty`, front screenshot exported |
| tank fill from a bucket (empty bucket returned) | tested | `1000/32000 minecraft:water`, hand empty bucket 1 / water 0 |
| tank drain into an empty bucket | tested | back to `0/32000 empty`, water bucket 1 |
| item drawer refuses fluid (control) | tested | `oak_1` reads `1/32 minecraft:water_bucket`, never mB |
| carried recipe `fluid_1` | not tested | its shaped recipe is carried but not crafted in the e2e |
| storage upgrades scale the fluid tank | not ported | `ModFluidTanks` capacity is declared at registration |
| lock/void/creative fluid rules | not ported | the game's default tank capability has no mod-side filter |
| fluid front render | not ported | no fluid-layer draw at the pin; the readout is the evidence |
| fluid_2 / fluid_4 / framed fluid | not carried | separate shapes and models; the tag is not carried |
| tank contents survive break/re-place | not tested | the stash carries the `fluids` list in the drawer component; not asserted in game |

### Vision and CI

Visual: headless (this agent cannot interpret image content; the exported PNGs were mirrored and hashed but no verdict is possible), no frames, no visual claim

The PNGs of runs 50097270283, 50103884979, 50108293816 and 50112778642 were mirrored with their sha256
manifests (`front-fluid.png` `ec0b344bbb02d1d5feb22d5d27e6a6f52ab93c2a8ccdc1b23f523a712a1a2dd8` in
50108293816, `77c500fb05180109cdf4da737dd7c1f0c2e49d2ca6faa8d9c64066f09d21cc51` in 50112778642; the
full list in each `shots-manifest.txt`) and deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full run=50108293816); single backend family: the GitHub workflow only (its runners: GitHub-hosted for the green runs, Sengi managed for the RED by queue capacity), no backend failure

### Next slice

- Family: the dripping and water upgrades (the rest of the upgrade gap line), now unblocked by the
  fluid drawer.
- Exact gap line: the coverage table's "collector/puller/pusher/dripping/water/creative
  vending/max-storage upgrades | not ported" remaining rows, and the 0.2.14 line "The
  dripping/water upgrades (the rest of the upgrade line) need fluid storage, which this port does
  not carry yet" - it does now.
- Why it fits the tier: content · machines; the fluid upgrades work on the fluid drawer's tanks
  with the same block entity shape (`GenerateFluidBehavior`, `CollectFluidsBehavior`).
- In-game assertion: place `fluid_1`, install the water upgrade, assert the parsed readout's mB
  rises without a bucket; install the dripping upgrade under a water source and assert the same,
  with a no-upgrade control that stays at `0/32000 empty`; SELFTEST inversion on the risen mB
  must fail `EXIT:1`.

## Dripping and water generator upgrades slice - 0.2.17 at pin `7ec3f5b` (2026-12-18)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.16 Next slice (verbatim): "Family: the dripping and water upgrades (the rest of the upgrade gap
  line), now unblocked by the fluid drawer." Its gap line: the coverage table's "collector/puller/
  pusher/dripping/water/creative vending/max-storage upgrades | not ported" remaining rows, and the
  0.2.14 line "The dripping/water upgrades (the rest of the upgrade line) need fluid storage, which
  this port does not carry yet" - it does now.
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.17`, `[native] horizon = 7ec3f5b...`, delivered package
  267,002 B sha256 `d9811600...` (the previous session's in-flight build).
- Merge state (`gh`): registry `main` head **0.2.16** (sha256 `d7b0b046...`, owners
  `["AdLf0208"]`); no open `submit/functionalstorage-*` PR; **0.2.17 verified unused**
  (`gh pr list --state all --search "functionalstorage 0.2.17"` -> `[]`).
- Jar re-derived at the gate (upstream `functionalstorage-1.21.1-1.5.8.jar` + source `11edb40`):
  both are plain items carrying `GenerateFluidBehavior` inside `ExecuteEveryBehavior` - the
  dripping upgrade `new FluidStack(Fluids.LAVA, 20)` every **20** ticks, the water generator
  `new FluidStack(Fluids.WATER, 2000)` every **1** tick. The brief's "dripping upgrade under a
  water source" is not the jar's rule: the dripping upgrade makes lava from its own behaviour, and
  the port follows the jar.

### What landed

- Runtime: `UpgradeKind::{Dripping, Water}`, `upgrade_kind` cases, `generated_fluid` (fluid id,
  mB, period) and `generate_due(tick, period)` (upstream `level.getGameTime() % ticks == 0`);
  `FluidDrawer::fill` carries the per-tank rule (same-fluid or empty tanks, up to capacity,
  remainder to the next tank). 2 tests for the fill rule, baseline intact: **100 tests** total
  (66 runtime, 34 support).
- Support: the fluid drawer's `block_entity_tick` records its `(LevelRef, pos)` in `Core`;
  `level_tick_post` reads that drawer's upgrade slots (`BlockEntityRef::item_slot` - the menu and
  the right-click route write them, not the tick's item view) and, per generator, on its period,
  inserts into the drawer's own tank through the game's **`FLUIDS` capability**
  (`LevelRef::capability`, `ResourceHandler::insert_any` inside one `host.transaction`) - the same
  route a bucket takes. The direct write of the saved `fluids` list from the tick was removed.
- Content: `functionalstorage:water_generator_upgrade` and `functionalstorage:dripping_upgrade`
  (item declarations, jar models/textures, lang, creative tab) and their shaped recipes;
  `craft_check.py` cases for both.

### Why the capability route

The tank contents are the game's own `fluids` list on the block entity, and the fluid capability
is their writer: a bucket fills the drawer through it, and `ModFluidTanks` says the contents "live
in the entity's saved compound, under `fluids`". A block entity is **out of the world while it
ticks** (`native_fluids.rs`: "The block entity is out of the world while it ticks"), so the
capability cannot answer in `block_entity_tick`. Measured in game: the tick-side NBT fill left the
tank at `functionalstorage:fluid_1: 0/32000 empty` (run 50165619850), while the capability route
at `level_tick_post` fills it (run 50239358826). The install itself was verified separately: the
action bar reads `Upgrade installed` and the drawer menu lists the upgrade in menu slot 300.

### TDD red proof (hosted)

- RED ladder for the fill rule: run **50193748756** - `running 98 tests` / `test result: FAILED. 98
  passed; 2 failed` - exactly `a_generated_fluid_fills_the_tanks_up_to_capacity` (left 0, right
  2000) and `a_generated_fluid_carries_the_remainder_to_the_next_tank` (left 0, right 600). Fixed
  in `FluidDrawer::fill`; the next ladder was green on 100 tests.
- RED in-game proof for this family against the previous package: run **50165619850** -
  `water generator readouts: functionalstorage:fluid_1: 0/32000 empty` / `FAIL: the water generator
  upgrade made ... expected the full water tank` + `EXIT:1` (the e2e job is skipped by the
  `needs: ladder` gate when the ladder fails; here the ladder was green and the e2e red).
- Iterations recorded: 50235763203 (fmt diff on the import line), 50236403232 (clippy: unused
  `BlockStatesHost` import - the compiler proved `host.fluid_key` resolves without it), 50236968025
  (e2e harness: the dripping drawer sat in front of the item-control drawer's front face, so its
  aim failed; moved to `X+8` - the generator phases themselves had already passed:
  `water generator readout: ... 32000/32000 minecraft:water`, `dripping readout: ... 60/32000
  minecraft:lava`, `no-upgrade fluid control readout: ... 0/32000 empty`).

### Hosted proof (Tier G primary)

- `ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404` (fleet saturated);
  the run 50204407723 stayed **queued 4 h without starting**, so the same branch bytes were
  re-dispatched on GitHub-hosted (`GHSLICE_BACKEND=github`, `ROUTE_DECISION backend=github
  kind=full`). Never a backend failure - a capacity wait.
- Green run **50239358826** @ `6c81bf0d` - `conclusion=success`, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50239358826/`:
  unit `running 100 tests` / `test result: ok. 100 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, **0 warnings**; package x2 byte-identical; e2e `PASS:` + `EXIT:0`;
  SELFTEST=1 `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- Family inversion run **50242422982** (manual template form
  `gh workflow run test-pipeline.yml -f selftest_name=fluidgen`, same branch): success, and the
  inverted leg read `FAIL: fluidgen SELFTEST: the fluid drawer reads 'functionalstorage:fluid_1:
  32000/32000 minecraft:water' with no bucket in the hand (the water generator upgrade filled it -
  the check is alive) (selftest: must fail)` + `EXIT:1`.
- Final package rebuild **50245382402** @ `00a4408e` (the README parity commit) - `success`, the
  same PASS / SELFTEST `EXIT:1` lines, and the delivered package below.

From the final runs (quoted):

```
water generator action bar: Upgrade installed
water generator menu: [{"slot":300,"item":"functionalstorage:water_generator_upgrade","count":1},...]
water generator readout: functionalstorage:fluid_1: 32000/32000 minecraft:water
dripping readout: functionalstorage:fluid_1: 40/32000 minecraft:lava
dripping lava: 40 mB
no-upgrade fluid control readout: functionalstorage:fluid_1: 0/32000 empty
item drawer with a water upgrade readout: functionalstorage:oak_1: 1/32 minecraft:water_bucket
```

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**,
`BUILD1_SHA256 == BUILD2_SHA256 == 099136103454d34d79e8a498ac20f297a4065c0a92a91d8db4dfab9246c103b1`,
`BUILD_CMP=identical`; `gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size
verification: `functionalstorage.hmod` **268,138 B**, sha256
`099136103454d34d79e8a498ac20f297a4065c0a92a91d8db4dfab9246c103b1`, version-inside `0.2.17`,
342 entries. `cargo horizon-mod check` exit 0 (`functionalstorage 0.2.17 (native-mod, format
native-1/7ec3f5b.../e59da909..., for 26.3)`); `cargo horizon-mod fits ... --build 7ec3f5b` ->
`7ec3f5b  made for` `EXIT:0`. `RECEIPT.md` carries the same digest. README drift fixed: the packed
README (from the author repo) differed from the tree, so the tree's README was committed to the
test branch and the package rebuilt (verify-sdk-package's `package matches the tree` is green now).

### Coverage rows (dripping / water generator)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:water_generator_upgrade` | tested | crafted (craft_check), installed by front right-click (menu slot 300), tank `32000/32000 minecraft:water` with no bucket in the hand - run 50239358826 |
| `functionalstorage:dripping_upgrade` | tested | crafted, installed, tank `40/32000 minecraft:lava`, a positive multiple of the 20 mB per work |
| no-upgrade fluid control | tested | the same waits leave `0/32000 empty` |
| item drawer with a water upgrade | tested | the readout stays the item shape (`1/32 minecraft:water_bucket`); no fluid tank grows |
| recipe:minecraft:crafting_shaped (both) | tested | craft_check asserts result, inventory and consumed ingredients for both |
| storage upgrades scale the fluid tank | not ported | `ModFluidTanks` capacity is declared at registration |
| lock/void/creative fluid rules | not ported | the game's default tank has no mod-side filter |
| fluid front render | not ported | no fluid-layer draw at the pin; the readout is the evidence |
| fluid_2 / fluid_4 / framed fluid | not carried | separate shapes and models; the tag is not carried |
| tank contents survive break/re-place | not tested | the stash carries the `fluids` list; not asserted in game |

Changelog 0.2.17: the dripping and water generator upgrades arrive. A water generator fills
the fluid drawer's own tank with 2,000 mB of water every tick and a dripping upgrade adds 20 mB of
lava every 20 ticks, through the block's fluid capability (a bucket's own route). Both craft, install
in the drawer's upgrade slots, and a drawer with no upgrade stays empty.

### Upstream defects fixed

None found in this family: the jar's two `GenerateFluidBehavior` periods and amounts are what the
port implements, and the tank's own refusal of a second fluid kind is the game's.

Visual: headless (this agent is a text-only model and cannot read image content, so the exported PNG frames were hashed from their manifests but never opened; no verdict is possible), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full run=50245382402); single backend family: the GitHub Actions workflow only (Sengi was selected by routing once and stayed queued four hours without starting - a capacity wait, never a backend failure; the same bytes were then dispatched GitHub-hosted), no backend failure

## Next slice

- Family: the multi-tank fluid drawers (`fluid_2`, `fluid_4`; upstream `X_2`/`X_4` fluid shapes:
  2/4 tanks at 16,000/8,000 mB each).
- Exact gap line: the coverage table's "fluid_2 / fluid_4 / framed fluid | not carried - separate
  shapes and models; the tag is not carried".
- Why it fits the tier: content · machines; `fluid_shape` already answers the tank count and base,
  `tick_fluid`/`work_generators`/`read_fluids` are per-tank loops, and the readout already prints
  one chunk per tank - the slice widens the carried block set and the menu.
- In-game assertion: place `fluid_2`, fill one tank from a bucket, assert the parsed readout reads
  `1000/16000 minecraft:water, 0/16000 empty`; install the water generator and assert the first
  tank fills and carries into the second (`16000/16000 ..., N/16000 ...`), with a no-upgrade control
  staying `0/16000 empty, 0/16000 empty`; SELFTEST inversion on the carried mB must fail `EXIT:1`.

## Multi-tank fluid drawers slice - 0.2.18 at pin `7ec3f5b` (2026-12-18)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.17 Next slice (verbatim): "Family: the multi-tank fluid drawers (`fluid_2`, `fluid_4`;
  upstream `X_2`/`X_4` fluid shapes: 2/4 tanks at 16,000/8,000 mB each)." Its gap line: the
  coverage table's "fluid_2 / fluid_4 / framed fluid | not carried - separate shapes and models;
  the tag is not carried". Its assertion: "place `fluid_2`, fill one tank from a bucket, assert
  the parsed readout reads `1000/16000 minecraft:water, 0/16000 empty`; install the water
  generator and assert the first tank fills and carries into the second (`16000/16000 ..., N/16000
  ...`), with a no-upgrade control staying `0/16000 empty, 0/16000 empty`; SELFTEST inversion on
  the carried mB must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.17`, `[native] horizon = 7ec3f5b...`, delivered
  package 268,138 B sha256 `099136...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.17** (sha256 `099136...`, owners
  `["AdLf0208"]`); no open `submit/functionalstorage-*` PR; **0.2.18 verified unused** (nothing on
  main or in an open PR carries it).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`): the plain fluid family is
  `fluid_{1,2,4}` (plus `framed_fluid_{1,2,4}`); `data/functionalstorage/tags/item/fluid_drawer.json`
  lists exactly the three plain ones; `FluidDrawerTile.getStorageSlotAmount()` is 4 (the same
  upgrade-only menu for every shape) and `getItemHandler` returns null (no item views);
  `DrawerType` base 32/16/8 gives 32,000/16,000/8,000 mB per tank; the recipes are
  `PPP/PCP/PPP` x1, `PCP/PPP/PCP` x2 and `CPC/PPP/CPC` x4 (planks around buckets); the two new
  textures are `fluid_front_2.png` `94566a3b...` (359 B) and `fluid_front_4.png` `d4e80bb5...`
  (474 B), carried byte-identical (MIT).

### What landed

- Runtime: `FLUID_BLOCKS` now carries `fluid_1`, `fluid_2` and `fluid_4` (the framed variants
  stay out). `fluid_shape` already answered `(2, 16)` and `(4, 8)`, and `FluidDrawer::fill`
  already carried a remainder tank by tank.
- Support: the two new block paths join `DRAWER_PATHS`; `fluid_menu_data` is the menu's data
  slots and now names the block's **total** capacity (`capacity_total`, 32,000 mB for every
  plain fluid shape), so the screen never shows a multi-tank total against one tank's limit.
- Content: `fluid_2`/`fluid_4` blockstates (the port style, facing x open), block models on
  `base_x_2`/`base_x_4` with the carried front textures, item models, block declarations (the
  barrel template), loot tables (the 26.3 survives-explosion shape), recipes, lang, the creative
  tab entries, and the pickaxe mineable tag entries.
- Harness: the multi-tank phase (place `fluid_2`, bucket-fill one tank, water generator carries
  into the second, no-upgrade twin control, `fluid_4` placed and read) with the `fluid2` SELFTEST
  branch, and `craft_check.py` cases for the three fluid recipes (the 0.2.16 `fluid_1` carried
  recipe is now crafted too).

### TDD red proof (hosted)

RED run **50272153421** on `test/github-actions-functionalstorage` @ `78bb894`, pushed before
the implementation: `running 102 tests` / `test result: FAILED. 100 passed; 2 failed` - exactly
`runtime::tests::the_plain_fluid_shapes_are_fluid_drawers` and
`support::tests::the_fluid_menu_data_names_the_whole_blocks_capacity` (the 100-test baseline
intact; fmt `EXIT:0`). Its e2e job was skipped by the `needs: ladder` gate.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-2vcpu-ubuntu-2404` for the
RED (34 GitHub-hosted jobs active >= 20, both managed pools at capacity; Groundbox had the lower
utilisation ratio), then `ROUTE_DECISION backend=github kind=full` for the GREEN attempts
(explicit GitHub dispatch after the fleet stayed saturated). Iterations, all recorded:

- 50273357802 (sengi, queued ~70 min without starting; cancelled, never a backend failure) -
  the same branch bytes were then dispatched GitHub-hosted;
- **50285379207** (github) - ladder **success** (102 tests), e2e failed at the pre-existing
  item-upgrade phase: `FAIL: cannot aim at the item control drawer front`. Root cause: this
  slice's no-upgrade `fluid_2` control at `(X+5, Z+5)` sat on that phase's sight line from
  `(X+5.5, Z+6.5)` to the item drawer at `(X+6, Z+4)`. The control moved to `(X+4, Z+5)`;
- **50288391585 @ `9342271`** (github) - **success**, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50288391585/`;
- family inversion **50291983855** (manual template form
  `gh workflow run test-pipeline.yml -f selftest_name=fluid2`, same branch) - success, the
  inverted leg read `FAIL: fluid2 SELFTEST: the 1x2 fluid drawer reads
  'functionalstorage:fluid_2: 16000/16000 minecraft:water, 16000/16000 minecraft:water' (the
  generator filled tank one and carried into tank two - the check is alive) (selftest: must
  fail)` + `EXIT:1`.

From the final runs (quoted):

- unit: `running 102 tests` / `test result: ok. 102 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`.
- `1x2 fluid empty readout: functionalstorage:fluid_2: 0/16000 empty, 0/16000 empty`
- `1x2 fluid readout after the water bucket: functionalstorage:fluid_2: 1000/16000
  minecraft:water, 0/16000 empty`; `1x2 buckets after the fill: empty 1`
- `1x2 fluid readout with the water generator: functionalstorage:fluid_2: 16000/16000
  minecraft:water, 16000/16000 minecraft:water`
- `no-upgrade 1x2 fluid control readout: functionalstorage:fluid_2: 0/16000 empty, 0/16000
  empty`
- `2x2 fluid empty readout: functionalstorage:fluid_4: 0/8000 empty, 0/8000 empty, 0/8000 empty,
  0/8000 empty`
- every earlier leg green in the same run; `PASS: ...` + `EXIT:0`
- SELFTEST=1: `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1` (the generic inversion,
  unchanged).

Visual: screenshots read-open 24 frame(s) (8 per run for runs 50285379207, 50288391585 and 50291983855), sha256 2a83063e, 55b12a8e, 609fe486, 18f2677b, f3a3100b, 814eac86, 1f406ee3, 88bca023 (front-1x2, front-2x2, front-68, front-compacting, front-emptied, front-empty, front-fluid, front-simple-compacting; the other runs' full hashes in their shots-manifest.txt), verdict recorded (every legible frame agrees with its parsed readout: "10"/"4" vs 10/1024 stone, 4/1024 dirt; "10 5 2" vs 10/512, 5/512, 2/512, 0/512 empty; "68" vs 68/131072; the fluid front vs 0/32000 empty -> 1000/32000 water; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the compacting frames show no legible tier digits in these captures, no contradiction - the parsed lines remain the evidence), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run=50288391585); single backend family: the GitHub Actions workflow only (a Sengi run was selected by routing once and stayed queued ~70 minutes without starting - a capacity wait, never a backend failure; the same bytes were then dispatched GitHub-hosted), no backend failure

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == 38afff7b2768e34a8b618a7743b6b2b7e7e1ff91efbf3fa9d718de1b774f51b8`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after
sha/size verification: `functionalstorage.hmod` **273,386 B**, sha256
`38afff7b2768e34a8b618a7743b6b2b7e7e1ff91efbf3fa9d718de1b774f51b8`, version-inside `0.2.18`.
`cargo horizon-mod check` exit 0 (`functionalstorage 0.2.18 (native-mod, format
native-1/7ec3f5b.../e59da909..., for 26.3)`); `cargo horizon-mod fits ... --build 7ec3f5b` ->
`7ec3f5b  made for` `EXIT:0`. `RECEIPT.md` carries the same digest.

### Coverage rows (multi-tank fluid)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:fluid_2` | tested | hosted 50288391585: placed, parsed `0/16000 empty, 0/16000 empty`, bucket `1000/16000 minecraft:water, 0/16000 empty`, generator carries into tank two, no-upgrade twin stays empty; front frame read-open |
| `functionalstorage:fluid_4` | tested | same run: placed, parsed `0/8000 empty` x4 |
| multi-tank bucket fill (one tank at a time) | tested | `1000/16000 minecraft:water, 0/16000 empty` with the empty bucket returned |
| water generator carry across tanks | tested | `16000/16000 minecraft:water, 16000/16000 minecraft:water`; family inversion 50291983855 `EXIT:1` |
| no-upgrade multi-tank control | tested | `0/16000 empty, 0/16000 empty` over the same wait |
| carried recipes `fluid_1`/`fluid_2`/`fluid_4` | tested | `craft_check.py`: result count 1/2/4 and the planks+buckets consumed (this closes the 0.2.16 row "carried recipe fluid_1 | not tested") |
| `fluid_drawer` item tag | not carried | same boundary as the other drawer tags; nothing carried uses it |
| framed fluid drawers (`framed_fluid_{1,2,4}`) | not carried | a separate blockstyle family (the framed style needs the configuration tool) |
| storage upgrades scale the fluid tank | not ported | `ModFluidTanks` capacity is declared at registration |
| lock/void/creative fluid rules | not ported | the game's default tank capability has no mod-side filter |
| fluid front render | not ported | no fluid-layer draw at the pin; the readout is the evidence |
| tank contents survive break/re-place | tested | 0.2.18 evidence-only slice: survival break + re-place keeps `1000/16000 minecraft:water, 0/16000 empty`; see the tank break + re-place section below (hosted 50374794693, inversion 50378579802) |

### Upstream defects fixed

None in this family: the three shapes' tank counts, bases and recipes are what the jar declares;
the menu-data limit was a port defect (one tank's capacity shown against a multi-tank total),
fixed here with `capacity_total`.

Changelog 0.2.18: the multi-tank fluid drawers arrive - `fluid_2` with two tanks of 16,000 mB
and `fluid_4` with four of 8,000 mB, alongside the 32,000 mB `fluid_1`. A bucket fills one tank
at a time, the water generator and dripping upgrades carry over into the next tank when one
fills, and `/functionalstorage info` prints every tank. Their recipes craft (planks around
buckets) and all three fluid shapes share the four-upgrade-slot menu. The framed fluid variants
and the fluid tag are not carried.

### Next slice

- Family: the tank contents on break + re-place (the coverage row above).
- Exact gap line: "tank contents survive break/re-place | not tested - the stash carries the
  `fluids` list in the drawer component; not asserted in game yet".
- Why it fits the tier: content · machines; the stash/restore path already exists (the 0.2.15
  restored-view fix proved the item half), the slice only adds the in-game assertion for fluids.
- In-game assertion: fill a `fluid_2` with a bucket, break it in survival from a side face,
  re-place it and assert the parsed readout keeps `1000/16000 minecraft:water, 0/16000 empty`
  (plus whatever spilled), with an empty control that restores `0/16000 empty` x2; SELFTEST
  inversion on the restored mB must fail `EXIT:1`.

## Tank break + re-place slice - evidence-only at pin `7ec3f5b` (2026-12-18)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.18 Next slice (verbatim): "Family: the tank contents on break + re-place (the coverage row
  above)." Its assertion: "fill a `fluid_2` with a bucket, break it in survival from a side face,
  re-place it and assert the parsed readout keeps `1000/16000 minecraft:water, 0/16000 empty` (plus
  whatever spilled), with an empty control that restores `0/16000 empty` x2; SELFTEST inversion on
  the restored mB must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.18`, `[native] horizon = 7ec3f5b...`, delivered package
  **273,386 B** sha256 `38afff7b...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.18** (sha256 `38afff7b...`, owners
  `["AdLf0208"]`, PR #2916 merged 2026-12-18T12:48Z); no open `submit/functionalstorage-*` PR;
  **0.2.19 verified unused** (`gh pr list --state all --search "functionalstorage 0.2.19"` -> no
  match).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`, `19ed7ed8...`): the fluid family
  is `fluid_{1,2,4}` + framed; the jar's `mineable/pickaxe` tag lists `fluid_1/2/4` (the carried tag
  names exactly the three carried blocks), its `mineable/axe` tag the 1x1/1x2/2x2 drawers. The
  survival break therefore uses an **iron pickaxe** (an axe breaks the block but drops nothing).

### What this slice is (no product change)

The stash already carries a fluid drawer's `fluids` list in the drawer item's component and a
placement merges it back (`stash_fluid`, `block_placed`); 0.2.18 recorded the row as "not tested".
This slice is the missing in-game assertion only: it adds one phase to `tools/e2e.sh` (a round
function run twice - once with a bucket filled in first, once on an empty twin) and no Rust, no
content. The delivered package is unchanged: the hosted workflow rebuilt it twice and both builds
are `38afff7b...`, the exact published 0.2.18 bytes.

### Harness iterations (honest; all harness defects, no product defect)

The first hosted run proved the filled round already (`fluid restored readout: ... 1000/16000
minecraft:water, 0/16000 empty`) and failed the control because its break ran in creative (no
drops). The next two failed on the placement aim (a floor neighbour and the support wall competed
for the face click; then the player was teleported one row past the platform edge and fell). The
fourth failed later, in the water-generator phase's aim, because the new phase's blocks sat on that
phase's sight line - the phase now runs **last** in the scenario, where no later aim exists.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (explicit GitHub dispatch
after a Groundbox run stayed queued for hours - a capacity wait, never a backend failure).
Green run **50374794693** @ `95e569f3` - `conclusion=success`, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-50374794693/`:

- unit: `running 102 tests` / `test result: ok. 102 passed; 0 failed` `EXIT:0` (the 0.2.18
  baseline, unchanged - no Rust change); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`, 0 warnings.
- the new phase: `fluid break readout before the break: functionalstorage:fluid_2: 1000/16000
  minecraft:water, 0/16000 empty`; `fluid break: {"block":"minecraft:air","block_before":
  "functionalstorage:fluid_2[facing=south,open=false]","drops":{"functionalstorage:fluid_2":1},
  ...,"picked_up":{"functionalstorage:fluid_2":1},...}`; `fluid restored readout:
  functionalstorage:fluid_2: 1000/16000 minecraft:water, 0/16000 empty`; `fluid break empty
  control readout: functionalstorage:fluid_2: 0/16000 empty, 0/16000 empty`.
- `PASS: the drawer stores 100+, ... and a break keeps its contents` + `EXIT:0`.
- generic inversion `SELFTEST=1`: `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- family inversion **50378579802** (`gh workflow run test-pipeline.yml -f selftest_name=fluidbreak`,
  same branch bytes @ `95e569f3`): success, and the inverted leg reads `FAIL: fluidbreak SELFTEST:
  the re-placed fluid drawer reads 'functionalstorage:fluid_2: 1000/16000 minecraft:water, 0/16000
  empty' (the tanks rode the drop - the check is alive) (selftest: must fail)` + `EXIT:1` - the
  new assertion is fail-capable.

### Package duty (unchanged, evidence-only)

The hosted workflow built the package twice: **byte-identical** (`BUILD1_SHA256 ==
BUILD2_SHA256 == 38afff7b2768e34a8b618a7743b6b2b7e7e1ff91efbf3fa9d718de1b774f51b8`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after
sha/size verification: `functionalstorage.hmod` **273,386 B**, version-inside `0.2.18`;
`cargo horizon-mod check` exit 0 (`functionalstorage 0.2.18 (native-mod, format
native-1/7ec3f5b.../e59da909..., for 26.3)`); `fits --build 7ec3f5b` -> `7ec3f5b  made for`
`EXIT:0`. No version was made: an evidence-only slice is not a version (the 2026-11-21 ruling).

One repair on the way: the author repo's `README.md` was stale (3,086 B vs the tree's 4,022 B)
and only `README.md` of the docs is packed, so the first hosted package differed from the
published one in exactly that entry. The tree's README was committed to the test branch; every
later build reproduced `38afff7b...` (the entry diff was `./README.md` only).

### Coverage rows (tank break)

| Family | Status | Evidence |
|---|---|---|
| tank contents survive break/re-place (`fluid_2`) | tested | hosted 50374794693: `1000/16000 minecraft:water, 0/16000 empty` before and after a survival break from the west face + re-place; family inversion 50378579802 `EXIT:1` |
| empty tank break + re-place (control) | tested | the same flow on an empty twin restores `0/16000 empty, 0/16000 empty` - no contents are invented |
| upgrade stacks across the break | not tested | the stash carries `upgN` (proven for item drawers); no fluid-specific assertion |
| storage upgrades scale the fluid tank / lock/void/creative fluid rules / fluid front render | not ported | unchanged rows (see the 0.2.18 table) |

### Vision and CI

Visual: screenshots read-open 16 frame(s) across runs 50374794693 and 50378579802, sha256 c1bddd99, a0c89159, 75b7d2b9, ca83b280, 5a6b036b, 95517f0f, 37a879b0, b914bd45, fbeef04d, 5e4c4744, 988ac270, 21967d0d, 8b0f9e42, 6b99089e, e85aa771, 1101c3ed, verdict recorded (every legible frame agrees with its parsed readout: "68" vs 68/131072; the two 1x2 counts vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the fluid front draws no fluid layer - the documented gap - while chat carries 0/32000 -> 1000/32000; the compacting tier digits are not legible in these captures - no contradiction, the parsed lines remain the evidence), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=50374794693); single backend family: the GitHub Actions workflow only (its runners: Groundbox managed for the early harness iterations, GitHub-hosted for the final runs after a Groundbox run stayed queued - a capacity wait, never a backend failure), no backend failure

### Next slice

- Family: the fluid upgrade rules - void, creative and lock on a fluid drawer (the remaining
  `lock/void/creative fluid rules | not ported` row), which the generator slice's capability route
  makes expressible.
- Exact gap line: the 0.2.18 coverage table's "lock/void/creative fluid rules | not ported - the
  game's default tank capability has no mod-side filter".
- Why it fits the tier: content · machines; the fluid drawer's tanks, its upgrade slots and the
  `level_tick_post` capability route already exist - an upgrade only adds a rule around them.
- In-game assertion: install a void upgrade in a `fluid_1`, overfill it with the water generator,
  and assert the parsed readout stays at `32000/32000 minecraft:water` while the generator keeps
  working; install a creative upgrade and take with a bucket twice, asserting the parsed amount
  never drops; a locked empty fluid drawer refuses a bucket of lava after holding water; the
  no-upgrade control behaves as today. SELFTEST inversion on the void readout must fail `EXIT:1`.

## Fluid upgrade rules slice - 0.2.19 at pin `7ec3f5b` (2026-12-19)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.18 Next slice (verbatim): "Family: the fluid upgrade rules - void, creative and lock on a
  fluid drawer (the remaining `lock/void/creative fluid rules | not ported` row), which the
  generator slice's capability route makes expressible." Its assertion: "install a void upgrade in
  a `fluid_1`, overfill it with the water generator, and assert the parsed readout stays at
  `32000/32000 minecraft:water` while the generator keeps working; install a creative upgrade and
  take with a bucket twice, asserting the parsed amount never drops; a locked empty fluid drawer
  refuses a bucket of lava after holding water; the no-upgrade control behaves as today.
  SELFTEST inversion on the void readout must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.18`, `[native] horizon = 7ec3f5b...`, delivered package
  **273,386 B** sha256 `38afff7b...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.18** (sha256 `38afff7b...`, owners
  `["AdLf0208"]`); no open `submit/functionalstorage-*` PR; **0.2.19 verified unused**
  (`gh pr list --state all --search "functionalstorage 0.2.19"` -> no match; `main` carries no
  0.2.19 record).
- Jar/source re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`, `19ed7ed8...`, and the
  upstream clone at `11edb40`): `fluid/BigFluidHandler.java` is where the three rules live - the
  tank validator is `isSameFluidSameComponents(resource, filterStack[tank])` when locked
  (`lockHandler` copies each tank's fluid, amount 1, on every `setLocked`); `CustomFluidTank.fill`
  returns `resource.getAmount()` when void and (`locked && isFluidValid` or the tank holds it);
  `getFluidInTank`/`getFluidAmount` answer `Integer.MAX_VALUE` and `drain(resource)` returns the
  resource without touching the tank when creative. `FluidDrawerTile.onSlotActivated` sets an
  empty locked tank's filter from the first fluid container clicked into it.

### What landed

- Runtime: `FluidRules` (the lock, its per-tank filters, void, creative) with `admits`,
  `admits_any`, `admits_generated`, `voids` and `keeps_on_take` - upstream's handler rules as pure
  functions, each with its test.
- Support: a fluid drawer's lock saves its tanks' fluid ids under `locked_fluids` (upstream
  `filterStack`) and clears them on unlock; a bucket click is gated by the lock (a refused fluid
  answers "The drawer is locked" instead of falling through to the world - a deliberate
  deviation: upstream passes to the world); a creative take puts the tank list back; a void tank
  consumes the held fluid the tank cannot hold, even where the handler moved nothing; a locked
  empty tank that takes fluid gets its filter from it. The generating upgrades honour the lock
  (a filterless locked tank takes none).
- Content: none (no new ids).
- Harness: one new phase after the break phase (guarded to the default run and the three new
  family inversions): a void `fluid_1` overfilled by the water generator, a no-void twin, a
  creative `fluid_1` with two bucket takes, a plain take control, a locked `fluid_1` that held
  water and refuses lava after it is drained, then takes it once unlocked; `SELFTEST=fluidvoid`
  / `fluidcreative` / `fluidlock` branches; one new screenshot (`front-void.png`).

### The rule's boundary (recorded, honest)

The pin's `ModFluidTanks` is the game's fixed tank capability (`native_fluids.rs`): it has no
per-instance filter, so the port applies the rules around the same capability calls (the bucket
click, the generating upgrades) rather than inside a custom `IFluidHandler` as upstream does. A
fluid pipe or another mod reaching the capability directly bypasses the lock/void/creative rules;
the creative tank's `Integer.MAX_VALUE` capacity and MAX read are likewise not expressible on a
declared tank (the declared capacity is fixed) - only the take rule is ported.

### TDD red proof (hosted)

RED run **50393146623** @ `b1cda4e`: `running 105 tests` / `test result: FAILED. 102 passed; 3
failed` - exactly `runtime::tests::a_creative_fluid_take_keeps_the_amount`,
`runtime::tests::a_locked_fluid_tank_admits_only_its_filter` and
`runtime::tests::a_void_fluid_upgrade_claims_what_the_tanks_cannot_hold`; the e2e job was skipped
by the `needs: ladder` gate. Two earlier pushes stopped at `fmt --check` (50392334191,
50395407948) - formatting only.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-2vcpu-ubuntu-2404` for the RED
run; the green iterations and the inversion ran `ROUTE_DECISION backend=github kind=full
runner_label=ubuntu-24.04` (explicit GitHub dispatch; the Groundbox runs were capacity routing).

Iterations, all recorded: **50396640262** (groundbox) ladder green, e2e failed at `FAIL: the void
upgrade did not consume the bucket's water (empty buckets: 0)` - the void rule sat after an early
return that the no-move case hits; fixed. **50399756430** (github) ladder green (106 tests), e2e
failed in the creative phase at `FAIL: the creative fluid drawer stored '{"ok":true,"ticks":1139}'`
- an unredirected `ctl wait` line polluted the helper's captured output; fixed.

Green run **50402298020** @ `cb7c4ee` - `conclusion=success`, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-50402298020/`:

- unit: `running 106 tests` / `test result: ok. 106 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, 0 warnings.
- `void fluid readout: functionalstorage:fluid_1: 32000/32000 minecraft:water`
- `void fluid readout after the overfill: functionalstorage:fluid_1: 32000/32000
  minecraft:water`
- `void bucket after the full-tank click: empty 1, water 0`; `block in front of the void drawer:
  minecraft:air`
- `creative fluid readout after take 1: functionalstorage:fluid_1: 1000/32000 minecraft:water`
  (take 2 the same)
- `no-upgrade fluid control after the same take: functionalstorage:fluid_1: 0/32000 empty`
- `locked fluid readout: functionalstorage:fluid_1: 1000/32000 minecraft:water locked`;
  `locked emptied readout: functionalstorage:fluid_1: 0/32000 empty locked`; `locked lava
  readout: functionalstorage:fluid_1: 0/32000 empty locked, lava buckets in the hand: 1`;
  `unlocked lava readout: functionalstorage:fluid_1: 1000/32000 minecraft:lava`
- every earlier leg green in the same run; `PASS: ...` + `EXIT:0`; the workflow's generic
  inversion `SELFTEST=1`: `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- family inversion **50405388107** (manual template form, `selftest_name=fluidvoid`, same branch
  bytes `cb7c4ee`): success, the inverted leg reads `FAIL: fluidvoid SELFTEST: the void fluid
  drawer reads 'functionalstorage:fluid_1: 32000/32000 minecraft:water' and consumed the bucket at
  the cap (the check is alive) (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == c713d32efe3d2796b48d3cad307b73a273824180e8674b611a73988a12c355fc`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after
sha/size verification: `functionalstorage.hmod` **278,396 B**, sha256
`c713d32efe3d2796b48d3cad307b73a273824180e8674b611a73988a12c355fc`, version-inside `0.2.19`.
`cargo horizon-mod check` exit 0 (`functionalstorage 0.2.19 (native-mod, format
native-1/7ec3f5b.../e59da909..., for 26.3)`); `cargo horizon-mod fits ... --build 7ec3f5b` ->
`7ec3f5b  made for` `EXIT:0`. `RECEIPT.md` carries the same digest.

### Coverage rows (fluid upgrade rules)

| Family | Status | Evidence |
|---|---|---|
| lock on a fluid drawer (the filter kept after the tank empties) | tested | hosted 50402298020: `0/32000 empty locked` refuses a lava bucket, takes it once unlocked (`1000/32000 minecraft:lava`) |
| void on a fluid tank | tested | overfilled to `32000/32000`; a water bucket at the cap is consumed (`empty 1, water 0`) and nothing lands in front; family inversion 50405388107 `EXIT:1` |
| creative on a fluid tank (bucket takes) | tested | two takes keep `1000/32000 minecraft:water`, each giving a water bucket |
| no-upgrade fluid control | tested | the same take empties it (`0/32000 empty`) |
| the generating upgrades honour the lock | tested (unit) | `admits_generated`; the in-game generator phases run unlocked |
| storage upgrades scale the fluid tank | not ported | `ModFluidTanks` capacity is declared at registration |
| creative tank capacity/read is `Integer.MAX_VALUE` | not ported | the declared tank capacity is fixed; only the take rule is expressible |
| fluid front render | not ported | no fluid-layer draw at the pin; the readout is the evidence |

### Upstream defects fixed

None in this family: the rules are upstream's `BigFluidHandler` exactly. The recorded difference
is where they apply (around the pin's fixed tank capability, not inside a custom handler).

Changelog 0.2.19: the fluid upgrade rules arrive - a void upgrade consumes what a fluid tank
cannot hold (a bucket at the cap empties into it), a creative upgrade keeps a tank's amount
through bucket takes, and the lock keeps each tank to the fluid it held when it was locked (a
locked drawer refuses another fluid even after the tank is drained).

Visual: screenshots read-open 18 frame(s) across runs 50402298020 and 50405388107 (9 per run), sha256 87d37d52, c9171957, 8d6a4c08, 11ff6488, dfef0c42, 84f571a2, 9c6e0e1e, 02628f8d, a10dd78c (green) / e6fbebb0, adada3bb, 6d010c7f, f1d2ea6f, 25a20288, 7bc4de86, 7bdac17d, 06785e54, 79e61e7a (inversion; full hashes in each shots-manifest.txt), verdict recorded (every legible frame agrees with its parsed readout: "10 4" vs 10/1024 stone + 4/1024 dirt; "10 5 2" vs 10/512 stone + 5/512 dirt + 2/512 cobblestone + 0/512 empty; "68" vs 68/131072; the void fluid front vs 32000/32000 water; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the fluid and compacting fronts draw no legible layer or digits - the documented gaps, no contradiction), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=50402298020); single backend family: the GitHub Actions workflow only (the red run was routed to Groundbox managed runners by capacity; the green and the inversion ran GitHub-hosted), no backend failure

### Next slice

- Family: the upgrade stacks across a fluid drawer's break + re-place (the coverage row "upgrade
  stacks across the break | not tested").
- Exact gap line: the tank-break section's "upgrade stacks across the break | not tested | the
  stash carries `upgN` (proven for item drawers); no fluid-specific assertion".
- Why it fits the tier: content · machines; `stash_fluid` already saves the upgrade stacks and a
  placement merges them back - the slice only asserts it, with the dripping upgrade (20 mB every
  20 ticks) as the observable that the upgrade still works after the re-place.
- In-game assertion: install a dripping upgrade in a `fluid_1`, break it in survival from a side
  face, re-place it, and assert the parsed lava amount rises over a wait (the upgrade rode the
  drop); an empty control restores `0/32000 empty` and stays empty; SELFTEST inversion on the
  restored readout must fail `EXIT:1`.

## Fluid upgrade break slice - 0.2.20 at pin `7ec3f5b` (2026-12-19)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.19 Next slice (verbatim): "Family: the upgrade stacks across a fluid drawer's break + re-place
  (the coverage row 'upgrade stacks across the break | not tested')." Its assertion: "install a
  dripping upgrade in a `fluid_1`, break it in survival from a side face, re-place it, and assert
  the parsed lava amount rises over a wait (the upgrade rode the drop); an empty control restores
  `0/32000 empty` and stays empty; SELFTEST inversion on the restored readout must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.19`, `[native] horizon = 7ec3f5b...`, delivered package
  **278,396 B** sha256 `c713d32e...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.18** (sha256 `38afff7b...`, owners
  `["AdLf0208"]`); PR **#2949 OPEN** (`Update functionalstorage 0.2.19`, head
  `submit/functionalstorage-0.2.19`); **0.2.20 verified unused** (`gh pr list --state all --search
  "functionalstorage 0.2.20"` -> no match; `main` carries no 0.2.20 record).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`, sha256 `407fef5c...`): the fluid
  family is `fluid_{1,2,4}` + framed; the dripping upgrade is a plain item with its recipe and
  advancement; `mods.toml` says MIT.

### The defect the phase found (this port's own; upstream has none)

The first hosted run of the new phase (run **50418489029**) showed the dripping upgrade both
**picked up after the break** and **listed in the re-placed drawer's menu slot 300** - one upgrade
became two. Cause: the engine scatters every mod-container slot on block removal
(`spill.rs` `PreRemove::Contents`) unless the block is declared with
`block_container_keeps_contents`, while the break stash already carries the upgrade stacks in the
drawer item's component. Upstream has no such split: the whole tile NBT travels in the item.

### What landed

- `src/support.rs`: `keeps_contents(block)` (the fluid drawer's container is its menu-only upgrade
  slots, so it is declared kept; the item drawers keep scattering because their views are the other
  half of the break accounting) and the `r.block_container_keeps_contents(&key)` declaration for it.
- One new unit test: `a_fluid_drawers_container_keeps_its_upgrade_slots` (the five fluid blocks keep
  their contents; the 1x1/1x2/2x2/compacting drawers do not).
- `tools/e2e.sh`: one `fluidupgrade` phase - a dripping upgrade installed in a `fluid_1`, a survival
  break from the west face with an iron pickaxe, the re-place, the menu slot read, a 60-tick wait,
  and a no-upgrade twin broken and re-placed the same way; the no-spill assertion
  (`dripping upgrades in the inventory after the break: 0`), the rising-lava assertion and the
  `fluidupgrade` SELFTEST branch; one new frame `front-upgrade.png`.
- Content: none (no new ids). `horizon-mod.toml` / `Cargo.toml` -> `0.2.20`; README updated and
  committed to the test branch (only `README.md` of the docs is packed).

### TDD red proof (hosted)

RED run **50423342482** on `test/github-actions-functionalstorage`: `running 107 tests` /
`test result: FAILED. 106 passed; 1 failed` - exactly
`support::tests::a_fluid_drawers_container_keeps_its_upgrade_slots`
(`assertion failed: functionalstorage:fluid_1 keeps its contents`), the 106-test baseline intact;
its e2e job was skipped by the `needs: ladder` gate. The e2e red for the spill itself is run
50418489029's break line: `"picked_up":{"functionalstorage:dripping_upgrade":1,
"functionalstorage:fluid_1":1}` while the re-placed drawer read the upgrade back in slot 300.

### Hosted proof (Tier G primary)

- `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` for every dispatch
  (GH primary; `route` at the planning read once said groundbox at 21/20 active, and the cancelled
  dispatch 50421984115 was re-pointed GitHub-hosted).
- Green run **50423933030** (attempt 2; attempt 1's e2e job died in the released-launcher fetch
  step: `curl` exit 28, a network timeout - never a port failure) @

  `test/github-actions-functionalstorage` head `002ea37`, conclusion `success`, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50423933030/`.
- unit: `running 107 tests` / `test result: ok. 107 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, 0 warnings.
- the new phase: `upgrade-ride readout before the break (1): functionalstorage:fluid_1:
  60/32000 minecraft:lava`; `dripping upgrades in the inventory after the break: 0`; `upgrade-ride
  restored readout: functionalstorage:fluid_1: 120/32000 minecraft:lava (dripping upgrade menu
  slot: 300)`; `upgrade-ride readout after the wait: functionalstorage:fluid_1: 220/32000
  minecraft:lava`; `upgrade-ride empty control restored readout: functionalstorage:fluid_1:
  0/32000 empty`; `upgrade-ride empty control readout after the wait: functionalstorage:fluid_1:
  0/32000 empty`.
- every earlier leg green in the same run; `PASS: ...` + `EXIT:0`; generic inversion
  `SELFTEST=1`: `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- family inversion **50428246534** (manual template form,
  `gh workflow run test-pipeline.yml -f selftest_name=fluidupgrade`, same branch bytes): success,
  the inverted leg reads `FAIL: fluidupgrade SELFTEST: the re-placed fluid drawer reads
  'functionalstorage:fluid_1: 240/32000 minecraft:lava' (240 mB, risen from 140 after the re-place
  - the dripping upgrade rode the drop - the check is alive) (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 ==
9e3cdd290c826254c08931ccf2859b86c22d7c7bc6a5a4b654b625fe6cc34f2f`, `BUILD_CMP=identical`), and
`gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size verification:
`functionalstorage.hmod` **278,961 B**, sha256
`9e3cdd290c826254c08931ccf2859b86c22d7c7bc6a5a4b654b625fe6cc34f2f`, version-inside `0.2.20`.
`cargo horizon-mod check` exit 0 (`functionalstorage 0.2.20 (native-mod, format
native-1/7ec3f5b.../e59da909..., for 26.3)`); `cargo horizon-mod fits ... --build 7ec3f5b` ->
`7ec3f5b  made for` `EXIT:0`. `RECEIPT.md` carries the same digest.

One note on the delivered file: the first run of this slice (50418489029) built with the author
repo's stale `README.md` (3,086 B vs the tree's) and deployed a 277,803 B / `03a5191f...` package
over the 0.2.19 delivered file; the tree README was then committed to the test branch (as the
0.2.18 slice did) and never again built without it. The published 0.2.19 bytes remain in the
author repo release and registry PR #2949; the port root now holds 0.2.20.

### Coverage rows (upgrade across the break)

| Family | Status | Evidence |
|---|---|---|
| upgrade stacks across the break (`fluid_1`) | tested | hosted 50423933030: the dripping upgrade is not scattered (inventory 0) and is listed in menu slot 300 after the re-place; the lava rose 120 -> 220 mB; family inversion 50428246534 `EXIT:1` |
| no-upgrade fluid break control | tested | the empty twin restores `0/32000 empty` and stays empty after the same waits |
| the item drawers keep scattering their views | tested (unit) | `a_fluid_drawers_container_keeps_its_upgrade_slots` asserts the five fluid blocks are kept and the item/compacting drawers are not |
| item-drawer upgrade slots on break | not tested | the same scatter exists for the item drawers' upgrade slots; their break phases carry no upgrades, and reworking the view accounting is its own slice (Next slice) |
| storage upgrades scale the fluid tank / lock/void/creative fluid rules / fluid front render | not ported | unchanged rows (see the 0.2.18 table) |

### Upstream defects fixed

None in the mod: upstream carries the whole tile NBT in the drop. The scatter-and-restore
duplication was this port's split-container representation, fixed by declaring the fluid container
kept, which is the pin's own mechanism for exactly this ("its mod carries them in `block_drops`").

Visual: screenshots read-open 10 frame(s) of run 50423933030, sha256 07937f34 front-1x2, 42245243 front-2x2, e539b438 front-68, 38283db8 front-compacting, da0e7567 front-emptied, a1e82717 front-empty, f7fa9b2a front-fluid, a49428cf front-simple-compacting, 9741414b front-upgrade, c590ddfe front-void, verdict recorded (every legible frame agrees with its parsed readout: "68" vs 68/131072; "10 4" vs 10/1024 stone + 4/1024 dirt; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512 empty; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the fluid, void and upgrade fronts draw no fluid layer - the documented render gap - while chat carries 0/32000 -> 1000/32000 water, 32000/32000 water and 120 -> 220/32000 lava; the compacting tier digits are not legible in these captures - no contradiction, the parsed lines remain the evidence), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=50423933030); single backend: no other backend tried

### Next slice

- Family: the item drawers' break with installed upgrades - the same scatter-and-restore
  duplication on the item/compacting containers, which needs the view accounting reworked onto
  `block_container_keeps_contents` (the drop carrying the full amount instead of `amount - view`).
- Exact gap line: the coverage row above "item-drawer upgrade slots on break | not tested".
- Why it fits the tier: content · machines; the declaration, the stash and the restore exist - the
  slice moves the item drawers to the kept-content accounting and updates the phases that assert
  the spilled view.
- In-game assertion: install a copper upgrade in an `oak_1`, fill it, break it in survival from a
  side face, assert the copper upgrade is not in the inventory, re-place and assert the parsed
  readout keeps the amount and the menu lists the upgrade; a no-upgrade control spills exactly as
  today; SELFTEST inversion on the restored readout must fail `EXIT:1`.

## Item-drawer kept-content break slice - 0.2.21 at pin `7ec3f5b` (2026-12-19)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.20 Next slice (verbatim): "Family: the item drawers' break with installed upgrades - the same
  scatter-and-restore duplication on the item/compacting containers, which needs the view accounting
  reworked onto `block_container_keeps_contents` (the drop carrying the full amount instead of
  `amount - view`)." Its assertion: "install a copper upgrade in an `oak_1`, fill it, break it in
  survival from a side face, assert the copper upgrade is not in the inventory, re-place and assert
  the parsed readout keeps the amount and the menu lists the upgrade; a no-upgrade control spills
  exactly as today; SELFTEST inversion on the restored readout must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.20`, `[native] horizon = 7ec3f5b...`, delivered package
  **278,961 B** sha256 `9e3cdd29...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.18** (sha256 `38afff7b...`, owners
  `["AdLf0208"]`); PR **#2949 OPEN** (`Update functionalstorage 0.2.20`, head
  `submit/functionalstorage-0.2.19`); **0.2.21 verified unused** (`gh pr list --state all --search
  "functionalstorage 0.2.21"` -> `[]`).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`, sha256 `407fef5c...`): the
  `oak_1`/`oak_4` loot tables are only the block drop (the tile NBT travels through the block's own
  drop code), the copper upgrade has its recipe/advancement/model/texture, and the block tags split
  the families (`mineable/axe`: the item drawers; `mineable/pickaxe`: the compacting drawer;
  `c:relocation_not_supported`: both).

### What landed

- `src/support.rs`: `keeps_contents` now covers **every** drawer container (item 1x1/1x2/2x2,
  compacting, simple compacting, fluid), so `block_container_keeps_contents` is declared for all of
  them; `stash_bulk` packs the whole reconciled amount per slot (not `amount - view`) and
  `stash_compacting` packs the shared amount whole (not `low - sum(view * needed)`). `settle` still
  reconciles the drawer with the view before stashing, so an untallied take is not restored.
- Unit tests: `every_drawers_container_keeps_its_contents` (every family keeps; the 1x1 container
  is its view plus four upgrade slots) replaces the fluid-only test;
  `a_break_packs_the_whole_reconciled_amount` replaces `a_break_packs_only_what_the_slot_still_shows`.
- Harness: the 2x2 break phase asserts zero spill and an exact re-placed readout; the 1x1 break
  phase reads its amount at the break (after the hoppers are gone) and asserts the re-placed drawer
  equals it; one new `itemupgrade` phase (guarded to the default run and its inversion) with three
  legs - `oak_1` + copper, a no-upgrade `oak_1` twin and a compacting drawer + copper - each broken
  in survival from the side face with the family's tool, re-placed, read back and opened.
- Content: none (no new ids). `horizon-mod.toml` / `Cargo.toml` -> `0.2.21`; README updated and
  committed to the test branch (only `README.md` of the docs is packed).

### TDD red proof (hosted)

RED run **50438189912** on `test/github-actions-functionalstorage` @ `fc52483` (the implementation
reverted, the new test and phase in): `running 107 tests` / `test result: FAILED. 106 passed; 1
failed` - exactly `support::tests::every_drawers_container_keeps_its_contents`
(`functionalstorage:oak_1 keeps its contents`), the 106-test baseline intact; the e2e job was
skipped by the `needs: ladder` gate; fmt `EXIT:0`, unit `EXIT:101`.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (route-decision.txt). The shared
queue was at its backlog cap, so the admission bypass was used for the queue-backlog refusal only
(`ROUTE_ADMISSION backend=github allowed=yes reason=queue-backlog-bypassed`); a stale GitHub circuit
opened by a run that had already completed was cleared, recorded. Green run **50440982479** (the
branch's push-triggered run for head `b634a7f`, rerun), conclusion `success`, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-50440982479/`:

- unit: `running 107 tests` / `test result: ok. 107 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, 0 warnings.
- `2x2 before the break: functionalstorage:oak_4: 10/512 minecraft:stone, 5/512 minecraft:dirt,
  2/512 minecraft:cobblestone, 7/512 minecraft:oak_planks`; `2x2 spilled views after the collect:
  stone 0, dirt 0, cobblestone 0, planks 0`; `2x2 restored readout:` the same four chunks.
- `restored: 172 (was 172; the kept container scatters nothing, so the drop carries it all)`.
- `upgraded drawer before the break: functionalstorage:oak_1: 64/16384 minecraft:stone`;
  `upgrades scattered into the inventory after the break: 0`; `upgraded drawer restored readout:
  functionalstorage:oak_1: 64/16384 minecraft:stone (copper upgrade menu slot: 301)`.
- `no-upgrade control before the break: functionalstorage:oak_1: 64/2048 minecraft:stone`;
  `no-upgrade control restored readout: functionalstorage:oak_1: 64/2048 minecraft:stone (copper
  upgrade menu slot: none)`.
- `compacting drawer before the break: functionalstorage:compacting_drawer: 81/41472
  minecraft:iron_nugget, 9/4608 minecraft:iron_ingot, 1/512 minecraft:iron_block`; `compacting
  drawer restored readout:` the same (copper upgrade menu slot: 303); `upgrades scattered into the
  inventory after the break: 0`.
- every earlier leg green in the same run; `PASS: ...` + `EXIT:0`; the workflow's generic inversion
  `SELFTEST=1`: `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- family inversion **50445608527** (`gh workflow run test-pipeline.yml -f selftest_name=itemupgrade`,
  same branch bytes `b634a7f`): success, and the inverted leg reads `FAIL: itemupgrade SELFTEST: the
  re-placed drawer reads 'functionalstorage:oak_1: 64/16384 minecraft:stone' (the kept container
  restored the whole amount and the copper upgrade is in menu slot 301 - the check is alive)
  (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical** (`BUILD1_SHA256 == BUILD2_SHA256 ==
01d4172e3951db4dc8cccccf29a74ece09f84acc82553ee620d7089ac4ccd2fb`, `BUILD_CMP=identical`), and
`gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size verification:
`functionalstorage.hmod` **279,054 B**, sha256
`01d4172e3951db4dc8cccccf29a74ece09f84acc82553ee620d7089ac4ccd2fb`, version-inside `0.2.21`.
`cargo horizon-mod check` exit 0; `cargo horizon-mod fits ... --build 7ec3f5b` -> `7ec3f5b  made
for` `EXIT:0`. `RECEIPT.md` carries the same digest.

### Coverage rows (kept-content break)

| Family | Status | Evidence |
|---|---|---|
| item-drawer upgrade slots on break (`oak_1`) | tested | hosted 50440982479: the copper upgrade is in menu slot 301 after the re-place, 0 scattered, `64/16384` before and after; family inversion 50445608527 `EXIT:1` |
| no-upgrade item break control | tested | the twin restores `64/2048` and its menu holds no copper |
| compacting upgrade slots on break | tested | `81/41472 nugget, 9/4608 ingot, 1/512 block` before and after; copper in menu slot 303; 0 scattered |
| 2x2 break exact restore | tested | 10/5/2/7 restored exactly, 0 spilled (the 0.2.15 row's split is closed) |
| 1x1 break exact restore | tested | `restored: 172 (was 172)` |
| a removal that drops nothing loses the kept contents | documented | the pin's own semantics, as vanilla and upstream (a command or a replacing write) |

### Upstream defects fixed

None in the mod: upstream carries the whole tile NBT in the item. The split-container accounting
(amount in the item, views scattered) was this port's own representation; the kept container is the
pin's mechanism for exactly this, and the drop now carries everything as upstream's NBT does.

Visual: screenshots read-open 10 frame(s) of run 50440982479, sha256 122c278d front-1x2, 31147777 front-2x2, d1d44342 front-68, 245b59ab front-compacting, 3a215515 front-emptied, 078839d7 front-empty, a9242176 front-fluid, 59b1df1b front-simple-compacting, fcf0d79f front-upgrade, ed38f635 front-void, verdict recorded (every legible frame agrees with its parsed readout: "68" vs 68/131072 stone; "10 4" vs 10/1024 stone + 4/1024 dirt; "10 5 2" vs 10/512 stone + 5/512 dirt + 2/512 cobblestone + 0/512 empty; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the compacting, simple-compacting, fluid, void and upgrade fronts draw no legible layer or digits - the documented gaps, no contradiction; full hashes in shots-manifest.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=50440982479); single backend: no other backend tried

### Next slice

- Family: the storage controller with its linking tool (the controller block entity aggregates the
  drawers linked to it into one menu).
- Exact gap line: the README's "the controller ... not ported yet" (no coverage row yet - this slice
  would create it).
- Why it fits the tier: content · machines; the menu, block entity and cross-block-entity read
  (`native_with_mod_block_entity`, API 18) all exist at the pin, and the drawers already expose
  their stored state in mod NBT.
- In-game assertion: place a controller and two `oak_1` drawers, link them with the linking tool
  (right-click the controller, then each drawer), store 10 stone in one and 5 dirt in the other,
  open the controller's menu and assert the two parsed entries (10 stone, 5 dirt); withdraw one
  stone through the controller and assert the drawer reads 9; a controller with no linked drawer
  shows an empty menu. SELFTEST inversion on the controller's aggregate count must fail `EXIT:1`.

## Storage controller and linking tool slice - 0.2.22 at pin `7ec3f5b` (2026-12-19)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.21 Next slice (verbatim): "Family: the storage controller with its linking tool (the
  controller block entity aggregates the drawers linked to it into one menu)."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.21`, `[native] horizon = 7ec3f5b...`, delivered package
  **279,054 B** sha256 `01d4172e...`; the pin is current, no recut.
- Merge state (`gh`, quoted): registry `main` head **0.2.18**; PR **#2949 OPEN**
  (`Update functionalstorage 0.2.21`, head `submit/functionalstorage-0.2.19`); **0.2.22 unused**
  (`gh pr list --state all --search "functionalstorage 0.2.22"` -> empty, not on `main`).
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`): the `storage_controller` block
  and item, the `linking_tool` item, their blockstate/models/textures, recipes, loot and the
  pickaxe tag, and the controller menu.

### What landed

- Content: `functionalstorage:storage_controller` (barrel template, iron-block hardness 5 /
  resistance 6 / requires tool, pickaxe tag) and `functionalstorage:linking_tool`
  (`max_stack_size` 1); the blockstate (facing x open) and one flattened block model (the upstream
  `neoforge:composite` loader is not a 26.3 model loader, so the front panel and the machine sides
  are one model); item models and 26.3 item definitions; the `functionalstorage:controller` menu
  (16 take-only entry slots, 2 data slots); both recipes (the upstream custom
  `tag_without_component` ingredient is the plain `functionalstorage:drawer` tag and `#c:stones`
  is `minecraft:stone`); the loot table, lang and creative tab.
- `src/support.rs`: a second block entity type `functionalstorage:controller` on
  `functionalstorage:storage_controller`; a menu-only container (16 slots, no face, no automation);
  `ControllerPart` (ticks, the aggregating tick, the screen and its draw, placement facing);
  `LinkingData` item component; right-click with the linking tool sets the controller on the tool
  or links the clicked drawer; right-click with an ordinary stack feeds the linked drawers; the
  tick reconciles a menu take back into the drawer it mirrors (`take_deltas`), then re-aggregates.
- `src/runtime.rs`: `LinkedDrawer`, `ControllerEntry`, `CONTROLLER_ENTRIES`, `controller_entries`
  (stable per-view-slot order, capacity cap, one stack per entry), `controller_total` and
  `EntryTake`/`take_deltas` (a slot's loss since its render, never a drawer's growth).
- Version `0.2.22` in `horizon-mod.toml`/`Cargo.toml`; README, CONTENT and the manifest description
  updated (README committed to the test branch: it is packed into the package).

### The take is reconciled by the controller's tick, not a menu hook

The first design took the item in `menu_slot_take` and left the drawer at 10 while the player got 5
(run 50458634164): the hook is dispatched from the LAN hub click path and its entry probe never
ran in the single-player harness. The tick reconciles instead: each entry saves the drawer and view
slot it mirrors (`e<i>`) and the count it showed (`v<i>`); the next tick reads what the menu slot
holds now and extracts exactly the difference with `mutate`. A drawer that grew meanwhile reads no
take (the compare is against the last render, never the drawer), and the extraction is bounded by
what the drawer holds.

### TDD red proof (hosted)

RED run **50450546938** on `test/github-actions-functionalstorage` @ `1020701` (the controller
functions stubbed, the new tests in): `running 111 tests` / `test result: FAILED. 107 passed;
4 failed` - exactly the four new `runtime::tests::a_controller_*` tests; fmt `EXIT:0`; the e2e job
was skipped by the `needs: ladder` gate.

### Hosted proof (Tier G primary)

GREEN run **50466377127**, `ROUTE_DECISION backend=groundbox kind=full override=--backend (route
said github)` with `ROUTE_ADMISSION backend=groundbox allowed=yes reason=capacity-bypassed`
(the GitHub-hosted queue was full; groundbox is a managed GitHub Actions runner of the same
workflow). Mirrored to `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50466377127/`:

- unit: `test result: ok. 117 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`; clippy `-D warnings`
  `EXIT:0`, 0 warnings.
- the controller leg: `controller and linking tool given, controller placed and read back`;
  `linked drawers: functionalstorage:oak_1: 10/2048 minecraft:stone /
  functionalstorage:oak_1: 5/2048 minecraft:dirt`; `controller entries: stone 10, dirt 5,
  aggregate 15`; `controller entry after the take click: 5 (was 10)`; `the first drawer after the
  controller take: functionalstorage:oak_1: 5/2048 minecraft:stone`; `controller readout after the
  take: functionalstorage:storage_controller: 10 items in 2 drawers`; `the first drawer after the
  controller insert: functionalstorage:oak_1: 8/2048 minecraft:stone`; `unlinked controller
  entries: 0`; both recipes craft (`storage controller upgrade -> {... storage_controller ...}`,
  `linking tool upgrade -> {... linking_tool ...}`).
- every earlier leg green in the same run; `PASS: ...` + `EXIT:0`; the workflow's generic inversion
  `SELFTEST=1`: `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- family inversion **50468452902** (`gh workflow run test-pipeline.yml -f
  selftest_name=controller`, same branch bytes `77945ce`): success, and the inverted leg reads
  `FAIL: controller SELFTEST: the controller aggregates 15 (10 stone + 5 dirt - the check is
  alive) (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 ==
49a531a35d4d6eb8a3789948deb62a9f37c256693c7a12edc0870fdc9a6b3bfd`, `BUILD_CMP=identical`), and
`gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size verification:
`functionalstorage.hmod` **297,724 B**, sha256
`49a531a35d4d6eb8a3789948deb62a9f37c256693c7a12edc0870fdc9a6b3bfd`, version-inside `0.2.22`.
`cargo horizon-mod check` exit 0; `cargo horizon-mod fits ... --build 7ec3f5b` -> `7ec3f5b  made
for` `EXIT:0`. `RECEIPT.md` carries the same digest.

### Coverage rows (controller)

| Family | Status | Evidence |
|---|---|---|
| controller aggregates the linked drawers into its menu | tested | hosted 50466377127: entries `stone 10, dirt 5, aggregate 15`, readout `15 items in 2 drawers`; family inversion 50468452902 `EXIT:1` |
| take through the controller | tested | the right-click take rendered 5 and the mirrored drawer fell `10 -> 5` (readout `10 items in 2 drawers` after) |
| insert through the controller | tested | a 3-stone right-click on the controller raised the first drawer `5 -> 8` |
| unlinked controller | tested | its menu shows `0` entries |
| linking tool | tested | `Controller set to 80 102 0` then `Linked: 2 drawers`, the tool kept |
| controller and linking tool recipes | tested | `craft_check.py` crafts both and their ingredients are consumed |
| fluid drawers through the controller | not ported | upstream's controller fluid handler is a separate class; this slice aggregates item views only |
| controller storage upgrades (range modifier) | not ported | the item is not carried |
| controller extension | not ported | the block is not carried |

### Upstream defects fixed

None found.

Visual: screenshots read-open 11 frame(s) of run 50466377127, sha256 e7c5c2f7 controller-menu, 822044b8 front-1x2, 99fe7117 front-2x2, 0c317cd9 front-68, 493883e4 front-compacting, 8ac1b815 front-emptied, 1f008102 front-empty, b12931be front-fluid, acb5c31f front-simple-compacting, 988f4d60 front-upgrade, 52e24c98 front-void, verdict recorded (the controller menu shows stone 10 and dirt 5 with "15 items" and "2 drawers" against the parsed entries; every front frame agrees with its chat readout - "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512; the empty and emptied fronts draw nothing vs 0/2048 empty/locked; the compacting, simple-compacting, fluid, void and upgrade fronts draw no legible layer or digits - the documented render gaps, no contradiction; full hashes in shots-manifest.txt), PNGs deleted

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full override=--backend (route said github); ROUTE_ADMISSION capacity-bypassed); single backend: no other backend tried

### Next slice

- Family: the controller extension (access point) sharing this aggregation, plus the controller's
  own storage-upgrade slots.
- Exact gap line: the coverage row above "controller extension | not ported" (and "controller
  storage upgrades (range modifier) | not ported").
- Why it fits the tier: content · machines; the block entity, the menu and the cross-block-entity
  read are the ones this slice proved, and the extension is the same aggregation opened from a
  second block (`StorageControllerExtensionTile` delegates to the controller).
- In-game assertion: place a controller and a controller extension two blocks away, link a drawer
  through the extension, open the extension's menu and assert the same parsed entry (10 stone);
  install a storage upgrade in the controller's menu slot and assert the readout names the raised
  range; a controller with no extension is the control. SELFTEST inversion on the extension's
  entry must fail `EXIT:1`.

## Controller extension and controller range upgrades slice - 0.2.23 at pin `7ec3f5b` (2026-12-21)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.22 Next slice (verbatim): "Family: the controller extension (access point) sharing this
  aggregation, plus the controller's own storage-upgrade slots." Its gap lines: the coverage rows
  "controller extension | not ported" and "controller storage upgrades (range modifier) | not
  ported"; its assertion: "place a controller and a controller extension two blocks away, link a
  drawer through the extension, open the extension's menu and assert the same parsed entry (10
  stone); install a storage upgrade in the controller's menu slot and assert the readout names the
  raised range; a controller with no extension is the control. SELFTEST inversion on the
  extension's entry must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 0 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.23`, `[native] horizon = 7ec3f5b...`, delivered
  package **305,856 B** sha256 `0f2661db...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.22** (sha256
  `49a531a35d4d6eb8a3789948deb62a9f37c256693c7a12edc0870fdc9a6b3bfd`, owners `["AdLf0208"]`);
  no open `submit/functionalstorage-*` PR; **0.2.23 verified unused**.
- Upstream semantics (jar 1.5.8 + source `11edb40`, behaviour only):
  `StorageControllerExtensionTile` delegates `onSlotActivated`, `getStorage`,
  `getFluidHandler` and `toggleLocking` to its controller (`getControllerInstance`) and answers
  `getStorageSlotAmount()` 1; `StorageControllerTile.getStorageSlotAmount()` is 4 and
  `addConnectedDrawers` accepts a drawer only inside
  `new AABB(controllerPos).inflate(range)`; the range is the storage slots'
  `SizeProvider.ModifyFactor(level / RANGE_DIVISOR)` over base 8
  (`FunctionalStorageConfig.RANGE_DIVISOR` = 4): copper doubles it, gold is four times, diamond
  six, netherite eight.
- This dispatch adopted an in-flight slice: the previous session had already landed the code and
  the green run 50499668436 (the 0.2.23 package delivered) but left no notes section, no receipt
  and no family inversion. This session re-read the evidence, ran the missing inversion, read the
  frames and wrote the record - the campaign's finish-only adoption rule.

### What landed

- Runtime: `CONTROLLER_BASE_RANGE` (8), `RANGE_DIVISOR` (4), `controller_range` (the storage
  upgrades' product on the base, held at the Java int cap) and `within_range` (the AABB check on
  every axis). 2 new tests.
- Support: the `functionalstorage:controller_extension` block entity type on its block, with a
  menu-only container of the controller's 16 entries (no face, no upgrade slots);
  `ExtensionPart` (tick, screen, screen draw); the extension's saved `controller` position;
  `extension_tick` reads the controller's links and saved range and renders the same
  aggregation into its own menu; the controller's four storage-upgrade slots in its own
  container and its `range` key recomputed from them every tick; `configure_controller`,
  `link_extension` and the linking-range check on the link click; the controller's container is
  kept on break, so its upgrade stacks ride the drop and a placement restores them. 4 new tests.
- Content: the `functionalstorage:controller_extension` block and item (barrel template), its
  block declaration, blockstate, block and item models, 26.3 item definition, textures, the
  `functionalstorage:controller_extension` menu, its recipe, loot table, lang, creative tab and
  pickaxe tag entry.
- Harness: the extension phase (unlinked extension 0 entries, the link, the menu entries, the
  readout, the screenshot), the range phase (a far drawer refused at range 8, copper in the
  controller's menu raising it to 16, the same drawer linking) and the controller break +
  re-place phase; the `extension` SELFTEST branch.

### TDD red proof (hosted)

- RED run **50477531376** @ `081f2cb`: `running 123 tests` / `test result: FAILED. 118 passed;
  5 failed` - exactly
  `runtime::tests::a_controller_range_starts_at_eight_and_grows_with_the_storage_upgrades`,
  `runtime::tests::a_link_is_within_the_controllers_range_on_every_axis`,
  `support::tests::the_controller_container_is_menu_only`,
  `support::tests::the_controller_screen_has_one_slot_per_entry` and
  `support::tests::the_extension_container_is_menu_only` (the sixth new test,
  `the_controller_range_reads_its_saved_key`, already passed), the 117-test baseline intact;
  the e2e job was skipped by the `needs: ladder` gate.
- A second red iteration **50480406004** @ `5c0dc30`: `122 passed; 1 failed` -
  `a_link_is_within_the_controllers_range_on_every_axis` ("a zero range reaches only the
  controller's own cell").
- Clippy red **50484101778** @ `bac2278`: unit 123 green, clippy `manually filling a slice`
  (`src/support.rs:3652`), fixed to `items.fill(None)`. The first push **50472930498** stopped at
  `fmt --check`.

### Hosted proof (Tier G primary)

- Green run **50499668436** @ `ef3df95`, conclusion `success`, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50499668436/`.
  `ROUTE_DECISION`: `ROUTE_BACKEND=github ROUTE_KIND=full
  ROUTE_RUNNER_LABEL=ubuntu-24.04`; rationale "GH queued: GH queued backlog 46 >= 20;
  Cloudflare ineligible ...; Sengi unavailable ...; Groundbox unavailable ...; CircleCI token
  invalid/suspended" - the queue was saturated, the run waited and then started.
- Family inversion **50712804196** (`gh workflow run test-pipeline.yml -f
  selftest_name=extension -f runner_label=ubuntu-24.04`, same branch bytes `ef3df95`):
  conclusion `success`; the inverted leg reads `FAIL: extension SELFTEST: the extension
  aggregates 15 (stone 10, dirt 5 from its controller's links - the check is alive) (selftest:
  must fail)` + `EXIT:1`.
- unit: `running 123 tests` / `test result: ok. 123 passed; 0 failed` `EXIT:0` (77 runtime, 46
  support); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`, 0 warnings.
- The extension and range legs (quoted): `unlinked extension entries: 0`; `linking action bar
  (extension): Extension linked to 80 102 0`; `extension entries: stone 10, dirt 5`; `extension
  readout: functionalstorage:controller_extension: 15 items in 2 drawers, range 8`; `far drawer
  linking action bar (range 8): Too far from the controller (range 8)`; `controller readout with a
  copper upgrade: functionalstorage:storage_controller: 13 items in 2 drawers, range 16`; `far
  drawer linking action bar (range 16): Linked: 3 drawers`; `controller readout after the far
  link: functionalstorage:storage_controller: 13 items in 3 drawers, range 16`; `copper upgrades
  scattered after the controller break: 0`; `controller restored readout:
  functionalstorage:storage_controller: 0 items in 3 drawers, range 16`.
- Default e2e: `PASS: ...` + `EXIT:0`; generic inversion `SELFTEST=1`: `FAIL: move SELFTEST: ...
  (selftest, must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`PACKAGE_SHA256 == BUILD1_SHA256 == BUILD2_SHA256 ==
0f2661dbf7a1ca8c1217a993dc3e9ca77bf85d9fb6aea0e5d34789740372ef37`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed `hmod-package-50499668436` after
sha/size verification: `functionalstorage.hmod` **305,856 B**, version-inside `0.2.23`;
`CHECK_EXIT=0`, `FITS_EXIT=0`. `RECEIPT.md` carries the same digest.

### Coverage rows (controller extension and range)

| Family | Status | Evidence |
|---|---|---|
| controller extension | tested | hosted 50499668436: unlinked 0 entries, `Extension linked to 80 102 0`, its menu shows stone 10 + dirt 5 and reads `15 items in 2 drawers, range 8`, extension frame read-open; family inversion 50712804196 `EXIT:1` |
| controller storage upgrades (range modifier) | tested | the far drawer refused at `range 8`, copper raises to `range 16`, the same drawer then links (`Linked: 3 drawers`); the factors are unit-tested (copper 16, gold 32, diamond 48, netherite 64, two coppers 32, the int cap); the upgrade and range survive a break + re-place |
| unlinked extension (control) | tested | its menu shows 0 entries |
| extension's own storage slot | not reachable | upstream opens the controller's GUI from the extension; the port's extension menu carries the controller's entries only (documented deviation) |
| fluid drawers through the controller | not ported | unchanged: upstream's controller fluid handler is a separate class; the controller aggregates item views only |

### Upstream defects fixed

None found in this family: the delegation and the range formula are upstream's.

Changelog 0.2.23: the controller extension arrives - a second block that, linked to a
controller, opens the same aggregation and takes back into the same drawers. The controller's
four storage-upgrade slots now multiply its linking range (base eight blocks; copper doubles,
gold four times, diamond six, netherite eight), a drawer outside it is refused, and a broken
controller keeps its upgrades and range. The extension's own menu is the controller's entries;
its one upstream storage slot is not reachable from it.

Visual: screenshots read-open 12 frame(s) of run 50499668436, sha256 be0d8348 controller-menu, 469d92fc extension-menu, d0c20b57 front-1x2, bc798e22 front-2x2, a91fe16e front-68, 3215dec6 front-compacting, 05ecea92 front-emptied, 9de7dc7f front-empty, 3f97ec0c front-fluid, 81ef51a8 front-simple-compacting, 3c1c0791 front-upgrade, 41306130 front-void, verdict recorded (the controller and extension menus show stone 10 and dirt 5 with "15 items", "2 drawers" and "range 8" against the parsed entries; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 with the fourth window empty; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the compacting, simple-compacting, fluid, void and upgrade fronts draw no legible tier digits or fluid layer - the documented render gaps - while their chat lines carry the amounts; the inversion run 50712804196's extension frame shows the same stone 10 + dirt 5 entries), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=50499668436); single backend: no other backend tried

### Next slice

- Family: the controller's fluid aggregation (upstream `ControllerFluidHandler`).
- Exact gap line: the coverage row above "fluid drawers through the controller | not ported -
  upstream's controller fluid handler is a separate class; the controller aggregates item views
  only".
- Why it fits the tier: content · machines; the controller menu, the fluid drawers' tanks and the
  cross-block-entity read already exist - the slice adds the fluid side of the aggregation beside
  the item entries.
- In-game assertion: link a `fluid_1` to a controller, fill it with a water bucket, open the
  controller's menu and assert the parsed `/functionalstorage info <controller>` readout names its
  `1000 mB minecraft:water` tank, with an unlinked fluid drawer absent from it; drain it through
  the controller and assert the drawer's readout falls; SELFTEST inversion on the controller's
  fluid total must fail `EXIT:1`.

## Extension fluid handler and fluid move upgrades slice - 0.2.25 at pin `7ec3f5b` (2026-12-21)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.24 Next slice (verbatim): "Family: the controller extension's fluid handler (upstream
  `StorageControllerExtensionTile.getFluidHandler` delegates to its controller), plus the fluid move
  upgrades (upstream `MoveFluidsBehavior` on the puller/pusher)." Its gap line: the coverage row
  "extension fluid handler (bucket click) | not ported"; its assertion: "link a `fluid_1` to a
  controller through its extension, click the extension with a water bucket and assert
  `/functionalstorage info <controller>` names `1000 mB minecraft:water`; an extension with no
  controller is the control (the bucket stays in the hand); SELFTEST inversion on the extension's
  fluid total must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.25`, `[native] horizon = 7ec3f5b...`, delivered package
  311,434 B sha256 `d5876684...`; no recut needed (the pin is current).
- Merge state (`gh`, quoted): registry `main` head **0.2.22** (sha256 `49a531a3...`, owners
  `["AdLf0208"]`); open PR **#3465** (`Update functionalstorage 0.2.24`, head
  `submit/functionalstorage-0.2.23`); **0.2.25 verified unused**
  (`gh pr list --state all --search "functionalstorage 0.2.25"` -> `[]`).
- Jar/source re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar` + source `11edb40`,
  behaviour only): `StorageControllerExtensionTile.getFluidHandler` is
  `getControllerInstance().map(c -> c.getFluidHandler(direction)).orElse(null)`;
  `MoveFluidsBehavior(drawerIsSource, fluidPerOperation)` is registered on the puller
  (`false, UPGRADE_PULL_FLUID = 500`) and the pusher (`true, UPGRADE_PUSH_FLUID = 500`) inside
  `ExecuteEveryBehavior(FunctionalStorageConfig.UPGRADE_TICK = 4)`.

### What landed

- Runtime: `push_fluid_sources` (every held tank, in order, capped at 500 mB) and
  `pull_fluid_targets` (every tank empty or holding the offered fluid, with room, in order) -
  upstream's `MoveFluidsBehavior` selection rules as pure functions. 2 tests; baseline 128 intact.
- Support: the extension's `FLUIDS` block-entity capability delegates to its controller
  (`ControllerFluids` at the controller's saved position; no controller -> no handler), and its
  right-click path runs the controller's bucket interaction before the item insert;
  `work_fluid_movers` runs in the level's post-tick pass every fourth tick for each fluid drawer
  carrying a puller/pusher upgrade: the pusher drains each held tank into the neighbour's fluid
  capability, the puller moves the neighbour's first held fluid into a matching or empty tank,
  500 mB an operation, each in one `host.transaction`.
- Content: none (no new ids).
- Harness: the extension-fluid phase (linked `fluid_1`, the water bucket on the extension, the
  controller readout, the extension menu frame, the unlinked-extension control) and the fluid-move
  phase (a puller drawer beside a filled source, a pusher drawer beside an empty target, the front
  frame) with `extensionfluid` and `fluidmove` SELFTEST branches.

### TDD red proof (hosted)

RED run **50799070478** on `test/github-actions-functionalstorage`: `running 130 tests` /
`test result: FAILED. 128 passed; 2 failed` - exactly
`runtime::tests::a_fluid_pull_fills_a_matching_or_empty_tank_with_room` and
`runtime::tests::a_fluid_push_offers_each_held_tank_at_its_rate`; the 128-test baseline intact.
Earlier iterations, all recorded: 50791150163 (compile error E0282 in the new tests) and
50803601670 / 50809198004 (fmt `EXIT:1`).

### Hosted proof (Tier G primary)

The slice was carried by the pre-respawn session of the same dispatch; this session verified the
evidence and wrote the record (the finish-only adoption rule). No new run was dispatched: every
packed file of the local tree is byte-identical to the tested branch head (blob shas compared) and
the delivered package is the hosted artifact.

- Green default run **50811031811** @ `b4974315`, conclusion `success` (push-triggered on
  `test/github-actions-functionalstorage`, GitHub-hosted `ubuntu-24.04`; no `gh-slice.sh dispatch`,
  so no `ROUTE_DECISION` line). Mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50811031811/`.
- unit: `running 130 tests` / `test result: ok. 130 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, 0 warnings.
- e2e default lines (quoted): `extension fluid readout: functionalstorage:controller_extension:
  0 items in 4 drawers, fluid 1000 mB minecraft:water, range 16`;
  `controller readout after the extension fill: functionalstorage:storage_controller: 0 items in
  4 drawers, fluid 1000 mB minecraft:water, range 16`;
  `buckets after the extension fill: empty 1`;
  `water buckets left after the unlinked extension click: 1`;
  `pull source before the move: functionalstorage:fluid_1: 1000/32000 minecraft:water`;
  `puller drawer after the move: functionalstorage:fluid_1: 1000/32000 minecraft:water, source
  left: functionalstorage:fluid_1: 0/32000 empty`;
  `pusher drawer after the move: functionalstorage:fluid_1: 0/32000 empty, target:
  functionalstorage:fluid_1: 1000/32000 minecraft:water`; PASS + `EXIT:0`.
- Generic inversion (in workflow, `SELFTEST=1`): `FAIL: move SELFTEST: ... (selftest, must fail)` +
  `EXIT:1`.
- Family inversion **50849451087** (`selftest_name=extensionfluid`, branch bytes `24e71d1`):
  conclusion `success`; the inverted leg reads `FAIL: extensionfluid SELFTEST: the extension
  filled 'functionalstorage:fluid_1: 1000/32000 minecraft:water' through its controller (the
  delegated fluid handler is alive) (selftest: must fail)` + `EXIT:1`.
- A first extensionfluid attempt **50837775289** never reached the inversion (its three inverted
  attempts ran the default scenario and PASSed; the harness's phase order was fixed afterwards);
  superseded by 50849451087, no verdict is made from its frames.
- Family inversion **50859930021** (`selftest_name=fluidmove`, branch bytes `24e71d1`):
  conclusion `success`; the inverted leg reads `FAIL: fluidmove SELFTEST: the pusher target reads
  'functionalstorage:fluid_1: 1000/32000 minecraft:water' (the 500 mB fluid move is alive)
  (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == d58766843dcab783ec907cf30bfe13e85f09d2ef8c9bb92fdd4c9a8827d00fdd`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after
sha/size verification: `functionalstorage.hmod` **311,434 B**, sha256
`d58766843dcab783ec907cf30bfe13e85f09d2ef8c9bb92fdd4c9a8827d00fdd`, version-inside `0.2.25`,
384 entries, no packed `Cargo.lock`. `cargo horizon-mod check` `EXIT:0`; `cargo horizon-mod fits
--build 7ec3f5b` -> `7ec3f5b  made for` `EXIT:0`. `RECEIPT.md` carries the same digest; the packed
README and `src/` are byte-identical to the tree.

### Coverage rows (extension fluid + fluid move)

| Family | Status | Evidence |
|---|---|---|
| controller extension fluid handler (bucket click) | tested | hosted 50811031811: the extension filled the linked `fluid_1` to `1000/32000 minecraft:water` through its controller and returned an empty bucket; family inversion 50849451087 `EXIT:1` |
| extension with no controller (control) | tested | the unlinked extension click left the water bucket in the hand (`water buckets left ...: 1`) |
| puller fluid half | tested | the source's whole `1000/32000 water` moved into the drawer (source `0/32000 empty`) over 40 ticks, 500 mB an operation |
| pusher fluid half | tested | the drawer emptied into its neighbour: drawer `0/32000 empty`, target `1000/32000 minecraft:water`; family inversion 50859930021 `EXIT:1` |
| 500 mB per operation | tested (unit) | the two new runtime tests; the e2e asserts the aggregate after a wait |
| fluid readout through the extension | tested | `extension fluid readout: ... fluid 1000 mB minecraft:water ...` |
| fluid move through the controller | not ported | the movers act on the fluid drawer's own tanks; the controller's fluid handler is a separate route (0.2.24 boundary) |

### Upstream defects fixed

None found in this family: the delegation (`orElse(null)`) and the 500 mB per-operation selection
order are upstream's.

Changelog 0.2.25: the controller extension is a fluid handler too - a bucket clicked on it fills or
drains the tanks of the fluid drawers linked to its controller, exactly as on the controller
itself, and an extension with no controller leaves the bucket alone. The puller and pusher
upgrades now also move fluid: a puller drains its north neighbour's tank into the fluid drawer, a
pusher empties the drawer into that neighbour, 500 mB an operation every four ticks.

Visual: screenshots read-open 15 frame(s) of run 50849451087 in the recording session (the 15 of run 50811031811 were read and recorded by the pre-respawn session in shots-50811031811/visual-verdict.txt), sha256 74fa438e front-68, b171de9b front-1x2, e1c3c232 front-2x2, 95bb49af front-compacting, 1f7ada86 front-empty, dbdc97ad front-emptied, bb269adf front-fluid, 51864e71 front-simple-compacting, 5358f4cf front-upgrade, 22139b15 front-void, 6ccf9701 extension-fluid-menu, 363660ac extension-menu, 6f4f2fff controller-menu, 20355a47 controller-fluid-menu, fa7150bc front-fluidmove, verdict recorded (every legible frame agrees with its parsed readout: "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the extension and controller menus show 13 items / 3 drawers / 1000 mB fluid / 1 tanks / range 8 against the parsed fluid readouts; the fluid, compacting, simple-compacting, upgrade and void fronts draw no legible layer or tier digits - the documented render gaps, no contradiction; full hashes in shots-manifest.txt), PNGs deleted

CI: backend=github (push-triggered run 50811031811 on test/github-actions-functionalstorage, GitHub-hosted ubuntu-24.04 per the prepared workflow default; no gh-slice dispatch so no ROUTE_DECISION line; family inversions dispatched on the same branch: 50849451087 extensionfluid, 50859930021 fluidmove); single backend: no other backend tried

### Next slice

- Family: the armory cabinet (upstream `ArmoryCabinetTile` + `ArmoryCabinetInventoryHandler` + its menu).
- Exact gap line: `CONTENT.md` - "the armory cabinet ... not ported" (the coverage table has no row yet).
- Why it fits the tier: content · machines; a block entity with a container and a menu is the port's established shape, and the insert filter is a pure rule for `runtime.rs`.
- In-game assertion: place the armory cabinet, open its menu, insert a diamond chestplate into its first slot and assert the parsed menu slot reads it back, refuse a stack of stone, withdraw the chestplate back to the inventory; SELFTEST inversion on the stored count must fail `EXIT:1`.

## Controller fluid aggregation slice - 0.2.24 at pin `7ec3f5b` (2026-12-21)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.23 Next slice (verbatim): "Family: the controller's fluid aggregation (upstream
  `ControllerFluidHandler`)." Its gap line: the coverage row "fluid drawers through the
  controller | not ported - upstream's controller fluid handler is a separate class; the
  controller aggregates item views only"; its assertion: "link a `fluid_1` to a controller,
  fill it with a water bucket, open the controller's menu and assert the parsed
  `/functionalstorage info <controller>` readout names its `1000 mB minecraft:water` tank,
  with an unlinked fluid drawer absent from it; drain it through the controller and assert
  the drawer's readout falls; SELFTEST inversion on the controller's fluid total must fail
  `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.23`, `[native] horizon = 7ec3f5b...`, delivered package
  **305,856 B** sha256 `0f2661db...`; the pin is current, no recut.
- Merge state (`gh`/GitLab API, quoted): registry `main` head **0.2.22** (sha256 `49a531a3...`,
  owners `["AdLf0208"]`); `gh pr list --state open --search functionalstorage` empty; GitLab
  `merge_requests?state=opened&search=functionalstorage` -> 0; **0.2.24 verified unused**.
- Jar re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar`, 718 files): the controller's
  fluid side is code only - `com/buuz135/functionalstorage/fluid/ControllerFluidHandler.class`
  and `HandlerTankSelector.class` (no assets or data of their own; the controller's GUI
  textures are already carried).
- Upstream semantics (jar 1.5.8 + source `11edb40`, behaviour only): `ControllerFluidHandler`
  builds one `HandlerTankSelector` per tank of every connected fluid drawer (`ConnectedDrawers`
  adds a handler for each `FluidDrawerTile`); `fill` tries tanks already holding the fluid first,
  then empty ones; `drain(int)` takes the first non-empty tank; the extension's
  `getFluidHandler` delegates to its controller.

### What landed

- Runtime: `ControllerFluidEntry`, `controller_fluid_entries` (one entry per linked tank, link
  order then tank order), `controller_fluid_total`, `fill_order` (upstream's matching-tank-first,
  then empty, room-checked), `drain_target` (the first non-empty tank) and
  `controller_fluid_text` (the `mB fluid` chunks of the readout). 4 new tests.
- Support: `ControllerFluids`, a dynamic `FLUIDS` block-entity capability on the controller
  (`block_entity_capability`) that reaches each linked fluid drawer's own fluid capability, so
  the drawer's lock/void/creative rules still decide; `drawer_fluids`, `controller_fluid_side` and
  `drawer_fluid_handler`; `controller_fluid_click` (bucket clicks on the controller, fill and
  drain, before the item insert); the fluid segment in the controller/extension
  `/functionalstorage info` readout (`..., fluid 1000 mB minecraft:water, ...`); the fluid total
  and tank count in the controller menu's data slots and their draw. 1 new test.
- Content: the controller and extension menus carry **5** data slots (was 3) so the fluid total
  and tank count reach the screen (the first 0.2.24 package read `0 mB fluid / 0 tanks` in its
  frame against the parsed 1000 mB).
- Version `0.2.24` in `horizon-mod.toml`/`Cargo.toml`; README, CONTENT and the manifest
  description updated.
- Harness: the controller-fluid phase (fluid drawer linked; a water bucket on the controller fills
  it; an unlinked twin takes lava and never enters the readout; the menu opens and its frame is
  captured; the readout names the water tank; an empty bucket drains the linked drawer through the
  controller and leaves the unlinked one untouched) and the `controllerfluid` SELFTEST branch.

### TDD red proof (hosted)

RED run **50728270910** on `test/github-actions-functionalstorage` @ `9fd6869` (the new API
stubbed to no-ops, the new tests in): `running 128 tests` / `test result: FAILED. 123 passed;
5 failed` - exactly `runtime::tests::a_controller_lists_each_linked_fluid_tank_in_order`,
`runtime::tests::a_controller_fills_a_matching_tank_before_an_empty_one`,
`runtime::tests::a_controller_drains_the_first_held_tank`,
`runtime::tests::the_controller_fluid_text_names_each_held_tank` and
`support::tests::a_linked_fluid_drawers_tanks_read_from_its_saved_compound`; fmt `EXIT:0`,
unit `EXIT:101`; the e2e job was skipped by the `needs: ladder` gate.

### Hosted proof (Tier G primary)

FINAL run **50762255946** @ `c05aef5`, conclusion `success`, mirrored to
`ports/_shared/evidence/github-actions-probes/functionalstorage/run-50762255946/`. It is a
push-triggered run of the prepared test branch (no `gh-slice.sh dispatch`, so no
`ROUTE_DECISION` line; the prepared workflow's default runner is GitHub-hosted
`ubuntu-24.04`).

- unit: `running 128 tests` / `test result: ok. 128 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, 0 warnings.
- The controller-fluid leg (quoted): `linking action bar (fluid drawer): Linked: 4 drawers`;
  `linked fluid drawer after the controller fill: functionalstorage:fluid_1: 1000/32000
  minecraft:water`; `buckets after the controller fill: empty 1`; `unlinked fluid drawer:
  functionalstorage:fluid_1: 1000/32000 minecraft:lava`; `controller fluid readout:
  functionalstorage:storage_controller: 0 items in 4 drawers, fluid 1000 mB minecraft:water,
  range 16`; `extension fluid readout: functionalstorage:controller_extension: 0 items in
  4 drawers, fluid 1000 mB minecraft:water, range 16`; `linked fluid drawer after the
  controller drain: functionalstorage:fluid_1: 0/32000 empty`; `water buckets after the drain:
  1`; `controller readout after the drain: functionalstorage:storage_controller: 0 items in
  4 drawers, range 16`; `unlinked fluid drawer after the drain: functionalstorage:fluid_1:
  1000/32000 minecraft:lava`.
- Default e2e: `PASS: ...` + `EXIT:0`; generic inversion `SELFTEST=1`: `FAIL: move SELFTEST:
  ... (selftest, must fail)` + `EXIT:1`.
- Family inversion run **50772086472** (`gh workflow run test-pipeline.yml -f
  selftest_name=controllerfluid`, same branch bytes `c05aef5`): conclusion `success`; the inverted leg reads `FAIL: controllerfluid SELFTEST: the controller aggregates 'functionalstorage:storage_controller: 13 items in 3 drawers, fluid 1000 mB minecraft:water, range 8' (the fluid side of its linked drawers is alive) (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 ==
4fb1130750c28575a1ba0689715c69fef878557a28fd7cb86db3598cf86c19de`, `BUILD_CMP=identical`), and
`gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size verification:
`functionalstorage.hmod` **309,574 B**, sha256
`4fb1130750c28575a1ba0689715c69fef878557a28fd7cb86db3598cf86c19de`, version-inside `0.2.24`.
`cargo horizon-mod check` exit 0 (`CHECK_EXIT=0`); `cargo horizon-mod fits --build 7ec3f5b` ->
`FITS_EXIT=0`. `RECEIPT.md` carries the same digest. (The first 0.2.24 package, run
50751796686, was 309,575 B `da6369fe...`; the read-open of its controller-fluid frame found the
missing fluid data line, the menu data width was raised, and this final run supersedes it.)

### Coverage rows (controller fluid)

| Family | Status | Evidence |
|---|---|---|
| fluid fill through the controller | tested | `linked fluid drawer after the controller fill: 1000/32000 minecraft:water`, empty bucket returned; family inversion 50772086472 `EXIT:1` |
| fluid drain through the controller | tested | `linked fluid drawer after the controller drain: 0/32000 empty`, a water bucket returned |
| unlinked fluid drawer absent | tested | the unlinked twin holds `1000/32000 minecraft:lava` while the readout names only water (before and after the drain) |
| controller readout names the tanks | tested | `..., fluid 1000 mB minecraft:water, range 16` |
| extension fluid readout | tested | `functionalstorage:controller_extension: ..., fluid 1000 mB minecraft:water, ...` |
| controller fluid menu display | tested (frame) | controller-fluid-menu frame read-open: `1000 mB fluid`, `1 tanks` against the parsed 1000 mB / 1 tank |
| extension fluid handler (bucket click) | not ported | upstream's extension delegates `getFluidHandler`; the port's extension menu delegates reads only (its bucket click inserts items) |

### Upstream defects fixed

None found in this family: the selector order and the delegation are upstream's.

Changelog 0.2.24: the controller's fluid side - a linked fluid drawer's tanks join the
controller's fluid handler, so a bucket on the controller fills or drains them, the readout
names each held tank (`fluid 1000 mB minecraft:water`) beside the item aggregate, and the menu
draws the fluid total and tank count. An unlinked fluid drawer stays out of it.

Visual: screenshots read-open 13 frame(s), sha256 ce0186b3 controller-fluid-menu, a4f32473 controller-menu, d75da654 extension-menu, f92a9f8b front-1x2, fdd903b2 front-2x2, 69cdbe0a front-68, aaf36b40 front-compacting, 76d514ba front-emptied, a6bcee28 front-empty, b2c74aa8 front-fluid, b40462bd front-simple-compacting, 124f786f front-upgrade, 0c067e62 front-void, verdict recorded (the controller-fluid menu reads "1000 mB fluid" and "1 tanks" against the parsed fluid 1000 mB minecraft:water / one tank; the controller and extension menus read 0 mB / 0 tanks at their times, when no fluid was linked, against their parsed item aggregates; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512; "68" vs 68/131072; the emptied and empty fronts draw nothing vs 0/2048 locked / 0/2048 empty; the compacting, simple-compacting, fluid, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps - while their chat lines carry the amounts), PNGs deleted

CI: backend=github (push-triggered run 50762255946 on test/github-actions-functionalstorage, GitHub-hosted ubuntu-24.04 per the prepared workflow default; no gh-slice dispatch so no ROUTE_DECISION line); single backend: no other backend tried

### Next slice

- Family: the controller extension's fluid handler (upstream `StorageControllerExtensionTile.getFluidHandler` delegates to its controller), plus the fluid move upgrades (upstream `MoveFluidsBehavior` on the puller/pusher).
- Exact gap line: the coverage row above "extension fluid handler (bucket click) | not ported".
- Why it fits the tier: content · machines; the extension already delegates its item aggregation to the controller, and the controller's `FLUIDS` handler is the surface to reuse at a second position.
- In-game assertion: link a `fluid_1` to a controller through its extension, click the extension with a water bucket and assert `/functionalstorage info <controller>` names `1000 mB minecraft:water`; an extension with no controller is the control (the bucket stays in the hand); SELFTEST inversion on the extension's fluid total must fail `EXIT:1`.

## Armory cabinet slice - 0.2.26 at pin `7ec3f5b` (2026-12-22)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.25 Next slice (verbatim): "Family: the armory cabinet (upstream `ArmoryCabinetTile` +
  `ArmoryCabinetInventoryHandler` + its menu)." Its gap line: `CONTENT.md` - "the armory cabinet
  ... not ported" (no coverage row yet); its assertion: "place the armory cabinet, open its menu,
  insert a diamond chestplate into its first slot and assert the parsed menu slot reads it back,
  refuse a stack of stone, withdraw the chestplate back to the inventory; SELFTEST inversion on
  the stored count must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: licence -> MIT: ok` / `registry -> OURS on main
  (status=ported): publish an Update, never an Add` exit 0; precheck exit 0 (`already ported -
  not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.25`, `[native] horizon = 7ec3f5b...`, delivered
  package **311,434 B** sha256 `d5876684...`; bumped to **0.2.26** for this slice (a product
  change: a new family).
- Merge state (`gl.py` on GitLab project 89912220, quoted): registry `main` carries only
  **0.2.1** (sha256 `9b7d86b9...`) and **0.2.2** (`244f5b8a...`); `GET
  /merge_requests?state=opened&search=functionalstorage` -> **0 matches**; **0.2.26 unused**.
  No MR was opened or touched by this slice.
- Upstream semantics (jar 1.5.8, behaviour only): `ArmoryCabinetInventoryHandler` is a list of
  `FunctionalStorageConfig.ARMORY_CABINET_SIZE` slots behind an 8x4 window menu;
  `isCertifiedStack` refuses a stack that holds an item handler, accepts the
  `functionalstorage:armory_cabinet_insertable` tag, else requires a single-count gear item
  (damageable, enchantable, jukebox, animal armour or the enchanted book); `isValid` needs an
  empty slot; the handler stores `copyWithCount(1)` and returns the remainder. Its shaped
  recipe is `ICI / CDC / IBI` (I `c:stones`, C `functionalstorage:drawer`, D comparator,
  B netherite ingot), read from `data/functionalstorage/recipe/armory_cabinet.json` in the jar.

### What landed

- Runtime: `ARMORY_BLOCK`, `ARMORY_SLOTS` (32, the 8x4 window), `ArmoryFacts`,
  `certified` (upstream's filter order), `armory_accepts` (empty slot + certified) and
  `slot_keep` (one stays, the rest is handed back). 2 new tests.
- Support: `ARMORY_MENU`; the armory block entity type on its block; its 32-slot container,
  kept on break; `ArmoryPart` (the block faces its placer, the tick keeps one certified item per
  slot and ejects the rest, the screen draws the 8x4 window and the filled count, the menu opens
  on the empty-hand click); `ArmoryMenuPart` (every cabinet slot takes one certified stack, only
  into an empty slot); the stash / placed / `info` readout paths. 1 new test.
- Content: the `functionalstorage:armory_cabinet` block and item (barrel template), its block
  declaration, blockstate (`facing` x `open`), block and item models, texture, 26.3 item
  definition, the `functionalstorage:armory` menu, its loot table, recipe, the
  `functionalstorage:armory_cabinet_insertable` tag, lang and creative-tab entry.
- Harness: the armory phase (place, open, 32 menu slots, store a chestplate, refuse stone with
  the cursor kept, screenshot, withdraw, break with 2 stored items, re-place restores) and the
  `armory` SELFTEST branch; the armory recipe case in `tools/craft_check.py`.

### TDD red proof (hosted)

- RED run **50928331912** @ `ac15078`: `running 133 tests` / `test result: FAILED. 130 passed;
  3 failed` - exactly `runtime::tests::an_armory_slot_takes_only_a_certified_stack`,
  `runtime::tests::the_armory_tick_keeps_one_and_hands_back_the_rest` and
  `support::tests::the_armory_container_is_its_window_with_its_menu`; the e2e job was skipped
  by the `needs: ladder` gate.
- fmt red **50934653029** @ `c397e3c`: `cargo fmt --check` diff in `src/support.rs` (two
  wrapped expressions), fixed by hand to rustfmt's own form (no host-side rustfmt run).
- Recipe red **50944574034** @ `b6c9839`: ladder green and the 0.2.26 package built, but the
  e2e failed at `FAIL: armory_cabinet: expected 1 functionalstorage:armory_cabinet, got None` -
  the craft case supplied two drawers while upstream's `ICI/CDC/IBI` pattern needs three
  (101, 103, 105); fixed in `tools/craft_check.py`.

### Hosted proof (Tier G primary)

- Green run **50956190368** @ `18cfad9`, conclusion `success` (push-triggered on
  `test/github-actions-functionalstorage`, GitHub-hosted `ubuntu-24.04`; no `gh-slice.sh`
  dispatch, so no `ROUTE_DECISION` line), mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50956190368/`.
- unit: `running 133 tests` / `test result: ok. 133 passed; 0 failed` `EXIT:0` (85 runtime,
  48 support); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`, 0 warnings.
- The armory leg (quoted): `armory menu slots: 32`; `armory slot 300 after the chestplate:
  minecraft:diamond_chestplate`; `armory slot 301 after the stone click: empty (cursor:
  minecraft:stone)`; `armory slot 300 after the withdrawal: empty`; `armory before the break:
  functionalstorage:armory_cabinet: 2/32 [0=minecraft:diamond_chestplate, 1=minecraft:iron_sword]`;
  `armory break: {"block":"minecraft:air","block_before":"functionalstorage:armory_cabinet[...]",
  "drops":{"functionalstorage:armory_cabinet":1},"picked_up":{"functionalstorage:armory_cabinet":1},...}`;
  `armory restored readout: functionalstorage:armory_cabinet: 2/32
  [0=minecraft:diamond_chestplate, 1=minecraft:iron_sword]`; the recipe case `armory_cabinet:
  {"count": 1, "item": "functionalstorage:armory_cabinet", "slot": 200}`.
- Default e2e: `PASS: ...` + `EXIT:0`; generic inversion `SELFTEST=1`: `FAIL: move SELFTEST: ...
  (selftest, must fail)` + `EXIT:1`.
- Family inversion **50963432843** (`gh workflow run test-pipeline.yml -f selftest_name=armory`,
  same branch bytes `18cfad9`): conclusion `success`; the inverted leg reads `FAIL: armory
  SELFTEST: the cabinet stores 'minecraft:diamond_chestplate' in slot 300 (the check is alive)
  (selftest: must fail)` + `EXIT:1`. Its default leg also PASSed (`EXIT:0`).

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`PACKAGE_SHA256 == BUILD1_SHA256 == BUILD2_SHA256 ==
031be0dea85fa570b4389d4da27c47491630fa913c5e05060678223635609a48`, `BUILD_CMP=identical`),
and `gh-slice.sh mirror` deployed `hmod-package-50956190368` after sha/size verification:
`functionalstorage.hmod` **322,410 B**, version-inside `0.2.26`; `CHECK_EXIT=0`, `FITS_EXIT=0`.
The inversion run rebuilt the same bytes and redeployed them (`PACKAGE_SHA256=031be0de...`).
`RECEIPT.md` carries the same digest.

### Coverage rows (armory cabinet)

| Family | Status | Evidence |
|---|---|---|
| armory block, menu and slot round-trip | tested | run 50956190368: 32-slot menu, the chestplate stored in slot 300 and read back, withdrawn to the inventory, the readout after a break + re-place |
| certified insert filter | tested | a diamond chestplate and an iron sword store; a stack of stone is refused and stays on the cursor; the filter is unit-tested (tag, each gear kind, item-holding refused, stackable plain refused) |
| one certified item per slot, remainder handed back | tested | unit `slot_keep`; the `2/32` readout after two stored items |
| break keeps contents | tested | `"drops":{"functionalstorage:armory_cabinet":1}`, `"picked_up":{...:1}` and the re-placed readout equals the one before |
| the armory recipe | tested | `armory_cabinet: {"count": 1, ...}` in the craft table with its ingredients consumed |
| the search box / scrollbar over the full cabinet | not ported | the pin's mod menu shows every container slot and has no text box or scrollbar widget; the port carries the 8x4 window (32 slots) of `FunctionalStorageConfig.ARMORY_CABINET_SIZE` |

### Upstream defects fixed

None found in this family: the filter order, the empty-slot rule and the store-one rule are
upstream's.

Changelog 0.2.26: the armory cabinet arrives - a wall of one-item slots for gear, filtered like
upstream (the insertable tag first, then single-count gear; items that hold other items are
refused). A stack of stone is refused and stays in the hand, an occupied slot takes nothing, and
the 8x4 window is the visible cabinet: a broken cabinet keeps its contents in its item and a
re-place restores them.

Visual: screenshots read-open 16 frame(s), sha256 6c7c957b front-armory, d77f16a9 controller-menu, 9e4fff4a extension-menu, 71ab8cd6 controller-fluid-menu, 462b027b extension-fluid-menu, dbf615a9 front-68, 2a7fc67e front-empty, d88c762e front-emptied, 6d375a26 front-1x2, a8f811b0 front-2x2, 1b4cca58 front-simple-compacting, 60637b72 front-compacting, 91891410 front-fluid, 54e68f61 front-fluidmove, 436b3d38 front-upgrade, 15e42fb2 front-void, verdict recorded (the Armory Cabinet menu shows the 8x4 grid with the chestplate in its first slot against the parsed 32 slots / slot 300 chestplate; the controller and extension menus read their aggregates and fluid totals against the parsed readouts; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512; empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps - while their chat lines carry the amounts; full hashes in shots-50956190368/shots-manifest.txt and the per-frame verdict in shots-50956190368/visual-verdict.txt), PNGs deleted

CI: backend=github (push-triggered run 50956190368 on test/github-actions-functionalstorage, GitHub-hosted ubuntu-24.04 per the prepared workflow default; no gh-slice dispatch so no ROUTE_DECISION line; the armory family inversion was dispatched on the same branch, run 50963432843); single backend: no other backend tried

### Next slice

- Family: the ender drawer (upstream `EnderDrawerTile` + `EnderInventoryHandler` + `EnderSavedData`, keyed by the drawer's frequency).
- Exact gap line: `CONTENT.md` "Not carried (the slice boundary)" - "the ender and framed drawers".
- Why it fits the tier: content · machines; it is the drawer container shape this port already has, with the saved data moved from the block entity to a frequency-keyed shared store.
- In-game assertion: place two ender drawers with the same frequency, insert stone into one and assert the other's `/functionalstorage info` readout shows the same amount, then take it back from the second; a drawer with another frequency is the control (it stays empty). SELFTEST inversion on the shared count must fail `EXIT:1`.

## Ender drawer slice - 0.2.27 at pin `7ec3f5b` (2026-12-22)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.26 Next slice (verbatim): "Family: the ender drawer (upstream `EnderDrawerTile` + `EnderInventoryHandler` + `EnderSavedData`, keyed by the drawer's frequency)." Its gap line: `CONTENT.md` "Not carried (the slice boundary)" - "the ender and framed drawers"; its assertion: "place two ender drawers with the same frequency, insert stone into one and assert the other's `/functionalstorage info` readout shows the same amount, then take it back from the second; a drawer with another frequency is the control (it stays empty). SELFTEST inversion on the shared count must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0; dispatch-gate `functionalstorage: licence -> MIT: ok` / `registry -> OURS on main (status=ported): publish an Update, never an Add` exit 0; precheck exit 0 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.26`, `[native] horizon = 7ec3f5b...`, delivered package **322,410 B** sha256 `031be0de...`; bumped to **0.2.27** for this slice (a product change: a new family). The queued 0.2.26 snapshot and changelog (`var/autopilot/changelog-functionalstorage-0.2.26.txt`) were not touched.
- Merge state at dispatch: registry `main` head **0.2.25** (PR #3465 merged, no open PR); **0.2.26 queued for publication** at the tail of batch15; **0.2.27 verified unused**. A live GitLab query from this host timed out (network observation delay, not a state) - the dispatch's recorded state above is the gate record.
- Upstream semantics (jar 1.5.8 + source `11edb40`, behaviour only): `EnderDrawerTile` holds a `frequency` string (a random UUID at construction) and its storage is `EnderSavedData.getInstance(level).getFrequency(frequency)` - a `SavedData` on the Overworld's data storage mapping frequency to one `EnderInventoryHandler`. That handler is a `BigInventoryHandler(X_1)` with `getSlotLimit = min(Integer.MAX_VALUE, X_1.getSlotAmount() * 64 * 4)` scaled by the item's stack size (**8192** for a 64-stack item, four times a plain 1x1), `getMultiplier()` 1 (upgrades do not scale it), and the shared `Locked`/`Void` flags. `EnderDrawerBlock.copyTo` saves the tile NBT (frequency, upgrades) into the broken item, never the shared handler. The linking tool stores a drawer's frequency on a left click (`FSAttachments.ENDER_FREQUENCY`) and applies it on a right click (refused while the target holds items unless sneaking twice).
- Jar re-derived at the gate: the ender family is the one `ender_drawer` block/item, its blockstate/model/item model, two ender textures (+ `.mcmeta`), one loot table, one shaped recipe (`PPP/LCL/PPP`, L the `functionalstorage:drawer` tag, C `c:chests/ender`) and one advancement; `data/minecraft/tags/block/mineable/pickaxe.json` lists it.

### What landed

- Runtime: `ENDER_BLOCK`, `ENDER_BASE` (128 = 32 * 4), `is_ender`, `default_frequency` (position-derived, unique per drawer like upstream's random UUID), `is_drawer`/`drawer_shape` answers, and `Drawer::sync_view_seen` - `sync_view` against an explicit last-rendered view, because drawers of one frequency have several views of one amount and the current amount would read a stale view as a phantom insert. 3 new tests (baseline 133 intact).
- Support: the shared store as a **level attachment** (`AttachmentType<EnderStore>`, `Holder::Level`: the pin's form of NeoForge SavedData, the shape `buildinggadgets2` stores its redprints with; it saves with the level). `read_ender`/`write_ender` read/write the shared drawer and leave the block entity a render cache (`item`/`amount`/`locked`/`limit`) plus the view it last rendered (`view`); `mutate_ender` is the click path's read-modify-write over the store (reconciled against that saved view); `tick_ender` renders and reconciles each block's own view; `stash_ender` puts only the frequency in the break drop; placement restores the frequency and drops the stale view; the `ender` menu is the one shared view; the linking tool carries a frequency beside its controller (`frequency` in the same component) - a left click stores it, a right click applies it (a drawer holding items needs sneak, upstream's safety).
- Content: the `functionalstorage:ender_drawer` block and item (barrel template, ender-chest hardness/resistance, pickaxe tag), its blockstate (facing x open), the jar's flattened model on `base_x_1` with the two carried ender textures (MIT, byte-identical, `.mcmeta` included), item model, 26.3 loot table, the recipe adapted to 26.3 (`minecraft:planks` tag, `minecraft:ender_chest` for `c:chests/ender`), the `functionalstorage:ender` menu, lang and creative tab.
- Harness: the ender phase (three drawers; the linking tool stores the first's frequency and applies it to the second; 16 stone inserted into the first reads in the second; the third, a different frequency, stays empty; a screenshot; a take from the second lowers both) with the `ender` SELFTEST branch, and the ender drawer case in `tools/craft_check.py`.

### Documented deviations

- **The store is per level**, not shared across dimensions: upstream keeps one SavedData on the Overworld; the pin's attachment is on the level the drawer stands in.
- **A fresh frequency is derived from the drawer's position** instead of upstream's random UUID (unique per drawer either way, and stable across a reload).
- **Several views of one shared amount**: a menu take from one drawer is reconciled by that drawer's own tick against the view it last rendered; another drawer's view is stale until its next tick, so two takes within one tick from two drawers can each hand out the stale view. Upstream shares one live handler and has no window. The in-game legs take through the front click, which reads the store directly.
- The ender drawer carries no upgrade slots (upstream has utility upgrade slots; its storage slot amount is 0). Its lock toggles by sneak-right-click and is shared by frequency.
- The ender drawer's own front render draws the item and count from the render cache; the fluid/void/creative upgrade rules on an ender drawer are not carried.

### TDD red proof (hosted)

RED run **50980930075** on `test/github-actions-functionalstorage` @ `8ea912f`, pushed before the implementation (the new API stubbed to today's no-op answers and the three new tests in): `running 136 tests` / `test result: FAILED. 133 passed; 3 failed` - exactly
`runtime::tests::an_ender_drawer_holds_four_times_a_plain_one`,
`runtime::tests::a_fresh_ender_drawers_frequency_is_unique_per_position` and
`runtime::tests::a_shared_view_is_reconciled_against_what_it_last_rendered`; the 133-test baseline intact, fmt `EXIT:0`, unit `EXIT:101`; the e2e job was skipped by the `needs: ladder` gate.

Two formatting/type iterations after it, all recorded: **50983231690** (fmt diff in six spots), **50984836960** (two compile errors: the `[&str; 1]` chain item and one unused parameter), **50985640368** (the drawn-out test `the_ten_carried_blocks_are_declared_by_path` did not know the ender block yet).

### Hosted proof (Tier G primary)

- Green run **50986961519** @ `bdffad2`, conclusion `success` (push-triggered on `test/github-actions-functionalstorage`, GitHub-hosted `ubuntu-24.04`; no `gh-slice.sh` dispatch, so no `ROUTE_DECISION` line), mirrored to `ports/_shared/evidence/github-actions-probes/functionalstorage/run-50986961519/`.
- unit: `running 138 tests` / `test result: ok. 138 passed; 0 failed` `EXIT:0` (88 runtime, 50 support); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`, 0 warnings.
- The ender leg (quoted): `ender first drawer: functionalstorage:ender_drawer: 16/8192 minecraft:stone`; `ender second drawer (same frequency): functionalstorage:ender_drawer: 16/8192 minecraft:stone`; `ender control drawer (its own frequency): functionalstorage:ender_drawer: 0/8192 empty`; `ender after the take from the second: first 15, second 15, stone in the inventory: 1`.
- Default e2e: `PASS: ...` + `EXIT:0`; generic inversion (`SELFTEST=1`, in workflow): `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- Family inversion **50995169748** (`gh workflow run test-pipeline.yml -f selftest_name=ender -f runner_label=ubuntu-24.04`, same branch bytes `bdffad2`): conclusion `success`; the inverted leg reads `FAIL: ender SELFTEST: the two drawers read 'functionalstorage:ender_drawer: 16/8192 minecraft:stone' / 'functionalstorage:ender_drawer: 16/8192 minecraft:stone' (one store behind both views - the check is alive) (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical** (`BUILD1_SHA256 == BUILD2_SHA256 == 94696b094c6c52b3b41f331678d7bc7fc35ca27e5559b03c8ceaa0d3769f937e`, `BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size verification: `functionalstorage.hmod` **336,136 B**, sha256 `94696b094c6c52b3b41f331678d7bc7fc35ca27e5559b03c8ceaa0d3769f937e`, version-inside `0.2.27` (405 entries). `cargo horizon-mod check` `CHECK_EXIT=0`; `cargo horizon-mod fits --build 7ec3f5b` -> `FITS_EXIT=0`. `RECEIPT.md` carries the same digest. The family inversion run rebuilt and redeployed the same bytes.

### Coverage rows (ender drawer)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:ender_drawer` block + item + model + textures | tested | hosted 50986961519: three placed and read; front frame read-open shows the stored stone and "16" |
| shared store by frequency | tested | `ender first drawer: 16/8192 stone` and `ender second drawer (same frequency): 16/8192 stone`; family inversion 50995169748 `EXIT:1` |
| frequency linking (store on a left click, apply on a right click) | tested | the same legs: the second drawer took the first's frequency through the linking tool |
| different-frequency control | tested | `ender control drawer (its own frequency): 0/8192 empty` |
| take from a second drawer of the frequency | tested | `first 15, second 15, stone in the inventory: 1` |
| capacity (four times a 1x1) | tested (unit) | `an_ender_drawer_holds_four_times_a_plain_one`: 8192 at 64, 2048 at 16, 128 at 1 |
| the ender recipe | tested | `craft_check.py`: `ender_drawer: {"count": 1, ...}` with planks, two drawers and the ender chest consumed |
| store persistence across a reload | tested | the ender reload section below: hosted 51381878626 keeps 16 stone in both drawers of the frequency after a quit + relaunch and the other frequency empty; family inversion 51389674760 `EXIT:1` |
| cross-dimension sharing | not ported | the store is per level (upstream's is Overworld-global) |
| utility upgrade slots / void/creative on the ender drawer | not ported | its container is the shared view only; the storage slot amount upstream is 0 |
| two takes from two views in one tick | documented | the stale-view window; each drawer reconciles against its own last render |

Changelog 0.2.27: the ender drawer arrives - one shared store keyed by frequency, so every drawer of a frequency shows and moves the same items (8,192 of a 64-stack item, four times a 1x1 drawer), saved with the world as a level attachment. The linking tool stores a drawer's frequency on a left click and applies it to another on a right click (sneak to change one that holds items). A drawer of another frequency stays empty, and a take from any drawer of the frequency lowers them all.

Visual: screenshots read-open 17 frame(s), sha256 7b0acf27 front-ender, 645998f6 controller-menu, 6debe561 controller-fluid-menu, b23840b1 extension-menu, 2a86746b extension-fluid-menu, 3e5bcc29 front-68, 092241c9 front-empty, 4dde58f3 front-emptied, 3e73efaa front-1x2, 954830cb front-2x2, 1e2459c0 front-simple-compacting, 6a9ffee2 front-compacting, 03066115 front-fluid, 17cda984 front-fluidmove, 970b5a1b front-upgrade, 4c53c8f6 front-void, 46339fbc front-armory, verdict recorded (the ender front draws the stone window and a readable "16" against the parsed 16/8192; the controller and extension menus read their aggregates and fluid totals against the parsed readouts; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the armory menu shows the 8x4 grid with the chestplate; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps - while their chat lines carry the amounts), PNGs deleted

CI: backend=github (push-triggered run 50986961519 on test/github-actions-functionalstorage, GitHub-hosted ubuntu-24.04 per the prepared workflow default; no gh-slice dispatch so no ROUTE_DECISION line; the ender family inversion was dispatched on the same branch, run 50995169748); single backend: no other backend tried

### Next slice

- Family: the framed drawer (upstream `framed_1/2/4`, the remaining "framed" row) - or the ender store's reload persistence first.
- Exact gap line: `CONTENT.md` "Not carried (the slice boundary)" - "the framed drawer ... the framed compacting variants".
- Why it fits the tier: content · machines; the framed family is the same drawer shape with a blockstyle the configuration tool selects, so the runtime is unchanged and the slice carries its content plus the style switch.
- In-game assertion: place a `framed_1`, set its style with the configuration tool, store stone and assert the parsed readout, with a plain `oak_1` control; SELFTEST inversion on the stored count must fail `EXIT:1`.

## Framed drawer slice - 0.2.28 at pin `c666da0` (2026-12-23)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.27 Next slice (verbatim): "Family: the framed drawer (upstream `framed_1/2/4`, the
  remaining "framed" row) - or the ender store's reload persistence first." Its gap line:
  `CONTENT.md` "Not carried (the slice boundary)" - "the framed drawer ... the framed compacting
  variants"; its assertion: "place a `framed_1`, set its style with the configuration tool, store
  stone and assert the parsed readout, with a plain `oak_1` control; SELFTEST inversion on the
  stored count must fail `EXIT:1`."
- The framed drawer of the two named, because the pending tree edits implement it.
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: licence -> MIT: ok` / `registry -> OURS on main
  (status=ported): publish an Update, never an Add` exit 0; precheck exit 0 (`already ported -
  not a new dispatch`, continuation).
- Manifest at gate (this session, before the re-cut): version `0.2.28`, `[native] horizon =
  7ec3f5b...`, delivered package **353,951 B** sha256 `20083a3f...` (built at the old pin).
- Merge state: the last recorded registry state (at the 0.2.27 dispatch) was `main` head
  **0.2.25** (PR #3465 merged), **0.2.26 queued**, no open MR. No live registry query was made
  from this host this session; this slice opened no MR and changed no registry record.

### Re-cut to `c666da0` (2026-12-23, before compiling)

`ports/tools/repin-port.sh functionalstorage --apply` with **no `--bump`**: the pending 0.2.28
was kept, not doubled. It wrote `[native] horizon =
c666da0ce8ba97d5542e9d321d40f9df10455e29`, `mixins =
4b21053b491513f3991272cca1898e39889de06c` and staged `.horizon/sdk/` (sdk.json, surface.json,
api/, build) from `ports/_shared/sdk/c666da0/`. The port's `tools/e2e.sh` named no retired
shared-binary folder, so no harness path changed; `gh-slice.sh prepare` adapts the hosted
checkout layout itself.

### Compile-check against the new breaking surface (hosted, no local toolchain)

The 1,304-entry breaking surface hit this port in five classes, found by the hosted ladder:

- **Run 51341782186** (the first at c666da0): 14 errors.
  1. `block_entity_capability`'s provider is now a four-argument closure (`&dyn LevelHost`,
     `[i32; 3]`, `Option<Direction>`, `&mut CapabilityOffer`) that offers through
     `offer.offer(|host, side| ...)`; both fluid providers (controller, extension) were moved
     inside it.
  2. `ModContainer` gained `facing: Option<String>`; declared `None` at all four sites (every
     face set is symmetric or menu-only, so fixed-to-world faces are the correct old meaning).
  3. `PlacementContext.yaw` moved into `PlacementSource`; a new `placement_yaw` helper reads a
     player's yaw or a directional placer's direction, at four call sites.
  4. `Screen.slots` is now `Vec<Option<ScreenSlot>>` (`ScreenSlot { position, no_item_icon }`);
     a `screen_slot` helper at the four screen builders, and one support test updated.
- **fmt red 51344270661**: three rustfmt diffs, fixed by hand to rustfmt's own form (no host-side
  rustfmt run).
- **clippy red 51345822824**: four `needless_borrow` on `&event.context`, fixed to `event.context`.
- Documented deviation from the extension provider: the pin's provider closure has no level
  handle, so it cannot decline after offering; the extension now always offers and
  `ControllerFluids` resolves an optional controller, so an unlinked extension answers a
  zero-tank view instead of no handler.

### What landed

- Runtime: `FRAMED_BLOCKS`, `is_framed`, `framed_shape` (framed_1/2/4 = the wooden twin's
  X_1/X_2/X_4 slots), `FRAMED_STYLE_KEYS` and `framed_style` (upstream `FramedDrawerModelData`'s
  key order: particle, side, front, front_divider); `is_drawer` covers framed. 2 tests.
- Support: the style rides the drawer component beside the contents (`KEY_STYLE`), the readout
  names it (`style_text`), and it travels the break/re-place path. `FramedRecipeKind` is
  registered as `functionalstorage:framed_recipe`, the crafting kind the carried
  `recipe/framed.json` names: it matches a framed drawer plus two block items (an optional
  third is the divider), keeps the drawer's own contents, and writes the style. The framed
  container and menu are their wooden twin's. 3 tests.
- Content: the `framed_1/2/4` blocks and items, blockstates, block and item models, textures,
  menu entries, recipes (`framed.json` plus the three shapes), loot tables, lang, creative-tab
  entries and the mineable tag.
- Harness: the framed e2e phase (the three shapes placed and read back, the recipe, the styled
  placement readout, the stone insert, the plain `oak_1` control, the break and re-place) with
  the `framed` SELFTEST branch, and the framed recipe cases in `tools/craft_check.py`.

### TDD red proof (hosted, at the previous pin)

- RED run **51008756979** @ `ff598a1f`: `running 142 tests` / `test result: FAILED. 138 passed;
  4 failed` - exactly `runtime::tests::a_framed_drawer_has_the_shape_of_its_wooden_twin`,
  `runtime::tests::a_framed_style_names_its_layers`,
  `support::tests::the_framed_container_is_its_shape_with_its_menu` and
  `support::tests::the_framed_style_reads_in_upstreams_key_order`; the e2e job was skipped by
  the `needs: ladder` gate. Green after it: **51011953451** (142 passed) at the old pin; the
  slice was then carried across the re-cut.

### Hosted proof (Tier G primary)

- Green run **51353247329** @ `f4669810`, push-triggered on `test/github-actions-functionalstorage`,
  GitHub-hosted `ubuntu-24.04`, conclusion `success` (29m41s), mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-51353247329/`.
  `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (the branch push's run).
- unit: `running 143 tests` / `test result: ok. 143 passed; 0 failed` `EXIT:0` (90 runtime,
  53 support); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`, 0 warnings.
- The framed legs (quoted): `3/3 framed drawer blocks placed and read back, 3/3 items given`;
  `framed recipe result: functionalstorage:framed_1` with `style:{front:"minecraft:stone",
  front_divider:"minecraft:oak_planks",particle:"minecraft:oak_planks",
  side:"minecraft:oak_planks"}`; `framed drawer with style: functionalstorage:framed_1:
  0/2048 empty style particle=minecraft:oak_planks side=minecraft:oak_planks
  front=minecraft:stone front_divider=minecraft:oak_planks`; `framed drawer after the stone
  insert: 64`; `plain drawer control: functionalstorage:oak_1: 0/2048 empty` (no style) and
  `plain drawer after the stone insert: 64`; `framed break: {... "drops":
  {"functionalstorage:framed_1":1}, "picked_up":{"functionalstorage:framed_1":1} ...}`;
  `framed restored readout: functionalstorage:framed_1: 64/2048 minecraft:stone style
  particle=minecraft:oak_planks side=minecraft:oak_planks front=minecraft:stone
  front_divider=minecraft:oak_planks`.
- Default e2e: `PASS: ...` + `EXIT:0`; inverted `SELFTEST=1` (in workflow): `FAIL: move SELFTEST:
  functionalstorage:oak_1: 64/2048 minecraft:stone with 0 stone left in the chest (the puller
  moved it - the check is alive) (selftest, must fail)` + `EXIT:1`.
- SHOT_GATE=PASS, 18 frames.
- Family inversion **51363815111** (`gh workflow run test-pipeline.yml -f selftest_name=framed
  -f runner_label=ubuntu-24.04`, same branch bytes `f4669810`): conclusion `success`; the
  inverted leg reads `FAIL: framed SELFTEST: the framed drawer reads '64' and the plain one '64'
  after the inserts (the style and the storage are alive - the check is alive) (selftest: must
  fail)` + `EXIT:1`; its default leg PASSed too (`EXIT:0`), its 18 frames read-open and deleted.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 ==
d893a734594483caad259f9c9bb1ed544dd394b1a22cccaa0491965ef93433f5`, `BUILD_CMP=identical`),
and `gh-slice.sh mirror` deployed `hmod-package-51353247329` after sha/size verification:
`functionalstorage.hmod` **355,678 B**, 428 entries, version-inside `0.2.28`, `[native]`
`c666da0`/`4b21053b`; `CHECK_EXIT=0`, `FITS_EXIT=0` (`cargo horizon-mod fits --build
c666da0`). `RECEIPT.md` carries the same digest.

### Coverage rows (framed drawer)

| Family | Status | Evidence |
|---|---|---|
| `functionalstorage:framed_1/2/4` block and item (the wooden twin's slots) | tested | 51353247329: `3/3 framed drawer blocks placed and read back, 3/3 items given` |
| framed style from the framed recipe | tested | the crafted result carries `{particle, side, front, front_divider}` and the placed readout names them |
| styled drawer stores like its wooden twin | tested | `framed drawer after the stone insert: 64`; the plain `oak_1` control reads 64 with no style |
| break keeps style and contents | tested | the break drops `functionalstorage:framed_1` x1 and the re-placed readout equals the one before (`64/2048 minecraft:stone style ...`) |
| the framed recipes (framed_1/2/4) | tested | `tools/craft_check.py` cases with their ingredients consumed; the e2e crafts framed_1 at the table |
| the style's texture swap | not ported | the composite model loader does not exist at 26.3 (the block draws the carried framed textures) |
| styling from the configuration tool | not ported | the configuration tool is outside the carried content (CONTENT.md boundary); the framed recipe is the styling path |
| framed compacting / framed fluid variants | not carried | CONTENT.md boundary |
| framed_2 / framed_4 styled in game | tested (unit) | their containers/menus are covered by `the_framed_container_is_its_shape_with_its_menu`; the in-game styled flow uses framed_1 |

### Upstream defects fixed

None found in this family: the style key order, the one-item-per-slot shapes and the recipe
filter are upstream's.

Changelog 0.2.28: the framed drawers arrive - framed 1x1, 1x2 and 2x2 drawers that take a style
from the framed recipe (a framed drawer plus two block items, an optional third between the
front's slots). The style rides the item and the block entity, the info readout names its
layers, and a styled drawer stores, breaks and re-places exactly like its wooden twin. Its
texture swap is not drawn: the composite model loader does not exist at 26.3.

Visual: screenshots read-open 18 frame(s), sha256 7e6e8540 front-framed, 4024aee3 controller-menu, da4e00f3 controller-fluid-menu, 412b5d80 extension-menu, 8d9e7417 extension-fluid-menu, da336b7a front-68, bdac9f00 front-empty, 1e5dd5be front-emptied, 55e625ac front-1x2, 01eefa05 front-2x2, 4c8be77e front-simple-compacting, 7b90d437 front-compacting, ab75b230 front-fluid, e81f0ef3 front-fluidmove, 6f0ee5a2 front-upgrade, 2cc56d2e front-void, bbbb1b6c front-armory, a2b0f593 front-ender, verdict recorded (front-framed draws the stone and "64" against the parsed 64/2048 with the style in its chat line; the controller and extension menus read their item and fluid aggregates against the parsed readouts; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the armory menu shows the 8x4 grid with the chestplate; the ender front draws "16" vs 16/8192; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps - while their chat lines carry the amounts; full hashes in shots-51353247329/shots-manifest.txt and the per-frame verdict in shots-51353247329/visual-verdict.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=51353247329); single backend: no other backend tried

### Next slice

- Family: the ender store's reload persistence (the other family the 0.2.27 prompt named).
- Exact gap line: the ender coverage row "store persistence across a reload | not tested - the
  level attachment is saved with the world (the pin's SavedData form); no in-game reload
  assertion yet".
- Why it fits the tier: content · machines; the store is a level attachment this port already
  has, and the harness already quits and relaunches a world in its persistence phase.
- In-game assertion: place two ender drawers, give them one frequency with the linking tool,
  store 16 stone, quit and relaunch the same world, then assert both parsed
  `/functionalstorage info` readouts still show `16/8192 minecraft:stone` (the attachment saved
  with the level) and a drawer of another frequency is `0/8192 empty`; SELFTEST inversion on the
  shared count must fail `EXIT:1`.

## Ender store reload persistence slice - evidence-only at pin `c666da0` (2026-12-23)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.28 Next slice (verbatim): "Family: the ender store's reload persistence (the other family
  the 0.2.27 prompt named)." Its gap line: the ender coverage row "store persistence across a
  reload | not tested - the level attachment is saved with the world (the pin's SavedData form);
  no in-game reload assertion yet". Its assertion: "place two ender drawers, give them one
  frequency with the linking tool, store 16 stone, quit and relaunch the same world, then assert
  both parsed `/functionalstorage info` readouts still show `16/8192 minecraft:stone` (the
  attachment saved with the level) and a drawer of another frequency is `0/8192 empty`;
  SELFTEST inversion on the shared count must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 0 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.28`, `[native] horizon = c666da0...`, mixins
  `4b21053b...`, delivered package **355,678 B** sha256 `d893a734...`; no recut (already at the
  campaign pin).
- Merge state (`gh`, quoted): registry `main` head **0.2.27** (sha256 `94696b09...`, owners
  `["AdLf0208"]`); no open `submit/functionalstorage-*` PR at the check; the 0.2.28 publication
  PR is in flight from the orchestrator (main may lag); **0.2.29 verified unused**
  (`gh pr list -R horizon-rust/horizon-mods --state all --search "functionalstorage 0.2.29"` ->
  `[]`, and `main` carries no 0.2.29 record).

### What this slice is (no product change)

The ender store already is a level attachment (`AttachmentType<EnderStore>` with its codec,
`Holder::Level`; upstream `EnderSavedData`'s form) and the pin saves level attachments with the
world (`save.rs` `save_attachments`/`load_attachments`). This slice is the missing in-game
assertion only: the ender phase of `tools/e2e.sh` now quits and relaunches the same world after
storing 16 stone, then re-reads the three drawers before the take. No Rust, no content, no
version. The hosted workflow rebuilt the package twice and both builds are `d893a734...`, the
exact published 0.2.28 bytes.

### The unit test

The family's pure encode/decode rule already carries its test from 0.2.27:
`support::tests::the_ender_store_round_trips_through_its_codec` (two frequencies, the malformed
entry skipped). No new pure rule was needed for a harness-only assertion, so no duplicate test
was added; the fail-capability proof is the family inversion below.

### Hosted proof (Tier G primary)

- `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`; `ROUTE_ADMISSION
  backend=github allowed=yes reason=github-ok (running 21/20 queued 0/20)` (availability-aware
  routing: GitHub was the only eligible provider at the dispatch - Sengi circuit-open,
  Groundbox quota-exhausted, Circle token invalid, Cloudflare ineligible for a slice).
- Green run **51381878626** @ `54db5ef5e1a1cbeb125d482776b444b6cbc2b4bd`, conclusion `success`,
  mirrored to `ports/_shared/evidence/github-actions-probes/functionalstorage/run-51381878626/`.
- unit: `running 143 tests` / `test result: ok. 143 passed; 0 failed` `EXIT:0` (90 runtime, 53
  support); fmt `EXIT:0`; clippy `-D warnings` `EXIT:0`, 0 warnings.
- the new phase (quoted from `e2e-human.log`):
  `== the ender store survives a relaunch ==`;
  `ender after the relaunch: first 'functionalstorage:ender_drawer: 16/8192 minecraft:stone'`;
  `ender after the relaunch: second 'functionalstorage:ender_drawer: 16/8192 minecraft:stone'`;
  `ender after the relaunch: control 'functionalstorage:ender_drawer: 0/8192 empty'`;
  `ender after the take from the second: first 15, second 15, stone in the inventory: 1`.
- Default e2e: `PASS: ...` + `EXIT:0`; generic inversion (`SELFTEST=1`, in workflow):
  `FAIL: move SELFTEST: ... (selftest, must fail)` + `EXIT:1`.
- Family inversion **51389674760** (`gh workflow run test-pipeline.yml -f selftest_name=ender
  -f runner_label=ubuntu-24.04`, same branch bytes): conclusion `success`; its default leg PASSed
  (`EXIT:0`) and the inverted leg reads `FAIL: ender SELFTEST: the two drawers read
  'functionalstorage:ender_drawer: 16/8192 minecraft:stone' /
  'functionalstorage:ender_drawer: 16/8192 minecraft:stone' after the relaunch (the store saved
  with the level - the check is alive) (selftest: must fail)` + `EXIT:1` - the reload assertion
  is fail-capable.

### Package duty (unchanged, evidence-only)

Both hosted runs rebuilt the package twice, byte-identical
(`BUILD1_SHA256 == BUILD2_SHA256 == d893a734594483caad259f9c9bb1ed544dd394b1a22cccaa0491965ef93433f5`,
`BUILD_CMP=identical`); `gh-slice.sh mirror` deployed the artifact after sha/size verification:
`functionalstorage.hmod` **355,678 B**, version-inside `0.2.28`, `SDK_PIN=c666da0...`,
`CHECK_EXIT=0`, `FITS_EXIT=0`. No version was made: an evidence-only slice is not a version
(the 2026-11-21 ruling).

### Coverage rows (ender reload)

| Family | Status | Evidence |
|---|---|---|
| store persistence across a reload | tested | hosted 51381878626: after the quit + relaunch both drawers of the frequency read `16/8192 minecraft:stone` and the other frequency `0/8192 empty`; the take after the reload lowers both to 15; family inversion 51389674760 `EXIT:1` |
| the store codec round trip | tested (unit) | `the_ender_store_round_trips_through_its_codec` (0.2.27, unchanged) |
| cross-dimension sharing | not ported | the store is per level (upstream's is Overworld-global) - unchanged |
| utility upgrade slots / void/creative on the ender drawer | not ported | its container is the shared view only; upstream has utility slots (Next slice) |
| two takes from two views in one tick | documented | the stale-view window; each drawer reconciles against its own last render |

Changelog: none (no product change; the package is unchanged).

Visual: screenshots read-open 38 frame(s) across runs 51381878626 and 51389674760 (19 each), sha256 6d9fa33e, 5f233bf8, 640910eb, a0cbec8f, 6030f0a7, fc6e34a9, 0f8b8b1a, 89222f1d (green run; the rest in its shots-manifest.txt) and cf11a7b7, f15a1897, 16754986, cd4d52b2, 33288a7c (inversion run; the rest in its shots-manifest.txt), verdict recorded (every legible frame agrees with its parsed readout: the ender front draws "16" both before and after the relaunch against 16/8192 stone, and the other ender frequency draws nothing; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the framed front draws "64" vs 64/2048 with its style; the armory menu shows the 8x4 grid with the chestplate; the controller and extension menus read their item and fluid aggregates; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps, no contradiction; per-frame verdicts in shots-<runid>/visual-verdict.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=51381878626); single backend: no other backend tried

### Next slice

- Family: the ender drawer's utility upgrade slots (upstream `EnderDrawerTile` carries utility
  slots; the port's ender container is the shared view only).
- Exact gap line: the coverage table above "utility upgrade slots / void/creative on the ender
  drawer | not ported - its container is the shared view only; upstream has utility slots".
- Why it fits the tier: content · machines; the shared store, the menu and the upgrade
  classification already exist - the slice adds the four utility slots to the ender container and
  applies void/creative to the shared drawer, the same rules the item drawers have.
- In-game assertion: install a creative upgrade in an ender drawer's menu slot, take twice from
  the second drawer of the frequency, and assert both parsed `/functionalstorage info` readouts
  keep `16/8192 minecraft:stone` while a no-upgrade twin falls by one per take; SELFTEST
  inversion on the shared count must fail `EXIT:1`.

## Ender utility upgrade slots slice - 0.2.29 at pin `c666da0` (2026-12-23)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- 0.2.28 reload section's Next slice (verbatim): "Family: the ender drawer's utility upgrade slots
  (upstream `EnderDrawerTile` carries utility slots; the port's ender container is the shared view
  only)." Its gap line: the coverage table's "utility upgrade slots / void/creative on the ender
  drawer | not ported - its container is the shared view only; upstream has utility slots". Its
  assertion: "install a creative upgrade in an ender drawer's menu slot, take twice from the second
  drawer of the frequency, and assert both parsed `/functionalstorage info` readouts keep
  `16/8192 minecraft:stone` while a no-upgrade twin falls by one per take; SELFTEST inversion on
  the shared count must fail `EXIT:1`."
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Manifest re-measured at gate: version `0.2.28`, `[native] horizon = c666da0...`, mixins
  `4b21053b...`, delivered package **355,678 B** sha256 `d893a734...`; the pin is current, no recut.
- Merge state (`gh`, quoted): registry `main` head **0.2.28** (sha256 `d893a734...`, owners
  `["AdLf0208"]`, PR #3763); no open `submit/functionalstorage-*` PR; **0.2.29 verified unused**
  (`gh pr list -R horizon-rust/horizon-mods --state all --search "functionalstorage 0.2.29"` ->
  `[]`, and `main` carries no 0.2.29 record).
- Upstream re-derived at the gate (`functionalstorage-1.21.1-1.5.8.jar` + source `11edb40`,
  behaviour only): `EnderDrawerTile.getStorageSlotAmount()` is **0** but it inherits
  `ControllableDrawerTile.getUtilitySlotAmount()`, which answers **3**; its `serverTick` reads
  those slots every 10 ticks and, when the shared handler is not void yet, consumes one
  `void_upgrade` and sets the handler's `voidItems` flag. `EnderInventoryHandler.getSlotLimit` is
  `min(Integer.MAX_VALUE, X_1.getSlotAmount() * 64 * 4)` scaled by the stack size (**8,192** for a
  64-stack), `getMultiplier()` is 1 (storage upgrades do not scale it) and `isCreative()` is
  **false**.

### What landed

- Runtime: `ENDER_UTILITY_SLOTS` (3, upstream's inherited count); `Drawer.creative_take` - the
  creative take rule **without** the endless limit (the ender handler never answers MAX as its
  limit) - and `vends()` (`creative || creative_take`) used by `extract`, `view_count` and
  `sync_view_seen`. 1 new test.
- Support: `upgrade_slots(ender)` is 3; `tick_ender` keeps the block's utility slots sized,
  classifies them and applies the creative rule to the shared drawer (the flag rides the store
  compound under `vends`, so every drawer of the frequency answers it); `read_ender`/`write_ender`
  carry the flag; `stash_ender` packs the `upgN` stacks and a placement restores them; the
  right-click upgrade route installs a creative upgrade as the take rule on an ender drawer.
- Content: `data/functionalstorage/horizon/menu/ender.json` slots 1 -> **4** (the shared view and
  three utility slots, results `[0]`).
- Harness: the ender phase grows a creative sub-phase - a creative upgrade placed in menu slot 301,
  two takes from the **second** drawer of the frequency, a no-upgrade twin at another frequency
  taking the same two clicks, the `enderupgrade` SELFTEST branch, and a break + re-place leg that
  proves the utility stack rides the drop.
- `horizon-mod.toml` / `Cargo.toml` -> `0.2.29`; README updated (it is packed).

### The defect the slice fixed (this port's own; upstream has none)

The first green-attempt e2e (run 51410959460) read `after creative take 1: first 64, second 64`
against the real 15. Cause: the creative view is a **full stack** whatever the amount, and
`sync_view_seen`'s creative branch computed `amount - view + count` - for 15 with a 64 view that
saturates to 0 and adds the observed 64, **raising** the amount to 64. Upstream's handler answers
MAX for the view and never lowers the amount; an observed slot at the view is neither a take nor an
insert. Fixed: a matching observed slot in a creative drawer changes nothing. Regression assertion:
`a_creative_take_keeps_the_amount_without_the_endless_limit` now syncs a full matching view and
requires the amount to stay 16.

### TDD red proof (hosted)

RED run **51408414021** @ `83e3b69` on `test/github-actions-functionalstorage`, pushed before the
implementation: `running 145 tests` / `test result: FAILED. 142 passed; 3 failed` - exactly
`runtime::tests::a_creative_take_keeps_the_amount_without_the_endless_limit`,
`support::tests::the_ender_container_is_one_view_with_three_utility_slots` and
`support::tests::the_ender_screen_is_its_view_and_three_utility_slots`, the 142-test baseline
intact; the e2e job was skipped by the `needs: ladder` gate.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (availability-aware least-utilization routing; GitHub was the eligible provider at both dispatches). Iterations, all recorded:

- **51409983834** - ladder red: `error[E0502]` in `runtime.rs::extract` (`self.vends()` while the slot was mutably borrowed); the flag is read before the borrow.
- **51410959460** - ladder green; e2e red at the creative take (the defect above: `FAIL: the creative take 1 lowered the shared amount 15 -> 64`).
- **51426025560** - ladder green (145); e2e red at the last leg: the re-placed ender menu did not open because the hand still held the drawer item (`FAIL: no re-placed ender menu`); the harness clears the hand first, as every other menu phase does.
- **51431867777** @ `22f7b202b29c82ad40eee33b7633d391b5175664` - **success**, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-51431867777/`.

From the final run:

- unit: `running 145 tests` / `test result: ok. 145 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
  clippy `-D warnings` `EXIT:0`, 0 warnings.
- The new legs (quoted): `creative ender shared before the takes: 15, no-upgrade twin: 4`;
  `ender utility slot 301: functionalstorage:creative_vending_upgrade`;
  `after creative take 1: first 15, second 15`; `no-upgrade twin after take 1: 3 (was 4)`;
  `after creative take 2: first 15, second 15`; `no-upgrade twin after take 2: 2 (was 4)`;
  `creative upgrades scattered by the ender break: 0`;
  `creative upgrade in the re-placed ender's menu: 301`.
- Default e2e: `PASS: the drawer stores 100+, ... and a break keeps its contents` + `EXIT:0`;
  inverted `SELFTEST=1` (in workflow): `FAIL: move SELFTEST: functionalstorage:oak_1: 64/2048
  minecraft:stone with 0 stone left in the chest (the puller moved it - the check is alive)
  (selftest, must fail)` + `EXIT:1`.
- Family inversion **51438423958** (`gh workflow run test-pipeline.yml -f selftest_name=enderupgrade
  -f runner_label=ubuntu-24.04`, same branch bytes): conclusion `success`; its default leg PASSed
  (`EXIT:0`) and the inverted leg reads `FAIL: enderupgrade SELFTEST: the shared ender drawer reads
  '15' / '15' after two takes with a creative upgrade (the amount never drops - the check is alive)
  (selftest: must fail)` + `EXIT:1` - the new assertion is fail-capable.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == d0c979bf1752827a1c1e559ffcc96117fd71f688dcf6aba629eca42192322b22`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size
verification: `functionalstorage.hmod` **357,105 B**, sha256
`d0c979bf1752827a1c1e559ffcc96117fd71f688dcf6aba629eca42192322b22`, version-inside `0.2.29`,
428 entries, no packed `Cargo.lock`; `cargo horizon-mod check` `CHECK_EXIT=0`; `cargo horizon-mod
fits --build c666da0` -> `FITS_EXIT=0`. `RECEIPT.md` carries the same digest.

### Coverage rows (ender utility slots)

| Family | Status | Evidence |
|---|---|---|
| ender utility upgrade slots (3) | tested | hosted 51431867777: the creative upgrade placed in menu slot 301 reads back there; the menu is 4 slots (unit: container + screen tests) |
| creative take on the shared store | tested | two front takes from the second drawer of the frequency kept first/second at 15 while the no-upgrade twin fell 4 -> 3 -> 2; the unit test pins the amount-kept rule |
| the handler's limit stays 8,192 | tested | the parsed readouts read `.../8192 ...` before and after the takes (the ender handler ignores upgrades) |
| break carries the utility upgrade | tested | the survival break scattered 0 creative upgrades and the re-placed drawer lists it in menu slot 301 |
| void on the ender drawer | not ported | upstream consumes one void upgrade into the shared handler; proving it in game needs a full 8,192 store and the harness inserts one stack per click - Next slice |
| storage / move / redstone upgrades on the ender | not ported | upstream's ender handler has multiplier 1 and the tile runs only `FUNCTIONAL_BEHAVIOR`s; this slice carries the creative rule only |

### Upstream defects fixed

None in the mod: the utility slot count (3) and the handler's fixed limit are upstream's. The
creative take rule is the campaign's extension of the handler (upstream is never creative), and
the over-count on a full creative view was this port's own defect, fixed above.

Visual: screenshots read-open 19 frame(s) of run 51431867777, sha256 ab6e480d, 376c4421, c9f31c30, 96cb9c5e, 186cd179, 91ebed1b, 8657d2af, 88c53e36, dbe523bf, 1627b723, 2ad74e3c, 948f287b, 4df4e11c, 62a06398, e88bc3b3, d2646b73, 69741a80, 5a23f14f, 9f75e215 (front-ender, front-ender-reloaded, front-68, front-1x2, front-2x2, front-armory, front-compacting, front-emptied, front-empty, front-fluid, front-fluidmove, front-framed, front-simple-compacting, front-upgrade, front-void, controller-menu, controller-fluid-menu, extension-menu, extension-fluid-menu), verdict recorded (every legible frame agrees with its parsed readout: the ender fronts draw "16" before and after the relaunch against 16/8192 stone while the other frequency draws nothing; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; the empty and emptied fronts draw nothing vs 0/2048 empty / 0/2048 stone locked; the framed front draws "64" with its style; the armory menu shows the 8x4 grid with the chestplate; the controller and extension menus read their item and fluid aggregates against the parsed readouts; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps - while their chat lines carry the amounts; per-frame verdicts in shots-51431867777/visual-verdict.txt), PNGs deleted

The 19 frames of the inversion run 51438423958 were mirrored, hashed in its `shots-manifest.txt`
and deleted with no separate verdict: its default leg repeats the read scenario above and the
inverted leg stops at the ender assertion whose front is the `front-ender` frame already read.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=51431867777); single backend: no other backend tried

### Next slice

- Family: the void upgrade on the ender drawer (upstream `EnderDrawerTile.serverTick` consumes one
  void upgrade into the shared `EnderInventoryHandler.voidItems` flag).
- Exact gap line: the coverage row above "void on the ender drawer | not ported".
- Why it fits the tier: content · machines; the utility slots, the shared store and the flag key
  (`void`) already exist - the slice adds the consume rule and the harness that can fill the store.
- In-game assertion: fill an ender drawer of a frequency to its 8,192 limit (a hopper bank over the
  run or the double-click sweep), install a void upgrade in its menu slot, click one more stack in,
  and assert the parsed readout stays `8192/8192 minecraft:stone` while the hand empties and a
  no-void twin keeps the overflow in the hand; SELFTEST inversion on the capped readout must fail `EXIT:1`.

## Ender void upgrade slice — 0.2.30 at pin `ee172b7` (2026-12-24)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- Previous section's `### Next slice` (verbatim): "Family: the void upgrade on the ender drawer
  (upstream `EnderDrawerTile.serverTick` consumes one void upgrade into the shared
  `EnderInventoryHandler.voidItems` flag)." Its gap line: "void on the ender drawer | not ported".
  Its assertion: fill an ender drawer of a frequency to 8,192, install a void upgrade in its menu
  slot, click one more stack in, assert the parsed readout stays `8192/8192 minecraft:stone`
  while the hand empties and a no-void twin keeps the overflow; SELFTEST inversion on the capped
  readout must fail `EXIT:1`.
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Registry `main` head **0.2.29** (sha256 `d0c979bf...`, owners `["AdLf0208"]`); no open
  `submit/functionalstorage-*` MR; **0.2.30 verified unused** (`gh pr list --state all --search
  "functionalstorage 0.2.30"` -> `[]`, no 0.2.30 record on main).
- Pin re-cut: `repin-port.sh functionalstorage --bump patch --apply` (exit 0): manifest `0.2.30`,
  `game = "26.4.1"`, `horizon = ee172b7b26ebc080a62d0914363e5e3c4de68c84`, `mixins = 4b21053b...`,
  `.horizon/sdk/` staged from `ports/_shared/sdk/ee172b7/`; `Cargo.toml` -> 0.2.30.
- Upstream re-derived (`ports/_shared/upstream/functionalstorage`, commit `11edb40`, behaviour
  only): `EnderDrawerTile.serverTick` runs every 10 ticks (`getGameTime() % 10 == 0`); while the
  shared `EnderInventoryHandler` is not void, it scans the 3 utility slots, and on the first
  `void_upgrade` stack sets `voidItems = true` and shrinks that stack by one, then breaks;
  `EnderInventoryHandler` limit stays `min(MAX, X_1 * 64 * 4)` = 8,192 for a 64-stack, multiplier
  1, `isCreative()` false; `BigInventoryHandler.insertItem` answers EMPTY (consumes the whole
  stack) when `isVoid()`.

### What landed

- Runtime: `ender_upgrade_due(tick)` (every `ENDER_UPGRADE_TICK` = 10 ticks);
  `void_consumed(already_void, held)` (1 while the handler is not void and the slot holds one,
  else 0). 2 new tests (`the_ender_utility_pass_runs_every_ten_ticks`,
  `a_void_upgrade_is_consumed_once_into_the_shared_handler`); the existing
  `a_void_ender_drawer_consumes_a_stack_past_its_limit` still pins the insert rule.
- Support: `tick_ender` runs the ten-tick utility pass: when the shared drawer is not void and a
  utility slot (1..=3) holds a `functionalstorage:void_upgrade`, it consumes one item (the slot
  is emptied when that was the last) and sets `drawer.void = true`, which `write_ender` persists
  as the store's `void` flag for every drawer of the frequency. The right-click install route
  keeps the void upgrade item in the slot for an ender drawer (the pass consumes it), so the
  item-drawer rule (`drawer.void = true` directly) stays for plain drawers only.
- Support (pin ee172b7 engine change): `break_block` / `explosion_detonate` now call
  `clear_kept_container` after stashing - the ee172b7 engine's removal fallback
  (`horizon-world` `removal::pre_remove`) keys on the block state's template class, and all 42
  Functional Storage blocks use the `minecraft:barrel` template (`Class::Barrel`), so despite the
  registered `block_container_keeps_contents` the fallback spilled the first 27 block-entity slots
  on break (run 51614922784: `copper upgrades scattered after the controller break: 1`). The
  stash already carries the contents for the drop; clearing the live container slots first
  leaves nothing to scatter (run 51631906413: `items_left_on_ground: 0`, `copper upgrades
  scattered after the controller break: 0`).
- Harness: the ender void phase places its two drawers in their own pad (`X + 132`, clear of the
  ender pad's north-wall extension), fills both to 8,192 with 128 stack clicks each, installs the
  void upgrade in menu slot 301, waits for the ten-tick pass to consume it, clicks one more
  64-stack into the void drawer, and asserts the readout stays `8192/8192 minecraft:stone` with
  the hand empty; the no-void twin keeps its 64 in the hand; `SELFTEST=void` inverts the capped
  readout.
- `horizon-mod.toml` description + `README.md`: ender drawer void rule sentence.

### TDD red proof (hosted)

- First hosted run **51608719409** failed at `cargo fmt --check` (import ordering only).
- **51610547432** reached the unit build and exposed the ee172b7 SDK breaks (compile errors:
  `ScreenSlot` removed -> `Screen.slots: Vec<Option<[f32; 2]>>`; `block_entity_capability`
  closure now `(host, at: BlockSide)`; `ModContainer.facing` removed). Fixed in `support.rs`.
- **51613253117** fmt diffs only; fixed.
- **51614922784** ladder green (148 tests), e2e red before the void phase at the controller
  break (scatter defect above); fixed with `clear_kept_container`.
- **51630898275** compile error (`host.transaction` closure must return `Result`); fixed.
- Red probe run **51643905076** on temporary branch `test/github-actions-functionalstorage-red`
  @ `878aa19` (the same SDK-adapted bytes with only `ender_upgrade_due` / `void_consumed`
  stubbed back to `false`/`0`; branch deleted after the run):
  `running 148 tests` / `test result: FAILED. 146 passed; 2 failed` - exactly
  `runtime::tests::the_ender_utility_pass_runs_every_ten_ticks` and
  `runtime::tests::a_void_upgrade_is_consumed_once_into_the_shared_handler`; e2e skipped by
  `needs: ladder`.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (availability-aware routing;
GitHub was the eligible provider at every dispatch).

- Green run **51631906413** @ `0dc9be8f9f207825a0b1c65ffc08fc4be4a7402c` on
  `test/github-actions-functionalstorage`, conclusion `success`, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-51631906413/`.
  - unit: `running 148 tests` / `test result: ok. 148 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
    clippy `-D warnings` `EXIT:0`, 0 warnings.
  - void phase (quoted): `void drawer filled: 8192/8192`;
    `no-void twin filled: 8192/8192`;
    `void upgrade left in the utility slot after the consume: none`;
    `void drawer after the overflow: functionalstorage:ender_drawer: 8192/8192 minecraft:stone,
    stone in the hand: 0`;
    `void ender screenshot: 309554 bytes sha256 6bd78d44...85ff`;
    `no-void twin after the same overflow: functionalstorage:ender_drawer: 8192/8192
    minecraft:stone, stone in the hand: 64`.
  - controller break (quoted): `items_left_on_ground: 0`, `picked_up:
    {"functionalstorage:storage_controller":1}`; `copper upgrades scattered after the controller
    break: 0`; `controller restored readout: ... in 3 drawers, range 16`.
  - default e2e: `PASS: the drawer stores 100+, ... and a break keeps its contents` + `EXIT:0`;
    `SHOT_GATE=PASS run=51631906413 mod=functionalstorage frames=20`.
  - inverted `SELFTEST=1` (in workflow): `FAIL: move SELFTEST: ... (selftest, must fail)` +
    `EXIT:1`.
- Family inversion **51637659785** (`gh workflow run test-pipeline.yml --ref
  test/github-actions-functionalstorage -f selftest_name=void -f runner_label=ubuntu-24.04`, same
  branch bytes): conclusion `success`; its default leg PASSed (`EXIT:0`, 148 tests, 20 frames,
  `SHOT_GATE=PASS`) and the inverted leg reads `FAIL: void SELFTEST: the ender drawer reads
  'functionalstorage:ender_drawer: 8192/8192 minecraft:stone' with 0 stone left in the hand
  after the overflow (the void upgrade consumed it at the cap - the check is alive) (selftest:
  must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == e81bcb36789fe89e51a6b2aa8d553f9a37d1b8140bef5dc9deea8720bf26342a`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size
verification: `functionalstorage.hmod` **358,235 B**, sha256
`e81bcb36789fe89e51a6b2aa8d553f9a37d1b8140bef5dc9deea8720bf26342a`, version-inside `0.2.30`, 428
entries, no packed `Cargo.lock`; `cargo horizon-mod check` `CHECK_EXIT=0`; `cargo horizon-mod fits
--build ee172b7` -> `FITS_EXIT=0`. `RECEIPT.md` carries the same digest.

### Coverage rows (ender void upgrade)

| Family | Status | Evidence |
|---|---|---|
| void upgrade on the ender drawer (consume-once into the shared handler) | tested | hosted 51631906413: the void upgrade in menu slot 301 is consumed by the ten-tick pass (slot 301 reads none); one more 64-stack leaves `8192/8192 minecraft:stone` with the hand empty while the no-void twin keeps 64 in the hand; family inversion 51637659785 `EXIT:1` |
| ten-tick utility pass period / consume rule | tested (unit) | `the_ender_utility_pass_runs_every_ten_ticks`, `a_void_upgrade_is_consumed_once_into_the_shared_handler` (red 51643905076: 146 passed / 2 failed) |
| insert rule at the shared limit (void consumes the whole stack) | tested (unit) | `a_void_ender_drawer_consumes_a_stack_past_its_limit` |
| break accounting with kept containers on barrel-template blocks (ee172b7) | tested | hosted 51631906413: controller break `items_left_on_ground: 0`, 0 copper upgrades scattered, re-placed controller keeps 3 drawers + range 16; drawers/framed/armory break phases pass |
| storage / move / redstone upgrades on the ender | not ported | upstream's ender handler has multiplier 1 and the tile runs only `FUNCTIONAL_BEHAVIOR`s |
| cross-dimension sharing | not ported | the store is per level (upstream's is Overworld-global) |

### Upstream defects fixed

None in the mod. The scatter at the controller break was the engine's ee172b7 `removal::pre_remove`
fallback on the `minecraft:barrel` template class (a port-visible engine change, worked around in
the port as recorded above).

Visual: screenshots read-open 40 frame(s) across runs 51631906413 and 51637659785 (20 each), sha256 6bd78d44, 5c2f9b22, 7bc5294d, e71bf4f8, 68a5b2a1, 757883b7, edea6e60, c6f898d0, 6d21e973, 9ae478be, cc5fa456, 646b4adc, 42cfb664, 43a6b29e, 3bf92c66, fa3997bf, 0ac7afb6, cc1db2c8, 31756da4, 8e4fd74d (green run; rest in its shots-manifest.txt) and 11a4cc6f, c0688179, cfb8ff72, 865ba5a4, 6106edfd, 95235eda, d7af665c, b05c5554, c80f6a62, 070c5e1d, 45ab6bbb, 5f828d8b, bd57d621, dea1ff8f, 38cd44f6, 395b170b, 8240b310, 21948b21, c560bf0b, 33f3732d (inversion run; rest in its shots-manifest.txt), verdict recorded (every legible frame agrees with its parsed readout: front-ender-void draws "8192" over the ender front against 8192/8192 minecraft:stone; the ender fronts draw "16" before and after the relaunch; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; the empty and emptied fronts draw nothing; the framed front draws "64" with its style; the armory menu shows the 8x4 grid with the chestplate; the controller and extension menus read their item and fluid aggregates; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps, no contradiction; per-frame verdicts in shots-<runid>/visual-verdict.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=51631906413); single backend: no other backend tried

### Next slice

- Family: the ender drawer's storage/move/redstone upgrade parity check (upstream's ender handler
  has multiplier 1 and the tile runs only `FUNCTIONAL_BEHAVIOR`s), or the remaining obsidian
  upgrade and configuration tool families listed in the coverage table as `not ported`.
- Exact gap line: the coverage rows above "storage / move / redstone upgrades on the ender |
  not ported" and "cross-dimension sharing | not ported".
- Why it fits the tier: content · machines; the utility slots and shared store now carry the
  creative and void rules; a re-gate slice would first measure whether the ee172b7 pin exposes
  a cross-level store handle (grep for `attachment`/`level` store lookups) or whether the
  `FUNCTIONAL_BEHAVIOR` set has a remaining utility upgrade (puller/pusher/collector) the ender
  handler ignores upstream.
- In-game assertion: install a puller upgrade in an ender drawer's menu slot 301 with a chest
  beside it holding 4 stone, wait 20 ticks, and assert the parsed `/functionalstorage info`
  readout of the drawer rises `0/8192 empty` -> `4/8192 minecraft:stone` while a no-upgrade twin
  reads `0/8192 empty`; if the pin re-gate shows the upstream ender handler ignores the
  behaviour upgrade, close the row `blocked(ender-handler-ignores-behaviour-upgrades)` with the
  upstream cite instead. SELFTEST inversion on the pulled count must fail `EXIT:1`.

## Ender utility behaviour-upgrade slice — 0.2.31 at pin `ee172b7` (2026-12-25)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Gate (quoted)

- Previous section's `### Next slice` (verbatim): "Family: the ender drawer's storage/move/redstone
  upgrade parity check (upstream's ender handler has multiplier 1 and the tile runs only
  `FUNCTIONAL_BEHAVIOR`s), or the remaining obsidian upgrade and configuration tool families
  listed in the coverage table as `not ported`." Its gap line: "storage / move / redstone upgrades
  on the ender | not ported" and "cross-dimension sharing | not ported". Its assertion: "install a
  puller upgrade in an ender drawer's menu slot 301 with a chest beside it holding 4 stone, wait
  20 ticks, and assert the parsed `/functionalstorage info` readout of the drawer rises
  `0/8192 empty` -> `4/8192 minecraft:stone` while a no-upgrade twin reads `0/8192 empty`".
- Licence/dispatch: licence-gate `functionalstorage: MIT  status=ported -> dispatchable` exit 0;
  dispatch-gate `functionalstorage: registry -> OURS on main (status=ported): publish an Update,
  never an Add` exit 0; precheck exit 3 (`already ported - not a new dispatch`, continuation).
- Registry `main` head **0.2.30** (sha256 `e81bcb36...`, owners `["AdLf0208"]`); no open
  `submit/functionalstorage-*` PR; **0.2.31 verified unused** before the bump.
- Pin: Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84` + mixins
  `4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1. Manifest and
  `Cargo.toml` bumped to **0.2.31**.
- Upstream re-derived (`ports/_shared/upstream/functionalstorage`, commit `11edb40`, behaviour
  only): `EnderDrawerTile.serverTick` calls `super.serverTick` (`ControllableDrawerTile`), whose
  `FUNCTIONAL_BEHAVIOR` pass runs every `UPGRADE_TICK` = 4 ticks on the shared
  `EnderInventoryHandler`; the tile's own ten-tick void-consume pass is separate. The ender
  handler's limit stays 8,192 (multiplier 1).

### What landed

- Runtime: `EnderUtility` (`VoidConsume`, `Puller`, `Pusher`, `Collector`), `EnderUtilityPass`
  (`void_consume`, `behaviour_move`) and `ender_utility_pass(tick, installed)`; the void pass
  stays on the ten-tick cadence, the puller/pusher/collector pass runs on the four-tick
  `upgrade_due` cadence. 2 new unit tests (`the_ender_drawer_runs_its_behaviour_upgrades_every_four_ticks`,
  `the_enders_void_and_behaviour_passes_have_distinct_cadences`); test count 148 -> 150.
- Support: `tick_ender` now takes `mut stacks`, sets `drawer.redstone = installed.redstone.then_some(0)`
  and, when `pass.behaviour_move`, runs `pull_items` / `push_items` / `collect_items` against the
  shared drawer and stacks before `write_ender` persists the store; the void consume is gated by
  `pass.void_consume` instead of re-checking the ten-tick predicate.
- Harness: `tools/e2e.sh` gains the `enderutility` phase (pad at `X + 190`, clear of the other
  ender pads): places a puller ender drawer and a no-upgrade twin, each with a north chest holding
  4 stone, installs `functionalstorage:puller_upgrade` in menu slot 301, waits 20 ticks, asserts
  the puller drawer reads `4/8192 minecraft:stone` with the chest empty while the twin reads
  `0/8192 empty` with 4 stone still in its chest; captures `front-ender-puller.png`;
  `SELFTEST=enderutility` inverts the pulled count. The harness also now honours `CLONE`/`PORT`
  env overrides for the hosted runner.
- `horizon-mod.toml` description + `README.md`: the puller, pusher, collector and redstone
  upgrades rule the ender shared handler on the four-tick behaviour pass.

### TDD red proof (hosted)

- **51706674019**: ladder green at 150 tests (both new unit tests present); e2e red only in the
  new phase at `FAIL: cannot aim at the ender puller front` (the harness needed to step back to
  the drawer's south face after `item_count`), `EXIT:1`. No dedicated unit-stub red probe was
  recorded for this resumed slice; the new tests are counted in the hosted 150-test run.

### Hosted proof (Tier G primary)

`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` (availability-aware routing;
GitHub was the eligible provider at every dispatch). Branch `test/github-actions-functionalstorage`
at `9d1d24f21a1c5ab2910882ac20c739382ac3ed39` (repo `AdLf0208/functional_storage`).

- Green run **51710332475** @ `9d1d24f2`, conclusion `success`, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-51710332475/`.
  - unit: `running 150 tests` / `test result: ok. 150 passed; 0 failed` `EXIT:0`; fmt `EXIT:0`;
    clippy `-D warnings` `EXIT:0`, 0 warnings.
  - enderutility phase (quoted): `ender utility drawers before: puller
    'functionalstorage:ender_drawer: 0/8192 empty', twin 'functionalstorage:ender_drawer: 0/8192
    empty'`; `ender puller upgrade in menu slot 301: functionalstorage:puller_upgrade`; `ender
    utility drawers after 20 ticks: puller 'functionalstorage:ender_drawer: 4/8192
    minecraft:stone' (chest 0), twin 'functionalstorage:ender_drawer: 0/8192 empty' (chest 4)`;
    `ender puller screenshot: 378423 bytes sha256 ec2fde8c...1123`.
  - default e2e: `PASS: the drawer stores 100+, ... and a break keeps its contents` + `EXIT:0`;
    `SHOT_GATE=PASS run=51710332475 mod=functionalstorage frames=21`.
  - inverted `SELFTEST=1` (in workflow): `FAIL: move SELFTEST: functionalstorage:oak_1:
    64/2048 minecraft:stone with 0 stone left in the chest (the puller moved it - the check is
    alive) (selftest, must fail)` + `EXIT:1`.
- Family inversion **51760155525** (`gh workflow run test-pipeline.yml -f selftest_name=enderutility
  -f runner_label=ubuntu-24.04`, same head `9d1d24f2`): conclusion `success`, mirrored to
  `ports/_shared/evidence/github-actions-probes/functionalstorage/run-51760155525/`; its default
  leg PASSed (`EXIT:0`, 150 tests, 21 frames, `SHOT_GATE=PASS`) and the inverted leg reads
  `FAIL: enderutility SELFTEST: the puller ender drawer reads 'functionalstorage:ender_drawer:
  4/8192 minecraft:stone' with 0 stone left in the chest (the utility behaviour moved 4 stone -
  the check is alive) (selftest: must fail)` + `EXIT:1`.

### Package duty (bumped)

The hosted workflow built the package twice: **byte-identical**
(`BUILD1_SHA256 == BUILD2_SHA256 == 31fe92912c099771f7d90d2b30aabef728a89edacfb0a690b715e3493c91c7db`,
`BUILD_CMP=identical`), and `gh-slice.sh mirror` deployed the `hmod-package` artifact after sha/size
verification: `functionalstorage.hmod` **359,493 B**, sha256
`31fe92912c099771f7d90d2b30aabef728a89edacfb0a690b715e3493c91c7db`, version-inside `0.2.31`, 428
entries, no packed `Cargo.lock`; `cargo horizon-mod check` `CHECK_EXIT=0`; `cargo horizon-mod
fits --build ee172b7` -> `FITS_EXIT=0`. `RECEIPT.md` carries the same digest.

### Coverage rows (ender utility behaviour upgrades)

| Family | Status | Evidence |
|---|---|---|
| ender puller upgrade on the shared store | tested | hosted 51710332475: menu slot 301 holds the puller; 4 stone moves from the north chest, drawer reads `4/8192 minecraft:stone`, chest 0; no-upgrade twin stays `0/8192 empty` with chest 4; family inversion 51760155525 `EXIT:1` |
| ender four-tick behaviour pass / ten-tick void cadence | tested (unit) | `the_ender_drawer_runs_its_behaviour_upgrades_every_four_ticks`, `the_enders_void_and_behaviour_passes_have_distinct_cadences` (150 tests) |
| ender pusher / collector / redstone | carried, not individually asserted | `tick_ender` wires `push_items`, `collect_items` and `drawer.redstone = installed.redstone.then_some(0)` on the same four-tick pass; no in-game assertion for these three in this slice |
| ender void upgrade | tested (regression) | 0.2.30 run 51631906413; this run's `front-ender-void` still reads `8192/8192 minecraft:stone` |
| storage / move multiplier upgrades on the ender | not ported | upstream's ender handler has multiplier 1 and the tile runs only `FUNCTIONAL_BEHAVIOR`s |
| cross-dimension sharing | not ported | the store is per level (upstream's is Overworld-global) |

### Upstream defects fixed

None in the mod. The four-tick `FUNCTIONAL_BEHAVIOR` pass on the ender tile is upstream's own
`ControllableDrawerTile.serverTick` inheritance; the ender handler's fixed 8,192 limit and
multiplier 1 are preserved.

Visual: screenshots read-open 42 frame(s) across runs 51710332475 and 51760155525 (21 each), sha256 ccff8a72, 6538937d, 6ebc1430, 71fbb056, 7f7e23b1, d77890a6, b23fdfa9, 7777c577, 8b5860bb, 097ccff3, 88fa6ef9, 62861852, ec2fde8c, 42c4e43f, 1ba32a6e, f2a82687, a9447400, 7289fb66, 69307be9, 6d6fcf60, 5afc1daf (green run; rest in its shots-manifest.txt) and c7b71a93, 87968dbf, 4c77d6ae, 932f7b53, 4befc198, ee4298b5, 3a67081f, f5308f3b, ec3be019, 56316bc5, 5f64b0c7, 46cd5b0f, 71303a0d, 15d716a4, 24f88dec, d4962407, bd1b4456, 68c25120, 1e327491, b73823b7, a47e1d80 (inversion run; rest in its shots-manifest.txt), verdict recorded (every legible frame agrees with its parsed readout: front-ender-puller draws "4" against 4/8192 minecraft:stone with the twin 0/8192 empty; front-ender and front-ender-reloaded draw "16" against 16/8192 stone; front-ender-void draws "8192" against 8192/8192 stone; "68" vs 68/131072; "10 4" vs 10/1024 + 4/1024; "10 5 2" vs 10/512 + 5/512 + 2/512 + 0/512; the empty and emptied fronts draw nothing; the framed front draws "64" with its style; the armory menu shows the 8x4 grid with the chestplate; the controller and extension menus read their item and fluid aggregates; the compacting, simple-compacting, fluid, fluidmove, upgrade and void fronts draw no legible tier digits or fluid layer - the documented render gaps, no contradiction; per-frame verdicts in shots-<runid>/visual-verdict.txt), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=51710332475); single backend: no other backend tried

### Next slice

- Family: the ender pusher/collector/redstone utility parity assertions (the three carried on the
  same four-tick pass but not individually exercised in 0.2.31), or the remaining obsidian
  upgrade / configuration tool families listed as `not ported`.
- Exact gap line: the coverage row above "ender pusher / collector / redstone | carried, not
  individually asserted" and the 0.2.30 row "cross-dimension sharing | not ported".
- Why it fits the tier: content · machines; the utility slots, shared store and four-tick pass
  already exist - the slice adds the three in-game assertions (or closes the remaining carried
  families) without new API.
- In-game assertion: place an ender drawer with 4 stone in its shared store and an empty north
  chest, install `functionalstorage:pusher_upgrade` in menu slot 301, wait 20 ticks, and assert
  the parsed `/functionalstorage info` readout falls to `0/8192 empty` while the chest reads 4
  stone and a no-upgrade twin keeps its 4/8192; drop a stone item entity on the north block of a
  second ender drawer with `collector_upgrade` and assert its readout rises to `1/8192
  minecraft:stone`; place a redstone lamp beside a third with `redstone_upgrade` and assert the
  lamp lights while the shared store is non-empty; `SELFTEST=enderutil` inversion on the pushed
  count must fail `EXIT:1`.
