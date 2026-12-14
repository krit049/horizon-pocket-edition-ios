#!/usr/bin/env python3
"""Horizon PE: the Catalog's entries for the older-format mods a player may add
(packaging/ios/registry/older-catalog.json), in the registry index's own format, so the catalog
reads them as it reads the registry's (horizon-mod-package `Index::parse`, whose every rule they
keep: a name, a licence, an https source, a plain .hnmod file at an https address, its SHA-256 and
size, game 26.3).

    older_catalog.py [--github-meta FILE]

Takes the mods packaging/ios/older-mods.json lists, in its versions:
  - a mod kept in this repository (native-mods/<id>/, the Mods edition's built-in mods): its folder
    is packaged as the .hnmod its author published (a zip of horizon-native.json and mixins/<id>/),
    the same bytes every time (sorted entries, fixed dates), into packaging/ios/older-bundles/,
    from where a phone downloads it; name, author, licence, source and summary as
    docs/shared-worlds-mods.md lists them (IN_REPO below);
  - any other: its file as packaging/ios/registry/older.json lists it (its author's release), and
    its summary, licence and author from its source repository on GitHub (the API, or FILE: a
    saved answer, written with --save-github-meta).

Each entry's `api` is the one the mod's own file says (`native-1/<horizon>/<mixins>`, its
horizon-native.json's revisions): the Catalog installs a file only when what it says of itself is
what the index lists (horizon-mod-package `check_file`). A kept mod's is read from its folder;
another's from registry/older.json, where it was written from its author's file, checked by its
SHA-256 (a mod without one is refused).

Each mod's page in the Catalog says what it does, how it is used on a phone and what to know, in
plain words: its `description`, from packaging/ios/registry/older-descriptions.json (written from
each author's own README). A mod without one is refused: its page would say only its summary.

The download address of a packaged file names the branch or tag `{ref}`: the app puts its own
in (mod_builds::older_catalog), so a test build finds the files of the branch it was built from.
"""
import hashlib
import io
import json
import sys
import urllib.request
import zipfile
from pathlib import Path

# Horizon PE: the repository is the app's own (`{repo}`, which mod_builds::older_catalog fills in
# with the one the app was built from, as `{ref}`): a fork's Catalog downloads the fork's files.
REPOSITORY = '{repo}'
BUNDLES = Path('packaging/ios/older-bundles')
GAME = '26.3'
# Fixed: the same folder packs to the same bytes, so its SHA-256 holds.
STAMP = (1980, 1, 1, 0, 0, 0)

