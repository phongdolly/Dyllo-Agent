/* Dyllo Agent - logic giao dien */
'use strict';

const TAURI = window.__TAURI__ || {};
const invoke = TAURI.core ? TAURI.core.invoke : async () => { throw new Error('Chi chay trong app Dyllo Agent'); };
const listen = TAURI.event ? TAURI.event.listen : async () => {};
let win = null;
try { win = TAURI.window.getCurrentWindow(); } catch (e) { win = null; }

const $ = (s) => document.querySelector(s);
const $$ = (s) => Array.from(document.querySelectorAll(s));
const esc = MD.esc;

/* ------------------------------------------------------------------ */
/* Bieu tuong                                                          */
/* ------------------------------------------------------------------ */
const SVG = {
  check: '<svg viewBox="0 0 16 16"><path d="M3.5 8.5l3 3 6-6.5"/></svg>',
  x: '<svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg>',
  chev: '<svg viewBox="0 0 16 16"><path d="M6 4l4 4-4 4"/></svg>',
  back: '<svg viewBox="0 0 16 16"><path d="M9.5 3.5L5 8l4.5 4.5"/></svg>',
  copy: '<svg viewBox="0 0 16 16"><rect x="5.5" y="5.5" width="8" height="8" rx="1.6"/><path d="M10.5 5.5V4A1.5 1.5 0 0 0 9 2.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/></svg>',
  sparkle: '<svg viewBox="0 0 16 16"><path d="M8 2l1.5 4.5L14 8l-4.5 1.5L8 14l-1.5-4.5L2 8l4.5-1.5z" fill="currentColor" stroke="none"/></svg>',
  folder: '<svg viewBox="0 0 16 16"><path d="M2 4.2c0-.7.5-1.2 1.2-1.2h3l1.4 1.6h5.2c.7 0 1.2.5 1.2 1.2v6c0 .7-.5 1.2-1.2 1.2H3.2c-.7 0-1.2-.5-1.2-1.2z"/></svg>',
  file: '<svg viewBox="0 0 16 16"><path d="M4 2.2h5.2l2.8 2.8v8.8H4z"/><path d="M9 2.2V5h3"/></svg>',
  fileText: '<svg viewBox="0 0 16 16"><path d="M3.5 2.5h6l3 3v8h-9z"/><path d="M6 8h4M6 10.5h4"/></svg>',
  code: '<svg viewBox="0 0 16 16"><path d="M5.5 5L2.5 8l3 3M10.5 5l3 3-3 3M9 3.5L7 12.5"/></svg>',
  globe: '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c2 2 2 9 0 11M8 2.5c-2 2-2 9 0 11"/></svg>',
  image: '<svg viewBox="0 0 16 16"><rect x="2.5" y="3" width="11" height="10" rx="1.8"/><circle cx="6" cy="6.5" r="1"/><path d="M3 11.5l3-3 2.5 2.5 2-1.5 2.5 2"/></svg>',
  data: '<svg viewBox="0 0 16 16"><path d="M3 4.5c0-1 2.2-1.8 5-1.8s5 .8 5 1.8-2.2 1.8-5 1.8-5-.8-5-1.8zM3 4.5v3.5c0 1 2.2 1.8 5 1.8s5-.8 5-1.8V4.5M3 8v3.5c0 1 2.2 1.8 5 1.8s5-.8 5-1.8V8"/></svg>',
  terminal: '<svg viewBox="0 0 16 16"><rect x="2" y="3" width="12" height="10" rx="2"/><path d="M4.5 6.5L6.5 8l-2 1.5M8 10h3"/></svg>',
  list: '<svg viewBox="0 0 16 16"><path d="M3 4h10M3 8h10M3 12h6"/></svg>',
  edit: '<svg viewBox="0 0 16 16"><path d="M9.5 2.5l4 4-7 7-4.5.5.5-4.5z"/></svg>',
  replace: '<svg viewBox="0 0 16 16"><path d="M3 5.5h9l-2.2-2.2M13 10.5H4l2.2 2.2"/></svg>',
  run: '<svg viewBox="0 0 16 16"><path d="M3.5 4.5L7 8l-3.5 3.5M8.5 12h4"/></svg>',
  warn: '<svg viewBox="0 0 16 16"><path d="M8 2.2l6 10.8H2z"/><path d="M8 6.5v3M8 11.4v.2"/></svg>',
  thumbUp: '<svg viewBox="0 0 16 16"><path d="M5.5 7.2V13M5.5 7.2l2.1-4.3c.4-.9 1.9-.7 2 .3l-.3 3h2.9c.9 0 1.5.8 1.3 1.6l-1 3.9c-.2.7-.8 1.1-1.5 1.1H5.5M5.5 7.2H3.6c-.6 0-1.1.5-1.1 1.1v3.6c0 .6.5 1.1 1.1 1.1h1.9"/></svg>',
  thumbDown: '<svg viewBox="0 0 16 16"><path d="M10.5 8.8V3M10.5 8.8l-2.1 4.3c-.4.9-1.9.7-2-.3l.3-3H3.8c-.9 0-1.5-.8-1.3-1.6l1-3.9c.2-.7.8-1.1 1.5-1.1h6.5M10.5 8.8h1.9c.6 0 1.1-.5 1.1-1.1V4.1c0-.6-.5-1.1-1.1-1.1h-1.9"/></svg>',
  retry: '<svg viewBox="0 0 16 16"><path d="M2.8 8a5.2 5.2 0 0 1 9-3.6l1.7 1.8M13.5 2.7v3.5H10M13.2 8a5.2 5.2 0 0 1-9 3.6l-1.7-1.8M2.5 13.3v-3.5H6"/></svg>',
  search: '<svg viewBox="0 0 16 16"><circle cx="7" cy="7" r="4.2"/><path d="M10.2 10.2L13.5 13.5"/></svg>',
  undo: '<svg viewBox="0 0 16 16"><path d="M3 5.5h6.2a3.8 3.8 0 0 1 0 7.6H6.5"/><path d="M5.6 2.8L3 5.5l2.6 2.7"/></svg>'
};

const TOOL_META = {
  list_dir: { label: 'Xem thư mục', cls: 'i-blue', icon: SVG.list },
  read_file: { label: 'Đọc tệp', cls: 'i-purple', icon: SVG.fileText },
  write_file: { label: 'Ghi tệp', cls: 'i-green', icon: SVG.edit },
  replace_in_file: { label: 'Sửa tệp', cls: 'i-amber', icon: SVG.replace },
  search_code: { label: 'Tìm trong mã', cls: 'i-cyan', icon: SVG.search },
  find_files: { label: 'Tìm tệp', cls: 'i-blue', icon: SVG.search },
  move_path: { label: 'Đổi tên/Chuyển', cls: 'i-amber', icon: SVG.replace },
  delete_path: { label: 'Xoá tệp', cls: 'i-pink', icon: SVG.x },
  create_document: { label: 'Tạo Word', cls: 'i-blue', icon: SVG.fileText },
  create_spreadsheet: { label: 'Tạo Excel', cls: 'i-green', icon: SVG.data },
  create_pdf: { label: 'Tạo PDF', cls: 'i-pink', icon: SVG.fileText },
  create_slides: { label: 'Tạo slide', cls: 'i-amber', icon: SVG.image },
  create_image: { label: 'Tạo ảnh', cls: 'i-pink', icon: SVG.image },
  list_chats: { label: 'Danh sách chat', cls: 'i-blue', icon: SVG.list },
  search_chats: { label: 'Tìm trong chat', cls: 'i-cyan', icon: SVG.search },
  read_chat: { label: 'Đọc chat khác', cls: 'i-purple', icon: SVG.fileText },
  run_checks: { label: 'Chạy kiểm tra', cls: 'i-green', icon: SVG.check },
  review_changes: { label: 'Xem lại thay đổi', cls: 'i-blue', icon: SVG.fileText },
  run_command: { label: 'Chạy lệnh', cls: 'i-pink', icon: SVG.run },
  web_search: { label: 'Tìm kiếm web', cls: 'i-cyan', icon: SVG.globe },
  fetch_url: { label: 'Đọc trang web', cls: 'i-cyan', icon: SVG.globe },
  browser_preview: { label: 'Xem thử trang web', cls: 'i-blue', icon: SVG.globe },
  browser_open: { label: 'Mở trình duyệt', cls: 'i-blue', icon: SVG.globe },
  browser_navigate: { label: 'Mở trang (Chrome)', cls: 'i-cyan', icon: SVG.globe },
  browser_click: { label: 'Bấm trên trang', cls: 'i-amber', icon: SVG.globe },
  browser_type: { label: 'Gõ trên trang', cls: 'i-purple', icon: SVG.globe },
  browser_scroll: { label: 'Cuộn trang', cls: 'i-cyan', icon: SVG.globe },
  browser_screenshot: { label: 'Chụp trang web', cls: 'i-pink', icon: SVG.image },
  browser_close: { label: 'Đóng Chrome', cls: 'i-blue', icon: SVG.globe },
  use_skill: { label: 'Dùng kỹ năng', cls: 'i-purple', icon: SVG.sparkle },
  spawn_subagent: { label: 'Agent con', cls: 'i-green', icon: SVG.sparkle },
  start_background_command: { label: 'Chạy nền', cls: 'i-cyan', icon: SVG.run },
  read_background_output: { label: 'Đọc output nền', cls: 'i-cyan', icon: SVG.fileText },
  list_background_commands: { label: 'Lệnh nền', cls: 'i-blue', icon: SVG.list },
  stop_background_command: { label: 'Dừng lệnh nền', cls: 'i-amber', icon: SVG.run },
  send_background_input: { label: 'Gửi input nền', cls: 'i-cyan', icon: SVG.run },
  ask_user: { label: 'Hỏi người dùng', cls: 'i-cyan', icon: SVG.sparkle },
  update_plan: { label: 'Lập kế hoạch', cls: 'i-purple', icon: SVG.list }
};
function toolMeta(name) {
  if (TOOL_META[name]) return TOOL_META[name];
  if (String(name).indexOf('mcp__') === 0) return { label: 'MCP · ' + String(name).slice(5).replace(/__/g, ' / '), cls: 'i-cyan', icon: SVG.globe };
  return { label: name, cls: 'i-purple', icon: SVG.sparkle };
}

const EXT_GROUPS = {
  code: ['py', 'js', 'mjs', 'cjs', 'ts', 'tsx', 'jsx', 'rs', 'go', 'java', 'c', 'h', 'cpp', 'hpp', 'cs', 'rb', 'php', 'swift', 'kt', 'lua', 'sql', 'vue', 'svelte'],
  web: ['html', 'htm', 'css', 'scss', 'sass', 'less'],
  data: ['json', 'yaml', 'yml', 'toml', 'xml', 'csv', 'tsv', 'ini', 'lock'],
  run: ['cmd', 'bat', 'ps1', 'sh', 'bash', 'exe', 'msi'],
  img: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'ico', 'bmp'],
  doc: ['md', 'txt', 'rst', 'pdf', 'doc', 'docx', 'xlsx', 'pptx', 'log']
};

function extOf(name) {
  const i = String(name).lastIndexOf('.');
  return i > 0 ? String(name).slice(i + 1).toLowerCase() : '';
}

function fileIcon(name) {
  const ext = extOf(name);
  if (EXT_GROUPS.code.includes(ext)) return { cls: 'file-ic-code', svg: SVG.code };
  if (EXT_GROUPS.web.includes(ext)) return { cls: 'file-ic-web', svg: SVG.globe };
  if (EXT_GROUPS.img.includes(ext)) return { cls: 'file-ic-img', svg: SVG.image };
  if (EXT_GROUPS.data.includes(ext)) return { cls: 'file-ic-data', svg: SVG.data };
  if (EXT_GROUPS.run.includes(ext)) return { cls: 'file-ic-run', svg: SVG.terminal };
  if (EXT_GROUPS.doc.includes(ext)) return { cls: 'file-ic-doc', svg: SVG.fileText };
  return { cls: 'file-ic-doc', svg: SVG.file };
}

function langFromName(name) {
  const ext = extOf(name);
  const map = {
    py: 'python', js: 'javascript', mjs: 'javascript', cjs: 'javascript', jsx: 'javascript',
    ts: 'typescript', tsx: 'typescript', rs: 'rust', go: 'go', java: 'java', c: 'c', h: 'c',
    cpp: 'cpp', hpp: 'cpp', cs: 'csharp', rb: 'ruby', php: 'php', html: 'html', htm: 'html',
    css: 'css', scss: 'scss', json: 'json', yaml: 'yaml', yml: 'yaml', toml: 'toml',
    xml: 'xml', md: 'markdown', sh: 'bash', bash: 'bash', ps1: 'powershell', bat: 'bat',
    cmd: 'bat', sql: 'sql', vue: 'html', svelte: 'html', java: 'java', kt: 'kotlin'
  };
  return map[ext] || '';
}

