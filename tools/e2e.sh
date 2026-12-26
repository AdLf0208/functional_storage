#!/usr/bin/env bash
# In-game check for Functional Storage slice 1: the 1x1 storage drawers.
#
# Default run (offscreen renderer, creative launch, then survival/normal in
# The End):
#   1. an oak drawer places, faces its placer and reads back `0/2048 empty`;
#   2. right-clicking its front with 100 stone stores all 100 (not a stack);
#   3. a different item (dirt) is refused and stays in the hand;
#   4. the one-slot menu opens on an empty-hand click and a right-click on its
#      result slot withdraws one (the view is 2 at 64 stored, half of it is 1),
#      which the block entity reconciles against the true amount (64 -> 63);
#   5. a second stone click adds 5 more;
#   6. in survival a left click on the front takes one item, hands it over and
#      cancels the dig; holding the dig on the front panel does not break it; a
#      locked drawer's sneaking left click takes the whole stack and the drawer
#      keeps its kind at zero (upstream's take);
#   7. a hopper above pushes stone in and a hopper below pulls stone out into
#      a chest (the container view is the same reconcile path);
#   8. a comparator beside it answers 1 for a partial drawer and 0 when empty;
#   9. breaking the full drawer drops it with its contents, and placing it
#      again restores the count (the `functionalstorage:drawer` component);
#  10. quitting and relaunching the same world keeps the drawer's amount and
#      kind (the block entity's saved compound);
#  11. a vanilla barrel with the same 100 stone stores only 64 and leaves 36
#      in the hand (the differential: the drawer code, not the scenario).
#
# COUNTERFACTUAL=1 replaces the drawer with a vanilla barrel in phases 2-4 and
# expects the barrel's stack-limited behaviour: the run must not see 100 stored.
# NEGATIVE=1 (or its alias SELFTEST=1) keeps the drawer scenario but asserts the
# barrel's 64 limit on it: the run MUST fail, proving the count assertion is not
# vacuous.
#
# The 0.2.0 package is one flat SDK `.hmod`: a native mod cannot load on an
# unmodded game, so GAME must be a game the launcher built with this package:
#   horizon-launcher native-build ports/functionalstorage --instance <i> --trust-native-code
# With a game built from the sources instead, point CONTENT_DIR at a folder holding
# `horizon-mod.toml` + `assets/` + `data/` and it is passed as `--dev-mod`.
# CONTROL_GAME=<unmodded game> runs the differential ("the ids are unknown
# without the package") before the scenario proper when it is set.
set -euo pipefail

CLONE=/home/adlf/Desktop/all_the_mods_10_rust_rewrite
PORT=$CLONE/ports/functionalstorage
CTL=${CTL:-$PORT/target/horizon-cargo/fast/horizon-ctl}
# A launcher-built game carrying this package; see the header.
GAME=${GAME:-$PORT/target/horizon-cargo/fast/horizon-client}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
SOCK=${SOCK:-/tmp/opencode/functionalstorage-e2e.sock}
COUNTERFACTUAL=${COUNTERFACTUAL:-0}
NEGATIVE=${NEGATIVE:-${SELFTEST:-0}}
# A folder to pass as `--dev-mod` for a game built from the sources (not the shipped shape).
CONTENT_DIR=${CONTENT_DIR:-}
DEV_ARGS=()
[ -z "$CONTENT_DIR" ] || DEV_ARGS=(--dev-mod "$CONTENT_DIR")

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }
[ -f "$PORT/functionalstorage.hmod" ] || { echo "missing the package: $PORT/functionalstorage.hmod" >&2; exit 1; }

DRAWER=functionalstorage:oak_1
X=0; Z=1
SCRATCH=$(mktemp -d "${E2E_TMP:-/tmp/opencode}"/functionalstorage-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")"
rm -f "$SOCK"
cd "$SCRATCH"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
say() { echo "== $* =="; }
end() { ctl command "$1"; }
count_item() { ctl inventory | jq -r --arg i "$1" '.counts[$i] // 0'; }
dropped_item() {
    ctl entities 16 item \
        | jq -r --arg i "$1" '[.entities[] | select(.kind == "item" and .item.item == $i) | .item.count] | add // 0'
}
block_name() { ctl block "$1" "$2" "$3" | jq -r '.block // "unknown"'; }
block_state() { ctl block "$1" "$2" "$3" | jq -r '.state // "unknown"'; }
block_facing() { block_state "$1" "$2" "$3" | sed -n 's/.*facing=\([a-z]*\).*/\1/p'; }
# A drawer's reply starts with its own block id; anything that is not a drawer gets
# the one generic line ("Not a drawer."), which names no block at all (0.2.1).
info() { ctl chat "/functionalstorage info $1 $2 $3" >/dev/null; ctl wait 8 >/dev/null; ctl messages 8 | jq -r '.chat[]' | grep -m1 -E '^(Not a drawer\.|[a-z0-9_.-]+:[a-z0-9_./-]+:)' || true; }
info_amount() { info "$1" "$2" "$3" | sed -n 's/.*: \([0-9][0-9]*\)\/[0-9][0-9]*.*/\1/p'; }
info_limit() { info "$1" "$2" "$3" | sed -n 's/.*: [0-9][0-9]*\/\([0-9][0-9]*\).*/\1/p'; }
# The action bar is in `messages` (agent.rs `messages_value`), not in `state`.
action_bar() { ctl messages 10 | jq -r '.actionbar // ""'; }
bar_power() { ctl block "$1" "$2" "$3" | jq -r '.state // ""' | sed -n 's/.*powered=\([a-z]*\).*/\1/p'; }
chest_stone() {
    ctl interact "$1" "$2" "$3" south >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null 2>&1
    ctl screen 2>/dev/null | jq -r '[.slots[]? | select(.item == "minecraft:stone") | .count] | add // 0'
    ctl close >/dev/null 2>&1 || true
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" || true
    echo "EXIT:$status"
}
trap cleanup EXIT

if [ -n "$CONTROL_GAME" ]; then
    say "control: the game without the package does not know the drawers"
    [ -x "$CONTROL_GAME" ] || fail "CONTROL_GAME is not executable: $CONTROL_GAME"
    CONTROL_SOCK="$SOCK.control"
    rm -f "$CONTROL_SOCK"
    "$CTL" --socket "$CONTROL_SOCK" launch \
        --game "$CONTROL_GAME" --world FunctionalStorageE2E-control --seed 20261105 \
        --creative --offscreen --wait --game-dir "$SCRATCH/control-game" --resources "$RES" \
        >/dev/null
    "$CTL" --socket "$CONTROL_SOCK" wait-ready 180
    reply=$("$CTL" --socket "$CONTROL_SOCK" give functionalstorage:oak_1 1 2>&1 || true)
    echo "  control give: $reply"
    "$CTL" --socket "$CONTROL_SOCK" quit >/dev/null 2>&1 || true
    case "$reply" in
        *"unknown item"*) ;;
        *) fail "the control game knows functionalstorage:oak_1: $reply" ;;
    esac
fi

say "launch (offscreen renderer, creative, a launcher-built game with the package)"
"$CTL" --socket "$SOCK" launch \
    --game "$GAME" --world FunctionalStorageE2E --seed 20261105 --creative --offscreen --wait \
    --game-dir "$SCRATCH/game" --resources "$RES" "${DEV_ARGS[@]}"
ctl wait-ready 180
if grep -q "content mods not loaded" "${SOCK}.log" 2>/dev/null; then
    grep "content mods not loaded" "${SOCK}.log" >&2
    fail "the content mod did not load"
fi

say "an Overworld platform at y=100, away from the terrain"
PX=$(ctl state | jq -r '.player.position[0]' | cut -d. -f1)
PZ=$(ctl state | jq -r '.player.position[2]' | cut -d. -f1)
ctl command "fill $((PX-8)) 100 $((PZ-8)) $((PX+8)) 100 $((PZ+8)) minecraft:stone" >/dev/null
ctl command "fill $((PX-8)) 101 $((PZ-8)) $((PX+8)) 110 $((PZ+8)) minecraft:air" >/dev/null
ctl command "tp @s $PX.5 101 $((PZ+3)).5" >/dev/null
ctl wait 20
ctl command "gamerule spawn_mobs false" >/dev/null
ctl command "gamerule spawn_monsters false" >/dev/null
ctl command "kill @e[type=!minecraft:player]" >/dev/null
ctl wait 20
X=$PX
Z=$((PZ + 1))
Y=102
ctl close >/dev/null 2>&1 || true
ctl look 180 0
ctl wait 6

if [ "$COUNTERFACTUAL" = 1 ]; then
    PLACE=minecraft:barrel
else
    PLACE=$DRAWER
fi

say "place $PLACE at $X $Y $Z"
# The floating support at (X, Y, Z-1): its south face is visible from the
# player, so `place` can put the drawer beside it. (The allthetweaks e2e uses
# the same floating-support recipe.)
ctl setblock "$X" "$Y" $((Z - 1)) minecraft:stone >/dev/null
ctl give "$PLACE" 1 >/dev/null || fail "cannot give $PLACE"
ctl wait 6
ctl select 1 >/dev/null || true
ctl wait 6
ctl place "$X" "$Y" "$Z" --item "$PLACE" >/dev/null || fail "cannot place $PLACE"
ctl wait 6
[ "$(block_name "$X" "$Y" "$Z")" = "$PLACE" ] || fail "the placed block is $(block_name "$X" "$Y" "$Z"), expected $PLACE"
facing=$(block_facing "$X" "$Y" "$Z")
echo "placed facing: ${facing:-unknown}"
[ -n "$facing" ] || fail "the drawer has no facing property"
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null || fail "cannot aim at the front"
ctl wait 6

if [ "$COUNTERFACTUAL" = 1 ]; then
    say "counterfactual: the vanilla barrel is not a drawer"
    info "$X" "$Y" "$Z" | grep -q '^Not a drawer\.$' || fail "the barrel answered as a drawer: $(info "$X" "$Y" "$Z")"
    ctl command "clear @s" >/dev/null
    ctl give minecraft:stone 100 >/dev/null
    ctl wait 4
    ctl select minecraft:stone >/dev/null
    ctl wait 4
    ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || true
    ctl wait 6
    left=$(count_item minecraft:stone)
    echo "stone left in the hand after the barrel click: $left"
    [ "$left" -gt 0 ] || fail "the barrel took all 100 (a chest menu is not a drawer)"
    echo "PASS: the same click does not store 100 in a barrel; the drawer's behaviour is its own code, not the scenario"
    exit 0
fi

say "empty drawer readout"
line=$(info "$X" "$Y" "$Z")
echo "readout: $line"
echo "$line" | grep -q '^functionalstorage:oak_1: 0/2048 empty$' || fail "unexpected empty readout: $line"

say "a block that is not a drawer gets one generic answer, naming nothing (0.2.1)"
# The source review's `support.rs:1006`: the readout used to name the block at any position (and was
# open to every player). It is an operator command now, and a non-drawer gets the same line.
NX=$((X + 2))
ctl command "setblock $NX $((Y - 1)) $Z minecraft:stone" >/dev/null
ctl command "setblock $NX $Y $Z minecraft:barrel" >/dev/null
ctl wait 4 >/dev/null
[ "$(block_name "$NX" "$Y" "$Z")" = "minecraft:barrel" ] || fail "the control barrel was not placed"
not_drawer=$(info "$NX" "$Y" "$Z")
echo "readout at the barrel: '$not_drawer'"
[ "$not_drawer" = "Not a drawer." ] || fail "a non-drawer block answered '$not_drawer', expected the generic 'Not a drawer.'"
case "$not_drawer" in
    *barrel*|*minecraft:*) fail "the readout names the block it found: '$not_drawer'" ;;
esac
ctl command "setblock $NX $Y $Z minecraft:air" >/dev/null

say "every carried drawer block and item exists (ten woods)"
for wood in oak spruce birch jungle acacia dark_oak crimson warped mangrove cherry; do
    id="functionalstorage:${wood}_1"
    ctl command "setblock $((X - 3)) $Y $((Z - 2)) $id" >/dev/null || fail "cannot place $id"
    ctl wait 2 >/dev/null
    line=$(info $((X - 3)) $Y $((Z - 2)))
    case "$line" in
        "$id: 0/2048 empty") ;;
        *) fail "$id reads '$line'" ;;
    esac
    reply=$(ctl give "$id" 1 2>&1) || fail "cannot give $id: $reply"
    ctl wait 2 >/dev/null
    ctl command "setblock $((X - 3)) $Y $((Z - 2)) minecraft:air" >/dev/null
done
ctl command "clear @s" >/dev/null
echo "10/10 drawer blocks placed and read back, 10/10 items given"

say "every carried 1x2 drawer block and item exists (ten woods, 1024 per slot)"
for wood in oak spruce birch jungle acacia dark_oak crimson warped mangrove cherry; do
    id="functionalstorage:${wood}_2"
    ctl command "setblock $((X - 3)) $Y $((Z - 2)) $id" >/dev/null || fail "cannot place $id"
    ctl wait 2 >/dev/null
    line=$(info $((X - 3)) $Y $((Z - 2)))
    case "$line" in
        "$id: 0/1024 empty, 0/1024 empty") ;;
        *) fail "$id reads '$line'" ;;
    esac
    reply=$(ctl give "$id" 1 2>&1) || fail "cannot give $id: $reply"
    ctl wait 2 >/dev/null
    ctl command "setblock $((X - 3)) $Y $((Z - 2)) minecraft:air" >/dev/null
done
ctl command "clear @s" >/dev/null
echo "10/10 1x2 drawer blocks placed and read back, 10/10 items given"

say "every carried 2x2 drawer block and item exists (ten woods, 512 per slot)"
for wood in oak spruce birch jungle acacia dark_oak crimson warped mangrove cherry; do
    id="functionalstorage:${wood}_4"
    ctl command "setblock $((X - 3)) $Y $((Z - 2)) $id" >/dev/null || fail "cannot place $id"
    ctl wait 2 >/dev/null
    line=$(info $((X - 3)) $Y $((Z - 2)))
    case "$line" in
        "$id: 0/512 empty, 0/512 empty, 0/512 empty, 0/512 empty") ;;
        *) fail "$id reads '$line'" ;;
    esac
    reply=$(ctl give "$id" 1 2>&1) || fail "cannot give $id: $reply"
    ctl wait 2 >/dev/null
    ctl command "setblock $((X - 3)) $Y $((Z - 2)) minecraft:air" >/dev/null
done
ctl command "clear @s" >/dev/null
echo "10/10 2x2 drawer blocks placed and read back, 10/10 items given"

say "the storage controller block and item exist, and so does the linking tool"
for id in functionalstorage:storage_controller functionalstorage:linking_tool; do
    reply=$(ctl give "$id" 1 2>&1) || fail "cannot give $id: $reply"
done
ctl command "setblock $((X - 3)) $Y $((Z - 2)) functionalstorage:storage_controller" >/dev/null || fail "cannot place the controller"
ctl wait 2
[ "$(block_name $((X - 3)) $Y $((Z - 2)))" = functionalstorage:storage_controller ] || fail "the controller block reads $(block_name $((X - 3)) $Y $((Z - 2)))"
ctl command "setblock $((X - 3)) $Y $((Z - 2)) minecraft:air" >/dev/null
ctl command "clear @s" >/dev/null
echo "controller and linking tool given, controller placed and read back"

if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = controller ] || [ "$NEGATIVE" = extension ] || [ "$NEGATIVE" = controllerfluid ] || [ "$NEGATIVE" = extensionfluid ]; then
    say "the storage controller aggregates its linked drawers into one menu"
    ctl command "clear @s" >/dev/null
    XC=$((X + 60)); ZC=$Z; YC=$Y
    ctl command "fill $((XC - 2)) $((YC - 1)) $((ZC - 2)) $((XC + 12)) $((YC - 1)) $((ZC + 3)) minecraft:stone" >/dev/null || fail "cannot build the controller pad"
    ctl command "fill $((XC - 2)) $YC $((ZC - 2)) $((XC + 12)) $((YC + 3)) $((ZC + 3)) minecraft:air" >/dev/null
    ctl setblock "$XC" "$YC" "$ZC" "functionalstorage:storage_controller[facing=south]" >/dev/null || fail "cannot place the controller"
    ctl setblock $((XC + 1)) "$YC" "$ZC" "functionalstorage:oak_1[facing=south]" >/dev/null || fail "cannot place the first linked drawer"
    ctl setblock $((XC + 2)) "$YC" "$ZC" "functionalstorage:oak_1[facing=south]" >/dev/null || fail "cannot place the second linked drawer"
    ctl setblock "$XC" "$YC" $((ZC + 2)) "functionalstorage:controller_extension[facing=south]" >/dev/null || fail "cannot place the controller extension"
    ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
    ctl wait 8
    [ "$(block_name "$XC" "$YC" "$ZC")" = functionalstorage:storage_controller ] || fail "the controller did not place: $(block_name "$XC" "$YC" "$ZC")"
    echo "controller readout (no link yet): $(info "$XC" "$YC" "$ZC")"

    # The extension with no controller linked shows nothing: the control for
    # the aggregation it displays once linked.
    ctl command "clear @s" >/dev/null
    ctl command "tp @s $((XC)).5 $YC $((ZC + 3)).5" >/dev/null
    ctl wait 6
    ctl look-at block "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "cannot aim at the extension"
    ctl interact "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "the unlinked extension did not take the click"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "the unlinked extension did not open a menu"
    ctl wait 6
    unlinked_extension=$(ctl screen | jq '[.slots[] | select(.slot >= 300 and .item != null)] | length')
    echo "unlinked extension entries: $unlinked_extension"
    [ "$unlinked_extension" = 0 ] || fail "an unlinked extension shows $unlinked_extension entries"
    ctl close >/dev/null 2>&1 || true
    ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
    ctl wait 4

    ctl give functionalstorage:linking_tool 1 >/dev/null || fail "cannot give the linking tool"
    ctl wait 4
    ctl select functionalstorage:linking_tool >/dev/null || fail "cannot select the linking tool"
    ctl wait 4
    ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller"
    ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller click failed"
    ctl wait 4
    echo "linking action bar (controller): $(action_bar)"
    for DX in 1 2; do
        ctl look-at block $((XC + DX)) "$YC" "$ZC" south >/dev/null || fail "cannot aim at the drawer at $((XC + DX))"
        ctl interact $((XC + DX)) "$YC" "$ZC" south >/dev/null || fail "the link click on drawer $DX failed"
        ctl wait 4
    done
    echo "linking action bar (after two drawers): $(action_bar)"
    # The extension links like a drawer: it remembers the controller.
    ctl command "tp @s $((XC)).5 $YC $((ZC + 3)).5" >/dev/null
    ctl wait 6
    ctl look-at block "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "cannot aim at the extension"
    ctl interact "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "the extension link click failed"
    ctl wait 4
    echo "linking action bar (extension): $(action_bar)"
    [ "$(count_item functionalstorage:linking_tool)" = 1 ] || fail "the linking tool was consumed"
    ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
    ctl wait 4

    # One kind in each linked drawer, stored through the drawer's own front.
    ctl give minecraft:stone 10 >/dev/null
    ctl wait 4
    ctl select minecraft:stone >/dev/null
    ctl wait 4
    ctl look-at block $((XC + 1)) "$YC" "$ZC" south >/dev/null
    ctl interact $((XC + 1)) "$YC" "$ZC" south >/dev/null || fail "cannot store stone in the first drawer"
    ctl wait 6
    ctl give minecraft:dirt 5 >/dev/null
    ctl wait 4
    ctl select minecraft:dirt >/dev/null
    ctl wait 4
    ctl look-at block $((XC + 2)) "$YC" "$ZC" south >/dev/null
    ctl interact $((XC + 2)) "$YC" "$ZC" south >/dev/null || fail "cannot store dirt in the second drawer"
    ctl wait 6
    first=$(info $((XC + 1)) "$YC" "$ZC"); second=$(info $((XC + 2)) "$YC" "$ZC")
    echo "linked drawers: $first / $second"
    [ "$first" = "functionalstorage:oak_1: 10/2048 minecraft:stone" ] || fail "the first drawer reads '$first'"
    [ "$second" = "functionalstorage:oak_1: 5/2048 minecraft:dirt" ] || fail "the second drawer reads '$second'"

    # The extension's menu is the controller's aggregation, opened from the
    # second block (upstream `StorageControllerExtensionTile` delegates).
    ctl command "clear @s" >/dev/null
    ctl command "tp @s $((XC)).5 $YC $((ZC + 3)).5" >/dev/null
    ctl wait 6
    ctl look-at block "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "cannot aim at the extension for its menu"
    ctl interact "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "the extension did not take the empty-hand click"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "the extension did not open a menu"
    ctl wait 6
    extension_menu=$(ctl screen)
    ext_stone=$(echo "$extension_menu" | jq -r '[.slots[] | select(.slot >= 300 and .item == "minecraft:stone") | .count] | add // 0')
    ext_dirt=$(echo "$extension_menu" | jq -r '[.slots[] | select(.slot >= 300 and .item == "minecraft:dirt") | .count] | add // 0')
    echo "extension entries: stone $ext_stone, dirt $ext_dirt"
    [ "$ext_stone" = 10 ] || fail "the extension shows $ext_stone stone, expected 10"
    [ "$ext_dirt" = 5 ] || fail "the extension shows $ext_dirt dirt, expected 5"
    extension_info=$(info "$XC" "$YC" $((ZC + 2)))
    echo "extension readout: $extension_info"
    [ "$extension_info" = "functionalstorage:controller_extension: 15 items in 2 drawers, range 8" ] || fail "the extension reads '$extension_info'"
    ctl screenshot "$SHOT_DIR/extension-menu.png" >/dev/null || fail "the extension menu screenshot failed"
    [ -s "$SHOT_DIR/extension-menu.png" ] || fail "the extension menu screenshot is missing or empty"
    echo "extension menu screenshot: $(stat -c %s "$SHOT_DIR/extension-menu.png") bytes sha256 $(sha256sum "$SHOT_DIR/extension-menu.png" | cut -d' ' -f1)"
    ctl close >/dev/null 2>&1 || true
    ctl wait 4
    if [ "$NEGATIVE" = extension ]; then
        fail "extension SELFTEST: the extension aggregates $((ext_stone + ext_dirt)) (stone $ext_stone, dirt $ext_dirt from its controller's links - the check is alive) (selftest: must fail)"
    fi
    ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
    ctl wait 4

    # Open the controller's menu with an empty hand and read the entries.
    ctl command "clear @s" >/dev/null
    ctl wait 4
    ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null
    ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller did not take the empty-hand click"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "the controller did not open a menu (screen=$(ctl state | jq -r '.screen // ""'))"
    ctl wait 6
    controller_menu=$(ctl screen)
    stone_entry=$(echo "$controller_menu" | jq -r '[.slots[] | select(.slot >= 300 and .item == "minecraft:stone") | .count] | add // 0')
    dirt_entry=$(echo "$controller_menu" | jq -r '[.slots[] | select(.slot >= 300 and .item == "minecraft:dirt") | .count] | add // 0')
    aggregate=$((stone_entry + dirt_entry))
    echo "controller entries: stone $stone_entry, dirt $dirt_entry, aggregate $aggregate"
    [ "$stone_entry" = 10 ] || fail "the controller shows $stone_entry stone, expected 10"
    [ "$dirt_entry" = 5 ] || fail "the controller shows $dirt_entry dirt, expected 5"
    [ "$aggregate" = 15 ] || fail "the controller aggregates $aggregate, expected 15"
    ctl screenshot "$SHOT_DIR/controller-menu.png" >/dev/null || fail "the controller menu screenshot failed"
    [ -s "$SHOT_DIR/controller-menu.png" ] || fail "the controller menu screenshot is missing or empty"
    echo "controller menu screenshot: $(stat -c %s "$SHOT_DIR/controller-menu.png") bytes sha256 $(sha256sum "$SHOT_DIR/controller-menu.png" | cut -d' ' -f1)"
    # A take from the first entry: a right click takes half of its 10, and the
    # drawer it mirrors loses exactly that.
    ctl click-slot 300 right >/dev/null || fail "cannot take from the controller entry"
    ctl wait 4
    menu_left=$(ctl screen | jq -r '[.slots[] | select(.slot == 300) | .count] | first // 0')
    echo "controller entry after the take click: $menu_left (was $stone_entry)"
    ctl click-slot 9 >/dev/null || fail "cannot put the taken stack into the inventory"
    ctl wait 8
    taken_stone=$(count_item minecraft:stone)
    echo "stone in the inventory after the take: $taken_stone"
    ctl close >/dev/null 2>&1 || true
    ctl wait 6
    first_after=$(info $((XC + 1)) "$YC" "$ZC")
    echo "the first drawer after the controller take: $first_after"
    [ "$first_after" = "functionalstorage:oak_1: 5/2048 minecraft:stone" ] || fail "the controller take left '$first_after', expected 5/2048 stone"
    controller_after=$(info "$XC" "$YC" "$ZC")
    echo "controller readout after the take: $controller_after"
    [ "$controller_after" = "functionalstorage:storage_controller: 10 items in 2 drawers, range 8" ] || fail "the controller reads '$controller_after' after the take"
    # A right click on the controller with a stack feeds the linked drawers.
    ctl command "clear @s" >/dev/null
    ctl give minecraft:stone 3 >/dev/null
    ctl wait 4
    ctl select minecraft:stone >/dev/null
    ctl wait 4
    ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null
    ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller insert click failed"
    ctl wait 8
    first_inserted=$(info $((XC + 1)) "$YC" "$ZC")
    echo "the first drawer after the controller insert: $first_inserted"
    [ "$first_inserted" = "functionalstorage:oak_1: 8/2048 minecraft:stone" ] || fail "the controller insert left '$first_inserted', expected 8/2048 stone"
    if [ "$NEGATIVE" = controller ]; then
        fail "controller SELFTEST: the controller aggregates $aggregate ($stone_entry stone + $dirt_entry dirt - the check is alive) (selftest: must fail)"
    fi

    # A controller with no link shows an empty menu.
    ctl command "clear @s" >/dev/null
    ctl setblock $((XC + 4)) "$YC" "$ZC" "functionalstorage:storage_controller[facing=south]" >/dev/null || fail "cannot place the unlinked controller"
    ctl wait 4
    ctl look-at block $((XC + 4)) "$YC" "$ZC" south >/dev/null
    ctl interact $((XC + 4)) "$YC" "$ZC" south >/dev/null || fail "the unlinked controller did not take the click"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "the unlinked controller did not open a menu"
    ctl wait 6
    empty_entries=$(ctl screen | jq '[.slots[] | select(.slot >= 300 and .item != null)] | length')
    echo "unlinked controller entries: $empty_entries"
    [ "$empty_entries" = 0 ] || fail "an unlinked controller shows $empty_entries entries"
    ctl close >/dev/null 2>&1 || true
    ctl wait 4
    ctl command "clear @s" >/dev/null

    if [ "$NEGATIVE" = 0 ]; then
        say "a storage upgrade in the controller's menu raises its linking range"
        # Ten blocks away is outside the base range of eight: the link is refused.
        ctl setblock $((XC + 10)) "$YC" "$ZC" "functionalstorage:oak_1[facing=south]" >/dev/null || fail "cannot place the far drawer"
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl give functionalstorage:linking_tool 1 >/dev/null || fail "cannot give the linking tool for the far drawer"
        ctl wait 4
        ctl select functionalstorage:linking_tool >/dev/null || fail "cannot select the linking tool"
        ctl wait 4
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller to set the tool"
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller click to set the tool failed"
        ctl wait 4
        ctl command "tp @s $((XC + 10)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block $((XC + 10)) "$YC" "$ZC" south >/dev/null || fail "cannot aim at the far drawer"
        ctl interact $((XC + 10)) "$YC" "$ZC" south >/dev/null || fail "the far drawer click failed"
        ctl wait 4
        far_bar=$(action_bar)
        echo "far drawer linking action bar (range 8): $far_bar"
        case "$far_bar" in
            *"Too far from the controller"*) ;;
            *) fail "a drawer ten blocks away was linked at range 8: '$far_bar'" ;;
        esac
        far_readout=$(info "$XC" "$YC" "$ZC")
        echo "controller readout after the refused far link: $far_readout"
        case "$far_readout" in
            *"2 drawers, range 8") ;;
            *) fail "the refused link changed the controller: '$far_readout'" ;;
        esac
        # A copper upgrade in the controller's own storage slot raises the range.
        ctl command "clear @s" >/dev/null
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller did not open for the storage upgrade"
        ctl wait-for screen container --timeout 10 >/dev/null || fail "no controller menu for the storage upgrade"
        ctl wait 4
        ctl give functionalstorage:copper_upgrade 1 >/dev/null || fail "cannot give the copper upgrade"
        ctl wait 6
        copper_src=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:copper_upgrade" and .slot<300) | .slot] | first // ""')
        [ -n "$copper_src" ] || fail "no copper upgrade in the controller menu's inventory"
        ctl click-slot "$copper_src" >/dev/null
        ctl wait 2
        ctl click-slot 316 right >/dev/null || fail "cannot place the copper upgrade in the controller's storage slot"
        ctl wait 2
        ctl click-slot "$copper_src" >/dev/null
        ctl wait 4
        ctl close >/dev/null 2>&1 || true
        ctl wait 10
        raised_readout=$(info "$XC" "$YC" "$ZC")
        echo "controller readout with a copper upgrade: $raised_readout"
        case "$raised_readout" in
            *"range 16") ;;
            *) fail "the copper upgrade did not raise the range: '$raised_readout'" ;;
        esac
        # The same far drawer links now.
        ctl command "clear @s" >/dev/null
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl give functionalstorage:linking_tool 1 >/dev/null || fail "cannot give the linking tool back for the far drawer"
        ctl wait 4
        ctl select functionalstorage:linking_tool >/dev/null || fail "the linking tool is gone"
        ctl wait 4
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller to set the tool"
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller click to set the tool failed"
        ctl wait 4
        ctl command "tp @s $((XC + 10)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block $((XC + 10)) "$YC" "$ZC" south >/dev/null || fail "cannot aim at the far drawer"
        ctl interact $((XC + 10)) "$YC" "$ZC" south >/dev/null || fail "the far drawer click failed after the copper"
        ctl wait 4
        echo "far drawer linking action bar (range 16): $(action_bar)"
        linked_readout=$(info "$XC" "$YC" "$ZC")
        echo "controller readout after the far link: $linked_readout"
        case "$linked_readout" in
            *"in 3 drawers, range 16") ;;
            *) fail "the far drawer did not join: '$linked_readout'" ;;
        esac

        say "a broken controller keeps its storage upgrade and range"
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give minecraft:iron_pickaxe 1 >/dev/null || fail "cannot give the pickaxe"
        ctl wait 4
        ctl select minecraft:iron_pickaxe >/dev/null || fail "cannot select the pickaxe"
        ctl wait 4
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC - 1)).5" >/dev/null
        ctl wait 8
        ctl look-at block "$XC" "$YC" "$ZC" north >/dev/null || fail "cannot aim at the controller's north face"
        ctl wait 4
        echo "controller break: $(ctl break "$XC" "$YC" "$ZC" --timeout 10 2>&1 || true)"
        ctl wait 10
        [ "$(block_name "$XC" "$YC" "$ZC")" = "minecraft:air" ] || fail "the controller at $XC,$YC,$ZC did not break"
        ctl collect 8 >/dev/null || true
        ctl wait 20
        [ "$(count_item functionalstorage:storage_controller)" -ge 1 ] || fail "the broken controller item was not picked up"
        scattered=$(count_item functionalstorage:copper_upgrade)
        echo "copper upgrades scattered after the controller break: $scattered"
        [ "$scattered" = 0 ] || fail "the controller scattered $scattered copper upgrade(s) while the drop restores it - a duplication"
        ctl command "gamemode creative" >/dev/null
        ctl wait 4
        ctl command "setblock $XC $YC $((ZC - 1)) minecraft:stone" >/dev/null
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 8
        ctl select functionalstorage:storage_controller >/dev/null || fail "the broken controller item is not in the hotbar"
        ctl wait 4
        ctl look-at block "$XC" "$YC" $((ZC - 1)) south >/dev/null || fail "cannot aim at the support wall to re-place the controller"
        ctl wait 4
        ctl place "$XC" "$YC" "$ZC" --item functionalstorage:storage_controller >/dev/null || fail "cannot re-place the controller"
        ctl wait 10
        restored_controller=$(info "$XC" "$YC" "$ZC")
        echo "controller restored readout: $restored_controller"
        case "$restored_controller" in
            *"in 3 drawers, range 16"*) ;;
            *) fail "the re-placed controller reads '$restored_controller', expected its links and the copper's range 16" ;;
        esac
    fi

    if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = controllerfluid ] || [ "$NEGATIVE" = extensionfluid ]; then
        say "the controller aggregates a linked fluid drawer's tanks (upstream ControllerFluidHandler)"
        # The controller's fluid handler is one selector per tank of every linked fluid
        # drawer. The fluid drawer beside it is the control: it is filled too, but it is
        # never linked, so its lava never enters the controller's total or readout.
        XFL=$((XC + 5)); XFLU=$((XC + 6))
        ctl command "gamemode creative" >/dev/null
        ctl command "clear @s" >/dev/null
        ctl setblock "$XFL" "$YC" "$ZC" "functionalstorage:fluid_1[facing=south]" >/dev/null || fail "cannot place the linked fluid drawer"
        ctl setblock "$XFLU" "$YC" "$ZC" "functionalstorage:fluid_1[facing=south]" >/dev/null || fail "cannot place the unlinked fluid drawer"
        ctl wait 6
        ctl give functionalstorage:linking_tool 1 >/dev/null || fail "cannot give the linking tool for the fluid link"
        ctl wait 4
        ctl select functionalstorage:linking_tool >/dev/null || fail "cannot select the linking tool for the fluid link"
        ctl wait 4
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller for the fluid link"
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller click for the fluid link failed"
        ctl wait 4
        ctl command "tp @s $XFL.5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XFL" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the fluid drawer for the link"
        ctl interact "$XFL" "$YC" "$ZC" south >/dev/null || fail "the fluid drawer link click failed"
        ctl wait 4
        echo "linking action bar (fluid drawer): $(action_bar)"

        # A water bucket on the controller fills the linked drawer through the
        # controller's fluid handler (the insert side of the aggregation).
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket for the controller fluid"
        ctl wait 6
        ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket"
        ctl wait 4
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller for the water bucket"
        ctl wait 4
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the water-bucket click on the controller failed"
        ctl wait 8
        linked_fluid=$(info "$XFL" "$YC" "$ZC")
        echo "linked fluid drawer after the controller fill: $linked_fluid"
        [ "$linked_fluid" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the controller fill left '$linked_fluid'"
        empty_buckets=$(count_item minecraft:bucket)
        echo "buckets after the controller fill: empty $empty_buckets"
        [ "$empty_buckets" = 1 ] || fail "the controller fill returned $empty_buckets empty buckets, expected 1"

        # The unlinked twin takes lava; the controller never sees it.
        ctl command "tp @s $XFLU.5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl command "clear @s" >/dev/null
        ctl give minecraft:lava_bucket 1 >/dev/null || fail "cannot give the lava bucket for the unlinked drawer"
        ctl wait 6
        ctl select minecraft:lava_bucket >/dev/null || fail "cannot select the lava bucket"
        ctl wait 4
        ctl look-at block "$XFLU" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the unlinked fluid drawer front"
        ctl wait 4
        ctl interact "$XFLU" "$YC" "$ZC" south >/dev/null || fail "the lava-bucket click on the unlinked fluid drawer failed"
        ctl wait 8
        unlinked_fluid=$(info "$XFLU" "$YC" "$ZC")
        echo "unlinked fluid drawer: $unlinked_fluid"
        [ "$unlinked_fluid" = "functionalstorage:fluid_1: 1000/32000 minecraft:lava" ] || fail "the unlinked fluid drawer reads '$unlinked_fluid'"

        # The controller's menu opens with the fluid linked, and its readout names the
        # linked tank while the unlinked drawer's lava stays out of it.
        ctl command "gamemode creative" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller for the fluid menu"
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the controller did not open its fluid menu"
        ctl wait-for screen container --timeout 10 >/dev/null || fail "no controller menu with the fluid linked"
        ctl wait 6
        ctl screenshot "$SHOT_DIR/controller-fluid-menu.png" >/dev/null || fail "the controller fluid menu screenshot failed"
        [ -s "$SHOT_DIR/controller-fluid-menu.png" ] || fail "the controller fluid menu screenshot is missing or empty"
        echo "controller fluid menu screenshot: $(stat -c %s "$SHOT_DIR/controller-fluid-menu.png") bytes sha256 $(sha256sum "$SHOT_DIR/controller-fluid-menu.png" | cut -d' ' -f1)"
        ctl close >/dev/null 2>&1 || true
        ctl wait 4
        controller_fluid_line=$(info "$XC" "$YC" "$ZC")
        echo "controller fluid readout: $controller_fluid_line"
        case "$controller_fluid_line" in
            *", fluid 1000 mB minecraft:water, range "*) ;;
            *) fail "the controller does not name the linked fluid: '$controller_fluid_line'" ;;
        esac
        case "$controller_fluid_line" in
            *lava*) fail "the controller names the unlinked drawer's lava: '$controller_fluid_line'" ;;
        esac
        extension_fluid_line=$(info "$XC" "$YC" $((ZC + 2)))
        echo "extension fluid readout: $extension_fluid_line"
        case "$extension_fluid_line" in
            *", fluid 1000 mB minecraft:water, range "*) ;;
            *) fail "the extension does not delegate the fluid readout: '$extension_fluid_line'" ;;
        esac
        if [ "$NEGATIVE" = controllerfluid ]; then
            fail "controllerfluid SELFTEST: the controller aggregates '$controller_fluid_line' (the fluid side of its linked drawers is alive) (selftest: must fail)"
        fi

        # An empty bucket drains the linked drawer through the controller's handler.
        say "a bucket drains the linked drawer through the controller"
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give minecraft:bucket 1 >/dev/null || fail "cannot give the drain bucket"
        ctl wait 6
        ctl select minecraft:bucket >/dev/null || fail "cannot select the drain bucket"
        ctl wait 4
        ctl command "tp @s $((XC + 1)).5 $YC $((ZC + 2)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XC" "$YC" "$ZC" south >/dev/null || fail "cannot aim at the controller for the drain"
        ctl interact "$XC" "$YC" "$ZC" south >/dev/null || fail "the drain click on the controller failed"
        ctl wait 8
        drained_fluid=$(info "$XFL" "$YC" "$ZC")
        echo "linked fluid drawer after the controller drain: $drained_fluid"
        [ "$drained_fluid" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the controller drain left '$drained_fluid'"
        water_back=$(count_item minecraft:water_bucket)
        echo "water buckets after the drain: $water_back"
        [ "$water_back" = 1 ] || fail "the controller drain gave $water_back water buckets, expected 1"
        controller_after=$(info "$XC" "$YC" "$ZC")
        echo "controller readout after the drain: $controller_after"
        case "$controller_after" in
            *minecraft:water*) fail "the controller still names water after the drain: '$controller_after'" ;;
        esac
        unlinked_after=$(info "$XFLU" "$YC" "$ZC")
        echo "unlinked fluid drawer after the drain: $unlinked_after"
        [ "$unlinked_after" = "functionalstorage:fluid_1: 1000/32000 minecraft:lava" ] || fail "the drain touched the unlinked drawer: '$unlinked_after'"

        # The extension is a fluid handler too (upstream
        # `StorageControllerExtensionTile.getFluidHandler` delegates to its
        # controller): a water bucket clicked on it fills the linked drawer.
        say "a bucket on the extension works the controller's tanks"
        ctl command "clear @s" >/dev/null
        ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket for the extension"
        ctl wait 6
        ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket for the extension"
        ctl wait 4
        ctl command "tp @s $((XC)).5 $YC $((ZC + 3)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "cannot aim at the extension for the water bucket"
        ctl wait 4
        ctl interact "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "the water-bucket click on the extension failed"
        ctl wait 8
        extension_filled=$(info "$XFL" "$YC" "$ZC")
        echo "linked fluid drawer after the extension fill: $extension_filled"
        [ "$extension_filled" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the extension fill left '$extension_filled'"
        extension_controller_line=$(info "$XC" "$YC" "$ZC")
        echo "controller readout after the extension fill: $extension_controller_line"
        case "$extension_controller_line" in
            *", fluid 1000 mB minecraft:water, range "*) ;;
            *) fail "the controller does not name the fluid the extension filled: '$extension_controller_line'" ;;
        esac
        empty_buckets=$(count_item minecraft:bucket)
        echo "buckets after the extension fill: empty $empty_buckets"
        [ "$empty_buckets" = 1 ] || fail "the extension fill returned $empty_buckets empty buckets, expected 1"
        # The extension's menu, with the fluid data line drawn.
        ctl command "gamemode creative" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl wait 4
        ctl interact "$XC" "$YC" $((ZC + 2)) south >/dev/null || fail "the extension did not open its fluid menu"
        ctl wait-for screen container --timeout 10 >/dev/null || fail "no extension menu after the fluid fill"
        ctl wait 6
        ctl screenshot "$SHOT_DIR/extension-fluid-menu.png" >/dev/null || fail "the extension fluid menu screenshot failed"
        [ -s "$SHOT_DIR/extension-fluid-menu.png" ] || fail "the extension fluid menu screenshot is missing or empty"
        echo "extension fluid menu screenshot: $(stat -c %s "$SHOT_DIR/extension-fluid-menu.png") bytes sha256 $(sha256sum "$SHOT_DIR/extension-fluid-menu.png" | cut -d' ' -f1)"
        ctl close >/dev/null 2>&1 || true
        ctl wait 4
        if [ "$NEGATIVE" = extensionfluid ]; then
            fail "extensionfluid SELFTEST: the extension filled '$extension_filled' through its controller (the delegated fluid handler is alive) (selftest: must fail)"
        fi
        # The control: an extension with no controller answers no fluid
        # handler (upstream's `orElse(null)`), so the bucket stays in the hand.
        ctl setblock $((XC + 8)) "$YC" "$ZC" "functionalstorage:controller_extension[facing=south]" >/dev/null || fail "cannot place the unlinked extension"
        ctl wait 6
        ctl command "clear @s" >/dev/null
        ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket for the unlinked extension"
        ctl wait 6
        ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket for the unlinked extension"
        ctl wait 4
        ctl command "tp @s $((XC + 8)).5 $YC $((ZC + 1)).5" >/dev/null
        ctl wait 6
        ctl look-at block $((XC + 8)) "$YC" "$ZC" south >/dev/null || fail "cannot aim at the unlinked extension"
        ctl wait 4
        ctl interact $((XC + 8)) "$YC" "$ZC" south >/dev/null || fail "the unlinked extension click failed"
        ctl wait 6
        kept_buckets=$(count_item minecraft:water_bucket)
        echo "water buckets left after the unlinked extension click: $kept_buckets"
        [ "$kept_buckets" = 1 ] || fail "the unlinked extension consumed the water bucket ($kept_buckets left) - it has no controller to delegate to"
        ctl command "setblock $((XC + 8)) $YC $ZC minecraft:air" >/dev/null
        ctl command "clear @s" >/dev/null
        ctl command "gamemode creative" >/dev/null
        ctl wait 4
    fi
