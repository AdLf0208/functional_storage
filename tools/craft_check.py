#!/usr/bin/env python3
"""Craft every carried 1x1 drawer recipe in a real crafting table.

Called by `tools/e2e.sh` with the open game's control socket. The carried recipe is upstream's
`<wood>_1`: the shaped pattern `PPP / PCP / PPP` with eight planks of that wood around a chest, one
drawer out (`data/functionalstorage/recipe/<wood>_1.json`).

For each of the ten woods it asserts:

1. the grid crafts `<wood>_1` x1 (the result slot, slots 100-108 row-major, result 200);
2. the crafted drawer reaches the inventory when the result is taken;
3. the ingredients are **consumed**: the planks and the chest are gone from the inventory;
4. a wrong shape (a stick where the chest belongs) crafts nothing — the assertion can fail.

Exits 1 with the observed result on the first mismatch.
"""
import json
import subprocess
import sys

RING = [100, 101, 102, 103, 105, 106, 107, 108]
CENTRE = 104
WOODS = [
    "oak",
    "spruce",
    "birch",
    "jungle",
    "acacia",
    "dark_oak",
    "crimson",
    "warped",
    "mangrove",
    "cherry",
]


def main():
    sock, ctl, x, y, z = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]

    def run(*args):
        out = subprocess.run([ctl, "--socket", sock, *args], text=True, capture_output=True)
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks=4):
        run("wait", str(ticks))

    def slots():
        screen = run("screen")
        if "slots" not in screen:
            raise SystemExit(f"no menu is open: {screen}")
        return screen["slots"]

    def find(item):
        for slot in slots():
            if slot.get("item") == item:
                return slot["slot"]
        raise SystemExit(f"missing ingredient {item} in the inventory")

    def result():
        stack = [s for s in slots() if s["slot"] == 200]
        if not stack or not stack[0].get("item"):
            return None
        return stack[0]

    def setup(items):
        try:
            run("close")
        except SystemExit:
            pass
        wait(5)
        # A fresh table per case, so a failed/untaken result cannot leak into the next grid.
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:crafting_table")
        wait(2)
        # The server `/tp` moves the player even while a screen is closing; `ctl tp` is client-side.
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, count in items:
            run("give", item, str(count))
        wait(3)
        run("interact", x, y, z)
        wait(5)

    def place(item, targets):
        slot = find(item)
        run("click-slot", str(slot))
        wait(1)
        for target in targets:
            run("click-slot", str(target), "right")
            wait(1)
        run("click-slot", str(slot))
        wait(2)

    def take_result():
        run("click-slot", "200")
        wait(5)
        run("click-slot", "9")
        wait(3)

    def counts():
        return run("inventory").get("counts", {})

    failures = []

    for wood in WOODS:
        planks = f"minecraft:{wood}_planks"
        drawer = f"functionalstorage:{wood}_1"
        setup([(planks, 8), ("minecraft:chest", 1)])
        place(planks, [str(slot) for slot in RING])
        place("minecraft:chest", [str(CENTRE)])
        got = result()
        print(f"{wood}: 8 {planks} + chest ->", json.dumps(got))
        if not got or got.get("item") != drawer or got.get("count") != 1:
            failures.append(f"{wood}: expected 1 {drawer}, got {got}")
            continue
        take_result()
        held = counts()
        if held.get(drawer, 0) != 1:
            failures.append(f"{wood}: the crafted drawer reached the inventory as {held.get(drawer, 0)}, not 1")
        if held.get(planks, 0) != 0 or held.get("minecraft:chest", 0) != 0:
            failures.append(
                f"{wood}: the ingredients were not consumed "
                f"(planks {held.get(planks, 0)}, chest {held.get('minecraft:chest', 0)})"
            )

    # The storage-upgrade recipes (0.2.6): copper IBI/CDC/IBI around any drawer
    # (the `functionalstorage:drawer` tag), gold IBI/CDC/BIB around the copper
    # upgrade, diamond IBI/CDC/IBI around the gold upgrade. The netherite
    # smithing recipe is crafted in the smithing table by `tools/e2e.sh`.
    upgrade_cases = [
        (
            "copper",
            [
                ("minecraft:copper_ingot", 4),
                ("minecraft:copper_block", 2),
                ("minecraft:chest", 2),
                ("functionalstorage:oak_1", 1),
            ],
            {
                "minecraft:copper_ingot": [100, 102, 106, 108],
                "minecraft:copper_block": [101, 107],
                "minecraft:chest": [103, 105],
                "functionalstorage:oak_1": [104],
            },
            "functionalstorage:copper_upgrade",
        ),
        (
            "gold",
            [
                ("minecraft:gold_ingot", 3),
                ("minecraft:gold_block", 3),
                ("minecraft:chest", 2),
                ("functionalstorage:copper_upgrade", 1),
            ],
            {
                "minecraft:gold_ingot": [100, 102, 107],
                "minecraft:gold_block": [101, 106, 108],
                "minecraft:chest": [103, 105],
                "functionalstorage:copper_upgrade": [104],
            },
            "functionalstorage:gold_upgrade",
        ),
        (
            "diamond",
            [
                ("minecraft:diamond", 4),
                ("minecraft:diamond_block", 2),
                ("minecraft:chest", 2),
                ("functionalstorage:gold_upgrade", 1),
            ],
            {
                "minecraft:diamond": [100, 102, 106, 108],
                "minecraft:diamond_block": [101, 107],
                "minecraft:chest": [103, 105],
                "functionalstorage:gold_upgrade": [104],
            },
            "functionalstorage:diamond_upgrade",
        ),
        (
            "redstone",
            [
                ("minecraft:redstone", 4),
                ("minecraft:redstone_block", 2),
                ("minecraft:comparator", 2),
                ("functionalstorage:oak_1", 1),
            ],
            {
                "minecraft:redstone": [100, 102, 106, 108],
                "minecraft:redstone_block": [101, 107],
                "minecraft:comparator": [103, 105],
                "functionalstorage:oak_1": [104],
            },
            "functionalstorage:redstone_upgrade",
        ),
        (
            "void",
            [
                ("minecraft:obsidian", 8),
                ("functionalstorage:oak_1", 1),
            ],
            {
                "minecraft:obsidian": RING,
                "functionalstorage:oak_1": [104],
            },
            "functionalstorage:void_upgrade",
        ),
        (
            "puller",
            [
                ("minecraft:stone", 6),
                ("minecraft:hopper", 1),
                ("minecraft:redstone", 1),
                ("functionalstorage:oak_1", 1),
            ],
            {
                "minecraft:stone": [100, 102, 103, 105, 106, 108],
                "minecraft:hopper": [101],
                "minecraft:redstone": [107],
                "functionalstorage:oak_1": [104],
            },
            "functionalstorage:puller_upgrade",
        ),
        (
            "pusher",
            [
                ("minecraft:stone", 6),
                ("minecraft:redstone", 1),
                ("minecraft:hopper", 1),
                ("functionalstorage:oak_1", 1),
            ],
            {
                "minecraft:stone": [100, 102, 103, 105, 106, 108],
                "minecraft:redstone": [101],
                "minecraft:hopper": [107],
                "functionalstorage:oak_1": [104],
            },
            "functionalstorage:pusher_upgrade",
        ),
        (
            "collector",
            [
                ("minecraft:stone", 4),
                ("minecraft:hopper", 2),
                ("minecraft:redstone", 2),
                ("functionalstorage:oak_1", 1),
            ],
            {
                "minecraft:stone": [100, 102, 106, 108],
                "minecraft:hopper": [101, 107],
                "minecraft:redstone": [103, 105],
                "functionalstorage:oak_1": [104],
            },
            "functionalstorage:collector_upgrade",
        ),
        (
            "water generator",
            [
                ("minecraft:stone", 6),
                ("minecraft:water_bucket", 2),
                ("minecraft:bucket", 1),
            ],
            {
                "minecraft:stone": [100, 102, 103, 105, 106, 108],
                "minecraft:water_bucket": [101, 107],
                "minecraft:bucket": [104],
            },
            "functionalstorage:water_generator_upgrade",
        ),
        (
            "dripping",
            [
                ("minecraft:stone", 6),
                ("minecraft:pointed_dripstone", 1),
                ("minecraft:cauldron", 1),
                ("minecraft:lava_bucket", 1),
            ],
            {
                "minecraft:stone": [100, 102, 103, 105, 106, 108],
                "minecraft:pointed_dripstone": [101],
                "minecraft:cauldron": [104],
                "minecraft:lava_bucket": [107],
            },
            "functionalstorage:dripping_upgrade",
        ),
        (
            "storage controller",
            [
                ("minecraft:stone", 4),
                ("minecraft:quartz_block", 2),
                ("minecraft:comparator", 1),
                ("functionalstorage:oak_1", 2),
            ],
            {
                "minecraft:stone": [100, 102, 106, 108],
                "minecraft:quartz_block": [101, 107],
                "minecraft:comparator": [104],
                "functionalstorage:oak_1": [103, 105],
            },
            "functionalstorage:storage_controller",
        ),
        (
            "linking tool",
            [
                ("minecraft:paper", 5),
                ("minecraft:gold_ingot", 2),
                ("functionalstorage:oak_1", 1),
                ("minecraft:diamond", 1),
            ],
            {
                "minecraft:paper": [100, 101, 103, 106, 108],
                "minecraft:gold_ingot": [102, 105],
                "functionalstorage:oak_1": [104],
                "minecraft:diamond": [107],
            },
            "functionalstorage:linking_tool",
        ),
    ]
    for name, ingredients, cells, result_item in upgrade_cases:
        setup(ingredients)
        for item, targets in cells.items():
            # One right-click per cell: an unstackable ingredient (a bucket)
            # sits in its own inventory slot, so it is re-found for each cell.
            for target in targets:
                place(item, [str(target)])
        got = result()
        print(f"{name} upgrade ->", json.dumps(got))
        if not got:
            print("  grid:", json.dumps([s for s in slots() if 100 <= s["slot"] <= 108]))
            print("  recipe give:", json.dumps(run("command", f"recipe give @s {result_item}")))
        if not got or got.get("item") != result_item or got.get("count") != 1:
            failures.append(f"{name}: expected 1 {result_item}, got {got}")
            continue
        take_result()
        held = counts()
        if held.get(result_item, 0) != 1:
            failures.append(
                f"{name}: the crafted upgrade reached the inventory as {held.get(result_item, 0)}, not 1"
            )
        for item, _count in ingredients:
            if held.get(item, 0) != 0:
                failures.append(f"{name}: {item} was not consumed ({held.get(item, 0)} left)")

    # One 1x2 recipe (0.2.8): PCP/PPP/PCP - seven planks and two chests craft two drawers.
    setup([("minecraft:oak_planks", 7), ("minecraft:chest", 2)])
    place("minecraft:oak_planks", [str(s) for s in (100, 102, 103, 104, 105, 106, 108)])
    place("minecraft:chest", ["101", "107"])
    got = result()
    print("oak_2:", json.dumps(got))
    if not got or got.get("item") != "functionalstorage:oak_2" or got.get("count") != 2:
        failures.append(f"oak_2: expected 2 functionalstorage:oak_2, got {got}")
    else:
        take_result()
        held = counts()
        if held.get("functionalstorage:oak_2", 0) != 2:
            failures.append(f"oak_2: inventory holds {held.get('functionalstorage:oak_2', 0)}, not 2")
        if held.get("minecraft:oak_planks", 0) != 0 or held.get("minecraft:chest", 0) != 0:
            failures.append("oak_2: the ingredients were not consumed")

    # One 2x2 recipe (0.2.9): CPC/PPP/CPC — five planks and four chests craft four drawers.
    setup([("minecraft:oak_planks", 5), ("minecraft:chest", 4)])
    place("minecraft:oak_planks", [str(s) for s in (101, 103, 104, 105, 107)])
    place("minecraft:chest", ["100", "102", "106", "108"])
    got = result()
    print("oak_4:", json.dumps(got))
    if not got or got.get("item") != "functionalstorage:oak_4" or got.get("count") != 4:
        failures.append(f"oak_4: expected 4 functionalstorage:oak_4, got {got}")
    else:
        take_result()
        held = counts()
        if held.get("functionalstorage:oak_4", 0) != 4:
            failures.append(f"oak_4: inventory holds {held.get('functionalstorage:oak_4', 0)}, not 4")
        if held.get("minecraft:oak_planks", 0) != 0 or held.get("minecraft:chest", 0) != 0:
            failures.append("oak_4: the ingredients were not consumed")

    # The compacting drawer (0.2.10): SSS/PDP/SIS - five stone, two pistons, one drawer
    # (the `functionalstorage:drawer` tag) and one iron ingot.
    setup(
        [
            ("minecraft:stone", 5),
            ("minecraft:piston", 2),
            ("functionalstorage:oak_1", 1),
            ("minecraft:iron_ingot", 1),
        ]
    )
    place("minecraft:stone", ["100", "101", "102", "106", "108"])
    place("minecraft:piston", ["103", "105"])
    place("functionalstorage:oak_1", ["104"])
    place("minecraft:iron_ingot", ["107"])
    got = result()
    print("compacting_drawer:", json.dumps(got))
    if not got or got.get("item") != "functionalstorage:compacting_drawer" or got.get("count") != 1:
        failures.append(f"compacting_drawer: expected 1 functionalstorage:compacting_drawer, got {got}")
    else:
        take_result()
        held = counts()
        if held.get("functionalstorage:compacting_drawer", 0) != 1:
            failures.append(
                f"compacting_drawer: inventory holds {held.get('functionalstorage:compacting_drawer', 0)}, not 1"
            )
        for item in ("minecraft:stone", "minecraft:piston", "functionalstorage:oak_1", "minecraft:iron_ingot"):
            if held.get(item, 0) != 0:
                failures.append(f"compacting_drawer: {item} was not consumed ({held.get(item, 0)} left)")

    # The simple compacting drawer (0.2.11): the same SSS/SDP/SIS shape, one drawer out.
    setup(
        [
            ("minecraft:stone", 6),
            ("minecraft:piston", 1),
            ("functionalstorage:oak_1", 1),
            ("minecraft:iron_ingot", 1),
        ]
    )
    place("minecraft:stone", ["100", "101", "102", "103", "106", "108"])
    place("minecraft:piston", ["105"])
    place("functionalstorage:oak_1", ["104"])
    place("minecraft:iron_ingot", ["107"])
    got = result()
    print("simple_compacting_drawer:", json.dumps(got))
    if not got or got.get("item") != "functionalstorage:simple_compacting_drawer" or got.get("count") != 1:
        failures.append(f"simple_compacting_drawer: expected 1 functionalstorage:simple_compacting_drawer, got {got}")
    else:
        take_result()
        held = counts()
        if held.get("functionalstorage:simple_compacting_drawer", 0) != 1:
            failures.append(
                f"simple_compacting_drawer: inventory holds {held.get('functionalstorage:simple_compacting_drawer', 0)}, not 1"
            )
        for item in ("minecraft:stone", "minecraft:piston", "functionalstorage:oak_1", "minecraft:iron_ingot"):
            if held.get(item, 0) != 0:
                failures.append(f"simple_compacting_drawer: {item} was not consumed ({held.get(item, 0)} left)")

    # The fluid drawers (0.2.18, and the 0.2.16 fluid_1 recipe now crafted too):
    # planks around buckets - fluid_1 PPP/PCP/PPP x1, fluid_2 PCP/PPP/PCP x2,
    # fluid_4 CPC/PPP/CPC x4.
    fluid_cases = [
        ("fluid_1", ("P", "P", "P", "P", "C", "P", "P", "P", "P"), 1),
        ("fluid_2", ("P", "C", "P", "P", "P", "P", "P", "C", "P"), 2),
        ("fluid_4", ("C", "P", "C", "P", "P", "P", "C", "P", "C"), 4),
    ]
    for name, pattern, count in fluid_cases:
        planks = [str(100 + cell) for cell, kind in enumerate(pattern) if kind == "P"]
        buckets = [str(100 + cell) for cell, kind in enumerate(pattern) if kind == "C"]
        setup([("minecraft:oak_planks", len(planks)), ("minecraft:bucket", len(buckets))])
        place("minecraft:oak_planks", planks)
        place("minecraft:bucket", buckets)
        got = result()
        print(f"{name}:", json.dumps(got))
        if not got or got.get("item") != f"functionalstorage:{name}" or got.get("count") != count:
            failures.append(f"{name}: expected {count} functionalstorage:{name}, got {got}")
            continue
        take_result()
        held = counts()
        if held.get(f"functionalstorage:{name}", 0) != count:
            failures.append(
                f"{name}: inventory holds {held.get(f'functionalstorage:{name}', 0)}, not {count}"
            )
        if held.get("minecraft:oak_planks", 0) != 0 or held.get("minecraft:bucket", 0) != 0:
            failures.append(f"{name}: the ingredients were not consumed")

    # The armory cabinet (0.2.26): ICI/CDC/IBI - four stone, three drawers (the
    # `functionalstorage:drawer` tag at 101, 103 and 105), one comparator and one
    # netherite ingot (upstream's own pattern, read from its jar).
    setup(
        [
            ("minecraft:stone", 4),
            ("functionalstorage:oak_1", 3),
            ("minecraft:comparator", 1),
            ("minecraft:netherite_ingot", 1),
        ]
    )
    place("minecraft:stone", ["100", "102", "106", "108"])
    place("functionalstorage:oak_1", ["101", "103", "105"])
    place("minecraft:comparator", ["104"])
    place("minecraft:netherite_ingot", ["107"])
    got = result()
    print("armory_cabinet:", json.dumps(got))
    if not got or got.get("item") != "functionalstorage:armory_cabinet" or got.get("count") != 1:
        failures.append(f"armory_cabinet: expected 1 functionalstorage:armory_cabinet, got {got}")
    else:
        take_result()
        held = counts()
        if held.get("functionalstorage:armory_cabinet", 0) != 1:
            failures.append(
                f"armory_cabinet: inventory holds {held.get('functionalstorage:armory_cabinet', 0)}, not 1"
            )
        for item in ("minecraft:stone", "functionalstorage:oak_1", "minecraft:comparator", "minecraft:netherite_ingot"):
            if held.get(item, 0) != 0:
                failures.append(f"armory_cabinet: {item} was not consumed ({held.get(item, 0)} left)")

    # The ender drawer (0.2.27): PPP/LCL/PPP - six planks, two drawers (the
    # `functionalstorage:drawer` tag at 103 and 105) and one ender chest.
    setup(
        [
            ("minecraft:oak_planks", 6),
            ("functionalstorage:oak_1", 2),
            ("minecraft:ender_chest", 1),
        ]
    )
    place("minecraft:oak_planks", ["100", "101", "102", "106", "107", "108"])
    place("functionalstorage:oak_1", ["103", "105"])
    place("minecraft:ender_chest", ["104"])
    got = result()
    print("ender_drawer:", json.dumps(got))
    if not got or got.get("item") != "functionalstorage:ender_drawer" or got.get("count") != 1:
        failures.append(f"ender_drawer: expected 1 functionalstorage:ender_drawer, got {got}")
    else:
        take_result()
        held = counts()
        if held.get("functionalstorage:ender_drawer", 0) != 1:
            failures.append(
                f"ender_drawer: inventory holds {held.get('functionalstorage:ender_drawer', 0)}, not 1"
            )
        for item in ("minecraft:oak_planks", "functionalstorage:oak_1", "minecraft:ender_chest"):
            if held.get(item, 0) != 0:
                failures.append(f"ender_drawer: {item} was not consumed ({held.get(item, 0)} left)")

    # The framed drawers (0.2.28): iron nuggets and chests like upstream's
    # framed_1 PPP/PCP/PPP x1, framed_2 PCP/PPP/PCP x2, framed_4 CPC/PPP/CPC x4
    # (the style recipe itself is crafted by `tools/e2e.sh`).
    framed_cases = [
        ("framed_1", ("P", "P", "P", "P", "C", "P", "P", "P", "P"), 1),
        ("framed_2", ("P", "C", "P", "P", "P", "P", "P", "C", "P"), 2),
        ("framed_4", ("C", "P", "C", "P", "P", "P", "C", "P", "C"), 4),
    ]
    for name, pattern, count in framed_cases:
        nuggets = [str(100 + cell) for cell, kind in enumerate(pattern) if kind == "P"]
        chests = [str(100 + cell) for cell, kind in enumerate(pattern) if kind == "C"]
        setup([("minecraft:iron_nugget", len(nuggets)), ("minecraft:chest", len(chests))])
        place("minecraft:iron_nugget", nuggets)
        place("minecraft:chest", chests)
        got = result()
        print(f"{name}:", json.dumps(got))
        if not got or got.get("item") != f"functionalstorage:{name}" or got.get("count") != count:
            failures.append(f"{name}: expected {count} functionalstorage:{name}, got {got}")
            continue
        take_result()
        held = counts()
        if held.get(f"functionalstorage:{name}", 0) != count:
            failures.append(
                f"{name}: inventory holds {held.get(f'functionalstorage:{name}', 0)}, not {count}"
            )
        if held.get("minecraft:iron_nugget", 0) != 0 or held.get("minecraft:chest", 0) != 0:
            failures.append(f"{name}: the ingredients were not consumed")

    # The negative case: the same grid with a stick where the chest belongs crafts nothing.
    setup([("minecraft:oak_planks", 8), ("minecraft:stick", 1)])
    place("minecraft:oak_planks", [str(slot) for slot in RING])
    place("minecraft:stick", [str(CENTRE)])
    wrong = result()
    print("8 oak planks + stick ->", json.dumps(wrong))
    if wrong is not None:
        failures.append(f"a stick in the centre crafted {wrong['item']} x{wrong['count']}")

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        raise SystemExit(1)
    print(f"all {len(WOODS)} drawer recipes craft, consume their ingredients, and refuse a wrong shape; the copper, gold, diamond, redstone, void, puller, pusher and collector upgrade recipes, both compacting drawers, the armory cabinet and the ender drawer craft and consume theirs")


main()