/* ------------------------------------------------------------------ */
/* Trang thai                                                          */
/* ------------------------------------------------------------------ */
let settings = { base_url: '', api_key: '', model: '', reasoning: '', root: '', version: '', max_chat_tokens: 0 };
let chats = [];
let currentChatId = null;
let running = false;
let activeChatId = null;
let activeExIndex = -1;
let models = [];
let treeExpanded = new Set();
let treeCache = new Map();
let treeSeq = 0;
let previewPath = null;
let previewContent = '';
let contextChatId = null;
let confirmOpen = false;
let attachments = [];
let mcpServers = {};
let mcpLoaded = false;
let askOpen = false;
const ui = { sidebar: true, panel: true, tab: 'files', webUrl: '' };
const REASON_LEVELS = [
  { value: '', label: 'Mặc định' },
  { value: 'none', label: 'Tắt' },
  { value: 'low', label: 'Thấp' },
  { value: 'high', label: 'Cao' },
  { value: 'max', label: 'Tối đa' }
];
function reasonIndex(v) {
  const i = REASON_LEVELS.findIndex((r) => r.value === (v || ''));
  return i < 0 ? 0 : i;
}
function reasonLabel(v) { return REASON_LEVELS[reasonIndex(v)].label; }

const LS_CHATS = 'dyllo.chats.v1';
const LS_UI = 'dyllo.ui.v1';
const LS_RUN = 'dyllo.autorun';

function loadChats() {
  try {
    const data = JSON.parse(localStorage.getItem(LS_CHATS) || '[]');
    chats = Array.isArray(data) ? data : [];
  } catch (e) { chats = []; }
  chats.forEach((c) => {
    c.exchanges = c.exchanges || [];
    c.apiMessages = c.apiMessages || [];
    c.changes = c.changes || [];
    c.tokens = c.tokens || { in: 0, out: 0 };
  });
}
function saveChatsLocal() {
  try { localStorage.setItem(LS_CHATS, JSON.stringify(chats)); } catch (e) {}
}
function saveChats() {
  saveChatsLocal();
  invoke('store_chats', { chats }).catch(() => {});
}
function normalizeChats(list) {
  (list || []).forEach((c) => {
    c.exchanges = c.exchanges || [];
    c.apiMessages = c.apiMessages || [];
    c.changes = c.changes || [];
    c.tokens = c.tokens || { in: 0, out: 0 };
  });
  return Array.isArray(list) ? list : [];
}
async function syncChatsFromBackend() {
  try {
    const remote = await invoke('load_chats');
    const local = normalizeChats(chats);
    const backend = Array.isArray(remote) ? normalizeChats(remote) : [];
    // Gop chat cu trong localStorage (ban truoc) voi chat trong may chu web.
    const map = new Map();
    for (const c of local) map.set(c.id, c);
    for (const c of backend) {
      const old = map.get(c.id);
      if (!old || (c.updatedAt || 0) >= (old.updatedAt || 0)) map.set(c.id, c);
    }
    chats = Array.from(map.values()).sort((a, b) => (b.updatedAt || 0) - (a.updatedAt || 0));
    if (chats.length || backend.length) {
      saveChatsLocal();
      if (chats.length !== backend.length || chats.some((c) => !backend.some((b) => b.id === c.id))) {
        invoke('store_chats', { chats }).catch(() => {});
      }
      renderAll();
    }
  } catch (e) {}
}
function loadUi() {
  try {
    const p = JSON.parse(localStorage.getItem(LS_UI) || '{}');
    if (typeof p.sidebar === 'boolean') ui.sidebar = p.sidebar;
    if (typeof p.panel === 'boolean') ui.panel = p.panel;
    if (p.tab === 'files' || p.tab === 'changes' || p.tab === 'web') ui.tab = p.tab;
    if (typeof p.webUrl === 'string') ui.webUrl = p.webUrl;
  } catch (e) {}
  $('#app').classList.toggle('sb-collapsed', !ui.sidebar);
  $('#app').classList.toggle('panel-collapsed', !ui.panel);
  syncRail();
}
function syncRail() {
  const p = $('#rail-projects');
  if (p) p.classList.toggle('on', ui.sidebar);
}
function saveUi() {
  try { localStorage.setItem(LS_UI, JSON.stringify(ui)); } catch (e) {}
}

function uid() { return Date.now().toString(36) + Math.random().toString(36).slice(2, 7); }
function basename(p) { return String(p || '').replace(/[\\/]+$/, '').split(/[\\/]/).pop() || String(p || ''); }
function folderLabel(p) { return basename(p).toUpperCase() || 'THƯ MỤC'; }
function currentChat() { return chats.find((c) => c.id === currentChatId) || null; }

function timeAgo(ts) {
  const s = Math.max(0, Math.floor((Date.now() - (ts || 0)) / 1000));
  if (s < 60) return 'vừa xong';
  const m = Math.floor(s / 60);
  if (m < 60) return m + ' phút';
  const h = Math.floor(m / 60);
  if (h < 24) return h + ' giờ';
  const d = Math.floor(h / 24);
  if (d < 30) return d + ' ngày';
  return new Date(ts).toLocaleDateString('vi-VN');
}

function fmtSize(n) {
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(1) + ' KB';
  return (n / 1024 / 1024).toFixed(2) + ' MB';
}

function toast(msg, ms) {
  const t = $('#toast');
  t.textContent = msg;
  t.classList.remove('hidden');
  clearTimeout(toast._t);
  toast._t = setTimeout(() => t.classList.add('hidden'), ms || 2200);
}

async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch (e) {
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand('copy');
      document.body.removeChild(ta);
      return ok;
    } catch (e2) { return false; }
  }
}

/* ------------------------------------------------------------------ */
/* Ve giao dien                                                        */
/* ------------------------------------------------------------------ */
function renderAll() {
  renderTopbar();
  renderSidebar();
  renderMessages();
  renderPanel();
  updateUsage();
  updateComposer();
}

function renderTopbar() {
  const root = settings.root || '';
  $('#top-root').textContent = folderLabel(root);
  $('#hero-root').textContent = folderLabel(root);
  $('#panel-root-name').textContent = folderLabel(root);
  const chat = currentChat();
  $('#top-title').textContent = chat ? chat.title : 'Cuộc trò chuyện mới';
  $('#model-name').textContent = settings.model === 'auto' ? 'Tự động (router)' : (settings.model || 'Chưa chọn model');
  renderReasonUi();
  $('#btn-toggle-panel').classList.toggle('on', ui.panel);
}

function renderReasonUi() {
  const idx = reasonIndex(settings.reasoning);
  const lv = REASON_LEVELS[idx];
  const key = lv.value || 'default';
  const title = $('#reason-title');
  if (title) {
    title.textContent = lv.label;
    title.dataset.level = key;
  }
  const rm = $('#reason-model');
  if (rm) rm.textContent = settings.model === 'auto' ? 'Tự động (router)' : (settings.model || 'Chưa chọn model');
  const slider = $('#reason-slider');
  if (slider) {
    slider.value = String(idx);
    slider.dataset.level = key;
  }
  const ticks = $('#reason-ticks');
  if (ticks) {
    $$('#reason-ticks button').forEach((b) => b.classList.toggle('sel', b.dataset.level === lv.value));
  }
  const pill = $('#model-level');
  if (pill) {
    pill.textContent = lv.label;
    pill.dataset.level = key;
  }
  const sel = $('#set-reason');
  if (sel) sel.value = lv.value;
}

