//! The app's start, and the event loop's handler: the launcher or the game, while one runs.
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// The stack every event-loop callback runs on, and how much of it must be left before one.
/// The desktop's and Android's main threads reserve 136 MiB from 0.9.0 (horizon-guest-stack, for
/// wasm mods, which iOS does not run); 64 MiB is address space only, used as far as the game goes
/// (built-in mods run on it), and the same as the integrated server's thread here.
const GAME_STACK: usize = 64 << 20;
const GAME_STACK_LEFT: usize = 8 << 20;

/// The mark that says this program is the game, kept in it as the desktop's main.rs keeps it
/// (horizon-official).
static GAME_IDENTITY: [u8; horizon_mod_package::game_identity::MARK.len()] =
    horizon_mod_package::game_identity::MARK;

/// What the desktop's mod host installs before the engine starts (horizon-mod-host's
/// `main_with`), in its order, as Starling's Android library does (android_lib.rs
/// `install_platform`): the engine's seal, the mods' instrumentation, the engine platform socket
/// (packages, registration data, parts, profiler) and the render points. Without these the game
/// stops at its first mod guard ("engine platform socket is not installed").
fn install_platform() -> Result<(), String> {
    horizon_engine_slots::install_seal(mod_points::__private::seal)
        .map_err(|error| format!("engine seal: {error}"))?;
    mod_platform::__private::initialize()
        .map_err(|error| format!("mod instrumentation is unavailable: {error}"))?;
    horizon_engine_slots::install_platform(horizon_engine_slots::Platform {
        install_packages: mod_platform::__private::install_packages,
        install_registration_data: mod_platform::__private::install_registration_data,
        install_parts: mod_platform::__private::install_parts,
        profiler_is_enabled: mod_platform::__private::profiler::is_enabled,
        profiler_start: mod_platform::__private::profiler::start,
        profiler_stop: mod_platform::__private::profiler::stop,
        profiler_summary: mod_platform::__private::profiler::summary,
        profiler_firefox_profile: mod_platform::__private::profiler::firefox_profile,
    })
    .map_err(|error| error.to_string())?;
    mod_render::render::install();
    Ok(())
}

fn on_game_stack<R>(callback: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(GAME_STACK_LEFT, GAME_STACK, callback)
}

/// The game folder (Documents) and the private one (Library/Application Support/Starling).
fn folders() -> (PathBuf, PathBuf) {
    let home = std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from);
    horizon_client::ha_launcher::runtime_folders(
        home.join("Documents"),
        home.join("Library/Application Support/Starling"),
    )
}

/// Standard error, which iOS sends nowhere a player can read, into the game folder's
/// `logs/stderr.log` (the last run's kept as `previous-stderr.log`): what a crash leaves there (a
/// panic, a native abort's message) reaches a bug report.
fn capture_stderr(home: &Path) {
    use std::os::fd::AsRawFd;
    let dir = home.join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = std::fs::rename(dir.join("stderr.log"), dir.join("previous-stderr.log"));
    if let Ok(file) = std::fs::File::create(dir.join("stderr.log")) {
        // SAFETY: both descriptors are open; dup2 points standard error at the file, which stays
        // open through it once `file` closes its own descriptor.
        unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) };
    }
}

/// The game's command line and environment, as Android's (android.rs `command_line`):
/// `--resources` in the private folder, then `horizon-args.txt` there, which may override it: one
/// argument per line, or `NAME=value` for an environment variable.
fn command_line(private: &Path) -> (Vec<String>, Vec<(String, String)>) {
    let mut args = vec![
        "--resources".to_owned(),
        private.join("resources").display().to_string(),
    ];
    let mut env = Vec::new();
    let text = std::fs::read_to_string(private.join("horizon-args.txt")).unwrap_or_default();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_once('=') {
            Some((name, value))
                if !name.is_empty()
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') =>
            {
                env.push((name.to_owned(), value.to_owned()))
            }
            _ => args.push(line.to_owned()),
        }
    }
    (args, env)
}

/// The RAM limit Starling's governor keeps the game under (ram_limit.rs: far terrain off, then a
/// lower render distance, before the game would hold more), in MiB: 85% of what iOS lets this
/// app hold, which iOS enforces by ending the app without a word. Empty when iOS doesn't say.
fn ram_limit_mb() -> String {
    // What the app holds now (its start: little), and what iOS lets it take beyond that.
    let held = 64 << 20;
    horizon_gamecontroller::available_memory()
        .filter(|&available| available > 0)
        .map_or_else(String::new, |available| {
            (((available + held) / 100 * 85) >> 20).to_string()
        })
}

