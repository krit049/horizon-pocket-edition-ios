// Hook helper: native_register_particle_providers
fn official_particular_register(providers: &mut dyn mod_api::ParticleProviders) {
    crate::game::official_particular::register_all(providers);
}