async function setReasoning(value) {
  const v = REASON_LEVELS.some((r) => r.value === value) ? value : '';
  settings.reasoning = v;
  renderReasonUi();
  try {
    await invoke('save_settings', { baseUrl: settings.base_url, apiKey: settings.api_key, model: settings.model, reasoning: v, maxChatTokens: Number(settings.max_chat_tokens || 0) });
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

function chatMatchesQuery(chat, q) {
  if (!q) return true;
  const ql = q.toLowerCase();
  if ((chat.title || '').toLowerCase().includes(ql)) return true;
  for (const ex of (chat.exchanges || [])) {
    if ((ex.user || '').toLowerCase().includes(ql)) return true;
    for (const st of (ex.steps || [])) {
      if (st.type === 'text' && (st.text || '').toLowerCase().includes(ql)) return true;
    }
  }
  for (const m of (chat.apiMessages || [])) {
    if (typeof m.content === 'string' && m.content.toLowerCase().includes(ql)) return true;
  }
  return false;
}

function renderSidebar() {
  const q = ($('#chat-search').value || '').trim().toLowerCase();
  const list = $('#chat-list');
  const rootKey = settings.root || '';
  // Moi thu muc lam viec la mot du an. Hien tat ca du an va cuoc tro chuyen.
  const groups = new Map();
  for (const c of chats) {
    const r = c.root || '';
    if (!groups.has(r)) groups.set(r, { all: [], items: [] });
    const g = groups.get(r);
    g.all.push(c);
    if (!q || chatMatchesQuery(c, q)) g.items.push(c);
  }
  if (!groups.has(rootKey)) groups.set(rootKey, { all: [], items: [] });
  const projects = Array.from(groups.entries()).map(([root, g]) => {
    const last = g.all.reduce((m, c) => Math.max(m, c.updatedAt || 0), 0);
    g.items.sort((a, b) => (b.updatedAt || 0) - (a.updatedAt || 0));
    return { root, items: g.items, count: g.all.length, last, active: root === rootKey };
  }).filter((p) => !q || p.items.length || p.active);
  projects.sort((a, b) => {
    if (a.active !== b.active) return a.active ? -1 : 1;
    return b.last - a.last;
  });
  if (!projects.length || projects.every((p) => !p.count)) {
    list.innerHTML = '<div class="sb-empty">' + (q
      ? 'Không tìm thấy cuộc trò chuyện nào.'
      : 'Chưa có cuộc trò chuyện. Hãy nhắn việc đầu tiên cho Dyllo Agent.') + '</div>';
    return;
  }
  let html = '';
  for (const p of projects) {
    const name = p.root ? basename(p.root) : 'Chưa chọn thư mục';
    html += '<div class="proj-group' + (p.active ? ' active' : '') + '">' +
      '<button class="proj-head" type="button" data-root="' + esc(p.root) + '" title="' +
      esc(p.active ? 'Cuộc trò chuyện mới trong ' + name : 'Mở dự án ' + p.root) + '">' +
      '<span class="pd"></span><span class="ellipsis">' + esc(name) + '</span></button>';
    if (!p.items.length) {
      html += '<div class="proj-empty">' + (q
        ? 'Không có cuộc trò chuyện khớp.'
        : (p.active ? 'Chưa có cuộc trò chuyện trong dự án này.' : '')) + '</div>';
    } else {
      for (const c of p.items) {
        html += '<div class="chat-item' + (c.id === currentChatId ? ' active' : '') + '" data-id="' + esc(c.id) + '">' +
          '<span class="ci-title">' + esc(c.title || 'Cuộc trò chuyện') + '</span>' +
          '<span class="ci-time">' + esc(timeAgo(c.updatedAt)) + '</span></div>';
      }
    }
    html += '</div>';
  }
  list.innerHTML = html;
}

function argSummary(name, args) {
  args = args || {};
  if (name === 'run_command' || name === 'start_background_command') return String(args.command || '');
  if (name === 'create_document' || name === 'create_spreadsheet' || name === 'create_pdf' || name === 'create_slides') return String(args.path || '');
  if (name === 'search_code') return String(args.query || '') + (args.glob ? ' · ' + args.glob : '') + (args.path ? ' · ' + args.path : '');
  if (name === 'find_files') return String(args.pattern || '') + (args.path ? ' · ' + args.path : '');
  if (name === 'move_path') return String(args.path || '') + ' → ' + String(args.new_path || '');
  if (name === 'delete_path') return String(args.path || '');
  if (name === 'create_image') return String(args.path || '') + (args.prompt ? ' · ' + String(args.prompt).slice(0, 40) : '');
  if (name === 'search_chats') return String(args.query || '');
  if (name === 'ask_user') return String(args.question || '').slice(0, 80);
  if (name === 'update_plan') return (Array.isArray(args.items) ? args.items.length : 0) + ' việc';
  if (name === 'send_background_input') return String(args.id || '') + ' · ' + String(args.input || '').slice(0, 40);
  if (name === 'read_chat') return String(args.id || '');
  if (name === 'read_background_output') return String(args.id || '') + (args.wait_seconds ? ' · chờ ' + args.wait_seconds + 's' : '');
  if (name === 'stop_background_command') return String(args.id || '');
  if (name === 'list_dir') return String(args.path || '.');
  if (name === 'read_file') {
    const a = args.start_line ? ':' + args.start_line : '';
    return String(args.path || '') + a;
  }
  if (name === 'web_search') return String(args.query || '');
  if (name === 'fetch_url' || name === 'browser_preview' || name === 'browser_open' || name === 'browser_navigate') return String(args.url || '');
  if (name === 'browser_click') return String(args.selector || args.text || '');
  if (name === 'browser_type') return (args.selector ? String(args.selector) + ' · ' : '') + String(args.text || '').slice(0, 40) + (args.press_enter ? ' · Enter' : '');
  if (name === 'browser_scroll') return String(args.direction || 'down') + ' · ' + String(args.amount || 600) + 'px';
  if (name === 'spawn_subagent') return String(args.task || '').slice(0, 80);
  if (name === 'use_skill') return String(args.name || '');
  return String(args.path || '');
}

function renderSteps(ex, ei) {
  let html = '';
  const steps = ex.steps || [];
  steps.forEach((st, si) => {
    if (st.type === 'reasoning') {
      html += '<div class="card reasoning' + (st.open ? ' open' : '') + '" data-si="' + si + '" data-kind="reasoning">' +
        '<button class="card-head" type="button">' +
        '<span class="r-icon">' + SVG.sparkle.replace('<svg ', '<svg width="14" height="14" ') + '</span>' +
        '<span class="card-title">Suy nghĩ của Dyllo Agent</span>' +
        '<span class="chev">' + SVG.chev + '</span>' +
        '</button>' +
        '<div class="card-body"><div class="reasoning-text">' + esc(st.text) + '</div></div></div>';
      return;
    }
    if (st.type === 'tool') {
      const meta = toolMeta(st.name);
      let status = '';
      if (st.status === 'running') status = '<span class="spin"></span>';
      else if (st.ok) status = '<span class="tool-status ok">' + SVG.check + '</span>';
      else status = '<span class="tool-status err">' + SVG.x + '</span>';
      const dur = st.status !== 'running' && typeof st.duration === 'number'
        ? '<span class="tool-dur">' + (st.duration < 0.05 ? '' : st.duration.toFixed(st.duration < 1 ? 2 : 1) + 's') + '</span>'
        : '';
      html += '<div class="card tool' + (st.open ? ' open' : '') + '" data-si="' + si + '" data-kind="tool">' +
        '<button class="card-head" type="button">' +
        '<span class="tool-icon ' + meta.cls + '">' + meta.icon + '</span>' +
        '<span class="tool-name">' + esc(meta.label) + '</span>' +
        '<span class="tool-arg">' + esc(argSummary(st.name, st.args)) + '</span>' +
        dur + status +
        '<span class="chev">' + SVG.chev + '</span>' +
        '</button>' +
        '<div class="card-body">';
      if (st.name === 'run_command' || st.name === 'start_background_command') {
        html += '<div class="tool-section-label">LỆNH</div><pre class="tool-pre">' + esc(String((st.args || {}).command || '')) + '</pre>';
      } else {
        html += '<div class="tool-section-label">THAM SỐ</div><pre class="tool-pre">' + esc(JSON.stringify(st.args || {}, null, 2)) + '</pre>';
      }
      if (st.result != null) {
        html += '<div class="tool-section-label">KẾT QUẢ</div><pre class="tool-pre' + (st.ok ? '' : ' err') + '">' + esc(String(st.result)) + '</pre>';
      } else if (st.status === 'running') {
        html += '<div class="tool-run"><span class="spin" style="width:13px;height:13px;border:2px solid rgba(62,139,255,.25);border-top-color:var(--accent-2);border-radius:50%;display:inline-block;animation:spin .7s linear infinite"></span>Đang chạy…</div>';
      }
      html += '</div></div>';
      return;
    }
    if (st.type === 'text') {
      html += '<div class="md">' + MD.render(st.text) + '</div>';
    }
  });
  return html;
}

function answerText(ex) {
  const steps = (ex && ex.steps) || [];
  const texts = steps.filter((s) => s.type === 'text' && (s.text || '').trim());
  const finals = texts.filter((s) => s.final);
  if (finals.length) return finals[finals.length - 1].text.trim();
  return texts.map((s) => s.text.trim()).join('\n\n');
}

function fmtTok(n) {
  n = Number(n) || 0;
  if (n >= 1e6) return (n / 1e6).toFixed(2) + 'M';
  if (n >= 1000) return (n / 1000).toFixed(1) + 'k';
  return String(n);
}
function fmtUsd(v) {
  if (typeof v !== 'number' || !isFinite(v)) return '';
  if (v === 0) return '$0';
  if (v < 0.01) return '$' + v.toFixed(6);
  return '$' + v.toFixed(4);
}
function chatTotal(chat) {
  let i = 0, o = 0, c = 0, any = false, hasCost = false;
  for (const ex of ((chat && chat.exchanges) || [])) {
    if (!ex.tokens) continue;
    any = true;
    i += ex.tokens.in || 0;
    o += ex.tokens.out || 0;
    if (typeof ex.tokens.cost_usd === 'number') { c += ex.tokens.cost_usd; hasCost = true; }
  }
  if (!any && chat && chat.tokens) {
    const t = chat.tokens;
    return { in: t.in || 0, out: t.out || 0, cost: typeof t.cost_usd === 'number' ? t.cost_usd : null };
  }
  return { in: i, out: o, cost: hasCost ? c : null };
}
function renderPlan(items) {
  const list = Array.isArray(items) ? items : [];
  if (!list.length) return '';
  const done = list.filter((x) => (x.status || 'pending') === 'done').length;
  let h = '<div class="plan-card"><div class="plan-head"><span class="plan-title">Kế hoạch</span><span class="plan-count">' + done + '/' + list.length + '</span></div><div class="plan-list">';
  for (const it of list) {
    const st = ['done', 'in_progress', 'pending'].includes(it.status) ? it.status : 'pending';
    const ic = st === 'done' ? SVG.check : (st === 'in_progress' ? '<span class="plan-dot"></span>' : '');
    h += '<div class="plan-item ' + st + '"><span class="plan-ic">' + ic + '</span><span class="plan-text">' + esc(it.title || '') + '</span></div>';
  }
  return h + '</div></div>';
}

function renderExchange(ex, ei) {
  const chat = currentChat();
  const isLast = !!chat && ei === chat.exchanges.length - 1;
  const pending = !ex.done && !ex.error;
  const badge = pending ? '<span class="badge">Đang làm việc</span>' : (ex.stopped ? '<span class="badge">Đã dừng</span>' : '');
  const modelTag = ex.model ? '<span class="route-tag" title="Model đã dùng">' + esc(ex.model) + '</span>' : '';
  let html = '<div class="exchange" data-ex="' + ei + '">';
  let attHtml = '';
  if (ex.attachments && ex.attachments.length) {
    attHtml = '<div class="bubble-files">';
    for (const a of ex.attachments) {
      if (a.kind === 'image' && a.thumb) {
        attHtml += '<div class="bubble-file image" title="' + esc(a.name) + '"><img src="' + a.thumb + '" alt="' + esc(a.name) + '"></div>';
      } else {
        const ic = a.kind === 'folder' ? SVG.folder : SVG.fileText;
        attHtml += '<div class="bubble-file" title="' + esc(a.name) + '"><span class="bf-ic">' + ic + '</span><span class="ellipsis">' + esc(a.name) + '</span></div>';
      }
    }
    attHtml += '</div>';
    if (ex.user) attHtml = '<div>' + esc(ex.user) + '</div>' + attHtml;
  }
  html += '<div class="msg-user"><div class="bubble">' + (attHtml || esc(ex.user)) + '</div></div>';
  html += '<div class="msg-assistant"><div class="assistant-avatar"><img src="logo-mark.png" alt="Dyllo"></div><div class="assistant-body">';
  html += '<div class="assistant-name">Dyllo Agent' + badge + modelTag + '</div>';
  html += renderSteps(ex, ei);
  if (pending) {
    html += '<div class="thinking"><span class="dots"><i></i><i></i><i></i></span><span>Dyllo Agent đang suy nghĩ…</span></div>';
  }
  if (ex.error) {
    html += '<div class="msg-error">' + SVG.warn + '<div>' + esc(ex.error) + '</div></div>';
  }
  html += '</div></div>';
  const answer = answerText(ex);
  const hasText = !!answer;
  const canRetry = isLast && !running && !!ex.user && !(ex.attachments && ex.attachments.length);
  if (isLast && ex.done && !ex.error && !ex.stopped && ex.suggestions && ex.suggestions.length) {
    html += '<div class="sugg-row">';
    for (const s of ex.suggestions) {
      html += '<button class="sugg-chip" type="button" data-prompt="' + esc(s) + '" title="Gửi gợi ý này">' +
        SVG.check.replace('<svg ', '<svg width="13" height="13" ') + '<span>' + esc(s) + '</span></button>';
    }
    html += '</div>';
  }
  if (ex.done) {
    const dur = (ex.durationMs || 0) / 1000;
    const hasChanges = chat && chat.changes && chat.changes.length;
    const fb = ex.feedback || '';
    const tokenFoot = ex.tokens
      ? ' · ' + fmtTok(ex.tokens.in) + ' vào · ' + fmtTok(ex.tokens.out) + ' ra' + (typeof ex.tokens.cost_usd === 'number' ? ' · ≈ ' + fmtUsd(ex.tokens.cost_usd) : '')
      : '';
    let acts = '';
    if (hasText) {
      acts += '<button class="ans-btn' + (fb === 'up' ? ' active' : '') + '" data-act="fb-up" type="button" title="Câu trả lời tốt">' + SVG.thumbUp + '</button>' +
        '<button class="ans-btn down' + (fb === 'down' ? ' active' : '') + '" data-act="fb-down" type="button" title="Câu trả lời chưa tốt">' + SVG.thumbDown + '</button>';
    }
    if (canRetry) acts += '<button class="ans-btn" data-act="retry" type="button" title="Trả lời lại">' + SVG.retry + '</button>';
    if (hasText) acts += '<button class="ans-btn" data-act="copy-answer" type="button" title="Sao chép câu trả lời">' + SVG.copy + '</button>';
    html += '<div class="msg-footer">' + (acts ? '<div class="ans-actions">' + acts + '</div>' : '') +
      '<span>' + (dur >= 0.1 ? dur.toFixed(1) + ' giây' : 'xong') + tokenFoot + '</span>' +
      (hasChanges ? '<button class="link-btn" data-act="view-changes" type="button">Xem thay đổi →</button>' : '') +
      (ex.undoId && !ex.undone ? '<button class="link-btn undo-link" data-act="undo" type="button" title="Khôi phục các tệp về trước lượt này">' + SVG.undo + ' Hoàn tác thay đổi tệp</button>' : '') +
      (ex.undone ? '<span class="undone-tag">Đã hoàn tác tệp</span>' : '') +
      '</div>';
  }
  html += '</div>';
  return html;
}

function renderMessages(pin) {
  const sc = $('#chat-scroll');
  const near = sc.scrollHeight - sc.scrollTop - sc.clientHeight < 160;
  const chat = currentChat();
  const hero = $('#hero');
  const box = $('#messages');
  if (!chat || !chat.exchanges.length) {
    hero.classList.remove('hidden');
    box.innerHTML = '';
    sc.scrollTop = 0;
    return;
  }
  hero.classList.add('hidden');
  let html = '';
  if (chat.plan && chat.plan.length) html += renderPlan(chat.plan);
  chat.exchanges.forEach((ex, i) => { html += renderExchange(ex, i); });
  box.innerHTML = html;
  if (pin || near) sc.scrollTop = sc.scrollHeight;
}

function updateUsage() {
  const chat = currentChat();
  const t = chatTotal(chat);
  $('#usage-value').textContent = fmtTok(t.in) + ' vào · ' + fmtTok(t.out) + ' ra';
  const costEl = $('#usage-cost');
  if (costEl) {
    if (typeof t.cost === 'number') {
      costEl.textContent = 'Chi phí ước tính: ' + fmtUsd(t.cost);
      costEl.classList.remove('hidden');
    } else {
      costEl.classList.add('hidden');
    }
  }
}

function updateComposer() {
  const btn = $('#btn-send');
  const input = $('#input');
  btn.classList.toggle('stop', running);
  btn.title = running ? 'Dừng' : 'Gửi (Enter)';
  btn.disabled = !running && !input.value.trim() && !attachments.length;
}

/* ---------------- Bang ben phai ---------------- */
async function loadDir(path) {
  if (treeCache.has(path)) return treeCache.get(path);
  try {
    const res = await invoke('list_dir', { path });
    treeCache.set(path, res || []);
    return res || [];
  } catch (e) {
    treeCache.set(path, []);
    return [];
  }
}

async function renderTree() {
  const seq = ++treeSeq;
  const body = $('#panel-body');
  const build = async (path) => {
    const entries = await loadDir(path);
    let html = '';
    for (const e of entries) {
      if (e.is_dir) {
        const open = treeExpanded.has(e.path);
        html += '<button class="tree-row' + (open ? ' open' : '') + '" type="button" data-dir="' + esc(e.path) + '">' +
          '<span class="tw">' + SVG.chev + '</span>' +
          '<span class="fi folder-ic">' + SVG.folder + '</span>' +
          '<span class="fname">' + esc(e.name) + '</span></button>';
        if (open) html += '<div class="tree-children">' + (await build(e.path)) + '</div>';
      } else {
        const fi = fileIcon(e.name);
        html += '<button class="tree-row" type="button" data-file="' + esc(e.path) + '" title="' + esc(e.path) + '">' +
          '<span class="tw"></span>' +
          '<span class="fi ' + fi.cls + '">' + fi.svg + '</span>' +
          '<span class="fname">' + esc(e.name) + '</span>' +
          '<span class="fsize">' + fmtSize(e.size || 0) + '</span></button>';
      }
    }
    return html || '<div class="tree-empty">(trống)</div>';
  };
  const html = await build('');
  if (seq !== treeSeq || previewPath || ui.tab !== 'files') return;
  body.innerHTML = html;
}

function renderChanges() {
  const chat = currentChat();
  const changes = (chat && chat.changes) || [];
  const body = $('#panel-body');
  if (!changes.length) {
    body.innerHTML = '<div class="changes-empty">Chưa có thay đổi nào.<br>Khi Dyllo Agent ghi hoặc sửa tệp, tệp sẽ hiện ở đây.</div>';
    return;
  }
  const add = changes.reduce((a, c) => a + (c.added || 0), 0);
  const rem = changes.reduce((a, c) => a + (c.removed || 0), 0);
  let html = '<div class="changes-head"><b>' + changes.length + ' tệp</b> đã thay đổi trong cuộc trò chuyện này · ' +
    '<span class="plus">+' + add + '</span> <span class="minus">−' + rem + '</span></div>';
  for (const c of changes) {
    const fi = fileIcon(c.path);
    const parts = c.path.split('/');
    const name = parts.pop();
    const dir = parts.length ? '<small> · ' + esc(parts.join('/')) + '</small>' : '';
    html += '<button class="change-row" type="button" data-file="' + esc(c.path) + '" title="' + esc(c.path) + '">' +
      '<span class="fi ' + fi.cls + '">' + fi.svg + '</span>' +
      '<span class="cpath">' + esc(name) + dir + '</span>' +
      '<span class="plus">+' + (c.added || 0) + '</span>' +
      '<span class="minus">−' + (c.removed || 0) + '</span></button>';
  }
  body.innerHTML = html;
}

const ARTIFACT_EXTS = ['docx', 'xlsx', 'pptx', 'pdf'];
function isArtifactPath(path) {
  const i = String(path || '').lastIndexOf('.');
  return i > 0 && ARTIFACT_EXTS.includes(String(path).slice(i + 1).toLowerCase());
}

const IMAGE_EXTS = ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp'];
function isImagePath(path) {
  const i = String(path || '').lastIndexOf('.');
  return i > 0 && IMAGE_EXTS.includes(String(path).slice(i + 1).toLowerCase());
}

async function renderPreview() {
  const body = $('#panel-body');
  const path = previewPath;
  if (isImagePath(path)) {
    body.innerHTML = '<div class="preview"><div class="preview-head">' +
      '<button class="icon-btn sm" type="button" data-act="back-preview" title="Quay lại">' + SVG.back + '</button>' +
      '<span class="pname" title="' + esc(path) + '">' + esc(path) + '</span>' +
      '</div><div class="preview-meta">Đang tải ảnh…</div><div class="preview-image"></div></div>';
    let res;
    try {
      res = await invoke('read_image_file', { path });
    } catch (e) {
      if (previewPath === path) {
        const meta = body.querySelector('.preview-meta');
        if (meta) meta.textContent = String(e && e.message ? e.message : e);
      }
      return;
    }
    if (previewPath !== path) return;
    const meta = body.querySelector('.preview-meta');
    if (meta) meta.textContent = 'Ảnh · ' + fmtSize(res.size || 0);
    const host = body.querySelector('.preview-image');
    if (host) {
      const img = document.createElement('img');
      img.src = res.data_url || '';
      img.alt = path;
      host.appendChild(img);
    }
    previewContent = '';
    return;
  }
  if (isArtifactPath(path)) {
    body.innerHTML = '<div class="preview"><div class="preview-head">' +
      '<button class="icon-btn sm" type="button" data-act="back-preview" title="Quay lại">' + SVG.back + '</button>' +
      '<span class="pname" title="' + esc(path) + '">' + esc(path) + '</span>' +
      '</div><div class="preview-meta">Đang tải bản xem trước…</div><div class="preview-doc"></div></div>';
    let res;
    try {
      res = await invoke('preview_document', { path });
    } catch (e) {
      if (previewPath === path) {
        const meta = body.querySelector('.preview-meta');
        if (meta) meta.textContent = String(e && e.message ? e.message : e);
      }
      return;
    }
    if (previewPath !== path) return;
    const meta = body.querySelector('.preview-meta');
    if (meta) meta.textContent = ({ docx: 'Tài liệu Word · xem trước', xlsx: 'Bảng tính Excel · xem trước', pptx: 'Bài trình chiếu · xem trước', pdf: 'Tài liệu PDF · xem trước' })[res.kind] || 'Xem trước';
    const host = body.querySelector('.preview-doc');
    if (host) {
      const frame = document.createElement('iframe');
      frame.className = 'doc-frame';
      frame.setAttribute('sandbox', '');
      frame.srcdoc = res.html || '';
      host.appendChild(frame);
    }
    previewContent = '';
    return;
  }
  body.innerHTML = '<div class="preview"><div class="preview-head">' +
    '<button class="icon-btn sm" type="button" data-act="back-preview" title="Quay lại">' + SVG.back + '</button>' +
    '<span class="pname" title="' + esc(path) + '">' + esc(path) + '</span>' +
    '<button class="mini-btn" type="button" data-act="copy-preview" title="Sao chép nội dung">' + SVG.copy + '</button>' +
    '</div><div class="preview-meta">Đang tải…</div></div>';
  let data;
  try {
    data = await invoke('read_text_file', { path });
  } catch (e) {
    const meta = body.querySelector('.preview-meta');
    if (meta) meta.textContent = String(e);
    return;
  }
  if (previewPath !== path) return;
  if (data.binary) {
    body.innerHTML = '<div class="preview"><div class="preview-head">' +
      '<button class="icon-btn sm" type="button" data-act="back-preview" title="Quay lại">' + SVG.back + '</button>' +
      '<span class="pname">' + esc(path) + '</span></div>' +
      '<div class="changes-empty">Tệp nhị phân (' + fmtSize(data.size || 0) + '), không xem trước được.</div></div>';
    previewContent = '';
    return;
  }
  previewContent = data.content || '';
  const lang = langFromName(path);
  const lines = previewContent.split('\n');
  const code = lines.map((l, i) => '<span class="ln">' + (i + 1) + '</span>' + MD.highlight(l, lang)).join('\n');
  let html = '<div class="preview"><div class="preview-head">' +
    '<button class="icon-btn sm" type="button" data-act="back-preview" title="Quay lại">' + SVG.back + '</button>' +
    '<span class="pname" title="' + esc(path) + '">' + esc(path) + '</span>' +
    '<button class="mini-btn" type="button" data-act="copy-preview" title="Sao chép nội dung">' + SVG.copy + '</button>' +
    '</div>' +
    '<div class="preview-meta">' + (data.lines || lines.length) + ' dòng · ' + fmtSize(data.size || 0) +
    (data.truncated ? ' · đã cắt bớt' : '') + '</div>' +
    '<div class="preview-code"><pre>' + code + '</pre></div>' +
    (data.truncated ? '<div class="preview-note">Tệp lớn, chỉ hiện phần đầu.</div>' : '') +
    '</div>';
  body.innerHTML = html;
}

function normalizeWebUrl(u) {
  let s = String(u || '').trim();
  if (!s) return '';
  if (!/^https?:\/\//i.test(s)) s = 'http://' + s;
  return s;
}
function renderWebPreview() {
  const body = $('#panel-body');
  const url = normalizeWebUrl(ui.webUrl || '');
  body.innerHTML = '<div class="web-preview">' +
    '<div class="web-bar">' +
      '<input id="web-url" type="text" placeholder="http://127.0.0.1:3000" spellcheck="false" autocomplete="off" value="' + esc(url) + '">' +
      '<button class="btn primary sm" type="button" data-act="web-go">Mở</button>' +
      '<button class="mini-btn" type="button" data-act="web-reload" title="Tải lại">↻</button>' +
    '</div>' +
    (url
      ? '<iframe class="web-frame" src="' + esc(url) + '" title="Xem trước trang web"></iframe>'
      : '<div class="changes-empty">Nhập địa chỉ trang web đang chạy (ví dụ http://127.0.0.1:3000) rồi bấm Mở.<br>Khi Dyllo Agent gọi browser_preview, trang sẽ tự hiện ở đây.</div>') +
    '</div>';
}
function openWebTab(url) {
  ui.webUrl = normalizeWebUrl(url);
  ui.panel = true;
  ui.tab = 'web';
  previewPath = null;
  $('#app').classList.remove('panel-collapsed');
  saveUi();
  renderTopbar();
  renderPanel();
}
function renderPanel() {
  if (!ui.panel) return;
  $$('.ptab').forEach((t) => t.classList.toggle('active', t.dataset.tab === ui.tab));
  if (ui.tab === 'web') {
    renderWebPreview();
  } else if (ui.tab === 'changes') {
    renderChanges();
  } else if (previewPath) {
    renderPreview();
  } else {
    renderTree();
  }
}

let panelTimer = null;
function refreshPanelSoon() {
  treeCache.clear();
  clearTimeout(panelTimer);
  panelTimer = setTimeout(() => { if (ui.panel && ui.tab !== 'web') renderPanel(); }, 120);
}

function showChangesTab() {
  ui.panel = true;
  ui.tab = 'changes';
  previewPath = null;
  $('#app').classList.remove('panel-collapsed');
  saveUi();
  renderTopbar();
  renderPanel();
}

function openPreview(path) {
  previewPath = path;
  ui.tab = 'files';
  if (!ui.panel) {
    ui.panel = true;
    $('#app').classList.remove('panel-collapsed');
    saveUi();
  }
  renderTopbar();
  renderPanel();
}

/* ------------------------------------------------------------------ */
/* Menu model                                                          */
/* ------------------------------------------------------------------ */
async function refreshModels(force, silent) {
  if (models.length && !force) return models;
  try {
    const list = await invoke('fetch_models');
    models = Array.isArray(list) ? list : [];
    if (!silent) toast('Đã tải ' + models.length + ' model');
  } catch (e) {
    if (!silent) toast(String(e && e.message ? e.message : e), 3200);
  }
  return models;
}

function renderModelMenu() {
  const box = $('#model-list');
  if (!models.length) {
    box.innerHTML = '<div class="popup-empty">Chưa có danh sách model.<br>Bấm nút tải lại ở trên để lấy từ máy chủ, hoặc nhập model trong Cài đặt.</div>';
    return;
  }
  let html = '';
  const autoSel = settings.model === 'auto';
  html += '<button class="popup-item' + (autoSel ? ' sel' : '') + '" type="button" data-model="auto">' +
    '<span class="ellipsis">Tự động (router) — chọn model theo việc</span>' +
    (autoSel ? '<span class="tick">' + SVG.check + '</span>' : '') + '</button>';
  for (const m of models) {
    const sel = m === settings.model;
    html += '<button class="popup-item' + (sel ? ' sel' : '') + '" type="button" data-model="' + esc(m) + '">' +
      '<span class="ellipsis">' + esc(m) + '</span>' +
      (sel ? '<span class="tick">' + SVG.check + '</span>' : '') + '</button>';
  }
  box.innerHTML = html;
}

function toggleModelMenu(force) {
  const menu = $('#model-menu');
  const show = typeof force === 'boolean' ? force : menu.classList.contains('hidden');
  menu.classList.toggle('hidden', !show);
  if (show) {
    renderReasonUi();
    renderModelMenu();
    refreshModels(false, true).then(renderModelMenu);
  }
}

async function selectModel(name) {
  settings.model = name;
  try {
    await invoke('save_settings', { baseUrl: settings.base_url, apiKey: settings.api_key, model: name, reasoning: settings.reasoning || '', maxChatTokens: Number(settings.max_chat_tokens || 0) });
  } catch (e) { toast(String(e)); }
  renderTopbar();
  renderReasonUi();
  renderModelMenu();
  toggleModelMenu(false);
  toast('Đã chọn model ' + name);
}

/* ------------------------------------------------------------------ */
/* Hop thoai                                                           */
/* ------------------------------------------------------------------ */
function showConfirm(command) {
  confirmOpen = true;
  $('#confirm-cmd').textContent = command;
  $('#confirm-overlay').classList.remove('hidden');
}
function hideConfirm() {
  confirmOpen = false;
  $('#confirm-overlay').classList.add('hidden');
}

function showAsk(question, options) {
  askOpen = true;
  $('#ask-question').textContent = question || '';
  const box = $('#ask-options');
  box.innerHTML = '';
  for (const o of (Array.isArray(options) ? options : [])) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'ask-opt';
    b.textContent = o;
    b.onclick = () => sendAskAnswer(o);
    box.appendChild(b);
  }
  const inp = $('#ask-input');
  inp.value = '';
  $('#ask-overlay').classList.remove('hidden');
  setTimeout(() => inp.focus(), 40);
}
function hideAsk() {
  askOpen = false;
  const ov = $('#ask-overlay');
  if (ov) ov.classList.add('hidden');
}
function sendAskAnswer(text) {
  if (!askOpen) return;
  hideAsk();
  invoke('answer_question', { answer: text || '' }).catch(() => {});
}

function askText(title, value) {
  return new Promise((resolve) => {
    const ov = $('#prompt-overlay');
    $('#prompt-title').textContent = title;
    const input = $('#prompt-input');
    input.value = value || '';
    ov.classList.remove('hidden');
    setTimeout(() => { input.focus(); input.select(); }, 30);
    const done = (v) => { ov.classList.add('hidden'); $('#prompt-ok').onclick = null; $('#prompt-cancel').onclick = null; input.onkeydown = null; resolve(v); };
    $('#prompt-ok').onclick = () => done(input.value.trim() || null);
    $('#prompt-cancel').onclick = () => done(null);
    input.onkeydown = (e) => {
      if (e.key === 'Enter') done(input.value.trim() || null);
      if (e.key === 'Escape') done(null);
    };
  });
}

function askConfirm(title, text, okLabel) {
  return new Promise((resolve) => {
    const ov = $('#alert-overlay');
    $('#alert-title').textContent = title;
    $('#alert-text').textContent = text || '';
    $('#alert-ok').textContent = okLabel || 'Xoá';
    ov.classList.remove('hidden');
    const done = (v) => { ov.classList.add('hidden'); $('#alert-ok').onclick = null; $('#alert-cancel').onclick = null; resolve(v); };
    $('#alert-ok').onclick = () => done(true);
    $('#alert-cancel').onclick = () => done(false);
  });
}

let webInfo = { running: false, local: '', lan: '', token: '', tunnel: '', tunnel_on: false, tunnel_status: '', tunnel_error: '', serveo_register: '' };
function renderWebInfo() {
  const box = $('#web-info');
  if (!box) return;
  if (!webInfo.running) {
    box.innerHTML = 'Máy chủ web đang tắt.';
    return;
  }
  const on = !!webInfo.tunnel_on || !!webInfo.tunnel;
  let h = '<div class="web-row"><b>Trên máy này:</b> <code>' + esc(webInfo.local) + '</code></div>';
  if (webInfo.lan) h += '<div class="web-row"><b>Cùng Wi-Fi (điện thoại):</b> <code>' + esc(webInfo.lan) + '</code></div>';
  if (webInfo.tunnel) h += '<div class="web-row"><b>Từ xa (mạng khác, 4G):</b> <code>' + esc(webInfo.tunnel + '/t/' + webInfo.token) + '</code></div>';
  if (on && webInfo.tunnel_status === 'restarting') h += '<div class="web-row web-dim">Serveo đang bật lại liên kết…</div>';
  if (on && webInfo.tunnel_error) h += '<div class="web-row web-err"><b>Serveo lỗi:</b> ' + esc(webInfo.tunnel_error) + ' App đang tự thử lại.</div>';
  if (!on && !webInfo.tunnel) h += '<div class="web-row web-dim">Từ xa: chưa bật. Bấm “Bật truy cập từ xa” (miễn phí, không cần tài khoản).</div>';
  if (webInfo.serveo_register) h += '<div class="web-row web-dim">Muốn tên cố định? Bấm “Đăng ký Serveo” (1 lần, miễn phí), đăng nhập Google/GitHub rồi thêm khóa. Xong thì tắt và bật lại truy cập từ xa. App tự bật lại liên kết khi Serveo hết hạn (~30 phút).</div>';
  box.innerHTML = h;
  const tb = $('#tunnel-toggle');
  if (tb && !tb.disabled) tb.textContent = on ? 'Tắt truy cập từ xa' : 'Bật truy cập từ xa (miễn phí)';
  const sr = $('#serveo-reg');
  if (sr) sr.classList.toggle('hidden', !webInfo.serveo_register);
}
async function refreshWebInfo() {
  try { webInfo = await invoke('server_info'); } catch (e) {}
  renderWebInfo();
}
function fillModelSelect(selected) {
  const sel = $('#set-model');
  if (!sel) return;
  const cur = selected || sel.value || settings.model || 'auto';
  const opts = ['auto'];
  for (const m of models) if (m && !opts.includes(m)) opts.push(m);
  if (cur && !opts.includes(cur)) opts.push(cur);
  sel.innerHTML = opts.map((m) => '<option value="' + esc(m) + '">' +
    (m === 'auto' ? 'Tự động (router) — chọn model theo việc' : esc(m)) + '</option>').join('');
  sel.value = opts.includes(cur) ? cur : 'auto';
}
let updateInfo = null;
function renderUpdateUi(state, msg) {
  const st = $('#upd-status');
  const ib = $('#upd-install');
  if (!st || !ib) return;
  st.className = 'web-row web-dim';
  if (msg) {
    st.textContent = msg;
    st.className = 'web-row ' + (state || 'web-dim');
  }
  const has = !!(updateInfo && updateInfo.has_update);
  ib.classList.toggle('hidden', !has);
  if (has) ib.textContent = 'Tải và cài bản ' + (updateInfo.latest || 'mới');
}
async function checkUpdateNow(manual) {
  if (manual) renderUpdateUi('', 'Đang kiểm tra bản mới…');
  try {
    const r = await invoke('check_update');
    updateInfo = r || null;
    if (updateInfo && updateInfo.has_update) {
      renderUpdateUi('web-ok', 'Có bản mới v' + updateInfo.latest + ' (bạn đang dùng v' + (updateInfo.current || settings.version || '') + ').');
    } else {
      renderUpdateUi('web-dim', 'Bạn đang dùng bản mới nhất (v' + (settings.version || (updateInfo && updateInfo.current) || '') + ').');
    }
  } catch (e) {
    updateInfo = null;
    renderUpdateUi('web-bad', 'Không kiểm tra được bản mới: ' + String(e && e.message ? e.message : e));
  }
}
const MCP_PRESETS = {
  github: { name: 'github', command: 'npx', args: ['-y', '@modelcontextprotocol/server-github'], env: { GITHUB_PERSONAL_ACCESS_TOKEN: '' } },
  browser: { name: 'playwright', command: 'npx', args: ['-y', '@playwright/mcp@latest'], env: {} },
  filesystem: { name: 'filesystem', command: 'npx', args: ['-y', '@modelcontextprotocol/server-filesystem'], env: {} }
};
function mcpArgsText(args) { return (Array.isArray(args) ? args : []).map((a) => String(a)).join('\n'); }
function mcpEnvText(env) { return Object.keys(env || {}).map((k) => k + '=' + String(env[k] == null ? '' : env[k])).join('\n'); }
function renderMcpList() {
  const box = $('#mcp-list');
  if (!box) return;
  const names = Object.keys(mcpServers).filter((n) => mcpServers[n] && typeof mcpServers[n] === 'object');
  if (!names.length) {
    box.innerHTML = '<div class="mcp-empty">Chưa có server MCP nào. Chọn mẫu ở dưới hoặc tự thêm.</div>';
    return;
  }
  names.sort();
  let html = '';
  for (const name of names) {
    const cfg = mcpServers[name];
    const off = !!cfg.disabled;
    const cmd = [cfg.command || ''].concat(Array.isArray(cfg.args) ? cfg.args : []).join(' ');
    html += '<div class="mcp-row' + (off ? ' off' : '') + '">' +
      '<input type="checkbox" data-mcp-toggle="' + esc(name) + '" title="Bật/tắt server" ' + (off ? '' : 'checked') + '>' +
      '<div class="mcp-info"><div class="mcp-name">' + esc(name) + (off ? '<span class="mcp-off-tag">đang tắt</span>' : '') + '</div>' +
      '<div class="mcp-cmd" title="' + esc(cmd) + '">' + esc(cmd || '(chưa có lệnh)') + '</div></div>' +
      '<button class="mini-btn" type="button" data-mcp-edit="' + esc(name) + '">Sửa</button>' +
      '<button class="mini-btn danger" type="button" data-mcp-del="' + esc(name) + '">Xoá</button>' +
      '</div>';
  }
  box.innerHTML = html;
}
function fillMcpForm(name, cfg) {
  cfg = cfg || {};
  $('#mcp-name').value = name || '';
  $('#mcp-command').value = cfg.command || '';
  $('#mcp-args').value = mcpArgsText(cfg.args);
  $('#mcp-env').value = mcpEnvText(cfg.env);
  const msg = $('#mcp-msg');
  if (msg) msg.textContent = name ? 'Đang sửa "' + name + '" — bấm “Thêm / cập nhật server” để lưu.' : '';
}
async function loadMcp() {
  try {
    const r = await invoke('get_mcp_servers');
    mcpServers = (r && r.servers && typeof r.servers === 'object') ? r.servers : {};
    mcpLoaded = true;
  } catch (e) {
    mcpServers = {};
    mcpLoaded = false;
  }
  renderMcpList();
}
async function persistMcp(successMsg) {
  if (!mcpLoaded) { toast('Chưa đọc được cấu hình MCP.', 3200); return; }
  try {
    await invoke('save_mcp_servers', { servers: mcpServers });
    if (successMsg) toast(successMsg);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 4000);
  }
}
function readMcpForm() {
  const name = ($('#mcp-name').value || '').trim();
  const command = ($('#mcp-command').value || '').trim();
  if (!name) return { err: 'Nhập tên server MCP.' };
  if (!/^[A-Za-z0-9_-]{1,40}$/.test(name)) return { err: 'Tên chỉ dùng chữ, số, dấu _ hoặc - (tối đa 40 ký tự).' };
  if (!command) return { err: 'Nhập lệnh chạy server (ví dụ npx).' };
  const args = ($('#mcp-args').value || '').split(/\r?\n/).map((x) => x.trim()).filter(Boolean);
  const env = {};
  for (const line of ($('#mcp-env').value || '').split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const i = t.indexOf('=');
    if (i <= 0) continue;
    env[t.slice(0, i).trim()] = t.slice(i + 1).trim();
  }
  return { name, cfg: { command, args, env } };
}
function fillSettingsForm() {
  $('#set-base').value = settings.base_url || '';
  $('#set-key').value = settings.api_key || '';
  fillModelSelect(settings.model);
  $('#set-reason').value = settings.reasoning || '';
  const mt = $('#set-max-tokens');
  if (mt) mt.value = String(Number(settings.max_chat_tokens || 0) || 0);
  const au = $('#set-autostart');
  if (au) au.checked = !!settings.autostart;
  const st = $('#set-status');
  st.textContent = 'Chưa kiểm tra kết nối.';
  st.className = '';
}
function openSettings() {
  fillSettingsForm();
  $('#settings-overlay').classList.remove('hidden');
  refreshWebInfo();
  loadMcp();
  checkUpdateNow(false);
  setTimeout(() => $('#set-base').focus(), 40);
  refreshModels(false, true).then(() => {
    if (!$('#settings-overlay').classList.contains('hidden')) {
      const sel = $('#set-model');
      fillModelSelect(sel ? sel.value : settings.model);
      const st = $('#set-status');
      if (models.length && st && st.className !== 'bad') {
        st.className = 'ok';
        st.textContent = 'Đã kết nối. Có ' + models.length + ' model.';
      }
    }
  });
}
function closeSettings() {
  $('#settings-overlay').classList.add('hidden');
}

async function fetchModelsInSettings() {
  const st = $('#set-status');
  st.className = '';
  st.textContent = 'Đang kiểm tra kết nối…';
  const baseUrl = $('#set-base').value.trim();
  const apiKey = $('#set-key').value.trim();
  const model = $('#set-model').value.trim();
  const reasoning = $('#set-reason').value;
  try {
    await invoke('save_settings', { baseUrl, apiKey, model, reasoning, maxChatTokens: Number(settings.max_chat_tokens || 0) });
    settings.base_url = baseUrl;
    settings.api_key = apiKey;
    settings.model = model;
    settings.reasoning = reasoning;
    renderReasonUi();
    const list = await invoke('fetch_models');
    models = Array.isArray(list) ? list : [];
    fillModelSelect(model || models[0] || 'auto');
    st.className = 'ok';
    st.textContent = 'Đã kết nối. Có ' + models.length + ' model.';
  } catch (e) {
    st.className = 'bad';
    st.textContent = 'Lỗi: ' + String(e && e.message ? e.message : e);
  }
}

async function saveSettings() {
  const baseUrl = $('#set-base').value.trim();
  const apiKey = $('#set-key').value.trim();
  const model = $('#set-model').value.trim();
  const reasoning = $('#set-reason').value;
  const maxTokens = Math.max(0, Math.floor(Number(($('#set-max-tokens') || {}).value || 0) || 0));
  if (!apiKey) { toast('Nhập API Key trước khi lưu.'); return; }
  if (!model) { toast('Chọn model trước khi lưu.'); return; }
  try {
    await invoke('save_settings', { baseUrl, apiKey, model, reasoning, maxChatTokens: maxTokens });
    settings.base_url = baseUrl;
    settings.api_key = apiKey;
    settings.model = model;
    settings.reasoning = reasoning;
    settings.max_chat_tokens = maxTokens;
    closeSettings();
    renderTopbar();
    updateComposer();
    toast('Đã lưu cài đặt');
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

/* ------------------------------------------------------------------ */
/* Thao tac chat                                                       */
/* ------------------------------------------------------------------ */
function newChat() {
  currentChatId = null;
  previewPath = null;
  attachments = [];
  renderAttachments();
  renderAll();
  $('#input').focus();
}

async function openChat(id) {
  const chat = chats.find((c) => c.id === id);
  if (!chat) return;
  if (chat.root && chat.root !== settings.root) {
    try {
      settings.root = await invoke('set_root', { path: chat.root });
      treeCache.clear();
      treeExpanded.clear();
    } catch (e) {
      toast(String(e && e.message ? e.message : e), 3200);
      return;
    }
  }
  currentChatId = id;
  previewPath = null;
  attachments = [];
  renderAttachments();
  toggleModelMenu(false);
  toggleAttachMenu(false);
  renderAll();
}

async function openProject(root) {
  if ((root || '') === (settings.root || '')) {
    if (root) newChat();
    return;
  }
  try {
    const r = await invoke('set_root', { path: root });
    settings.root = r;
    treeCache.clear();
    treeExpanded.clear();
    previewPath = null;
    attachments = [];
    renderAttachments();
    currentChatId = null;
    toggleModelMenu(false);
    toggleAttachMenu(false);
    renderAll();
    $('#input').focus();
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

async function pickWorkspace() {
  try {
    const picked = await invoke('pick_directory');
    if (!picked) return;
    const root = await invoke('set_root', { path: picked });
    settings.root = root;
    treeCache.clear();
    treeExpanded.clear();
    previewPath = null;
    attachments = [];
    renderAttachments();
    // Doi thu muc thi khong giu cuoc tro chuyen cua thu muc cu.
    const cur = currentChat();
    if (cur && (cur.root || '') !== root) currentChatId = null;
    renderAll();
    toast('Thư mục làm việc: ' + basename(root));
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

async function onSend() {
  if (running) {
    invoke('stop_agent');
    return;
  }
  const input = $('#input');
  const rawText = input.value.trim();
  if (!rawText && !attachments.length) return;
  const atts = attachments.slice();
  const text = rawText || 'Hãy xem các tệp đính kèm.';
  if (!settings.api_key) { toast('Chưa có API Key. Mở Cài đặt để nhập.'); openSettings(); return; }
  if (!settings.model) { toast('Chưa chọn model. Mở Cài đặt để chọn model.'); openSettings(); return; }

  let chat = currentChat();
  if (chat && (chat.root || '') !== (settings.root || '')) chat = null;
  if (chat) {
    const used = chatTotal(chat);
    const limit = Number(settings.max_chat_tokens || 0);
    if (limit > 0 && (used.in + used.out) >= limit) {
      toast('Đã đạt giới hạn token của phiên (' + fmtTok(limit) + '). Tăng giới hạn trong Cài đặt hoặc mở cuộc trò chuyện mới.', 6000);
      return;
    }
  }
  if (!chat) {
    chat = {
      id: uid(),
      title: (rawText || (atts[0] && atts[0].name) || text).replace(/\s+/g, ' ').slice(0, 60),
      root: settings.root,
      createdAt: Date.now(),
      updatedAt: Date.now(),
      exchanges: [],
      apiMessages: [],
      tokens: { in: 0, out: 0 },
      changes: []
    };
    chats.unshift(chat);
    currentChatId = chat.id;
  }
  await beginExchange(chat, rawText, atts, chat.apiMessages || []);
}

async function beginExchange(chat, rawText, atts, history) {
  const input = $('#input');
  const text = rawText || 'Hãy xem các tệp đính kèm.';
  input.value = '';
  autoGrow();
  attachments = [];
  renderAttachments();
  const ex = {
    user: rawText,
    attachments: atts.map((a) => ({ name: a.name, kind: a.kind, thumb: a.thumb || '' })),
    steps: [], done: false, error: null, stopped: false, startedAt: Date.now(), durationMs: 0,
    suggestions: [], feedback: null, undoId: '', undone: false, tokens: null
  };
  chat.exchanges.push(ex);
  chat.updatedAt = Date.now();
  running = true;
  activeChatId = chat.id;
  activeExIndex = chat.exchanges.length - 1;
  saveChats();
  renderTopbar();
  renderSidebar();
  renderMessages(true);
  updateComposer();
  try {
    await invoke('send_message', { text, history: history || [], attachments: atts.map((a) => ({ name: a.name, kind: a.kind, path: a.path || '', data_url: a.data_url || '' })), autoApprove: $('#auto-run').checked, chatId: chat.id });
  } catch (e) {
    ex.error = String(e && e.message ? e.message : e);
    ex.done = true;
    running = false;
    saveChats();
    renderMessages();
    updateComposer();
  }
  input.focus();
}

function rebuildHistory(chat, upto) {
  const out = [];
  for (let i = 0; i < upto; i++) {
    const ex = chat.exchanges[i];
    if (!ex || !ex.done || ex.error) continue;
    if (ex.user) out.push({ role: 'user', content: ex.user });
    const ans = answerText(ex);
    if (ans) out.push({ role: 'assistant', content: ans });
  }
  return out;
}

async function retryExchange(ei) {
  if (running) return;
  const chat = currentChat();
  if (!chat || ei !== chat.exchanges.length - 1) return;
  const ex = chat.exchanges[ei];
  if (!ex || !ex.user || (ex.attachments && ex.attachments.length)) return;
  const history = rebuildHistory(chat, ei);
  chat.exchanges.splice(ei, 1);
  chat.apiMessages = history;
  await beginExchange(chat, ex.user, [], history);
}

function handleEvent(ev) {
  if (!ev || !ev.type) return;
  const chat = chats.find((c) => c.id === activeChatId);
  const ex = chat && chat.exchanges[activeExIndex];
  if (ev.type === 'confirm_request') {
    if (ev.chat_id && activeChatId && ev.chat_id !== activeChatId) return;
    showConfirm(ev.command);
    return;
  }
  if (ev.type === 'ask_request') {
    if (ev.chat_id && activeChatId && ev.chat_id !== activeChatId) return;
    showAsk(ev.question || '', ev.options || []);
    return;
  }
  if (ev.type === 'web_preview') {
    if (ev.chat_id && activeChatId && ev.chat_id !== activeChatId) return;
    openWebTab(ev.url || '');
    return;
  }
  if (ev.type === 'update') {
    updateInfo = { has_update: true, latest: ev.latest || '', url: ev.url || '', current: settings.version || '' };
    if (!$('#settings-overlay').classList.contains('hidden')) {
      renderUpdateUi('web-ok', 'Có bản mới v' + updateInfo.latest + ' (bạn đang dùng v' + (settings.version || '') + ').');
    }
    toast('Có bản mới v' + updateInfo.latest + '. Mở Cài đặt để tải và cài.', 9000);
    return;
  }
  if (ev.type === 'tunnel') {
    if (typeof ev.on === 'boolean') webInfo.tunnel_on = ev.on;
    if (typeof ev.url === 'string' && (ev.url || !ev.on)) webInfo.tunnel = ev.url;
    if (typeof ev.status === 'string') webInfo.tunnel_status = ev.status;
    if (typeof ev.error === 'string') webInfo.tunnel_error = ev.error;
    renderWebInfo();
    if (ev.notify && ev.message) toast(ev.message, 9000);
    return;
  }
  if (ev.chat_id && activeChatId && ev.chat_id !== activeChatId) return;
  if (!chat || !ex) return;
  switch (ev.type) {
    case 'reasoning':
      ex.steps.push({ type: 'reasoning', text: ev.text || '' });
      break;
    case 'assistant':
      ex.steps.push({ type: 'text', text: ev.text || '', final: !!ev.final });
      break;
    case 'tool_start':
      ex.steps.push({ type: 'tool', id: ev.id, name: ev.name, args: ev.args || {}, status: 'running' });
      break;
    case 'tool_end': {
      let t = ex.steps.find((s) => s.type === 'tool' && s.id === ev.id);
      if (!t) {
        for (let i = ex.steps.length - 1; i >= 0; i--) {
          if (ex.steps[i].type === 'tool' && ex.steps[i].status === 'running') { t = ex.steps[i]; break; }
        }
      }
      if (t) {
        t.status = ev.ok ? 'done' : 'error';
        t.ok = !!ev.ok;
        t.result = ev.result;
        t.duration = ev.duration;
        if (ev.args) t.args = ev.args;
      }
      break;
    }
    case 'usage': {
      const cost = typeof ev.cost_usd === 'number' ? ev.cost_usd : null;
      ex.tokens = { in: ev.tokens_in || 0, out: ev.tokens_out || 0, cost_usd: cost };
      const tt = chatTotal(chat);
      chat.tokens = { in: tt.in, out: tt.out, cost_usd: tt.cost };
      updateUsage();
      break;
    }
    case 'plan':
      chat.plan = Array.isArray(ev.items) ? ev.items : [];
      saveChats();
      break;
    case 'file_changed': {
      chat.changes = chat.changes || [];
      const old = chat.changes.find((c) => c.path === ev.path);
      if (old) {
        old.added += ev.added || 0;
        old.removed += ev.removed || 0;
      } else {
        chat.changes.push({ path: ev.path, added: ev.added || 0, removed: ev.removed || 0 });
      }
      refreshPanelSoon();
      break;
    }
    case 'artifact': {
      chat.changes = chat.changes || [];
      if (!chat.changes.find((c) => c.path === ev.path)) chat.changes.push({ path: ev.path, added: 0, removed: 0 });
      refreshPanelSoon();
      openPreview(ev.path);
      break;
    }
    case 'tree_changed':
      refreshPanelSoon();
      break;
    case 'undo_ready':
      ex.undoId = ev.id || '';
      break;
    case 'history_compacted':
      toast('Đã nén lịch sử trò chuyện để tiết kiệm token.', 4000);
      break;
    case 'route':
      if (!ev.failed) ex.model = ev.model || '';
      break;
    case 'suggestions':
      ex.suggestions = Array.isArray(ev.items) ? ev.items.slice(0, 4) : [];
      saveChats();
      break;
    case 'history':
      chat.apiMessages = ev.messages || [];
      saveChats();
      break;
    case 'error':
      ex.error = ev.message || 'Lỗi không xác định';
      ex.done = true;
      break;
    case 'stopped':
      ex.stopped = true;
      hideAsk();
      break;
    case 'done':
      hideConfirm();
      hideAsk();
      running = false;
      ex.done = true;
      ex.durationMs = Date.now() - ex.startedAt;
      chat.updatedAt = Date.now();
      saveChats();
      renderSidebar();
      updateComposer();
      refreshPanelSoon();
      break;
  }
  renderMessages();
}

/* ------------------------------------------------------------------ */
/* Gan su kien                                                         */
/* ------------------------------------------------------------------ */
/* ------------------------------------------------------------------ */
/* Tep dinh kem                                                        */
/* ------------------------------------------------------------------ */
function makeThumb(dataUrl) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const max = 240;
        const scale = Math.min(1, max / Math.max(img.width, img.height || 1));
        const c = document.createElement('canvas');
        c.width = Math.max(1, Math.round(img.width * scale));
        c.height = Math.max(1, Math.round(img.height * scale));
        c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
        resolve(c.toDataURL('image/jpeg', 0.72));
      } catch (e) { resolve(''); }
    };
    img.onerror = () => resolve('');
    img.src = dataUrl;
  });
}

async function addAttachmentPath(path) {
  try {
    const d = await invoke('describe_attachment', { path });
    const att = {
      id: uid(),
      name: d.name,
      kind: d.kind,
      path: d.path || path,
      size: d.size || 0,
      file_count: d.file_count || 0,
      thumb: '',
      data_url: ''
    };
    if (d.kind === 'image' && d.data_url) att.thumb = await makeThumb(d.data_url);
    attachments.push(att);
    renderAttachments();
    updateComposer();
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

async function addPastedImage(file) {
  if ((file.size || 0) > 8 * 1024 * 1024) { toast('Ảnh quá lớn (tối đa 8 MB).'); return; }
  let dataUrl = '';
  try {
    dataUrl = await new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result || ''));
      r.onerror = () => reject(new Error('Không đọc được ảnh từ bộ nhớ tạm.'));
      r.readAsDataURL(file);
    });
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
    return;
  }
  if (!dataUrl) return;
  const now = new Date();
  const p2 = (n) => String(n).padStart(2, '0');
  const ext = ((file.type || 'image/png').split('/')[1] || 'png').replace('jpeg', 'jpg');
  const name = 'anh-' + now.getFullYear() + p2(now.getMonth() + 1) + p2(now.getDate()) + '-' + p2(now.getHours()) + p2(now.getMinutes()) + p2(now.getSeconds()) + '.' + ext;
  const att = { id: uid(), name, kind: 'image', path: '', size: file.size || 0, thumb: await makeThumb(dataUrl), data_url: dataUrl };
  attachments.push(att);
  renderAttachments();
  updateComposer();
  toast('Đã dán ảnh vào tin nhắn');
}