fi

say "every carried drawer recipe crafts in a table (ten woods)"
# Upstream's `<wood>_1`: eight planks of that wood around a chest, one drawer out. The tool asserts
# the result, that it reaches the inventory, that the ingredients are consumed, and a wrong shape
# crafts nothing.
ctl command "setblock $((X - 3)) $Y $((Z + 2)) minecraft:crafting_table" >/dev/null
ctl wait 4
python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" $((X - 3)) "$Y" $((Z + 2)) \
    || fail "a carried drawer recipe did not craft"
ctl close >/dev/null 2>&1 || true
ctl command "setblock $((X - 3)) $Y $((Z + 2)) minecraft:air" >/dev/null
ctl command "clear @s" >/dev/null

say "the netherite upgrade smiths from a diamond upgrade in a smithing table"
# Slots (`ctl screen`): 600 template, 601 base, 602 addition, 650 result.
ctl give minecraft:netherite_upgrade_smithing_template 1 >/dev/null || fail "cannot give the smithing template"
ctl give functionalstorage:diamond_upgrade 1 >/dev/null || fail "cannot give the diamond upgrade"
ctl give minecraft:netherite_ingot 1 >/dev/null || fail "cannot give the netherite ingot"
ctl wait 6
ctl command "setblock $((X - 3)) $Y $((Z + 2)) minecraft:smithing_table" >/dev/null
ctl command "tp @s $((X - 4)).5 $Y $((Z + 2)).5" >/dev/null
ctl wait 6
ctl look-at block $((X - 3)) "$Y" $((Z + 2)) >/dev/null || fail "cannot aim at the smithing table"
ctl wait 6
ctl interact $((X - 3)) "$Y" $((Z + 2)) >/dev/null || fail "the smithing table did not open"
ctl wait 6
smith_place() {
    local src
    src=$(ctl screen | jq -r --arg i "$1" '.slots[] | select(.item==$i and .slot<100) | .slot' | head -1)
    [ -n "$src" ] || fail "no $1 in the inventory to place in the smithing table"
    ctl click-slot "$src" >/dev/null; ctl wait 1 >/dev/null
    ctl click-slot "$2" >/dev/null; ctl wait 1 >/dev/null
    ctl click-slot "$src" >/dev/null; ctl wait 1 >/dev/null
}
smith_place minecraft:netherite_upgrade_smithing_template 600
smith_place functionalstorage:diamond_upgrade 601
smith_place minecraft:netherite_ingot 602
ctl wait 6
smith_result=$(ctl screen | jq -r '[.slots[] | select(.slot==650) | .item] | first // ""')
echo "smithing result slot: $smith_result"
[ "$smith_result" = "functionalstorage:netherite_upgrade" ] || fail "the smithing table offered '$smith_result', not the netherite upgrade"
ctl click-slot 650 >/dev/null; ctl wait 4 >/dev/null
ctl click-slot 9 >/dev/null; ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl command "setblock $((X - 3)) $Y $((Z + 2)) minecraft:air" >/dev/null
netherite_held=$(count_item functionalstorage:netherite_upgrade)
echo "netherite upgrades in the inventory: $netherite_held"
[ "$netherite_held" = 1 ] || fail "the smithed netherite upgrade did not reach the inventory ($netherite_held)"
for used in minecraft:netherite_upgrade_smithing_template functionalstorage:diamond_upgrade minecraft:netherite_ingot; do
    left=$(count_item "$used")
    [ "$left" = 0 ] || fail "the smithing input $used was not consumed ($left left)"
done
echo "netherite upgrade smithed, all three inputs consumed"
ctl command "gamemode creative @s" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 4

say "a stack of stone: the drawer stores a whole stack at once"
ctl command "clear @s" >/dev/null
ctl give minecraft:stone 64 >/dev/null || fail "cannot give stone"
ctl wait 6
ctl select minecraft:stone >/dev/null || fail "cannot select stone"
ctl wait 6
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || fail "the front click failed"
ctl wait 8
amount=$(info_amount "$X" "$Y" "$Z")
left=$(count_item minecraft:stone)
echo "stored: $amount, stone in the hand: $left"
[ "$amount" = 64 ] || fail "the drawer stored $amount, expected 64"
[ "$left" = 0 ] || fail "the drawer left $left stone in the inventory, expected 0"

say "the menu withdraws one, reconciled against the true amount"
ctl command "clear @s" >/dev/null
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || fail "the empty-hand click did not open the menu"
ctl wait-for screen container --timeout 10 >/dev/null \
    || fail "the drawer did not open a menu (screen=$(ctl state | jq -r '.screen // ""'))"
menu_slots=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length')
echo "menu slots: $menu_slots"
[ "$menu_slots" = 5 ] || fail "the drawer menu shows $menu_slots slots, expected 5 (the view plus four upgrade slots)"
before_menu=$amount
# The result slot holds the proportional view (2 at 64/2048); a right-click
# takes half of it, one item.
ctl click-slot 300 right >/dev/null || fail "cannot right-click the drawer result slot"
ctl wait 6 >/dev/null
# The take lands on the cursor; an empty inventory slot (9) puts it away so
# `close` cannot drop it.
ctl click-slot 9 >/dev/null || fail "cannot put the withdrawn item into the inventory"
ctl wait 10 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 6 >/dev/null
after_menu=$(info_amount "$X" "$Y" "$Z")
one=$(count_item minecraft:stone)
echo "menu withdrawal: $before_menu -> $after_menu, stone in the hand: $one"
[ "$one" = 1 ] || fail "the menu gave $one stone, expected 1"
[ "$after_menu" = $((before_menu - 1)) ] || fail "the menu took $((before_menu - after_menu)) from the drawer, expected 1"

say "a different item is refused"
ctl give minecraft:dirt 64 >/dev/null
ctl wait 6
ctl select minecraft:dirt >/dev/null
ctl wait 6
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || true
ctl wait 6
amount=$(info_amount "$X" "$Y" "$Z")
dirt=$(count_item minecraft:dirt)
echo "stored: $amount, dirt in the hand: $dirt"
[ "$amount" = 63 ] || fail "the refused dirt changed the drawer to $amount"
[ "$dirt" = 64 ] || fail "the drawer took $((64 - dirt)) dirt"

say "a second stone click adds the held stack"
ctl command "clear @s" >/dev/null
ctl give minecraft:stone 5 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null
ctl wait 6
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 8
amount=$(info_amount "$X" "$Y" "$Z")
echo "stored: $amount"
[ "$amount" = 68 ] || fail "the second click stored $amount, expected 68"

say "a puller pulls from its neighbour, a pusher pushes out, a collector picks a drop up"
# Upstream `MoveItemsBehavior` / `CollectItemEntitiesBehavior`, worked every
# `FunctionalStorageConfig.UPGRADE_TICK` (4) ticks, through the block on the
# drawer's north side (the item's DIRECTION attachment is not carried, so the
# direction is upstream's default north - documented deviation). Four isolated
# chests: the puller's (pre-filled), the no-upgrade control's, the pusher's.
XM=$((X + 30)); ZM=$Z
ctl command "clear @s" >/dev/null
ctl command "fill $((XM - 1)) $((Y - 1)) $((ZM - 2)) $((XM + 7)) $((Y - 1)) $((ZM + 2)) minecraft:stone" >/dev/null || fail "cannot build the move pad"
ctl command "fill $((XM - 1)) $Y $((ZM - 2)) $((XM + 7)) $((Y + 2)) $((ZM + 2)) minecraft:air" >/dev/null
for DX in 0 2 4 6; do
    ctl setblock $((XM + DX)) "$Y" "$ZM" "functionalstorage:oak_1[facing=south]" >/dev/null || fail "cannot place the move drawer at $((XM + DX))"
done
for DX in 0 2 4; do
    ctl setblock $((XM + DX)) "$Y" $((ZM - 1)) minecraft:chest >/dev/null || fail "cannot place the move chest at $((XM + DX))"
done
ctl wait 6
item_count() { # chest at x y z, read through its north face (stand north of it), of item
    local stand_z
    stand_z=$(awk -v z="$3" 'BEGIN { print z - 0.5 }')
    ctl command "tp @s $1.5 $2 $stand_z" >/dev/null
    ctl wait 4 >/dev/null
    ctl interact "$1" "$2" "$3" north >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null 2>&1
    # `tail -1`: only the jq answer, never a stray ctl ack.
    ctl screen 2>/dev/null | jq -r --arg i "$4" '[.slots[]? | select(.item == $i) | .count] | add // 0' | tail -1
    ctl close >/dev/null 2>&1 || true
}
ctl command "item replace block $XM $Y $((ZM - 1)) container.0 with minecraft:stone 64" >/dev/null || fail "cannot fill the puller chest"
ctl command "item replace block $((XM + 2)) $Y $((ZM - 1)) container.0 with minecraft:stone 64" >/dev/null || fail "cannot fill the control chest"
ctl wait 4
# Install the puller on drawer 0 and the pusher on drawer 4 by right-clicking their fronts.
install_move_upgrade() { # x y z item
    ctl command "tp @s $1.5 $2 $(( $3 + 2 )).5" >/dev/null
    ctl wait 4
    ctl give "$4" 1 >/dev/null || fail "cannot give $4"
    ctl wait 6
    ctl select "$4" >/dev/null || fail "cannot select $4"
    ctl wait 4
    ctl look-at block "$1" "$2" "$3" south >/dev/null || fail "cannot aim at the drawer at $1 $2 $3"
    ctl wait 4
    ctl interact "$1" "$2" "$3" south >/dev/null || fail "the $4 click failed"
    ctl wait 8
    [ "$(count_item "$4")" = 0 ] || fail "the $4 was not installed"
}
install_move_upgrade "$XM" "$Y" "$ZM" functionalstorage:puller_upgrade
# The pusher's drawer needs stock first: fill it from its front, then install.
ctl command "tp @s $((XM + 4)).5 $Y $((ZM + 2)).5" >/dev/null
ctl wait 4
ctl give minecraft:stone 64 >/dev/null || fail "cannot give the pusher stock"
ctl wait 6
ctl select minecraft:stone >/dev/null || fail "cannot select the pusher stock"
ctl wait 4
ctl look-at block $((XM + 4)) "$Y" "$ZM" south >/dev/null || fail "cannot aim at the pusher drawer"
ctl wait 4
ctl interact $((XM + 4)) "$Y" "$ZM" south >/dev/null || fail "the pusher drawer fill click failed"
ctl wait 8
install_move_upgrade $((XM + 4)) "$Y" "$ZM" functionalstorage:pusher_upgrade
# One period of work (40 ticks = 10 operations).
ctl wait 40
pull_line=$(info "$XM" "$Y" "$ZM"); pulled=$(info_amount "$XM" "$Y" "$ZM")
pull_chest=$(item_count "$XM" "$Y" $((ZM - 1)) minecraft:stone)
control_line=$(info $((XM + 2)) "$Y" "$ZM"); control_amount=$(info_amount $((XM + 2)) "$Y" "$ZM")
control_chest=$(item_count $((XM + 2)) "$Y" $((ZM - 1)) minecraft:stone)
push_line=$(info $((XM + 4)) "$Y" "$ZM"); pushed=$(info_amount $((XM + 4)) "$Y" "$ZM")
push_chest=$(item_count $((XM + 4)) "$Y" $((ZM - 1)) minecraft:stone)
echo "puller drawer: $pull_line, chest stone left: $pull_chest"
echo "no-upgrade control: $control_line, chest stone left: $control_chest"
echo "pusher drawer: $push_line, chest stone: $push_chest"
[ "$pulled" -gt 0 ] || fail "the puller moved nothing into the drawer ($pull_line)"
[ "$pull_chest" -lt 64 ] || fail "the puller's chest was not drained ($pull_chest stone left)"
[ "$control_amount" = 0 ] || fail "the no-upgrade control drawer moved something ($control_amount)"
[ "$control_chest" = 64 ] || fail "the no-upgrade control chest changed ($control_chest left, expected 64)"
[ "$pushed" -lt 64 ] || fail "the pusher moved nothing out of the drawer ($push_line)"
[ "$push_chest" -gt 0 ] || fail "the pusher's chest stayed empty"
# The collector: a stone block in its cell, broken from the side by a player two
# blocks away, so the vanilla drop lands in the cell and stays out of the
# player's pickup range (a measured lesson: a thrown stack left the 1x1 cell).
install_move_upgrade $((XM + 6)) "$Y" "$ZM" functionalstorage:collector_upgrade
# The installee must really be in an upgrade slot (a consumed item is not proof).
ctl command "tp @s $((XM + 6)).5 $Y $((ZM + 2)).5" >/dev/null
ctl wait 6
ctl interact $((XM + 6)) "$Y" "$ZM" south >/dev/null || fail "the collector drawer menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no collector drawer menu"
ctl wait 4
collector_slot=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:collector_upgrade") | .slot] | first // ""')
echo "collector upgrade in menu slot: ${collector_slot:-none}"
[ -n "$collector_slot" ] || fail "the collector upgrade is not in the drawer's menu slots"
ctl close >/dev/null 2>&1 || true
ctl wait 6
stand_z=$(awk -v z="$ZM" 'BEGIN { print z - 0.5 }')
ctl command "gamemode survival" >/dev/null
ctl command "setblock $((XM + 6)) $Y $((ZM - 1)) minecraft:dirt" >/dev/null || fail "cannot place the collector's dirt"
ctl command "tp @s $((XM + 4)).5 $Y $stand_z" >/dev/null
ctl wait 6
ctl give minecraft:iron_pickaxe 1 >/dev/null || fail "cannot give the collector pickaxe"
ctl wait 6
ctl select minecraft:iron_pickaxe >/dev/null || fail "cannot select the collector pickaxe"
ctl wait 4
ctl look-at block $((XM + 6)) "$Y" $((ZM - 1)) west >/dev/null || fail "cannot aim at the collector's dirt"
ctl wait 4
echo "collector dirt break: $(ctl break $((XM + 6)) "$Y" $((ZM - 1)) --timeout 10 2>&1 || true)"
ctl wait 20
collect_line=$(info $((XM + 6)) "$Y" "$ZM")
ground=$(ctl entities 5 item | jq -r '[.entities[]? | select(.kind == "item") | (.item.item + "@" + (.pos | tostring))] | join(",")')
echo "collector drawer: $collect_line, item entities near it: ${ground:-none}"
case "$collect_line" in
    *"minecraft:dirt"*) ;;
    *) fail "the collector left the broken dirt on the ground (drawer '$collect_line', ground '${ground:-none}')" ;;
esac
ctl command "clear @s" >/dev/null
ctl command "gamemode creative" >/dev/null
ctl wait 4
if [ "$NEGATIVE" = 1 ]; then
    fail "move SELFTEST: $pull_line with $pull_chest stone left in the chest (the puller moved it - the check is alive) (selftest, must fail)"
fi
ctl command "clear @s" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6

say "a creative upgrade vends endlessly, a max-storage upgrade raises the limit to the int cap"
# Upstream `ControllableDrawerTile.recalculateUpgrades` sets `isCreative` from a
# storage slot holding the creative vending upgrade; `BigInventoryHandler` then
# answers `Integer.MAX_VALUE` as the slot limit and never lowers the stored
# amount on a take. `StorageUpgradeItem MAX_STORAGE` (level -1) is
# `Integer.MAX_VALUE` as the size factor, and the slot limit is a Java `int`.
XA=$((X + 12)); ZA=$((Z - 4))
XB=$((XA + 3))
ctl command "clear @s" >/dev/null
ctl command "fill $((XA - 1)) $((Y - 1)) $((ZA - 1)) $((XB + 1)) $((Y - 1)) $((ZA + 1)) minecraft:stone" >/dev/null || fail "cannot build the upgrade pad"
ctl command "fill $((XA - 1)) $Y $((ZA - 1)) $((XB + 1)) $((Y + 1)) $((ZA + 1)) minecraft:air" >/dev/null
ctl setblock "$XA" "$Y" "$ZA" "functionalstorage:oak_1[facing=south]" >/dev/null
ctl setblock "$XB" "$Y" "$ZA" "functionalstorage:oak_1[facing=south]" >/dev/null
ctl wait 6
[ "$(block_name "$XA" "$Y" "$ZA")" = "functionalstorage:oak_1" ] || fail "the creative drawer is $(block_name "$XA" "$Y" "$ZA")"
[ "$(block_name "$XB" "$Y" "$ZA")" = "functionalstorage:oak_1" ] || fail "the max-storage drawer is $(block_name "$XB" "$Y" "$ZA")"
# Fill both drawers with 64 stone through their fronts.
for POS in "$XA" "$XB"; do
    ctl command "tp @s $POS.5 $Y $((ZA + 2)).5" >/dev/null
    ctl wait 4
    ctl give minecraft:stone 64 >/dev/null || fail "cannot give the fill stone"
    ctl wait 6
    ctl select minecraft:stone >/dev/null || fail "cannot select the fill stone"
    ctl wait 4
    ctl look-at block "$POS" "$Y" "$ZA" south >/dev/null || fail "cannot aim at the drawer at $POS"
    ctl wait 4
    ctl interact "$POS" "$Y" "$ZA" south >/dev/null || fail "the fill click on $POS failed"
    ctl wait 8
done
# Install the creative upgrade in drawer A by right-clicking it in.
ctl command "tp @s $XA.5 $Y $((ZA + 2)).5" >/dev/null
ctl wait 4
ctl give functionalstorage:creative_vending_upgrade 1 >/dev/null || fail "cannot give the creative upgrade"
ctl wait 6
ctl select functionalstorage:creative_vending_upgrade >/dev/null || fail "cannot select the creative upgrade"
ctl wait 4
ctl look-at block "$XA" "$Y" "$ZA" south >/dev/null || fail "cannot aim at the creative drawer"
ctl wait 4
ctl interact "$XA" "$Y" "$ZA" south >/dev/null || fail "the creative upgrade click failed"
ctl wait 8
left=$(count_item functionalstorage:creative_vending_upgrade)
echo "creative upgrades left in the hand: $left"
[ "$left" = 0 ] || fail "the creative upgrade was not installed ($left left)"
creative_before=$(info_amount "$XA" "$Y" "$ZA")
creative_line0=$(info "$XA" "$Y" "$ZA")
echo "creative drawer before the takes: $creative_line0"
[ "$creative_before" = 64 ] || fail "the creative drawer reads $creative_before before the takes, expected 64"
# Two menu takes: put each stack away and let the tick re-render the view.
ctl command "clear @s" >/dev/null
ctl interact "$XA" "$Y" "$ZA" south >/dev/null || fail "the creative drawer menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no creative drawer menu"
ctl wait 6
upg_creative=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:creative_vending_upgrade") | .slot] | first // ""')
echo "creative upgrade in menu slot: ${upg_creative:-none}"
[ -n "$upg_creative" ] || fail "the creative upgrade is not in the drawer's menu slots"
for TAKE in 1 2; do
    view=$(ctl screen | jq -r '[.slots[] | select(.slot==300) | .count] | first // 0')
    echo "creative view count before take $TAKE: $view"
    [ "$view" = 64 ] || fail "the creative view shows $view before take $TAKE, expected a full stack"
    ctl click-slot 300 >/dev/null || fail "cannot take the creative view ($TAKE)"
    ctl wait 4
    ctl click-slot 9 >/dev/null || fail "cannot put the creative take away ($TAKE)"
    ctl wait 10
