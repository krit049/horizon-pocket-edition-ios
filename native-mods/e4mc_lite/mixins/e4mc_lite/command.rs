// /e4mc: the domain, the state and the switches, from chat.
fn e4mc_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::e4mc_lite as m;
    let words: Vec<&str> = command.split_whitespace().collect();
    if !matches!(words.first().copied(), Some("e4mc")) || !game.native_on(m::ID) {
        return;
    }
    *ran = true;
    for line in m::command(&words[1..]) {
        game.native_chat(&line);
    }
}