function renderAttachments() {
  const strip = $('#attach-strip');
  if (!attachments.length) {
    strip.classList.add('hidden');
    strip.innerHTML = '';
    return;
  }
  strip.classList.remove('hidden');
  let html = '';
  for (const a of attachments) {
    let ic;
    if (a.kind === 'image' && a.thumb) ic = '<img class="att-thumb" src="' + a.thumb + '" alt="">';
    else if (a.kind === 'folder') ic = '<span class="att-ic">' + SVG.folder + '</span>';
    else ic = '<span class="att-ic">' + SVG.fileText + '</span>';
    const sub = a.kind === 'folder' ? (a.file_count + ' tệp') : (a.kind === 'image' ? 'ảnh' : fmtSize(a.size || 0));
    html += '<div class="att-chip" data-id="' + esc(a.id) + '" title="' + esc(a.name) + '">' + ic +
      '<div class="att-meta"><span class="att-name ellipsis">' + esc(a.name) + '</span><span class="att-sub">' + esc(sub) + '</span></div>' +
      '<button class="att-x" type="button" title="Bỏ đính kèm">' + SVG.x + '</button></div>';
  }
  strip.innerHTML = html;
}

function toggleAttachMenu(force) {
  const menu = $('#attach-menu');
  const show = typeof force === 'boolean' ? force : menu.classList.contains('hidden');
  menu.classList.toggle('hidden', !show);
  if (show) {
    const r = $('#btn-attach').getBoundingClientRect();
    menu.style.left = Math.round(r.left) + 'px';
    menu.style.top = Math.round(r.top - menu.offsetHeight - 8) + 'px';
  }
}

