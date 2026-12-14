"""Exercise the unpacked extension against a synthetic tab only, with the installed host."""
from pathlib import Path
from time import monotonic
import sys
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
ext = root / 'browser'
extension_id = 'ophchffimhhpbgkkaohdnmlkmcgdjcil'
url = 'https://yuuri.test/'
fixture = '''<!doctype html><meta charset=utf-8>
<style>body{margin:0}p{position:absolute;left:100px;top:100px;margin:0;font:40px/80px Arial}</style>
<p>Welcome to the village.</p><video muted></video>
<script>
const v = document.querySelector('video');
fetch('/film.webm').then(r=>r.blob()).then(b=>v.src=URL.createObjectURL(b));
const track = v.addTextTrack('subtitles','English','en');
track.addCue(new VTTCue(0,.65,'Welcome to the village.'));
track.addCue(new VTTCue(.65,10,'Thank you.'));
track.mode = 'showing';
</script>'''


def test(ctx):
    page = ctx.pages[0]
    page.route(url, lambda r: r.fulfill(content_type='text/html',body=fixture))
    page.route(url+'film.webm', lambda r: r.fulfill(content_type='video/webm', path=root/'scripts/fixture.webm'))
    page.goto(url)
    page.wait_for_function('v.readyState >= 2')
    browser = ctx.browser.new_browser_cdp_session()
    doc = ctx.new_cdp_session(page)
    tabs = browser.send('Target.getTargets', {'filter':[{'type':'tab'}]})['targetInfos']
    tab = next(t for t in tabs if t['url'] == url)
    browser.send('Extensions.triggerAction', {'id':extension_id,'targetId':tab['targetId']})
    # Open the same popup in a tab to use Playwright locators and inspect its layout.
    popup_url = f'chrome-extension://{extension_id}/popup.html'

    def popup():
        ui = ctx.new_page()
        ui.goto(popup_url)
        ui.wait_for_selector('#status.ok',timeout=7000)
        assert ui.locator('#region').is_enabled()
        return ui

    def choose(ui, mode):
        page.bring_to_front()
        assert page.url == url
        ui.evaluate('id=>document.getElementById(id).click()',mode)
        if not ui.is_closed():
            ui.wait_for_event('close',timeout=5000)

    def caption(phrase):
        deadline = monotonic()+18
        while monotonic() < deadline:
            tree = doc.send('Accessibility.getFullAXTree')['nodes']
            text = [n['name']['value'] for n in tree if n['role']['value']=='StaticText']
            if any(phrase in line.lower() for line in text):
                return
            page.wait_for_timeout(120)
        raise AssertionError(ascii(text))

    ui = popup()
    for lang in ['zh-CN','en','vi']:
        ui.select_option('#lang',lang)
        assert ui.evaluate('document.body.scrollWidth===360 && document.body.offsetHeight<=600')
        if '--screenshots' in sys.argv and lang != 'zh-CN':
            ui.locator('body').screenshot(path=root/f'docs/browser-{lang}.png')
    page.evaluate("getSelection().selectAllChildren(document.querySelector('p'))")
    choose(ui,'selection')
    caption('làng')
    page.keyboard.press('Escape')
    page.wait_for_selector('[popover]',state='detached')
    print('Selection -> OPUS passed')
    choose(popup(),'film')
    caption('làng')
    assert page.evaluate("track.mode === 'hidden'")
    page.evaluate('v.currentTime=.85')
    page.wait_for_function('!v.seeking && v.currentTime > .65',timeout=4000)
    caption('cảm ơn')
    choose(popup(),'stop')
    page.wait_for_function("track.mode === 'showing'")
    print('TextTrack -> OPUS, seek, stop and restore passed')
    page.evaluate('getSelection().removeAllRanges();v.style.display="none"')
    choose(popup(),'region')
    caption('kéo quanh')
    page.mouse.move(75,85)
    page.mouse.down()
    page.mouse.move(640,195,steps=5)
    page.mouse.up()
    caption('làng')
    page.evaluate("document.querySelector('p').textContent='Thank you.'")
    caption('cảm ơn')
    page.keyboard.press('Escape')
    page.wait_for_selector('[popover]',state='detached')
    print('Region -> Windows OCR -> OPUS, live updates and Esc passed')


with sync_playwright() as p:
    ctx = p.chromium.launch_persistent_context('',channel='msedge' if '--edge' in sys.argv else 'chromium',
        headless=False, viewport={'width':1050,'height':740},args=[f'--disable-extensions-except={ext}',
        f'--load-extension={ext}','--enable-unsafe-extension-debugging'])
    try:
        test(ctx)
    finally:
        ctx.close()
