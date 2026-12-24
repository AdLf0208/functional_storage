# Validation

> **0.2.24 (SDK package) — current.** Pin `7ec3f5b`; the controller's fluid aggregation
> (upstream `ControllerFluidHandler`). Hosted run `50762255946` (push-triggered on
> `test/github-actions-functionalstorage` @ `c05aef5`, GitHub-hosted `ubuntu-24.04`; no
> `gh-slice.sh dispatch`, so no `ROUTE_DECISION` line): ladder **128 passed** with fmt/clippy
> `EXIT:0` (0 warnings), e2e `PASS` + `EXIT:0` (a water bucket on the controller filled a linked
> `fluid_1` to `1000/32000 minecraft:water` and returned the empty bucket; an unlinked twin held
> `1000/32000 minecraft:lava` and never appeared; `controller fluid readout: 0 items in 4 drawers,
> fluid 1000 mB minecraft:water, range 16`; the extension readout the same; an empty bucket drained
> it through the controller to `0/32000 empty`, returning a water bucket, with the unlinked twin
> untouched), inverted SELFTEST `EXIT:1` (generic), and the family counterfactual
> `SELFTEST=controllerfluid` run 50772086472 `EXIT:1` (`FAIL: controllerfluid SELFTEST: the controller aggregates '... fluid 1000 mB minecraft:water ...' (selftest: must fail)`). Package
> `functionalstorage.hmod` **309,574 B** sha256
> `4fb1130750c28575a1ba0689715c69fef878557a28fd7cb86db3598cf86c19de` (both builds identical,
> check/fits `EXIT:0`). The RED proof is run `50728270910` (123 passed / 5 failed: exactly the new
> controller-fluid and tank-read tests; e2e skipped by the ladder gate). Coverage rows are in
> `notes.md` → the 0.2.24 section; the slice report is
> `var/migration/slice-functionalstorage-topup.md`.

> **0.2.23 (SDK package) — previous.** Pin `7ec3f5b`; the controller extension and the controller's
> storage-upgrade range. Hosted run `50499668436` (`ROUTE_DECISION backend=github kind=full
> runner_label=ubuntu-24.04`; the queue was saturated, the run queued and started): ladder **123
> passed** with fmt/clippy `EXIT:0` (0 warnings), e2e `PASS` + `EXIT:0` (unlinked extension 0
> entries; linked `Extension linked to 80 102 0`; extension entries stone 10, dirt 5, readout
> `15 items in 2 drawers, range 8`; the far drawer refused at `range 8`, a copper upgrade raises
> the controller to `range 16`, the same drawer then links: `13 items in 3 drawers, range 16`; the
> controller keeps its copper and `range 16` across a break + re-place), inverted SELFTEST
> `EXIT:1` (generic), and the family counterfactual `SELFTEST=extension` run `50712804196`
> `EXIT:1` (`FAIL: extension SELFTEST: the extension aggregates 15 (stone 10, dirt 5 from its
> controller's links - the check is alive) (selftest: must fail)`). Package
> `functionalstorage.hmod` **305,856 B** sha256
> `0f2661dbf7a1ca8c1217a993dc3e9ca77bf85d9fb6aea0e5d34789740372ef37` (both builds identical,
> check/fits `EXIT:0`). The RED proof is run `50477531376` (118 passed / 5 failed: exactly the new
> controller-range, within-range and menu-only container/screen tests; e2e skipped by the ladder
> gate). Coverage rows are in `notes.md` → the 0.2.23 section; the slice report is
> `var/migration/slice-functionalstorage-topup.md`.

