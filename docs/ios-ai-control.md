# iOS AI Control

This document describes the iOS AI Control feature implemented on the
`arena/f988282a-horizon-pocket-edition-ios` branch.

## What it is

AI Control lets a player on iOS control the running game through the existing
Horizon control command bridge. It supports:

- A **Settings page** (`Options -> Horizon -> AI Control`) for provider config.
- An **in-game floating AI button/panel** for sending a natural-language goal or
  a raw JSON command plan, with live status/log and a large STOP button.

The feature uses the existing Horizon control command vocabulary and the
existing in-process command bridge (`horizon_client::control::bridge_command`).
It does **not** add a new command protocol.

## Command vocabulary (unchanged)

Allowed commands:

- `state`
- `move` (direction `forward|back|left|right|up|down`, `seconds`, optional `sprint`/`jump`)
- `look` (`yaw`, `pitch`, optional `smooth`)
- `break` (`x y z`, optional `timeout`)
- `place` (`x y z`, optional `item`, optional `sneak`, optional `timeout`)
- `use-item` (optional `hand`, optional `hold`, optional `sneak`)
- `chat` (`text`)
- `release`
- `stop`

This is the same subset/vocabulary used by the existing Horizon control path.
AI JSON is adapted to this vocabulary; the vocabulary is not replaced.

## JSON plan schema

The model is asked to return JSON (preferably through a provider tool call):

```json
{
  "commands": [
    { "command": "move", "args": { "direction": "forward", "seconds": 1.0 } },
    { "command": "look", "args": { "yaw": 90, "pitch": 0 } }
  ],
  "done": false,
  "note": "optional short status"
}
```

Accepted shapes:

- Full object: `{ "commands": [...], "done": false }`
- Single command object: `{ "command": "state", "args": {} }`
- Array: `[{ "command": "state", "args": {} }]`

If a provider does not return tool calls, the runtime also tries to extract a
JSON object/array from the text response.

## Settings (Options -> Horizon -> AI Control)

The Rust-rendered Options page includes:

- **Endpoint** (API base URL)
- **Model**
- **API format selector**: OpenAI compatible / Anthropic Messages
- **API key** (Keychain-backed)
  - Paste from the system clipboard into the field
  - Apply (save to Keychain)
  - Reveal (show local value in the field)
  - Clear (remove from Keychain)
- Runtime activity is appended to `ai_control.log` in the app's private data directory (bounded to 256 KiB); it is no longer printed as a long list at the bottom of this page.
- **Max steps** (clamped)
- **Timeout seconds** (clamped)
- **System prompt** (optional override)
- **Extra headers** (`Header-Name: value` per line)
- **Screenshot toggle** (default OFF)
- **Test Connection** (runs off the render/game thread and reports actual errors)
- **Status/log** area

### Persistence and secrets

- Settings are saved to `ai_control_settings.json` under the Horizon private
  data directory.
- The API key is **not** serialized into settings JSON.
- The API key is stored in iOS Keychain (service
  `dev.playhorizon.horizon-pe.ai-control`, account `api-key`).
- The UI shows a masked key status; reveal is explicit.

### HTTP warning

The settings page shows a warning when the endpoint is `http://` and not a local
loopback host. Use HTTPS for non-local endpoints.

## In-game panel

On iOS, while in-game a floating **AI** button is shown near the top-right.
Tapping it opens a small panel with:

- Goal text input (natural language)
- Raw JSON input
- Start (goal)
- Run JSON
- Large STOP
- Settings shortcut
- Live status and bounded log

The panel is collapsible and can be closed.

## Runtime behavior

- Provider/network work runs on background worker threads (`std::thread`), not
  on the game/render thread.
- The worker posts Horizon control lines through the existing in-process control
  bridge (`bridge_command`) so commands execute on the normal game/control path.
- The worker keeps a bounded in-memory log and bounded message history. Log lines are also appended to `ai_control.log` in the app's private data directory, with the file capped at 256 KiB; the AI Control settings page no longer renders a long log dump.
- Stop/cancel sets a cancellation flag and the worker exits cooperatively.
- A best-effort `release` is attempted when a goal finishes/cancels/stops.
- Lifecycle hooks stop/clear AI control on app suspend, exit, and panic.

## Safety/limits

- Max steps and timeout are clamped.
- Command count per plan is limited.
- Only the existing allowed command subset is accepted.
- Unknown commands / invalid args are rejected before execution.
- Provider response body size is capped.
- Extra header count/size is limited; sensitive auth headers are rejected as
  "extra headers" (use the API key field instead).
- Screenshot sending is **off by default**.

## Screenshot support status

The settings model includes a screenshot toggle (default off). This change does
not yet implement end-to-end screenshot capture/downscale/base64 attachment in
the AI worker request path. The toggle is present for configuration/future
completion, but screenshot attachment should be considered **unfinished**.

## End-to-end status (honest)

Implemented in code (this workspace/branch state):

- In-process AI control bridge (`control.rs` / runtime wiring) is present.
- iOS AI worker module (`crates/horizon-ios-game/src/ai_control.rs`) with:
  - settings validation/normalization
  - command parsing/validation/command-line rendering
  - OpenAI-compatible and Anthropic Messages request/response handling
  - Keychain load/save/delete hook functions
  - disk settings load/save
  - async test-connection thread
  - background goal/JSON worker threads
  - bounded log/status
  - stop/cancel and lifecycle handlers
- Options UI AI Control page (Rust-rendered) with settings fields, save/test,
  key apply/reveal/clear, HTTP warning, status/log.
- In-game floating AI button + collapsible panel (goal/JSON/start/stop/settings/log).
- App lifecycle wiring for AI control stop/clear.
- Pure-logic/UI-state tests added in `horizon-ios-game` and
  `horizon-client-render`.

Not verified / unfinished:

- **No local compile/tests were run in this environment** (`cargo` is not
  installed here). CI is required to confirm compilation.
- End-to-end on-device behavior (iOS keyboard focus in panel/options, Keychain
  prompt/entitlements behavior, real provider calls, command bridge execution in
  live gameplay) is not verified from this environment.
- Screenshot capture + downscale + JPEG/base64 + provider image attachment is
  not implemented end-to-end (toggle exists, default off).
- The in-game panel is intentionally minimal; it does not provide rich chat
  history, multi-line editor, or advanced command preview UI.

## CI workflow

`.github/workflows/ios-ai-control.yml` is included on this branch to run on
push/PR for the current branch. It performs fmt/clippy/tests and iOS device/sim
build checks on macOS (best effort, subject to repo runner permissions and
macOS/iOS toolchain availability).

If GitHub Actions permissions or runners block execution, check the Actions tab
for the real run logs and fix from the reported errors.
