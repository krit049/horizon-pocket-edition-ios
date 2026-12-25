// Once a tick, before the tick's own uses: the pack's first write, then the extras —
// screens, chat, the hotbar. The runtime tracks the game whether it is on or not, so
// re-enabling it never replays stale transitions.
fn sounds_lite_tick(game: &mut crate::game::Game<'_>) {
    crate::game::sounds_lite::tick(game);
}