> **0.2.22 (SDK package) — previous.** Pin `7ec3f5b`; the storage controller and its linking tool.
> Hosted run `50466377127` (`ROUTE_DECISION backend=groundbox kind=full override=--backend`, a
> managed GitHub runner; the GitHub-hosted queue was full): ladder **117 passed** with fmt/clippy
> `EXIT:0`, e2e `PASS` + `EXIT:0` (controller entries `stone 10, dirt 5, aggregate 15`; the
> right-click take left the mirrored drawer at `5/2048 minecraft:stone` and the controller at
> `10 items in 2 drawers`; a 3-stone controller insert raised it to `8/2048`; an unlinked controller
> showed 0 entries; both recipes craft), inverted SELFTEST `EXIT:1` (generic), and the family
> counterfactual `SELFTEST=controller` run `50468452902` `EXIT:1` (`FAIL: controller SELFTEST: the
> controller aggregates 15 (10 stone + 5 dirt - the check is alive) (selftest: must fail)`).
> Package `functionalstorage.hmod` **297,724 B** sha256
> `49a531a35d4d6eb8a3789948deb62a9f37c256693c7a12edc0870fdc9a6b3bfd` (both builds identical,
> check/fits `EXIT:0`). The RED proof is run `50450546938` (107 passed / 4 failed: exactly the new
> controller tests; e2e skipped by the ladder gate). Coverage rows are in `notes.md` → the 0.2.22
> section; the slice report is `var/migration/slice-functionalstorage-topup.md`.

> **0.2.21 (SDK package) — previous.** Pin `7ec3f5b`; every drawer container is kept on break.
> Hosted run `50440982479` (`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`):
> ladder **107 passed** with fmt/clippy `EXIT:0`, e2e `PASS` + `EXIT:0` (2x2 break restored exactly
> `10/512 stone, 5/512 dirt, 2/512 cobblestone, 7/512 oak_planks` with 0 spilled; 1x1 break
> `restored: 172 (was 172)`; upgraded `oak_1` `64/16384 minecraft:stone` before and after with the
> copper upgrade in menu slot 301 and 0 scattered; no-upgrade control `64/2048`; compacting
> `81/41472 … , 9/4608 …, 1/512 …` before and after with the copper in menu slot 303), inverted
> SELFTEST `EXIT:1` (generic), and the family counterfactual `SELFTEST=itemupgrade` run `50445608527`
> `EXIT:1`. Package `functionalstorage.hmod` **279,054 B** sha256
> `01d4172e3951db4dc8cccccf29a74ece09f84acc82553ee620d7089ac4ccd2fb` (both builds identical,
> check/fits `EXIT:0`). The RED proof is run `50438189912` (106 passed / 1 failed: exactly the new
> test; e2e skipped by the ladder gate). Coverage rows are in `notes.md` → the 0.2.21 section; the
> slice report is `var/migration/slice-functionalstorage-topup.md`.

> **0.2.18 (SDK package) — previous.** Pin `7ec3f5b`; the multi-tank fluid drawers (`fluid_2`,
> `fluid_4`). Hosted run `50288391585` (`ROUTE_DECISION backend=github kind=full`): ladder
> **102 passed** with fmt/clippy `EXIT:0`, e2e `PASS` + `EXIT:0` (1x2: `0/16000 empty,
> 0/16000 empty` → `1000/16000 minecraft:water, 0/16000 empty` with the bucket returned →
> water generator `16000/16000 minecraft:water, 16000/16000 minecraft:water`; no-upgrade control
> stays `0/16000 empty, 0/16000 empty`; 2x2 reads `0/8000 empty` ×4), inverted SELFTEST `EXIT:1`
> (the generic inversion), and the family counterfactual `SELFTEST=fluid2` run `50291983855`
> `EXIT:1`. Package `functionalstorage.hmod` **273,386 B** sha256
> `38afff7b2768e34a8b618a7743b6b2b7e7e1ff91efbf3fa9d718de1b774f51b8` (both builds identical,
> check/fits `EXIT:0`). The RED proof is run `50272153421` (100 passed / 2 failed: exactly the
> new tests; e2e skipped by the ladder gate). Coverage rows and the carried-subset boundary are
> in `notes.md` → the 0.2.18 section; the slice report is
> `var/migration/slice-functionalstorage-topup.md`.