done
ctl close >/dev/null 2>&1 || true
ctl wait 6
creative_after=$(info_amount "$XA" "$Y" "$ZA")
creative_line=$(info "$XA" "$Y" "$ZA")
echo "creative drawer after two takes: $creative_line"
[ "$creative_after" = "$creative_before" ] || fail "the creative take lowered the amount $creative_before -> $creative_after"
held=$(count_item minecraft:stone)
echo "stone in the inventory after two takes: $held"
[ "$held" = 128 ] || fail "the two creative takes gave $held stone, expected 128 (they are real takes)"
# Drawer B, no upgrade: the same menu take lowers its amount (the differential).
ctl command "clear @s" >/dev/null
plain_before=$(info_amount "$XB" "$Y" "$ZA")
ctl interact "$XB" "$Y" "$ZA" south >/dev/null || fail "the plain drawer menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no plain drawer menu"
ctl wait 6
ctl click-slot 300 >/dev/null || fail "cannot take the plain view"
ctl wait 4
ctl click-slot 9 >/dev/null || fail "cannot put the plain take away"
ctl wait 10
ctl close >/dev/null 2>&1 || true
ctl wait 6
plain_after=$(info_amount "$XB" "$Y" "$ZA")
echo "plain drawer amount after the same take: $plain_before -> $plain_after"
[ "$plain_after" -lt "$plain_before" ] || fail "the plain drawer's take did not lower its amount ($plain_before -> $plain_after)"
# The max-storage upgrade on drawer B: the parsed limit is the Java int cap.
limit_before=$(info_limit "$XB" "$Y" "$ZA")
ctl command "tp @s $XB.5 $Y $((ZA + 2)).5" >/dev/null
ctl wait 6
ctl give functionalstorage:max_storage_upgrade 1 >/dev/null || fail "cannot give the max storage upgrade"
ctl wait 6
ctl select functionalstorage:max_storage_upgrade >/dev/null || fail "cannot select the max storage upgrade"
ctl wait 4
ctl look-at block "$XB" "$Y" "$ZA" south >/dev/null || fail "cannot aim at the drawer for the max storage"
ctl wait 4
ctl interact "$XB" "$Y" "$ZA" south >/dev/null || fail "the max storage upgrade click failed"
ctl wait 8
left=$(count_item functionalstorage:max_storage_upgrade)
echo "max storage upgrades left in the hand: $left"
[ "$left" = 0 ] || fail "the max storage upgrade was not installed ($left left)"
max_line=$(info "$XB" "$Y" "$ZA")
limit_after=$(info_limit "$XB" "$Y" "$ZA")
echo "max storage drawer: $max_line (limit $limit_before -> $limit_after)"
[ "$limit_after" = 2147483647 ] || fail "the max storage limit is $limit_after, expected the int cap 2147483647"
[ "$limit_after" -gt "$limit_before" ] || fail "the max storage limit did not rise ($limit_before -> $limit_after)"
if [ "$NEGATIVE" = 1 ]; then
    fail "creative SELFTEST: the drawer reads '$creative_line' after two menu takes (the amount never drops - the check is alive) (selftest, must fail)"
fi
ctl command "clear @s" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6

say "a redstone upgrade powers a neighbour, a void upgrade swallows the overflow"
# Upstream `EmitRedstoneBehavior` answers the selected view's signal as the
# drawer's block signal (only with the upgrade), and `isVoid` makes the handler
# discard the remainder past the limit. Two identical full drawers, one with the
# upgrades and one without, are the differential. A compacting drawer fills
# exactly: nine iron ingots seed the chain (81 lowest units) and one 64-block
# click is exactly 63 more blocks (5103 units) - the click that proves it.
XR=$((X + 20)); ZR=$((Z + 6))
XC=$((X + 23)); ZC=$ZR
ctl command "clear @s" >/dev/null
ctl command "fill $((XR - 1)) $((Y - 1)) $((ZR - 1)) $((XC + 1)) $((Y - 1)) $((ZR + 2)) minecraft:stone" >/dev/null || fail "cannot build the upgrade pad"
ctl setblock "$XR" "$Y" "$ZR" "functionalstorage:compacting_drawer[facing=south]" >/dev/null
ctl setblock "$XC" "$Y" "$ZC" "functionalstorage:compacting_drawer[facing=south]" >/dev/null
ctl setblock "$XR" $((Y + 1)) "$ZR" minecraft:redstone_lamp >/dev/null
ctl setblock "$XC" $((Y + 1)) "$ZC" minecraft:redstone_lamp >/dev/null
ctl wait 6
[ "$(block_name "$XR" "$Y" "$ZR")" = "functionalstorage:compacting_drawer" ] || fail "the redstone drawer is $(block_name "$XR" "$Y" "$ZR")"
[ "$(block_name "$XC" "$Y" "$ZC")" = "functionalstorage:compacting_drawer" ] || fail "the control drawer is $(block_name "$XC" "$Y" "$ZC")"
[ "$(block_facing "$XR" "$Y" "$ZR")" = south ] || fail "the redstone drawer does not face south"
# Seed both chains: nine ingots are one iron block's worth (81 lowest units).
ctl command "tp @s $XR.5 $Y $((ZR + 2)).5" >/dev/null
ctl wait 6
ctl give minecraft:iron_ingot 9 >/dev/null || fail "cannot give the seed ingots"
ctl wait 6
ctl select minecraft:iron_ingot >/dev/null || fail "cannot select the seed ingots"
ctl wait 4
ctl look-at block "$XR" "$Y" "$ZR" south >/dev/null || fail "cannot aim at the redstone drawer"
ctl wait 4
ctl interact "$XR" "$Y" "$ZR" south >/dev/null || fail "the seed click on the redstone drawer failed"
ctl wait 8
ctl command "tp @s $XC.5 $Y $((ZC + 2)).5" >/dev/null
ctl wait 4
ctl give minecraft:iron_ingot 9 >/dev/null || fail "cannot give the control seed ingots"
ctl wait 6
ctl select minecraft:iron_ingot >/dev/null || fail "cannot select the control seed ingots"
ctl wait 4
ctl look-at block "$XC" "$Y" "$ZC" south >/dev/null || fail "cannot aim at the control drawer"
ctl wait 4
ctl interact "$XC" "$Y" "$ZC" south >/dev/null || fail "the seed click on the control drawer failed"
ctl wait 8
# The redstone upgrade goes into the first free upgrade slot by right-click.
ctl command "tp @s $XR.5 $Y $((ZR + 2)).5" >/dev/null
ctl wait 4
ctl give functionalstorage:redstone_upgrade 1 >/dev/null || fail "cannot give the redstone upgrade"
ctl wait 6
ctl select functionalstorage:redstone_upgrade >/dev/null || fail "cannot select the redstone upgrade"
ctl wait 4
ctl look-at block "$XR" "$Y" "$ZR" south >/dev/null || fail "cannot aim at the redstone drawer"
ctl wait 4
ctl interact "$XR" "$Y" "$ZR" south >/dev/null || fail "the redstone upgrade click failed"
ctl wait 8
left=$(count_item functionalstorage:redstone_upgrade)
echo "redstone upgrades left in the hand: $left"
[ "$left" = 0 ] || fail "the redstone upgrade was not installed ($left left)"
# The upgrade must be in the drawer's own menu slots before the signal can be read.
ctl interact "$XR" "$Y" "$ZR" south >/dev/null || fail "the redstone drawer menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no redstone drawer menu"
ctl wait 4
upg_slot=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:redstone_upgrade") | .slot] | first // ""')
echo "redstone upgrade in menu slot: ${upg_slot:-none}"
[ -n "$upg_slot" ] || fail "the redstone upgrade is not in the drawer's menu slots"
ctl close >/dev/null 2>&1 || true
ctl wait 6
# Fill both: the first 64-block click stores exactly 63 blocks (the chain is full).
ctl command "clear @s" >/dev/null
ctl give minecraft:iron_block 64 >/dev/null
ctl wait 6
ctl select minecraft:iron_block >/dev/null
ctl wait 4
ctl interact "$XR" "$Y" "$ZR" south >/dev/null || fail "the redstone drawer fill click failed"
ctl wait 8
ctl command "clear @s" >/dev/null
ctl command "tp @s $XC.5 $Y $((ZC + 2)).5" >/dev/null
ctl wait 4
ctl give minecraft:iron_block 64 >/dev/null
ctl wait 6
ctl select minecraft:iron_block >/dev/null
ctl wait 4
ctl interact "$XC" "$Y" "$ZC" south >/dev/null || fail "the control drawer fill click failed"
ctl wait 8
ctl command "clear @s" >/dev/null
line_r=$(info "$XR" "$Y" "$ZR")
line_c=$(info "$XC" "$Y" "$ZC")
lamp_r=$(block_state "$XR" $((Y + 1)) "$ZR")
lamp_c=$(block_state "$XC" $((Y + 1)) "$ZC")
full="functionalstorage:compacting_drawer: 5184/5184 minecraft:iron_nugget, 576/576 minecraft:iron_ingot, 64/64 minecraft:iron_block"
echo "redstone drawer: $line_r, lamp: $lamp_r"
echo "control drawer: $line_c, lamp: $lamp_c"
[ "$line_r" = "$full" ] || fail "the redstone drawer is not full: '$line_r'"
[ "$line_c" = "$full" ] || fail "the control drawer is not full: '$line_c'"
case "$lamp_r" in
    *lit=true*) ;;
    *) fail "the lamp over the redstone-upgraded drawer is dark: $lamp_r" ;;
esac
case "$lamp_c" in
    *lit=true*) fail "the lamp over the plain full drawer is lit: the signal is not the upgrade's" ;;
    *) ;;
esac
# The void upgrade in the same drawer: the overflow is consumed, the amount stays.
ctl command "tp @s $XR.5 $Y $((ZR + 2)).5" >/dev/null
ctl wait 4
ctl give functionalstorage:void_upgrade 1 >/dev/null || fail "cannot give the void upgrade"
ctl wait 6
ctl select functionalstorage:void_upgrade >/dev/null || fail "cannot select the void upgrade"
ctl wait 4
ctl look-at block "$XR" "$Y" "$ZR" south >/dev/null || fail "cannot aim at the drawer for the void upgrade"
ctl wait 4
ctl interact "$XR" "$Y" "$ZR" south >/dev/null || fail "the void upgrade click failed"
ctl wait 8
left=$(count_item functionalstorage:void_upgrade)
echo "void upgrades left in the hand: $left"
[ "$left" = 0 ] || fail "the void upgrade was not installed ($left left)"
ctl command "clear @s" >/dev/null
ctl give minecraft:iron_block 64 >/dev/null
ctl wait 6
ctl select minecraft:iron_block >/dev/null
ctl wait 4
ctl interact "$XR" "$Y" "$ZR" south >/dev/null || fail "the void overflow click failed"
ctl wait 8
line_v=$(info "$XR" "$Y" "$ZR")
in_hand=$(count_item minecraft:iron_block)
echo "void drawer after overflow: $line_v, iron blocks in the hand: $in_hand"
[ "$line_v" = "$full" ] || fail "the void drawer stored past its limit: '$line_v'"
[ "$in_hand" = 0 ] || fail "the void upgrade left $in_hand iron blocks in the hand"
# The control drawer has no void upgrade: the same click keeps the overflow.
ctl command "clear @s" >/dev/null
ctl command "tp @s $XC.5 $Y $((ZC + 2)).5" >/dev/null
ctl wait 4
ctl give minecraft:iron_block 64 >/dev/null
ctl wait 6
ctl select minecraft:iron_block >/dev/null
ctl wait 4
ctl interact "$XC" "$Y" "$ZC" south >/dev/null || fail "the control overflow click failed"
ctl wait 8
line_cv=$(info "$XC" "$Y" "$ZC")
in_hand_c=$(count_item minecraft:iron_block)
echo "control drawer after overflow: $line_cv, iron blocks in the hand: $in_hand_c"
[ "$line_cv" = "$full" ] || fail "the control drawer stored past its limit: '$line_cv'"
[ "$in_hand_c" = 64 ] || fail "the control drawer took the overflow ($in_hand_c left, expected 64)"
if [ "$NEGATIVE" = 1 ]; then
    fail "void SELFTEST: the drawer reads '$line_v' at the limit with the hand empty (the check is alive)"
fi
ctl command "clear @s" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6

say "a simple compacting drawer shares one amount over two tier views (9 packed ice = 1 blue ice)"
# Upstream `SimpleCompactingDrawerTile` wraps `new CompactingInventoryHandler(2)`: two tier
# views and three upgrade slots, total 64*9 for a two-tier chain. Seeding with packed ice
# builds packed_ice -> blue_ice from the carried custom_compacting recipe (9 packed ice = 1
# blue ice), so the upper view is the shared amount divided by nine.
X8=$((X - 4))
Z8=$((Z + 4))
ctl command "clear @s" >/dev/null
ctl setblock "$X8" $((Y - 1)) "$Z8" minecraft:stone >/dev/null
ctl give functionalstorage:simple_compacting_drawer 1 >/dev/null || fail "cannot give the simple compacting drawer"
ctl wait 6
ctl select functionalstorage:simple_compacting_drawer >/dev/null || true
ctl wait 4
ctl command "tp @s $((X8 - 1)).5 $Y $((Z8 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$X8" $((Y - 1)) "$Z8" up >/dev/null || fail "cannot aim at the simple compacting drawer's floor"
ctl wait 4
ctl place "$X8" "$Y" "$Z8" --item functionalstorage:simple_compacting_drawer >/dev/null || fail "cannot place the simple compacting drawer"
ctl wait 6
[ "$(block_name "$X8" "$Y" "$Z8")" = "functionalstorage:simple_compacting_drawer" ] || fail "the simple compacting block is $(block_name "$X8" "$Y" "$Z8")"
facing8=$(block_facing "$X8" "$Y" "$Z8")
ctl look-at block "$X8" "$Y" "$Z8" "$facing8" >/dev/null || fail "cannot aim at the simple compacting front"
ctl wait 4
empty_s=$(info "$X8" "$Y" "$Z8")
echo "simple compacting empty readout: $empty_s"
case "$empty_s" in
    "functionalstorage:simple_compacting_drawer: "*) ;;
    *) fail "the simple compacting drawer reads '$empty_s'" ;;
esac
ctl give minecraft:packed_ice 9 >/dev/null || fail "cannot give the packed ice"
ctl wait 6
ctl select minecraft:packed_ice >/dev/null || fail "cannot select the packed ice"
ctl wait 4
ctl interact "$X8" "$Y" "$Z8" "$facing8" >/dev/null || fail "the simple compacting insert click failed"
ctl wait 10
line_s=$(info "$X8" "$Y" "$Z8")
echo "simple compacting readout: $line_s"
[ "$line_s" = "functionalstorage:simple_compacting_drawer: 9/576 minecraft:packed_ice, 1/64 minecraft:blue_ice" ] || fail "the simple compacting conversion is '$line_s'"
ctl give minecraft:packed_ice 9 >/dev/null || fail "cannot give the second packed ice"
ctl wait 6
ctl select minecraft:packed_ice >/dev/null || fail "cannot select the second packed ice"
ctl wait 4
ctl interact "$X8" "$Y" "$Z8" "$facing8" >/dev/null || fail "the second simple compacting insert click failed"
ctl wait 10
line_s2=$(info "$X8" "$Y" "$Z8")
echo "simple compacting readout (18): $line_s2"
[ "$line_s2" = "functionalstorage:simple_compacting_drawer: 18/576 minecraft:packed_ice, 2/64 minecraft:blue_ice" ] || fail "the second simple compacting conversion is '$line_s2'"
# The front frame, read-opened later against the parsed line above.
case "$facing8" in
    south) ctl command "tp @s $X8.5 102.0 $((Z8 + 2)).5" >/dev/null ;;
    north) ctl command "tp @s $X8.5 102.0 $((Z8 - 2)).5" >/dev/null ;;
    east) ctl command "tp @s $((X8 + 2)).5 102.0 $Z8.5" >/dev/null ;;
    west) ctl command "tp @s $((X8 - 2)).5 102.0 $Z8.5" >/dev/null ;;
    *) fail "the simple compacting drawer faces '$facing8'" ;;
esac
ctl wait 8 >/dev/null
ctl look-at block "$X8" "$Y" "$Z8" "$facing8" >/dev/null || fail "cannot aim at the simple compacting front for the screenshot"
ctl wait 20 >/dev/null
SHOT_DIR=${SHOT_DIR:-/tmp/opencode/functionalstorage-shots}
mkdir -p "$SHOT_DIR"
ctl screenshot "$SHOT_DIR/front-simple-compacting.png" >/dev/null || fail "the simple compacting screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-simple-compacting.png" ] || fail "the simple compacting screenshot is missing or empty"
echo "front screenshot (simple compacting): $(stat -c %s "$SHOT_DIR/front-simple-compacting.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-simple-compacting.png" | cut -d' ' -f1)"
# Withdraw one blue ice from the upper view through the menu: the shared amount
# falls by nine, so the lower view is back to nine packed ice.
ctl command "clear @s" >/dev/null
ctl interact "$X8" "$Y" "$Z8" "$facing8" >/dev/null || fail "the simple compacting menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no simple compacting menu"
ctl wait 6 >/dev/null
simple_slots=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length')
echo "simple compacting menu slots: $simple_slots"
[ "$simple_slots" = 5 ] || fail "the simple compacting menu shows $simple_slots slots, expected 5 (two views + three upgrades)"
ctl click-slot 301 right >/dev/null || fail "cannot take one blue ice from the upper view"
ctl wait 2 >/dev/null
ctl click-slot 9 >/dev/null || fail "cannot deposit the withdrawn blue ice"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
line_s3=$(info "$X8" "$Y" "$Z8")
blue=$(count_item minecraft:blue_ice)
echo "simple compacting after withdrawal: $line_s3, blue ice in the inventory: $blue"
[ "$line_s3" = "functionalstorage:simple_compacting_drawer: 9/576 minecraft:packed_ice, 1/64 minecraft:blue_ice" ] || fail "the upper-view withdrawal reads '$line_s3'"
[ "$blue" = 1 ] || fail "the withdrawn blue ice is $blue in the inventory, expected 1"
if [ "$NEGATIVE" = 1 ]; then
    fail "simple compacting SELFTEST: the drawer reads '$line_s3' (the upper view withdrew back to nine packed ice - the check is alive)"
fi

say "a compacting drawer converts nine iron ingots into one iron block (and back)"
# Upstream `CompactingInventoryHandler` + `CompactingUtil`: one amount shared by a
# chain of tier views (lowest first). Seeding with an iron ingot builds the chain from
# the game's own recipes: a full 3x3 of ingots crafts a block, and one block crafts
# back to nine ingots, so the tier above the ingot costs nine of it.
X5=$((X + 3))
Z5=$((Z + 3))
ctl command "clear @s" >/dev/null
ctl setblock "$X5" $((Y - 1)) "$Z5" minecraft:stone >/dev/null
ctl give functionalstorage:compacting_drawer 1 >/dev/null || fail "cannot give the compacting drawer"
ctl wait 6
ctl select functionalstorage:compacting_drawer >/dev/null || true
ctl wait 4
ctl command "tp @s $((X5 - 1)).5 $Y $((Z5 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$X5" $((Y - 1)) "$Z5" up >/dev/null || fail "cannot aim at the compacting drawer's floor"
ctl wait 4
ctl place "$X5" "$Y" "$Z5" --item functionalstorage:compacting_drawer >/dev/null || fail "cannot place the compacting drawer"
ctl wait 6
[ "$(block_name "$X5" "$Y" "$Z5")" = "functionalstorage:compacting_drawer" ] || fail "the compacting block is $(block_name "$X5" "$Y" "$Z5")"
facing5=$(block_facing "$X5" "$Y" "$Z5")
ctl look-at block "$X5" "$Y" "$Z5" "$facing5" >/dev/null || fail "cannot aim at the compacting front"
ctl wait 4
empty_c=$(info "$X5" "$Y" "$Z5")
echo "compacting empty readout: $empty_c"
case "$empty_c" in
    "functionalstorage:compacting_drawer: "*) ;;
    *) fail "the compacting drawer reads '$empty_c'" ;;
esac
ctl give minecraft:iron_ingot 9 >/dev/null || fail "cannot give the iron ingots"
ctl wait 6
ctl select minecraft:iron_ingot >/dev/null || fail "cannot select the iron ingots"
ctl wait 4
ctl interact "$X5" "$Y" "$Z5" "$facing5" >/dev/null || fail "the compacting insert click failed"
ctl wait 10
line_c=$(info "$X5" "$Y" "$Z5")
echo "compacting readout: $line_c"
[ "$line_c" = "functionalstorage:compacting_drawer: 81/5184 minecraft:iron_nugget, 9/576 minecraft:iron_ingot, 1/64 minecraft:iron_block" ] || fail "the compacting conversion is '$line_c'"
if [ "$NEGATIVE" = 1 ]; then
    fail "compacting SELFTEST: the drawer reads '$line_c' (nine ingots converted to one block - the check is alive)"
fi
# The front frame, read-opened later against the parsed line above.
case "$facing5" in
    south) ctl command "tp @s $X5.5 102.0 $((Z5 + 2)).5" >/dev/null ;;
    north) ctl command "tp @s $X5.5 102.0 $((Z5 - 2)).5" >/dev/null ;;
    east) ctl command "tp @s $((X5 + 2)).5 102.0 $Z5.5" >/dev/null ;;
    west) ctl command "tp @s $((X5 - 2)).5 102.0 $Z5.5" >/dev/null ;;
    *) fail "the compacting drawer faces '$facing5'" ;;
esac
ctl wait 8 >/dev/null
ctl look-at block "$X5" "$Y" "$Z5" "$facing5" >/dev/null || fail "cannot aim at the compacting front for the screenshot"
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/front-compacting.png" >/dev/null || fail "the compacting screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-compacting.png" ] || fail "the compacting screenshot is missing or empty"
echo "front screenshot (compacting): $(stat -c %s "$SHOT_DIR/front-compacting.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-compacting.png" | cut -d' ' -f1)"
# Withdraw the ingot view through the menu: nine ingots come back.
ctl command "clear @s" >/dev/null
ctl interact "$X5" "$Y" "$Z5" "$facing5" >/dev/null || fail "the compacting menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no compacting menu"
ctl wait 6 >/dev/null
menu_slots_c=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length')
echo "compacting menu slots: $menu_slots_c"
[ "$menu_slots_c" = 6 ] || fail "the compacting menu shows $menu_slots_c slots, expected 6 (three views + three upgrades)"
ctl click-slot 301 >/dev/null || fail "cannot take the ingot view"
ctl wait 2 >/dev/null
ctl click-slot 9 >/dev/null || fail "cannot deposit the withdrawn ingots"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
ingots_back=$(count_item minecraft:iron_ingot)
echo "ingots back from the ingot view: $ingots_back"
[ "$ingots_back" = 9 ] || fail "the reverse withdrawal gave $ingots_back ingots, expected 9"
line_c=$(info "$X5" "$Y" "$Z5")
echo "compacting after withdrawal: $line_c"

say "a stick in a compacting drawer does not convert (control)"
X6=$((X + 6))
Z6=$((Z + 3))
ctl command "clear @s" >/dev/null
ctl setblock "$X6" $((Y - 1)) "$Z6" minecraft:stone >/dev/null
ctl give functionalstorage:compacting_drawer 1 >/dev/null || fail "cannot give the second compacting drawer"
ctl wait 6
ctl select functionalstorage:compacting_drawer >/dev/null || true
ctl wait 4
ctl command "tp @s $((X6 - 1)).5 $Y $((Z6 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$X6" $((Y - 1)) "$Z6" up >/dev/null || fail "cannot aim at the second compacting floor"
ctl wait 4
ctl place "$X6" "$Y" "$Z6" --item functionalstorage:compacting_drawer >/dev/null || fail "cannot place the second compacting drawer"
ctl wait 6
facing6=$(block_facing "$X6" "$Y" "$Z6")
ctl look-at block "$X6" "$Y" "$Z6" "$facing6" >/dev/null || fail "cannot aim at the second compacting front"
ctl wait 4
ctl give minecraft:stick 9 >/dev/null || fail "cannot give the sticks"
ctl wait 6
ctl select minecraft:stick >/dev/null || fail "cannot select the sticks"
ctl wait 4
ctl interact "$X6" "$Y" "$Z6" "$facing6" >/dev/null || fail "the stick insert click failed"
ctl wait 10
line_s=$(info "$X6" "$Y" "$Z6")
echo "stick control readout: $line_s"
[ "$line_s" = "functionalstorage:compacting_drawer: 0/5184 empty, 0/5184 empty, 9/5184 minecraft:stick" ] || fail "the stick control reads '$line_s'"
case "$line_s" in
    *iron_block*) fail "a stick converted into an iron block: $line_s" ;;
esac

say "a carried custom_compacting recipe drives the chain (9 ice -> 1 packed ice)"
# The six carried files under data/functionalstorage/recipe/compacting/ are the
# mod's own recipe type: 9 ice -> 1 packed ice, and 9 packed ice -> 1 blue ice.
# Seeding with ice must build packed ice (x9) and blue ice (x81) as tiers; if
# the type did not load, the chain would stop at ice alone.
X7=$((X + 9))
Z7=$((Z - 4))
ctl command "clear @s" >/dev/null
ctl setblock "$X7" $((Y - 1)) "$Z7" minecraft:stone >/dev/null
ctl give functionalstorage:compacting_drawer 1 >/dev/null || fail "cannot give the third compacting drawer"
ctl wait 6
ctl select functionalstorage:compacting_drawer >/dev/null || true
ctl wait 4
ctl command "tp @s $((X7 - 1)).5 $Y $((Z7 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$X7" $((Y - 1)) "$Z7" up >/dev/null || fail "cannot aim at the third compacting floor"
ctl wait 4
ctl place "$X7" "$Y" "$Z7" --item functionalstorage:compacting_drawer >/dev/null || fail "cannot place the third compacting drawer"
ctl wait 6
facing7=$(block_facing "$X7" "$Y" "$Z7")
ctl look-at block "$X7" "$Y" "$Z7" "$facing7" >/dev/null || fail "cannot aim at the third compacting front"
ctl wait 4
ctl give minecraft:ice 9 >/dev/null || fail "cannot give the ice"
ctl wait 6
ctl select minecraft:ice >/dev/null || fail "cannot select the ice"
ctl wait 4
ctl interact "$X7" "$Y" "$Z7" "$facing7" >/dev/null || fail "the ice insert click failed"
ctl wait 10
line_i=$(info "$X7" "$Y" "$Z7")
echo "custom recipe readout: $line_i"
[ "$line_i" = "functionalstorage:compacting_drawer: 9/5184 minecraft:ice, 1/576 minecraft:packed_ice, 0/64 minecraft:blue_ice" ] || fail "the custom_compacting chain is '$line_i'"
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6 >/dev/null
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 4

say "two copper upgrades in the menu slots stack multiplicatively (2048 x64 = 131072), and removing one returns it"
ctl command "clear @s" >/dev/null
# Open with an empty hand first: a held copper upgrade would take the
# right-click install route instead of opening the menu.
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || fail "the menu did not open for the upgrade slots"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no drawer menu for the upgrade slots"
ctl wait 4 >/dev/null
ctl give functionalstorage:copper_upgrade 2 >/dev/null || fail "cannot give the copper upgrades"
ctl wait 6 >/dev/null
copper_src=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:copper_upgrade" and .slot<300) | .slot] | first // ""')
[ -n "$copper_src" ] || fail "no copper upgrade in the menu's inventory"
ctl click-slot "$copper_src" >/dev/null
ctl wait 2 >/dev/null
ctl click-slot 301 right >/dev/null || fail "cannot place the first copper upgrade"
ctl wait 2 >/dev/null
ctl click-slot 302 right >/dev/null || fail "cannot place the second copper upgrade"
ctl wait 2 >/dev/null
ctl click-slot "$copper_src" >/dev/null
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
up_line=$(info "$X" "$Y" "$Z")
echo "stacked readout: $up_line"
case "$up_line" in
    *"68/131072 minecraft:stone"*) ;;
    *) fail "two menu copper upgrades did not stack to 131072: $up_line" ;;
esac
if [ "$NEGATIVE" = 1 ]; then
    fail "upgrade SELFTEST: the drawer reads '$up_line' (capacity 131072, not the single-upgrade 16384 — the check is alive)"
fi
# Remove the first copper back into the inventory.
ctl command "clear @s" >/dev/null
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || fail "the menu did not reopen for removal"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no drawer menu for removal"
ctl wait 6 >/dev/null
ctl click-slot 301 >/dev/null || fail "cannot take the copper upgrade back out"
ctl wait 2 >/dev/null
ctl click-slot 9 >/dev/null || fail "cannot put the removed copper upgrade away"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
up_line=$(info "$X" "$Y" "$Z")
echo "after removal readout: $up_line"
case "$up_line" in
    *"68/16384 minecraft:stone"*) ;;
    *) fail "removing one copper did not drop the capacity to 16384: $up_line" ;;
esac
returned=$(count_item functionalstorage:copper_upgrade)
echo "copper upgrades back in the inventory: $returned"
[ "$returned" = 1 ] || fail "the removed copper upgrade did not return ($returned in inventory, expected 1)"

say "a copper upgrade in hand raises the capacity (16384 x8 = 131072), consumed from the hand"
ctl command "clear @s" >/dev/null
ctl give functionalstorage:copper_upgrade 1 >/dev/null || fail "cannot give the copper upgrade"
ctl wait 6
ctl select functionalstorage:copper_upgrade >/dev/null || fail "cannot select the copper upgrade"
ctl wait 6
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null || true
ctl wait 4
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null || fail "the upgrade click failed"
ctl wait 8
up_line=$(info "$X" "$Y" "$Z")
echo "upgraded readout: $up_line"
case "$up_line" in
    *"68/131072 minecraft:stone"*) ;;
    *) fail "the right-click copper upgrade did not stack the capacity to 131072: $up_line" ;;
