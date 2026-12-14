const strings = {
  connected:['已连接','Connected','Đã kết nối'],
  offline:['本机翻译 · 英语转越南语。','On this device · English to Vietnamese.','Dịch trên máy · Tiếng Anh sang tiếng Việt.'],
  online:['文字将发送给所选服务。','Text goes to the selected service.','Văn bản sẽ được gửi tới dịch vụ đã chọn.'],
  local:['使用本机 OPUS 和桌面词表。','Local OPUS with your desktop glossary.','OPUS trên máy với bảng thuật ngữ desktop.'],
  film:['视频字幕','Video captions','Dịch phụ đề phim'],
  filmTip:['先打开播放器的字幕。','Turn on captions in the player first.','Bật phụ đề trong trình phát trước.'],
  region:['框选区域','Select a region','Khoanh vùng dịch'],
  regionTip:['游戏对话或硬字幕。','Game dialogue or burned-in text.','Lời thoại game hoặc chữ dính trên phim.'],
  selection:['翻译选中文本','Translate selection','Dịch chữ đã chọn'],
  selectionTip:['先在网页上选择文字。','Highlight text on the page first.','Bôi đen văn bản trên trang trước.'],
  dual:['显示原文','Show original','Hiện câu gốc'], size:['字号','Text size','Cỡ chữ'],
  position:['字幕位置','Position','Vị trí phụ đề'],top:['顶部','Top','Trên'],bottom:['底部','Bottom','Dưới'],
  stop:['停止翻译','Stop translation','Dừng dịch'],
  guide:['使用帮助','Quick guide','Hướng dẫn nhanh'],
  help:['Alt+Shift+Y 打开。选择模式开始或应用更改。字幕按视频时间预译。找不到字幕时，框选文字。切换标签页时暂停截图。Esc 退出。','Alt+Shift+Y opens this menu. Pick a mode to start or apply changes. Captions translate ahead. If no track is found, draw around the text. Capture pauses on other tabs. Esc stops.','Alt+Shift+Y mở bảng này. Chọn một chế độ để bắt đầu hoặc áp dụng thay đổi. Phim được dịch trước theo thời gian phát. Nếu không thấy phụ đề, khoanh sát chữ. Đổi tab sẽ tạm ngừng chụp. Nhấn Esc để dừng.'],
  host:['请运行 python scripts/browser.py 后重试。','Run python scripts/browser.py and reopen.','Chạy python scripts/browser.py rồi mở lại.'],
  missing:['请先运行 python scripts/setup-offline.py。','Run python scripts/setup-offline.py first.','Chạy python scripts/setup-offline.py trước.'],
  page:['请打开普通网页。','Open a regular web page.','Hãy mở trang web HTTP hoặc HTTPS thông thường.'],
  profile:['请检查桌面设置并重试。','Check desktop settings and reopen.','Kiểm tra cấu hình desktop rồi mở lại.'],
  translate:['翻译失败，请检查服务设置。','Check your translation service or model.','Kiểm tra dịch vụ dịch hoặc mô hình OPUS.'],
  limit:['请选择更短的文本。','Select a shorter passage.','Hãy chọn đoạn ngắn hơn.'],
  ocr:['请检查 Windows OCR 语言包。','Check the Windows OCR language pack.','Kiểm tra gói ngôn ngữ OCR của Windows.'],
  capture:['无法截取此标签页。','Cannot capture this tab.','Không thể chụp tab này.'],
  draw:['拖动框选文字 · Esc 退出','Drag around text · Esc to cancel','Kéo quanh vùng chữ · Esc để hủy'],
  noText:['请先选择文字。','Select some text first.','Hãy bôi đen văn bản trước.'],
  noTrack:['请打开字幕或使用框选模式。','Enable captions or try region mode.','Bật phụ đề của video hoặc dùng Khoanh vùng dịch.'],
  waiting:['正在翻译…','Translating…','Đang dịch…'],
  scanning:['正在扫描文字…','Looking for text…','Đang tìm chữ…'],
  tight:['请只框选文字，留出字幕空间。','Select a tighter band to leave room for captions.','Khoanh sát chữ hơn để chừa chỗ cho phụ đề.'],
};
const $ = id => document.getElementById(id);
const modes = ['film','region','selection'];
const locales = ['zh-CN','en','vi'];
const send = op => chrome.runtime.sendMessage({op});
const preferences = () => ({lang:$('lang').value, size:+$('size').value, dual:$('dual').checked, position:$('position').value});

async function setup() {
  const [info, saved] = await Promise.all([send('status'), chrome.storage.local.get()]);
  const lang = chrome.i18n.getUILanguage().split('-')[0];
  $('lang').value = saved.lang || ({zh:'zh-CN',vi:'vi'})[lang] || 'en';
  $('size').value = saved.size || 24;
  $('dual').checked = saved.dual ?? true;
  $('position').value = saved.position || 'bottom';
  if (info.desktop) {
    const [provider, from, to] = info.desktop;
    const opt = $('engine').options[1];
    opt.disabled = false;
    opt.textContent = `Desktop · ${provider} · ${from} → ${to}`;
  }
  let t;
  function render() {
    const prefs = preferences();
    document.documentElement.lang = prefs.lang;
    t = Object.fromEntries(Object.entries(strings).map(([k,v]) => [k,v[locales.indexOf(prefs.lang)]]));
    document.querySelectorAll('[data-t]').forEach(el => el.textContent = t[el.dataset.t]);
    document.querySelector('output').textContent = `${prefs.size} px`;
    const local = $('engine').value === 'offline';
    $('privacy').textContent = local ? t.offline : info.desktop[0] === 'opus' ? t.local : t.online;
    $('status').textContent = info.error ? '—' : `${t.connected} · ${info.version}`;
    $('status').classList.toggle('ok', !info.error);
    $('stop').hidden = !info.mode;
    const error = info.error || (local && !info.offline && 'missing');
    $('error').textContent = t[error] || '';
    for (const mode of modes) {
      $(mode).classList.toggle('active', info.mode === mode);
      $(mode).disabled = !!error;
    }
  }
  render();
  document.oninput = () => { render(); chrome.storage.local.set(preferences()); };
  $('stop').onclick = async () => { await send('stop'); window.close(); };
  for (const mode of modes) $(mode).onclick = async () => {
    const desktop = $('engine').value === 'desktop' ? info.desktop : null;
    const options = {...preferences(), mode, desktop, t};
    const result = await chrome.runtime.sendMessage({op:'start', options});
    if (result.error) $('error').textContent = t[result.error];
    else window.close();
  };
}
setup();
