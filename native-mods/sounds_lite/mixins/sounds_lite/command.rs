// /sounds: the settings and the pack, from chat.
fn sounds_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::sounds_lite as m;
    let words: Vec<&str> = command.split_whitespace().collect();
    if !matches!(words.first().copied(), Some("sounds")) || !game.native_on(m::ID) {
        return;
    }
    *ran = true;
    for line in m::command(game, &words[1..]) {
        game.native_chat(&line);
    }
}
