let busy=false;
const fields='provider model source target context glossary mode font font_size opacity interval_ms debounce_ms sensitivity vertical subtitle_seconds'.split(' ');
function profileOf(settings) {
  return Object.fromEntries(fields.filter(k=>Object.hasOwn(settings,k)).map(k=>[k,settings[k]]));
}
$('formats').textContent='__EXTENSIONS__'.replaceAll('*.','').replaceAll(';',' · ').toUpperCase();
$('saveProfile').onclick=()=>{
  const name=$('profile').value.trim();
  if(!name) return $('profile').focus();
  const apply=()=>{save({profiles:{...config.profiles,[name]:profileOf(config)}});$('profile').value='';};
  if(Object.hasOwn(config.profiles,name)) ask(fmt('替换预设“{0}”？',name),t('此操作无法撤销。'),apply);
  else apply();
};
$('themeToggle').onclick=()=>save({theme:config.theme==='light'?'dark':'light'});
for(const button of all('[data-engine]')) button.onclick=()=>{
  const engine=button.dataset.engine;
  if(config.engine===engine)return;
  if(engine==='vision')ask(t('启用 Gemini Vision？'),t('屏幕截图将发送给 Gemini。'),()=>save({engine}));
  else save({engine});
};
function renderStudio(){
  const {engine,clipboard,audio,profiles}=config;
  const luna=engine==='luna',stream=engine==='stream';
  for(const button of all('[data-engine]'))button.setAttribute('aria-pressed',button.dataset.engine===engine);
  $('screenActions').hidden=luna||stream;
  $('lunaActions').hidden=!luna;
  $('streamActions').hidden=!stream;
  $('layoutModes').hidden=engine!=='windows';
  $('subtitleOnly').hidden=engine==='windows';
  if(luna)$('targetTitle').textContent='LunaTranslator';
  if(!state.running||!luna)$('connection').textContent=t('在 Luna 中启用本地 WebSocket 服务。');
  if(stream){
    $('targetTitle').textContent=t('剪贴板与音频');
    $('streams').textContent=[clipboard?t('翻译剪贴板'):'',audio?t('音频翻译'):''].filter(Boolean).join(' + ')||t('请先选择输入源。');
  }
  if(!state.running)$('timing').textContent='';
  $('studioRoute').textContent=`${config.source} → ${config.target} · ${config.provider} ${config.model}`;
  const latest=state.history[0];
  $('latest').hidden=!latest;
  $('original').textContent=latest?.source||'';
  $('translated').textContent=latest?.target||'';
  $('sampleLine').textContent=t('我们在山顶见。');
  Object.assign($('sampleLine').style,{fontFamily:config.font,fontSize:Math.min(36,config.font_size)+'px',opacity:config.opacity/100});
  $('profiles').replaceChildren(...Object.entries(profiles).map(([name,p])=>item(`${name} · ${p.source} → ${p.target} · ${p.provider}`,
    action(t('应用'),()=>ask(name,t('将替换当前翻译设置和术语表。'),()=>save({...profileOf(p),fallbacks:[]}))),
    action(t('删除'),()=>ask(name,t('此操作无法撤销。'),()=>save({profiles:without(profiles,name)})),'danger'))));
}
$('opacity').oninput=()=>{updateOutput($('opacity'));$('sampleLine').style.opacity=$('opacity').value/100;};
$('translateNow').onclick=()=>{
  const text=$('draft').value.trim();
  if(!text)return $('draft').focus();
  $('result').value='';send('translate',{text});
};
$('draft').onkeydown=e=>{if(e.ctrlKey&&e.key==='Enter')$('translateNow').click();};
$('localize').onclick=()=>ask(t('翻译文件'),t('选择原文件，再指定新文件。可翻译的文字会发送给所选服务。'),()=>send('localize'));
function updateJob(data){
  busy=data.busy;
  for(const id of ['localize','translateNow','export','draft'])$(id).disabled=busy;
  $('cancel').hidden=!busy;
  $('status').textContent=busy?t('正在翻译'):'';
  if(data.entry)$('result').value=data.entry.target;
}
$('speak').onclick=()=>{
  if(!$('result').value)return;
  const voice=window.speechSynthesis?.getVoices().find(v=>v.localService && v.lang.split('-')[0]===config.target.split('-')[0]);
  if(!voice){$('status').textContent=t('找不到本地语音。');return;}
  const line=new SpeechSynthesisUtterance($('result').value);
  line.voice=voice;line.lang=voice.lang;
  speechSynthesis.cancel();speechSynthesis.speak(line);
};
window.speechSynthesis?.getVoices();
