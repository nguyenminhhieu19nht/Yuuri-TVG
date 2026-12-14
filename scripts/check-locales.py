"""Check the embedded UI's Chinese source messages and both translation catalogs."""

import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HAN = re.compile(r"[\u3400-\u9fff]")
PLACEHOLDER = re.compile(r"\{\d+\}")


class Sources(HTMLParser):
    """Mirror i18n.js capture, plus literal t() and fmt() calls."""

    def __init__(self):
        super().__init__()
        self.keys = set()
        self.skip = None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if not self.skip and (tag in ('script', 'style') or 'data-language-name' in attrs):
            self.skip = tag
        for attr in ('title', 'placeholder', 'aria-label', 'data-i18n'):
            value = attrs.get(attr)
            if value and (attr == 'data-i18n' or HAN.search(value)):
                self.keys.add(value)

    def handle_endtag(self, tag):
        if self.skip == tag:
            self.skip = None

    def handle_data(self, data):
        if self.skip == 'script':
            for _, key in re.findall(r'''\b(?:t|fmt)\(\s*(['"])(.*?)\1''', data):
                self.keys.add(key)
        elif not self.skip and HAN.search(data):
            self.keys.add(data.strip())


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f'duplicate key {key!r}')
        result[key] = value
    return result


def main():
    parser = Sources()
    for name in ('hub.html', 'settings.html', 'film.html'):
        parser.feed((ROOT / 'ui' / name).read_text(encoding='utf-8'))
    for name in ('studio.js','help.js','film.js'):
        parser.feed('<script>' + (ROOT / 'ui' / name).read_text(encoding='utf-8') + '</script>')
    parser.close()
    errors = []
    if not parser.keys:
        errors.append('No UI source messages found')
    for locale in ('en', 'vi'):
        raw = (ROOT / 'locales' / f'{locale}.json').read_text(encoding='utf-8')
        try:
            messages = json.loads(raw, object_pairs_hook=unique)
            if not isinstance(messages, dict) or '</script' in raw.lower():
                raise ValueError('expected a JSON object safe for inline script embedding')
        except ValueError as exc:
            errors.append(f'{locale}: {exc}')
            continue
        for key in sorted(parser.keys - messages.keys()):
            errors.append(f'{locale}: missing {key!r}')
        for key, value in messages.items():
            if key not in parser.keys:
                errors.append(f'{locale}: unused {key!r}')
            if not isinstance(value, str) or not value.strip() or HAN.search(value):
                errors.append(f'{locale}: untranslated {key!r}')
            elif sorted(PLACEHOLDER.findall(value)) != sorted(PLACEHOLDER.findall(key)):
                errors.append(f'{locale}: placeholder mismatch {key!r}')
    if errors:
        sys.exit('\n'.join(errors))
    print(f'{len(parser.keys)} zh-CN source messages, en and vi fully covered')


if __name__ == '__main__':
    main()
