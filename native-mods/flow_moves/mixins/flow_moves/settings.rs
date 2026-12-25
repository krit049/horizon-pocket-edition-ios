// The mod's settings page: camera and motion.
fn flow_moves_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::flow_moves as m;
    if mod_id == m::ID {
        m::menu(game, buttons);
    }
}
