fn flow_moves_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::flow_moves as m;
    let mut words = command.split_whitespace();
    if words.next() != Some("moves") || !game.native_on(m::ID) {
        return;
    }
    *ran = true;
    m::command(game, &words.collect::<Vec<_>>());
}
