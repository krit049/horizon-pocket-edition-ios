// /baritone goto | mine | stop | status
fn baritone_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::baritone_lite as b;
    let mut words = command.split(' ').filter(|w| !w.is_empty());
    if !game.native_on(b::ID) || !matches!(words.next(), Some("baritone" | "bt")) {
        return;
    }
    *ran = true;
    let args: Vec<&str> = words.collect();
    b::command(game, &args);
}