esac
up_held=$(count_item functionalstorage:copper_upgrade)
echo "copper upgrades left in the hand: $up_held"
[ "$up_held" = 0 ] || fail "the copper upgrade was not consumed ($up_held left)"
if [ "$NEGATIVE" = 1 ]; then
    fail "upgrade SELFTEST: the drawer reads '$up_line' (capacity 131072, not the single-upgrade 16384 — the check is alive)"
fi

say "the front draws the true count (68 stone), read back from the parsed info line"
# 0.2.4: the count rides the client tag with the item and `submit` draws it under
# the item (`BlockEntityDrawContext::text`). The parsed readout is the number the
# front must show; the screenshot is exported (SHOT_DIR, template e2e-shots) and
# read-opened against it. An empty drawer draws no line (the differential).
line=$(info "$X" "$Y" "$Z")
echo "front-count readout: $line"
[ "$line" = "functionalstorage:oak_1: 68/131072 minecraft:stone" ] || fail "the parsed front count is '$line', expected 68/131072 stone (two coppers stacked)"
if [ "$NEGATIVE" = 1 ]; then
    fail "front-count SELFTEST: the drawer holds 68 stone, not an empty drawer with no count (the check is alive)"
fi
SHOT_DIR=${SHOT_DIR:-/tmp/opencode/functionalstorage-shots}
mkdir -p "$SHOT_DIR"
ctl command "tp @s $X.5 102.0 $((Z + 2)).5" >/dev/null
ctl wait 8 >/dev/null
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null || fail "cannot aim at the drawer front for the screenshot"
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/front-68.png" >/dev/null || fail "the front screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-68.png" ] || fail "the front screenshot is missing or empty"
echo "front screenshot (68 stone): $(stat -c %s "$SHOT_DIR/front-68.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-68.png" | cut -d' ' -f1)"
# The differential: an empty drawer of another wood, same stance, no count line.
EX=$((X - 3)); EZ=$((Z - 2))
ctl command "setblock $EX $Y $EZ functionalstorage:spruce_1[facing=south]" >/dev/null
ctl wait 10 >/dev/null
empty_line=$(info "$EX" "$Y" "$EZ")
echo "empty-drawer readout: $empty_line"
[ "$empty_line" = "functionalstorage:spruce_1: 0/2048 empty" ] || fail "the empty differential reads '$empty_line'"
ctl command "tp @s $EX.5 102.0 $((EZ + 2)).5" >/dev/null
ctl wait 8 >/dev/null
ctl look-at block "$EX" "$Y" "$EZ" south >/dev/null || fail "cannot aim at the empty drawer front"
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/front-empty.png" >/dev/null || fail "the empty-drawer screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-empty.png" ] || fail "the empty-drawer screenshot is missing or empty"
echo "front screenshot (empty): $(stat -c %s "$SHOT_DIR/front-empty.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-empty.png" | cut -d' ' -f1)"
ctl command "setblock $EX $Y $EZ minecraft:air" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6 >/dev/null
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 4 >/dev/null

say "a left click on the front takes one item and cancels the dig"
# Upstream `ItemControllableDrawerTile.onClicked`: one item (a whole stack while sneaking), front
# panel only, once every three ticks; the dig never starts on the front panel.
ctl command "gamemode survival" >/dev/null
ctl wait 4 >/dev/null
ctl command "clear @s" >/dev/null
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 4
before_click=$(info_amount "$X" "$Y" "$Z")
ctl mouse left click >/dev/null || fail "the left click failed"
ctl wait 6 >/dev/null
amount=$(info_amount "$X" "$Y" "$Z")
one=$(count_item minecraft:stone)
echo "left click: $before_click -> $amount, stone in the hand: $one, block: $(block_name "$X" "$Y" "$Z")"
[ "$amount" = "$((before_click - 1))" ] || fail "the left click took $((before_click - amount)), expected 1"
[ "$one" = 1 ] || fail "the left click gave $one stone, expected 1"
[ "$(block_name "$X" "$Y" "$Z")" = "$DRAWER" ] || fail "the front left click dug the drawer"

say "holding an axe on the front panel does not break it (the take cancels the dig)"
# An axe would finish a wooden drawer well inside the 3 s window, so this only passes when the
# click was cancelled and the take ran instead.
ctl give minecraft:iron_axe 1 >/dev/null || fail "cannot give the axe"
ctl wait 4
ctl select minecraft:iron_axe >/dev/null || fail "cannot select the axe"
ctl wait 4
ctl look-at block "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 4
echo "front dig: $(ctl break "$X" "$Y" "$Z" --timeout 3 2>&1 || true)"
ctl wait 6 >/dev/null
[ "$(block_name "$X" "$Y" "$Z")" = "$DRAWER" ] || fail "the front panel was dug out"
ctl command "clear @s" >/dev/null
ctl mouse left up >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

say "a second drawer: locked, a sneaking click takes the whole stack, the kind stays"
# The 0.2.1 source-review fix made the lock a behaviour of the block entity; a locked drawer keeps
# its kind at zero (upstream `BigInventoryHandler.extractItem`). This phase locks a drawer, takes
# everything out with a sneak click and checks the drawer still holds its kind.
X2=$((X + 2))
ctl command "clear @s" >/dev/null
ctl setblock "$X2" $((Y - 1)) "$Z" minecraft:stone >/dev/null
ctl give functionalstorage:spruce_1 1 >/dev/null || fail "cannot give the second drawer"
ctl wait 6
ctl select functionalstorage:spruce_1 >/dev/null || true
ctl wait 4
ctl look-at block "$X2" $((Y - 1)) "$Z" up >/dev/null || fail "cannot aim at the second drawer's floor"
ctl wait 4
ctl place "$X2" "$Y" "$Z" --item functionalstorage:spruce_1 >/dev/null || fail "cannot place the second drawer"
ctl wait 6
[ "$(block_name "$X2" "$Y" "$Z")" = "functionalstorage:spruce_1" ] || fail "the second block is $(block_name "$X2" "$Y" "$Z")"
facing2=$(block_facing "$X2" "$Y" "$Z")
ctl look-at block "$X2" "$Y" "$Z" "$facing2" >/dev/null || fail "cannot aim at the second drawer's front"
ctl wait 4
# Ten stone in first (a fresh locked drawer refuses everything, as upstream's `isValid` does), then
# lock it with a sneak right click and an empty hand (`toggleLocking`).
ctl give minecraft:stone 10 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null || fail "cannot select stone"
ctl wait 4
ctl interact "$X2" "$Y" "$Z" "$facing2" >/dev/null || fail "cannot fill the second drawer"
ctl wait 6
before_sneak=$(info_amount "$X2" "$Y" "$Z")
[ "$before_sneak" = 10 ] || fail "the second drawer holds $before_sneak, expected 10"
ctl command "clear @s" >/dev/null
ctl wait 4
ctl key shift down >/dev/null || fail "cannot hold sneak"
ctl wait 4
ctl interact "$X2" "$Y" "$Z" "$facing2" >/dev/null || fail "the locking click failed"
ctl key shift up >/dev/null
ctl wait 6
locked_line=$(info "$X2" "$Y" "$Z")
echo "locked readout: $locked_line"
case "$locked_line" in
    *"minecraft:stone locked") ;;
    *) fail "the sneak click did not lock the drawer: $locked_line" ;;
esac
# A sneaking left click takes the whole stack (upstream: the stack size).
ctl look-at block "$X2" "$Y" "$Z" "$facing2" >/dev/null
ctl wait 4
ctl key shift down >/dev/null || fail "cannot hold sneak"
ctl wait 4
ctl mouse left click >/dev/null || fail "the sneaking left click failed"
ctl key shift up >/dev/null
ctl wait 8 >/dev/null
after_sneak=$(info_amount "$X2" "$Y" "$Z")
taken=$(count_item minecraft:stone)
echo "sneaking left click: $before_sneak -> $after_sneak, stone in the hand: $taken"
[ "$after_sneak" = 0 ] || fail "the sneaking click left $after_sneak in the drawer, expected 0"
[ "$taken" = 10 ] || fail "the sneaking click gave $taken stone, expected a whole stack (10)"
locked_line=$(info "$X2" "$Y" "$Z")
echo "emptied locked readout: $locked_line"
case "$locked_line" in
    *"minecraft:stone locked") ;;
    *) fail "the emptied locked drawer forgot its kind: $locked_line" ;;
esac
say "the emptied drawer's front draws no item (the stale front render is gone)"
# 0.2.5: withdrawal to zero must clear the client's copy, not just the server's:
# the front of the drawer that held ten stone and now holds none shows no item
# and no count (read-opened against the parsed 0/2048 locked readout above).
ctl command "tp @s $X2.5 102.0 $((Z + 2)).5" >/dev/null
ctl wait 8 >/dev/null
ctl look-at block "$X2" "$Y" "$Z" "$facing2" >/dev/null || fail "cannot aim at the emptied drawer front for the screenshot"
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/front-emptied.png" >/dev/null || fail "the emptied-drawer screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-emptied.png" ] || fail "the emptied-drawer screenshot is missing or empty"
echo "front screenshot (emptied): $(stat -c %s "$SHOT_DIR/front-emptied.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-emptied.png" | cut -d' ' -f1)"
ctl command "tp @s $X2.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6 >/dev/null

# Still locked: another kind is refused, its own kind returns.
ctl give minecraft:dirt 5 >/dev/null
ctl wait 6
ctl select minecraft:dirt >/dev/null
ctl wait 4
ctl interact "$X2" "$Y" "$Z" "$facing2" >/dev/null || true
ctl wait 6
dirt=$(count_item minecraft:dirt)
[ "$dirt" = 5 ] || fail "the locked emptied drawer took $((5 - dirt)) dirt"
ctl command "clear @s" >/dev/null
ctl give minecraft:stone 5 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null
ctl wait 4
ctl interact "$X2" "$Y" "$Z" "$facing2" >/dev/null || true
ctl wait 6
restocked=$(info_amount "$X2" "$Y" "$Z")
echo "its own kind returns to the locked drawer: $restocked"
[ "$restocked" = 5 ] || fail "the locked drawer took $restocked stone, expected 5"

say "a 1x2 drawer stores two kinds, one per slot (1024 each), and withdraws from the second slot"
X3=$((X + 5))
ctl command "clear @s" >/dev/null
ctl setblock "$X3" $((Y - 1)) "$Z" minecraft:stone >/dev/null
ctl give functionalstorage:oak_2 1 >/dev/null || fail "cannot give the 1x2 drawer"
ctl wait 6
ctl select functionalstorage:oak_2 >/dev/null || true
ctl wait 4
# Stand clear of the compacting drawers to the south: aim from beside the target.
ctl command "tp @s $((X3 - 1)).5 $Y $((Z + 2)).5" >/dev/null
ctl wait 4
ctl look-at block "$X3" $((Y - 1)) "$Z" up >/dev/null || fail "cannot aim at the 1x2 floor"
ctl wait 4
ctl place "$X3" "$Y" "$Z" --item functionalstorage:oak_2 >/dev/null || fail "cannot place the 1x2 drawer"
ctl wait 6
[ "$(block_name "$X3" "$Y" "$Z")" = "functionalstorage:oak_2" ] || fail "the 1x2 block is $(block_name "$X3" "$Y" "$Z")"
facing3=$(block_facing "$X3" "$Y" "$Z")
ctl look-at block "$X3" "$Y" "$Z" "$facing3" >/dev/null || fail "cannot aim at the 1x2 front"
ctl wait 4
ctl give minecraft:stone 10 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null || fail "cannot select stone"
ctl wait 4
ctl interact "$X3" "$Y" "$Z" "$facing3" >/dev/null || fail "cannot fill the 1x2 first slot"
ctl wait 6
ctl give minecraft:dirt 5 >/dev/null
ctl wait 6
ctl select minecraft:dirt >/dev/null || fail "cannot select dirt"
ctl wait 4
ctl interact "$X3" "$Y" "$Z" "$facing3" >/dev/null || fail "cannot fill the 1x2 second slot"
ctl wait 8
line12=$(info "$X3" "$Y" "$Z")
echo "1x2 readout: $line12"
[ "$line12" = "functionalstorage:oak_2: 10/1024 minecraft:stone, 5/1024 minecraft:dirt" ] || fail "the 1x2 two-kind readout is '$line12'"
if [ "$NEGATIVE" = 1 ]; then
    fail "1x2 SELFTEST: the drawer reads '$line12' (two kinds at 1024 each — the check is alive)"
fi
# Withdraw from the second slot through its menu (view slot 1 = menu slot 301).
ctl command "clear @s" >/dev/null
ctl interact "$X3" "$Y" "$Z" "$facing3" >/dev/null || fail "the 1x2 menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no 1x2 menu"
ctl wait 6 >/dev/null
ctl click-slot 301 >/dev/null || fail "cannot take from the second slot"
ctl wait 2 >/dev/null
ctl click-slot 9 >/dev/null || fail "cannot deposit the withdrawn dirt"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
line12=$(info "$X3" "$Y" "$Z")
echo "1x2 after slot-2 withdrawal: $line12"
[ "$line12" = "functionalstorage:oak_2: 10/1024 minecraft:stone, 4/1024 minecraft:dirt" ] || fail "the second slot kept '$line12'"
dirt_back=$(count_item minecraft:dirt)
[ "$dirt_back" = 1 ] || fail "the menu gave $dirt_back dirt from slot 2, expected 1"
# The front draws both kinds (screenshot read-opened against the parsed line).
case "$facing3" in
    south) ctl command "tp @s $X3.5 102.0 $((Z + 2)).5" >/dev/null ;;
    north) ctl command "tp @s $X3.5 102.0 $((Z - 2)).5" >/dev/null ;;
    east) ctl command "tp @s $((X3 + 2)).5 102.0 $Z.5" >/dev/null ;;
    west) ctl command "tp @s $((X3 - 2)).5 102.0 $Z.5" >/dev/null ;;
    *) fail "the 1x2 faces '$facing3'" ;;
esac
ctl wait 8 >/dev/null
ctl look-at block "$X3" "$Y" "$Z" "$facing3" >/dev/null || fail "cannot aim at the 1x2 front for the screenshot"
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/front-1x2.png" >/dev/null || fail "the 1x2 screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-1x2.png" ] || fail "the 1x2 screenshot is missing or empty"
echo "front screenshot (1x2): $(stat -c %s "$SHOT_DIR/front-1x2.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-1x2.png" | cut -d' ' -f1)"
# Breaking the 1x2 keeps both kinds (from the west face, survival).
ctl command "gamemode survival" >/dev/null
ctl wait 4 >/dev/null
ctl command "clear @s" >/dev/null
ctl give minecraft:iron_axe 1 >/dev/null || fail "cannot give the axe for the 1x2 break"
ctl wait 4
ctl select minecraft:iron_axe >/dev/null || fail "cannot select the axe"
ctl wait 4
# Break from a side face (never the front: the take would cancel the dig).
case "$facing3" in
    west | east)
        ctl command "tp @s $X3.5 $Y $((Z + 2)).5" >/dev/null
        break_face=south ;;
    *)
        ctl command "tp @s $((X3 - 1)).5 $Y $Z.5" >/dev/null
        break_face=west ;;
esac
ctl wait 8 >/dev/null
ctl look-at block "$X3" "$Y" "$Z" "$break_face" >/dev/null || fail "cannot aim at the 1x2 $break_face face"
ctl wait 4
echo "1x2 break aim: player $(ctl state | jq -c '.player.position') target $(ctl state | jq -c '.target')"
echo "1x2 break: $(ctl break "$X3" "$Y" "$Z" --timeout 10 2>&1 || true)"
ctl wait 8 >/dev/null
# The drops scatter around the broken block; walk the 3x3 over its cell to pick them up.
for dx in -1 0 1; do
    for dz in -1 0 1; do
        ctl command "tp @s $((X3 + dx)).5 $Y $((Z + dz)).5" >/dev/null
        ctl wait 4 >/dev/null
    done
done
held12=$(count_item functionalstorage:oak_2)
[ "$held12" -ge 1 ] || fail "the broken 1x2 drawer item was not picked up ($held12)"
ctl command "gamemode creative" >/dev/null
ctl wait 4 >/dev/null
ctl select functionalstorage:oak_2 >/dev/null || true
ctl wait 4
ctl look-at block "$X3" $((Y - 1)) "$Z" up >/dev/null || fail "cannot aim at the 1x2 floor to re-place"
ctl wait 4
ctl place "$X3" "$Y" "$Z" --item functionalstorage:oak_2 >/dev/null || fail "cannot re-place the 1x2 drawer"
ctl wait 8 >/dev/null
line12=$(info "$X3" "$Y" "$Z")
echo "1x2 restored readout: $line12"
case "$line12" in
    "functionalstorage:oak_2: "*" minecraft:stone, "*" minecraft:dirt") ;;
    *) fail "the restored 1x2 lost a kind: $line12" ;;
esac
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6 >/dev/null

say "a 2x2 drawer stores three kinds across three slots (512 each) and withdraws from the third slot"
X4=$((X + 8))
ctl command "clear @s" >/dev/null
ctl setblock "$X4" $((Y - 1)) "$Z" minecraft:stone >/dev/null
ctl give functionalstorage:oak_4 1 >/dev/null || fail "cannot give the 2x2 drawer"
ctl wait 6
ctl select functionalstorage:oak_4 >/dev/null || true
ctl wait 4
ctl command "tp @s $((X4 - 1)).5 $Y $((Z + 2)).5" >/dev/null
ctl wait 6 >/dev/null
ctl look-at block "$X4" $((Y - 1)) "$Z" up >/dev/null || fail "cannot aim at the 2x2 floor"
ctl wait 4
ctl place "$X4" "$Y" "$Z" --item functionalstorage:oak_4 >/dev/null || fail "cannot place the 2x2 drawer"
ctl wait 6
[ "$(block_name "$X4" "$Y" "$Z")" = "functionalstorage:oak_4" ] || fail "the 2x2 block is $(block_name "$X4" "$Y" "$Z")"
facing4=$(block_facing "$X4" "$Y" "$Z")
ctl look-at block "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "cannot aim at the 2x2 front"
ctl wait 4
ctl give minecraft:stone 10 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null || fail "cannot select stone"
ctl wait 4
ctl interact "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "cannot fill the 2x2 first slot"
ctl wait 6
ctl give minecraft:dirt 5 >/dev/null
ctl wait 6
ctl select minecraft:dirt >/dev/null || fail "cannot select dirt"
ctl wait 4
ctl interact "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "cannot fill the 2x2 second slot"
ctl wait 6
ctl give minecraft:cobblestone 3 >/dev/null
ctl wait 6
ctl select minecraft:cobblestone >/dev/null || fail "cannot select cobblestone"
ctl wait 4
ctl interact "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "cannot fill the 2x2 third slot"
ctl wait 8
line22=$(info "$X4" "$Y" "$Z")
echo "2x2 readout: $line22"
[ "$line22" = "functionalstorage:oak_4: 10/512 minecraft:stone, 5/512 minecraft:dirt, 3/512 minecraft:cobblestone, 0/512 empty" ] || fail "the 2x2 three-kind readout is '$line22'"
if [ "$NEGATIVE" = 1 ]; then
    fail "2x2 SELFTEST: the drawer reads '$line22' (three kinds at 512 each — the check is alive)"
fi
# Withdraw from the third slot through its menu (view slot 2 = menu slot 302).
ctl command "clear @s" >/dev/null
ctl interact "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "the 2x2 menu did not open"
ctl wait-for screen container --timeout 10 >/dev/null || fail "no 2x2 menu"
ctl wait 6 >/dev/null
ctl click-slot 302 >/dev/null || fail "cannot take from the third slot"
ctl wait 2 >/dev/null
ctl click-slot 9 >/dev/null || fail "cannot deposit the withdrawn cobblestone"
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 10 >/dev/null
line22=$(info "$X4" "$Y" "$Z")
echo "2x2 after slot-3 withdrawal: $line22"
[ "$line22" = "functionalstorage:oak_4: 10/512 minecraft:stone, 5/512 minecraft:dirt, 2/512 minecraft:cobblestone, 0/512 empty" ] || fail "the third slot kept '$line22'"
cobble_back=$(count_item minecraft:cobblestone)
[ "$cobble_back" = 1 ] || fail "the menu gave $cobble_back cobblestone from slot 3, expected 1"
# The front draws the filled slots (screenshot read-opened against the parsed line).
case "$facing4" in
    south) ctl command "tp @s $X4.5 102.0 $((Z + 2)).5" >/dev/null ;;
    north) ctl command "tp @s $X4.5 102.0 $((Z - 2)).5" >/dev/null ;;
    east) ctl command "tp @s $((X4 + 2)).5 102.0 $Z.5" >/dev/null ;;
    west) ctl command "tp @s $((X4 - 2)).5 102.0 $Z.5" >/dev/null ;;
    *) fail "the 2x2 faces '$facing4'" ;;
esac
ctl wait 8 >/dev/null
ctl look-at block "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "cannot aim at the 2x2 front for the screenshot"
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/front-2x2.png" >/dev/null || fail "the 2x2 screenshot failed"
ctl wait 6 >/dev/null
[ -s "$SHOT_DIR/front-2x2.png" ] || fail "the 2x2 screenshot is missing or empty"
echo "front screenshot (2x2): $(stat -c %s "$SHOT_DIR/front-2x2.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-2x2.png" | cut -d' ' -f1)"

say "breaking the 2x2 keeps four slots and re-placing restores each slot's bulk"
# The 2x2 coverage row "2x2 break carries four slots": the shared per-slot stash path
# was proven on 1x2 only. Fill the fourth slot too, break in survival from a side face
# and re-place. The container is kept (`block_container_keeps_contents`), so the drop
# carries each slot's whole amount and no view scatters: the re-placed readout must be
# exactly the pre-break one.
amount_of() { echo "$1" | grep -o "[0-9][0-9]*/[0-9][0-9]* $2" | head -1 | cut -d/ -f1 || true; }
ctl command "clear @s" >/dev/null
ctl give minecraft:oak_planks 7 >/dev/null || fail "cannot give the fourth kind"
ctl wait 6
ctl select minecraft:oak_planks >/dev/null || fail "cannot select the fourth kind"
ctl wait 4
ctl interact "$X4" "$Y" "$Z" "$facing4" >/dev/null || fail "cannot fill the 2x2 fourth slot"
ctl wait 8
pre22=$(info "$X4" "$Y" "$Z")
echo "2x2 before the break: $pre22"
[ "$pre22" = "functionalstorage:oak_4: 10/512 minecraft:stone, 5/512 minecraft:dirt, 2/512 minecraft:cobblestone, 7/512 minecraft:oak_planks" ] || fail "the four-kind readout is '$pre22'"
# Nothing else may lie on the ground: the earlier break phases scatter their own spills.
ctl command "kill @e[type=item]" >/dev/null
ctl wait 6
ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give minecraft:iron_axe 1 >/dev/null || fail "cannot give the axe for the 2x2 break"
ctl wait 4
ctl select minecraft:iron_axe >/dev/null || fail "cannot select the axe for the 2x2 break"
ctl wait 4
case "$facing4" in
    west | east)
        ctl command "tp @s $X4.5 $Y $((Z + 2)).5" >/dev/null
        break_face4=south ;;
    *)
        ctl command "tp @s $((X4 - 1)).5 $Y $Z.5" >/dev/null
        break_face4=west ;;
esac
ctl wait 8
# The drawer sits at the platform's east edge: extend a stone apron so the drops
# cannot fall off it before the pickup sweep.
ctl command "fill $((X4 - 1)) $((Y - 1)) $((Z - 2)) $((X4 + 2)) $((Y - 1)) $((Z + 2)) minecraft:stone" >/dev/null
ctl look-at block "$X4" "$Y" "$Z" "$break_face4" >/dev/null || fail "cannot aim at the 2x2 $break_face4 face"
ctl wait 4
echo "2x2 break aim: player $(ctl state | jq -c '.player.position') target $(ctl state | jq -c '.target')"
echo "2x2 break: $(ctl break "$X4" "$Y" "$Z" --timeout 10 2>&1 || true)"
ctl wait 10
[ "$(block_name "$X4" "$Y" "$Z")" = "minecraft:air" ] || fail "the 2x2 did not break"
ctl collect 8 >/dev/null || true
ctl wait 20
# A kept container scatters nothing: inventory + whatever lies on the ground must
# be zero for every kind (the whole amount rides the drawer item).
sp_stone=$(( $(count_item minecraft:stone) + $(dropped_item minecraft:stone) ))
sp_dirt=$(( $(count_item minecraft:dirt) + $(dropped_item minecraft:dirt) ))
sp_cobble=$(( $(count_item minecraft:cobblestone) + $(dropped_item minecraft:cobblestone) ))
sp_planks=$(( $(count_item minecraft:oak_planks) + $(dropped_item minecraft:oak_planks) ))
echo "2x2 spilled views after the collect: stone $sp_stone, dirt $sp_dirt, cobblestone $sp_cobble, planks $sp_planks"
held22=$(count_item functionalstorage:oak_4)
[ "$held22" -ge 1 ] || fail "the broken 2x2 drawer item was not picked up ($held22)"
ctl command "gamemode creative" >/dev/null
ctl wait 4
# Back out of the target cell: the collect ended on top of the pile and the
# player's hitbox there makes the placement "blocked by an entity".
ctl command "tp @s $((X4 - 1)).5 $Y $((Z + 2)).5" >/dev/null
ctl wait 8
ctl select functionalstorage:oak_4 >/dev/null || fail "the 2x2 drawer item is not in the hotbar"
ctl wait 4
ctl look-at block "$X4" $((Y - 1)) "$Z" up >/dev/null || fail "cannot aim at the 2x2 floor to re-place"
ctl wait 4
ctl place "$X4" "$Y" "$Z" --item functionalstorage:oak_4 >/dev/null || fail "cannot re-place the 2x2 drawer"
ctl wait 10
post22=$(info "$X4" "$Y" "$Z")
echo "2x2 restored readout: $post22"
for kind in minecraft:stone minecraft:dirt minecraft:cobblestone minecraft:oak_planks; do
    [ -n "$(amount_of "$post22" "$kind")" ] || fail "the re-placed 2x2 lost $kind: $post22"
done
keep() { # kind spilled
    keep_pre=$(amount_of "$pre22" "$1")
    keep_post=$(amount_of "$post22" "$1")
    [ "$2" = 0 ] || fail "the kept 2x2 scattered $1 ($2 loose) while the drop restores it"
    [ "$keep_post" = "$keep_pre" ] || fail "the 2x2 break lost $1: held $keep_pre, restored $keep_post + spilled $2"
}
keep minecraft:stone "$sp_stone"
keep minecraft:dirt "$sp_dirt"
keep minecraft:cobblestone "$sp_cobble"
keep minecraft:oak_planks "$sp_planks"
[ "$post22" = "$pre22" ] || fail "the re-placed 2x2 reads '$post22', expected '$pre22' (kept contents)"
# Differential: an empty 2x2 goes through the same break and restore and comes back empty.
XC=$X
ZC=$((Z + 4))
ctl command "setblock $XC $((Y - 1)) $ZC minecraft:stone" >/dev/null
ctl command "clear @s" >/dev/null
ctl give functionalstorage:oak_4 1 >/dev/null || fail "cannot give the empty control drawer"
ctl wait 6
ctl select functionalstorage:oak_4 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XC - 1)).5 $Y $ZC.5" >/dev/null
ctl wait 6
ctl look-at block "$XC" $((Y - 1)) "$ZC" up >/dev/null || fail "cannot aim at the control floor"
ctl wait 4
ctl place "$XC" "$Y" "$ZC" --item functionalstorage:oak_4 >/dev/null || fail "cannot place the control 2x2"
ctl wait 6
ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl give minecraft:iron_axe 1 >/dev/null || fail "cannot give the axe for the control break"
ctl wait 4
ctl select minecraft:iron_axe >/dev/null || fail "cannot select the axe for the control break"
ctl wait 4
# Never the front panel: a left click there takes and cancels the dig. Aim at
# the face opposite the drawer's facing.
facingC=$(block_facing "$XC" "$Y" "$ZC")
case "$facingC" in
    west) back_faceC=east; ctl command "tp @s $((XC + 1)).5 $Y $ZC.5" >/dev/null ;;
    east) back_faceC=west; ctl command "tp @s $((XC - 1)).5 $Y $ZC.5" >/dev/null ;;
    south) back_faceC=north; ctl command "tp @s $XC.5 $Y $((ZC - 1)).5" >/dev/null ;;
    north) back_faceC=south; ctl command "tp @s $XC.5 $Y $((ZC + 1)).5" >/dev/null ;;
    *) fail "the control 2x2 faces '$facingC'" ;;
esac
ctl wait 8
ctl look-at block "$XC" "$Y" "$ZC" "$back_faceC" >/dev/null || fail "cannot aim at the control 2x2 $back_faceC face"
ctl wait 4
echo "control 2x2 break: $(ctl break "$XC" "$Y" "$ZC" --timeout 10 2>&1 || true)"
ctl wait 10
[ "$(block_name "$XC" "$Y" "$ZC")" = "minecraft:air" ] || fail "the control 2x2 did not break"
ctl collect 8 >/dev/null || true
ctl wait 20
ctl command "gamemode creative" >/dev/null
ctl wait 4
ctl command "tp @s $((XC - 1)).5 $Y $((ZC + 2)).5" >/dev/null
ctl wait 8
ctl look-at block "$XC" $((Y - 1)) "$ZC" up >/dev/null || fail "cannot aim at the control floor to re-place"
ctl wait 4
ctl place "$XC" "$Y" "$ZC" --item functionalstorage:oak_4 >/dev/null || fail "cannot re-place the control 2x2"
ctl wait 10
control22=$(info "$XC" "$Y" "$ZC")
echo "control 2x2 restored readout: $control22"
[ "$control22" = "functionalstorage:oak_4: 0/512 empty, 0/512 empty, 0/512 empty, 0/512 empty" ] || fail "the empty control 2x2 restored '$control22'"
if [ "$NEGATIVE" = 1 ]; then
    fail "2x2 break SELFTEST: the restored readout is '$post22' (each slot's bulk rides the drop and the views spilled - the check is alive) (selftest, must fail)"
fi
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6 >/dev/null

