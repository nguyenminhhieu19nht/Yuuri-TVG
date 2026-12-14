// All clock values are integer milliseconds. Media stays in a local blob URL.
const cinemaPlayer=(()=>{
  const video=$('movie'), PAGE=40;
  let rows=[], matches=[], listPage=0, active=[], track='target', repeat=null;
  let movieName='',trackName='',url='',loadId=0,dirty=false;
  let position=0, tick=0, playing=false, waiting=false, delay=0, speed=1, hold=true;
  let session=0,batch=0,flight=null,enabled=false,route='',ms=null,count=0,error='';
  let animation=0, lastPlan=-1, lastClock='', lastIndex=-1;
  let reader=null,cropId=0,cropTimer=0,scanTo=0,scanned=false,readStep=400;
  // Separate muted decoder. Only one local OCR request can be pending. Keep
  // a contiguous timeline starting at the playhead when scanning is enabled.
  function stopReader(){
    clearTimeout(cropTimer);cropId++;
    if(reader){reader.onseeked=reader.onerror=reader.onloadedmetadata=null;reader.removeAttribute('src');reader.load();reader=null;}
  }
  function readNext(){
    if(!reader)return;
    if(scanTo>=duration()||rows.length>=20000){stopReader();summary();plan();paint();return;}
    if(scanTo>position+25000 && +$('horizon').value){cropTimer=setTimeout(readNext,400);return;}
    reader.currentTime=Math.min(duration()-1,scanTo+readStep/2)/1000;
    cropTimer=setTimeout(()=>{stopReader();notice(t('无法读取画面字幕。'));},12000);
  }
  const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d',{willReadFrequently:true});
  function readFrame(){
    if(!reader)return;
    try{
      const w=reader.videoWidth,h=reader.videoHeight,band=Math.round(h*parseInt($('cropBand').value)/100);
      const scale=Math.min(1,1280/w,512/band);
      const width=canvas.width=Math.round(w*scale),height=canvas.height=Math.round(band*scale);
      ctx.drawImage(reader,0,h-band,w,band,0,0,width,height);
      const rgba=ctx.getImageData(0,0,width,height).data,gray=new Uint8Array(width*height),mask=$('ink').value==='white';
      for(let i=0,j=0;i<gray.length;i++,j+=4){
        const r=rgba[j],g=rgba[j+1],b=rgba[j+2];
        gray[i]=mask?(r>=180&&g>=150&&(b>=175||b+48<g)?0:255):(r*3+g*6+b)/10;
      }
      let raw='';for(let i=0;i<gray.length;i+=8192)raw+=String.fromCharCode(...gray.subarray(i,i+8192));
      send('film_crop',{id:++cropId,width,height,pixels:btoa(raw)});
    }catch{stopReader();notice(t('无法读取画面字幕。'));}
  }
  function cropReply(data){
    if(!reader||data.id!==cropId)return;
    clearTimeout(cropTimer);
    if(data.error){stopReader();notice(data.error);return;}
    const source=data.line.replace(/\s+/g,' ').trim(),end=Math.min(scanTo+readStep,duration());
    if(/[\p{L}\p{N}]/u.test(source)&&source.length<=4000){
      const last=rows.at(-1);
      if(last?.source===source&&last.end===scanTo){last.end=end;last.through=end;}
      else {rows.push({i:rows.length,start:scanTo,end,through:end,source,target:''});renderRows();}
    }
    scanTo=end;lastPlan=-1;summary();paint();readNext();
  }
  $('readBurned').onclick=()=>{
    if(reader){stopReader();summary();paint();return;}
    if(!duration())return;
    error='';if(!scanned){scanTo=position;scanned=true;trackName='Windows OCR';}
    reader=document.createElement('video');reader.muted=true;reader.preload='auto';
    reader.onloadedmetadata=readNext;reader.onseeked=readFrame;
    reader.onerror=()=>{stopReader();notice(t('无法读取画面字幕。'));};reader.src=url;summary();
  };
  const pad=n=>String(n).padStart(2,'0');
  function clock(time,precise=false){
    const t=Math.max(0,Math.round(time));
    return `${pad(Math.floor(t/3600000))}:${pad(Math.floor(t/60000)%60)}:${pad(Math.floor(t/1000)%60)}`+(precise?','+String(t%1000).padStart(3,'0'):'');
  }
  function parseTime(s){
    const m=s.trim().match(/^(?:(\d{1,3}):)?(\d{1,2}):(\d{2})[.,](\d{1,3})$/);
    return m&&+m[2]<60&&+m[3]<60?((+(m[1]||0)*60 + +m[2])*60 + +m[3])*1000 + +m[4].padEnd(3,'0'):NaN;
  }
  function parse(text,ass=false){
    const cues=[];
    function add(from,to,raw){
      const start=parseTime(from),end=parseTime(to);
      const source=raw.replace(/\{\\[^{}]*\}/g,'').replace(/<[^<>\n]{1,256}>/g,'').replace(/\\[nNh]/g,' ')
        .replaceAll('&lt;','<').replaceAll('&gt;','>').replaceAll('&amp;','&').replaceAll('&nbsp;',' ').replace(/\s+/g,' ').trim();
      if(!source||!(end>start))return;
      if(source.length>4000||cues.length>=20000)throw Error(t('字幕过大或格式不正确。'));
      cues.push({start,end,source,target:''});
    }
    const lines=text.replace(/^\uFEFF/,'').replace(/\r\n?/g,'\n').split('\n');
    if(ass){
      let fields=['layer','start','end','style','name','marginl','marginr','marginv','effect','text'],events=false;
      for(const line of lines){
        if(/^\[/.test(line.trim()))events=/^\[events\]$/i.test(line.trim());
        if(!events)continue;
        if(/^format:/i.test(line))fields=line.slice(7).toLowerCase().split(',').map(x=>x.trim());
        if(!/^dialogue:/i.test(line)||fields.at(-1)!=='text')continue;
        const parts=line.slice(9).split(',');
        const raw=parts.slice(fields.length-1).join(',');
        if(!/\{[^{}]*\\p[1-9]/.test(raw))add(parts[fields.indexOf('start')]||'',parts[fields.indexOf('end')]||'',raw);
      }
    }else{
      for(let i=0;i<lines.length;i++){
        if(/^(NOTE(?:\s|$)|STYLE$|REGION$)/.test(lines[i])){while(lines[i]?.trim())i++;continue;}
        const m=lines[i].trim().match(/^(\S+)\s*-->\s*(\S+)/);
        if(!m)continue;
        let j=i+1;
        while(lines[j]?.trim()&&!lines[j].includes('-->'))j++;
        add(m[1],m[2],lines.slice(i+1,j).join(' '));i=j-1;
      }
    }
    if(!cues.length)throw Error(t('字幕过大或格式不正确。'));
    let end=0;
    return cues.sort((a,b)=>a.start-b.start).map((r,i)=>({...r,i,through:end=Math.max(end,r.end)}));
  }
  // Prefix maximum ends also find overlapping, nested dialogue after a seek.
  function first(time){
    let l=0,h=rows.length;
    while(l<h){const mid=(l+h)>>1;if(rows[mid].through<=time)l=mid+1;else h=mid;}
    return l;
  }
  function here(time){
    const result=[];
    for(let i=first(time);i<rows.length&&rows[i].start<=time;i++)if(rows[i].end>time)result.push(rows[i]);
    return result;
  }
  const duration=()=>url?(Number.isFinite(video.duration)?Math.round(video.duration*1000):0):Math.max(0,(rows.at(-1)?.through||0)+delay);
  function display(){
    const main=active.map(c=>track==='source'?c.source:c.target||c.source);
    $('captionText').textContent=main.join('\n');
    $('captionSource').textContent=track==='dual'?active.filter(c=>c.target).map(c=>c.source).join('\n'):'';
    $('captions').hidden=!main.length;
    for(const el of all('#cueRows .line'))el.classList.toggle('current',active.some(c=>c.i===+el.dataset.i));
  }
  function style(){
    const rgb=(v,a=100)=>`rgba(${v>>16&255},${v>>8&255},${v&255},${a/100})`;
    const c={...baseStyle,...config};
    Object.assign($('captions').style,{fontFamily:c.font,fontWeight:c.font_weight,fontStyle:c.font_italic?'italic':'normal',
      fontSize:`clamp(13px,min(${c.font_size/8}cqw,${c.font_size*1.6}px),12vh)`,textAlign:c.subtitle_align,width:c.subtitle_width+'%',bottom:c.subtitle_margin_bottom+'%',
      color:rgb(c.subtitle_color),backgroundColor:rgb(c.subtitle_background,c.subtitle_background_opacity),opacity:c.opacity/100,
      webkitTextStroke:c.text_outline?`${c.outline_width}px ${rgb(c.outline_color)}`:'',paintOrder:'stroke fill'});
  }
  function transport(){
    $('filmPlay').textContent=playing||waiting?'Ⅱ':'▶';
    $('buffering').hidden=!waiting;
    $('repeatCue').setAttribute('aria-pressed',!!repeat);
    $('holdFilm').setAttribute('aria-checked',hold);
    $('offsetMs').value=delay;
    for(const button of all('[data-track]'))button.setAttribute('aria-pressed',button.dataset.track===track);
  }
  function pause(buffer=false){
    playing=false;waiting=buffer;video.pause();cancelAnimationFrame(animation);transport();
  }
  function play(){
    if(!duration())return;
    if(position>=duration())seek(0);
    tick=performance.now();playing=true;waiting=false;transport();paint();
    if(url&&playing)video.play().catch(e=>{if(e.name!=='AbortError'){pause();notice(t('无法播放此视频。请尝试 MP4 或 WebM。'));}});
  }
  function seek(to,keepLoop=false){
    if(!keepLoop)repeat=null;
    position=Math.max(0,Math.min(duration(),Math.round(to)));
    if(url&&duration())video.currentTime=position/1000;
    tick=performance.now();lastPlan=-1;transport();paint();
  }
  function paint(){
    cancelAnimationFrame(animation);
    const now=performance.now(),total=duration();
    if(playing){position=url?Math.round(video.currentTime*1000):Math.min(total,position+(now-tick)*speed);tick=now;}
    if(repeat&&playing&&position>=repeat.end+delay&&repeat.start+delay<total&&repeat.end+delay>0){seek(repeat.start+delay,true);return;}
    const time=position-delay,visible=here(time),idx=visible.at(-1)?.i??-1;
    if(lastIndex!==idx||active.length!==visible.length||visible.some((c,i)=>c!==active[i])){lastIndex=idx;active=visible;display();}
    const stamp=clock(position)+' / '+clock(total);
    if(stamp!==lastClock){lastClock=stamp;$('clock').textContent=stamp;}
    $('scrub').max=total/1000||1;$('scrub').value=position/1000;
    $('filmPlay').disabled=$('scrub').disabled=!total;
    if(enabled&&!flight&&Math.floor(position/250)!==lastPlan){lastPlan=Math.floor(position/250);plan();}
    const missing=enabled&&hold&&track!=='source'&&(visible.some(c=>!c.target)||reader&&position>=scanTo&&position<total);
    if(playing&&missing){pause(true);return;}
    if(waiting&&!missing){play();return;}
    if(playing&&position>=total){pause();return;}
    if(playing)animation=requestAnimationFrame(paint);
  }
  function notice(msg){error=msg;summary();}
  function summary(){
    const n=rows.length;
    $('filmName').textContent=$('filmName').title=[movieName,trackName].filter(Boolean).join(' · ');
    $('filmEmpty').hidden=!!(url||n);$('filmClear').hidden=!!(!url&&!n);
    $('filmDemo').hidden=!!(url||n);$('transcript').hidden=!n;
    $('readAhead').hidden=!url||!!(n&&!scanned);
    $('readBurned').disabled=!duration()||!reader&&scanned&&scanTo>=duration();
    $('readBurned').textContent=reader?t('停止扫描'):t('扫描画面字幕');
    $('readProgress').textContent=scanned?'OCR · '+clock(scanTo):t('从当前位置开始，本机识别。');
    $('filmTranslate').disabled=!enabled&&!reader&&(!n||count===n);
    $('filmTranslate').textContent=enabled?t('停止预译'):t('提前翻译');
    $('filmProgress').textContent=n?`${count} / ${n}`+(ms===null?'':` · ${ms} ms`):'';
    $('filmBar').hidden=!n;$('filmBar').max=n||1;$('filmBar').value=count;
    $('filmSave').disabled=!n||busy||!!reader||(track!=='source'&&count<n);
    $('resetTrack').disabled=!count;
    for(const id of ['filmBack','filmNext','repeatCue'])$(id).disabled=!n;
    $('filmStatus').textContent=error||(enabled?flight?t('正在预译…'):t('已准备好，播放时继续预译。'):config.provider==='opus'&&!config.fallbacks.length?t('文字在本机处理。'):t('翻译服务和备用服务可能收到识别的文字、上下文和术语。'));
    $('filmStatus').classList.toggle('danger',!!error);
  }
  function stop(){
    if(enabled)send('film_stop');
    session++;enabled=false;flight=null;
    if(waiting)pause();
    summary();
  }
  function plan(){
    if(!enabled||flight)return;
    if(count===rows.length){if(!reader){const resume=waiting;stop();if(resume)play();}return;}
    const time=position-delay,span=+$('horizon').value*1000,from=first(time);
    const pending=[];
    // Prioritize the currently visible cue after a seek. First response is
    // kept small; subsequent batches amortize HTTP and model overhead.
    const limit=ms===null||active.some(c=>!c.target)?3:16;
    for(let i=from;i<rows.length&&pending.length<limit;i++){
      const c=rows[i];if(span&&c.start>time+span)break;
      if(!c.target&&c.end>time)pending.push(c);
    }
    if(!span&&pending.length<limit)for(const c of rows){if(pending.length>=limit)break;if(!c.target&&c.end<=time)pending.push(c);}
    if(!pending.length){summary();return;}
    flight={session,batch:++batch,pending};
    send('film_batch',{session,batch,lines:pending.map(c=>c.source)});summary();
  }
  function reply(data){
    if(!flight||data.session!==session||data.batch!==flight.batch)return;
    if(data.error||data.lines?.length!==flight.pending.length||!data.lines.every(s=>typeof s==='string'&&s.trim())){
      stop();notice(data.error||t('未收到完整译文。'));return;
    }
    flight.pending.forEach((c,i)=>{if(!c.target){c.target=data.lines[i].trim();count++;dirty=true;}});
    ms=data.ms;flight=null;display();renderRows();summary();paint();plan();
  }
  function refresh(){
    const next=JSON.stringify([config.provider,config.model,config.source,config.target,config.context,config.fallbacks,config.glossary,config.persistent_cache]);
    if(route&&next!==route){stopReader();stop();if(count)error=t('翻译设置已更改，继续前请检查已有译文。');}
    route=next;
    $('filmRoute').textContent=`${config.source} → ${config.target} · ${config.provider} ↗`;
    style();summary();transport();if(page==='film'){renderRows();paint();}
  }
  function renderRows(){
    const query=normalizeHelp($('searchFilm').value.trim());
    matches=query?rows.filter(c=>normalizeHelp(c.source+' '+c.target).includes(query)):rows;
    const pages=Math.max(1,Math.ceil(matches.length/PAGE));listPage=Math.min(listPage,pages-1);
    $('cuePage').textContent=`${listPage+1} / ${pages}`;
    $('priorCues').disabled=!listPage;$('moreCues').disabled=listPage>=pages-1;
    const nodes=matches.slice(listPage*PAGE,(listPage+1)*PAGE).map(c=>{
      const el=element('div','','line');el.dataset.i=c.i;el.classList.toggle('current',active.includes(c));
      const label=element('div','','grow');label.append(element('small',c.source),element('div',c.target));
      const edit=action(t('编辑'),()=>{
        pause();const box=$('cueEditor');$('cueOriginal').textContent=c.source;$('cueDraft').value=c.target;
        $('cueApply').onclick=()=>{
          const s=$('cueDraft').value.trim();if(!s)return;
          if(!c.target)count++;c.target=s;dirty=true;box.close();renderRows();display();summary();
        };box.showModal();$('cueDraft').focus();
      },'link');
      el.append(action(clock(c.start+delay),()=>seek(c.start+delay),'jump'),label,edit);return el;
    });
    $('cueRows').replaceChildren(...(nodes.length?nodes:[element('p',t('没有匹配的记录'),'hint')]));
  }
  function reset(){
    stopReader();scanned=false;scanTo=0;
    pause();stop();rows=[];active=[];position=0;repeat=null;delay=0;trackName='';dirty=false;count=0;ms=null;error='';
    $('searchFilm').value='';listPage=0;lastIndex=-1;lastPlan=-1;display();
  }
  function unload(){
    if(url){video.removeAttribute('src');video.load();URL.revokeObjectURL(url);url='';movieName='';}
  }
  function replace(fn){
    pause();if(dirty)ask(t('替换当前字幕？'),t('未导出的译文将丢失。'),fn);else fn();
  }
  async function open(files){
    const id=++loadId,sub=files.find(f=>/\.(srt|vtt|ass|ssa)$/i.test(f.name)),movie=files.find(f=>f.type.startsWith('video/')||/\.(mkv|mp4|webm|mov)$/i.test(f.name));
    if(!sub&&!movie)return notice(t('无法播放此视频。请尝试 MP4 或 WebM。'));
    let parsed;
    try{
      if(sub){
        if(sub.size>4*1024*1024)throw Error();
        const raw=new TextDecoder('utf-8',{fatal:true}).decode(await sub.arrayBuffer());
        parsed=parse(raw,/\.(ass|ssa)$/i.test(sub.name));
      }
    }catch{if(id===loadId)notice(t('字幕过大或格式不正确。'));return;}
    if(id!==loadId)return;
    const apply=()=>{
      if(id!==loadId)return;
      if(sub||movie&&url){reset();if(sub){rows=parsed;trackName=sub.name;}}
      if(movie){unload();movieName=movie.name;url=URL.createObjectURL(movie);video.src=url;video.playbackRate=speed;position=0;}
      else if(url)position=Math.round(video.currentTime*1000);
      error='';refresh();
    };
    if(sub||movie&&url)replace(apply);else{pause();apply();}
  }
  for(const [button,input] of [['filmOpen','movieInput'],['filmLoad','trackInput']]){
    $(button).onclick=()=>$(input).click();
    $(input).onchange=()=>{const files=[...$(input).files];$(input).value='';if(files.length)open(files);};
  }
  $('film').ondragover=e=>{e.preventDefault();$('film').classList.add('drag');};
  $('film').ondragleave=()=>$('film').classList.remove('drag');
  $('film').ondrop=e=>{e.preventDefault();$('film').classList.remove('drag');open([...e.dataTransfer.files]);};
  $('filmClear').onclick=()=>replace(()=>{loadId++;reset();unload();refresh();});
  $('filmDemo').onclick=()=>{
    reset();rows=parse('00:00:00,000 --> 00:00:04,000\nMeet me at the summit.\n\n00:00:04,200 --> 00:00:08,000\nLook at the sky.\n\n00:00:08,000 --> 00:00:12,000\nThe sun is rising.');
    const samples=locale==='en'?catalogs.vi:null;
    rows[0].target=samples?.['我们在山顶见。']||t('我们在山顶见。');rows[1].target=samples?.['看看天空。']||t('看看天空。');rows[2].target=samples?.['太阳升起来了。']||t('太阳升起来了。');
    count=3;trackName='Summit.srt';track='dual';refresh();
  };
  $('filmTranslate').onclick=()=>{
    if(enabled)return stop();
    const begin=()=>{session++;enabled=true;error='';ms=null;plan();paint();};
    if(config.provider==='opus'&&!config.fallbacks.length)begin();
    else ask(t('提前翻译'),t('翻译服务和备用服务可能收到识别的文字、上下文和术语。')+' '+t('预译范围')+': '+$('horizon').selectedOptions[0].textContent,begin);
  };
  $('resetTrack').onclick=()=>ask(t('清除译文'),t('未导出的译文将丢失。'),()=>{
    stop();for(const c of rows)c.target='';count=0;ms=null;dirty=false;error='';display();refresh();
  });
  $('horizon').onchange=()=>{if(enabled)stop();};
  $('holdFilm').onclick=()=>{hold=!hold;transport();paint();};
  $('filmSave').onclick=()=>{
    const visible=rows.filter(c=>c.end+delay>0);
    if(!visible.length)return notice(t('字幕偏移超出范围。'));
    const srt=visible.map((c,i)=>`${i+1}\r\n${clock(c.start+delay,true)} --> ${clock(c.end+delay,true)}\r\n`+
      (track==='source'?c.source:c.target.replace(/\s+/g,' ')+(track==='dual'?'\r\n'+c.source:''))+'\r\n').join('\r\n');
    if(new Blob([srt]).size>32*1024*1024)return notice(t('字幕过大或格式不正确。'));
    send('film_export',{srt});
  };
  for(const btn of all('[data-track]'))btn.onclick=()=>{track=btn.dataset.track;transport();display();summary();paint();};
  $('searchFilm').oninput=()=>{listPage=0;renderRows();};
  $('priorCues').onclick=()=>{listPage--;renderRows();$('cueRows').scrollTop=0;};
  $('moreCues').onclick=()=>{listPage++;renderRows();$('cueRows').scrollTop=0;};
  $('followCue').onclick=()=>{
    $('searchFilm').value='';const i=active[0]?.i??Math.min(rows.length-1,first(position-delay));listPage=Math.floor(i/PAGE);renderRows();
    $('cueRows').children[i%PAGE]?.scrollIntoView({block:'center'});
  };
  function shift(n){delay=Math.round(Math.max(-600000,Math.min(n,600000)));lastPlan=-1;transport();renderRows();paint();}
  $('earlier').onclick=()=>shift(delay-100);$('later').onclick=()=>shift(delay+100);$('resetOffset').onclick=()=>shift(0);
  $('offsetMs').onchange=()=>shift(+$('offsetMs').value);
  $('filmPlay').onclick=()=>playing||waiting?pause():play();
  $('screen').onclick=()=>$('filmPlay').click();
  $('scrub').oninput=()=>seek(+$('scrub').value*1000);
  $('filmBack').onclick=()=>seek((rows.findLast(c=>c.start+delay<position-250)??rows[0]).start+delay);
  $('filmNext').onclick=()=>{const c=rows.find(c=>c.start+delay>position+1);if(c)seek(c.start+delay);};
  $('repeatCue').onclick=()=>{repeat=repeat?null:active[0]||rows[first(position-delay)]||rows[0];if(repeat)seek(repeat.start+delay,true);transport();};
  $('volume').oninput=()=>video.volume=+$('volume').value;
  $('rate').onchange=()=>{speed=parseFloat($('rate').value);video.playbackRate=speed;};
  $('expand').onclick=()=>{document.body.classList.toggle('immersive');$('theater').focus();};
  video.onloadedmetadata=()=>{video.playbackRate=speed;summary();paint();};video.onseeked=paint;video.onended=()=>{position=duration();paint();};
  video.onerror=()=>{if(url){pause();stopReader();unload();paint();notice(t('无法播放此视频。请尝试 MP4 或 WebM。'));}};
  $('filmRoute').onclick=()=>{showPage('hub');$('source').focus();};
  $('openFilm').onclick=()=>showPage('film');
  $('goLive').onclick=()=>{showPage('hub');if(!state.running)save({engine:'live'});else document.querySelector('[data-engine=live]').focus();};
  document.addEventListener('keydown',e=>{
    if(page!=='film'||e.ctrlKey||e.altKey||e.metaKey||document.querySelector('dialog[open]')||e.target.matches('input,textarea,select'))return;
    const keys={Space:()=>$('filmPlay').click(),ArrowLeft:()=>seek(position-5000),ArrowRight:()=>seek(position+5000),KeyF:()=>$('expand').click(),BracketLeft:()=>shift(delay-100),BracketRight:()=>shift(delay+100),Escape:()=>document.body.classList.remove('immersive')};
    if(keys[e.code]){e.preventDefault();keys[e.code]();}
  });
  function leave(){pause();document.body.classList.remove('immersive');}
  return {refresh,reply,cropReply,leave,stop,smoke:()=>parse('00:01.200 --> 00:02.600\nHi')[0].start===1200};
})();