async function pickAttachFiles() {
  try {
    const paths = await invoke('pick_files');
    for (const p of (paths || [])) await addAttachmentPath(p);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

async function pickAttachFolder() {
  try {
    const p = await invoke('pick_attach_folder');
    if (p) await addAttachmentPath(p);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

function autoGrow() {
  const input = $('#input');
  input.style.height = 'auto';
  input.style.height = Math.min(input.scrollHeight, 190) + 'px';
}

function bindUi() {
  /* Thanh tieu de */
  if (win) {
    $('#win-min').onclick = () => win.minimize();
    $('#win-max').onclick = () => win.toggleMaximize();
    $('#win-close').onclick = () => win.close();
  }
  $('#titlebar').ondblclick = () => { if (win) win.toggleMaximize(); };

  /* Thanh ben */
  const toggleSidebar = () => {
    ui.sidebar = !ui.sidebar;
    $('#app').classList.toggle('sb-collapsed', !ui.sidebar);
    syncRail();
    saveUi();
  };
  $('#btn-new').onclick = newChat;
  $('#btn-workspace').onclick = pickWorkspace;
  $('#btn-folder').onclick = pickWorkspace;
  $('#btn-settings-2').onclick = openSettings;
  $('#rail-toggle').onclick = toggleSidebar;
  $('#rail-new').onclick = newChat;
  $('#rail-projects').onclick = () => {
    if (!ui.sidebar) {
      ui.sidebar = true;
      $('#app').classList.remove('sb-collapsed');
      saveUi();
      syncRail();
    }
    $('#chat-search').focus();
    $('#chat-search').select();
  };
  $('#rail-settings').onclick = openSettings;
  $('#chat-search').oninput = renderSidebar;
  $('#panel-body').addEventListener('keydown', (e) => {
    if (e.target && e.target.id === 'web-url' && e.key === 'Enter') {
      e.preventDefault();
      ui.webUrl = normalizeWebUrl(e.target.value);
      previewPath = null;
      saveUi();
      renderPanel();
    }
  });

  $('#chat-list').onclick = (e) => {
    const head = e.target.closest('.proj-head');
    if (head) { openProject(head.dataset.root); return; }
    const item = e.target.closest('.chat-item');
    if (item) openChat(item.dataset.id);
  };
  $('#chat-list').oncontextmenu = (e) => {
    const item = e.target.closest('.chat-item');
    if (!item) return;
    e.preventDefault();
    contextChatId = item.dataset.id;
    const menu = $('#ctx-menu');
    menu.classList.remove('hidden');
    const w = 176, h = 84;
    menu.style.left = Math.min(e.clientX, window.innerWidth - w - 8) + 'px';
    menu.style.top = Math.min(e.clientY, window.innerHeight - h - 8) + 'px';
  };
  $('#ctx-menu').onclick = async (e) => {
    const btn = e.target.closest('button');
    if (!btn) return;
    $('#ctx-menu').classList.add('hidden');
    const chat = chats.find((c) => c.id === contextChatId);
    if (!chat) return;
    if (btn.dataset.act === 'rename') {
      const name = await askText('Đổi tên cuộc trò chuyện', chat.title || '');
      if (name) {
        chat.title = name;
        saveChats();
        renderSidebar();
        renderTopbar();
      }
    } else if (btn.dataset.act === 'delete') {
      const ok = await askConfirm('Xoá cuộc trò chuyện?', '“' + (chat.title || 'Cuộc trò chuyện') + '” sẽ bị xoá khỏi lịch sử. Bạn không thể hoàn tác.', 'Xoá');
      if (ok) {
        chats = chats.filter((c) => c.id !== chat.id);
        if (currentChatId === chat.id) { currentChatId = null; previewPath = null; }
        saveChats();
        renderAll();
        toast('Đã xoá cuộc trò chuyện');
      }
    }
  };
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#ctx-menu') && !e.target.closest('#chat-list')) $('#ctx-menu').classList.add('hidden');
    if (!e.target.closest('#model-menu') && !e.target.closest('#btn-model')) toggleModelMenu(false);
    if (!e.target.closest('#attach-menu') && !e.target.closest('#btn-attach')) toggleAttachMenu(false);
  });

  /* Thanh tren */
  $('#btn-toggle-sb').onclick = toggleSidebar;
  $('#btn-toggle-panel').onclick = () => {
    ui.panel = !ui.panel;
    $('#app').classList.toggle('panel-collapsed', !ui.panel);
    saveUi();
    renderTopbar();
    if (ui.panel) renderPanel();
  };
  $('#btn-close-panel').onclick = () => {
    ui.panel = false;
    $('#app').classList.add('panel-collapsed');
    saveUi();
    renderTopbar();
  };
  $('#btn-refresh-tree').onclick = async () => {
    treeCache.clear();
    const root = settings.root;
    if (!root) return;
    previewPath = null;
    renderPanel();
    toast('Đã tải lại thư mục');
  };
  $$('.ptab').forEach((t) => {
    t.onclick = () => {
      ui.tab = t.dataset.tab;
      previewPath = null;
      saveUi();
      renderPanel();
    };
  });

  /* Noi dung chat */
  $('#hero').onclick = (e) => {
    const btn = e.target.closest('.suggest');
    if (!btn) return;
    $('#input').value = btn.dataset.prompt || '';
    autoGrow();
    updateComposer();
    onSend();
  };
  $('#messages').onclick = async (e) => {
    const chip = e.target.closest('.sugg-chip');
    if (chip) {
      if (running) return;
      $('#input').value = chip.dataset.prompt || '';
      autoGrow();
      updateComposer();
      onSend();
      return;
    }
    const fbBtn = e.target.closest('[data-act="fb-up"], [data-act="fb-down"]');
    if (fbBtn) {
      const exEl = fbBtn.closest('.exchange');
      const ch = currentChat();
      const ex = ch && ch.exchanges[+exEl.dataset.ex];
      if (ex) {
        const val = fbBtn.dataset.act === 'fb-up' ? 'up' : 'down';
        ex.feedback = ex.feedback === val ? null : val;
        saveChats();
        renderMessages();
        if (ex.feedback === 'up') toast('Cảm ơn bạn! Đã đánh dấu câu trả lời tốt.');
        else if (ex.feedback === 'down') toast('Đã ghi nhận. Bấm Trả lời lại nếu muốn Dyllo Agent làm lại.');
        else toast('Đã bỏ đánh giá');
      }
      return;
    }
    const retryBtn = e.target.closest('[data-act="retry"]');
    if (retryBtn) {
      const exEl = retryBtn.closest('.exchange');
      await retryExchange(+exEl.dataset.ex);
      return;
    }
    const copyAns = e.target.closest('[data-act="copy-answer"]');
    if (copyAns) {
      const exEl = copyAns.closest('.exchange');
      const ch = currentChat();
      const ex = ch && ch.exchanges[+exEl.dataset.ex];
      const ok = await copyText(ex ? answerText(ex) : '');
      toast(ok ? 'Đã sao chép câu trả lời' : 'Không sao chép được');
      return;
    }
    const copyBtn = e.target.closest('.cb-copy');
    if (copyBtn) {
      const block = copyBtn.closest('.codeblock');
      const code = block ? block.querySelector('pre').textContent : '';
      const ok = await copyText(code);
      copyBtn.textContent = ok ? 'Đã chép' : 'Lỗi chép';
      setTimeout(() => { copyBtn.textContent = 'Sao chép'; }, 1300);
      return;
    }
    const head = e.target.closest('.card-head');
    if (head) {
      const card = head.closest('.card');
      card.classList.toggle('open');
      const exEl = card.closest('.exchange');
      if (exEl) {
        const ex = (currentChat() || { exchanges: [] }).exchanges[+exEl.dataset.ex];
        const st = ex && ex.steps && ex.steps[+card.dataset.si];
        if (st) st.open = card.classList.contains('open');
      }
      return;
    }
    const undoBtn = e.target.closest('[data-act="undo"]');
    if (undoBtn) {
      const exEl = undoBtn.closest('.exchange');
      const ch = currentChat();
      const ex = ch && ch.exchanges[+exEl.dataset.ex];
      if (!ex || !ex.undoId || ex.undone) return;
      try {
        const res = await invoke('undo_changes', { id: ex.undoId });
        ex.undone = true;
        const done = new Set([].concat(res && res.restored ? res.restored : [], res && res.removed ? res.removed : []));
        ch.changes = (ch.changes || []).filter((c) => !done.has(c.path));
        previewPath = null;
        treeCache.clear();
        saveChats();
        renderMessages();
        renderPanel();
        toast('Đã hoàn tác thay đổi tệp của lượt này.');
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 4500);
      }
      return;
    }
    const viewBtn = e.target.closest('[data-act="view-changes"]');
    if (viewBtn) { showChangesTab(); }
  };

  /* Bang ben phai */
  $('#panel-body').onclick = async (e) => {
    const dirBtn = e.target.closest('[data-dir]');
    if (dirBtn) {
      const p = dirBtn.dataset.dir;
      if (treeExpanded.has(p)) treeExpanded.delete(p); else treeExpanded.add(p);
      treeSeq++;
      renderTreePreserveScroll();
      return;
    }
    const fileBtn = e.target.closest('[data-file]');
    if (fileBtn) { openPreview(fileBtn.dataset.file); return; }
    const back = e.target.closest('[data-act="back-preview"]');
    if (back) { previewPath = null; renderPanel(); return; }
    const copyP = e.target.closest('[data-act="copy-preview"]');
    if (copyP) {
      const ok = await copyText(previewContent);
      toast(ok ? 'Đã sao chép nội dung tệp' : 'Không sao chép được');
      return;
    }
    const webGo = e.target.closest('[data-act="web-go"]');
    if (webGo) {
      const inp = $('#web-url');
      ui.webUrl = normalizeWebUrl(inp ? inp.value : '');
      previewPath = null;
      saveUi();
      renderPanel();
      return;
    }
    const webReload = e.target.closest('[data-act="web-reload"]');
    if (webReload) {
      const f = $('.web-frame');
      if (f) f.src = f.src; else renderPanel();
    }
  };

  /* O nhap */
  const input = $('#input');
  input.addEventListener('input', () => { autoGrow(); updateComposer(); });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      if ($('#model-menu') && !$('#model-menu').classList.contains('hidden')) return;
      e.preventDefault();
      onSend();
    }
  });
  $('#btn-send').onclick = onSend;

  /* Dinh kem */
  $('#btn-attach').onclick = (e) => { e.stopPropagation(); toggleAttachMenu(); };
  $('#attach-menu').onclick = (e) => {
    const btn = e.target.closest('button');
    if (!btn) return;
    toggleAttachMenu(false);
    if (btn.dataset.act === 'files') pickAttachFiles();
    else if (btn.dataset.act === 'folder') pickAttachFolder();
  };
  $('#attach-strip').onclick = (e) => {
    const x = e.target.closest('.att-x');
    if (!x) return;
    const chip = x.closest('.att-chip');
    if (!chip) return;
    attachments = attachments.filter((a) => a.id !== chip.dataset.id);
    renderAttachments();
    updateComposer();
  };
  document.addEventListener('paste', (e) => {
    if (!$('#settings-overlay').classList.contains('hidden')) return;
    if (!$('#prompt-overlay').classList.contains('hidden')) return;
    if ($('#ask-overlay') && !$('#ask-overlay').classList.contains('hidden')) return;
    const cd = e.clipboardData;
    if (!cd) return;
    const files = [];
    for (const it of Array.from(cd.items || [])) {
      if (it.kind === 'file') {
        const f = it.getAsFile();
        if (f && /^image\//i.test(f.type)) files.push(f);
      }
    }
    if (!files.length) return;
    e.preventDefault();
    files.forEach((f) => { addPastedImage(f); });
  });

  /* Menu model + muc suy luan */
  $('#btn-model').onclick = (e) => { e.stopPropagation(); toggleModelMenu(); };
  const reasonSlider = $('#reason-slider');
  reasonSlider.addEventListener('input', () => {
    setReasoning(REASON_LEVELS[+reasonSlider.value].value);
  });
  $('#reason-ticks').onclick = (e) => {
    const btn = e.target.closest('button[data-level]');
    if (btn) setReasoning(btn.dataset.level);
  };
  $('#model-refresh').onclick = async () => {
    models = [];
    await refreshModels(true, false);
    renderModelMenu();
  };
  $('#model-list').onclick = (e) => {
    const item = e.target.closest('.popup-item');
    if (item) selectModel(item.dataset.model);
  };

  /* Xac nhan lenh */
  $('#confirm-allow').onclick = () => { hideConfirm(); invoke('answer_confirm', { ok: true }); };
  $('#confirm-deny').onclick = () => { hideConfirm(); invoke('answer_confirm', { ok: false }); };

  /* Hoi nguoi dung */
  $('#ask-skip').onclick = () => sendAskAnswer('');
  $('#ask-send').onclick = () => sendAskAnswer(($('#ask-input').value || '').trim());
  $('#ask-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      sendAskAnswer((e.target.value || '').trim());
    }
  });

  /* Cai dat */
  $('#settings-close').onclick = closeSettings;
  $('#settings-cancel').onclick = closeSettings;
  $('#settings-save').onclick = saveSettings;
  $('#set-key-toggle').onclick = () => {
    const k = $('#set-key');
    const show = k.type === 'password';
    k.type = show ? 'text' : 'password';
    $('#set-key-toggle').textContent = show ? 'Ẩn' : 'Hiện';
  };
  $('#set-fetch').onclick = fetchModelsInSettings;
  const au = $('#set-autostart');
  if (au) au.onchange = async () => {
    au.disabled = true;
    try {
      const on = await invoke('set_autostart', { enabled: au.checked });
      settings.autostart = !!on;
      au.checked = !!on;
      toast(on ? 'Đã bật tự chạy cùng Windows' : 'Đã tắt tự chạy cùng Windows');
    } catch (e) {
      au.checked = !!settings.autostart;
      toast(String(e && e.message ? e.message : e), 4000);
    }
    au.disabled = false;
  };
  $('#upd-check').onclick = () => checkUpdateNow(true);
  $('#upd-install').onclick = async () => {
    if (!updateInfo || !updateInfo.has_update || !updateInfo.url) return;
    const b = $('#upd-install');
    b.disabled = true;
    renderUpdateUi('web-dim', 'Đang tải bản ' + updateInfo.latest + '…');
    try {
      await invoke('install_update', { url: updateInfo.url });
    } catch (e) {
      b.disabled = false;
      renderUpdateUi('web-bad', 'Cập nhật lỗi: ' + String(e && e.message ? e.message : e));
      return;
    }
    renderUpdateUi('web-dim', 'Đang cài bản mới. App sẽ tự mở lại…');
  };
  $('#settings-overlay').onclick = (e) => { if (e.target === $('#settings-overlay')) closeSettings(); };
  $('#mcp-list').onchange = (e) => {
    const cb = e.target.closest('[data-mcp-toggle]');
    if (!cb) return;
    const name = cb.dataset.mcpToggle;
    if (!mcpServers[name]) return;
    if (cb.checked) delete mcpServers[name].disabled; else mcpServers[name].disabled = true;
    renderMcpList();
    persistMcp(cb.checked ? 'Đã bật MCP ' + name : 'Đã tắt MCP ' + name);
  };
  $('#mcp-list').onclick = (e) => {
    const edit = e.target.closest('[data-mcp-edit]');
    if (edit) {
      const n = edit.dataset.mcpEdit;
      fillMcpForm(n, mcpServers[n]);
      return;
    }
    const del = e.target.closest('[data-mcp-del]');
    if (del) {
      const n = del.dataset.mcpDel;
      if (!mcpServers[n]) return;
      delete mcpServers[n];
      fillMcpForm('', {});
      renderMcpList();
      persistMcp('Đã xoá MCP ' + n);
    }
  };
  $$('[data-mcp-preset]').forEach((b) => {
    b.onclick = () => {
      const key = b.dataset.mcpPreset;
      const p = MCP_PRESETS[key];
      if (!p) return;
      const cfg = JSON.parse(JSON.stringify(p));
      if (key === 'filesystem' && settings.root) cfg.args.push(settings.root);
      fillMcpForm(cfg.name, cfg);
      const msg = $('#mcp-msg');
      if (msg) {
        msg.textContent = key === 'github'
          ? 'Đã điền mẫu GitHub — nhập token vào dòng GITHUB_PERSONAL_ACCESS_TOKEN rồi bấm “Thêm / cập nhật server”.'
          : 'Đã điền mẫu — kiểm tra rồi bấm “Thêm / cập nhật server”.';
      }
      const env = $('#mcp-env');
      if (key === 'github' && env) {
        setTimeout(() => { env.focus(); env.setSelectionRange(env.value.length, env.value.length); }, 40);
      } else {
        const cmd = $('#mcp-command');
        if (cmd) cmd.focus();
      }
    };
  });
  $('#mcp-save').onclick = async () => {
    if (!mcpLoaded) { toast('Chưa đọc được cấu hình MCP. Đóng rồi mở lại Cài đặt.', 3200); return; }
    const r = readMcpForm();
    if (r.err) { toast(r.err, 3200); return; }
    const prev = mcpServers[r.name] || {};
    const cfg = { command: r.cfg.command, args: r.cfg.args, env: r.cfg.env };
    if (prev.disabled) cfg.disabled = true;
    mcpServers[r.name] = cfg;
    renderMcpList();
    await persistMcp('Đã lưu server MCP ' + r.name);
    fillMcpForm('', {});
    const msg = $('#mcp-msg');
    if (msg) msg.textContent = 'Đã lưu "' + r.name + '". Server tự khởi động ở lượt chat sau.';
  };
  $('#web-copy').onclick = async () => {
    const link = webInfo.tunnel ? webInfo.tunnel + '/t/' + webInfo.token : (webInfo.lan || webInfo.local);
    const ok = await copyText(link);
    toast(ok ? 'Đã sao chép liên kết' : 'Không sao chép được');
  };
  $('#open-cfg').onclick = () => { invoke('open_config_dir').catch(() => {}); };
  $('#serveo-reg').onclick = async () => {
    try {
      await invoke('serveo_register');
      toast('Đã mở trang đăng ký Serveo trong trình duyệt');
    } catch (e) {
      toast(String(e && e.message ? e.message : e), 4000);
    }
  };
  $('#tunnel-toggle').onclick = async () => {
    const b = $('#tunnel-toggle');
    if (webInfo.tunnel_on || webInfo.tunnel) {
      try { await invoke('tunnel_stop'); } catch (e) {}
      webInfo.tunnel = '';
      webInfo.tunnel_on = false;
      webInfo.tunnel_status = '';
      webInfo.tunnel_error = '';
      renderWebInfo();
      toast('Đã tắt truy cập từ xa');
      return;
    }
    b.disabled = true;
    b.textContent = 'Đang bật… (vài giây)';
    try {
      const r = await invoke('tunnel_start');
      webInfo.tunnel = (r && r.url) || '';
      toast('Đã bật truy cập từ xa');
    } catch (e) {
      toast(String(e && e.message ? e.message : e), 4500);
    }
    b.disabled = false;
    await refreshWebInfo();
  };
  ['set-base', 'set-key'].forEach((id) => {
    $('#' + id).addEventListener('keydown', (e) => { if (e.key === 'Enter') saveSettings(); });
  });

  /* Tu chay lenh */
  const auto = $('#auto-run');
  auto.checked = localStorage.getItem(LS_RUN) === '1';
  auto.onchange = () => { localStorage.setItem(LS_RUN, auto.checked ? '1' : '0'); };

  /* Phim tat */
  document.addEventListener('keydown', (e) => {
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && e.key.toLowerCase() === 'n') { e.preventDefault(); newChat(); }
    else if (ctrl && e.key.toLowerCase() === 'b') { e.preventDefault(); $('#btn-toggle-sb').click(); }
    else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'e') { e.preventDefault(); $('#btn-toggle-panel').click(); }
    else if (ctrl && e.key === ',') { e.preventDefault(); openSettings(); }
    else if (ctrl && e.key.toLowerCase() === 'f') { e.preventDefault(); if (!ui.sidebar) $('#btn-toggle-sb').click(); $('#chat-search').focus(); $('#chat-search').select(); }
    else if (e.key === 'Escape') {
      if (!$('#settings-overlay').classList.contains('hidden')) closeSettings();
      if (!$('#model-menu').classList.contains('hidden')) toggleModelMenu(false);
      toggleAttachMenu(false);
      $('#ctx-menu').classList.add('hidden');
    }
  });
}

