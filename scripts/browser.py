"""Install or unregister this checkout's Chrome/Edge Native Messaging host (current user)."""
import argparse
import base64
import hashlib
import json
import shutil
import winreg
from pathlib import Path

root = Path(__file__).resolve().parents[1]
dist = root / 'dist'
name = 'com.yuuri.tvg'
manifest = dist / (name + '.json')
exe = dist / 'YuuriBrowser.exe'
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--remove', action='store_true')
args = parser.parse_args()
if not args.remove:
    key = json.loads((root / 'browser/manifest.json').read_text('utf8'))['key']
    digest = hashlib.sha256(base64.b64decode(key)).hexdigest()[:32]
    ext_id = ''.join(chr(97 + int(c, 16)) for c in digest)
    if ext_id != 'ophchffimhhpbgkkaohdnmlkmcgdjcil':
        raise SystemExit('Unexpected extension ID')
    dist.mkdir(exist_ok=True)
    shutil.copy2(root / 'target/release' / exe.name, exe)
    manifest.write_text(json.dumps({
        'name': name, 'description': 'YuuriTVG', 'path': str(exe), 'type': 'stdio',
        'allowed_origins': [f'chrome-extension://{ext_id}/'],
    }, indent=2), encoding='utf8')

for browser in (r'Google\Chrome', r'Microsoft\Edge'):
    path = rf'Software\{browser}\NativeMessagingHosts\{name}'
    if args.remove:
        try:
            if winreg.QueryValue(winreg.HKEY_CURRENT_USER, path) == str(manifest):
                winreg.DeleteKey(winreg.HKEY_CURRENT_USER, path)
        except FileNotFoundError:
            pass
    else:
        winreg.SetValue(winreg.HKEY_CURRENT_USER, path, winreg.REG_SZ, str(manifest))

if args.remove:
    manifest.unlink(missing_ok=True)
else:
    print('Load unpacked:', root / 'browser')
