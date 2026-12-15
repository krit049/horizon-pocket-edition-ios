"""Isolated candidate: smoke, prepare, play on host, or check ARM64 iOS dependencies."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from stage import REV, ROOT, stage

VERSION = '26.4'


def checked(path, expected):
    with path.open('rb') as stream:
        actual = hashlib.file_digest(stream, 'sha1').hexdigest()
    if actual != expected:
        raise ValueError(f'Wrong 26.4 input: {path}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['smoke', 'prepare', 'play', 'ios-check', 'ios-core', 'ios-client', 'audit'])
    parser.add_argument('--java-home', type=Path)
    parser.add_argument('--minecraft', type=Path, help='Separate candidate cache, never the 26.3 profile')
    parser.add_argument('--region', nargs=4, metavar=('FILE', 'X', 'Y', 'Z'))
    args = parser.parse_args()
    src = stage()
    pins = json.loads((src / 'research-lock.json').read_text())['minecraft']
    base = src / '.local/starling264'
    home = base / 'home'
    home.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, HORIZON_HOME=str(home), HORIZON_LAUNCHER_HOME=str(home),
               HORIZON_LAUNCHER_NO_SELF_UPDATE='1', XDG_DATA_HOME=str(home / 'data'),
               XDG_CONFIG_HOME=str(home / 'config'), CARGO_TARGET_DIR=str(base / 'target'))

    def cargo(root, *cmd):
        subprocess.run(['cargo', *map(str, cmd)], cwd=root, env=env, check=True)

    if args.action == 'audit':
        version = (src / 'crates/horizon-core/src/version.rs').read_text()
        for fact in ['PROTOCOL_VERSION: i32 = 778;', 'DATA_VERSION: i32 = 5136;',
                     'RESOURCE_PACK_FORMAT: (i64, i64) = (104, 0);',
                     'DATA_PACK_FORMAT: (i64, i64) = (129, 0);']:
            if fact not in version:
                raise ValueError(fact)
        print('Source pins only:', REV, pins)
        return
    if args.action in ('ios-core', 'ios-client'):
        packages = (['horizon-core', 'horizon-world', 'horizon-protocol'] if args.action == 'ios-core'
                    else ['horizon-client-render', 'horizon-client', 'horizon-game'])
        cargo(src, 'build', '--lib', '--locked', '--release', '--target', 'aarch64-apple-ios',
              '--no-default-features', '--keep-going', *[arg for p in packages for arg in ('-p', p)])
        return
    if args.action == 'ios-check':
        cargo(src, 'check', '--locked', '--target', 'aarch64-apple-ios', '--no-default-features',
              '-p', 'horizon-world', '-p', 'horizon-protocol', '-p', 'horizon-client-render')
        return
    if args.action == 'smoke':
        region = args.region or []
        if region:
            region[0] = str(Path(region[0]).resolve(strict=True))
        cargo(src, 'run', '--locked', '-p', 'horizon-world', '--example', 'starling264', '--', *region)
        return
    ready = base / 'verified.json'
    if args.action == 'play':
        state = json.loads(ready.read_text())
        resources = (base / state['directory'] / 'assembled').resolve(strict=True)
        if state['revision'] != REV or not resources.is_relative_to(base):
            raise ValueError('Prepare this engine revision first')
        cargo(src, 'build', '--release', '--locked', '-p', 'horizon-game', '--bin', 'horizon-client')
        subprocess.run([base / 'target/release/horizon-client', '--resources', resources],
                       cwd=home, env=env, check=True)
        return
    if not args.java_home:
        parser.error('prepare requires --java-home (JDK 25)')
    java = args.java_home.resolve(strict=True)
    env['JAVA_HOME'] = str(java)
    cache = (args.minecraft or base / 'minecraft').resolve()
    sys.path.insert(0, str(ROOT / 'tools'))
    import ios_prepare
    server = ios_prepare.download_game(VERSION, cache, pin_root=src)
    checked(server, pins['server_sha1'])
    checked(server.with_name('26.4.jar'), pins['client_sha1'])
    work = Path(tempfile.mkdtemp(dir=base, prefix='resources-'))
    raw, engine = work / 'reference', work / 'engine-data.zip'
    cargo(src, 'run', '--locked', '--release', '-p', 'horizon-prepare', '--', '--root', src,
          '--prepare', '--complete', '--minecraft-dir', cache, '--server-jar', server,
          '--java-home', java, '--output', raw)
    packer = ['run', '--locked', '--release', '-p', 'horizon-ios-prepare', '--']
    common = ['--version', VERSION, '--minecraft', cache]
    cargo(ROOT, *packer, 'pack', *common, '--resources', raw, '--out', engine)
    cargo(ROOT, *packer, 'check', *common, '--reference', raw, '--engine', engine,
          '--work', work / 'assembled')
    marker = work / 'verified.json'
    marker.write_text(json.dumps(dict(directory=work.name, revision=REV)))
    marker.replace(ready)
    print(engine)


if __name__ == '__main__':
    main()
