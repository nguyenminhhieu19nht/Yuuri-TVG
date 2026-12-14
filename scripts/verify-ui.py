"""Render the exact bundled UI in Edge, using synthetic state only."""
from pathlib import Path
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
html = (root/'ui/hub.html').read_text('utf8')
for token, file in {'DESIGN_TOKENS':'ui/design-tokens.css','STUDIO_CSS':'ui/studio.css','STUDIO_JS':'ui/studio.js','SETTINGS':'ui/settings.html','I18N':'ui/i18n.js','EN_JSON':'locales/en.json','VI_JSON':'locales/vi.json','ICONS':'ui/icons.svg'}.items():
    html = html.replace('__'+token+'__',(root/file).read_text('utf8'))
html = html.replace('__HELP_JS__',(root/'ui/help.js').read_text('utf8'))
for ext in ('js','css','html'):
    html = html.replace('__FILM_'+ext.upper()+'__',(root/f'ui/film.{ext}').read_text('utf8'))
html = html.replace('__EXTENSIONS__','*.json;*.csv;*.tsv;*.txt;*.po;*.srt;*.vtt;*.ass;*.ssa')
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel='msedge')
    page = browser.new_page(reduced_motion='reduce')
    errors = []
    page.on('pageerror',lambda e: errors.append(str(e)))
    page.set_content(html)
    assert not errors,errors
    page.evaluate('''()=>{window.fixture={event:'state',config:{language:'vi',theme:'dark',material:'fluent',source:'auto',target:'vi',mode:'inplace',engine:'windows',opacity:100,font:'Segoe UI',font_size:28,provider:'google',model:'',fallbacks:[],overlay:true,presets:{},profiles:{},regions:[],glossary:{},hotkeys:{toggle:'Alt+G'}},key_counts:{},providers:[{id:'google',name:'Google Translate (unofficial, no key)',models:['gtx']},{id:'gemini',name:'Google Gemini',models:[]}],history:[]}}''')
    page.evaluate("Object.assign(fixture.config,baseStyle,{localize_mode:'auto',interval_ms:350,sensitivity:3,debounce_ms:180,subtitle_seconds:5})")
    page.set_default_timeout(3000)
    for lang in ('vi','en','zh-CN'):
        for width in (1080,680,390):
            page.set_viewport_size({'width':width,'height':750})
            page.evaluate('''lang=>{fixture.config.language=lang;fixture.config.theme=lang==='en'?'light':'dark';fixture.config.provider='opus';fixture.config.source='en';fixture.providers[0]={id:'opus',name:'OPUS · EN → VI',models:['opus-en-vi']};receive({data:fixture})}''',lang)
            for tab in ['hub','film','studio','history','help','settings']:
                page.click(f'[data-page="{tab}"]')
                assert page.is_visible('#'+tab)
                if tab=='help':
                    assert page.locator('#helpContent .help-item').count()>=40
                    assert page.evaluate("[...all('.help-item')].every(item=>document.querySelector(item.dataset.target))")
                    if lang!='zh-CN':
                        assert page.evaluate(r"!/[\u3400-\u9fff]/.test($('helpContent').textContent)")
                assert page.evaluate('document.querySelector("main").scrollWidth<=document.querySelector("main").clientWidth+1'),(lang,width,tab)
                if tab=='hub' and width==1080 and lang!='zh-CN':
                    page.screenshot(path=root/'docs'/f'hub-{lang}.png')
            for cat in ['recognition','services','areas','words','system','display']:
                page.click(f'#categories [data-go="{cat}"]')
                assert page.is_visible('#'+cat)
                assert page.evaluate('document.querySelector("main").scrollWidth<=document.querySelector("main").clientWidth+1'),(lang,width,cat)
            page.focus('[data-config=outline_width]')
            page.keyboard.press('F1')
            assert page.is_visible('#guide-display details[open] button')
            page.click('#guide-display details[open] button')
            assert page.evaluate("document.activeElement.dataset.config==='outline_width'")
            page.click('[data-page=help]')
            page.fill('#helpSearch','steam')
            assert page.locator('#guide-files details').count()==1
            page.click('#guide-files details button')
            assert page.evaluate("document.activeElement.id==='localizeFolder'")
            page.evaluate("$('helpSearch').value=''")
    page.evaluate("fixture.config.language='vi';receive({data:fixture}); showPage('help')")
    page.fill('#helpSearch','do dam')
    assert page.is_visible('#guide-display')
    page.fill('#helpSearch','')
    page.evaluate("fixture.config.language='en';receive({data:fixture})")
    assert 'First steps' in page.inner_text('#helpContent')
    page.evaluate("window.sent=[];send=(cmd,payload)=>sent.push({cmd,...payload});showPage('settings');showCategory('display')")
    page.locator('[data-config=subtitle_color]').evaluate("n=>{n.value='#019adc';n.dispatchEvent(new Event('change'))}")
    assert page.evaluate('sent.pop().patch.subtitle_color')==0x019adc
    page.evaluate('''()=>{showPage('studio'); receive({data:{event:'scan',report:{mode:'auto',root:'MyGame',engines:['Unity'],issues:[],skipped:0,
        files:Array.from({length:32},(_,i)=>({relative:`locales/en-${i}.json`,count:i+1,preview:`<b>Sample ${i}</b>`}))}}})}''')
    assert page.locator('#fileList b').count()==0
    page.click('#pickAll')
    assert '528' in page.inner_text('#selection')
    page.click('#pickNone')
    page.click('#nextFiles')
    page.locator('#fileList input').first.check()
    page.fill('#filterFiles','Sample 11')
    page.click('#pickAll')
    assert '1 selected' in page.inner_text('#hiddenCount')
    page.click('#onlySelected')
    assert page.locator('#fileList input:checked').count()==2
    page.click('#buildPatch')
    assert '43' in page.inner_text('#question')
    page.click('#accept')
    assert page.evaluate('sent.pop()')=={'cmd':'build_patch','ids':[11,30]}
    page.evaluate("updateJob({busy:true,cancellable:false})")
    assert page.is_hidden('#cancel') and page.is_disabled('#buildPatch')
    page.evaluate("updateJob({busy:false,message:'Saved'})")
    assert page.inner_text('#fileStatus')=='Saved'
    page.evaluate('''receive({data:{event:'review',rows:[['en.json',{count:1,longer:1,unchanged:0,samples:[['<i>Bye</i>','<i>Tạm biệt</i>']]}]]}})''')
    assert '<i>Tạm biệt</i>' in page.inner_text('#review')
    assert page.locator('#review i').count()==0
    page.set_viewport_size({'width':1080,'height':850})
    for lang in ('vi','en'):
        page.evaluate('''lang=>{fixture.config.language=lang;fixture.config.theme=lang==='vi'?'dark':'light';receive({data:fixture});
            renderReview([]);$('fileStatus').hidden=true;showPage('hub');showPage('studio');
            setReport({root:'MyGame',mode:'auto',engines:['RPG Maker MV/MZ'],skipped:0,issues:[],files:[
            {relative:'www/data/Map001.json',count:14,preview:'Welcome to the village.'},
            {relative:'www/data/CommonEvents.json',count:6,preview:'Save game'}]});}''',lang)
        page.locator('#fileList input').first.check()
        page.screenshot(path=root/'docs'/f'studio-{lang}.png')
    page.evaluate("showPage('film');$('filmDemo').click()")
    for lang in ('vi','en'):
        page.evaluate("lang=>{fixture.config.language=lang;fixture.config.theme=lang==='vi'?'dark':'light';receive({data:fixture})}",lang)
        page.screenshot(path=root/'docs'/f'cinema-{lang}.png')
        page.click('#filmClear')
        page.click('#filmDemo')
    page.click('#filmClear')
    def track(name, text):
        page.set_input_files('#trackInput',{'name':name,'mimeType':'text/plain','buffer':text.encode()})
    track('demo.srt','\ufeff1\r\n00:00:00,000 --> 00:00:03,000\r\n<i>Hello</i>\r\nworld!\r\n\r\n2\r\n00:00:01,000 --> 00:00:02,000\r\nTest\r\n\r\n3\r\n00:02:01,000 --> 00:02:03,000\r\nFar away')
    page.wait_for_selector('#cueRows .line')
    page.click('#filmTranslate')
    assert page.evaluate('sent.at(-1).lines')==['Hello world!','Test']
    page.click('#filmPlay')
    assert page.is_visible('#buffering')
    page.evaluate("receive({data:{...sent.at(-1),event:'film',lines:['Xin chào','Thử'],ms:15}})")
    assert page.is_hidden('#buffering') and page.inner_text('#filmPlay')=='Ⅱ'
    page.click('#filmPlay')
    page.click('#filmNext')
    assert page.inner_text('#captionText')=='Xin chào\nThử'
    page.click('#filmNext')
    assert page.evaluate('sent.at(-1).lines')==['Far away']
    page.evaluate("window.late=sent.at(-1)")
    page.click('#filmTranslate')
    page.evaluate("receive({data:{...late,event:'film',lines:['Late']}})")
    assert page.inner_text('#captionText')=='Far away'
    page.click('#filmTranslate')
    page.evaluate("receive({data:{...sent.at(-1),event:'film',lines:['Xa'],ms:10}})")
    page.locator('#cueRows .link').last.click()
    page.fill('#cueDraft','<b>Xa lắm</b>')
    page.click('#cueApply')
    assert not page.locator('#captions b').count()
    page.click('#later')
    page.click('#filmSave')
    exported=page.evaluate('sent.at(-1).srt')
    assert '00:02:01,100 --> 00:02:03,100\r\n<b>Xa lắm</b>\r\nFar away' in exported, exported
    page.click('#filmClear')
    page.click('#accept')
    track('test.ass','[Events]\nDialogue: 0,0:00:00.00,0:00:02.40,Default,,0,0,0,,{\\i1}One, two\\Nthree!')
    page.wait_for_selector('#cueRows .line')
    assert page.inner_text('#captionText')=='One, two three!'
    page.click('#filmClear')
    track('test.vtt','WEBVTT\n\nNOTE hidden\n00:00.000 --> 00:01.500\nBad\n\n00:00.000 --> 00:01.500 align:start\nHello!')
    page.wait_for_selector('#cueRows .line')
    assert page.inner_text('#captionText')=='Hello!'
    page.click('#filmClear')
    # Synthetic HELLO WORLD on black, no audio. A seekable file, unlike MediaRecorder streams.
    page.set_input_files('#movieInput',root/'scripts/fixture.webm')
    def wait_until(condition):
        assert page.evaluate('''async()=>{const end=performance.now()+5000;
          while(performance.now()<end){if('''+condition+''')return true;await new Promise(requestAnimationFrame);}return false;}'''), (condition,errors,page.inner_text('#filmStatus'),page.evaluate("[$('movie').duration,$('movie').readyState]"))
    wait_until("$('movie').readyState>=1")
    page.click('#readBurned')
    wait_until("sent.at(-1)?.cmd==='film_crop'")
    assert page.evaluate("atob(sent.at(-1).pixels).includes('\\0') && sent.at(-1).width===640")
    page.evaluate("receive({data:{...sent.at(-1),event:'film_crop',line:'HELLO WORLD'}})")
    assert page.inner_text('#captionText')=='HELLO WORLD'
    page.click('#readBurned')
    page.click('#filmPlay')
    wait_until("$('movie').currentTime>0.1")
    page.click('#expand')
    assert page.is_hidden('header')
    page.keyboard.press('Escape')
    assert page.is_visible('header')
    assert not errors,errors
    print('Passed: 3 locales x 3 widths, 6 tabs, 6 settings categories, F1, styles, files, media playback, crop IPC, subtitle timing, seek, hold, stale replies, editing and export')
    browser.close()