pub fn main() {
    std::hint::black_box(&GAME_IDENTITY);
    let (folder, private) = folders();
    let _ = std::fs::create_dir_all(&folder);
    let _ = std::fs::create_dir_all(&private);
    // The launcher, or the game in the instance it chose: one of them a process, as Android's
    // (`ha_launcher::start`). The game phase runs in the instance's folder.
    let (home, phase) = match horizon_client::ha_launcher::start(&private, &folder) {
        horizon_client::ha_launcher::Start::Game(instance) => (instance, Phase::Game),
        horizon_client::ha_launcher::Start::Launcher => (folder.clone(), Phase::Launcher),
    };
    capture_stderr(&home);
    let (args, env) = command_line(&private);
    let ram_limit = ram_limit_mb();
    // SAFETY: no other thread of this program runs yet; the game reads these from its threads
    // afterwards.
    unsafe {
        std::env::set_var("HORIZON_HOME", &home);
        std::env::set_var("HORIZON_PRIVATE", &private);
        for (name, value) in &env {
            std::env::set_var(name, value);
        }
        // As Starling's Android app: no telemetry unless the test arguments ask, and no Discord
        // on a phone.
        for (name, value) in [
            ("HORIZON_TELEMETRY_URL", "off"),
            ("HORIZON_NO_DISCORD", "1"),
            ("HORIZON_MEMORY_LIMIT_MB", ram_limit.as_str()),
        ] {
            if std::env::var_os(name).is_none() && !value.is_empty() {
                std::env::set_var(name, value);
            }
        }
    }
    if let Err(e) = std::env::set_current_dir(&home) {
        eprintln!("Horizon: cannot enter {}: {e}", home.display());
    }
    // Before the game makes a sound: music from another app plays on beside it.
    if !horizon_gamecontroller::audio_session::play_beside_others() {
        eprintln!("Horizon: the audio session is not shared: other apps' sound will stop");
    }
    horizon_client::ios::install();
    crate::ai_control::install_ios_hook();
    horizon_protocol::install_system_srv_lookup(crate::dns::query_srv);
    horizon_client::ios::set_args(args);
    // The engine's seal, the mods' instrumentation, the friends resolver and the diagnostics
    // are the game phase's (start_game): the launcher runs without them, as Android's does.
    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(e) => {
            eprintln!("Horizon: no event loop: {e}");
            return;
        }
    };
    let mut app = App {
        home,
        folder,
        private,
        handler: None,
        parked: None,
        phase,
        started: false,
        closing: false,
        autoplay_done: false,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("Horizon: the event loop failed: {e}");
    }
}

/// What this start of the app runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Launcher,
    Game,
}

/// The event loop's handler.
struct App {
    /// The phase's home: the game folder for the launcher, the instance for the game.
    home: PathBuf,
    /// The game folder (Documents).
    folder: PathBuf,
    private: PathBuf,
    /// The launcher or game the start made, while it runs.
    handler: Option<Box<dyn ApplicationHandler>>,
    parked: Option<Box<dyn ApplicationHandler>>,
    phase: Phase,
    /// The first start happened (at the first `resumed`).
    started: bool,
    /// The launcher or game ended to hand over or start again, which takes a new process:
    /// the app closes once the notice that says so is answered.
    closing: bool,
    /// The Simulator's autoplay pressed Play already (HORIZON_LAUNCHER_AUTOPLAY).
    autoplay_done: bool,
}

impl App {
    /// The launcher's start at the first `resumed`: its own log, then the launcher it hands
    /// over to this loop.
    fn start_launcher(&mut self, event_loop: &ActiveEventLoop) {
        let (folder, private) = (self.folder.clone(), self.private.clone());
        // The launcher's log is its own, so the game's last one stays for the diagnostics.
        if self.parked.is_none() {
            horizon_client::logging::init(&private.join("launcher"), "Launcher");
        }
        log::info!(
            "Horizon: iOS, launcher over game folder {}, private files {}",
            folder.display(),
            private.display()
        );
        on_game_stack(|| {
            horizon_client::ha_launcher::run(folder);
        });
        let Some(mut launcher) = horizon_client::ios::started_launcher() else {
            log::error!("Horizon: the launcher ended before it started");
            return;
        };
        on_game_stack(|| {
            launcher.new_events(event_loop, StartCause::Init);
            launcher.resumed(event_loop);
        });
        self.handler = Some(launcher);
        horizon_gamecontroller::pocket::ui(9, Some(&self.private));
    }