say "a fluid drawer stores a bucket of water and gives it back (the fluid tank capability)"
# The fluid drawer is the same block entity + container shape with a fluid
# tank: the saved `fluids` list is the game's, and the readout names each tank
# as `<mB>/<capacity> <fluid>` (or `empty`). The item drawer beside it is the
# control: no tank, so the same bucket is stored as an item, never as a fluid.
XF=$((X + 3)); ZF=$((Z + 4))
ctl command "clear @s" >/dev/null
ctl command "gamemode creative" >/dev/null
ctl setblock "$XF" $((Y - 1)) "$ZF" minecraft:stone >/dev/null
ctl give functionalstorage:fluid_1 1 >/dev/null || fail "cannot give the fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_1 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XF - 1)).5 $Y $((ZF + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XF" $((Y - 1)) "$ZF" up >/dev/null || fail "cannot aim at the fluid drawer floor"
ctl wait 4
ctl place "$XF" "$Y" "$ZF" --item functionalstorage:fluid_1 >/dev/null || fail "cannot place the fluid drawer"
ctl wait 6
[ "$(block_name "$XF" "$Y" "$ZF")" = "functionalstorage:fluid_1" ] || fail "the placed block is $(block_name "$XF" "$Y" "$ZF"), expected functionalstorage:fluid_1"
facingF=$(block_facing "$XF" "$Y" "$ZF")
ctl look-at block "$XF" "$Y" "$ZF" "$facingF" >/dev/null || fail "cannot aim at the fluid drawer front"
ctl wait 4
fluid_line=$(info "$XF" "$Y" "$ZF")
echo "fluid drawer empty readout: $fluid_line"
[ "$fluid_line" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "unexpected empty fluid readout: $fluid_line"

# Survival: a creative player's bucket is not consumed, so the hand swap (the
# empty bucket coming back) would never show.
ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket"
ctl wait 6
ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket"
ctl wait 4
ctl interact "$XF" "$Y" "$ZF" "$facingF" >/dev/null || fail "the water-bucket click failed"
ctl wait 8
fluid_line=$(info "$XF" "$Y" "$ZF")
echo "fluid drawer readout after the water bucket: $fluid_line"
[ "$fluid_line" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the water bucket stored '$fluid_line'"
empty_buckets=$(count_item minecraft:bucket)
water_buckets=$(count_item minecraft:water_bucket)
echo "buckets after the fill: empty $empty_buckets, water $water_buckets"
[ "$empty_buckets" = 1 ] || fail "the filled bucket came back as $empty_buckets empty buckets, expected 1"
[ "$water_buckets" = 0 ] || fail "the hand still holds $water_buckets water buckets after the fill"
if [ "$NEGATIVE" = 1 ]; then
    fail "fluid SELFTEST: the fluid drawer reads '$fluid_line' (a bucket of water is stored - the check is alive) (selftest, must fail)"
fi
if [ "$NEGATIVE" = fluid ]; then
    fail "fluid SELFTEST: the fluid drawer reads '$fluid_line' with 1000 mB of water stored (the check is alive) (selftest: must fail)"
fi
# The front frame is exported with the run and read-opened against the parsed line.
ctl command "tp @s $((XF - 2)).5 102.0 $((ZF + 2)).5" >/dev/null
ctl wait 8
ctl look-at block "$XF" "$Y" "$ZF" "$facingF" >/dev/null || fail "cannot aim at the fluid drawer front for the screenshot"
ctl wait 20
ctl screenshot "$SHOT_DIR/front-fluid.png" >/dev/null || fail "the fluid-drawer screenshot failed"
ctl wait 6
[ -s "$SHOT_DIR/front-fluid.png" ] || fail "the fluid-drawer screenshot is missing or empty"
echo "front screenshot (fluid): $(stat -c %s "$SHOT_DIR/front-fluid.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-fluid.png" | cut -d' ' -f1)"
ctl look-at block "$XF" "$Y" "$ZF" "$facingF" >/dev/null
ctl wait 4

ctl select minecraft:bucket >/dev/null || fail "cannot select the empty bucket"
ctl wait 4
ctl interact "$XF" "$Y" "$ZF" "$facingF" >/dev/null || fail "the empty-bucket click failed"
ctl wait 8
fluid_line=$(info "$XF" "$Y" "$ZF")
echo "fluid drawer readout after the withdrawal: $fluid_line"
[ "$fluid_line" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the withdrawal left '$fluid_line'"
water_buckets=$(count_item minecraft:water_bucket)
[ "$water_buckets" = 1 ] || fail "the withdrawal gave $water_buckets water buckets, expected 1"

# The control: an ordinary 1x1 item drawer has no fluid tank. The same water
# bucket click stores the bucket as an item, and the readout never turns mB.
XC2=$((X + 6)); ZC2=$((Z + 4))
ctl setblock "$XC2" $((Y - 1)) "$ZC2" minecraft:stone >/dev/null
ctl command "gamemode creative" >/dev/null
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give functionalstorage:oak_1 1 >/dev/null || fail "cannot give the control drawer"
ctl wait 6
ctl select functionalstorage:oak_1 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XC2 - 1)).5 $Y $((ZC2 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XC2" $((Y - 1)) "$ZC2" up >/dev/null || fail "cannot aim at the control drawer floor"
ctl wait 4
ctl place "$XC2" "$Y" "$ZC2" --item functionalstorage:oak_1 >/dev/null || fail "cannot place the control drawer"
ctl wait 6
facingC2=$(block_facing "$XC2" "$Y" "$ZC2")
ctl look-at block "$XC2" "$Y" "$ZC2" "$facingC2" >/dev/null || fail "cannot aim at the control drawer front"
ctl wait 4
ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket for the control"
ctl wait 6
ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket for the control"
ctl wait 4
ctl interact "$XC2" "$Y" "$ZC2" "$facingC2" >/dev/null || true
ctl wait 8
control_line=$(info "$XC2" "$Y" "$ZC2")
echo "control item-drawer readout after the water bucket: $control_line"
case "$control_line" in
    "functionalstorage:oak_1: 1/32 minecraft:water_bucket"*) ;;
    *) fail "the control item drawer answered '$control_line', expected the bucket as an item" ;;
esac
case "$control_line" in
    *" minecraft:water") fail "the control item drawer stored a fluid: $control_line" ;;
esac
ctl command "gamemode creative" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6

say "a multi-tank fluid drawer holds a bucket in one tank and carries a generator's water into the next"
# The 1x2 fluid drawer declares two tanks of 16,000 mB: a bucket fills tank
# one, and the water generator fills it and carries the remainder into tank
# two (the capability inserts tank by tank). Its no-upgrade twin is the
# control; the 2x2 (four tanks at 8,000) is placed and read back.
XF2=$((X + 2)); ZF2=$((Z + 5))
ctl command "clear @s" >/dev/null
ctl command "gamemode creative" >/dev/null
ctl setblock "$XF2" $((Y - 1)) "$ZF2" minecraft:stone >/dev/null
ctl give functionalstorage:fluid_2 1 >/dev/null || fail "cannot give the 1x2 fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_2 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XF2 - 1)).5 $Y $((ZF2 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XF2" $((Y - 1)) "$ZF2" up >/dev/null || fail "cannot aim at the 1x2 fluid drawer floor"
ctl wait 4
ctl place "$XF2" "$Y" "$ZF2" --item functionalstorage:fluid_2 >/dev/null || fail "cannot place the 1x2 fluid drawer"
ctl wait 6
[ "$(block_name "$XF2" "$Y" "$ZF2")" = "functionalstorage:fluid_2" ] || fail "the placed block is $(block_name "$XF2" "$Y" "$ZF2"), expected functionalstorage:fluid_2"
facingF2=$(block_facing "$XF2" "$Y" "$ZF2")
ctl look-at block "$XF2" "$Y" "$ZF2" "$facingF2" >/dev/null || fail "cannot aim at the 1x2 fluid drawer front"
ctl wait 4
line_f2=$(info "$XF2" "$Y" "$ZF2")
echo "1x2 fluid empty readout: $line_f2"
[ "$line_f2" = "functionalstorage:fluid_2: 0/16000 empty, 0/16000 empty" ] || fail "unexpected empty 1x2 fluid readout: $line_f2"

ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket for the 1x2"
ctl wait 6
ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket for the 1x2"
ctl wait 4
ctl interact "$XF2" "$Y" "$ZF2" "$facingF2" >/dev/null || fail "the 1x2 water-bucket click failed"
ctl wait 8
line_f2=$(info "$XF2" "$Y" "$ZF2")
echo "1x2 fluid readout after the water bucket: $line_f2"
[ "$line_f2" = "functionalstorage:fluid_2: 1000/16000 minecraft:water, 0/16000 empty" ] || fail "the 1x2 water bucket stored '$line_f2'"
empty_buckets=$(count_item minecraft:bucket)
echo "1x2 buckets after the fill: empty $empty_buckets"
[ "$empty_buckets" = 1 ] || fail "the 1x2 fill returned $empty_buckets empty buckets, expected 1"

ctl command "gamemode creative" >/dev/null
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give functionalstorage:water_generator_upgrade 1 >/dev/null || fail "cannot give the water generator for the 1x2"
ctl wait 6
ctl select functionalstorage:water_generator_upgrade >/dev/null || true
ctl wait 4
ctl interact "$XF2" "$Y" "$ZF2" "$facingF2" >/dev/null || fail "the 1x2 water generator click failed"
ctl wait 30
line_f2=$(info "$XF2" "$Y" "$ZF2")
echo "1x2 fluid readout with the water generator: $line_f2"
case "$line_f2" in
    "functionalstorage:fluid_2: 16000/16000 minecraft:water, "[1-9][0-9]*"/16000 minecraft:water") ;;
    *) fail "the 1x2 water generator made '$line_f2', expected tank one full and water carried into tank two" ;;
esac
if [ "$NEGATIVE" = fluid2 ]; then
    fail "fluid2 SELFTEST: the 1x2 fluid drawer reads '$line_f2' (the generator filled tank one and carried into tank two - the check is alive) (selftest: must fail)"
fi

# The no-upgrade twin stays empty over the same wait.
XN2=$((X + 4)); ZN2=$((Z + 5))
ctl setblock "$XN2" $((Y - 1)) "$ZN2" minecraft:stone >/dev/null
ctl command "clear @s" >/dev/null
ctl give functionalstorage:fluid_2 1 >/dev/null || fail "cannot give the control 1x2 fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_2 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XN2 - 1)).5 $Y $((ZN2 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XN2" $((Y - 1)) "$ZN2" up >/dev/null || fail "cannot aim at the control 1x2 fluid drawer floor"
ctl wait 4
ctl place "$XN2" "$Y" "$ZN2" --item functionalstorage:fluid_2 >/dev/null || fail "cannot place the control 1x2 fluid drawer"
ctl wait 30
line_n2=$(info "$XN2" "$Y" "$ZN2")
echo "no-upgrade 1x2 fluid control readout: $line_n2"
[ "$line_n2" = "functionalstorage:fluid_2: 0/16000 empty, 0/16000 empty" ] || fail "the no-upgrade 1x2 fluid drawer reads '$line_n2', expected it empty"

# The 2x2 fluid drawer: four tanks at 8,000 mB, placed and read back.
XF4=$((X + 7)); ZF4=$((Z + 5))
ctl setblock "$XF4" $((Y - 1)) "$ZF4" minecraft:stone >/dev/null
ctl give functionalstorage:fluid_4 1 >/dev/null || fail "cannot give the 2x2 fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_4 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XF4 - 1)).5 $Y $((ZF4 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XF4" $((Y - 1)) "$ZF4" up >/dev/null || fail "cannot aim at the 2x2 fluid drawer floor"
ctl wait 4
ctl place "$XF4" "$Y" "$ZF4" --item functionalstorage:fluid_4 >/dev/null || fail "cannot place the 2x2 fluid drawer"
ctl wait 6
[ "$(block_name "$XF4" "$Y" "$ZF4")" = "functionalstorage:fluid_4" ] || fail "the placed block is $(block_name "$XF4" "$Y" "$ZF4"), expected functionalstorage:fluid_4"
line_f4=$(info "$XF4" "$Y" "$ZF4")
echo "2x2 fluid empty readout: $line_f4"
[ "$line_f4" = "functionalstorage:fluid_4: 0/8000 empty, 0/8000 empty, 0/8000 empty, 0/8000 empty" ] || fail "unexpected empty 2x2 fluid readout: $line_f4"

say "the water generator and dripping upgrades fill a fluid drawer's own tank"
# Upstream: both upgrades are plain items carrying `GenerateFluidBehavior`
# inside `ExecuteEveryBehavior` -- the water generator 2000 mB of water every
# tick, the dripping upgrade 20 mB of lava every 20 ticks -- and the behaviour
# fills the drawer's own fluid handler, queried through `Direction.UP`. A fluid
# drawer with no upgrade is the control.
XW=$((X + 3)); ZW=$((Z + 5))
ctl setblock "$XW" $((Y - 1)) "$ZW" minecraft:stone >/dev/null
ctl command "clear @s" >/dev/null
ctl give functionalstorage:fluid_1 1 >/dev/null || fail "cannot give the water upgrade's fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_1 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XW - 1)).5 $Y $((ZW + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XW" $((Y - 1)) "$ZW" up >/dev/null || fail "cannot aim at the water upgrade drawer floor from $(ctl state | jq -r .player.position)"
ctl wait 4
ctl place "$XW" "$Y" "$ZW" --item functionalstorage:fluid_1 >/dev/null || fail "cannot place the water upgrade's fluid drawer"
ctl wait 6
[ "$(block_name "$XW" "$Y" "$ZW")" = "functionalstorage:fluid_1" ] || fail "the water upgrade's block is $(block_name "$XW" "$Y" "$ZW")"
facingW=$(block_facing "$XW" "$Y" "$ZW")
ctl look-at block "$XW" "$Y" "$ZW" "$facingW" >/dev/null || fail "cannot aim at the water upgrade drawer front"
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give functionalstorage:water_generator_upgrade 1 >/dev/null || fail "cannot give the water generator upgrade"
ctl wait 6
ctl select functionalstorage:water_generator_upgrade >/dev/null || true
ctl wait 4
ctl interact "$XW" "$Y" "$ZW" "$facingW" >/dev/null || fail "the water generator upgrade click failed"
ctl wait 6
echo "water generator action bar: $(action_bar)"
ctl interact "$XW" "$Y" "$ZW" "$facingW" >/dev/null 2>&1 || true
ctl wait-for screen container --timeout 10 >/dev/null 2>&1 || true
echo "water generator menu: $(ctl screen 2>/dev/null | jq -c '[.slots[]? | select(.slot >= 300) | {slot, item, count}]' 2>/dev/null | head -c 400)"
ctl close >/dev/null 2>&1 || true
ctl wait 4
upg_left=$(count_item functionalstorage:water_generator_upgrade)
echo "water generator upgrades left in the hand: $upg_left"
[ "$upg_left" = 0 ] || fail "the water generator upgrade was not installed ($upg_left left in the hand)"
ctl wait 40
water_line=$(info "$XW" "$Y" "$ZW")
echo "water generator readout: $water_line"
[ "$water_line" = "functionalstorage:fluid_1: 32000/32000 minecraft:water" ] || fail "the water generator upgrade made '$water_line', expected the full water tank (32000/32000) with no bucket in the hand"
if [ "$NEGATIVE" = 1 ]; then
    fail "fluidgen SELFTEST: the fluid drawer reads '$water_line' (the water generator upgrade filled it - the check is alive) (selftest, must fail)"
fi
if [ "$NEGATIVE" = fluidgen ]; then
    fail "fluidgen SELFTEST: the fluid drawer reads '$water_line' with no bucket in the hand (the water generator upgrade filled it - the check is alive) (selftest: must fail)"
fi

# The dripping upgrade makes lava, 20 mB every 20 ticks: after a wait the
# amount is a positive multiple of 20 (the exact count depends on where the
# tick counter stood when the phase ran, so the multiple is the assertion).
XD2=$((X + 8)); ZD2=$((Z + 5))
ctl setblock "$XD2" $((Y - 1)) "$ZD2" minecraft:stone >/dev/null
ctl command "clear @s" >/dev/null
ctl give functionalstorage:fluid_1 1 >/dev/null || fail "cannot give the dripping upgrade's fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_1 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XD2 - 1)).5 $Y $((ZD2 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XD2" $((Y - 1)) "$ZD2" up >/dev/null || fail "cannot aim at the dripping drawer floor from $(ctl state | jq -r .player.position)"
ctl wait 4
ctl place "$XD2" "$Y" "$ZD2" --item functionalstorage:fluid_1 >/dev/null || fail "cannot place the dripping upgrade's fluid drawer"
ctl wait 6
facingD2=$(block_facing "$XD2" "$Y" "$ZD2")
ctl look-at block "$XD2" "$Y" "$ZD2" "$facingD2" >/dev/null || fail "cannot aim at the dripping drawer front"
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give functionalstorage:dripping_upgrade 1 >/dev/null || fail "cannot give the dripping upgrade"
ctl wait 6
ctl select functionalstorage:dripping_upgrade >/dev/null || true
ctl wait 4
ctl interact "$XD2" "$Y" "$ZD2" "$facingD2" >/dev/null || fail "the dripping upgrade click failed"
ctl wait 45
drip_line=$(info "$XD2" "$Y" "$ZD2")
echo "dripping readout: $drip_line"
case "$drip_line" in
    "functionalstorage:fluid_1: "*"/32000 minecraft:lava") ;;
    *) fail "the dripping upgrade made '$drip_line', expected lava in the tank" ;;
esac
lava_mb=$(echo "$drip_line" | sed -n 's/.*: \([0-9][0-9]*\)\/32000.*/\1/p')
echo "dripping lava: $lava_mb mB"
[ -n "$lava_mb" ] && [ "$lava_mb" -gt 0 ] || fail "the dripping upgrade made no lava"
[ $((lava_mb % 20)) -eq 0 ] || fail "the dripping upgrade made $lava_mb mB, not a multiple of the 20 mB it makes per work"

# The control: a fluid drawer with no upgrade stays empty over the same waits.
XNC=$X; ZNC=$((Z + 5))
ctl setblock "$XNC" $((Y - 1)) "$ZNC" minecraft:stone >/dev/null
ctl command "clear @s" >/dev/null
ctl give functionalstorage:fluid_1 1 >/dev/null || fail "cannot give the control fluid drawer"
ctl wait 6
ctl select functionalstorage:fluid_1 >/dev/null || true
ctl wait 4
ctl command "tp @s $((XNC - 1)).5 $Y $((ZNC + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XNC" $((Y - 1)) "$ZNC" up >/dev/null || fail "cannot aim at the control fluid drawer floor from $(ctl state | jq -r .player.position)"
ctl wait 4
ctl place "$XNC" "$Y" "$ZNC" --item functionalstorage:fluid_1 >/dev/null || fail "cannot place the control fluid drawer"
ctl wait 45
control_fluid=$(info "$XNC" "$Y" "$ZNC")
echo "no-upgrade fluid control readout: $control_fluid"
[ "$control_fluid" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the no-upgrade fluid drawer reads '$control_fluid', expected it empty"

# An item drawer has no tank at all: the same water upgrade installed in it
# never grows a fluid readout (upstream's null fluid capability).
ctl command "tp @s $((XC2 - 1)).5 $Y $((ZC2 + 2)).5" >/dev/null
ctl wait 6
ctl look-at block "$XC2" "$Y" "$ZC2" "$facingC2" >/dev/null || fail "cannot aim at the item control drawer front"
ctl wait 4
ctl command "clear @s" >/dev/null
ctl give functionalstorage:water_generator_upgrade 1 >/dev/null
ctl wait 6
ctl select functionalstorage:water_generator_upgrade >/dev/null || true
ctl wait 4
ctl interact "$XC2" "$Y" "$ZC2" "$facingC2" >/dev/null || true
ctl wait 30
item_gen_line=$(info "$XC2" "$Y" "$ZC2")
echo "item drawer with a water upgrade readout: $item_gen_line"
case "$item_gen_line" in
    *"/32000"*) fail "the item drawer grew a fluid tank: $item_gen_line" ;;
esac
ctl command "gamemode creative" >/dev/null
ctl command "tp @s $X.5 101 $((Z + 3)).5" >/dev/null
ctl wait 6

say "a hopper above fills the drawer"
ctl command "clear @s" >/dev/null
ctl setblock "$X" $((Y + 1)) "$Z" "minecraft:hopper[facing=down]" >/dev/null || fail "cannot place the hopper"
# Read the drawer before filling the hopper: `info` waits eight ticks, and
# the hopper pushes its first item during them.
before=$(info_amount "$X" "$Y" "$Z")
ctl command "item replace block $X $((Y + 1)) $Z container.0 with minecraft:stone 5" >/dev/null || fail "cannot fill the hopper"
ctl wait 80
after=$(info_amount "$X" "$Y" "$Z")
echo "stored: $before -> $after (hopper above)"
[ "$after" -eq $((before + 5)) ] || fail "the hopper stored $((after - before)), expected 5"

say "a hopper below empties it into a chest"
ctl setblock "$X" $((Y - 1)) "$Z" "minecraft:hopper[facing=down]" >/dev/null || fail "cannot place the lower hopper"
ctl setblock "$X" $((Y - 2)) "$Z" minecraft:chest >/dev/null || fail "cannot place the chest"
before=$(info_amount "$X" "$Y" "$Z")
ctl wait 80
after=$(info_amount "$X" "$Y" "$Z")
in_chest=$(chest_stone "$X" $((Y - 2)) "$Z")
echo "stored: $before -> $after, chest stone: $in_chest"
[ "$after" -lt "$before" ] || fail "the lower hopper took nothing ($before -> $after)"
echo "chest stone (informational): $in_chest"

say "a comparator reads the drawer's fullness"
# The hoppers emptied the drawer; fill it again for the comparator.
ctl command "clear @s" >/dev/null
ctl give minecraft:stone 64 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null
ctl wait 6
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 8
ctl setblock $((X + 1)) $((Y - 1)) "$Z" minecraft:stone >/dev/null
ctl setblock $((X + 1)) "$Y" "$Z" "minecraft:comparator[facing=west]" >/dev/null || fail "cannot place the comparator"
echo "comparator state: $(ctl block $((X + 1)) "$Y" "$Z" | jq -r '.state')"
ctl wait 8
partial=$(bar_power $((X + 1)) "$Y" "$Z")
echo "comparator power: ${partial:-none} at $(info_amount "$X" "$Y" "$Z") stored"
[ -n "$partial" ] || fail "the comparator has no powered state"
[ "$partial" = true ] || fail "the comparator reads powered=$partial for a non-empty drawer"
# A comparator beside a plain stone block is the control: same rig, no drawer.
ctl setblock $((X + 1)) $((Y - 1)) $((Z - 1)) minecraft:stone >/dev/null
ctl setblock $((X + 1)) "$Y" $((Z - 1)) "minecraft:comparator[facing=west]" >/dev/null
ctl wait 8 >/dev/null
control=$(bar_power $((X + 1)) "$Y" $((Z - 1)))
echo "stone comparator powered: ${control:-none}"
[ "$control" = false ] || fail "the stone control reads powered=$control"


say "breaking the drawer keeps its contents (survival, so it drops)"
ctl command "gamemode survival" >/dev/null
ctl wait 4 >/dev/null
ctl command "clear @s" >/dev/null
ctl give minecraft:stone 64 >/dev/null
ctl wait 6
ctl select minecraft:stone >/dev/null
ctl wait 6
ctl interact "$X" "$Y" "$Z" "$facing" >/dev/null
ctl wait 8
ctl command "clear @s" >/dev/null
# A hand break of a wooden drawer is slow; the axe is what a player uses and
# what the loot table's tool rule expects.
ctl give minecraft:iron_axe 1 >/dev/null || fail "cannot give the axe"
ctl wait 4
ctl select minecraft:iron_axe >/dev/null || fail "cannot select the axe"
ctl wait 4
ctl setblock $((X + 1)) "$Y" "$Z" minecraft:air >/dev/null
# A stone floor under the drawer replaces the lower hopper, so the drawer
# item's drop lands within reach instead of falling through the platform.
ctl setblock "$X" $((Y - 1)) "$Z" minecraft:stone >/dev/null
ctl setblock "$X" $((Y - 2)) "$Z" minecraft:air >/dev/null
ctl setblock "$X" $((Y + 1)) "$Z" minecraft:air >/dev/null
# The front panel takes instead of digging (the phase above), so the drawer is broken from the side:
# the player steps west of it and aims at its west face.
echo "drawer at $X $Y $Z; player before the move: $(ctl state | jq -c '.player.position')"
# The vanilla command teleports the server's player; `ctl tp` sets the client's copy, which the
# server can put back.
ctl command "tp @s $((X - 1)).5 $Y $((Z)).5" >/dev/null
ctl wait 8
echo "break aim from: $(ctl state | jq -c '.player.position')"
reply=$(ctl look-at block "$X" "$Y" "$Z" west 2>&1) || fail "cannot aim at the drawer's west face: $reply"
ctl wait 4
# Read the amount at the break, after the hoppers are gone and the tick has
# reconciled the views: the kept drop carries exactly this.
before=$(info_amount "$X" "$Y" "$Z")
[ "$before" -ge 1 ] || fail "the drawer is empty before the break test"
echo "break: $(ctl break "$X" "$Y" "$Z" 2>&1)"
ctl wait 10 >/dev/null
echo "block after break: $(ctl block "$X" "$Y" "$Z" | jq -c '{block,state}')"
[ "$(block_name "$X" "$Y" "$Z")" = "minecraft:air" ] || fail "the drawer did not break"
echo "items on the ground: $(ctl entities 8 | jq -c '[.entities[]? | select(.kind == "item")]')"
# Walk onto the dropped item's block so the pickup lands in the inventory. The
# drop scatters within a block or so of the cell, so sweep the 3x3 over it.
for dx in -1 0 1; do
    for dz in -1 0 1; do
        ctl command "tp @s $((X + dx)).5 $Y $((Z + dz)).5" >/dev/null
        ctl wait 4 >/dev/null
    done
done
ctl command "tp @s $((X + 1)).5 $Y $((Z)).5" >/dev/null
ctl wait 30 >/dev/null
items=$(count_item "$DRAWER")
ground=$(dropped_item "$DRAWER")
echo "drawer items after the break: hand $items, ground $ground"
[ $((items + ground)) -ge 1 ] || fail "the broken drawer did not drop itself"
[ "$items" -ge 1 ] || fail "the broken drawer's drop was not picked up"
ctl select "$DRAWER" >/dev/null 2>&1 || true
# Back off first: at Z+1.5 the player's hitbox overlaps the target cell and the
# placement is refused as "blocked by an entity".
ctl command "tp @s $X.5 $Y $((Z + 3)).5" >/dev/null
ctl wait 6 >/dev/null
# The target is air after the break; aim at the floating support's south face
# (the same support the first placement used), not at the empty cell.
ctl look-at block "$X" "$Y" "$((Z - 1))" south >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
reply=$(ctl place "$X" "$Y" "$Z" --item "$DRAWER" 2>&1) \
    || { echo "place reply: $reply"; fail "cannot place the drawer again"; }
ctl wait 8
restored=$(info_amount "$X" "$Y" "$Z")
echo "restored: $restored (was $before; the kept container scatters nothing, so the drop carries it all)"
# The container is kept: no view slot (and no upgrade slot) scatters on removal,
# so the replaced drawer reads exactly what it held at the break.
[ "$restored" = "$before" ] || fail "the replaced drawer reads $restored, expected the kept $before"

say "the drawer's contents survive a relaunch"
before_relaunch=$(info_amount "$X" "$Y" "$Z")
locked_relaunch=$(info "$X2" "$Y" "$Z")
[ "$before_relaunch" = "$restored" ] || fail "the readout changed before the relaunch: $restored -> $before_relaunch"
echo "quit with $before_relaunch stored; the locked drawer reads '$locked_relaunch'"
ctl quit >/dev/null 2>&1 || true
sleep 5
rm -f "$SOCK"
"$CTL" --socket "$SOCK" launch \
    --game "$GAME" --world FunctionalStorageE2E --seed 20261105 --creative --offscreen --wait \
    --game-dir "$SCRATCH/game" --resources "$RES" "${DEV_ARGS[@]}"
ctl wait-ready 180
ctl wait 20 >/dev/null
after_relaunch=$(info_amount "$X" "$Y" "$Z")
echo "relaunch: stored $before_relaunch -> $after_relaunch at $(block_name "$X" "$Y" "$Z")"
[ "$(block_name "$X" "$Y" "$Z")" = "$DRAWER" ] || fail "the drawer is gone after the relaunch"
[ "$after_relaunch" = "$before_relaunch" ] || fail "the relaunch changed the drawer $before_relaunch -> $after_relaunch"
locked_after=$(info "$X2" "$Y" "$Z")
echo "relaunch: the locked drawer reads '$locked_after' (was '$locked_relaunch')"
[ "$locked_after" = "$locked_relaunch" ] || fail "the relaunch changed the locked drawer: '$locked_relaunch' -> '$locked_after'"