> **0.2.17 (SDK package) — previous.** Pin `7ec3f5b`; the dripping and water generator upgrades.
> Hosted run `50239358826` (`ROUTE_DECISION backend=github kind=full`): ladder **100 passed** with
> fmt/clippy `EXIT:0` (0 warnings), e2e `PASS` + `EXIT:0` (water generator: tank
> `32000/32000 minecraft:water` with no bucket; dripping: `40/32000 minecraft:lava`; no-upgrade
> control `0/32000 empty`; an item drawer with the same upgrade grows no tank), inverted SELFTEST
> `EXIT:1` (the generic inversion), and the family counterfactual `SELFTEST=fluidgen` run
> `50242422982` `EXIT:1`. Package `functionalstorage.hmod` **268,138 B** sha256
> `099136103454d34d79e8a498ac20f297a4065c0a92a91d8db4dfab9246c103b1` (both builds identical,
> check/fits `EXIT:0`, from the final README-parity run `50245382402`). The RED proofs are run
> `50193748756` (98 passed / 2 failed: exactly the two fill tests) and the in-game failure of
> `50165619850` (`0/32000 empty` from the tick-side tank write). Coverage rows and the
> carried-subset boundary are in `notes.md` → the 0.2.17 section; the slice report is
> `var/migration/slice-functionalstorage-topup.md`.

> **0.2.16 (SDK package) — previous.** Pin `7ec3f5b`; the fluid-drawer slice. Hosted run
> `50108293816` (`ROUTE_DECISION backend=github kind=full`): ladder **95 passed** with fmt/clippy
> `EXIT:0`, e2e `PASS` + `EXIT:0` (tank `0/32000 empty` → `1000/32000 minecraft:water` with the
> bucket returned → `0/32000` after the withdrawal; the item-drawer control shows no mB), inverted
> SELFTEST `EXIT:1` (the generic inversion), and the family counterfactual `SELFTEST=fluid` run
> `50112778642` `EXIT:1`. Package `functionalstorage.hmod` **255,310 B** sha256
> `d7b0b0466a9dc02e40e2536df70fa5d77a6bb65a1987e2c5f2582ba2b8187b97` (both builds identical,
> check/fits `EXIT:0`). The RED proof is run `50097270283` (89 passed / 6 failed: exactly the new
> tests). Coverage rows and the carried-subset boundary are in `notes.md` → the 0.2.16 section; the
> slice report is `var/migration/slice-functionalstorage-topup.md`.

> **0.2.15 (SDK package) — previous.** Pin `7ec3f5b`; the slice's evidence (hosted ladder, e2e PASS +
> inverted SELFTEST `EXIT:1`, the package digest, the coverage rows) is in `notes.md` → the newest
> slice section. The 0.2.13 record is in the section above it; the 0.2.2 record below is kept as
> history.

> **0.2.2 (SDK package) — historical.** Horizon `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` (Nightly
> 2026-11-20) + mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, 26.3, launcher 0.2.92.
> `cargo test` **34 passed** (20 runtime, 14 support) after a red run of **30 passed / 5 failed**;
> clippy 0 warnings; `cargo fmt --check` clean; two `cargo horizon-mod build` runs **byte-identical** —
> `functionalstorage.hmod` **99,246 B**, sha256
> `244f5b8aed23b1fe98cf2bbd348bb011df470bcd2fdc32087df6718f767d1df0`, **97 entries**, no packed
> `Cargo.lock`; `check` exit 0; `fits --build 0a875da` **`made for`** and `fits --build 0b14f8a`
> **`fits`**; `verify-sdk-package.py` **1/1**. In game (`HORIZON_E2E_INSTANCE=functionalstorage-e2e`):
> **`PASS` + `EXIT:0`**, control **`EXIT:1`**, `SELFTEST=1` **`EXIT:1`**,
> `check-e2e-logs.py functionalstorage-e2e --strict` green. The slice: the faithful left-click take
> (one item, a whole stack while sneaking, front panel only, a 3-tick window), the locked drawer's
> kind kept at zero, and the ten carried blocks/items/recipes each exercised in game. Ladder,
> transcripts and the coverage table: `notes.md` → `## Slice 2 — the left-click take (0.2.2)`.
>
> **0.2.1** was `0b14f8a`/`e59da90`, 97,739 B, `9b7d86b9…5854`; **0.2.0** `0b14f8a`,
> 94,766 B, `4ef7d482…1966` (no in-game run). Both are superseded by 0.2.2; a package built at an
> older pin cannot re-run its e2e under the current wrapper.

