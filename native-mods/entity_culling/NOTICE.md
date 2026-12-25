# Entity Culling 1.0.0 for Horizon PE (iOS)

Turns on the game's own occlusion culling of entities and block entities
hidden behind blocks (a Horizon engine feature that ships default Off), and
hides the name tags of the entities the culling hides.

**Provenance.** Ported, for Horizon's native mod system, from Rayan-XOO's
**Entity Culling for Horizon Android** (`github.com/Rayan-XOO/horizon`,
branch `android-port`, `mods/entity-culling`, **MIT**). That mod flips the
same engine feature through the Android native-ABI options
(`ENTITY_CULLING`, `HIDE_OCCLUDED_NAME_TAGS`); this port does the same
through the iOS mixin SDK: the tick hook keeps the engine's
`entity_culling` mode on the player's choice, and the name-tag hook asks
the engine's own occlusion query (`cull_entity_camera_bounds`) per tag.

The occlusion culling itself is the game's own code (the engine's
`entity_culling` module) — the mod only turns it on and reads its answer.

The name of the mod comes from tr7zw's Java mod *Entity Culling*; no line
of that Java was read or copied here, and nothing of it is in this mod.

**License.** MIT, matching the Android port this is ported from.
