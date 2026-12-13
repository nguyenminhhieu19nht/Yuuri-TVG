"""Render the exact bundled UI in Edge, using synthetic state only."""
from pathlib import Path
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
html = (root/'ui/hub.html').read_text('utf8')
for token, file in {'DESIGN_TOKENS':'ui/design-tokens.css','STUDIO_CSS':'ui/studio.css','STUDIO_JS':'ui/studio.js','SETTINGS':'ui/settings.html','I18N':'ui/i18n.js','EN_JSON':'locales/en.json','VI_JSON':'locales/vi.json','ICONS':'ui/icons.svg'}.items():
    html = html.replace('__'+token+'__',(root/file).read_text('utf8'))
html = html.replace('__EXTENSIONS__','*.json;*.csv;*.tsv;*.txt;*.srt;*.vtt;*.ass;*.ssa')
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel='msedge')
    page = browser.new_page(reduced_motion='reduce')
    errors = []
    page.on('pageerror',lambda e: errors.append(str(e)))
    page.set_content(html)
    assert not errors,errors
    page.evaluate('''()=>{window.fixture={event:'state',config:{language:'vi',theme:'dark',material:'fluent',source:'auto',target:'vi',mode:'inplace',engine:'windows',opacity:100,font:'Segoe UI',font_size:28,provider:'google',model:'',fallbacks:[],overlay:true,presets:{},profiles:{},regions:[],glossary:{},hotkeys:{toggle:'Alt+G'}},key_counts:{},providers:[{id:'google',name:'Google Translate (unofficial, no key)',models:['gtx']},{id:'gemini',name:'Google Gemini',models:[]}],history:[]}}''')
    page.set_default_timeout(3000)
    for lang in ('vi','en','zh-CN'):
        for width in (1080,680,390):
            page.set_viewport_size({'width':width,'height':750})
            page.evaluate('''lang=>{fixture.config.language=lang;fixture.config.theme=lang==='en'?'light':'dark';fixture.config.provider='opus';fixture.config.source='en';fixture.providers[0]={id:'opus',name:'OPUS · EN → VI',models:['opus-en-vi']};receive({data:fixture})}''',lang)
            for tab in ['hub','studio','history','settings']:
                page.click(f'[data-page="{tab}"]')
                assert page.is_visible('#'+tab)
                assert page.evaluate('document.querySelector("main").scrollWidth<=document.querySelector("main").clientWidth+1'),(lang,width,tab)
                if tab=='hub' and width==1080 and lang!='zh-CN':
                    page.screenshot(path=root/'docs'/f'hub-{lang}.png')
            for cat in ['recognition','services','areas','words','system','display']:
                page.click(f'#categories [data-go="{cat}"]')
                assert page.is_visible('#'+cat)
    assert not errors,errors
    print('Passed: 3 locales x 3 widths, 4 tabs and 6 settings categories')
    browser.close()