**Everything below is the 0.1.0 history** (`.hnmod`, `horizon.py`): its toolchain is retired and its
commands no longer exist in this tree. Its e2e runs remain evidence for the behaviour the migration
and this slice kept.

Linux, Rust 1.97.0, pin **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`**
(horizon-mixins `5a64af938ec86b00d53d16a408aabc0038fb3e57`, schema 6),
2026-11-08. History: the port was first validated at `83ad384f` (mixins
`e8cd0aa`) and last at the nightly `c9d474dd`; both are superseded by this run.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | Pass |
| `cargo test --locked --offline` (runtime) | **18 passed, 0 failed** |
| `cargo clippy --all-targets --locked --offline -- -D warnings` | Pass, **0 warnings** |
| `python3 tools/horizon.py stage` (pin `1d63e0a`) | `status: ok`, **22 injections, 2 modules**; all 22 hooks resolve in `native-hooks.json` |
| `python3 tools/horizon.py check` | `cargo_exit: 0`; 0 warnings |
| `python3 tools/horizon.py test` (`--lib`) | `test result: ok. 18 passed; 0 failed; 1243 filtered out` |
| `python3 tools/horizon.py build` (fast) | `cargo_exit: 0` |
| `cargo horizon-mod build` (content, pin crate) | `content/functionalstorage.hmod`, **55,499 B**, SHA-256 `924b07602e5436bdf17f5820d2a26b3d290bec25917cb2a7b8fd1ec24eefa677` (byte-identical to the previous artifact) |
| `python3 tools/package.py` (native) | `functionalstorage.hnmod`, **24,028 B**, SHA-256 `64b001b1dbb5f98903e1b3cc23e5090e0b9182cbcd8686e59b0388416f284321`, 26 entries |
| `.hmod` load check | shared game + `--dev-mod functionalstorage.hmod`: item and block exist, `PASS` |
| `.hmod` negative control | same game/world without `--dev-mod`: `unknown item` / `unknown block name`, `PASS` |
| `tools/e2e.sh` | **PASS, `EXIT:0`**: stores/refuses, menu withdrawal 64 → 63, left click hint + no items, hoppers, comparator + stone control, break drop + spill, relaunch 163 → 163 |
| `COUNTERFACTUAL=1 tools/e2e.sh` | **PASS, `EXIT:0`**: the same click stores nothing in a barrel |
| `NEGATIVE=1 tools/e2e.sh` | **`EXIT:1`**, `FAIL: the drawer stored 163, not 0 (the check is alive)` — fail-capable |

Evidence logs: `ports/_shared/evidence/functionalstorage/` (`horizon-check.log`,
`horizon-test.log`, `horizon-build.log`, `repin-e2e-1d63e0a.log`,
`repin-e2e-counterfactual.log`, `repin-e2e-negative.log`, `hmod-load-with.log`,
`hmod-load-without.log`).

Migration deltas at this pin are recorded in `notes.md`: `NativeScreen` gained
`own_background` (set to `false`), the embedded tests moved behind `--lib`, and
the e2e learned the barrel's reply namespace plus a relaunch-persistence phase.

The left-click take was a **0.1.0 pin block**: the take's pure decrement was
correct but the block entity write was reverted in every context tried
(`left_click_block`, the block entity tick, `player_tick`, `server_tick`,
`level_tick_post`, `native_extract_item` from `server_tick`), while the same
`mutate` from `right_click_block` persisted. **Resolved at the SDK pin
(2026-11-21):** a block-entity write from `left_click_block` persists at
`0a875da`, so 0.2.2 restores the faithful take (one item, a whole stack while
sneaking, front panel only, a 3-tick window) and the e2e asserts it. The port is
`ported` for the 1x1 drawers; the remaining scope is the other drawer families
(`notes.md` → `## Coverage`).

**Loot-table fix (2026-11-06, still in effect):** the 10 break loot tables were
in the 1.20 `conditions: [{condition: ...}]` shape, which the 26.3 parser skips;
they use the pool-level `condition: {type: ...}` form, so a broken drawer drops
itself.

Skills: superpowers/using-superpowers,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices
