// Offline guide. All examples use synthetic data.
function topics(){return [
  ["start", t("第一次使用"), [
    ["#source", t("从哪里开始？"),
      t("在控制台选源语言、目标语言和服务。在工作室输入一句话，按 Ctrl+Enter 检查结果。"),
      t("安装了 OPUS 时选英语到越南语，输入 Start game。其他语言请选择支持它们的服务。")],
    ["#pickWindow", t("游戏中实时阅读"),
      t("窗口化运行游戏，选屏幕、选择窗口，再框选对白并开始翻译。OCR 从图像读取文字，不修改游戏文件。"),
      t("默认 Alt+Q 框选，Alt+G 启停。只框文字可以减少误读。")],
    ["#opacity", t("译文在哪里？"),
      t("原位替换在原文上绘制。字幕合并长句。总不透明度为零会隐藏文字和背景。"),
      t("如果历史已有译文，请检查 Alt+F 和不透明度。按住 Alt 拖动字幕。")]
  ]],
  ["film", t("放映室"), [
    ["#filmOpen",t("怎样避免字幕延迟？"),t("打开视频和 UTF-8 字幕，选提前翻译。准备好再播放，拖动进度条会优先处理新位置。"),t("默认预译 90 秒。选整部影片可一次译完并导出。空格播放，方向键跳 5 秒，F 切换沉浸模式。")],
    ["#readBurned",t("字幕已经在画面里？"),t("仅打开视频，选择底部范围，扫描画面字幕后再提前翻译。每 400 ms 取样，本机 OCR 可能错读或漏掉短句。"),t("白字与黄字滤镜适合深色场景。其他颜色选原图。向前跳很远时，停止并重新打开影片再扫描。")],
    ["#holdFilm",t("缺译时自动暂停"),t("预译开启时遇到未译对白就等待。关闭后会暂时显示原文。"),t("按 [ 或 ] 每次调整 100 ms。字幕早了半秒就填 500。偏移也用于导出。")],
    ["#filmSave",t("导出 SRT"),t("选择译文、双语或原文。译文和双语需完成所有句子，扫描时请先停止扫描。"),t("搜索对白并编辑译文。退出前导出为新文件，时间轴不会自动保存。")],
    ["[data-engine=live]",t("实时字幕"),t("浏览器或游戏请选择实时字幕，Alt+Q 框选对白，Alt+G 开始。只翻译最新画面，过时结果会丢弃。"),t("先用 80 ms。CPU 忙时调高。OPUS 极速减少候选，可能降低质量。总计不含等待采样和绘制。")]
  ]],
  ["files", t("游戏文件与补丁"), [
    ["#localizeFolder", t("从目录到游戏内译文"),
      t("关闭游戏。选智能识别，扫描一个游戏目录，检查路径与例句。先勾选一个文件，翻译并创建补丁，在游戏目录外保存。"),
      t("例如扫描 MyGame 后选择 locales/en.json。安装时先选 MyGame-YuuriTVG-vi，再选 MyGame，打开游戏测试英文菜单。")],
    ["#localizeFolder", t("在哪里找安装目录？"),
      t("Steam 库右键游戏 → 管理 → 浏览本地文件。Epic 库 → … → 管理 → 文件夹图标。GOG Galaxy → 管理安装 → 显示文件夹。"),
      t("独立游戏先解压，再选包含游戏程序的目录。不要选整个游戏库。")],
    ["#scanMode", t("RPG Maker 与 JSON 字典"),
      t("MV/MZ 选 RPG Maker，仅翻译事件对白、选项、滚动文字和说话人。字典模式适用于纯文字 JSON。"),
      t("试试 www/data/Map001.json 或 data/CommonEvents.json。字典会翻译所有字符串值，避开配置和资源路径。")],
    ["#scanMode", t("Unity、Unreal、Godot 与 Ren’Py"),
      t("Unity 查看 Game_Data/StreamingAssets，Unreal 查看 Content/Localization，Godot 查看翻译目录，Ren’Py 查看 game/tl。仅支持可读的指定格式。"),
      t("只有 .assets、.pak、.pck、.rpa 或 .rpy 时，用屏幕识别或官方导出的表格。")],
    ["#scanMode", t("表格、PO 和字幕"),
      t("CSV/TSV 需要唯一文本列。PO 仅填空的单数条目，跳过 fuzzy。TXT 按行翻译。字幕保留时间和常见标签。"),
      t("Key,SourceString,Comment 只改第二列。请用 UTF-8。遇到占位符错误时先检查原文和服务。")],
    ["#localize", t("单个文件与批量选择"),
      t("单文件另存为新名称。批量扫描在本地完成，勾选后才翻译。勾选匹配项包含全部结果页。"),
      t("先清空选择，再搜索 en.json。翻译前检查总条数，在线服务可能收费。")],
    ["#localizeFolder", t("检查已选文件与译文"),
      t("只看已选文件会清除搜索并显示跨页选择。翻译后展开文件，核对原文与译文样例。"),
      t("如有长句，请在游戏中检查。用术语表缩短常用词，然后从原文件重新创建补丁。")],
    ["#applyPatch", t("安装与验证"),
      t("关闭游戏，仅安装自己生成的补丁。选含 YuuriTVG-package.json 的目录，再选原扫描目录。先在补丁旁备份。"),
      t("扫描的是 data 就再次选择 data。保留备份并在原语言下测试。")],
    ["#restorePatch", t("恢复与版本冲突"),
      t("关闭游戏，选择恢复、YuuriTVG-backup 和原目录。文件变化时操作停止，避免覆盖新版本。"),
      t("多次安装时从最新备份开始。游戏更新后重新扫描，不要编辑清单。")]
  ]],
  ["display", t("调整显示效果"), [
    ["#tryStyle", t("如何预览？"),
      t("输入一句话并切换预览。影院启用字幕。高对比度重设配色。恢复默认样式会重设文字参数。"),
      t("这些设置仅影响叠加。游戏内字体缺字时请查看游戏语言包。")],
    ["[data-config=font]", t("字体、字号、字重与斜体"),
      t("选择支持目标语言的已安装字体。字号 8–150 px 是上限，空间不足时会缩小。加粗更醒目但更占宽。"),
      t("试用 Segoe UI、28 px、半粗。小字难读时关闭斜体。")],
    ["[data-config=text_outline]", t("描边与文字颜色"),
      t("自动模式按背景增强对比。选自定义颜色后使用色块。描边宽度为 1–4 px，过粗会遮住细节。"),
      t("画面明暗交替时试白字、深色描边 2 px。")],
    ["[data-config=inplace_background_mode]", t("原位背景与自动扩展"),
      t("取样使用原文周围的颜色。纯色可遮挡原文。透明会保留原文。扩展可减少缩字，但会占用邻近空间。"),
      t("菜单按钮密集时关闭扩展并居中。背景闪动时用纯色 100%。")],
    ["[data-config=subtitle_width]", t("字幕宽度、留白和对齐"),
      t("最大宽度 40–100% 影响换行。底部留白 0–30% 越大字幕越高。左右对齐也改变默认位置。拖动后以手动位置为准。"),
      t("长句试 84%。挡住底部状态栏时从 6% 提至 15%。")],
    ["#subtitleBgOpacity", t("整体与背景不透明度"),
      t("整体影响文字和背景。背景滑块只改变底色。字幕前景和背景可以分别选色。"),
      t("保留清晰文字时整体设 100%，深色底设 70%。")],
    ["[data-config=language]", t("界面语言、主题与材质"),
      t("语言改变菜单。主题切换深浅。玻璃增加透明感，Fluent 提供较稳定的底色。"),
      t("要改变译文语言，请在控制台更换目标语言。")]
  ]],
  ["services", t("服务、密钥与隐私"), [
    ["#services [data-config=provider]", t("如何选择翻译服务和模型？"),
      t("离线英译越可选已安装的 OPUS。Google 无需密钥但需要网络。Ollama 和 LM Studio 需要先加载本地模型。"),
      t("先用默认模型测试连接。使用本地服务时填入已加载模型的准确名称。")],
    ["#keyProvider", t("保存和更换 API 密钥"),
      t("选密钥所属服务，逐项添加，再按替换密钥。提交会覆盖该服务原有的全部密钥。"),
      t("例如使用 Gemini Vision 时选择 Gemini。离开页面前先保存。不要将密钥填入上下文。")],
    ["#fallback", t("备用服务与费用"),
      t("主服务失败时按列表顺序重试。备用服务也可能收到原文并计费。"),
      t("仅需离线翻译文件时选择 OPUS 并清空备用列表。")]
  ]],
  ["recognition", t("识别、速度和其他输入"), [
    ["[data-config=engine]", t("Windows OCR 或 Gemini Vision？"),
      t("Windows 在本机读字，需要相应语言的 OCR 包。Vision 把所选画面发送给 Gemini，可能计费。"),
      t("仅需菜单翻译时选择 Windows。艺术字难识别时，先缩小选区，再考虑 Vision。")],
    ["[data-config=interval_ms]", t("扫描间隔 (80–10000 ms)"),
      t("间隔越短，扫描越频繁，处理器负担越大。1000 ms 等于 1 秒。"),
      t("从 350 ms 开始。静态菜单试 800 ms，快速对话试 200 ms。")],
    ["[data-config=debounce_ms]", t("画面稳定等待时间 (0–5000 ms)"),
      t("等待可以减少逐字显示时的半句。过长会让翻译出现得晚。"),
      t("默认 180 ms。文字逐字出现时试 350 ms。")],
    ["#threshold", t("变化阈值 (0–64)"),
      t("较低值能发现细微变化，较高值可减少背景动画引起的扫描。0 与 1 同样敏感。"),
      t("先试 3。漏掉数字时调低，反复扫描同一句时逐步调高。")],
    ["[data-config=vertical]", t("竖排文字"),
      t("按竖列读取文字，普通横排请关闭。"),
      t("日文漫画按从右到左的列顺序阅读时开启。")],
    ["[data-config=subtitle_seconds]", t("对话字幕时长 (1–30 秒)"),
      t("控制对话字幕保留时间，不修改字幕文件的时间码。"),
      t("长句可从 5 秒增至 8 秒。新对话可提前替换上一句。")],
    ["[data-engine=luna]", t("LunaTranslator 端口"),
      t("在 Luna 中启用 Network Service，两个程序使用同一端口，然后开始翻译。"),
      t("默认 2333。连接后再触发一句新对白。")],
    ["[data-config=clipboard]", t("翻译剪贴板"),
      t("开启后复制的文字可能发送给翻译服务。复制私人信息前关闭。"),
      t("选择剪贴板与音频，开启剪贴板并开始翻译，再复制 Start game。")],
    ["[data-config=audio]", t("音频翻译与 Groq"),
      t("Groq 接收电脑播放的音频并转写，文本交给翻译服务。需 Groq 密钥。"),
      t("先征得同意并关闭其他音源，再播放一段对白。")]
  ]],
  ["words", t("术语与游戏配置"), [
    ["#term", t("固定名称与术语表"),
      t("输入原文与译文，添加或更新。用完整短句试译，再批量处理。"),
      t("例如 Save game → Lưu trò chơi。不同游戏可保存不同配置。")],
    ["[data-config=context]", t("翻译上下文和语气"),
      t("为支持的模型说明角色关系和语气。上下文可能随请求发出。"),
      t("例如说明主角与同伴是朋友，菜单用短句。")],
    ["#profile", t("保存每个游戏的设置"),
      t("在工作室输入游戏名保存语言、服务、术语、扫描和文字样式。应用配置会替换这些设置并清空备用列表。"),
      t("例如分别保存菜单小字和电影字幕。区域需单独保存。")]
  ]],
  ["areas", t("选择区域与预设"), [
    ["#addArea", t("多个区域与窗口"),
      t("先选游戏窗口，再依次框选最多五个区域。区域越大，处理越慢。"),
      t("分别框选任务提示与对话框，按 Esc 取消正在框选的区域。")],
    ["#presetName", t("保存和复用区域"),
      t("命名当前区域并保存。在相同布局下应用预设。"),
      t("名称中加上分辨率，例如 Menu 1920×1080。改变分辨率后检查位置。")]
  ]],
  ["system", t("系统与快捷键"), [
    ["[data-config=autostart]", t("登录时启动与快捷方式"),
      t("登录时启动会自动打开应用。也可创建桌面快捷方式，按需打开。"),
      t("隐藏会保留后台进程，退出会关闭程序。")],
    ["[data-config=persistent_cache]", t("保留翻译缓存"),
      t("开启后译文会保存在磁盘供下次使用，可减少重复请求。"),
      t("常玩同一游戏可开启。共享电脑处理私人文本时建议关闭。")],
    ["[data-hotkey=hub]", t("更改全局快捷键"),
      t("输入组合键名称，离开输入框即保存。若与游戏冲突，换一组。"),
      t("默认 Ctrl+Alt+T 打开控制台，Alt+C 打开历史。")]
  ]],
  ["history", t("历史记录与导出"), [
    ["#search", t("查找、修订和导出"),
      t("按原文或译文搜索。编辑可将句子送回工作室，也可将词条加入术语表。"),
      t("导出 JSON 可能包含私人文字。清空历史不会恢复游戏文件。")]
  ]]
];}
const normalizeHelp=s=>s.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'').replaceAll('đ','d');
// Related controls share an explanation. F1 returns to the exact control used.
const relatedControls={
  '#filmOpen':'#filmLoad,#filmTranslate,#horizon,#theater *',
  '#readBurned':'#ink,#cropBand',
  '#holdFilm':'#offsetMs,#earlier,#later,#resetOffset',
  '#filmSave':'#transcript *,[data-track]',
  '[data-engine=live]':'#liveSettings *',
  '#source':'#target,#swap,#draft,#translateNow,#speak',
  '#pickWindow':'#choose,#add,[data-engine=windows],[data-cmd=desktop]',
  '#opacity':'[data-config=overlay],[data-mode]',
  '#localize':'#scanResult *,#buildPatch',
  '#tryStyle':'#styleCard *',
  '[data-config=language]':'[data-config=theme],[data-config=material]',
  '[data-config=font]':'[data-config=font_size],[data-config=font_weight],[data-config=font_italic]',
  '[data-config=text_outline]':'[data-config^=outline_],[data-config=inplace_color_mode],[data-config=inplace_text_color]',
  '[data-config=inplace_background_mode]':'[data-config=inplace_expand],[data-config=inplace_background_color],[data-config=inplace_align]',
  '[data-config=subtitle_width]':'[data-config=subtitle_align],[data-config=subtitle_margin_bottom]',
  '#subtitleBgOpacity':'#styleOpacity,#inplaceBgOpacity,[data-config=subtitle_color],[data-config=subtitle_background]',
  '#services [data-config=provider]':'[data-config=provider],[data-config=model],[data-cmd=test]',
  '#keyProvider':'#keyFields input,#saveKeys,#moreKeys,#deleteKeys',
  '#fallback':'#addFallback,#fallbacks button',
  '[data-config=engine]':'[data-engine=vision],[data-engine=stream]',
  '[data-engine=luna]':'[data-config=luna_port],[data-cmd=launch_luna]',
  '#profile':'#saveProfile,#profiles button',
  '#term':'#meaning,#addTerm,#terms button',
  '#presetName':'#savePreset,#presets button',
  '[data-hotkey=hub]':'[data-hotkey]',
  '[data-config=autostart]':'[data-cmd=shortcut]'
};
function guideSelectors(target){return [target,relatedControls[target]].filter(Boolean).join(',');}
function openControl(node){
  const section=node.closest('section');
  showPage(section.id);
  if(section.id==='settings')showCategory(node.closest('#settings > .stack').id);
  if(!node.getClientRects().length&&node.id==='pickWindow')node=document.querySelector('[data-engine=windows]');
  if(!node.getClientRects().length&&section.id==='film')node=$('filmOpen');
  node.scrollIntoView({block:'center'});
  node.focus({preventScroll:true});
}
function renderHelp(){
  const root=$('helpContent'), query=normalizeHelp($('helpSearch').value.trim());
  root.replaceChildren();
  for(const [id,title,items] of topics()){
    const group=element('div','','help-group panel stack pad');
    group.id='guide-'+id;
    group.append(element('h2',title));
    for(const [target,label,what,example] of items){
      const labels=[...all(guideSelectors(target))].map(node=>node.getAttribute('aria-label')||node.labels?.[0]?.firstChild?.textContent||'');
      if(query&&!normalizeHelp([title,label,what,example,...labels].join(' ')).includes(query))continue;
      const details=element('details','','help-item');
      details.dataset.target=target;
      details.open=!!query||!root.children.length&&group.children.length===1;
      const summary=element('summary',label);
      details.append(summary,element('p',what),element('p',example,'example'),action(t('前往此功能')+' →',()=>{
        openControl(details.returnTo?.isConnected?details.returnTo:document.querySelector(target));
      },'link'));
      group.append(details);
    }
    if(group.children.length>1)root.append(group);
  }
  if(!root.children.length)root.append(element('p',t('没有匹配的记录'),'empty hint'));
}
function guide(id,focus){
  $('helpSearch').value='';showPage('help');
  const group=$('guide-'+id);
  const match=focus&&[...all('#helpContent .help-item')].find(el=>focus.matches(guideSelectors(el.dataset.target)));
  const item=match||group.querySelector('details');
  if(match)item.returnTo=focus;
  item.open=true;item.querySelector('summary').focus();item.scrollIntoView({block:'center'});
}
$('helpSearch').oninput=renderHelp;
for(const button of all('[data-guide]'))button.onclick=()=>guide(button.dataset.guide);
for(const category of all('#settings > .stack')){
  const button=action(t('新手指南')+' · F1',()=>guide(category.id),'link');
  button.dataset.helpLink='';category.prepend(button);
}
document.addEventListener('keydown',e=>{
  if(e.key!=='F1'||document.querySelector('dialog[open]'))return;
  e.preventDefault();
  if(page==='help')return $('helpSearch').focus();
  guide(page==='settings'?document.querySelector('#settings > .stack:not([hidden])').id:page==='studio'?'files':page==='film'?'film':page==='history'?'history':'start',document.activeElement);
});