    /// Starling's start, as the desktop binary's `main` makes it, up to the game it hands over.
    fn start_game(&mut self, event_loop: &ActiveEventLoop) {
        horizon_client::ha_launcher::preload::game_started();
        horizon_gamecontroller::pocket::ui(10, Some(&self.private));
        let (home, folder, private) = (
            self.home.clone(),
            self.folder.clone(),
            self.private.clone(),
        );
        // The engine's seal, the mods' instrumentation and platform socket, before anything
        // registers: once a process.
        if let Err(error) = install_platform() {
            eprintln!("Horizon: {error}");
            return;
        }
        // Play with Friends' joining side: without it no invite code joins, and the title's
        // Friends button stays off. The desktop's program registers it too (horizon-official).
        if let Err(error) = horizon_hooks::register(&horizon_friends::game::HOOKS) {
            eprintln!("Horizon: Play with Friends did not register: {error}");
        }
        // What the launcher's settings ask of the game's run, as Android's start does.
        horizon_client::ha_launcher::game_started(&folder, &home);
        // Options > Diagnostics, as Android's: the session's checkpoints, from the start.
        if let Err(error) = horizon_client::diagnostics::initialize(
            &private,
            serde_json::json!({"abi": std::env::consts::ARCH, "system": "ios"}),
        ) {
            eprintln!("Horizon: could not initialize diagnostics: {error}");
        }
        let game = on_game_stack(|| {
            horizon_client::entry::set_after_log(move || {
                log::info!(
                    "Horizon: iOS, game folder {}, private files {}, arguments {:?}",
                    home.display(),
                    private.display(),
                    horizon_client::ios::args()
                );
                // The Simulator's check of voice chat's calls into the system
                // (tools/ci/ios_simulator_smoke.sh sets this; no player's phone does).
                if std::env::var_os("HORIZON_VOICE_SELFTEST").is_some() {
                    for line in horizon_gamecontroller::voice::selftest() {
                        log::info!("Horizon voice self-test: {line}");
                    }
                }
                // Read from the app's bundle (`assets/`), as Android's from the APK.
                horizon_client::preparer::put_shader_pack(&home);
                // The saved Microsoft sign-in renews while the game loads.
                horizon_client::accounts::resume();
            });
            // The code mods are the ones this app was built with (iOS runs no code it did not
            // ship with), loaded as the desktop's mod host loads the ones beside its program.
            let (entries, slots, native) = crate::built_mods::built();
            horizon_client::entry::start(
                native,
                move |native, launch| horizon_mod_host::load_code(entries, &slots, native, launch),
                horizon_mod_host::code_runtime(),
                horizon_client::entry::prepare(),
            );
            horizon_client::ios::started_game()
        });
        let Some(mut game) = game else {
            let why = horizon_client::ios::take_failure()
                .unwrap_or_else(|| "the game ended before it started".to_owned());
            log::error!("Horizon: {why}");
            return;
        };
        // The game is on its way: the launch request is kept no longer, so a start that never
        // reaches the game falls back to the launcher instead of retrying the game. (`private`
        // moved into the start's log line above; the field holds the same folder.)
        horizon_client::ha_launcher::acknowledge_play(&self.private);
        on_game_stack(|| {
            game.new_events(event_loop, StartCause::Init);
            game.resumed(event_loop);
        });
        self.handler = Some(game);
    }

    fn resume_parked(&mut self, event_loop: &ActiveEventLoop) {
        horizon_client::ha_launcher::preload::discard();
        horizon_threads::release_free_memory();
        horizon_client::ha_launcher::clear_window();
        horizon_client::ha_launcher::acknowledge_play(&self.private);
        // Do not start the performance recorder or register engine hooks twice.
        horizon_client::ha_launcher::RETURNED.store(true, std::sync::atomic::Ordering::Release);
        self.phase = Phase::Game;
        horizon_gamecontroller::pocket::ui(10, Some(&self.private));
        self.handler = self.parked.take();
        horizon_gamecontroller::pocket::ui(8, Some(&self.private));
        if let Some(game) = self.handler.as_mut() {
            on_game_stack(|| game.resumed(event_loop));
        }
    }

