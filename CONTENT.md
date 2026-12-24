# Functional Storage - content inventory

The carried content of `functionalstorage.hmod` (upstream Functional Storage 1.5.8,
MIT, `Buuz135/FunctionalStorage`), as 26.3 data and assets. Everything here is
regenerated or carried from the mod's own MIT data - no file is invented.

## Blocks and items

| Id | Family | Notes |
|---|---|---|
| `functionalstorage:<wood>_1` (10 woods) | 1x1 drawer | one big slot, base 32 |
| `functionalstorage:<wood>_2` (10 woods) | 1x2 drawer | two big slots, base 16 |
| `functionalstorage:<wood>_4` (10 woods) | 2x2 drawer | four big slots, base 8 |
| `functionalstorage:compacting_drawer` | compacting drawer | one shared amount, three tier views |
| `functionalstorage:simple_compacting_drawer` | simple compacting drawer | one shared amount, two tier views |
| `functionalstorage:fluid_1` | fluid drawer | one fluid tank, 32,000 mB at the base (a bucket is 1,000 mB) |
| `functionalstorage:fluid_2` | fluid drawer | two fluid tanks, 16,000 mB each |
| `functionalstorage:fluid_4` | fluid drawer | four fluid tanks, 8,000 mB each |
| `functionalstorage:copper_upgrade` | storage upgrade | factor 8 |
| `functionalstorage:gold_upgrade` | storage upgrade | factor 16 |
| `functionalstorage:diamond_upgrade` | storage upgrade | factor 24 |
| `functionalstorage:netherite_upgrade` | storage upgrade | factor 32 |
| `functionalstorage:redstone_upgrade` | behaviour upgrade | the drawer emits its selected view's signal (slot 0) to neighbours |
| `functionalstorage:void_upgrade` | behaviour upgrade | the drawer accepts and discards the remainder past its limit (a fluid tank at its cap consumes the held fluid) |
| `functionalstorage:creative_vending_upgrade` | storage upgrade | the drawer's views are endless: the limit is the int cap and a take never lowers the amount (a fluid tank's take is put back) |
| `functionalstorage:max_storage_upgrade` | storage upgrade | the capacity factor is the int cap (`Integer.MAX_VALUE`), so the limit saturates |
| `functionalstorage:puller_upgrade` | behaviour upgrade | pulls up to 4 items per operation from the item container on the drawer's north side (in a fluid drawer, 500 mB of fluid per operation) |
| `functionalstorage:pusher_upgrade` | behaviour upgrade | pushes up to 4 items per operation from the drawer into the item container on its north side (in a fluid drawer, 500 mB of fluid per operation) |
| `functionalstorage:collector_upgrade` | behaviour upgrade | picks dropped item entities up from the block on the drawer's north side (4 per operation) |
| `functionalstorage:dripping_upgrade` | behaviour upgrade | fills the drawer's own fluid tank with 20 mB of lava every 20 ticks |
| `functionalstorage:water_generator_upgrade` | behaviour upgrade | fills the drawer's own fluid tank with 2,000 mB of water every tick |
| `functionalstorage:storage_controller` | controller | aggregates the linked drawers' view slots into its 16-entry menu; four storage-upgrade slots multiply its linking range (base 8); its fluid handler aggregates the linked fluid drawers' tanks |
| `functionalstorage:controller_extension` | controller extension | an access point: linked to a controller, it opens the same aggregation from a second block and delegates its fluid handler to it (a bucket click works the controller's tanks; no controller, no handler) |
| `functionalstorage:linking_tool` | tool | right-click a controller, then drawers or an extension, to link them |
| `functionalstorage:armory_cabinet` | armory cabinet | 8x4 window of one-item slots, certified gear only (the pin's menu cap; upstream defaults to 4096 slots behind the window) |
| `functionalstorage:ender_drawer` | ender drawer | one shared store by frequency, four times a 1x1 drawer's capacity; the linking tool sets frequencies |
| `functionalstorage:framed_1` | framed drawer | the 1x1 drawer with a style (the framed recipe sets it) |
| `functionalstorage:framed_2` | framed drawer | the 1x2 drawer with a style |
| `functionalstorage:framed_4` | framed drawer | the 2x2 drawer with a style |

Woods: oak, spruce, birch, jungle, acacia, dark_oak, crimson, warped, mangrove, cherry.

## Data

- `data/functionalstorage/horizon/block/*.json` - one block declaration per drawer
  (the barrel template for every drawer; hardness, sounds).
- `data/functionalstorage/horizon/item/*.json` - the ten upgrade items
  (`minecraft:iron_ingot` template).
- `data/functionalstorage/horizon/menu/{drawer,drawer2,drawer4,compacting,simple_compacting}.json` -
  the menus (views + upgrade slots; result slots = the views);
  `menu/fluid_drawer.json` - the fluid drawer's four upgrade slots, no item views;
  `menu/ender.json` - the ender drawer's one shared view;
  `menu/controller.json` - the controller's 16 entry slots (take-only) and four
  storage-upgrade slots; `menu/controller_extension.json` - the extension's 16
  entry slots, all take-only.
- `data/functionalstorage/horizon/creative_tab/functional_storage.json` - the tab.
- `data/functionalstorage/loot_table/blocks/*.json` - one drop-self table per block.
- `data/functionalstorage/recipe/*.json` - the drawers' and upgrades' crafting
  recipes; `recipe/compacting/*.json` - the six `custom_compacting` recipes
  (ice, packed_ice, glowstone, amethyst, quartz, melon); `recipe/framed.json` -
  the framed style recipe (`functionalstorage:framed_recipe`, a crafting kind
  the port registers).
- `data/functionalstorage/tags/item/drawer.json` - the drawer tag the upgrade
  recipes use.
- `data/minecraft/tags/block/mineable/{axe,pickaxe}.json` - the vanilla mineable tags.
- `data/functionalstorage/license/{license,notice}.txt` - the upstream MIT text and
  notice that travel with the package.

## Assets

- `assets/functionalstorage/blockstates/*.json` - `facing` x `open` variants.
- `assets/functionalstorage/models/{block,item}/*.json` - the drawer models and
  their item models.
- `assets/functionalstorage/textures/{block,item}/*.png` - the upstream MIT
  textures for the carried families.
- `assets/functionalstorage/items/*.json` - the item model links of the upgrades.
- `assets/functionalstorage/lang/en_us.json` - the carried names.

## Not carried (the slice boundary)

The framed fluid variants, the configuration tool,
the obsidian upgrade, and the framed compacting
variants. The carried fluid drawer keeps the jar's four
fluid textures (side, front, top, inner), and the ender drawer the jar's two
ender textures, and reuses the flattened 1x1 model (the
upstream composite loader does not exist at 26.3). See `notes.md` for the
per-family status.
