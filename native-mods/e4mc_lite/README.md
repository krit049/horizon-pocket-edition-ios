# e4mc Lite

A clean-room port of [e4mc](https://github.com/vgskye/e4mc-minecraft-architectury)
(MIT, vgskye + contributors) as a Horizon native mod: **open a world to LAN and it
becomes reachable from the internet** — friends join `<domain>:25565` from the
Multiplayer screen's Direct Connection, with no shared network, no port forwarding
and no account. Works with vanilla Minecraft 26.3 clients and other Horizon players
alike. Offline-name hosts run in offline mode, so offline accounts play together.

## How it works on Horizon

Vanilla e4mc hooks Minecraft's Netty pipeline. Horizon's LAN is its own Rust
integrated server (`Open to LAN` in the pause menu's world options), so the port is
shaped differently:

- **The relay client** (`third_party/e4mc-client`, a workspace crate) speaks the
  e4mc relay protocol: one QUIC connection (ALPN `quiclime`, rustls + ring) to the
  relay the broker picks, a JSON control stream asking for a domain, and every
  guest arriving as a fresh bidirectional stream that is poured into
  `127.0.0.1:<LAN port>` — the world's own LAN server, unchanged.
- **The native mod** (`mixins/e4mc_lite`) follows the world's LAN port each tick:
  when a world opens to LAN it starts the session; when the world closes it stops
  it. The domain lands in the chat. `/e4mc` shows it again, `/e4mc stop` stops
  sharing, and the Options > Mods page carries the switches.

Guests need nothing installed: the relay answers the status ping and forwards the
game exactly like a normal server would.

## Install (iOS)

Ship the crate and the bundle with the IPA build (see `HUONG-DAN.md`): the zip
adds `third_party/e4mc-client`, one dependency line for `horizon-client`, the
workspace member, the refreshed `Cargo.lock`, and `native-mods/e4mc_lite` (its id
joins the `ios.yml` mods list). The mod appears in Options > Mods as **e4mc Lite**.

## Commands

| Command | What it does |
| --- | --- |
| `/e4mc` | the domain friends join at, and the session's state |
| `/e4mc stop` | stop sharing (the LAN world stays open) |
| `/e4mc on` / `off` | share automatically whenever the world opens to LAN |
| `/e4mc broker` | pick the relay through the broker, or the fixed relay |
| `/e4mc status` | the settings' state |

Settings (Options > Mods > e4mc Lite): auto-share on Open to LAN (on by default),
relay choice through the broker (on by default). `HORIZON_E4MC_RELAY=host:port`
pins a relay; `HORIZON_E4MC_BROKER` replaces the broker URL.

## Notes

- The relay sees the guests' and the host's IP addresses and the encrypted game's
  bytes; it cannot read the world. This is e4mc's own design, unchanged.
- A domain lives as long as the share does: closing the world or `/e4mc stop`
  ends it. Sharing again makes a new domain.
- The broker (`broker.e4mc.link`) and the relays (`*.e4mc.link`) are e4mc's public
  services, as on Java Edition.
- Not affiliated with vgskye or the e4mc project; the protocol use follows the
  MIT-licensed client's behavior. No Java code was copied.

## Files

- `mixins/e4mc_lite/runtime.rs` — the mod's side in the game (session follow, chat, settings)
- `mixins/e4mc_lite/{tick,command,list,settings,click}.rs` — the five hooks
- `horizon-mixin.toml` — the injection manifest (source form; the build's
  `native_mod_adapt.py` points the old hook names at Starling's `native_compat`)
- `horizon-native.json` — the bundle's manifest
