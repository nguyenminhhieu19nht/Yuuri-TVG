"""Isolated release smoke. --google also translates a single synthetic line online."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json, shutil, subprocess, sys

root = Path(__file__).resolve().parents[1]
with TemporaryDirectory() as folder:
    temp = Path(folder)
    exe = shutil.copy2(root/'target/release/YuuriTVG.exe', temp)
    subprocess.run([exe,'--smoke'],check=True,timeout=25)
    source = temp/'source.srt'
    result = temp/'translated.srt'
    line = 'Welcome to the village.'
    translation = 'Chào mừng đến với ngôi làng.'
    original = '1\r\n00:00:01,000 --> 00:00:03,500\r\n'+line+'\r\n'
    source.write_bytes(original.encode())
    settings = temp/'config'
    settings.mkdir()
    cfg = {'provider':'google'} if '--google' in sys.argv else {'provider':'ollama','glossary':{line:translation}}
    if '--opus' in sys.argv:
        cfg = {'provider':'opus','source':'en','target':'vi'}
        shutil.copytree(root/'dist/engine',temp/'engine')
        smoke=subprocess.run([exe,'--smoke-film'],capture_output=True,timeout=75)
        assert smoke.returncode==0,smoke.stderr
        print('WebView2 video -> crop -> Windows OCR -> OPUS -> SRT passed')
    (settings/'config.json').write_text(json.dumps(cfg), encoding='utf8')
    reply=subprocess.run([exe,'--portable','--translate-file',source,result],capture_output=True,timeout=60)
    assert reply.returncode==0,reply.stderr
    assert source.read_bytes()==original.encode()
    content=result.read_bytes().decode('utf8')
    actual=content.splitlines()[2]
    assert actual and actual!=line and content==original.replace(line,actual)
    if '--opus' in sys.argv:
        assert 'làng' in actual and '▁' not in actual
    elif '--google' not in sys.argv:
        assert actual==translation
    print('WebView2 and SRT passed:',ascii(actual))
    if '--bench' in sys.argv and '--opus' in sys.argv:
        result=subprocess.run([exe,'--bench-film'],capture_output=True,timeout=120)
        assert result.returncode==0,result.stderr
        print(result.stdout.decode())
