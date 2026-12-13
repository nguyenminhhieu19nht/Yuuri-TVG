"""Install the optional English to Vietnamese CPU engine next to the packaged executable."""
import hashlib, subprocess, sys, tempfile, urllib.request, zipfile
from pathlib import Path

folder = Path(__file__).resolve().parents[1]/'dist/engine'
folder.mkdir(parents=True,exist_ok=True)
if not (folder/'lib/ctranslate2').exists():
    subprocess.run([sys.executable,'-m','pip','install','--target',str(folder/'lib'),'--only-binary=:all:',
                    'ctranslate2==4.9.3','sentencepiece==0.2.3'],check=True)
if not (folder/'translate-en_vi-1_9/model/model.bin').exists():
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp)/'opus.zip'
        urllib.request.urlretrieve('https://argos-net.com/v1/translate-en_vi-1_9.argosmodel',archive)
        if hashlib.sha256(archive.read_bytes()).hexdigest()!='86957101aa4099aa9a1a7492e41987d938d3cf0fdaf4fb684c0797a9d567dd16':
            raise ValueError('Unexpected model SHA-256')
        with zipfile.ZipFile(archive) as bundle:
            bundle.extractall(folder)
worker = (folder.parents[1]/'crates/ytvg-llm/src/opus.py').read_text('utf8')
subprocess.run([sys.executable,'-I','-S','-u','-c',worker],cwd=folder,check=True,input=b'["Welcome to the village.","Start game", "Save game"]\n')
(folder/'python.txt').write_text(sys.executable, encoding='utf8')
