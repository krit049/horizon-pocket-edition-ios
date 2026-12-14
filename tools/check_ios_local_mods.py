"""Offline sanity checks for the iOS package mirror; never compile or run mod code."""
import hashlib
import json
import tomllib
import zipfile
from pathlib import Path

import ios_native_mods as legacy
import ios_native_sdk as sdk

ROOT = Path(__file__).resolve().parents[1]
MIRROR = ROOT / 'mods/horizon'
IOS = ROOT / 'packaging/ios'


def check():
    files = json.loads((MIRROR / 'catalog.json').read_text())
    assert len({m['file'] for m in files}) == len(files)
    for entry in files:
        path = MIRROR / entry['file']
        assert path.parent == MIRROR and path.is_file(), path
        data = path.read_bytes()
        assert len(data) == entry['size'], path
        assert hashlib.sha256(data).hexdigest() == entry['sha256'], path
        assert (ROOT / entry['source']).read_bytes() == data, path
        with zipfile.ZipFile(path) as package:
            assert package.testzip() is None, path
        route = entry['route']
        if route not in ('bundle', 'sdk'):
            continue
        name, version = entry['id'], entry['version']
        if route == 'bundle':
            entries = legacy.read_bundle(path, name)
            source = tomllib.loads(entries['horizon-mixin.toml'].decode())
            with zipfile.ZipFile(path) as package:
                manifest = json.loads(package.read('horizon-native.json'))
            assert source['compatibility']['horizon_revision'] == manifest['horizon'], name
            assert source['mod']['id'] == name and source['mod']['version'] == version, name
            assert json.loads((IOS / 'older-mods.json').read_text())['mods'][name]['version'] == version
            index = 'older-catalog.json'
        else:
            raw = sdk.package_bytes(sdk.BUNDLED_INDEX, name, version)
            assert raw == data
            plan = sdk.plan(sdk.adapt_for_ios(sdk.rebase_manifest_root(sdk.members(raw))))
            assert (plan['id'], plan['version']) == (name, version)
            assert json.loads((IOS / 'catalog-buildable.json').read_text())['mods'][name] == version
            index = 'local-sdk.json'
        projects = json.loads((IOS / 'registry' / index).read_text())['projects']
        project, = [p for p in projects if p['id'] == name]
        release = project['versions'][0]
        assert release['version'] == version
        for k in ['sha256', 'size']:
            assert release['file'][k] == entry[k], path
        print(route, name, version)
    print(len(files), 'archives verified')


if __name__ == '__main__':
    check()