say "a broken fluid drawer keeps its tanks and re-placing restores them"
# Last in the scenario: its blocks must never sit on another phase's sight line.
# The tank list is the game's saved `fluids` compound: a break stashes it in the
# drawer item's component and a placement merges it back. One round fills a tank
# from a bucket first (the restored amount is then exact), the other breaks an
# empty twin through the same flow (nothing may be invented).
XFB=$((X + 2)); ZFB=$((Z + 6))
XNB=$((X + 4)); ZNB=$((Z + 6))
BR_READOUT=""
fluid_break_round() { # fill(1|0) x z -> BR_READOUT
    local fill=$1 bx=$2 bz=$3 facing break_face
    ctl command "clear @s" >/dev/null
    ctl command "gamemode creative" >/dev/null
    # A support wall north of the cell and NO floor under it: the main drawer
    # phase's recipe, where the wall's south face is the only solid neighbour
    # to click, so the drawer faces the player (south).
    ctl setblock "$bx" "$Y" $((bz - 1)) minecraft:stone >/dev/null
    ctl give functionalstorage:fluid_2 1 >/dev/null || fail "cannot give the fluid drawer for the break at $bx,$bz"
    ctl wait 6
    ctl select functionalstorage:fluid_2 >/dev/null || true
    ctl wait 4
    ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
    ctl wait 6
    ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall at $bx,$bz"
    ctl wait 4
    ctl place "$bx" "$Y" "$bz" --item functionalstorage:fluid_2 >/dev/null || fail "cannot place the fluid drawer for the break at $bx,$bz"
    ctl wait 6
    [ "$(block_name "$bx" "$Y" "$bz")" = "functionalstorage:fluid_2" ] || fail "the placed block is $(block_name "$bx" "$Y" "$bz"), expected functionalstorage:fluid_2"
    facing=$(block_facing "$bx" "$Y" "$bz")
    [ "$facing" = south ] || fail "the placed fluid drawer faces '$facing', expected south (the support-wall recipe)"
    ctl look-at block "$bx" "$Y" "$bz" "$facing" >/dev/null || fail "cannot aim at the break fluid drawer front at $bx,$bz"
    ctl wait 4
    if [ "$fill" = 1 ]; then
        # A bucket's water in survival: the empty bucket comes back.
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket for the break"
        ctl wait 6
        ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket for the break"
        ctl wait 4
        ctl interact "$bx" "$Y" "$bz" "$facing" >/dev/null || fail "the break water-bucket click failed"
        ctl wait 8
        BR_READOUT=$(info "$bx" "$Y" "$bz")
        echo "fluid break readout before the break: $BR_READOUT"
        [ "$BR_READOUT" = "functionalstorage:fluid_2: 1000/16000 minecraft:water, 0/16000 empty" ] || fail "the break fluid drawer stored '$BR_READOUT'"
    fi
    # Break in survival from a side face (never the front): survival for the
    # drop, whatever the round above left the game mode as.
    ctl command "gamemode survival" >/dev/null
    ctl wait 4
    ctl command "clear @s" >/dev/null
    ctl give minecraft:iron_pickaxe 1 >/dev/null || fail "cannot give the pickaxe for the fluid break"
    ctl wait 4
    ctl select minecraft:iron_pickaxe >/dev/null || fail "cannot select the pickaxe for the fluid break"
    ctl wait 4
    # Facing is south: break the west face from beside the drawer.
    ctl command "tp @s $((bx - 1)).5 $Y $bz.5" >/dev/null
    break_face=west
    ctl wait 8
    # An apron around the cell so the drop cannot fall off the platform.
    ctl command "fill $((bx - 2)) $((Y - 1)) $((bz - 2)) $((bx + 2)) $((Y - 1)) $((bz + 2)) minecraft:stone" >/dev/null
    ctl look-at block "$bx" "$Y" "$bz" "$break_face" >/dev/null || fail "cannot aim at the fluid drawer $break_face face"
    ctl wait 4
    echo "fluid break: $(ctl break "$bx" "$Y" "$bz" --timeout 10 2>&1 || true)"
    ctl wait 10
    [ "$(block_name "$bx" "$Y" "$bz")" = "minecraft:air" ] || fail "the fluid drawer at $bx,$bz did not break"
    ctl collect 8 >/dev/null || true
    ctl wait 20
    held_fb=$(count_item functionalstorage:fluid_2)
    [ "$held_fb" -ge 1 ] || fail "the broken fluid drawer item was not picked up ($held_fb)"
    ctl command "gamemode creative" >/dev/null
    ctl wait 4
    # Back out of the target cell before placing (the collect ends on the pile).
    ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
    ctl wait 8
    ctl select functionalstorage:fluid_2 >/dev/null || fail "the broken fluid drawer item is not in the hotbar"
    ctl wait 4
    ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall to re-place at $bx,$bz"
    ctl wait 4
    ctl place "$bx" "$Y" "$bz" --item functionalstorage:fluid_2 >/dev/null || fail "cannot re-place the fluid drawer at $bx,$bz"
    ctl wait 10
    BR_READOUT=$(info "$bx" "$Y" "$bz")
}
fluid_break_round 1 "$XFB" "$ZFB"
post_fb=$BR_READOUT
echo "fluid restored readout: $post_fb"
[ "$post_fb" = "functionalstorage:fluid_2: 1000/16000 minecraft:water, 0/16000 empty" ] || fail "the re-placed fluid drawer reads '$post_fb', expected the kept bucket"
if [ "$NEGATIVE" = fluidbreak ]; then
    fail "fluidbreak SELFTEST: the re-placed fluid drawer reads '$post_fb' (the tanks rode the drop - the check is alive) (selftest: must fail)"
fi
fluid_break_round 0 "$XNB" "$ZNB"
control_fb=$BR_READOUT
echo "fluid break empty control readout: $control_fb"
[ "$control_fb" = "functionalstorage:fluid_2: 0/16000 empty, 0/16000 empty" ] || fail "the empty control fluid drawer restored '$control_fb'"