let treeScrollMem = 0;
async function renderTreePreserveScroll() {
  treeScrollMem = $('#panel-body').scrollTop;
  const seq = ++treeSeq;
  const body = $('#panel-body');
  const build = async (path) => {
    const entries = await loadDir(path);
    let html = '';
    for (const e of entries) {
      if (e.is_dir) {
        const open = treeExpanded.has(e.path);
        html += '<button class="tree-row' + (open ? ' open' : '') + '" type="button" data-dir="' + esc(e.path) + '">' +
          '<span class="tw">' + SVG.chev + '</span>' +
          '<span class="fi folder-ic">' + SVG.folder + '</span>' +
          '<span class="fname">' + esc(e.name) + '</span></button>';
        if (open) html += '<div class="tree-children">' + (await build(e.path)) + '</div>';
      } else {
        const fi = fileIcon(e.name);
        html += '<button class="tree-row" type="button" data-file="' + esc(e.path) + '" title="' + esc(e.path) + '">' +
          '<span class="tw"></span>' +
          '<span class="fi ' + fi.cls + '">' + fi.svg + '</span>' +
          '<span class="fname">' + esc(e.name) + '</span>' +
          '<span class="fsize">' + fmtSize(e.size || 0) + '</span></button>';
      }
    }
    return html || '<div class="tree-empty">(trống)</div>';
  };
  const html = await build('');
  if (seq !== treeSeq || previewPath || ui.tab !== 'files') return;
  body.innerHTML = html;
  body.scrollTop = treeScrollMem;
}

/* ------------------------------------------------------------------ */
/* Khoi dong                                                           */
/* ------------------------------------------------------------------ */
async function boot() {
  loadChats();
  loadUi();
  try {
    settings = await invoke('get_settings');
  } catch (e) {
    toast('Không đọc được cấu hình: ' + e);
  }
  $('#sb-version').textContent = 'v' + (settings.version || '');
  bindUi();
  await listen('dyllo-event', (e) => handleEvent(e.payload));
  await syncChatsFromBackend();
  await listen('chats_changed', async () => {
    if (running) return;
    try {
      const list = await invoke('load_chats');
      if (Array.isArray(list)) {
        chats = normalizeChats(list);
        if (currentChatId && !chats.some((c) => c.id === currentChatId)) currentChatId = null;
        saveChatsLocal();
        renderAll();
      }
    } catch (err) {}
  });
  renderAll();
  autoGrow();
  if (!settings.api_key || !settings.model) setTimeout(openSettings, 450);
  $('#input').focus();
}

boot();
