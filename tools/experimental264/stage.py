"""Stage a pinned, isolated 26.4 Rust engine. Never modify the shipping workspace."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

REV = '9d0612e713645c0a356d58549328d73188e1ace4'
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def stage():
    git = ['git', '-C', str(ROOT)]
    if subprocess.run(git + ['cat-file', '-e', REV + '^{commit}']).returncode:
        subprocess.run(git + ['fetch', '--no-tags', '--depth=1',
                              'https://github.com/horizon-rust/horizon.git', REV], check=True)
    cache = ROOT / '.local'
    cache.mkdir(exist_ok=True)
    dest = cache / ('engine264-' + REV[:12])
    if not dest.exists():
        with tempfile.TemporaryDirectory(dir=cache) as tmp:
            with subprocess.Popen(git + ['archive', REV], stdout=subprocess.PIPE) as stream:
                subprocess.run(['tar', '-xf', '-', '-C', tmp], stdin=stream.stdout, check=True)
                if stream.wait():
                    raise RuntimeError('Engine extraction failed')
            Path(tmp).rename(dest)
    pins = json.loads((dest / 'research-lock.json').read_text())['minecraft']
    if (pins['version'], pins['manifest_sha1']) != ('26.4', 'f28593f100192e4ff35c66734d29aad86fc7afd8'):
        raise ValueError('Wrong release in candidate')
    examples = dest / 'crates/horizon-world/examples'
    shutil.copyfile(HERE / 'starling264.rs', examples / 'starling264.rs')
    return dest


if __name__ == '__main__':
    print(stage())
