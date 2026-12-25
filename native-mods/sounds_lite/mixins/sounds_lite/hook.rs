// Every sound the client is about to play: the replacement table beside the engine
// decides, before the engine's own checks run.
fn sounds_lite_play(sound: &mut Option<SoundPlay>) {
    crate::native_sounds_lite::play(sound);
}
