// Installed on demand in the top document's isolated world.
(() => {
  if (globalThis.yuuriInstalled) return;
  globalThis.yuuriInstalled = true;
  chrome.runtime.onConnect.addListener(port => {
    if (port.name !== 'yuuri') return;
    const panel = document.createElement('div');
    panel.setAttribute('popover','manual');
    panel.style.cssText = 'all:initial!important;position:fixed!important;inset:0!important;pointer-events:none!important';
    const root = panel.attachShadow({mode:'closed'});
    const style = document.createElement('style');
    style.textContent = `
      aside {position:absolute; margin:auto; width:fit-content; max-width:88%; max-height:42vh;
        overflow:auto; left:0; right:0; text-align:center; color:white; background:#0a0d15e8;
        border-radius:12px; padding:9px 18px; font:600 24px/1.35 'Segoe UI',sans-serif;
        overflow-wrap:anywhere; white-space:pre-line; box-shadow:0 4px 20px #0003}
      aside[hidden],small:empty {display:none}
      small {display:block; font-size:.76em; font-weight:400; color:#b9dafa; margin-bottom:3px}
      section {position:absolute; inset:0; cursor:crosshair; pointer-events:auto; touch-action:none; user-select:none}
      i {position:absolute; outline:2px solid #65bcff; box-shadow:0 0 0 200vmax #08142966}
    `;
    const card = document.createElement('aside');
    const original = document.createElement('small');
    const output = document.createElement('div');
    card.append(original, output);
    card.hidden = true;
    root.append(style, card);
    document.documentElement.append(panel);
    panel.showPopover();
    const events = new AbortController();
    const listen = (target, type, fn) => target.addEventListener(type, fn, {signal:events.signal, capture:true});
    let opt, timer, pending, track, restore, ended = false;
    const show = (text, source='') => {
      if (output.textContent !== text) output.textContent = text;
      const line = opt?.dual ? source : '';
      if (original.textContent !== line) original.textContent = line;
      card.hidden = !text;
    };
    function releaseTrack() {
      if (restore && track?.mode === 'hidden') track.mode = 'showing';
      track = null;
      restore = false;
    }
    function finish(error) {
      if (ended) return;
      ended = true;
      events.abort();
      clearTimeout(timer);
      releaseTrack();
      port.disconnect();
      if (error) {
        root.querySelector('section')?.remove();
        card.style.bottom = '8%';
        show(error);
        setTimeout(() => panel.remove(), 4500);
      } else panel.remove();
    }
    listen(window, 'pagehide', () => finish());
    listen(window, 'keydown', e => { if (e.key === 'Escape') finish(); });
    listen(document, 'fullscreenchange', () => {
      if (panel.matches(':popover-open')) panel.hidePopover();
      panel.showPopover();
    });
    port.onDisconnect.addListener(() => finish());
    port.onMessage.addListener(msg => {
      if (msg.error) return finish(opt?.t[msg.error] || 'YuuriTVG · ' + msg.error);
      if (msg.options) {
        opt = msg.options;
        card.style.fontSize = opt.size + 'px';
        card.style[opt.position] = '8%';
        if (opt.mode === 'selection') selection();
        if (opt.mode === 'region') draw();
        if (opt.mode === 'film') film();
      } else {
        const done = pending;
        pending = null;
        done?.(msg);
      }
    });
    function ask(msg, callback) {
      pending = callback;
      port.postMessage(msg);
    }
    function selection() {
      const line = getSelection()?.toString().trim();
      if (!line) return finish(opt.t.noText);
      if (line.length > 4000) return finish(opt.t.limit);
      card.style.pointerEvents = 'auto';
      card.style.userSelect = 'text';
      show(opt.t.waiting);
      ask({lines:[line]}, msg => show(msg.lines[0], line));
    }
    function draw() {
      show(opt.t.draw);
      const layer = document.createElement('section');
      const rect = document.createElement('i');
      layer.append(rect);
      root.append(layer);
      let x, y;
      function bounds(e) {
        const endX = Math.max(0, Math.min(innerWidth, e.clientX));
        const endY = Math.max(0, Math.min(innerHeight, e.clientY));
        return [Math.min(x,endX), Math.min(y,endY), Math.abs(x-endX), Math.abs(y-endY)];
      }
      listen(layer, 'pointerdown', e => {
        e.preventDefault();
        x = e.clientX; y = e.clientY;
        layer.setPointerCapture(e.pointerId);
      });
      listen(layer, 'pointermove', e => {
        if (x === undefined) return;
        const [l,t,w,h] = bounds(e);
        rect.style.cssText = `left:${l}px;top:${t}px;width:${w}px;height:${h}px`;
      });
      listen(layer, 'pointerup', e => {
        if (x === undefined) return;
        const [l,t,w,h] = bounds(e);
        x = undefined;
        if (w < 24 || h < 12) return;
        layer.remove();
        const box = {x:l/innerWidth, y:t/innerHeight, w:w/innerWidth, h:h/innerHeight};
        // Keep the translation outside the OCR band, even if the preferred edge overlaps.
        const above = box.y, below = 1 - box.y - box.h;
        const top = opt.position === 'top' ? above >= .22 || above > below : below < .22 && above > below;
        const space = top ? above : below;
        if (space < .1) return finish(opt.t.tight);
        card.style[opt.position] = '';
        card.style[top ? 'top' : 'bottom'] = '2vh';
        card.style.boxSizing = 'border-box';
        card.style.maxHeight = `${Math.max(1,space*100-3)}vh`;
        show(opt.t.scanning);
        function scan() {
          if (document.hidden) { timer = setTimeout(scan, 600); return; }
          const start = performance.now();
          ask({box}, msg => {
            if (!msg.skipped) show(msg.lines[0] || '', msg.text);
            timer = setTimeout(scan, Math.max(30, 600 - (performance.now()-start)));
          });
        }
        timer = setTimeout(scan, 120);
      });
    }
    function film() {
      const cache = new Map();
      const text = cue => (cue.getCueAsHTML?.().textContent || cue.text || '').trim();
      function tick() {
        timer = setTimeout(tick, 80);
        if (document.hidden) return;
        const video = [...document.querySelectorAll('video')].sort((a,b) =>
          Number(a.paused) - Number(b.paused) || b.clientWidth*b.clientHeight - a.clientWidth*a.clientHeight)[0];
        const tracks = [...(video?.textTracks || [])].filter(t => ['captions','subtitles'].includes(t.kind));
        const next = tracks.find(t => t.mode === 'showing') || tracks.find(t => t.mode === 'hidden');
        if (next !== track) {
          releaseTrack();
          track = next;
          if (track?.mode === 'showing') {
            restore = true;
            track.mode = 'hidden';
          }
        }
        const cues = track?.cues;
        if (!cues?.length) return show(opt.t.noTrack);
        const now = video.currentTime;
        let lo = 0, hi = cues.length;
        while (lo < hi) {
          const mid = (lo + hi) >> 1;
          if (cues[mid].startTime <= now) lo = mid + 1;
          else hi = mid;
        }
        const current = [...(track.activeCues || [])].filter(c => c.startTime <= now && now < c.endTime);
        // Chromium can leave activeCues empty before playback and just after a seek.
        if (!current.length) {
          for (let i = lo - 1; i >= Math.max(0,lo-8); i--) {
            if (cues[i].endTime > now) current.unshift(cues[i]);
          }
        }
        const active = current.map(text).filter(Boolean);
        const translated = active.map(line => cache.get(line));
        show(translated.every(Boolean) ? translated.join('\n') : opt.t.waiting, active.join('\n'));
        if (pending) return;
        const todo = new Set(active.filter(line => !cache.has(line)));
        // Prioritize the current cue on cold start or seek. Otherwise prefetch up to 15s.
        if (!todo.size) {
          for (let i = lo; i < cues.length && cues[i].startTime <= now+15 && todo.size < 6; i++) {
            const line = text(cues[i]);
            if (line && !cache.has(line)) todo.add(line);
          }
        }
        if (!todo.size) return;
        const lines = [...todo].slice(0,8);
        ask({lines}, msg => {
          lines.forEach((line,i) => cache.set(line,msg.lines[i]));
          while (cache.size > 500) cache.delete(cache.keys().next().value);
        });
      }
      tick();
    }
  });
})();
