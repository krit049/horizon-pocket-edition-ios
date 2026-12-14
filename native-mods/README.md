# The native mods in this folder

`wrench` is Starling's own example. `sound_physics`, `block_debris`, `physics`, `orbital`,
`freecam`, `freelook`, `vein_miner`, `footsteps`, `death_coords`, `durability_notifier`,
`day_clock`, `light_overlay` and `auto_tool` are this fork's own
(below). `liteminer` is
bartekchomik26-dotcom's LiteMiner 1.0.0 for Horizon
(https://github.com/bartekchomik26-dotcom/Liteminer-rust, a port of iamkaf's Liteminer), ported to
this fork (below). `block_counter`, `low_health_alert`, `fps_hud`, `accurate_block_placement`,
`bridgingmod_pe`, `punchy_pe` and `lively_hands` are this fork's mods of the
Catalog's HNMod channel (below): not in every build, a player installs them and presses Build.
The other fifteen are the mods Horizon PE: Shared Worlds + Mods
is built with (`docs/shared-worlds-mods.md`): each folder is its author's bundle for Minecraft 26.3
as published in Horizon's mod registry (https://horizon-rust.github.io/horizon-mods), unpacked.
`tools/ios_native_mods.py` builds a mod id from its folder here before it asks the registry, so the
edition is built from exactly these sources.

| Folder | Mod, version | Author | Licence | Source |
| --- | --- | --- | --- | --- |
| `appleskin` | AppleSkin 0.1.3 | sillysoufi | MIT | https://github.com/soufied/AppleSkin-Horizon |
| `armor_status` | Armor Status 1.0.0 | CayMac | MIT | https://github.com/CayMac97/armor-status |
| `biomecompass` | BiomeCompass 0.2.2 | d3grando | MIT | https://github.com/d3grando/biomecompass |
| `connected_textures` | ContinuityHorizon 0.1.7 | tariksabanuz | MIT | https://github.com/tariksabanuz/ContinuityHorizon |
| `coords_hud` | Coordinates HUD 2.0.0 | Horizon | MIT | https://github.com/horizon-rust/horizon-mods/tree/main/native/coords-hud |
| `dynamiclights` | Better Dynamic Lights 1.0.3 | DeportedToHell | MIT (its `LICENSE`) | https://github.com/DeportedToHell/MCRE-Mods |
| `enchantmenthints` | Enchantment Hints 0.1.0 | d3grando | MIT | https://github.com/d3grando/enchantmenthints |
| `jade` | Jade 26.3.8 | Snownee; Horizon port by Joeypc6 | CC BY-NC-SA 4.0 | https://github.com/Joeypc6/Jade-Horizon |
| `rightharvest` | RightClickHarvest 0.1.1 | Domanffe | MIT | https://github.com/Domanffe/rightharvest |
| `shulker_peek` | ShulkerPeek 0.1.0 | vstxx | MIT | https://github.com/vstxx/shulkerpeek |
| `smartf3` | SmartF3 0.1.0 | d3grando | MIT | https://github.com/d3grando/smartf3 |
| `status_effect_hud` | Status Effect HUD 1.0.0 | CayMac | MIT | https://github.com/CayMac97/status-effect-hud |
| `treefall` | TreeFall 0.3.0 | d3grando | MIT | https://github.com/d3grando/treefall |
| `waymap` | Waymap 0.2.1 | Aron; screen model after Nirokx's horizon-waypoints (its `NOTICE.md`) | MIT | https://github.com/Lauch2/horizon-waymap-mod |
| `zoom` | Zoom 2.0.0 | Horizon | MIT | https://github.com/horizon-rust/horizon-mods/tree/main/native/zoom |

## This fork's own

| Folder | Mod, version | What it does | Licence |
| --- | --- | --- | --- |
| `sound_physics` | Sound Physics 1.1.0 | Real occlusion, low-pass and reverb on the game's sounds, measured against the world each frame: sounds behind blocks are quieter and muffled by what they are made of (wool absorbs, stone stops, glass barely does), caves and stone rooms ring, under water everything is dull. A distant echo: rays all around find far walls, cliffs and hillsides, which become a panned multi-tap delay (the time sound takes there and back), fed back between facing walls. It mixes through a copy of the mixer (`audio::mix_with`) with the effects added while it is on. Inspired by Sound Physics Remastered (henkelmax, sonicether); written anew, no code shared | MIT |
| `block_debris` | Block Debris 1.0.1 | A broken block bursts into small solid pieces of itself (its own model, lit where each is) that fly, tumble, fall, bounce off the ground and settle before they fade; drawn only, nothing in the world changes (1.0.1: it steps aside only while Horizon Physics' Crumbling blocks are on) | MIT |
| `physics` | Physics 1.1.1 | A port of the Physics Mod's destructible, dynamic world: broken blocks shatter into falling pieces that pile up, water lifts and pushes them with buoyancy and currents, dropped items roll and bounce on landing, and structures collapse when their support is removed (1.1.0: what a broken block held up and that no longer reaches natural ground is taken out of the world as if broken, in bursts of pieces; 1.0.0 drew pieces over sand and dirt and left the blocks). It respects its switch in Options > Mods, and steps aside for each part Horizon Physics does itself (1.1.1: pieces, collapses and items each on their own, `horizon_client::mod_presence`; 1.1.0 stood aside for all of it whenever Horizon Physics was on) | MIT |
| `orbital` | Orbital Laser 0.5.20 | Port of Stink-O's Orbital Laser (`https://github.com/Stink-O/orbital-laser`, its `LICENSE` and `NOTICE`): fifteen orbital strikes, the Uplink radial wheel, Metal-safe WGSL post-processing and world-warp passes, touch controls (`UPLINK`, hold-to-designate, `CLOSE`, software keyboard), LAN/single-player terrain edits, and optional 84 MB sound pack download | MIT |

| `freecam` | Freecam 1.0.0 | The camera leaves the player and flies on its own (`camera_view`, `turn_player`, the movement keys taken for it); the Freecam key (U) or a touch button bound to it, wheel for speed, Ctrl to fly faster. After umbx-dot's horizon-freecam (MIT); written anew | MIT |
| `freelook` | Freelook 1.0.0 | Hold Left Alt (or toggle) to look around the player while they keep their direction; the view eases back when let go | MIT |
| `vein_miner` | Vein Miner 1.0.0 | Sneak and break an ore: the touching blocks of it (deepslate too) are broken as the player breaks them, through the game's own player break (tool wear, drops, experience), when the held tool is right for them; a block limit, always-on, any-block veins and tool protection can be set | MIT |
| `footsteps` | Footsteps 1.0.0 | Layers over the player's own steps, in the spirit of Presence Footsteps: a heel and a toe, armour that clinks by its material, plants that rustle, wading and wet feet, a thud on landing | MIT |
| `lively_hands` | Lively Hands 1.0.1 | HNMod Catalog only, not built in. The first-person hands sway and bob with the steps, lean in when sprinting, sink when sneaking, float on a jump, dip on landing, trail a quick turn, punch with each swing and breathe when still (spring physics on the hands' view space, `HandSway::to_world`); stable substeps keep the spring bounded after slow mobile frames. In the spirit of Punchy! and living-hands | MIT |
| `death_coords` | Death Coordinates 1.0.0 | On dying, where it happened is kept for that world, told in the chat and shown in a corner (any of four) with the distance and compass direction, hidden again once the player is back there; in the spirit of Death Coordinates and Death Finder | MIT |
| `durability_notifier` | Durability Notifier 1.0.0 | The held tools and the armour are watched: wearing down past a share (5 to 25%) and again when about to break, a line in the action bar and a sound say so; in the spirit of Durability Notifier and Durability Ping | MIT |
| `day_clock` | Day Clock 1.0.0 | The world's day number and time of day (as a clock reads it; only the day outside the Overworld) in a corner, 24- or 12-hour, with the real time if wanted; in the spirit of Day Counter and Better Clock | MIT |
| `block_counter` | Block Counter 1.0.0 | HNMod channel. The blocks the player broke, this session and in all (kept in its settings), in a corner; each count can be reset from its page | MIT |
| `low_health_alert` | Low Health Alert 1.0.0 | HNMod channel. At 2 to 6 hearts or less the screen's edges pulse red (faster the lower), and on the drop a line in the action bar and a heartbeat say so; quiet in creative and spectator | MIT |
| `fps_hud` | FPS & CPS HUD 1.0.0 | HNMod channel. Frames a second in a corner, green, yellow or red by how smooth, with the 1% low and slowest frame and clicks a second if wanted | MIT |
| `light_overlay` | Light Overlay 1.0.0 | The light level of the block the crosshair is on, in a corner: red where a mob could spawn (light at or under the spawn threshold, 0 to 15 from its page), yellow one above it, green safe; the Light Overlay key (F7 by default) or the page's button hides it. In the spirit of the Light Overlay mod (an F7-style survival helper); written anew, no code taken | MIT |
| `auto_tool` | Auto Tool 1.0.0 | As the attack goes down on a block, the hotbar switches to the stack that breaks it fastest among those that may harvest it, judged by the game's own tool rules (`mining_speed`, `correct_for_drops`); the action bar names what was picked, the Auto Tool key (G by default) pauses it. In the spirit of the Auto Tool helper mods; written anew, no code taken | MIT |
| `accurate_block_placement` | Accurate Block Placement Reborn 1.0.0 | HNMod channel. A held Use with a block places at once on every new spot the view comes to and adds nothing while the view stays (before `remote_handle_input`, the held Use's timer); building backwards a block a step; only in the player's own worlds unless asked. After Accurate Block Placement: Reborn (Clayborn, Flourick, schwar, KadTheHunter; MIT); written anew | MIT |
| `bridgingmod_pe` | Bridging Mod 1.0.0 | HNMod channel. Bedrock-style reach-around bridging: with the crosshair out past a block's edge, Use places against that block's side in the gap looked into (`remote_use` HEAD, the hit given to the game's own use), with a see-through outline; on the client, so on any server. After squeeglii's Bridging Mod (MIT); written anew. Replaces the registry's server-side `bridgingmod` 0.2.2, which waited for an air click this edition never sends with a block in hand | MIT |
| `punchy_pe` | Punchy PE 1.0.1 | HNMod channel. First-person clips after Punchy!: a three-hit sword combo and a critical clip, mining start/loop/end by tool, chewing, a placing reach, an item-switch dip, swinging lanterns and torches and an idle inspect (the pose put on `HandSway::to_world`'s return, as Lively Hands does); each part has a switch and there is a Strength, with spring integration stable after slow mobile frames | MIT |

### Animation compatibility

Punchy PE and Lively Hands add view-space transforms to Horizon's existing hand/item draw; they do not change the camera, hit tests or world physics. Their spring simulations now clamp invalid frame deltas and substep up to 120 Hz, so a shader or physics frame that stalls will not launch the hand pose. The normal renderer still submits the items, so shader packs remain on the regular rendering path; individual third-party shader combinations have not all been certified. When two animation mods affect the same action, use **Options > Mods** to turn off the overlapping section or reduce its Strength. Resource packs stay as resource-pack data and are not compiled as Rust mods.

## Other authors' older-format mods, fixed here

`horizon_physics` (tariksabanuz's Horizon Physics 0.20.7, https://github.com/tariksabanuz/PhysicsModHorizon,
tag v4.8) and `toggle_sprint` (CayMac's Toggle Sprint 1.0.0, https://github.com/CayMac97/toggle-sprint)
are Catalog mods a player installs (`packaging/ios/older-mods.json`), kept here with fixes, each
marked "Horizon PE" in its source, so a build takes them from these folders:

- Horizon Physics 0.20.8: the cloth cape is held by the player's own place this frame, not by last
  frame's camera (the camera moves between frames, most in third person, and the cloth took each
  move for the player's and flapped wildly). It tells the edition's mods it is at work
  (`horizon_client::mod_presence`): Physics and Block Debris leave it the blocks, collapses and
  items, and TreeFall leaves it the trees while its Collapse is on, so a cut tree tips over.
- Horizon Physics 0.20.9: collapses and falling trees work in single player (its server thread
  brings them down and hands the fall to the window: the window never breaks a block itself, so
  they never came); the cape is held in check (damped, kept up with the player, never swung past
  Cape Max Swing or further than it is long) and Cloth Settings tune its stiffness, damping, wind
  push, swing and weight; pieces in water float or sink by how much of them is under the surface,
  with drag that grows with speed (Liquid Settings: Water Buoyancy, Water Thickness).
- Horizon Physics 0.20.10: it tells each part of its work on its own (`mod_presence`: crumbling
  blocks, item physics, collapse and its Collapse Limit), so the edition's mods step aside only for
  what it really does (0.20.9's one "at work" made Physics and Block Debris stand aside even with
  its Crumbling blocks or Item physics off, and then nobody did it).
- Horizon Physics 0.20.11: a mob killed in the world becomes its ragdoll again. The world's mobs are
  drawn through `render_skinned` (on the GPU) or `render_with_hidden` (players, armour, modded or
  glowing mobs), never through `render_with`, the only one 0.20.10 hooked (the inventory's
  preview's): a dying mob was never captured and only its vanilla death fell over. Both take the
  same hook now (`mob_skinned.rs`, `mob_hidden.rs`), the red hurt tint and the knock away from the
  player kept on the pieces.
- TreeFall 0.3.1: it leaves a tree to Horizon Physics' collapse only when that collapse is on and
  the tree is within its Collapse Limit; a bigger tree (which the collapse would leave standing)
  TreeFall fells itself (0.3.0 left every tree to it while its Collapse was on).
- Toggle Sprint 1.0.1: sprinting is not toggled on to start with (kept under a new key,
  `sprint_toggle_on`, so 1.0.0's saved `true` is not read back), and it lets go only of the sneak
  and sprint keys it held itself (1.0.0 took them out of the game's keys every frame, undoing the
  touch controls' sneak and sprint).

## The HNMod channel

The Catalog's Mods shelf has a filter of its own, **HNMod** (beside All, Native, Older and
Content), for the `.hnmod` mods made or ported for this edition: `liteminer` (also in every build),
`block_counter`, `low_health_alert`, `fps_hud`, `accurate_block_placement`, `bridgingmod_pe`,
`punchy_pe` and `lively_hands`. Each is an older-format entry
(`packaging/ios/older-mods.json`, `"channel": "hnmod"`) whose bundle is kept in
`packaging/ios/older-bundles/` and listed in `packaging/ios/registry/older-catalog.json` (tag
`hnmod`, written by `tools/older_catalog.py`): Install it there, then Build at the top of the Mods
page, and the build service compiles it into the app from its folder here.

Each has a page in **Options > Mods** (on/off and its settings) and can be turned off there. The
keys of Freecam and Freelook are listed on their pages and can be bound to a touch button.

## Changed here

None of the fifteen is quite as its author released it any more, nor is `wrench`: Horizon PE says
each one's row in Options > Mods, its keys and its settings buttons in Vietnamese while the game's
language is Vietnamese (`vi_vn`), and leaves its English as it was otherwise (its tests read that).
The Vietnamese is a `vi.rs` beside the mod's sources (a table of its texts, used by its `list` and
`settings` helpers); Better Dynamic Lights has it in its own `runtime.rs` (`t`, set from `glue.rs`),
so its settings screen is Vietnamese too, and Jade has a `data/lang/vi_vn.json` beside the jar's
languages. A text the table lacks stays English. Nine of them have more changes, below. Every
change is marked "Horizon PE" in the source it is in.

| Mod | Change |
| --- | --- |
| Coordinates HUD | The box's height on the screen is a setting (`y`): the settings page's Height and Move buttons, and `/coords y <number>` or `/coords y auto`. It starts 58 from the top (the mod's own: the corner) |
| Armor Status | A Size setting (50% to 150%), starting at 80%; it starts left of the hotbar without its box (the mod's own: bottom right, with it) |
| Zoom | The starting zoom is 6x (the mod's own: 4x) |
| Waymap | The list panel on the HUD starts off (the mod's own: on). A tap on a text field of the waypoint editor brings a phone's keyboard up (`native_mod_screen_typing`, this edition's), and the first letter typed is no longer dropped when it is the key that opened the screen. Each world has its own waypoints (`native_world_key`: a world of this device by its folder, a shared world by its id): the mod's own kept one list for every world of the device |
| SmartF3 | It hooks the debug screen's own step of the HUD (`draw_debug_overlay`) and draws its screen there. The mod's own replaced the whole HUD with a copy of the game's, which left out the touch controls, so F3 took every button off a phone's screen |
| Enchantment Hints | The hints are added in the item tooltip's hook point (`native_tooltip`) instead of `stations::Game::stack_tooltip`, so every tooltip has them, the one under the pointer too |
| TreeFall | Largest tree starts at 2048 logs (the mod's own: 256) |
| Status Effect HUD | It starts bottom left (the mod's own: top right) |
| Jade | The overlay starts at the left of the screen, in its upper part (Jade's own: the centre, the top). On the 0.9.0 engine: it reads the block looked at, block entities and unopened loot through helpers of its own (the engine's were renamed or reshaped), `/jade` is not hooked on a server's console (the engine and a phone have none), its rule is read at `server_started`, and a mod machine's energy and fluid tank lines are left out (a cauldron's content is still shown) |
| LiteMiner | Ported to this fork from bartekchomik26-dotcom's LiteMiner 1.0.0 for Horizon: the key is K (its own: `` ` ``, grave) and toggles by default (its own: held), so a touch button bound to K turns it on and off; Scroll Up / Scroll Down (the touch buttons, as the mouse wheel) turn the shape while it is on; the selection's outline is drawn with the fork's custom world geometry (`native_submit_custom_geometry`; the fork has no world primitives hook); a tool used on a block is Starling's old hook (`native_use_item_on_old`); and a vein's drops and experience come together through the level's drop path (`GameLevel::block_drop_item`, `drop_resources_now`) as well as `pop_resource` / `spawn_orbs`. Its LICENSE and NOTICE.md are kept beside its sources |

Jade is licensed CC BY-NC-SA 4.0 (https://creativecommons.org/licenses/by-nc-sa/4.0/): it is
shared here, changed as said above, under that same licence, and not for commercial use. The MIT
mods are shared under the MIT licence, which their sources name:

> Permission is hereby granted, free of charge, to any person obtaining a copy of this software
> and associated documentation files (the "Software"), to deal in the Software without
> restriction, including without limitation the rights to use, copy, modify, merge, publish,
> distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
> Software is furnished to do so, subject to the following conditions: The above copyright notice
> and this permission notice shall be included in all copies or substantial portions of the
> Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
> INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
> PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR
> ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
> ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

Copyright in each mod is its author's, as named above.
