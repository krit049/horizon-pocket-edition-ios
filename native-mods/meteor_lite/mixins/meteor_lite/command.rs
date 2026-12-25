// /meteor opens the ClickGUI; /meteor list lists the modules; /meteor <module> switches one;
// /meteor <setting> switches a setting (ka-walls), cycles a choice (ka-rotate) or, with a number,
// sets it (fly-speed 5, ka-range 4); /meteor search <block> looks for a block by name;
// /meteor waypoint [set|clear] marks where you stand.
fn meteor_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::meteor_lite as m;
    let mut words = command.split(' ').filter(|w| !w.is_empty());
    if !game.native_on(m::ID) || !matches!(words.next(), Some("meteor" | "mt")) {
        return;
    }
    *ran = true;
    let name = words.next().unwrap_or("menu");
    if matches!(name, "menu" | "gui") {
        m::open_menu(game);
        return;
    }
    if name == "toggle" || name == "on" || name == "disable" {
        let want = match name {
            "on" => Some(true),
            "disable" => Some(false),
            _ => None,
        };
        match words.next() {
            Some(word) if m::switch(game, word, want) => {}
            _ => game.native_chat("/meteor toggle <module or setting>"),
        }
        return;
    }
    if name == "list" {
        let lines = m::labels(|key| m::read(game, key));
        game.native_chat(&format!("{}: {}", m::NAME, lines.join(", ")));
        return;
    };
    if name == "waypoint" || name == "wp" {
        match words.next() {
            Some("clear") => {
                m::clear_waypoint(game);
                game.native_chat("Waypoint cleared");
            }
            Some("set") | None => {
                if let Some(p) = game.native_player() {
                    m::save_point(game, m::WAYPOINT_KEY, [p.x, p.y, p.z]);
                    m::write(game, "waypoint", "true");
                    game.native_chat(&format!("Waypoint set at {:.0} {:.0} {:.0}", p.x, p.y, p.z));
                }
            }
            Some(_) => game.native_chat("/meteor waypoint [set|clear]"),
        }
        return;
    }
    match name {
        "coords" => {
            if let Some(p) = game.native_player() {
                game.native_chat(&format!(
                    "XYZ: {:.1} {:.1} {:.1} ({})",
                    p.x, p.y, p.z, p.dimension
                ));
            }
            return;
        }
        "nether" => {
            if let Some(p) = game.native_player() {
                match m::other_dimension(p.dimension, p.x, p.z) {
                    Some((n, x, z)) => game.native_chat(&format!("{n}: {x:.0} {z:.0}")),
                    None => game.native_chat("No conversion in this dimension"),
                }
            }
            return;
        }
        "face" => {
            let yaw = match words.next() {
                Some("s" | "south") => Some(0.0),
                Some("w" | "west") => Some(90.0),
                Some("n" | "north") => Some(180.0),
                Some("e" | "east") => Some(-90.0),
                _ => None,
            };
            match yaw {
                Some(y) => game.yaw = y,
                None => game.native_chat("/meteor face <north|south|east|west>"),
            }
            return;
        }
        "look" => {
            match words.next() {
                Some("down") => game.pitch = 90.0,
                Some("up") => game.pitch = -90.0,
                Some("level" | "forward") => game.pitch = 0.0,
                _ => game.native_chat("/meteor look <down|up|level>"),
            }
            return;
        }
        "fullbright" => {
            game.settings.extras.fullbright = !game.settings.extras.fullbright;
            game.hold_fullbright();
            game.native_chat(if game.settings.extras.fullbright {
                "Fullbright: ON"
            } else {
                "Fullbright: OFF"
            });
            return;
        }
        "reset" | "off" => {
            for module in m::Module::ALL {
                if m::is_on(module, |k| m::read(game, k)) {
                    m::write(game, module.key(), "false");
                }
            }
            game.native_chat("Every Meteor module is off");
            return;
        }
        "preset" => {
            let list: &[m::Module] = match words.next() {
                Some("cave") => &[
                    m::Module::OreEsp,
                    m::Module::LavaEsp,
                    m::Module::Tracers,
                    m::Module::Coords,
                    m::Module::LowY,
                ],
                Some("explore") => &[
                    m::Module::SpecialEsp,
                    m::Module::PortalEsp,
                    m::Module::SpawnerEsp,
                    m::Module::Waypoint,
                    m::Module::DeathPoint,
                    m::Module::Direction,
                    m::Module::Coords,
                    m::Module::NetherCoords,
                ],
                Some("travel") => &[
                    m::Module::Fly,
                    m::Module::Speed,
                    m::Module::NoFall,
                    m::Module::SpeedHud,
                    m::Module::Coords,
                    m::Module::Direction,
                ],
                Some("loot") => &[
                    m::Module::ChestEsp,
                    m::Module::TreasureEsp,
                    m::Module::SpawnerEsp,
                    m::Module::DungeonEsp,
                    m::Module::Tracers,
                ],
                _ => {
                    game.native_chat("/meteor preset <cave|explore|travel|loot>");
                    return;
                }
            };
            for module in list {
                m::write(game, module.key(), "true");
            }
            game.native_chat("Preset on. /meteor reset turns everything off.");
            return;
        }
        _ => {}
    }
    if name == "search" {
        if let Some(word) = words.next() {
            m::write(game, m::SEARCH_KEY, &word.to_ascii_lowercase());
            m::write(game, "search", "true");
            game.native_chat(&format!("Search: {word}"));
            return;
        }
    }
    if name == "speed" && words.clone().next().is_none() {
        let on = !m::is_on(m::Module::Speed, |k| m::read(game, k));
        m::write(game, m::Module::Speed.key(), m::stored(on));
        game.native_chat(if on { "Speed: ON" } else { "Speed: OFF" });
        return;
    }
    if let Some((key, lo, hi)) = m::number_key(name) {
        match words.next().and_then(|w| m::parse_number(w, lo, hi)) {
            Some(n) => {
                m::write(game, key, &n.to_string());
                game.native_chat(&format!("{key}: {n}"));
            }
            None => game.native_chat(&format!("/meteor {key} <{lo} to {hi}>")),
        }
        return;
    }
    // A setting of its own: `/mt ka-walls`, `/mt ka-rotate`, `/mt search-block glass`.
    if m::Module::parse(name).is_none() {
        if let Some(setting) = m::setting_by_key(name).filter(|s| matches!(s.kind, m::Kind::Text)) {
            let value: Vec<&str> = words.collect();
            if value.is_empty() {
                game.native_chat(&format!("{}: {}", setting.label, m::read(game, setting.key).unwrap_or_default()));
            } else {
                m::write(game, setting.key, &value.join(" ").to_ascii_lowercase());
                game.native_chat(&format!("{}: {}", setting.label, value.join(" ")));
            }
            return;
        }
        if m::switch(game, name, None) {
            return;
        }
    }
    let Some(module) = m::Module::parse(name) else {
        game.native_chat(&format!("Unknown module '{name}'. /meteor list shows them."));
        return;
    };
    let on = !m::is_on(module, |key| m::read(game, key));
    m::write(game, module.key(), m::stored(on));
    game.native_chat(&format!("{}: {}", module.label(), if on { "ON" } else { "OFF" }));
}
