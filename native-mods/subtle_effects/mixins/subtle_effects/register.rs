fn subtle_effects_register(providers: &mut dyn mod_api::ParticleProviders) {
    crate::game::official_subtle_effects::register_all(providers);
}
