#!/usr/bin/env python3
"""Horizon PE: packaging/ios/older-mods.json, the older-format mods a player's build may take and
how each is built, written from a native-route-play run's results.

    older_mods_list.py REGISTRY RESULTS... [--full ID...] > packaging/ios/older-mods.json

REGISTRY is packaging/ios/registry/older.json (each mod's version and file; a mod kept in this
repository, native-mods/<id>/, has its version in its horizon-native.json); RESULTS the run's
results.txt files (tools/older_mod_try.sh: one line a mod). A mod is `fast` (the 5-minute build:
the game compiled once per release, the mod's patched functions after) when its line says it
built and played clean; a mod named after --full takes the whole-game build (its own full-build
check passed instead). A mod the owner left out is never listed, whatever its line says.
"""
import datetime
import json
import re
import sys
from pathlib import Path

ENGINE = 'starling-0.9.0'

# Left out by the owner (2026-11-29/30), whatever a run says: not built for players, not shown.
LEFT_OUT = {
    'serverify': 'not needed',
}
# Horizon PE (2026-12-05, the owner of this fork): toggle_sprint, eatinganimation, fence_perch,
# chat_animation, horizon_physics and mod_menu are listed again (full builds: native-mods-check
# compiled each on this engine), and so are biomecompass and connected_textures with the rest of
# native-mods/ (packaging/ios/older-mods.json).

# Horizon PE (2026-12-05): the Catalog's HNMod channel, the .hnmod mods made or ported for this
# edition (`"channel": "hnmod"`, the app's HNMod filter: mod_builds::Older::hnmod).
HNMOD = {'liteminer', 'block_counter', 'low_health_alert', 'fps_hud', 'accurate_block_placement', 'bridgingmod_pe',
         'punchy_pe', 'lively_hands'}


def results(paths):
    """{mod: its result line} of the runs' results files."""
    lines = {}
    for path in paths:
        for line in Path(path).read_text(encoding='utf-8', errors='replace').splitlines():
            if m := re.match(r'^([a-z0-9_]+): (.*)$', line):
                lines[m.group(1)] = m.group(2)
    return lines


def passed(line):
    """Whether a result line says the mod built and played clean."""
    return line.startswith('built in ') and '; played clean' in line


def main():
    args = sys.argv[1:]
    full = []
    if '--full' in args:
        at = args.index('--full')
        full, args = args[at + 1:], args[:at]
    if len(args) < 2:
        raise SystemExit(__doc__)
    registry = {p['id']: p for p in json.loads(Path(args[0]).read_text(encoding='utf-8'))['projects']}
    lines = results(args[1:])
    mods = {}
    for mod in sorted(set(lines) | set(full)):
        if mod in LEFT_OUT:
            continue
        route = 'full' if mod in full else ('fast' if passed(lines.get(mod, '')) else None)
        if route is None:
            print(f'older_mods_list: {mod} left out: {lines.get(mod, "no result")[:160]}', file=sys.stderr)
            continue
        project = registry.get(mod)
        kept = Path('native-mods') / mod / 'horizon-native.json'
        if kept.is_file():
            # In this repository: its folder is the bundle (tools/ios_native_mods.py takes it first).
            mods[mod] = {'version': json.loads(kept.read_text(encoding='utf-8'))['version'],
                         'sha256': 'native-mods', 'route': route}
            if mod in HNMOD:
                mods[mod]['channel'] = 'hnmod'
        elif project and project.get('versions'):
            version = project['versions'][0]
            mods[mod] = {'version': version['version'], 'sha256': version['file']['sha256'], 'route': route}
        else:
            raise SystemExit(f'older_mods_list: {mod} is neither in {args[0]} nor in native-mods/')
    out = {'engine': ENGINE, 'checked': datetime.date.today().isoformat(), 'mods': mods}
    print(json.dumps(out, indent=1, sort_keys=True))
    print(f'older_mods_list: {sum(m["route"] == "fast" for m in mods.values())} fast, '
          f'{sum(m["route"] == "full" for m in mods.values())} full', file=sys.stderr)


if __name__ == '__main__':
    main()
