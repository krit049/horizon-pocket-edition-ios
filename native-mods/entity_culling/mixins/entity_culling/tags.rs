// A name tag about to draw: the mod hides it when the entity stands
// behind blocks (the engine's own occlusion answer).
fn entity_culling_tags(
    game: &crate::game::Game<'_>,
    entity_id: u32,
    kind: &str,
    vanilla_visible: bool,
    visible: &mut bool,
    text: &mut Option<String>,
) {
    crate::game::names::official_entity_culling::tags(
        game,
        entity_id,
        kind,
        vanilla_visible,
        visible,
        text,
    );
}