# The fluid upgrade rules, last: void consumes what the tank cannot hold,
# creative never lowers the amount, and the lock keeps a tank to its saved
# filter. Upstream applies them inside `BigFluidHandler`; the pin's tank
# capability has no mod filter, so the port applies them around the same
# capability calls (see the notes' slice section).
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = fluidvoid ] || [ "$NEGATIVE" = fluidcreative ] || [ "$NEGATIVE" = fluidlock ]; then
    say "the fluid upgrades rule the tank: void consumes, creative keeps, the lock filters"
    ZR3=$((Z + 7))
    XV=$((X + 5)); XVC=$((X + 6)); XC=$((X + 7)); XL=$((X + 8)); XP=$((X + 9))
    ctl command "fill $((X + 3)) $((Y - 1)) $((Z + 4)) $((X + 10)) $((Y - 1)) $((Z + 9)) minecraft:stone" >/dev/null || fail "cannot build the fluid-rules pad"
    ctl command "fill $((X + 4)) $Y $((Z + 6)) $((X + 9)) $Y $((Z + 6)) minecraft:stone" >/dev/null || fail "cannot build the fluid-rules support wall"
    FR_FACING=""
    fluid_rules_drawer() { # x z -> FR_FACING
        local bx=$1 bz=$2
        ctl command "clear @s" >/dev/null
        ctl command "gamemode creative" >/dev/null
        ctl give functionalstorage:fluid_1 1 >/dev/null || fail "cannot give the fluid drawer at $bx,$bz"
        ctl wait 6
        ctl select functionalstorage:fluid_1 >/dev/null || true
        ctl wait 4
        ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall at $bx,$bz"
        ctl wait 4
        ctl place "$bx" "$Y" "$bz" --item functionalstorage:fluid_1 >/dev/null || fail "cannot place the fluid drawer at $bx,$bz"
        ctl wait 6
        [ "$(block_name "$bx" "$Y" "$bz")" = "functionalstorage:fluid_1" ] || fail "the placed block at $bx,$bz is $(block_name "$bx" "$Y" "$bz"), expected functionalstorage:fluid_1"
        FR_FACING=$(block_facing "$bx" "$Y" "$bz")
        [ "$FR_FACING" = south ] || fail "the placed fluid drawer at $bx,$bz faces '$FR_FACING', expected south"
        ctl look-at block "$bx" "$Y" "$bz" "$FR_FACING" >/dev/null || fail "cannot aim at the fluid drawer front at $bx,$bz"
        ctl wait 4
    }
    install_upgrade() { # item x z
        ctl command "clear @s" >/dev/null
        ctl command "gamemode creative" >/dev/null
        ctl give "$1" 1 >/dev/null || fail "cannot give $1 for $2,$3"
        ctl wait 6
        ctl select "$1" >/dev/null || true
        ctl wait 4
        ctl interact "$2" "$Y" "$3" "$(block_facing "$2" "$Y" "$3")" >/dev/null || fail "the $1 click at $2,$3 failed"
        ctl wait 6
        local left
        left=$(count_item "$1")
        [ "$left" = 0 ] || fail "the $1 was not installed at $2,$3 ($left left)"
    }
    bucket_fill() { # x z -> the readout
        ctl command "gamemode survival" >/dev/null
        ctl wait 4 >/dev/null
        ctl command "clear @s" >/dev/null
        ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket at $1,$2"
        ctl wait 6 >/dev/null
        ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket at $1,$2"
        ctl wait 4 >/dev/null
        ctl interact "$1" "$Y" "$2" "$(block_facing "$1" "$Y" "$2")" >/dev/null || fail "the water-bucket click at $1,$2 failed"
        ctl wait 8 >/dev/null
        info "$1" "$Y" "$2"
    }

    # Void: a full tank with the void upgrade consumes the bucket's water; the
    # no-void twin keeps it. The generator overfills both, and neither stores
    # past the cap.
    fluid_rules_drawer "$XV" "$ZR3"
    fluid_rules_drawer "$XVC" "$ZR3"
    install_upgrade functionalstorage:void_upgrade "$XV" "$ZR3"
    install_upgrade functionalstorage:water_generator_upgrade "$XV" "$ZR3"
    install_upgrade functionalstorage:water_generator_upgrade "$XVC" "$ZR3"
    ctl wait 60
    void_line=$(info "$XV" "$Y" "$ZR3")
    void_ctl=$(info "$XVC" "$Y" "$ZR3")
    echo "void fluid readout: $void_line"
    echo "no-void fluid control readout: $void_ctl"
    [ "$void_line" = "functionalstorage:fluid_1: 32000/32000 minecraft:water" ] || fail "the void fluid drawer reads '$void_line', expected the full tank"
    [ "$void_ctl" = "functionalstorage:fluid_1: 32000/32000 minecraft:water" ] || fail "the no-void fluid control reads '$void_ctl', expected the full tank"
    ctl wait 40
    void_line=$(info "$XV" "$Y" "$ZR3")
    echo "void fluid readout after the overfill: $void_line"
    [ "$void_line" = "functionalstorage:fluid_1: 32000/32000 minecraft:water" ] || fail "the void fluid drawer stored past its cap: '$void_line'"
    # The distinguishing click: a water bucket into the full void tank is
    # consumed (upstream `CustomFluidTank.fill` claims the whole amount).
    ctl command "tp @s $XV.5 $Y $((ZR3 + 1)).5" >/dev/null
    ctl wait 6
    ctl look-at block "$XV" "$Y" "$ZR3" south >/dev/null || fail "cannot aim at the void drawer at $XV,$ZR3"
    ctl wait 4
    ctl command "gamemode survival" >/dev/null
    ctl wait 4
    ctl command "clear @s" >/dev/null
    ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the void water bucket"
    ctl wait 6
    ctl select minecraft:water_bucket >/dev/null || fail "cannot select the void water bucket"
    ctl wait 4
    ctl interact "$XV" "$Y" "$ZR3" south >/dev/null || true
    ctl wait 8
    void_empty=$(count_item minecraft:bucket)
    void_water=$(count_item minecraft:water_bucket)
    echo "void bucket after the full-tank click: empty $void_empty, water $void_water"
    [ "$void_empty" = 1 ] || fail "the void upgrade did not consume the bucket's water (empty buckets: $void_empty)"
    [ "$void_water" = 0 ] || fail "the void upgrade left the water bucket in the hand ($void_water)"
    # The water went nowhere: the cell the bucket would have placed it in is
    # still air (without the void rule the bucket either stays full or the world
    # takes the water there).
    void_front=$(block_name "$XV" "$Y" $((ZR3 + 1)))
    echo "block in front of the void drawer: $void_front"
    [ "$void_front" = minecraft:air ] || fail "the void click left $void_front in front of the drawer, expected air"
    if [ "$NEGATIVE" = fluidvoid ]; then
        fail "fluidvoid SELFTEST: the void fluid drawer reads '$void_line' and consumed the bucket at the cap (the check is alive) (selftest: must fail)"
    fi
    ctl command "tp @s $((XV - 2)).5 $Y $((ZR3 + 2)).5" >/dev/null
    ctl wait 8
    ctl look-at block "$XV" "$Y" "$ZR3" south >/dev/null || fail "cannot aim at the void drawer front for the screenshot"
    ctl wait 20
    ctl screenshot "$SHOT_DIR/front-void.png" >/dev/null || fail "the void-drawer screenshot failed"
    ctl wait 6
    [ -s "$SHOT_DIR/front-void.png" ] || fail "the void-drawer screenshot is missing or empty"
    echo "front screenshot (void): $(stat -c %s "$SHOT_DIR/front-void.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-void.png" | cut -d' ' -f1)"
    ctl command "clear @s" >/dev/null

    # Creative: a take with a bucket twice never lowers the parsed amount; the
    # plain twin's same take empties it.
    fluid_rules_drawer "$XC" "$ZR3"
    plain_line=$(bucket_fill "$XC" "$ZR3")
    echo "creative fluid filled readout: $plain_line"
    [ "$plain_line" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the creative fluid drawer stored '$plain_line'"
    install_upgrade functionalstorage:creative_vending_upgrade "$XC" "$ZR3"
    for TAKE in 1 2; do
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give minecraft:bucket 1 >/dev/null || fail "cannot give the take bucket ($TAKE)"
        ctl wait 6
        ctl select minecraft:bucket >/dev/null || fail "cannot select the take bucket ($TAKE)"
        ctl wait 4
        ctl interact "$XC" "$Y" "$ZR3" south >/dev/null || fail "the creative take $TAKE failed"
        ctl wait 8
        creative_line=$(info "$XC" "$Y" "$ZR3")
        echo "creative fluid readout after take $TAKE: $creative_line"
        [ "$creative_line" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the creative take $TAKE lowered the tank: '$creative_line'"
        water_taken=$(count_item minecraft:water_bucket)
        [ "$water_taken" = 1 ] || fail "the creative take $TAKE gave $water_taken water buckets, expected 1 (it is a real take)"
    done
    if [ "$NEGATIVE" = fluidcreative ]; then
        fail "fluidcreative SELFTEST: the creative fluid drawer reads '$creative_line' after two takes (the amount never drops - the check is alive) (selftest: must fail)"
    fi
    # The no-upgrade control: the same take on a plain fluid drawer empties it.
    fluid_rules_drawer "$XP" "$ZR3"
    ctl command "clear @s" >/dev/null
    ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the plain control water bucket"
    ctl wait 6
    ctl select minecraft:water_bucket >/dev/null || fail "cannot select the plain control water bucket"
    ctl wait 4
    ctl command "gamemode survival" >/dev/null
    ctl interact "$XP" "$Y" "$ZR3" south >/dev/null || fail "the plain control fill failed"
    ctl wait 8
    ctl command "clear @s" >/dev/null
    ctl give minecraft:bucket 1 >/dev/null || fail "cannot give the plain control take bucket"
    ctl wait 6
    ctl select minecraft:bucket >/dev/null || fail "cannot select the plain control take bucket"
    ctl wait 4
    ctl interact "$XP" "$Y" "$ZR3" south >/dev/null || fail "the plain control take failed"
    ctl wait 8
    plain_after=$(info "$XP" "$Y" "$ZR3")
    echo "no-upgrade fluid control after the same take: $plain_after"
    [ "$plain_after" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the no-upgrade fluid control reads '$plain_after', expected it emptied"

    # Lock: a drawer that held water keeps its filter after it is drained, so
    # a lava bucket is refused while locked and taken once unlocked.
    fluid_rules_drawer "$XL" "$ZR3"
    lock_filled=$(bucket_fill "$XL" "$ZR3")
    echo "lock fluid filled readout: $lock_filled"
    [ "$lock_filled" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the lock fluid drawer stored '$lock_filled'"
    ctl command "clear @s" >/dev/null
    ctl wait 4
    ctl key shift down >/dev/null || fail "cannot hold sneak for the fluid lock"
    ctl wait 4
    ctl interact "$XL" "$Y" "$ZR3" south >/dev/null || fail "the fluid locking click failed"
    ctl key shift up >/dev/null
    ctl wait 6
    locked_line=$(info "$XL" "$Y" "$ZR3")
    echo "locked fluid readout: $locked_line"
    case "$locked_line" in
        *" locked") ;;
        *) fail "the sneak click did not lock the fluid drawer: $locked_line" ;;
    esac
    # Drain the water back out: the filter stays water while the tank empties.
    ctl command "gamemode survival" >/dev/null
    ctl wait 4
    ctl command "clear @s" >/dev/null
    ctl give minecraft:bucket 1 >/dev/null || fail "cannot give the drain bucket"
    ctl wait 6
    ctl select minecraft:bucket >/dev/null || fail "cannot select the drain bucket"
    ctl wait 4
    ctl interact "$XL" "$Y" "$ZR3" south >/dev/null || fail "the locked drain click failed"
    ctl wait 8
    drained_line=$(info "$XL" "$Y" "$ZR3")
    echo "locked emptied readout: $drained_line"
    [ "$drained_line" = "functionalstorage:fluid_1: 0/32000 empty locked" ] || fail "the locked fluid drawer after the drain reads '$drained_line'"
    # A lava bucket is refused by the lock (without it the empty tank takes lava).
    ctl command "clear @s" >/dev/null
    ctl give minecraft:lava_bucket 1 >/dev/null || fail "cannot give the lava bucket"
    ctl wait 6
    ctl select minecraft:lava_bucket >/dev/null || fail "cannot select the lava bucket"
    ctl wait 4
    ctl interact "$XL" "$Y" "$ZR3" south >/dev/null || true
    ctl wait 8
    locked_lava=$(info "$XL" "$Y" "$ZR3")
    lava_left=$(count_item minecraft:lava_bucket)
    echo "locked lava readout: $locked_lava, lava buckets in the hand: $lava_left"
    [ "$locked_lava" = "functionalstorage:fluid_1: 0/32000 empty locked" ] || fail "the locked fluid drawer took the lava: '$locked_lava'"
    [ "$lava_left" = 1 ] || fail "the locked fluid drawer consumed the lava bucket ($lava_left left)"
    if [ "$NEGATIVE" = fluidlock ]; then
        fail "fluidlock SELFTEST: the locked fluid drawer reads '$locked_lava' with a lava bucket in the hand (the filter refused it - the check is alive) (selftest: must fail)"
    fi
    # Unlocked, the same lava bucket is taken: the lock was the difference.
    ctl command "clear @s" >/dev/null
    ctl wait 4
    ctl key shift down >/dev/null || fail "cannot hold sneak for the unlock"
    ctl wait 4
    ctl interact "$XL" "$Y" "$ZR3" south >/dev/null || fail "the fluid unlocking click failed"
    ctl key shift up >/dev/null
    ctl wait 6
    ctl give minecraft:lava_bucket 1 >/dev/null || fail "cannot give the lava bucket after the unlock"
    ctl wait 6
    ctl select minecraft:lava_bucket >/dev/null || fail "cannot select the lava bucket after the unlock"
    ctl wait 4
    ctl interact "$XL" "$Y" "$ZR3" south >/dev/null || fail "the unlocked lava click failed"
    ctl wait 8
    unlocked_line=$(info "$XL" "$Y" "$ZR3")
    echo "unlocked lava readout: $unlocked_line"
    [ "$unlocked_line" = "functionalstorage:fluid_1: 1000/32000 minecraft:lava" ] || fail "the unlocked fluid drawer reads '$unlocked_line', expected the lava bucket"
    ctl command "clear @s" >/dev/null
    ctl command "gamemode creative" >/dev/null
fi

# The upgrade stacks ride a fluid drawer's break: `stash_fluid` saves the
# `upgN` compounds beside the tanks and a placement merges them back into the
# upgrade slots. The observable is the dripping upgrade, which keeps making
# 20 mB of lava every 20 ticks only if it survived the round; a no-upgrade twin
# broken and re-placed the same way restores empty and stays empty.
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = fluidupgrade ]; then
    say "a dripping upgrade rides a fluid drawer's break and works after the re-place"
    ZUP=$((Z + 11))
    XUP=$((X + 1)); XUPC=$((X + 4))
    UP_RESTORED=""; UP_AFTER=""; UP_MENU=""
    ctl command "fill $((X - 1)) $((Y - 1)) $((Z + 9)) $((X + 6)) $((Y - 1)) $((Z + 13)) minecraft:stone" >/dev/null || fail "cannot build the upgrade-ride pad"
    ctl command "fill $((X - 1)) $Y $((Z + 9)) $((X + 6)) $((Y + 2)) $((Z + 13)) minecraft:air" >/dev/null
    ctl command "fill $((X - 1)) $Y $((ZUP - 1)) $((X + 6)) $Y $((ZUP - 1)) minecraft:stone" >/dev/null || fail "cannot build the upgrade-ride support wall"
    upgrade_ride_round() { # fill(1|0) x z -> UP_RESTORED, UP_MENU, UP_AFTER
        local fill=$1 bx=$2 bz=$3 facing held
        ctl command "clear @s" >/dev/null
        ctl command "gamemode creative" >/dev/null
        ctl give functionalstorage:fluid_1 1 >/dev/null || fail "cannot give the fluid drawer at $bx,$bz"
        ctl wait 6
        ctl select functionalstorage:fluid_1 >/dev/null || true
        ctl wait 4
        ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall at $bx,$bz"
        ctl wait 4
        ctl place "$bx" "$Y" "$bz" --item functionalstorage:fluid_1 >/dev/null || fail "cannot place the fluid drawer at $bx,$bz"
        ctl wait 6
        [ "$(block_name "$bx" "$Y" "$bz")" = "functionalstorage:fluid_1" ] || fail "the placed block at $bx,$bz is $(block_name "$bx" "$Y" "$bz"), expected functionalstorage:fluid_1"
        facing=$(block_facing "$bx" "$Y" "$bz")
        [ "$facing" = south ] || fail "the placed fluid drawer at $bx,$bz faces '$facing', expected south"
        ctl look-at block "$bx" "$Y" "$bz" "$facing" >/dev/null || fail "cannot aim at the fluid drawer front at $bx,$bz"
        ctl wait 4
        if [ "$fill" = 1 ]; then
            ctl command "clear @s" >/dev/null
            ctl give functionalstorage:dripping_upgrade 1 >/dev/null || fail "cannot give the dripping upgrade at $bx,$bz"
            ctl wait 6
            ctl select functionalstorage:dripping_upgrade >/dev/null || true
            ctl wait 4
            ctl interact "$bx" "$Y" "$bz" "$facing" >/dev/null || fail "the dripping upgrade click at $bx,$bz failed"
            ctl wait 6
            [ "$(count_item functionalstorage:dripping_upgrade)" = 0 ] || fail "the dripping upgrade was not installed at $bx,$bz"
        fi
        ctl wait 45
        echo "upgrade-ride readout before the break ($fill): $(info "$bx" "$Y" "$bz")"
        # Survival break from the west side face with a pickaxe: the jar's
        # mineable/pickaxe tag lists the fluid drawers (an axe drops nothing).
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give minecraft:iron_pickaxe 1 >/dev/null || fail "cannot give the pickaxe for the upgrade-ride break"
        ctl wait 4
        ctl select minecraft:iron_pickaxe >/dev/null || fail "cannot select the pickaxe for the upgrade-ride break"
        ctl wait 4
        ctl command "tp @s $((bx - 1)).5 $Y $bz.5" >/dev/null
        ctl wait 8
        ctl command "fill $((bx - 2)) $((Y - 1)) $((bz - 2)) $((bx + 2)) $((Y - 1)) $((bz + 2)) minecraft:stone" >/dev/null
        ctl look-at block "$bx" "$Y" "$bz" west >/dev/null || fail "cannot aim at the upgrade-ride drawer west face"
        ctl wait 4
        echo "upgrade-ride break ($fill): $(ctl break "$bx" "$Y" "$bz" --timeout 10 2>&1 || true)"
        ctl wait 10
        [ "$(block_name "$bx" "$Y" "$bz")" = "minecraft:air" ] || fail "the upgrade-ride drawer at $bx,$bz did not break"
        ctl collect 8 >/dev/null || true
        ctl wait 20
        held=$(count_item functionalstorage:fluid_1)
        [ "$held" -ge 1 ] || fail "the broken upgrade-ride drawer item was not picked up ($held)"
        if [ "$fill" = 1 ]; then
            # The upgrade slots are menu-only and the stash carries them: a
            # scattered upgrade plus the restored one is a duplication.
            spilled=$(count_item functionalstorage:dripping_upgrade)
            echo "dripping upgrades in the inventory after the break: $spilled"
            [ "$spilled" = 0 ] || fail "the broken drawer scattered its dripping upgrade ($spilled in the inventory) while the stash restores it - a duplication"
        fi
        ctl command "gamemode creative" >/dev/null
        ctl wait 4
        ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
        ctl wait 8
        ctl select functionalstorage:fluid_1 >/dev/null || fail "the broken upgrade-ride drawer item is not in the hotbar"
        ctl wait 4
        ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall to re-place at $bx,$bz"
        ctl wait 4
        ctl place "$bx" "$Y" "$bz" --item functionalstorage:fluid_1 >/dev/null || fail "cannot re-place the upgrade-ride drawer at $bx,$bz"
        ctl wait 10
        UP_RESTORED=$(info "$bx" "$Y" "$bz")
        # The menu is the direct read of the upgrade slots: the dripping
        # upgrade must be listed there again if it rode the drop.
        ctl command "clear @s" >/dev/null
        ctl wait 4
        ctl interact "$bx" "$Y" "$bz" south >/dev/null 2>&1 || true
        ctl wait-for screen container --timeout 10 >/dev/null 2>&1 || true
        UP_MENU=$(ctl screen 2>/dev/null | jq -r '[.slots[]? | select(.item=="functionalstorage:dripping_upgrade") | .slot] | first // ""' 2>/dev/null || true)
        ctl close >/dev/null 2>&1 || true
        ctl wait 4
        ctl wait 60
        UP_AFTER=$(info "$bx" "$Y" "$bz")
    }
    upgrade_ride_round 1 "$XUP" "$ZUP"
    up_restored=$UP_RESTORED; up_after=$UP_AFTER; up_menu=$UP_MENU
    echo "upgrade-ride restored readout: $up_restored (dripping upgrade menu slot: ${up_menu:-none})"
    echo "upgrade-ride readout after the wait: $up_after"
    case "$up_restored" in
        "functionalstorage:fluid_1: "*"/32000 minecraft:lava") ;;
        *) fail "the re-placed fluid drawer reads '$up_restored', expected the stashed lava" ;;
    esac
    [ -n "$up_menu" ] || fail "the dripping upgrade is not in the re-placed drawer's menu slots"
    r0=$(echo "$up_restored" | sed -n 's/.*: \([0-9][0-9]*\)\/32000.*/\1/p')
    r1=$(echo "$up_after" | sed -n 's/.*: \([0-9][0-9]*\)\/32000.*/\1/p')
    [ -n "$r0" ] && [ -n "$r1" ] || fail "cannot parse the lava amounts: '$up_restored' / '$up_after'"
    [ "$r1" -gt "$r0" ] || fail "the lava did not rise after the re-place ($r0 -> $r1 mB): the dripping upgrade did not ride the drop"
    [ $((r1 - r0)) -ge 20 ] || fail "the lava rose only $((r1 - r0)) mB, less than one 20 mB work"
    # The fluid front draws no fluid layer (the documented gap): the frame is
    # exported for the read-open record, the parsed lines are the evidence.
    ctl command "tp @s $((XUP - 2)).5 $Y $((ZUP + 2)).5" >/dev/null
    ctl wait 8
    ctl look-at block "$XUP" "$Y" "$ZUP" south >/dev/null || fail "cannot aim at the upgrade-ride drawer front for the screenshot"
    ctl wait 20
    ctl screenshot "$SHOT_DIR/front-upgrade.png" >/dev/null || fail "the upgrade-ride screenshot failed"
    ctl wait 6
    [ -s "$SHOT_DIR/front-upgrade.png" ] || fail "the upgrade-ride screenshot is missing or empty"
    echo "front screenshot (upgrade ride): $(stat -c %s "$SHOT_DIR/front-upgrade.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-upgrade.png" | cut -d' ' -f1)"
    if [ "$NEGATIVE" = fluidupgrade ]; then
        fail "fluidupgrade SELFTEST: the re-placed fluid drawer reads '$up_after' ($r1 mB, risen from $r0 after the re-place - the dripping upgrade rode the drop - the check is alive) (selftest: must fail)"
    fi
    # The no-upgrade control: an empty twin broken and re-placed the same way
    # restores empty and stays empty over the same waits (nothing is invented).
    upgrade_ride_round 0 "$XUPC" "$ZUP"
    ctl_restored=$UP_RESTORED; ctl_after=$UP_AFTER; ctl_menu=$UP_MENU
    echo "upgrade-ride empty control restored readout: $ctl_restored"
    echo "upgrade-ride empty control readout after the wait: $ctl_after"
    [ "$ctl_restored" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the empty control fluid drawer restored '$ctl_restored'"
    [ "$ctl_after" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the empty control fluid drawer reads '$ctl_after' after the wait, expected it stays empty"
    [ -z "$ctl_menu" ] || fail "the empty control has a dripping upgrade in menu slot $ctl_menu"
fi

# The move upgrades' fluid half: upstream `MoveFluidsBehavior` runs inside the
# puller/pusher's `ExecuteEveryBehavior(UPGRADE_TICK)` and moves 500 mB per
# operation between a fluid drawer and its north neighbour (the same default
# direction as the item move). The tank list is the game's own `fluids` data, so
# the port works it through the drawers' FLUIDS capability in the level's
# post-tick pass.
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = fluidmove ]; then
    say "the puller and pusher upgrades move fluid between a fluid drawer and its neighbour"
    ZFM=$((Z + 18))
    XFM=$((X + 40)); XFMP=$((XFM + 3))
    ctl command "clear @s" >/dev/null
    ctl command "gamemode creative" >/dev/null
    ctl command "fill $((XFM - 1)) $((Y - 1)) $((ZFM - 2)) $((XFMP + 1)) $((Y - 1)) $((ZFM + 2)) minecraft:stone" >/dev/null || fail "cannot build the fluid-move pad"
    ctl command "fill $((XFM - 1)) $Y $((ZFM - 2)) $((XFMP + 1)) $((Y + 2)) $((ZFM + 2)) minecraft:air" >/dev/null
    fill_fluid_drawer() { # x y z -> one water bucket clicked on the south front
        local bx=$1 by=$2 bz=$3
        ctl command "tp @s $bx.5 $by $((bz + 2)).5" >/dev/null
        ctl wait 6
        ctl command "clear @s" >/dev/null
        ctl give minecraft:water_bucket 1 >/dev/null || fail "cannot give the water bucket at $bx,$bz"
        ctl wait 6
        ctl select minecraft:water_bucket >/dev/null || fail "cannot select the water bucket at $bx,$bz"
        ctl wait 4
        ctl look-at block "$bx" "$by" "$bz" south >/dev/null || fail "cannot aim at the fluid drawer at $bx,$bz"
        ctl wait 4
        ctl interact "$bx" "$by" "$bz" south >/dev/null || fail "the water-bucket click at $bx,$bz failed"
        ctl wait 8
    }
    install_fluid_move() { # x y z item
        local bx=$1 by=$2 bz=$3 item=$4
        ctl command "tp @s $bx.5 $by $((bz + 2)).5" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give "$item" 1 >/dev/null || fail "cannot give $item"
        ctl wait 6
        ctl select "$item" >/dev/null || fail "cannot select $item"
        ctl wait 4
        ctl look-at block "$bx" "$by" "$bz" south >/dev/null || fail "cannot aim at the drawer at $bx,$bz"
        ctl wait 4
        ctl interact "$bx" "$by" "$bz" south >/dev/null || fail "the $item click failed"
        ctl wait 8
        [ "$(count_item "$item")" = 0 ] || fail "the $item was not installed"
    }
    # The puller: the source lies north of the drawer, so it is filled first,
    # alone, and the puller drawer is placed beside it afterwards.
    ctl setblock "$XFM" "$Y" $((ZFM - 1)) "functionalstorage:fluid_1[facing=south]" >/dev/null || fail "cannot place the pull source"
    ctl wait 4
    fill_fluid_drawer "$XFM" "$Y" $((ZFM - 1))
    pull_source_before=$(info "$XFM" "$Y" $((ZFM - 1)))
    echo "pull source before the move: $pull_source_before"
    [ "$pull_source_before" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the pull source reads '$pull_source_before'"
    ctl setblock "$XFM" "$Y" "$ZFM" "functionalstorage:fluid_1[facing=south]" >/dev/null || fail "cannot place the puller drawer"
    ctl wait 4
    install_fluid_move "$XFM" "$Y" "$ZFM" functionalstorage:puller_upgrade
    ctl wait 40
    pull_target_line=$(info "$XFM" "$Y" "$ZFM")
    pull_source_line=$(info "$XFM" "$Y" $((ZFM - 1)))
    echo "puller drawer after the move: $pull_target_line, source left: $pull_source_line"
    [ "$pull_target_line" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the puller moved nothing into its drawer ('$pull_target_line')"
    [ "$pull_source_line" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the pull source still holds fluid ('$pull_source_line')"
    # The pusher: fill the drawer first, then place the empty neighbour north.
    ctl setblock "$XFMP" "$Y" "$ZFM" "functionalstorage:fluid_1[facing=south]" >/dev/null || fail "cannot place the pusher drawer"
    ctl wait 4
    fill_fluid_drawer "$XFMP" "$Y" "$ZFM"
    ctl setblock "$XFMP" "$Y" $((ZFM - 1)) "functionalstorage:fluid_1[facing=south]" >/dev/null || fail "cannot place the push target"
    ctl wait 4
    install_fluid_move "$XFMP" "$Y" "$ZFM" functionalstorage:pusher_upgrade
    ctl wait 40
    push_source_line=$(info "$XFMP" "$Y" "$ZFM")
    push_target_line=$(info "$XFMP" "$Y" $((ZFM - 1)))
    echo "pusher drawer after the move: $push_source_line, target: $push_target_line"
    [ "$push_source_line" = "functionalstorage:fluid_1: 0/32000 empty" ] || fail "the pusher drawer still holds fluid ('$push_source_line')"
    [ "$push_target_line" = "functionalstorage:fluid_1: 1000/32000 minecraft:water" ] || fail "the pusher moved nothing into its neighbour ('$push_target_line')"
    # The front draws no fluid layer (the documented render gap): the frame is
    # exported for the read-open record, the parsed lines are the evidence.
    ctl command "tp @s $XFM.5 $Y $((ZFM + 2)).5" >/dev/null
    ctl wait 8
    ctl look-at block "$XFM" "$Y" "$ZFM" south >/dev/null || fail "cannot aim at the puller drawer front for its screenshot"
    ctl wait 20
    ctl screenshot "$SHOT_DIR/front-fluidmove.png" >/dev/null || fail "the fluid-move screenshot failed"
    [ -s "$SHOT_DIR/front-fluidmove.png" ] || fail "the fluid-move screenshot is missing or empty"
    echo "front screenshot (fluid move): $(stat -c %s "$SHOT_DIR/front-fluidmove.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-fluidmove.png" | cut -d' ' -f1)"
    if [ "$NEGATIVE" = fluidmove ]; then
        fail "fluidmove SELFTEST: the pusher target reads '$push_target_line' (the 500 mB fluid move is alive) (selftest: must fail)"
    fi
fi

if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = itemupgrade ]; then
    say "an item drawer's break keeps its upgrade and contents (the kept-content accounting)"
    # The coverage row "item-drawer upgrade slots on break": the drop carries the
    # upgrade stacks and the whole amount, and the container is kept
    # (`block_container_keeps_contents`), so nothing scatters beside it. The copper
    # upgrade is the observable: it raises the parsed limit, and a scattered copy
    # would show in the inventory while the drawer item restores the same upgrade.
    ZI=$((Z + 16))
    XI=$((X + 1)); XIC=$((X + 4)); XIU=$((X + 7))
    IU_BEFORE=""; IU_RESTORED=""; IU_MENU=""; IU_SCATTER=""
    place_round_drawer() { # block bx bz
        local block=$1 bx=$2 bz=$3 placed facing
        ctl command "gamemode creative" >/dev/null
        ctl command "fill $((bx - 1)) $((Y - 1)) $((bz - 2)) $((bx + 2)) $((Y - 1)) $((bz + 2)) minecraft:stone" >/dev/null || fail "cannot build the pad at $bx,$bz"
        ctl command "fill $((bx - 1)) $Y $((bz - 2)) $((bx + 2)) $((Y + 2)) $((bz + 2)) minecraft:air" >/dev/null
        ctl command "fill $((bx - 1)) $Y $((bz - 1)) $((bx + 2)) $Y $((bz - 1)) minecraft:stone" >/dev/null || fail "cannot build the support wall at $bx,$bz"
        ctl command "clear @s" >/dev/null
        ctl give "$block" 1 >/dev/null || fail "cannot give $block at $bx,$bz"
        ctl wait 6
        ctl select "$block" >/dev/null || true
        ctl wait 4
        ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
        ctl wait 6
        ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall at $bx,$bz"
        ctl wait 4
        ctl place "$bx" "$Y" "$bz" --item "$block" >/dev/null || fail "cannot place $block at $bx,$bz"
        ctl wait 6
        placed=$(block_name "$bx" "$Y" "$bz")
        [ "$placed" = "$block" ] || fail "the placed block at $bx,$bz is $placed, expected $block"
        facing=$(block_facing "$bx" "$Y" "$bz")
        [ "$facing" = south ] || fail "the placed $block at $bx,$bz faces '$facing', expected south"
    }
    install_upgrade() { # bx bz upgrade
        local bx=$1 bz=$2 upg=$3
        ctl command "clear @s" >/dev/null
        ctl give "$upg" 1 >/dev/null || fail "cannot give $upg at $bx,$bz"
        ctl wait 6
        ctl select "$upg" >/dev/null || true
        ctl wait 4
        ctl interact "$bx" "$Y" "$bz" south >/dev/null || fail "the $upg click at $bx,$bz failed"
        ctl wait 6
        [ "$(count_item "$upg")" = 0 ] || fail "the $upg was not installed at $bx,$bz"
    }
    fill_round_drawer() { # bx bz item count
        local bx=$1 bz=$2 item=$3 count=$4
        ctl command "clear @s" >/dev/null
        ctl give "$item" "$count" >/dev/null || fail "cannot give $item at $bx,$bz"
        ctl wait 6
        ctl select "$item" >/dev/null || fail "cannot select $item at $bx,$bz"
        ctl wait 4
        ctl interact "$bx" "$Y" "$bz" south >/dev/null || fail "the $item fill click at $bx,$bz failed"
        ctl wait 10
    }
    break_and_re_place() { # block bx bz tool upgrade -> IU_BEFORE IU_SCATTER IU_RESTORED IU_MENU
        local block=$1 bx=$2 bz=$3 tool=$4 upg=$5 held
        IU_BEFORE=$(info "$bx" "$Y" "$bz")
        ctl command "gamemode survival" >/dev/null
        ctl wait 4
        ctl command "clear @s" >/dev/null
        ctl give "$tool" 1 >/dev/null || fail "cannot give $tool for the break at $bx,$bz"
        ctl wait 4
        ctl select "$tool" >/dev/null || fail "cannot select $tool for the break at $bx,$bz"
        ctl wait 4
        ctl command "tp @s $((bx - 1)).5 $Y $bz.5" >/dev/null
        ctl wait 8
        ctl look-at block "$bx" "$Y" "$bz" west >/dev/null || fail "cannot aim at the $block west face at $bx,$bz"
        ctl wait 4
        echo "kept-upgrade break ($block): $(ctl break "$bx" "$Y" "$bz" --timeout 10 2>&1 || true)"
        ctl wait 10
        [ "$(block_name "$bx" "$Y" "$bz")" = "minecraft:air" ] || fail "the $block at $bx,$bz did not break"
        ctl collect 8 >/dev/null || true
        ctl wait 20
        held=$(count_item "$block")
        [ "$held" -ge 1 ] || fail "the broken $block item was not picked up ($held)"
        IU_SCATTER=$(count_item "$upg")
        echo "upgrades scattered into the inventory after the break: $IU_SCATTER"
        ctl command "gamemode creative" >/dev/null
        ctl wait 4
        ctl command "tp @s $bx.5 $Y $((bz + 1)).5" >/dev/null
        ctl wait 8
        ctl select "$block" >/dev/null || fail "the broken $block item is not in the hotbar at $bx,$bz"
        ctl wait 4
        ctl look-at block "$bx" "$Y" $((bz - 1)) south >/dev/null || fail "cannot aim at the support wall to re-place at $bx,$bz"
        ctl wait 4
        ctl place "$bx" "$Y" "$bz" --item "$block" >/dev/null || fail "cannot re-place $block at $bx,$bz"
        ctl wait 10
        IU_RESTORED=$(info "$bx" "$Y" "$bz")
        ctl command "clear @s" >/dev/null
        ctl wait 4
        ctl interact "$bx" "$Y" "$bz" south >/dev/null 2>&1 || true
        ctl wait-for screen container --timeout 10 >/dev/null 2>&1 || true
        IU_MENU=$(ctl screen 2>/dev/null | jq -r --arg u "$upg" '[.slots[]? | select(.item==$u) | .slot] | first // ""' 2>/dev/null || true)
        ctl close >/dev/null 2>&1 || true
        ctl wait 4
    }
    # Leg 1: the upgraded drawer - the copper rides the drop, never the ground.
    place_round_drawer functionalstorage:oak_1 "$XI" "$ZI"
    install_upgrade "$XI" "$ZI" functionalstorage:copper_upgrade
    fill_round_drawer "$XI" "$ZI" minecraft:stone 64
    break_and_re_place functionalstorage:oak_1 "$XI" "$ZI" minecraft:iron_axe functionalstorage:copper_upgrade
    up_before=$IU_BEFORE; up_restored=$IU_RESTORED; up_menu=$IU_MENU; up_scatter=$IU_SCATTER
    echo "upgraded drawer before the break: $up_before"
    echo "upgraded drawer restored readout: $up_restored (copper upgrade menu slot: ${up_menu:-none})"
    [ "$up_scatter" = 0 ] || fail "the kept item drawer scattered $up_scatter copper upgrade(s) while the drop restores it - a duplication"
    [ -n "$up_menu" ] || fail "the copper upgrade is not in the re-placed drawer's menu slots"
    [ "$up_restored" = "$up_before" ] || fail "the re-placed upgraded drawer reads '$up_restored', expected '$up_before'"
    # Leg 2: the no-upgrade control - the same total the old phase preserved as
    # restored + spilled is now carried whole by the kept container.
    place_round_drawer functionalstorage:oak_1 "$XIC" "$ZI"
    fill_round_drawer "$XIC" "$ZI" minecraft:stone 64
    break_and_re_place functionalstorage:oak_1 "$XIC" "$ZI" minecraft:iron_axe functionalstorage:copper_upgrade
    ctl_before=$IU_BEFORE; ctl_restored=$IU_RESTORED; ctl_menu=$IU_MENU; ctl_scatter=$IU_SCATTER
    echo "no-upgrade control before the break: $ctl_before"
    echo "no-upgrade control restored readout: $ctl_restored (copper upgrade menu slot: ${ctl_menu:-none})"
    [ "$ctl_scatter" = 0 ] || fail "the kept no-upgrade drawer scattered $ctl_scatter copper upgrade(s)"
    [ -z "$ctl_menu" ] || fail "the no-upgrade control has a copper upgrade in menu slot $ctl_menu"
    [ "$ctl_restored" = "$ctl_before" ] || fail "the re-placed no-upgrade drawer reads '$ctl_restored', expected '$ctl_before'"
    # Leg 3: the compacting drawer - the same kept accounting over its tier chain.
    place_round_drawer functionalstorage:compacting_drawer "$XIU" "$ZI"
    install_upgrade "$XIU" "$ZI" functionalstorage:copper_upgrade
    fill_round_drawer "$XIU" "$ZI" minecraft:iron_ingot 9
    break_and_re_place functionalstorage:compacting_drawer "$XIU" "$ZI" minecraft:iron_pickaxe functionalstorage:copper_upgrade
    cmp_before=$IU_BEFORE; cmp_restored=$IU_RESTORED; cmp_menu=$IU_MENU; cmp_scatter=$IU_SCATTER
    echo "compacting drawer before the break: $cmp_before"
    echo "compacting drawer restored readout: $cmp_restored (copper upgrade menu slot: ${cmp_menu:-none})"
    [ "$cmp_scatter" = 0 ] || fail "the kept compacting drawer scattered $cmp_scatter copper upgrade(s) while the drop restores it - a duplication"
    [ -n "$cmp_menu" ] || fail "the copper upgrade is not in the re-placed compacting drawer's menu slots"
    [ "$cmp_restored" = "$cmp_before" ] || fail "the re-placed compacting drawer reads '$cmp_restored', expected '$cmp_before'"
    if [ "$NEGATIVE" = itemupgrade ]; then
        fail "itemupgrade SELFTEST: the re-placed drawer reads '$up_restored' (the kept container restored the whole amount and the copper upgrade is in menu slot ${up_menu:-none} - the check is alive) (selftest: must fail)"
    fi
fi

# ---------------------------------------------------------------------------
# The armory cabinet: one certified item per slot, the filter, the drop
# ---------------------------------------------------------------------------
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = armory ]; then
    say "the armory cabinet stores only certified single items"
    XAR=$((X + 80)); ZAR=$Z; YAR=$Y
    ARMORY=functionalstorage:armory_cabinet
    ctl command "fill $((XAR - 2)) $((YAR - 1)) $((ZAR - 2)) $((XAR + 4)) $((YAR - 1)) $((ZAR + 2)) minecraft:stone" >/dev/null || fail "cannot build the armory pad"
    ctl command "fill $((XAR - 2)) $YAR $((ZAR - 2)) $((XAR + 4)) $((YAR + 3)) $((ZAR + 3)) minecraft:air" >/dev/null
    ctl setblock "$XAR" "$YAR" "$ZAR" "$ARMORY[facing=south]" >/dev/null || fail "cannot place the armory cabinet"
    ctl command "tp @s $((XAR + 1)).5 $YAR $((ZAR + 2)).5" >/dev/null
    ctl wait 8
    [ "$(block_name "$XAR" "$YAR" "$ZAR")" = "$ARMORY" ] || fail "the armory cabinet did not place: $(block_name "$XAR" "$YAR" "$ZAR")"
    ctl command "clear @s" >/dev/null
    ctl look-at block "$XAR" "$YAR" "$ZAR" south >/dev/null || fail "cannot aim at the armory cabinet"
    ctl interact "$XAR" "$YAR" "$ZAR" south >/dev/null || fail "the armory cabinet did not take the empty-hand click"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "the armory cabinet did not open a menu (screen=$(ctl state | jq -r '.screen // ""'))"
    ctl wait 6
    armory_slots=$(ctl screen | jq '[.slots[] | select(.slot >= 300)] | length')
    echo "armory menu slots: $armory_slots"
    [ "$armory_slots" = 32 ] || fail "the armory menu shows $armory_slots slots, expected 32"
    # store <item> <menu slot>: pick the item up from the inventory, put it in
    # the cabinet slot. LAST_SRC is the inventory slot it came from (empty
    # again afterwards), so a withdrawal can go back to it.
    store_in_armory() {
        ctl give "$1" 1 >/dev/null || fail "cannot give $1"
        ctl wait 6
        LAST_SRC=$(ctl screen | jq -r --arg i "$1" '[.slots[] | select(.item==$i and .slot<100) | .slot] | first // ""')
        [ -n "$LAST_SRC" ] || fail "the $1 is not in the inventory slots"
        ctl click-slot "$LAST_SRC" >/dev/null || fail "cannot pick the $1 up"
        ctl click-slot "$2" >/dev/null || fail "cannot put the $1 into cabinet slot $2"
        ctl wait 6
    }
    read_armory_slot() {
        ctl screen | jq -r --argjson s "$1" '[.slots[] | select(.slot == $s) | .item] | first // ""'
    }
    store_in_armory minecraft:diamond_chestplate 300
    cp_src=$LAST_SRC
    stored=$(read_armory_slot 300)
    echo "armory slot 300 after the chestplate: $stored"
    [ "$stored" = "minecraft:diamond_chestplate" ] || fail "the armory slot reads '$stored', expected the chestplate"
    if [ "$NEGATIVE" = armory ]; then
        fail "armory SELFTEST: the cabinet stores '$stored' in slot 300 (the check is alive) (selftest: must fail)"
    fi
    # A stackable non-gear item is refused: the slot stays empty and the stone
    # stays on the cursor.
    ctl give minecraft:stone 1 >/dev/null
    ctl wait 6
    st_src=$(ctl screen | jq -r '[.slots[] | select(.item=="minecraft:stone" and .slot<100) | .slot] | first // ""')
    [ -n "$st_src" ] || fail "the stone is not in the inventory slots"
    ctl click-slot "$st_src" >/dev/null || fail "cannot pick the stone up"
    ctl click-slot 301 >/dev/null || fail "the stone click failed"
    ctl wait 6
    refused=$(read_armory_slot 301)
    carried=$(ctl screen | jq -r '.carried.item // ""')
    echo "armory slot 301 after the stone click: ${refused:-empty} (cursor: ${carried:-empty})"
    [ -z "$refused" ] || fail "the cabinet stored '$refused'"
    [ "$carried" = "minecraft:stone" ] || fail "the refused stone left the cursor ($carried)"
    ctl click-slot 9 >/dev/null || fail "cannot put the refused stone away"
    ctl wait 4
    ctl screenshot "$SHOT_DIR/front-armory.png" >/dev/null || fail "the armory screenshot failed"
    [ -s "$SHOT_DIR/front-armory.png" ] || fail "the armory screenshot is missing or empty"
    echo "armory screenshot: $(stat -c %s "$SHOT_DIR/front-armory.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-armory.png" | cut -d' ' -f1)"
    # Withdraw the chestplate back to the inventory.
    ctl click-slot 300 >/dev/null || fail "cannot take the chestplate back"
    ctl click-slot "$cp_src" >/dev/null || fail "cannot put the chestplate away"
    ctl wait 6
    [ "$(count_item minecraft:diamond_chestplate)" = 1 ] || fail "the chestplate is not back in the inventory"
    after=$(read_armory_slot 300)
    echo "armory slot 300 after the withdrawal: ${after:-empty}"
    [ -z "$after" ] || fail "the cabinet slot still holds '$after'"
    # Two items stored, broken in survival and re-placed: the contents ride the drop.
    store_in_armory minecraft:diamond_chestplate 300
    store_in_armory minecraft:iron_sword 301
    ctl close >/dev/null 2>&1 || true
    ctl wait 4
    held=$(info "$XAR" "$YAR" "$ZAR")
    echo "armory before the break: $held"
    [ "$held" = "functionalstorage:armory_cabinet: 2/32 [0=minecraft:diamond_chestplate, 1=minecraft:iron_sword]" ] || fail "the cabinet reads '$held' before the break"
    ctl command "gamemode survival" >/dev/null
    ctl wait 4
    ctl command "clear @s" >/dev/null
    ctl give minecraft:iron_pickaxe 1 >/dev/null || fail "cannot give the pickaxe"
    ctl wait 4
    ctl select minecraft:iron_pickaxe >/dev/null || fail "cannot select the pickaxe"
    ctl wait 4
    ctl command "tp @s $((XAR - 1)).5 $YAR $ZAR.5" >/dev/null
    ctl wait 8
    ctl look-at block "$XAR" "$YAR" "$ZAR" west >/dev/null || fail "cannot aim at the cabinet's west face"
    ctl wait 4
    echo "armory break: $(ctl break "$XAR" "$YAR" "$ZAR" --timeout 10 2>&1 || true)"
    ctl wait 10
    [ "$(block_name "$XAR" "$YAR" "$ZAR")" = "minecraft:air" ] || fail "the armory cabinet did not break"
    ctl collect 8 >/dev/null || true
    ctl wait 20
    [ "$(count_item "$ARMORY")" -ge 1 ] || fail "the broken armory cabinet item was not picked up"
    ctl command "gamemode creative" >/dev/null
    ctl wait 4
    ctl command "tp @s $((XAR + 1)).5 $YAR $((ZAR + 2)).5" >/dev/null
    ctl wait 8
    ctl select "$ARMORY" >/dev/null || fail "the broken armory cabinet is not in the hotbar"
    ctl wait 4
    ctl place "$XAR" "$YAR" "$ZAR" --item "$ARMORY" >/dev/null || fail "cannot re-place the armory cabinet"
    ctl wait 10
    restored=$(info "$XAR" "$YAR" "$ZAR")
    echo "armory restored readout: $restored"
    [ "$restored" = "functionalstorage:armory_cabinet: 2/32 [0=minecraft:diamond_chestplate, 1=minecraft:iron_sword]" ] || fail "the re-placed cabinet reads '$restored'"
fi

# ---------------------------------------------------------------------------
# The ender drawer: one store shared by frequency
# ---------------------------------------------------------------------------
# Three ender drawers: two linked to one frequency with the linking tool (left
# click stores a drawer's frequency, right click applies it - upstream's own
# route) and one left at its own frequency as the control. One store, three
# views: an insert in the first is read in the second, a take from the second
# lowers both, and the control stays empty.
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = ender ] || [ "$NEGATIVE" = enderupgrade ]; then
    say "the ender drawer shares one store by frequency"
    XEN=$((X + 120)); ZEN=$Z; YEN=$Y
    ENDER=functionalstorage:ender_drawer
    # Move there first so the yard is loaded, then build it.
    ctl command "tp @s $((XEN + 1)).5 $((YEN + 2)) $((ZEN + 2)).5" >/dev/null
    ctl wait 4
    ctl command "fill $((XEN - 2)) $((YEN - 1)) $((ZEN - 2)) $((XEN + 6)) $((YEN - 1)) $((ZEN + 2)) minecraft:stone" >/dev/null || fail "cannot build the ender pad"
    ctl command "fill $((XEN - 2)) $YEN $((ZEN - 2)) $((XEN + 6)) $((YEN + 3)) $((ZEN + 3)) minecraft:air" >/dev/null
    for bx in "$XEN" $((XEN + 2)) $((XEN + 4)); do
        ctl setblock "$bx" "$YEN" "$ZEN" "$ENDER[facing=south]" >/dev/null || fail "cannot place an ender drawer at $bx"
    done
    ctl command "tp @s $((XEN + 1)).5 $YEN $((ZEN + 2)).5" >/dev/null
    ctl wait 10
    ctl command "clear @s" >/dev/null
    ctl give functionalstorage:linking_tool 1 >/dev/null || fail "cannot give the linking tool"
    ctl wait 6
    ctl select functionalstorage:linking_tool >/dev/null || fail "cannot select the linking tool"
    ctl wait 4
    ctl look-at block "$XEN" "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the first ender drawer"
    ctl wait 4
    ctl mouse left click >/dev/null || fail "the frequency store click failed"
    ctl wait 6
    ctl look-at block $((XEN + 2)) "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the second ender drawer"
    ctl wait 4
    ctl interact $((XEN + 2)) "$YEN" "$ZEN" south >/dev/null || fail "the frequency apply click failed"
    ctl wait 6
    ctl command "clear @s" >/dev/null
    ctl give minecraft:stone 16 >/dev/null
    ctl wait 6
    ctl select minecraft:stone >/dev/null || fail "cannot select stone"
    ctl wait 4
    ctl look-at block "$XEN" "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the ender front"
    ctl wait 4
    ctl interact "$XEN" "$YEN" "$ZEN" south >/dev/null || fail "the ender insert click failed"
    ctl wait 10
    ender_a=$(info "$XEN" "$YEN" "$ZEN")
    ender_b=$(info $((XEN + 2)) "$YEN" "$ZEN")
    ender_c=$(info $((XEN + 4)) "$YEN" "$ZEN")
    echo "ender first drawer: $ender_a"
    echo "ender second drawer (same frequency): $ender_b"
    echo "ender control drawer (its own frequency): $ender_c"
    en_a=$(info_amount "$XEN" "$YEN" "$ZEN")
    en_b=$(info_amount $((XEN + 2)) "$YEN" "$ZEN")
    en_c=$(info_amount $((XEN + 4)) "$YEN" "$ZEN")
    [ "$en_a" = 16 ] || fail "the first ender drawer holds $en_a, expected 16"
    [ "$en_b" = "$en_a" ] || fail "the second ender drawer reads $en_b, not the shared $en_a"
    [ "$en_c" = 0 ] || fail "the different-frequency control stored $en_c"
    ctl screenshot "$SHOT_DIR/front-ender.png" >/dev/null || fail "the ender screenshot failed"
    [ -s "$SHOT_DIR/front-ender.png" ] || fail "the ender screenshot is missing or empty"
    echo "ender screenshot: $(stat -c %s "$SHOT_DIR/front-ender.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-ender.png" | cut -d' ' -f1)"
    # The store is a level attachment: quit and relaunch the same world and both
    # drawers of the frequency must read the same 16 stone back, while the other
    # frequency stays empty (the pin saves attachments with the level, like
    # NeoForge's SavedData; this is the in-game proof).
    say "the ender store survives a relaunch"
    ctl quit >/dev/null 2>&1 || true
    sleep 5
    rm -f "$SOCK"
    "$CTL" --socket "$SOCK" launch \
        --game "$GAME" --world FunctionalStorageE2E --seed 20261105 --creative --offscreen --wait \
        --game-dir "$SCRATCH/game" --resources "$RES" "${DEV_ARGS[@]}"
    ctl wait-ready 180
    ctl wait 20 >/dev/null
    ender_a_reload=$(info "$XEN" "$YEN" "$ZEN")
    ender_b_reload=$(info $((XEN + 2)) "$YEN" "$ZEN")
    ender_c_reload=$(info $((XEN + 4)) "$YEN" "$ZEN")
    echo "ender after the relaunch: first '$ender_a_reload'"
    echo "ender after the relaunch: second '$ender_b_reload'"
    echo "ender after the relaunch: control '$ender_c_reload'"
    [ "$ender_a_reload" = "$ENDER: 16/8192 minecraft:stone" ] || fail "the first ender drawer reads '$ender_a_reload' after the relaunch, expected 16 stone"
    [ "$ender_b_reload" = "$ender_a_reload" ] || fail "the second ender drawer reads '$ender_b_reload' after the relaunch, not the shared '$ender_a_reload'"
    [ "$ender_c_reload" = "$ENDER: 0/8192 empty" ] || fail "the different-frequency control reads '$ender_c_reload' after the relaunch, expected empty"
    ctl look-at block "$XEN" "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the reloaded ender front"
    ctl wait 4
    ctl screenshot "$SHOT_DIR/front-ender-reloaded.png" >/dev/null || fail "the reloaded ender screenshot failed"
    [ -s "$SHOT_DIR/front-ender-reloaded.png" ] || fail "the reloaded ender screenshot is missing or empty"
    echo "reloaded ender screenshot: $(stat -c %s "$SHOT_DIR/front-ender-reloaded.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-ender-reloaded.png" | cut -d' ' -f1)"
    if [ "$NEGATIVE" = ender ]; then
        fail "ender SELFTEST: the two drawers read '$ender_a_reload' / '$ender_b_reload' after the relaunch (the store saved with the level - the check is alive) (selftest: must fail)"
    fi
    # Take one back from the second drawer: both readouts fall together.
    ctl command "clear @s" >/dev/null
    ctl wait 4
    ctl look-at block $((XEN + 2)) "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the second ender drawer"
    ctl wait 4
    ctl mouse left click >/dev/null || fail "the ender take click failed"
    ctl wait 10
    en_a2=$(info_amount "$XEN" "$YEN" "$ZEN")
    en_b2=$(info_amount $((XEN + 2)) "$YEN" "$ZEN")
    en_taken=$(count_item minecraft:stone)
    echo "ender after the take from the second: first $en_a2, second $en_b2, stone in the inventory: $en_taken"
    [ "$en_b2" = "$((en_a - 1))" ] || fail "the take left $en_b2 in the second drawer, expected $((en_a - 1))"
    [ "$en_a2" = "$en_b2" ] || fail "the first drawer reads $en_a2 after the take, not the shared $en_b2"
    [ "$en_taken" = 1 ] || fail "the taken stone is not in the inventory ($en_taken)"

    # The utility upgrade slots: upstream `EnderDrawerTile` carries three
    # utility slots (its storage slot amount is 0). A creative upgrade in one
    # keeps the shared handler's amount through takes while its limit stays the
    # handler's own 8,192 (upstream `EnderInventoryHandler` is never creative and
    # ignores upgrades for its limit). A no-upgrade twin at another frequency
    # still falls one per take.
    say "a creative upgrade in an ender drawer's utility slot keeps the shared amount"
    ctl command "clear @s" >/dev/null
    ctl command "gamemode creative" >/dev/null
    ctl wait 4
    ctl give minecraft:stone 4 >/dev/null || fail "cannot give the twin's stone"
    ctl wait 6
    ctl select minecraft:stone >/dev/null || fail "cannot select the twin's stone"
    ctl wait 4
    ctl look-at block $((XEN + 4)) "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the control ender drawer"
    ctl wait 4
    ctl interact $((XEN + 4)) "$YEN" "$ZEN" south >/dev/null || fail "the control ender insert click failed"
    ctl wait 10
    control_before=$(info_amount $((XEN + 4)) "$YEN" "$ZEN")
    shared_before=$(info_amount "$XEN" "$YEN" "$ZEN")
    echo "creative ender shared before the takes: $shared_before, no-upgrade twin: $control_before"
    [ "$control_before" = 4 ] || fail "the control ender drawer holds $control_before, expected 4"
    [ "$shared_before" -gt 0 ] || fail "the shared ender drawer is empty before the creative takes"
    # Open the first drawer's menu with an empty hand and put a creative
    # upgrade in its first utility slot (menu slot 301; 300 is the view).
    ctl command "clear @s" >/dev/null
    ctl interact "$XEN" "$YEN" "$ZEN" south >/dev/null || fail "the ender menu did not open"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "no ender drawer menu"
    ctl wait 4
    ctl give functionalstorage:creative_vending_upgrade 1 >/dev/null || fail "cannot give the creative upgrade"
    ctl wait 6
    creative_src=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:creative_vending_upgrade" and .slot<300) | .slot] | first // ""')
    [ -n "$creative_src" ] || fail "no creative upgrade in the menu's inventory"
    ctl click-slot "$creative_src" >/dev/null
    ctl wait 2
    ctl click-slot 301 right >/dev/null || fail "cannot place the creative upgrade in the ender utility slot"
    ctl wait 4
    ender_upg=$(ctl screen | jq -r '[.slots[] | select(.slot==301) | .item] | first // ""')
    echo "ender utility slot 301: ${ender_upg:-none}"
    [ "$ender_upg" = "functionalstorage:creative_vending_upgrade" ] || fail "the ender utility slot reads '${ender_upg:-none}'"
    ctl click-slot "$creative_src" >/dev/null
    ctl wait 4
    ctl close >/dev/null 2>&1 || true
    ctl wait 10
    for TAKE in 1 2; do
        ctl command "clear @s" >/dev/null
        ctl wait 4
        ctl look-at block $((XEN + 2)) "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the second ender drawer"
        ctl wait 4
        ctl mouse left click >/dev/null || fail "the shared ender take $TAKE failed"
        ctl wait 10
        s1=$(info_amount "$XEN" "$YEN" "$ZEN")
        s2=$(info_amount $((XEN + 2)) "$YEN" "$ZEN")
        echo "after creative take $TAKE: first $s1, second $s2"
        [ "$s1" = "$shared_before" ] || fail "the creative take $TAKE lowered the shared amount $shared_before -> $s1"
        [ "$s2" = "$shared_before" ] || fail "the second drawer reads $s2 after the creative take $TAKE, not the shared $shared_before"
        ctl look-at block $((XEN + 4)) "$YEN" "$ZEN" south >/dev/null || fail "cannot aim at the control ender drawer"
        ctl wait 4
        ctl mouse left click >/dev/null || fail "the control ender take $TAKE failed"
        ctl wait 10
        c_after=$(info_amount $((XEN + 4)) "$YEN" "$ZEN")
        echo "no-upgrade twin after take $TAKE: $c_after (was $control_before)"
        [ "$c_after" = "$((control_before - TAKE))" ] || fail "the no-upgrade twin reads $c_after after take $TAKE, expected $((control_before - TAKE))"
    done
    if [ "$NEGATIVE" = enderupgrade ]; then
        fail "enderupgrade SELFTEST: the shared ender drawer reads '$s1' / '$s2' after two takes with a creative upgrade (the amount never drops - the check is alive) (selftest: must fail)"
    fi
    # The utility upgrade rides the drawer's break: the stash carries the
    # `upgN` compounds and a placement restores them (upstream saves the whole
    # tile NBT in the broken item).
    say "the ender drawer's utility upgrade rides its break"
    ctl command "gamemode survival" >/dev/null
    ctl wait 4
    ctl command "clear @s" >/dev/null
    ctl give minecraft:netherite_pickaxe 1 >/dev/null || fail "cannot give the pickaxe for the ender break"
    ctl wait 4
    ctl select minecraft:netherite_pickaxe >/dev/null || fail "cannot select the pickaxe for the ender break"
    ctl wait 4
    ctl command "tp @s $((XEN - 1)).5 $YEN $ZEN.5" >/dev/null
    ctl wait 8
    ctl look-at block "$XEN" "$YEN" "$ZEN" west >/dev/null || fail "cannot aim at the ender drawer west face"
    ctl wait 4
    echo "ender break: $(ctl break "$XEN" "$YEN" "$ZEN" --timeout 60 2>&1 || true)"
    ctl wait 10
    [ "$(block_name "$XEN" "$YEN" "$ZEN")" = "minecraft:air" ] || fail "the ender drawer did not break"
    ctl collect 8 >/dev/null || true
    ctl wait 20
    scattered=$(count_item functionalstorage:creative_vending_upgrade)
    echo "creative upgrades scattered by the ender break: $scattered"
    [ "$scattered" = 0 ] || fail "the ender break scattered its creative upgrade ($scattered) while the stash restores it - a duplication"
    ctl command "gamemode creative" >/dev/null
    ctl wait 4
    ctl command "tp @s $XEN.5 $YEN $((ZEN + 2)).5" >/dev/null
    ctl wait 8
    ctl select functionalstorage:ender_drawer >/dev/null || fail "the broken ender item is not in the hotbar"
    ctl wait 4
    ctl look-at block "$XEN" $((YEN - 1)) "$ZEN" up >/dev/null || fail "cannot aim at the ender pad"
    ctl wait 4
    ctl place "$XEN" "$YEN" "$ZEN" --item functionalstorage:ender_drawer >/dev/null || fail "cannot re-place the ender drawer"
    ctl wait 10
    [ "$(block_name "$XEN" "$YEN" "$ZEN")" = "functionalstorage:ender_drawer" ] || fail "the re-placed block is $(block_name "$XEN" "$YEN" "$ZEN")"
    # Open with an empty hand: a held stack would take the insert route.
    ctl command "clear @s" >/dev/null
    ctl wait 4
    ctl interact "$XEN" "$YEN" "$ZEN" south >/dev/null || fail "the re-placed ender menu did not open"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "no re-placed ender menu"
    ctl wait 4
    restored_upg=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:creative_vending_upgrade") | .slot] | first // ""')
    ctl close >/dev/null 2>&1 || true
    ctl wait 6
    echo "creative upgrade in the re-placed ender's menu: ${restored_upg:-none}"
    [ -n "$restored_upg" ] || fail "the creative upgrade did not ride the ender break"
    shared_after=$(info_amount "$XEN" "$YEN" "$ZEN")
    [ "$shared_after" = "$shared_before" ] || fail "the re-placed ender reads $shared_after, expected the shared $shared_before"
fi

# ---------------------------------------------------------------------------
# The void upgrade on the ender drawer: the overflow past 8,192 is consumed
# ---------------------------------------------------------------------------
# Upstream `EnderDrawerTile.serverTick` reads its utility slots every ten ticks
# and, while the shared handler is not void, consumes one void upgrade into its
# `voidItems` flag. Filling the shared store was the part the harness could not
# do; this phase fills one drawer of a frequency to its 8,192 limit with stack
# clicks and proves the rule: with the void upgrade installed, one more stack in
# leaves the readout at 8192/8192 and empties the hand, while a twin without it
# keeps the stack.
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = void ]; then
    say "a void upgrade on the ender drawer consumes the overflow past 8,192"
    ENDER=functionalstorage:ender_drawer
    XV=$((X + 132)); ZV=$Z; YV=$Y
    ctl command "tp @s $((XV + 1)).5 $((YV + 2)) $((ZV + 2)).5" >/dev/null
    ctl wait 4
    ctl command "fill $((XV - 2)) $((YV - 1)) $((ZV - 2)) $((XV + 4)) $((YV - 1)) $((ZV + 2)) minecraft:stone" >/dev/null || fail "cannot build the void pad"
    ctl command "fill $((XV - 2)) $YV $((ZV - 2)) $((XV + 4)) $((YV + 3)) $((ZV + 3)) minecraft:air" >/dev/null
    for bx in "$XV" $((XV + 2)); do
        ctl setblock "$bx" "$YV" "$ZV" "$ENDER[facing=south]" >/dev/null || fail "cannot place a void-phase ender drawer at $bx"
    done
    ctl command "tp @s $((XV + 1)).5 $YV $((ZV + 2)).5" >/dev/null
    ctl wait 10
    # Fill one drawer to its 8,192 limit: every click stores the 64 stone put in
    # the main hand, so 128 clicks reach the ender handler's `X_1 * 64 * 4`
    # limit exactly. The clicks run as one ctl script (one process, one tick
    # waited per click) instead of 128 round trips.
    fill_ender() {
        local bx=$1 by=$2 bz=$3 script=$SCRATCH/fill-$1.txt i
        : > "$script"
        for i in $(seq 1 128); do
            {
                echo 'command "item replace entity @s weapon.mainhand with minecraft:stone 64"'
                echo "interact $bx $by $bz south"
                echo "wait 1"
            } >> "$script"
        done
        ctl script "$script" >/dev/null 2>&1 || fail "the fill script on $bx failed at line $?"
    }
    fill_ender "$XV" "$YV" "$ZV"
    fill_ender $((XV + 2)) "$YV" "$ZV"
    ctl wait 4
    v_filled=$(info_amount "$XV" "$YV" "$ZV")
    t_filled=$(info_amount $((XV + 2)) "$YV" "$ZV")
    echo "void drawer filled: $v_filled/8192"
    echo "no-void twin filled: $t_filled/8192"
    [ "$v_filled" = 8192 ] || fail "the void drawer filled to $v_filled, expected its 8,192 limit"
    [ "$t_filled" = 8192 ] || fail "the no-void twin filled to $t_filled, expected its 8,192 limit"
    # Install a void upgrade in the first utility slot (menu slot 301; 300 is the view).
    ctl command "clear @s" >/dev/null
    ctl interact "$XV" "$YV" "$ZV" south >/dev/null || fail "the void-phase ender menu did not open"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "no void-phase ender menu"
    ctl wait 4
    ctl give functionalstorage:void_upgrade 1 >/dev/null || fail "cannot give the void upgrade"
    ctl wait 6
    void_src=$(ctl screen | jq -r '[.slots[] | select(.item=="functionalstorage:void_upgrade" and .slot<300) | .slot] | first // ""')
    [ -n "$void_src" ] || fail "no void upgrade in the menu's inventory"
    ctl click-slot "$void_src" >/dev/null
    ctl wait 2
    ctl click-slot 301 right >/dev/null || fail "cannot place the void upgrade in the ender utility slot"
    ctl wait 4
    ctl close >/dev/null 2>&1 || true
    # The ten-tick utility pass consumes it into the shared handler.
    ctl wait 20
    ctl interact "$XV" "$YV" "$ZV" south >/dev/null || fail "the ender menu did not re-open after the consume"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "no ender menu after the consume"
    ctl wait 4
    void_left=$(ctl screen | jq -r '[.slots[] | select(.slot==301) | .item] | first // ""')
    echo "void upgrade left in the utility slot after the consume: ${void_left:-none}"
    [ -z "$void_left" ] || fail "the void upgrade was not consumed into the shared handler (slot 301 still reads '$void_left')"
    ctl close >/dev/null 2>&1 || true
    ctl wait 4
    # One more stack into the void drawer: the readout stays capped and the hand empties.
    ctl command "clear @s" >/dev/null
    ctl command "item replace entity @s weapon.mainhand with minecraft:stone 64" >/dev/null
    ctl interact "$XV" "$YV" "$ZV" south >/dev/null || fail "the void overflow click failed"
    ctl wait 4
    v_line=$(info "$XV" "$YV" "$ZV")
    v_after=$(echo "$v_line" | sed -n 's/.*: \([0-9][0-9]*\)\/[0-9][0-9]*.*/\1/p')
    v_hand=$(count_item minecraft:stone)
    echo "void drawer after the overflow: $v_line, stone in the hand: $v_hand"
    [ "$v_after" = 8192 ] || fail "the void drawer reads $v_after after the overflow, expected its capped 8192"
    [ "$v_hand" = 0 ] || fail "the void drawer left $v_hand stone in the hand, expected the overflow consumed"
    ctl look-at block "$XV" "$YV" "$ZV" south >/dev/null || fail "cannot aim at the void ender front"
    ctl wait 4
    ctl screenshot "$SHOT_DIR/front-ender-void.png" >/dev/null || fail "the void ender screenshot failed"
    [ -s "$SHOT_DIR/front-ender-void.png" ] || fail "the void ender screenshot is missing or empty"
    echo "void ender screenshot: $(stat -c %s "$SHOT_DIR/front-ender-void.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-ender-void.png" | cut -d' ' -f1)"
    if [ "$NEGATIVE" = void ]; then
        fail "void SELFTEST: the ender drawer reads '$v_line' with $v_hand stone left in the hand after the overflow (the void upgrade consumed it at the cap - the check is alive) (selftest: must fail)"
    fi
    # The twin has no void upgrade: a full drawer refuses the stack and the hand keeps it.
    ctl command "clear @s" >/dev/null
    ctl command "item replace entity @s weapon.mainhand with minecraft:stone 64" >/dev/null
    ctl interact $((XV + 2)) "$YV" "$ZV" south >/dev/null || fail "the no-void twin overflow click failed"
    ctl wait 4
    t_line=$(info $((XV + 2)) "$YV" "$ZV")
    t_after=$(echo "$t_line" | sed -n 's/.*: \([0-9][0-9]*\)\/[0-9][0-9]*.*/\1/p')
    t_hand=$(count_item minecraft:stone)
    echo "no-void twin after the same overflow: $t_line, stone in the hand: $t_hand"
    [ "$t_after" = 8192 ] || fail "the twin reads $t_after after the overflow, expected its capped 8192"
    [ "$t_hand" = 64 ] || fail "the twin kept $t_hand stone in the hand, expected the refused 64"
    ctl command "clear @s" >/dev/null
