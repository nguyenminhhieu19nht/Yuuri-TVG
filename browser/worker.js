const host = 'com.yuuri.tvg';
const sessions = new Map();
let activation = 0;
chrome.tabs.onActivated.addListener(() => activation++);

// captureVisibleTab takes a window, not a tab. Discard the frame on any tab
// switch, and crop here so neither the document nor the host gets a screenshot.
async function crop(tab, box) {
  const token = activation;
  async function current() {
    const [active] = await chrome.tabs.query({active:true, windowId:tab.windowId});
    return active?.id === tab.id && activation === token && sessions.get(tab.id)?.tab === tab;
  }
  if (!await current()) return null;
  const url = await chrome.tabs.captureVisibleTab(tab.windowId, {format:'png'});
  if (!await current()) return null;
  const bitmap = await createImageBitmap(await (await fetch(url)).blob());
  try {
    const w = bitmap.width * box.w, h = bitmap.height * box.h;
    const ratio = Math.min(1280 / w, 512 / h, 1.5);
    const width = Math.max(1, Math.round(w * ratio)), height = Math.max(1, Math.round(h * ratio));
    const ctx = new OffscreenCanvas(width, height).getContext('2d');
    ctx.drawImage(bitmap, bitmap.width * box.x, bitmap.height * box.y, w, h, 0, 0, width, height);
    const {data} = ctx.getImageData(0, 0, width, height);
    const gray = new Uint8Array(width * height);
    for (let i = 0; i < gray.length; i++) {
      gray[i] = (data[i*4]*77 + data[i*4+1]*150 + data[i*4+2]*29) >> 8;
    }
    let binary = '';
    for (let i = 0; i < gray.length; i += 8192) binary += String.fromCharCode(...gray.subarray(i,i+8192));
    return {op:'crop', width, height, pixels:btoa(binary)};
  } finally { bitmap.close(); }
}

function stop(id, error) {
  const s = sessions.get(id);
  if (!s) return;
  sessions.delete(id);
  clearTimeout(s.timeout);
  s.native.disconnect();
  if (error) {
    try { s.page.postMessage({error}); } catch { /* closed */ }
  }
  s.page.disconnect();
  chrome.action.setBadgeText({tabId:id, text:''}).catch(() => {});
}

async function start(tab, options) {
  const id = tab.id;
  stop(id);
  const target = {tabId:id};
  const [{documentId}] = await chrome.scripting.executeScript({target,files:['content.js']});
  const page = chrome.tabs.connect(id, {documentId, name:'yuuri'});
  const native = chrome.runtime.connectNative(host);
  const s = {tab, page, native, mode:options.mode, busy:true};
  sessions.set(id, s);
  const current = () => sessions.get(id) === s;
  function send(msg) {
    s.timeout = setTimeout(() => { if (current()) stop(id, 'translate'); }, 45000);
    native.postMessage(msg);
  }
  page.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    if (current()) stop(id);
  });
  native.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    if (current()) stop(id, 'host');
  });
  native.onMessage.addListener(reply => {
    if (!current()) return;
    clearTimeout(s.timeout);
    s.busy = false;
    if (reply.error) return stop(id, reply.error);
    page.postMessage(reply.ready ? {options} : reply);
  });
  page.onMessage.addListener(async msg => {
    if (!current() || s.busy) return;
    s.busy = true;
    try {
      if (msg.box && s.mode === 'region') {
        const frame = await crop(tab, msg.box);
        if (!current()) return;
        if (frame) send(frame);
        else { s.busy = false; page.postMessage({skipped:true}); }
      } else if (msg.lines && s.mode !== 'region') {
        send({op:'translate', lines:msg.lines});
      } else stop(id, 'invalid');
    } catch { if (current()) stop(id, 'capture'); }
  });
  chrome.action.setBadgeText({tabId:id, text:({region:'OCR',film:'CC',selection:'Aa'})[s.mode]});
  send({op:'start', desktop:options.desktop});
}

chrome.commands.onCommand.addListener((cmd, tab) => { if (cmd === 'stop') stop(tab.id); });
chrome.tabs.onRemoved.addListener(id => stop(id));
chrome.runtime.onMessage.addListener((msg, sender, respond) => {
  if (sender.url !== chrome.runtime.getURL('popup.html')) return;
  (async () => {
    const [tab] = await chrome.tabs.query({active:true,lastFocusedWindow:true});
    if (!tab) return {error:'page'};
    if (msg.op === 'status') {
      const info = await chrome.runtime.sendNativeMessage(host, {op:'status'}).catch(() => ({error:'host'}));
      return {...info, mode:sessions.get(tab.id)?.mode};
    }
    if (msg.op === 'stop') stop(tab.id);
    if (msg.op === 'start') {
      if (!/^https?:/.test(tab.url || '')) return {error:'page'};
      await start(tab, msg.options);
    }
    return {ok:true};
  })().then(respond, () => respond({error:'page'}));
  return true;
});