    /// After each callback: a launcher or game that asked to end (Quit, the exit question),
    /// to start again, or to hand over (Play, the Launcher button) ends here, saving what
    /// it holds, as the desktop's does when its loop returns. Play starts the game in this
    /// process; returning to the same instance resumes the parked game.
    fn after_callback(&mut self, event_loop: &ActiveEventLoop) {
        // The Simulator's smoke check drives Play itself (nothing taps there): once the
        // launcher drew, press it, and the game's start is read too.
        if matches!(self.phase, Phase::Launcher)
            && !self.autoplay_done
            && self.handler.is_some()
            && std::env::var_os("HORIZON_LAUNCHER_AUTOPLAY").is_some()
            && self.launcher_drew()
        {
            self.autoplay_done = true;
            let _ = horizon_client::ha_launcher::play(false);
        }
        let exit = winit::platform::ios::take_exit_request();
        let restart = horizon_client::ios::take_restart();
        let play = horizon_client::ios::take_play_request();
        let to_launcher = matches!(self.phase, Phase::Game)
            && horizon_client::ha_launcher::launcher_next();
        if to_launcher {
            // Keep process-global hooks and the renderer alive. Only the title
            // may hand over; an open world first completes its normal save.
            horizon_client::ha_launcher::consume_launcher(&self.private);
            horizon_gamecontroller::pocket::ui(7, Some(&self.private));
            self.parked = self.handler.take();
            if let Some(game) = self.parked.as_mut() {
                on_game_stack(|| game.suspended(event_loop));
            }
            self.phase = Phase::Launcher;
            self.start_launcher(event_loop);
            if self.handler.is_none() || winit::platform::ios::take_exit_request() {
                if let Some(mut launcher) = self.handler.take() {
                    on_game_stack(|| launcher.exiting(event_loop));
                }
                self.resume_parked(event_loop);
            }
            return;
        }
        if !exit && !restart && !play {
            return;
        }
        if let Some(mut handler) = self.handler.take() {
            on_game_stack(|| {
                handler.exiting(event_loop);
                drop(handler);
            });
        }
        let name = horizon_client::APP_NAME;
        if matches!(self.phase, Phase::Game) {
            // The game ended as it meant to: its hooks hear it, the recording stops and the
            // session is marked clean.
            horizon_client::ios::game_ended();
            horizon_client::performance::stop();
            if !restart {
                horizon_client::diagnostics::finish();
            }
        }
        if play {
            // Play in the launcher: the launcher is done (dropped above), and the game starts
            // now, in this process and on this loop. None of the game's once-a-process start
            // ran yet (that is start_game's), so unlike a restart this needs no new process.
            log::info!("Horizon: Play pressed: starting the game in this process");
            horizon_client::ha_launcher::clear_window();
            horizon_threads::release_free_memory();
            let choice = horizon_client::ha_launcher::start_from_play(&self.private, &self.folder);
            let instance = match choice {
                horizon_client::ha_launcher::Start::Game(instance) => instance,
                // Play wrote the launch request just now and nothing cleared it, so the choice
                // is the game's; if it ever is not, reopening retries it.
                horizon_client::ha_launcher::Start::Launcher => {
                    self.play_reopen();
                    return;
                }
            };
            if self.parked.is_some() {
                if instance != self.home {
                    // Never repoint a running engine's workers at another save directory.
                    self.play_reopen();
                    return;
                }
                self.resume_parked(event_loop);
                return;
            }
            self.home = instance;
            // As the start did for a game start: the game's folder is the current one, and the
            // game reads it from the environment. Standard error stays the launcher's
            // (Documents/logs): one log a process, which the smoke check reads.
            //
            // SAFETY: the launcher's threads are its log writer and a finished cleanup, which
            // hold absolute paths and read no environment; the game's threads start after this.
            if let Err(error) = std::env::set_current_dir(&self.home) {
                log::warn!("Horizon: cannot enter {}: {error}", self.home.display());
            }
            if self.home != self.folder {
                unsafe { std::env::set_var("HORIZON_HOME", &self.home); }
            }
            self.phase = Phase::Game;
            self.start_game(event_loop);
            if self.handler.is_none() {
                // The game never made it: the launch request is still written (start_game
                // clears it once the game is on its way), so reopening retries the game.
                log::warn!("Horizon: the game did not start in this process: asking to reopen");
                self.play_reopen();
            }
        } else if restart {
            // The engine registers its mods and seals its tables once a process, so starting
            // again takes a new one, as Android's restart of its activity is. iOS starts no app
            // for another: the player opens it again, and the game goes on from what it left
            // for its next start (the world it was opening, game/starling/world_content.rs).
            // The next start is the game's, not the launcher's.
            horizon_client::ha_launcher::restart_into_game();
            log::info!("Horizon: the game ended to start again: asking to reopen the app");
            log::logger().flush();
            let shown = horizon_gamecontroller::notice(
                &horizon_client::lang::get_or("pocket.restart.title", "Open %s again")
                    .replace("%s", name),
                &horizon_client::lang::get_or(
                    "pocket.restart.message",
                    "Your game is saved. %s has to start again to go on, and iOS lets no app \
                     open itself: tap OK, then open %s again.",
                )
                .replace("%s", name),
                &horizon_client::lang::get_or("gui.ok", "OK"),
            );
            if !shown {
                std::process::exit(0);
            }
            self.closing = true;
        } else {
            // Quit Game: the game is over and saved, and iOS has no way for an app to ask to
            // be closed, so the process ends here. Without this the app stayed open on an
            // empty screen until it was swiped away.
            log::info!("Horizon: the game ended (Quit Game): closing the app");
            log::logger().flush();
            std::process::exit(0);
        }
    }

