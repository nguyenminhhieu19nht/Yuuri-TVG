let busy=false;
const fields='provider model source target context glossary mode font font_weight font_italic font_size opacity inplace_color_mode inplace_text_color inplace_background_mode inplace_background_color inplace_background_opacity inplace_align inplace_expand text_outline outline_color outline_width subtitle_color subtitle_background subtitle_background_opacity subtitle_width subtitle_margin_bottom subtitle_align localize_mode interval_ms debounce_ms sensitivity vertical subtitle_seconds'.split(' ');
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
  $('liveSettings').hidden=engine!=='live';
  document.querySelector('[data-config=live_band]').disabled=!!config.regions.length;
  if(engine==='live'&&!config.regions.length)$('targetTitle').textContent=fmt('{0} · 底部 {1}%',state.window||t('整个桌面'),config.live_band);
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
  $('fileRoute').textContent=$('studioRoute').textContent+' ↗';
  if(report && report.mode!==config.localize_mode) setReport(null);
  previewStyle(config);
  updateScanHint();
  $('profiles').replaceChildren(...Object.entries(profiles).map(([name,p])=>item(`${name} · ${p.source} → ${p.target} · ${p.provider}`,
    action(t('应用'),()=>ask(name,t('将替换当前翻译设置和术语表。'),()=>save({...profileOf(p),fallbacks:[]}))),
    action(t('删除'),()=>ask(name,t('此操作无法撤销。'),()=>save({profiles:without(profiles,name)})),'danger'))));
}
const baseStyle={font:'Segoe UI',font_size:28,font_weight:600,font_italic:false,opacity:100,inplace_color_mode:'auto',inplace_text_color:0xffffff,inplace_background_mode:'sample',inplace_background_color:0x111318,inplace_background_opacity:100,inplace_align:'center',inplace_expand:true,text_outline:false,outline_color:0x111318,outline_width:2,subtitle_color:0xffffff,subtitle_background:0x111318,subtitle_background_opacity:82,subtitle_width:84,subtitle_margin_bottom:6,subtitle_align:'center'};
function previewStyle(settings){
  const c={...baseStyle,...settings};
  const rgb=(n,a=100)=>`rgba(${n>>16&255},${n>>8&255},${n&255},${a/100})`;
  const mode=c.engine==='windows'?c.mode:'subtitle';
  const edge=c.outline_width;
  const shadows=[[-1,0],[1,0],[0,-1],[0,1],[-1,-1],[-1,1],[1,-1],[1,1]].map(([x,y])=>`${x*edge}px ${y*edge}px ${rgb(c.outline_color)}`).join(',');
  for(const id of ['sampleLine','styleSample']){
    const node=$(id), small=id==='sampleLine';
    const sub=(small?mode:$('previewType').value)==='subtitle';
    const align=sub?c.subtitle_align:c.inplace_align;
    const bg=sub?c.subtitle_background:c.inplace_background_mode==='solid'?c.inplace_background_color:0x233463;
    const alpha=sub?c.subtitle_background_opacity:c.inplace_background_mode==='transparent'?0:c.inplace_background_opacity;
    const auto=((bg>>16)*299+(bg>>8&255)*587+(bg&255)*114)>130000?0:0xffffff;
    const ink=sub?c.subtitle_color:({custom:c.inplace_text_color,dark:0x111318,light:0xffffff,auto})[c.inplace_color_mode];
    node.textContent=(!small && $('tryStyle').value)||t('我们在山顶见。');
    Object.assign(node.style,{fontFamily:c.font,fontSize:(small?Math.min(36,c.font_size):c.font_size)+'px',fontWeight:c.font_weight,fontStyle:c.font_italic?'italic':'normal',opacity:c.opacity/100,textAlign:align,justifySelf:sub?align:'center',alignSelf:sub&&!small?'end':'center',marginBottom:sub&&!small?c.subtitle_margin_bottom*1.3+'px':'0',width:(sub?c.subtitle_width:90)+'%',background:rgb(bg,alpha),color:rgb(ink),textShadow:c.text_outline?shadows:'none'});
  }
}
$('tryStyle').oninput=$('previewType').onchange=()=>previewStyle(config);
for(const node of all('#display [data-config],#opacity'))node.addEventListener('input',()=>{
  const field=node.dataset.config;
  if(!(field in baseStyle)||!node.value||!node.validity.valid)return;
  if(field.startsWith('subtitle_')||field.startsWith('inplace_'))$('previewType').value=field.split('_')[0];
  const value=node.type==='color'?parseInt(node.value.slice(1),16):typeof baseStyle[field]==='number'?Number(node.value):node.value;
  previewStyle({...config,[field]:value});
});
$('cinema').onclick=()=>{ $('previewType').value='subtitle';save({...baseStyle,mode:'subtitle',subtitle_background_opacity:35,text_outline:true,font_size:34,subtitle_width:76}); };
$('contrast').onclick=()=>save({...baseStyle,font_weight:700,text_outline:true,subtitle_background_opacity:100,subtitle_color:0xffee82,inplace_background_mode:'solid',inplace_color_mode:'light'});
$('resetStyle').onclick=()=>save(baseStyle);
let report=null,selected=new Set(),filePage=0,matchingFiles=[],fileJob=false;
const pageSize=30;
function fileCommand(cmd,payload){
  fileJob=true;$('fileStatus').hidden=true;
  if(['localize','localize_folder','build_patch'].includes(cmd))renderReview([]);
  send(cmd,payload);
}
let reviewRows=[];
function renderReview(rows){
  reviewRows=rows;
  $('review').hidden=!rows.length;
  $('reviewRows').replaceChildren(...rows.map(([path,{count,longer,unchanged,samples}],i)=>{
    const detail=element('details','','help-item');
    detail.open=i===0;
    const summary=element('summary',path);
    summary.append(element('small',fmt('共 {0} 条 · 未变化 {1} · 较长 {2}',count,unchanged,longer)));
    detail.append(summary);
    for(const [original,translation] of samples){
      const line=element('p','','example');
      line.append(element('small',original),element('span',translation));
      detail.append(line);
    }
    return detail;
  }));
}
$('fileRoute').onclick=()=>{showPage('hub');$('source').focus();};
$('localizeFolder').onclick=()=>fileCommand('localize_folder',{mode:$('scanMode').value});
$('applyPatch').onclick=()=>ask(t('应用已翻译补丁？'),t('YuuriTVG 会在所选游戏目录外创建备份，然后替换补丁中对应的文本文件。'),()=>fileCommand('apply_patch'));
$('restorePatch').onclick=()=>ask(t('恢复原始文件？'),t('选择 YuuriTVG 创建的备份与对应游戏目录。补丁文件会被原备份覆盖。'),()=>fileCommand('restore_patch'));
function setReport(next){
  $('onlySelected').setAttribute('aria-pressed','false');
  report=next;selected.clear();filePage=0;$('filterFiles').value='';$('scanResult').hidden=!next;
  if(next)renderFiles();
  else $('fileList').replaceChildren();
}
function selectionCount(){
  const total=[...selected].reduce((sum,i)=>sum+report.files[i].count,0);
  $('selection').textContent=fmt('已选 {0} 个文件，共 {1} 条',selected.size,total);
  const hidden=selected.size-matchingFiles.filter(i=>selected.has(i)).length;
  $('hiddenCount').textContent=hidden?fmt('筛选结果之外仍有 {0} 个已选文件',hidden):'';
  $('buildPatch').disabled=busy||!selected.size;
}
function renderFiles(){
  const query=$('filterFiles').value.trim().toLowerCase();
  const {files,issues,engines,skipped,root}=report;
  $('scanRoot').textContent=[root,...engines].join(' · ');
  $('scanTitle').textContent=files.length?fmt('找到 {0} 个文件，跳过 {1} 个',files.length,skipped):t('未找到可翻译的文字。请更换类型或尝试屏幕识别。');
  $('scanErrors').hidden=!issues.length;$('scanIssues').textContent=issues.join('\n');
  const onlySelected=$('onlySelected').getAttribute('aria-pressed')==='true';
  matchingFiles=files.map((_,i)=>i).filter(i=>(!onlySelected||selected.has(i))&&[files[i].relative,files[i].preview].some(s=>s.toLowerCase().includes(query)));
  const pages=Math.max(1,Math.ceil(matchingFiles.length/pageSize));
  filePage=Math.min(filePage,pages-1);
  $('previousFiles').disabled=!filePage;$('nextFiles').disabled=filePage>=pages-1;
  $('filePage').textContent=`${filePage+1} / ${pages}`;
  const rows=matchingFiles.slice(filePage*pageSize,(filePage+1)*pageSize).map(i=>{
    const {relative,count,preview}=files[i];
    const row=element('label','','line'),check=document.createElement('input');check.type='checkbox';check.checked=selected.has(i);check.disabled=busy;
    check.onchange=()=>{if(check.checked)selected.add(i);else selected.delete(i);if(onlySelected)renderFiles();else selectionCount();};
    const desc=element('span',relative,'grow');desc.append(element('small',preview));
    row.append(check,desc,element('span',String(count),'hint'));return row;
  });
  $('fileList').replaceChildren(...(rows.length?rows:[element('p',t('没有匹配的记录'),'hint')]));
  selectionCount();
}
$('filterFiles').oninput=()=>{filePage=0;renderFiles();};
$('onlySelected').onclick=()=>{
  const button=$('onlySelected');
  button.setAttribute('aria-pressed',button.getAttribute('aria-pressed')!=='true');
  $('filterFiles').value='';filePage=0;renderFiles();
};
$('previousFiles').onclick=()=>{filePage--;renderFiles();};
$('nextFiles').onclick=()=>{filePage++;renderFiles();};
$('pickAll').onclick=()=>{matchingFiles.forEach(i=>selected.add(i));renderFiles();};
$('pickNone').onclick=()=>{selected.clear();$('onlySelected').setAttribute('aria-pressed','false');renderFiles();};
$('buildPatch').onclick=()=>{
  const ids=[...selected].sort((a,b)=>a-b);
  const route=[config.provider,...config.fallbacks].map(providerName).join(' → ');
  const notice=config.provider==='opus'&&!config.fallbacks.length?t('文字在本机处理。'):t('翻译服务和备用服务可能收到识别的文字、上下文和术语。');
  const paths=ids.slice(0,8).map(id=>report.files[id].relative).join('\n')+(ids.length>8?'\n…':'');
  ask($('selection').textContent,`${config.source} → ${config.target} · ${route}\n${notice}\n${t('请在游戏目录外选择保存位置。')}\n\n${report.root}\n${paths}\n${$('hiddenCount').textContent}`,()=>fileCommand('build_patch',{ids}));
};
function fileProgress({done,total,path}){
  $('fileProgress').hidden=false;$('fileProgress').max=total;$('fileProgress').value=done;
  $('fileStatus').hidden=false;$('fileStatus').textContent=`${done+1}/${total} · ${path}`;
}
function updateScanHint(){
  const hints={
    dictionary:t('只选纯文本字典。所有字符串值都会翻译，包括路径和标识符。'),
    auto:t('智能扫描只挑选常见字幕、RPG Maker 事件 JSON 和明显的本地化目录，不会遍历任意资源二进制。'),
    rpg:t('RPG Maker 模式只接受带事件结构的 MV / MZ JSON；插件指令、脚本和资源 ID 会略过。'),
    subtitles:t('只扫描 SRT / VTT / ASS / SSA 字幕，保留时间码、样式标签和字幕分段。'),
    tables:t('扫描 CSV / TSV 指定文本列和 PO 未翻译字符串；请先确保表格头包含 SourceString、text 或相近列名。'),
    text:t('扫描 TXT 每行文本与 PO 未翻译 msgid；TXT 请只选已从代码中提取的台词。')
  };
  $('scanHint').textContent=hints[config.localize_mode]||hints.auto;
}
$('scanMode').addEventListener('change',()=>updateScanHint());
$('translateNow').onclick=()=>{
  const text=$('draft').value.trim();
  if(!text)return $('draft').focus();
  $('result').value='';send('translate',{text});
};
$('draft').onkeydown=e=>{if(e.ctrlKey&&e.key==='Enter')$('translateNow').click();};
$('localize').onclick=()=>ask(t('翻译文件'),t('选择原文件，再指定新文件。可翻译的文字会发送给所选服务。'),()=>fileCommand('localize',{mode:$('scanMode').value}));
function updateJob(data){
  busy=data.busy;
  for(const id of ['localize','localizeFolder','applyPatch','restorePatch','translateNow','export','draft','scanMode'])$(id).disabled=busy;
  $('cancel').hidden=!busy||data.cancellable===false;
  $('status').textContent=busy?t('处理中…'):'';
  for(const id of ['pickAll','pickNone'])$(id).disabled=busy;
  if(report)renderFiles();
  if(fileJob){
    $('fileProgress').hidden=!busy;$('fileProgress').removeAttribute('value');
    $('fileStatus').textContent=busy?t('处理中…'):data.message||'';
    $('fileStatus').hidden=!$('fileStatus').textContent;fileJob=busy;
  }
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
