// The mod's settings page: one switch.
fn crystal_optimizer_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::crystal_optimizer as m;
    if mod_id != m::ID {
        return;
    }
    buttons.push(m::page(&*game));
}