    /// The game could not start in this process: the notice that asks to open the app again,
    /// into the game the launch request still names.
    fn play_reopen(&mut self) {
        horizon_client::ha_launcher::restart_into_game();
        let name = horizon_client::APP_NAME;
        log::info!("Horizon: asking to reopen the app into the game");
        log::logger().flush();
        let shown = horizon_gamecontroller::notice(
            &horizon_client::lang::get_or("pocket.play.title", "Starting the game"),
            &horizon_client::lang::get_or(
                "pocket.play.message",
                "The launcher is done. %s has to start again to play, and iOS lets no app \
                 open itself: tap OK, then open %s again.",
            )
            .replace("%s", name),
            &horizon_client::lang::get_or("gui.ok", "OK"),
        );
        if !shown {
            std::process::exit(0);
        }
        self.closing = true;
    }

    /// Whether the launcher drew its first frame (its own log says so): the autoplay's cue.
    fn launcher_drew(&self) -> bool {
        std::fs::read_to_string(self.private.join("launcher/logs/latest.log"))
            .is_ok_and(|log| log.contains("Horizon: the launcher drew its first frame"))
    }

    /// `callback` with the launcher or game on its stack, then what it asked for.
    fn with_handler(
        &mut self,
        event_loop: &ActiveEventLoop,
        callback: impl FnOnce(&mut dyn ApplicationHandler),
    ) {
        if let Some(game) = self.handler.as_deref_mut() {
            on_game_stack(|| callback(game));
            self.after_callback(event_loop);
        }
    }

