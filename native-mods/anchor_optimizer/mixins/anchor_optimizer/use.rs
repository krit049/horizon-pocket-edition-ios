// A right click is about to be used.
fn anchor_optimizer_use(game: &mut crate::game::Game<'_>, attempt: mod_api::InteractionAttempt) {
    if matches!(attempt, mod_api::InteractionAttempt::Press) {
        crate::game::anchor_optimizer::clicked(game);
    }
}
