//! The Jetsam guard (Performance graphics): iOS ends an app whose memory headroom runs
//! out, with no crash of its own, so while the guard is on the game sheds quality a notch at
//! a time as the headroom sinks (the chat says what went) instead of being ended. The memory
//! warnings shed too. Where no platform says the headroom (everywhere but iOS), the guard
//! rests: there is nothing to watch.
use crate::graphics::RamBudget;
use crate::settings::Settings;

/// Headroom floors in bytes for the shed levels 1, 2 and 3, by RAM budget: below a floor the
/// guard sheds another notch. Small devices run out sooner, so theirs sit higher.
pub fn floors(budget: RamBudget) -> [u64; 3] {
    const MIB: u64 = 1 << 20;
    match budget.resolved() {
        RamBudget::Low => [500 * MIB, 350 * MIB, 200 * MIB],
        RamBudget::Standard | RamBudget::Auto => [400 * MIB, 250 * MIB, 150 * MIB],
        RamBudget::High => [350 * MIB, 200 * MIB, 120 * MIB],
    }
}

/// What the guard remembers between ticks: the shed level it reached and when it last shed.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    pub level: u8,
    pub last_step: Option<std::time::Instant>,
}

/// The shed level `headroom` calls for: 0 is plenty, 3 is nearly out.
pub fn level_for(headroom: u64, floors: [u64; 3]) -> u8 {
    if headroom < floors[2] {
        3
    } else if headroom < floors[1] {
        2
    } else if headroom < floors[0] {
        1
    } else {
        0
    }
}

/// Sheds one notch: the resolution first (cheap, instant), then the view distance (a reload,
/// and real memory), then the particles and the clouds. The caller applies the settings
/// afterwards (`apply_settings`); the preset no longer describes them, so it reads Custom.
/// Returns what went, for the chat; None when there is nothing left to shed.
pub fn shed_step(s: &mut Settings) -> Option<String> {
    let g = &mut s.horizon;
    g.preset = crate::graphics::Preset::Custom;
    if g.resolution_scale > 75 {
        g.resolution_scale = 75;
        g.dynamic_resolution = true;
        return Some("resolution 75%".to_owned());
    }
    if s.render_distance > 6 {
        s.render_distance = (s.render_distance - 2).max(6);
        s.simulation_distance = (s.simulation_distance - 1).max(4);
        return Some(format!("view distance {}", s.render_distance));
    }
    if g.resolution_scale > 50 {
        g.resolution_scale = 50;
        return Some("resolution 50%".to_owned());
    }
    if s.render_distance > 4 {
        s.render_distance = 4;
        s.simulation_distance = s.simulation_distance.min(4);
        return Some("view distance 4".to_owned());
    }
    if s.particles != 2 || s.clouds != "false" {
        s.particles = 2;
        s.clouds = "false".to_owned();
        return Some("minimal particles, no clouds".to_owned());
    }
    None
}

/// The device's RAM, the heap and the headroom for the Memory row: "RAM 6.0 GB · heap
/// 812 MB · headroom 390 MB". What is not known is left out; None when nothing is.
pub fn memory_line() -> Option<String> {
    let mut parts = Vec::new();
    if let Some(ram) = crate::system_stats::device_ram() {
        parts.push(format!(
            "{} {:.1} GB",
            crate::lang::get("RAM"),
            ram as f64 / (1u64 << 30) as f64
        ));
    }
    if let Some(heap) = crate::system_stats::heap_now() {
        parts.push(format!(
            "{} {} MB",
            crate::lang::get("heap"),
            heap / (1 << 20)
        ));
    }
    if let Some(headroom) = crate::system_stats::available_now() {
        parts.push(format!(
            "{} {} MB",
            crate::lang::get("headroom"),
            headroom / (1 << 20)
        ));
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_rise_as_the_headroom_sinks() {
        let floors = [400, 250, 150];
        assert_eq!(level_for(500, floors), 0);
        assert_eq!(level_for(400, floors), 0);
        assert_eq!(level_for(399, floors), 1);
        assert_eq!(level_for(250, floors), 1);
        assert_eq!(level_for(249, floors), 2);
        assert_eq!(level_for(150, floors), 2);
        assert_eq!(level_for(149, floors), 3);
        assert_eq!(level_for(0, floors), 3);
    }

    #[test]
    fn shed_steps_go_from_resolution_to_distance_to_particles() {
        let mut s = Settings::default();
        s.horizon.resolution_scale = 100;
        s.render_distance = 12;
        s.simulation_distance = 8;
        assert_eq!(shed_step(&mut s).as_deref(), Some("resolution 75%"));
        assert_eq!(s.horizon.resolution_scale, 75);
        assert!(s.horizon.dynamic_resolution);
        assert_eq!(shed_step(&mut s).as_deref(), Some("view distance 10"));
        assert_eq!((s.render_distance, s.simulation_distance), (10, 7));
        assert_eq!(shed_step(&mut s).as_deref(), Some("view distance 8"));
        assert_eq!(shed_step(&mut s).as_deref(), Some("view distance 6"));
        assert_eq!(shed_step(&mut s).as_deref(), Some("resolution 50%"));
        assert_eq!(shed_step(&mut s).as_deref(), Some("view distance 4"));
        assert_eq!(
            shed_step(&mut s).as_deref(),
            Some("minimal particles, no clouds")
        );
        assert_eq!(shed_step(&mut s), None);
        assert_eq!(s.horizon.preset, crate::graphics::Preset::Custom);
    }
}
