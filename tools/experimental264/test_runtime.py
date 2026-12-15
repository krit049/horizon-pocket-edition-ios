"""Exercise the preparation gates offline; no Java, Cargo or network calls."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import runtime

sys.path.insert(0, str(runtime.ROOT / 'tools'))
import ios_prepare


class Isolation(unittest.TestCase):
    def test_publish_only_after_check(self):
        with tempfile.TemporaryDirectory() as temp:
            src = Path(temp)
            pins = {'client_sha1': hashlib.sha1(b'client').hexdigest(),
                    'server_sha1': hashlib.sha1(b'server').hexdigest()}
            (src / 'research-lock.json').write_text(json.dumps({'minecraft': pins}))
            server = src / '26.4-server.jar'
            server.write_bytes(b'server')
            (src / '26.4.jar').write_bytes(b'client')
            marker = src / '.local/starling264/verified.json'
            with patch.object(runtime, 'stage', return_value=src), patch.object(
                ios_prepare, 'download_game', return_value=server
            ), patch.object(sys, 'argv', ['runtime', 'prepare', '--java-home', temp]), patch.object(
                subprocess, 'run'
            ) as run:
                run.side_effect = [None, None, subprocess.CalledProcessError(1, 'check')]
                with self.assertRaises(subprocess.CalledProcessError):
                    runtime.main()
                self.assertFalse(marker.exists())
                run.side_effect = None
                runtime.main()
                self.assertIn('check', run.call_args.args[0])
                self.assertEqual(json.loads(marker.read_text())['revision'], runtime.REV)
                prior = marker.read_bytes()
                server.write_bytes(b'wrong')
                with self.assertRaises(ValueError):
                    runtime.main()
                self.assertEqual(marker.read_bytes(), prior)


if __name__ == '__main__':
    unittest.main()