# The Mods edition's mods (docs/shared-worlds-mods.md, native-mods/README.md there): who made them.
IN_REPO = {
    'appleskin': ('AppleSkin', 'Hunger and saturation a food gives', ['sillysoufi'], 'MIT',
                  'https://github.com/soufied/AppleSkin-Horizon'),
    'armor_status': ('Armor Status', 'Armour and held items with their durability', ['CayMac'], 'MIT',
                     'https://github.com/CayMac97/armor-status'),
    'coords_hud': ('Coordinates HUD', 'Your position and facing', ['Horizon'], 'MIT',
                   'https://github.com/horizon-rust/horizon-mods'),
    'dynamiclights': ('Better Dynamic Lights', 'Held and dropped light sources light the world',
                      ['DeportedToHell'], 'MIT', 'https://github.com/DeportedToHell/MCRE-Mods'),
    'enchantmenthints': ('Enchantment Hints', 'What each enchantment does, under its name', ['d3grando'],
                         'MIT', 'https://github.com/d3grando/enchantmenthints'),
    'jade': ('Jade', 'Says what you are looking at', ['Snownee', 'Joeypc6'], 'CC BY-NC-SA 4.0',
             'https://github.com/Joeypc6/Jade-Horizon'),
    'rightharvest': ('RightClickHarvest', 'Tap a ripe crop: picked and sown again', ['Domanffe'], 'MIT',
                     'https://github.com/Domanffe/rightharvest'),
    'shulker_peek': ('ShulkerPeek', "A shulker box's contents in its tooltip", ['vstxx'], 'MIT',
                     'https://github.com/vstxx/shulkerpeek'),
    'smartf3': ('SmartF3', 'A tidier F3 debug screen', ['d3grando'], 'MIT', 'https://github.com/d3grando/smartf3'),
    'status_effect_hud': ('Status Effect HUD', 'Your effects and their time left', ['CayMac'], 'MIT',
                          'https://github.com/CayMac97/status-effect-hud'),
    'treefall': ('TreeFall', 'Cut one log and the tree falls', ['d3grando'], 'MIT',
                 'https://github.com/d3grando/treefall'),
    'waymap': ('Waymap', 'Waypoints you name and colour, in the world and on a minimap', ['Aron'], 'MIT',
               'https://github.com/Lauch2/horizon-waymap-mod'),
    'zoom': ('Zoom', 'Hold a key to zoom in', ['Horizon'], 'MIT', 'https://github.com/horizon-rust/horizon-mods'),
    # Horizon PE: the rest of native-mods/ (its README.md): built into this edition, in the Catalog
    # so a player can read what each one does.
    'biomecompass': ('BiomeCompass', 'Find the nearest biome you name', ['d3grando'], 'MIT',
                     'https://github.com/d3grando/biomecompass'),
    'connected_textures': ('ContinuityHorizon', 'Connected textures for glass, bookshelves and more',
                           ['tariksabanuz'], 'MIT', 'https://github.com/tariksabanuz/ContinuityHorizon'),
    'block_debris': ('Block Debris', 'A broken block bursts into small pieces of itself', ['Horizon PE'], 'MIT',
                     'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'day_clock': ('Day Clock', "The world's day and time of day in a corner", ['Horizon PE'], 'MIT',
                  'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'death_coords': ('Death Coordinates', 'Where you died, kept and shown until you are back', ['Horizon PE'],
                     'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'durability_notifier': ('Durability Notifier', 'Says when a tool or armour is about to break',
                            ['Horizon PE'], 'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'footsteps': ('Footsteps', 'Richer footstep sounds: heel and toe, armour, plants, water', ['Horizon PE'],
                  'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'freecam': ('Freecam', 'The camera leaves the player and flies on its own', ['Horizon PE'], 'MIT',
                'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'freelook': ('Freelook', 'Look around the player while they keep their direction', ['Horizon PE'], 'MIT',
                 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'lively_hands': ('Lively Hands', 'First-person hands that sway, bob and punch', ['Horizon PE'], 'MIT',
                     'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'light_overlay': ('Light Overlay', 'The block under the crosshair and its mob-spawn light level',
                      ['Horizon PE'], 'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'physics': ('Physics', 'Blocks shatter into pieces, items roll, structures collapse', ['Horizon PE'], 'MIT',
                'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'sound_physics': ('Sound Physics', 'Occlusion, muffling, reverb and echoes on the game sounds',
                      ['Horizon PE'], 'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'vein_miner': ('Vein Miner', 'Sneak and break an ore: the whole vein goes', ['Horizon PE'], 'MIT',
                   'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    # Horizon PE (2026-12-05): older-format mods of other authors, fixed here (native-mods/<id>):
    # Horizon Physics 0.20.10 (its cape held by the player and kept in check, tunable cloth and
    # water, collapses in single player; it tells the edition's Physics, Block Debris and
    # TreeFall each part of its work it does) and Toggle Sprint 1.0.1 (not
    # toggled on to start with, and it lets go only of the keys it held).
    'horizon_physics': ('Horizon Physics', 'PhysicsMod-style physics: crumbling blocks, ragdolls, falling trees',
                        ['tariksabanuz', 'Horizon PE'], 'MIT', 'https://github.com/tariksabanuz/PhysicsModHorizon'),
    'toggle_sprint': ('Toggle Sprint', 'Sprint and sneak without holding a key, with a status line',
                      ['CayMac', 'Horizon PE'], 'MIT', 'https://github.com/CayMac97/toggle-sprint'),
    # Horizon PE: the HNMod channel (packaging/ios/older-mods.json's `"channel": "hnmod"`): the
    # .hnmod mods made or ported for this edition, under a Catalog filter of their own.
    'liteminer': ('LiteMiner', 'Press K and mine: the vein, a tunnel, a staircase or a 3x3 goes',
                  ['bartekchomik26-dotcom', 'Horizon PE'], 'MIT',
                  'https://github.com/bartekchomik26-dotcom/Liteminer-rust'),
    'block_counter': ('Block Counter', 'The blocks you broke, this session and in all', ['Horizon PE'], 'MIT',
                      'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'low_health_alert': ('Low Health Alert', 'Red edges and a heartbeat when your health runs low',
                         ['Horizon PE'], 'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'fps_hud': ('FPS & CPS HUD', 'Frames a second, coloured by how smooth, and clicks a second',
                ['Horizon PE'], 'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    # Horizon PE (2026-12-05): ports of Modrinth mods, written anew for this edition.
    'accurate_block_placement': ('Accurate Block Placement Reborn',
                                 'Hold Use with a block: every new spot you look at gets one at once',
                                 ['Horizon PE'], 'MIT',
                                 'https://github.com/KadTheHunter/AccurateBlockPlacement-Reborn'),
    'bridgingmod_pe': ('Bridging Mod', 'Bedrock-style bridging: place blocks into the gap you look at, with a preview',
                       ['Horizon PE'], 'MIT', 'https://github.com/squeeglii/BridgingMod'),
    # Horizon PE (2026-12-05): first-person animations after Punchy! and the Actions & Stuff
    # add-on, written anew (both originals are ARR or paid: none of their files are used).
    'punchy_pe': ('Punchy PE', 'Sword combos, mining clips by tool, chewing, lantern swing and idle inspect',
                  ['Horizon PE'], 'MIT', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'auto_tool': ('Auto Tool', 'Select the most suitable tool from the hotbar.',
                  ['Horizon PE'], 'See source', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'orbital': ('Orbital', 'Orbital Laser mod for Minecraft 26.3. Already included in the Mods edition.',
                  ['Horizon PE'], 'See source', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'punchy': ('Punchy', 'First-person hand movements and camera animation.',
                  ['Horizon PE'], 'See source', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
    'wrench': ('Wrench', 'Rotate supported blocks with a stick.',
                  ['Horizon PE'], 'See source', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'),
}

# Horizon PE: a mod the registry names by its repository, by the name its README gives it.
NAMES = {'chat_animation': 'Chat Animation', 'horizon_physics': 'Horizon Physics'}

# Horizon PE: each mod's name, summary and description in Vietnamese
# (packaging/ios/registry/older-descriptions-vi.json: {id: {name, summary, description}}), shown
# while the game's language is Vietnamese (mod_builds::older_catalog); a mod without them is
# shown in English.
VIETNAMESE = Path('packaging/ios/registry/older-descriptions-vi.json')


def pack(mod):
    """native-mods/<mod> as its .hnmod's bytes."""
    root = Path('native-mods') / mod
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(p for p in root.rglob('*') if p.is_file()):
            info = zipfile.ZipInfo(path.relative_to(root).as_posix(), STAMP)
            info.external_attr = 0o100644 << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            zf.writestr(info, path.read_bytes())
    return out.getvalue()


def native_api(manifest):
    """The `api` a native mod's horizon-native.json makes it (horizon-mod-package `Manifest::api`)."""
    return f"native-1/{manifest['horizon']}/{manifest['mixins']}"


def github(source, saved):
    """(summary, licence, authors) of the repository `source` names."""
    if source in saved:
        return saved[source]
    repo = source.removeprefix('https://github.com/').strip('/')
    request = urllib.request.Request(f'https://api.github.com/repos/{repo}',
                                     headers={'User-Agent': 'horizon-pe-ci', 'Accept': 'application/vnd.github+json'})
    with urllib.request.urlopen(request, timeout=30) as response:
        data = json.load(response)
    licence = ((data.get('license') or {}).get('spdx_id') or '').replace('NOASSERTION', '')
    found = ((data.get('description') or '').strip(), licence or 'See its source', [data['owner']['login']])
    saved[source] = found
    return found


def main():
    args = sys.argv[1:]
    saved, save_to = {}, None
    if '--github-meta' in args:
        at = args.index('--github-meta')
        path = Path(args[at + 1])
        if path.is_file():
            saved = {k: tuple(v) for k, v in json.loads(path.read_text(encoding='utf-8')).items()}
        save_to = path
    listed = json.loads(Path('packaging/ios/older-mods.json').read_text(encoding='utf-8'))['mods']
    described = json.loads(Path('packaging/ios/registry/older-descriptions.json').read_text(encoding='utf-8'))
    missing = sorted(set(listed) - set(described))
    if missing:
        raise SystemExit(f'older_catalog: no description in registry/older-descriptions.json for {", ".join(missing)}')
    registry = {p['id']: p for p in json.loads(Path('packaging/ios/registry/older.json').read_text(encoding='utf-8'))['projects']}
    # Horizon PE: the `api` each file says of itself, for a mod older.json lists without one: read
    # from the file by the older-mods-meta workflow (packaging/ios/registry/older-apis.json).
    apis_file = Path('packaging/ios/registry/older-apis.json')
    apis = json.loads(apis_file.read_text(encoding='utf-8')) if apis_file.is_file() else {}
    vietnamese = json.loads(VIETNAMESE.read_text(encoding='utf-8')) if VIETNAMESE.is_file() else {}
    projects = []
    BUNDLES.mkdir(parents=True, exist_ok=True)
    local = {m['id']: m for m in json.loads(Path('mods/horizon/catalog.json').read_text())
             if m['route'] == 'bundle'}
    for mod, want in sorted(listed.items()):
        version = want['version']
        if mod in local:
            entry = local[mod]
            path = Path('mods/horizon') / entry['file']
            data = path.read_bytes()
            if entry['version'] != version or hashlib.sha256(data).hexdigest() != entry['sha256']:
                raise SystemExit(f'older_catalog: wrong local archive for {mod}')
            with zipfile.ZipFile(path) as archive:
                api = native_api(json.loads(archive.read('horizon-native.json')))
            name, summary = mod.replace('_', ' ').title(), described[mod].splitlines()[0]
            authors, licence, source = ['See source'], 'See source', 'https://github.com/vetcuongje-boop/horizon-pocket-edition-ios'
            file = dict(name=path.name, url=f'https://raw.githubusercontent.com/{REPOSITORY}/{{ref}}/{path}',
                        size=len(data), sha256=entry['sha256'])
        elif (Path('native-mods') / mod).is_dir():
            if mod not in IN_REPO:
                raise SystemExit(f'older_catalog: native-mods/{mod} has no entry in IN_REPO')
            name, summary, authors, licence, source = IN_REPO[mod]
            manifest = json.loads((Path('native-mods') / mod / 'horizon-native.json').read_text(encoding='utf-8'))
            if manifest['id'] != mod or manifest['version'] != version or manifest['game'] != GAME:
                raise SystemExit(f'older_catalog: native-mods/{mod} is not {mod} {version} for {GAME}')
            if mod == 'wrench' and 'horizon' not in manifest:
                with zipfile.ZipFile(BUNDLES / f'{mod}-{version}.hnmod') as archive:
                    manifest = json.loads(archive.read('horizon-native.json'))
            api = native_api(manifest)
            file_name = f'{mod}-{version}.hnmod'
            # Horizon PE: a version packaged before stays the bytes it was: an app already
            # installed reads this branch's file against the SHA-256 it was built with. A mod's
            # changed sources (its Vietnamese, ...) reach its builds from native-mods/ itself.
            kept = BUNDLES / file_name
            if kept.is_file():
                data = kept.read_bytes()
            else:
                data = pack(mod)
                kept.write_bytes(data)
            file = {'name': file_name,
                    'url': f'https://raw.githubusercontent.com/{REPOSITORY}/{{ref}}/{BUNDLES.as_posix()}/{file_name}',
                    'size': len(data), 'sha256': hashlib.sha256(data).hexdigest()}
        else:
            project = registry.get(mod)
            if not project:
                raise SystemExit(f'older_catalog: {mod} is in neither native-mods/ nor registry/older.json')
            entry = next((v for v in project['versions'] if v['version'] == version), None)
            if not entry:
                raise SystemExit(f'older_catalog: registry/older.json has no {mod} {version}')
            name, source, file = NAMES.get(mod, project['name']), project['source'], entry['file']
            api = entry.get('api', '') or apis.get(mod, '')
            if not api.startswith('native-1/') or entry.get('game') != GAME:
                raise SystemExit(f'older_catalog: registry/older.json gives {mod} {version} no native api for {GAME}')
            summary, licence, authors = github(source, saved) if source.startswith('https://github.com/') \
                else ('', 'See its source', [])
        project = {
            'id': mod, 'kind': 'native-mod', 'name': name,
            # Some repositories' descriptions start with stray marks (a backslash and a space).
            'summary': summary.lstrip('\\ ').strip() or name,
            'description': described[mod].strip(),
            'authors': authors, 'license': licence, 'source': source,
            # Horizon PE: what the Catalog's search finds each by, beside its words.
            'tags': ['native', 'rust'] + (['hnmod'] if want.get('channel') == 'hnmod' else []),
            'versions': [{'version': version, 'api': api, 'game': GAME, 'file': file}],
        }
        for field in ('name', 'summary', 'description'):
            text = str(vietnamese.get(mod, {}).get(field, '')).strip()
            if text:
                project[f'{field}_vi'] = text
        projects.append(project)
    # A file of a mod no longer listed, or of another version, stays: an app of an earlier
    # release downloads it from the branch it was built from (mod_builds::older_catalog), so
    # it is never taken away.
    print(json.dumps({'schema': 1, 'projects': projects}, indent=1, ensure_ascii=False))
    if save_to:
        save_to.write_text(json.dumps(saved, indent=1, sort_keys=True) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
