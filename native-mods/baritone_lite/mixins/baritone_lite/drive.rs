// Before the player's tick: Baritone Lite walks or mines toward its goal.
fn baritone_lite_drive(game: &mut crate::game::Game<'_>) {
    crate::game::baritone_lite::drive(game);
}
