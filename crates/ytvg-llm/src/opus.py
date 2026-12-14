"""Line-delimited JSON over private pipes. No sockets, no log files."""
import json, re, sys
from pathlib import Path

sys.path.insert(0, str(Path.cwd() / 'lib'))
import ctranslate2
import sentencepiece

model = Path('translate-en_vi-1_9')
sp = sentencepiece.SentencePieceProcessor(model_file=str(model / 'sentencepiece.model'))
translator = ctranslate2.Translator(str(model / 'model'), device='cpu', compute_type='int8', intra_threads=4)

def run(lines, fast):
    # Keep game fields outside the MT model. Bound long sequences instead of truncating them.
    pieces = [re.split(r'(⟦[0-9]+⟧)', line) for line in lines]
    segments = {}
    inputs = []
    for parts in pieces:
        for part in parts[::2]:
            text = part.strip()
            if not text or text in segments:
                continue
            start = len(inputs)
            tokens = sp.encode(text, out_type=str)
            inputs.extend(tokens[i:i+160] for i in range(0,len(tokens),160))
            segments[text] = slice(start,len(inputs))
    outputs = translator.translate_batch(inputs, beam_size=1 if fast else 2, max_batch_size=16, max_decoding_length=384, replace_unknowns=True)
    translated = [''.join(o.hypotheses[0]).replace('▁',' ').strip() for o in outputs]
    for parts in pieces:
        for i in range(0,len(parts),2):
            text = parts[i].strip()
            if text:
                parts[i] = parts[i].replace(text, ' '.join(translated[segments[text]]), 1)
    return [''.join(parts) for parts in pieces]

for payload in sys.stdin.buffer:
    print(json.dumps(run(*json.loads(payload))), flush=True)
