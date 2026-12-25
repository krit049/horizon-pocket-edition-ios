# Barrel Roll 1.0.0 for Horizon PE

A clean-room reimplementation, for Horizon's native mod system, of the flight
feel made popular by [Do a Barrel Roll](https://codeberg.org/enjarai/do-a-barrel-roll)
(enjarai, **GPL-3.0**). No line of the original Java was read or copied: the
behaviour — banked elytra turns and a roll dodge — was reimplemented from its
public description against Horizon's own camera hooks (`native_camera_shake`,
`native_input_key`), which is an independent work.

Honest scope note: Horizon bounds every camera-shake axis at 10 degrees
(the engine's own `SHAKE_MAX_DEGREES`, like vanilla's distortion cap), so a
full 360-degree roll of the view is impossible for a mod here. This port
therefore delivers the mod's real flight feel within that cap: banked turns
while gliding, and a roll dodge that leans hard, dips the nose and swings
side to side.