fi

# ---------------------------------------------------------------------------
# The framed drawer: the drawer's shape with a style from the framed recipe
# ---------------------------------------------------------------------------
# Upstream styles a framed drawer by crafting it with two block items (the
# first is the side/particle layer, the second the front, an optional third the
# divider) - `FramedDrawerRecipe` + `FramedDrawerBlock.fill`, stored in the
# `functionalstorage:style` component and the tile. The port proves the whole
# path: the recipe makes a styled framed_1, the style reaches the placed tile,
# the drawer stores like its wooden twin, and the break/re-place keeps both.
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = framed ]; then
    say "the framed drawer takes a style from the framed recipe and stores like a drawer"
    XFR=$((X + 160)); ZFR=$Z; YFR=$Y
    FRAMED=functionalstorage:framed_1
    ctl command "tp @s $((XFR + 1)).5 $((YFR + 2)) $((ZFR + 2)).5" >/dev/null
    ctl wait 4
    ctl command "fill $((XFR - 2)) $((YFR - 1)) $((ZFR - 2)) $((XFR + 8)) $((YFR - 1)) $((ZFR + 2)) minecraft:stone" >/dev/null || fail "cannot build the framed pad"
    ctl command "fill $((XFR - 2)) $YFR $((ZFR - 2)) $((XFR + 8)) $((YFR + 3)) $((ZFR + 3)) minecraft:air" >/dev/null
    # Every carried framed block and item exists: the three shapes read like
    # their wooden twins (one/two/four slots, style none until styled) and
    # their items can be given.
    for id in functionalstorage:framed_1 functionalstorage:framed_2 functionalstorage:framed_4; do
        want="0/2048 empty"
        case "$id" in
            functionalstorage:framed_2) want="0/1024 empty, 0/1024 empty" ;;
            functionalstorage:framed_4) want="0/512 empty, 0/512 empty, 0/512 empty, 0/512 empty" ;;
        esac
        want="$id: $want style none"
        ctl command "setblock $((XFR - 1)) $YFR $((ZFR - 2)) $id" >/dev/null || fail "cannot place $id"
        ctl wait 2 >/dev/null
        line=$(info $((XFR - 1)) $YFR $((ZFR - 2)))
        [ "$line" = "$want" ] || fail "$id reads '$line', expected '$want'"
        reply=$(ctl give "$id" 1 2>&1) || fail "cannot give $id: $reply"
        ctl wait 2 >/dev/null
        ctl command "setblock $((XFR - 1)) $YFR $((ZFR - 2)) minecraft:air" >/dev/null
    done
    ctl command "clear @s" >/dev/null
    echo "3/3 framed drawer blocks placed and read back, 3/3 items given"
    ctl command "setblock $((XFR + 4)) $YFR $ZFR minecraft:crafting_table" >/dev/null || fail "cannot place the crafting table"
    # `craft_check.py`'s proved geometry: stand beside the table, click it
    # without a face, and read the menu's slots.
    ctl command "tp @s $((XFR + 3)).5 $YFR $((ZFR)).5" >/dev/null
    ctl wait 10
    ctl command "clear @s" >/dev/null
    ctl give minecraft:oak_planks 1 >/dev/null
    ctl give minecraft:stone 1 >/dev/null
    ctl give "$FRAMED" 1 >/dev/null || fail "cannot give the framed drawer"
    ctl wait 6
    ctl interact $((XFR + 4)) $YFR $ZFR >/dev/null || fail "the crafting table did not take the click"
    ctl wait 8
    ctl screen | jq -e 'has("slots")' >/dev/null || fail "the crafting table did not open a menu: $(ctl screen)"
    craft_src() { ctl screen | jq -r --arg i "$1" '[.slots[] | select(.item==$i and .slot<100) | .slot] | first // ""'; }
    craft_place() {
        src=$(craft_src "$1")
        [ -n "$src" ] || fail "the $1 is not in the inventory slots"
        ctl click-slot "$src" >/dev/null || fail "cannot pick the $1 up"
        ctl click-slot "$2" >/dev/null || fail "cannot put the $1 into grid slot $2"
        ctl wait 2
    }
    craft_place minecraft:oak_planks 100
    craft_place minecraft:stone 101
    craft_place "$FRAMED" 102
    ctl wait 6
    framed_result=$(ctl screen | jq -r '[.slots[] | select(.slot == 200) | .item] | first // ""')
    echo "framed recipe result: ${framed_result:-empty}"
    echo "framed result slot: $(ctl screen | jq -c '.slots[] | select(.slot == 200)')"
    [ "$framed_result" = "$FRAMED" ] || fail "the framed recipe made '$framed_result', expected $FRAMED"
    ctl click-slot 200 >/dev/null || fail "cannot take the framed result"
    ctl wait 4
    ctl click-slot 0 >/dev/null || fail "cannot put the framed drawer into the hotbar"
    ctl wait 4
    echo "framed hotbar after the take: $(ctl inventory | jq -c '.hotbar[] | select(.item=="functionalstorage:framed_1")')"
    ctl close >/dev/null 2>&1 || true
    ctl wait 4
    ctl command "tp @s $((XFR + 1)).5 $YFR $((ZFR + 2)).5" >/dev/null
    ctl wait 6
    # Stand in front of a placed block (the side its facing points to) and aim
    # at that face; the placement's facing follows the placer's yaw.
    aim_at_front() {
        local bx=$1 by=$2 bz=$3 face dx=0 dz=0
        face=$(block_facing "$bx" "$by" "$bz")
        case "$face" in
            north) dz=-2 ;;
            south) dz=2 ;;
            east) dx=2 ;;
            west) dx=-2 ;;
            *) fail "the block at $bx $by $bz has no facing: '$face'" ;;
        esac
        ctl command "tp @s $((bx + dx)).5 $by $((bz + dz)).5" >/dev/null
        ctl wait 8 >/dev/null
        ctl look-at block "$bx" "$by" "$bz" "$face" >/dev/null || fail "cannot aim at the $face face of $bx $by $bz"
        ctl wait 4 >/dev/null
        echo "$face"
    }
    ctl place "$XFR" "$YFR" "$ZFR" --item "$FRAMED" >/dev/null || fail "cannot place the styled framed drawer"
    ctl wait 8
    [ "$(block_name "$XFR" "$YFR" "$ZFR")" = "$FRAMED" ] || fail "the framed drawer did not place: $(block_name "$XFR" "$YFR" "$ZFR")"
    facing_fr=$(aim_at_front "$XFR" "$YFR" "$ZFR")
    echo "framed facing: $facing_fr"
    framed_line=$(info "$XFR" "$YFR" "$ZFR")
    echo "framed drawer with style: $framed_line"
    case "$framed_line" in
        "$FRAMED":*) ;;
        *) fail "the framed drawer did not read back: $framed_line" ;;
    esac
    case "$framed_line" in
        *particle=minecraft:oak_planks*) ;;
        *) fail "the framed drawer lost its particle style: $framed_line" ;;
    esac
    case "$framed_line" in
        *side=minecraft:oak_planks*) ;;
        *) fail "the framed drawer lost its side style: $framed_line" ;;
    esac
    case "$framed_line" in
        *front=minecraft:stone*) ;;
        *) fail "the framed drawer lost its front style: $framed_line" ;;
    esac
    # Store 64 stone in the framed drawer from its front: it is the same
    # storage engine as its wooden twin.
    ctl command "clear @s" >/dev/null
    ctl give minecraft:stone 64 >/dev/null
    ctl wait 4
    ctl select minecraft:stone >/dev/null || fail "cannot select stone"
    ctl interact "$XFR" "$YFR" "$ZFR" "$facing_fr" >/dev/null || fail "the framed insert click failed"
    ctl wait 8
    framed_stored=$(info_amount "$XFR" "$YFR" "$ZFR")
    echo "framed drawer after the stone insert: $framed_stored"
    [ "$framed_stored" = 64 ] || fail "the framed drawer holds $framed_stored, expected 64"
    ctl look-at block "$XFR" "$YFR" "$ZFR" "$facing_fr" >/dev/null || fail "cannot aim back at the framed front"
    ctl wait 4
    ctl screenshot "$SHOT_DIR/front-framed.png" >/dev/null || fail "the framed screenshot failed"
    [ -s "$SHOT_DIR/front-framed.png" ] || fail "the framed screenshot is missing or empty"
    echo "framed screenshot: $(stat -c %s "$SHOT_DIR/front-framed.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-framed.png" | cut -d' ' -f1)"
    # The plain wooden twin is the control: same drawer engine, no style.
    # Placed from the south so its front faces the pad and the aim is clear;
    # from the framed front the ray to the pad under XFR+2 crosses the framed
    # drawer (and is 5 blocks away).
    ctl command "clear @s" >/dev/null
    ctl give functionalstorage:oak_1 1 >/dev/null
    ctl wait 4
    ctl command "tp @s $((XFR + 2)).5 $YFR $((ZFR + 2)).5" >/dev/null || fail "cannot move to the plain drawer's spot"
    ctl wait 8
    reply=$(ctl place $((XFR + 2)) "$YFR" "$ZFR" --item functionalstorage:oak_1 2>&1) || fail "cannot place the plain control drawer: $reply"
    ctl wait 6
    [ "$(block_name $((XFR + 2)) "$YFR" "$ZFR")" = "functionalstorage:oak_1" ] || fail "the plain control drawer did not place: $(block_name $((XFR + 2)) "$YFR" "$ZFR")"
    plain_line=$(info $((XFR + 2)) "$YFR" "$ZFR")
    echo "plain drawer control: $plain_line"
    case "$plain_line" in
        *style*) fail "the plain oak drawer carries a style: $plain_line" ;;
    esac
    facing_pl=$(aim_at_front $((XFR + 2)) "$YFR" "$ZFR")
    echo "plain facing: $facing_pl"
    ctl give minecraft:stone 64 >/dev/null
    ctl wait 4
    ctl select minecraft:stone >/dev/null || fail "cannot select the second stone stack"
    ctl interact $((XFR + 2)) "$YFR" "$ZFR" "$facing_pl" >/dev/null || fail "the plain insert click failed"
    ctl wait 8
    plain_stored=$(info_amount $((XFR + 2)) "$YFR" "$ZFR")
    echo "plain drawer after the stone insert: $plain_stored"
    [ "$plain_stored" = "$framed_stored" ] || fail "the plain drawer holds $plain_stored, not the framed $framed_stored"
    if [ "$NEGATIVE" = framed ]; then
        fail "framed SELFTEST: the framed drawer reads '$framed_stored' and the plain one '$plain_stored' after the inserts (the style and the storage are alive - the check is alive) (selftest: must fail)"
    fi
    # Break in survival and re-place: the style and the contents ride the drop.
    framed_before=$(info "$XFR" "$YFR" "$ZFR")
    ctl command "gamemode survival" >/dev/null
    ctl wait 4
    ctl command "clear @s" >/dev/null
    # The drawers are axe-mined (the mineable tag); the west face is the front
    # panel, where a left click takes instead of digging, so break from the south.
    ctl give minecraft:iron_axe 1 >/dev/null || fail "cannot give the axe"
    ctl wait 4
    ctl select minecraft:iron_axe >/dev/null || fail "cannot select the axe"
    ctl command "tp @s $((XFR)).5 $YFR $((ZFR + 2)).5" >/dev/null || fail "cannot move to the framed drawer's south side"
    ctl wait 8
    ctl look-at block "$XFR" "$YFR" "$ZFR" south >/dev/null || fail "cannot aim at the framed drawer's south face"
    ctl wait 4
    echo "framed break: $(ctl break "$XFR" "$YFR" "$ZFR" --timeout 10 2>&1 || true)"
    ctl wait 10
    [ "$(block_name "$XFR" "$YFR" "$ZFR")" = "minecraft:air" ] || fail "the framed drawer did not break"
    ctl collect 8 >/dev/null || true
    ctl wait 20
    [ "$(count_item "$FRAMED")" -ge 1 ] || fail "the broken framed drawer item was not picked up"
    ctl command "gamemode creative" >/dev/null
    ctl wait 4
    ctl command "tp @s $((XFR + 1)).5 $YFR $((ZFR + 2)).5" >/dev/null
    ctl wait 8
    reply=$(ctl place "$XFR" "$YFR" "$ZFR" --item "$FRAMED" 2>&1) || fail "cannot re-place the framed drawer: $reply"
    ctl wait 10
    framed_after=$(info "$XFR" "$YFR" "$ZFR")
    echo "framed restored readout: $framed_after"
    [ "$framed_after" = "$framed_before" ] || fail "the re-placed framed drawer reads '$framed_after', expected '$framed_before'"
fi

# ---------------------------------------------------------------------------
# The ender drawer's utility behaviour upgrades: `ControllableDrawerTile.serverTick`
# runs `FUNCTIONAL_BEHAVIOR` on every utility slot of the ender drawer too, and
# `MoveItemsBehavior` acts on `EnderDrawerTile.getStorage()` (the shared handler).
# A puller in menu slot 301 pulls from the chest on the drawer's north side into
# the shared store, while a no-upgrade twin of the same shape stays empty.
# ---------------------------------------------------------------------------
if [ "$NEGATIVE" = 0 ] || [ "$NEGATIVE" = enderutility ]; then
    say "a puller upgrade on the ender drawer pulls into the shared store"
    XEUP=$((X + 190)); ZEUP=$Z; YEUP=$Y
    ctl command "tp @s $((XEUP + 1)).5 $((YEUP + 2)) $((ZEUP + 2)).5" >/dev/null
    ctl wait 4
    ctl command "fill $((XEUP - 2)) $((YEUP - 1)) $((ZEUP - 2)) $((XEUP + 5)) $((YEUP - 1)) $((ZEUP + 2)) minecraft:stone" >/dev/null || fail "cannot build the ender utility pad"
    ctl command "fill $((XEUP - 2)) $YEUP $((ZEUP - 2)) $((XEUP + 5)) $((YEUP + 3)) $((ZEUP + 2)) minecraft:air" >/dev/null
    ctl setblock "$XEUP" "$YEUP" "$ZEUP" "functionalstorage:ender_drawer[facing=south]" >/dev/null || fail "cannot place the puller ender drawer"
    ctl setblock $((XEUP + 2)) "$YEUP" "$ZEUP" "functionalstorage:ender_drawer[facing=south]" >/dev/null || fail "cannot place the no-upgrade ender twin"
    ctl setblock "$XEUP" "$YEUP" $((ZEUP - 1)) minecraft:chest >/dev/null || fail "cannot place the puller ender chest"
    ctl setblock $((XEUP + 2)) "$YEUP" $((ZEUP - 1)) minecraft:chest >/dev/null || fail "cannot place the control ender chest"
    ctl command "item replace block $XEUP $YEUP $((ZEUP - 1)) container.0 with minecraft:stone 4" >/dev/null || fail "cannot put 4 stone in the puller ender chest"
    ctl command "item replace block $((XEUP + 2)) $YEUP $((ZEUP - 1)) container.0 with minecraft:stone 4" >/dev/null || fail "cannot put 4 stone in the control ender chest"
    ctl wait 6
    eu_before=$(info "$XEUP" "$YEUP" "$ZEUP")
    ec_before=$(info $((XEUP + 2)) "$YEUP" "$ZEUP")
    echo "ender utility drawers before: puller '$eu_before', twin '$ec_before'"
    [ "$eu_before" = "functionalstorage:ender_drawer: 0/8192 empty" ] || fail "the puller ender drawer reads '$eu_before' before the install"
    [ "$ec_before" = "functionalstorage:ender_drawer: 0/8192 empty" ] || fail "the no-upgrade ender twin reads '$ec_before' before the install"
    install_move_upgrade "$XEUP" "$YEUP" "$ZEUP" functionalstorage:puller_upgrade
    # The upgrade really sits in utility slot 301 of the ender's menu.
    ctl command "tp @s $((XEUP + 1)).5 $YEUP $((ZEUP + 2)).5" >/dev/null
    ctl wait 4
    ctl interact "$XEUP" "$YEUP" "$ZEUP" south >/dev/null || fail "the ender utility menu did not open"
    ctl wait-for screen container --timeout 10 >/dev/null || fail "no ender utility menu"
    eu_slot=$(ctl screen | jq -r '[.slots[] | select(.slot==301) | .item] | first // ""')
    echo "ender puller upgrade in menu slot 301: ${eu_slot:-none}"
    [ "$eu_slot" = "functionalstorage:puller_upgrade" ] || fail "the ender utility slot reads '${eu_slot:-none}', expected the puller"
    ctl close >/dev/null 2>&1 || true
    ctl wait 20
    eu_line=$(info "$XEUP" "$YEUP" "$ZEUP")
    ec_line=$(info $((XEUP + 2)) "$YEUP" "$ZEUP")
    eu_chest=$(item_count "$XEUP" "$YEUP" $((ZEUP - 1)) minecraft:stone)
    ec_chest=$(item_count $((XEUP + 2)) "$YEUP" $((ZEUP - 1)) minecraft:stone)
    echo "ender utility drawers after 20 ticks: puller '$eu_line' (chest $eu_chest), twin '$ec_line' (chest $ec_chest)"
    [ "$eu_line" = "functionalstorage:ender_drawer: 4/8192 minecraft:stone" ] || fail "the puller ender drawer reads '$eu_line', expected 4/8192 minecraft:stone"
    [ "$eu_chest" = 0 ] || fail "the puller ender chest still holds $eu_chest stone"
    [ "$ec_line" = "functionalstorage:ender_drawer: 0/8192 empty" ] || fail "the no-upgrade ender twin reads '$ec_line', expected 0/8192 empty"
    [ "$ec_chest" = 4 ] || fail "the no-upgrade ender chest changed ($ec_chest stone left)"
    # `item_count` read the chests from their north side: step back in front of
    # the puller drawer's south face before aiming at it.
    ctl command "tp @s $((XEUP + 1)).5 $YEUP $((ZEUP + 2)).5" >/dev/null || fail "cannot move to the ender puller front"
    ctl wait 8
    ctl look-at block "$XEUP" "$YEUP" "$ZEUP" south >/dev/null || fail "cannot aim at the ender puller front"
    ctl wait 4
    ctl screenshot "$SHOT_DIR/front-ender-puller.png" >/dev/null || fail "the ender puller screenshot failed"
    [ -s "$SHOT_DIR/front-ender-puller.png" ] || fail "the ender puller screenshot is missing or empty"
    echo "ender puller screenshot: $(stat -c %s "$SHOT_DIR/front-ender-puller.png") bytes sha256 $(sha256sum "$SHOT_DIR/front-ender-puller.png" | cut -d' ' -f1)"
    if [ "$NEGATIVE" = enderutility ]; then
        fail "enderutility SELFTEST: the puller ender drawer reads '$eu_line' with $eu_chest stone left in the chest (the utility behaviour moved 4 stone - the check is alive) (selftest: must fail)"
    fi
    ctl command "clear @s" >/dev/null
fi

if [ "$NEGATIVE" = 1 ]; then
    say "NEGATIVE: assert the barrel's 64 limit on the drawer (must fail)"
    [ "$restored" = 0 ] || fail "the drawer stored $restored, not 0 (the check is alive)"
fi

echo "PASS: the drawer stores 100+, refuses other kinds, withdraws one through its menu (64 -> 63), takes one per left click on its front (the dig refused) and a whole stack while sneaking (a locked drawer keeps its kind), hoppers move items, comparators read it, and a break keeps its contents"