    /// Runs one event-loop callback with the launcher or game, catching a panic before it
    /// reaches winit's iOS scene methods (which are not wrapped in `catch_unwind`): a Rust panic
    /// crossing that Objective-C boundary aborts the process (SIGABRT), which is what crashed the
    /// app at start-up. The panic's message is already in `logs/stderr.log` (the default hook
    /// writes it); here the handler is dropped, a notice says it stopped, and the app closes.
    fn guard(
        &mut self,
        event_loop: &ActiveEventLoop,
        callback: impl FnOnce(&mut App, &ActiveEventLoop),
    ) {
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| callback(self, event_loop))) {
            self.crash(payload);
        }
    }

    /// What the app does once a callback panicked: the game is gone, so it is let go, the player
    /// is told, and the app closes (its next start opens a new process, as a restart does).
    fn crash(&mut self, payload: Box<dyn std::any::Any + Send>) {
        let message = if let Some(text) = payload.downcast_ref::<&str>() {
            (*text).to_owned()
        } else if let Some(text) = payload.downcast_ref::<String>() {
            text.clone()
        } else {
            "no message".to_owned()
        };
        log::error!("Horizon: the game panicked and cannot go on: {message}");
        log::logger().flush();
        crate::ai_control::on_app_panic();
        self.handler = None;
        let name = horizon_client::APP_NAME;
        let shown = horizon_gamecontroller::notice(
            &horizon_client::lang::get_or("pocket.crashed.title", "%s stopped").replace("%s", name),
            &horizon_client::lang::get_or(
                "pocket.crashed.message",
                "The game ran into something it cannot recover from and has to close. Your game \
                 is saved; open %s again to go on. If it keeps happening, the log in the app's \
                 Documents/logs folder says what went wrong.",
            )
            .replace("%s", name),
            &horizon_client::lang::get_or("gui.ok", "OK"),
        );
        if !shown {
            std::process::exit(0);
        }
        self.closing = true;
    }

    fn new_events_inner(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.with_handler(event_loop, |game| game.new_events(event_loop, cause));
    }

    fn resumed_inner(&mut self, event_loop: &ActiveEventLoop) {
        if !self.started {
            self.started = true;
            // A 120 Hz screen runs an app at 60 unless the app asks for more.
            if let Some(rate) = horizon_gamecontroller::request_high_frame_rate() {
                log::info!("Horizon: asked iOS for {rate} frames a second");
            }
            match self.phase {
                Phase::Game => self.start_game(event_loop),
                Phase::Launcher => self.start_launcher(event_loop),
            }
            self.after_callback(event_loop);
            return;
        }
        self.with_handler(event_loop, |game| game.resumed(event_loop));
    }

    fn user_event_inner(&mut self, event_loop: &ActiveEventLoop, event: ()) {
        self.with_handler(event_loop, |game| game.user_event(event_loop, event));
    }

    fn window_event_inner(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        event: WindowEvent,
    ) {
        self.with_handler(event_loop, |game| game.window_event(event_loop, id, event));
    }

    fn device_event_inner(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: DeviceId,
        event: DeviceEvent,
    ) {
        self.with_handler(event_loop, |game| game.device_event(event_loop, id, event));
    }

    fn about_to_wait_inner(&mut self, event_loop: &ActiveEventLoop) {
        // Files other apps handed this one ("Open in", the share sheet): into the import inbox,
        // which the game installs from.
        for file in winit::platform::ios::take_opened_files() {
            horizon_client::ios::put_in_inbox(&file.path);
        }
        if self.closing {
            // The notice was answered: the app closes, and its next start goes on.
            if !horizon_gamecontroller::presenting() {
                std::process::exit(0);
            }
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(100),
            ));
            return;
        }
        self.with_handler(event_loop, |game| game.about_to_wait(event_loop));
    }

    fn suspended_inner(&mut self, event_loop: &ActiveEventLoop) {
        crate::ai_control::on_app_suspended();
        self.with_handler(event_loop, |game| game.suspended(event_loop));
    }

    fn exiting_inner(&mut self, event_loop: &ActiveEventLoop) {
        crate::ai_control::on_app_exit();
        if let Some(mut game) = self.parked.take() {
            on_game_stack(|| game.exiting(event_loop));
        }
        if let Some(mut game) = self.handler.take() {
            on_game_stack(|| game.exiting(event_loop));
        }
    }

    fn memory_warning_inner(&mut self, event_loop: &ActiveEventLoop) {
        log::warn!("Horizon: iOS is short of memory: freeing what the game does not use");
        horizon_client::ha_launcher::preload::discard();
        horizon_threads::release_free_memory();
        if let Some(game) = self.parked.as_mut() {
            on_game_stack(|| game.memory_warning(event_loop));
        }
        self.with_handler(event_loop, |game| game.memory_warning(event_loop));
    }
}

impl ApplicationHandler for App {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.guard(event_loop, |app, event_loop| {
            app.new_events_inner(event_loop, cause)
        });
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.guard(event_loop, App::resumed_inner);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: ()) {
        self.guard(event_loop, |app, event_loop| {
            app.user_event_inner(event_loop, event)
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.guard(event_loop, |app, event_loop| {
            app.window_event_inner(event_loop, id, event)
        });
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.guard(event_loop, |app, event_loop| {
            app.device_event_inner(event_loop, id, event)
        });
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.guard(event_loop, App::about_to_wait_inner);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.guard(event_loop, App::suspended_inner);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.guard(event_loop, App::exiting_inner);
    }

    /// iOS is short of memory: the allocators give back every free page now, before iOS ends
    /// the app for what they keep.
    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.guard(event_loop, App::memory_warning_inner);
    }
}
