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
  git_status: { label: 'Trạng thái Git', cls: 'i-blue', icon: SVG.data },
  git_diff: { label: 'Xem diff Git', cls: 'i-amber', icon: SVG.replace },
  git_branch: { label: 'Nhánh Git', cls: 'i-purple', icon: SVG.folder },
  git_commit: { label: 'Git commit', cls: 'i-green', icon: SVG.check },
  git_create_pr: { label: 'Tạo Pull Request', cls: 'i-cyan', icon: SVG.globe },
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
  browser_errors: { label: 'Lỗi trang web', cls: 'i-pink', icon: SVG.globe },
  pc_screenshot: { label: 'Chụp màn hình', cls: 'i-pink', icon: SVG.image },
  pc_mouse_move: { label: 'Di chuột', cls: 'i-blue', icon: SVG.edit },
  pc_mouse_click: { label: 'Bấm chuột', cls: 'i-amber', icon: SVG.edit },
  pc_mouse_scroll: { label: 'Cuộn chuột', cls: 'i-cyan', icon: SVG.list },
  pc_mouse_drag: { label: 'Kéo chuột', cls: 'i-amber', icon: SVG.replace },
  pc_type: { label: 'Gõ bàn phím', cls: 'i-purple', icon: SVG.edit },
  pc_key: { label: 'Bấm phím', cls: 'i-purple', icon: SVG.terminal },
  list_templates: { label: 'Xem mẫu dự án', cls: 'i-blue', icon: SVG.list },
  create_project: { label: 'Tạo dự án', cls: 'i-green', icon: SVG.folder },
  publish_github_pages: { label: 'Đăng GitHub Pages', cls: 'i-cyan', icon: SVG.globe },
  share_page: { label: 'Tạo trang chia sẻ', cls: 'i-green', icon: SVG.globe },
  update_share: { label: 'Cập nhật trang chia sẻ', cls: 'i-blue', icon: SVG.edit },
  revoke_share: { label: 'Thu hồi trang chia sẻ', cls: 'i-pink', icon: SVG.x },
  list_shares: { label: 'Danh sách trang chia sẻ', cls: 'i-blue', icon: SVG.list },
  export_pdf: { label: 'Xuất PDF', cls: 'i-pink', icon: SVG.fileText },
  github_api: { label: 'GitHub API', cls: 'i-blue', icon: SVG.globe },
  notion_search: { label: 'Tìm Notion', cls: 'i-purple', icon: SVG.search },
  notion_read_page: { label: 'Đọc trang Notion', cls: 'i-purple', icon: SVG.fileText },
  notion_create_page: { label: 'Tạo trang Notion', cls: 'i-green', icon: SVG.edit },
  slack_list_channels: { label: 'Kênh Slack', cls: 'i-cyan', icon: SVG.list },
  slack_read_messages: { label: 'Đọc tin Slack', cls: 'i-cyan', icon: SVG.fileText },
  slack_post_message: { label: 'Gửi tin Slack', cls: 'i-green', icon: SVG.edit },
  gmail_search: { label: 'Tìm email', cls: 'i-pink', icon: SVG.search },
  gmail_read: { label: 'Đọc email', cls: 'i-pink', icon: SVG.fileText },
  gmail_send: { label: 'Gửi email', cls: 'i-green', icon: SVG.edit },
  text_to_speech: { label: 'Đọc giọng nói', cls: 'i-purple', icon: SVG.sparkle },
  edit_image: { label: 'Sửa ảnh', cls: 'i-pink', icon: SVG.image },
  create_video: { label: 'Tạo video', cls: 'i-amber', icon: SVG.image },
  use_skill: { label: 'Dùng kỹ năng', cls: 'i-purple', icon: SVG.sparkle },
  spawn_subagent: { label: 'Agent con', cls: 'i-green', icon: SVG.sparkle },
  start_background_command: { label: 'Chạy nền', cls: 'i-cyan', icon: SVG.run },
  read_background_output: { label: 'Đọc output nền', cls: 'i-cyan', icon: SVG.fileText },
  list_background_commands: { label: 'Lệnh nền', cls: 'i-blue', icon: SVG.list },
  stop_background_command: { label: 'Dừng lệnh nền', cls: 'i-amber', icon: SVG.run },
  send_background_input: { label: 'Gửi input nền', cls: 'i-cyan', icon: SVG.run },
  ask_user: { label: 'Hỏi người dùng', cls: 'i-cyan', icon: SVG.sparkle },
  update_plan: { label: 'Lập kế hoạch', cls: 'i-purple', icon: SVG.list },
  repo_index: { label: 'Index dự án', cls: 'i-blue', icon: SVG.search },
  schedule_task: { label: 'Tạo lịch định kỳ', cls: 'i-cyan', icon: SVG.terminal },
  list_scheduled_tasks: { label: 'Lịch định kỳ', cls: 'i-blue', icon: SVG.list },
  cancel_scheduled_task: { label: 'Huỷ lịch định kỳ', cls: 'i-pink', icon: SVG.x }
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
let settings = { base_url: '', api_key: '', model: '', reasoning: '', root: '', version: '', max_chat_tokens: 0,
  max_requests_per_minute: 120, max_concurrent_requests: 4, max_requests_per_retry: 4,
  max_request_body_bytes: 1500000, enable_context_trim: true, context_trim_percent: 70, approve_file_changes: false,
  auto_self_review: true, enable_schedules: true };

function guardArgs() {
  return {
    maxRequestsPerMinute: Number(settings.max_requests_per_minute || 120),
    maxConcurrentRequests: Number(settings.max_concurrent_requests || 4),
    maxRequestsPerRetry: Number(settings.max_requests_per_retry || 4),
    maxRequestBodyBytes: Number(settings.max_request_body_bytes || 1500000),
    enableContextTrim: settings.enable_context_trim !== false,
    contextTrimPercent: Number(settings.context_trim_percent || 70),
    approveFileChanges: !!settings.approve_file_changes,
    autoSelfReview: settings.auto_self_review !== false,
    enableSchedules: settings.enable_schedules !== false,
  };
}
let chats = [];
let currentChatId = null;
const runningChats = new Set();
function isChatRunning(id) { return !!id && runningChats.has(id); }
let activeChatId = null;
let activeExIndex = -1;
let models = [];
let treeExpanded = new Set();
let treeCache = new Map();
let treeSeq = 0;
let previewPath = null;
let previewContent = '';
let previewMode = 'file';
let previewRunId = '';
let okConfirmPending = false;
let contextChatId = null;
let confirmOpen = false;
let attachments = [];
let mcpServers = {};
let mcpLoaded = false;
let askOpen = false;
let pendingConfirm = null;
let pendingAsk = null;
let promptQueue = [];
let skillsState = [];
let skillsLoaded = false;
let rulesState = { rules: [], errors: [] };
let rulesLoaded = false;
let templatesState = [];
let templatePicked = '';
let schedTasks = [];
let sharesState = [];
let editingSkill = null;
let editingRule = null;
const SUB_ROLES = {
  general: { label: 'Làm chung', cls: 'i-green' },
  researcher: { label: 'Nghiên cứu', cls: 'i-cyan' },
  tester: { label: 'Kiểm thử', cls: 'i-amber' },
  reader: { label: 'Đọc tệp', cls: 'i-purple' },
  reviewer: { label: 'Rà soát', cls: 'i-blue' }
};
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
  renderWorktreeUi();
  $('#btn-toggle-panel').classList.toggle('on', ui.panel);
}

function renderWorktreeUi() {
  const btn = $('#btn-worktree');
  const label = $('#btn-worktree-label');
  if (!btn || !label) return;
  const chat = currentChat();
  const wt = chat && chat.worktree;
  btn.classList.toggle('worktree-on', !!(wt && wt.branch));
  label.textContent = (wt && wt.branch) ? ('Nhánh: ' + wt.branch) : 'Nhánh riêng';
  btn.title = (wt && wt.branch)
    ? ('Đang làm trên nhánh Git riêng ' + wt.branch + ' — bấm để gộp hoặc bỏ nhánh')
    : 'Tách nhánh Git riêng (git worktree) cho cuộc trò chuyện này';
}

async function onWorktreeClick() {
  const chat = currentChat();
  if (!chat) { toast('Hãy nhắn tin để tạo cuộc trò chuyện rồi mới tách nhánh riêng.', 4000); return; }
  if (isChatRunning(chat.id)) { toast('Đợi cuộc trò chuyện chạy xong rồi mới đổi nhánh.'); return; }
  if (chat.worktree && chat.worktree.branch) {
    const ok = await askConfirm(
      'Gộp nhánh riêng ' + chat.worktree.branch + '?',
      'Bấm “Gộp” để gộp thay đổi vào nhánh chính của dự án (tự commit thay đổi trong nhánh riêng trước nếu còn). Bấm “Huỷ” nếu muốn giữ nguyên nhánh riêng.',
      'Gộp về nhánh chính'
    );
    if (ok) {
      try {
        const res = await invoke('worktree_merge', { chatId: chat.id });
        const origin = chat.originRoot || chat.root || settings.root;
        chat.root = origin;
        delete chat.worktree;
        delete chat.originRoot;
        try { settings.root = await invoke('set_root', { path: origin }); } catch (e) {}
        treeCache.clear(); treeExpanded.clear(); previewPath = null; previewMode = 'file';
        saveChats();
        renderAll();
        toast((res && res.message) || 'Đã gộp nhánh riêng.', 5000);
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 6000);
      }
    }
    return;
  }
  try {
    const origin = chat.originRoot || chat.root || settings.root;
    const res = await invoke('worktree_create', { chatId: chat.id, repo: origin });
    if (res && res.path) {
      chat.originRoot = origin;
      chat.root = res.path;
      chat.worktree = { branch: res.branch, path: res.path, repo: res.repo };
      try { settings.root = await invoke('set_root', { path: res.path }); } catch (e) {}
      treeCache.clear(); treeExpanded.clear(); previewPath = null; previewMode = 'file';
      saveChats();
      renderAll();
      toast('Đã tạo nhánh riêng ' + res.branch + '. Mọi thay đổi trong chat này nằm trên nhánh đó; bấm nút nhánh để gộp về chính.', 6000);
    }
  } catch (err) {
    toast(String(err && err.message ? err.message : err), 6000);
  }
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
    await invoke('save_settings', { baseUrl: settings.base_url, apiKey: settings.api_key, model: settings.model, reasoning: v, maxChatTokens: Number(settings.max_chat_tokens || 0), ...guardArgs() });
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
    const r = c.originRoot || c.root || '';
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
        const run = isChatRunning(c.id);
        html += '<div class="chat-item' + (c.id === currentChatId ? ' active' : '') + (run ? ' running' : '') + '" data-id="' + esc(c.id) + '">' +
          (run ? '<span class="ci-run" title="Đang chạy"></span>' : '') +
          '<span class="ci-title">' + esc(c.title || 'Cuộc trò chuyện') + '</span>' +
          (run
            ? '<button class="ci-stop" type="button" data-stop="' + esc(c.id) + '" title="Dừng cuộc trò chuyện này">' + SVG.x + '</button>'
            : '<span class="ci-time">' + esc(timeAgo(c.updatedAt)) + '</span>') + '</div>';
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
  if (name === 'git_diff') return String(args.path || 'toàn repo');
  if (name === 'git_branch') return args.name ? String(args.name) : '(liệt kê)';
  if (name === 'git_commit') return String(args.message || '').slice(0, 80);
  if (name === 'git_create_pr') return String(args.title || '').slice(0, 80);
  if (name === 'repo_index') return String(args.detail || 'summary') + (args.path ? ' · ' + args.path : '');
  if (name === 'schedule_task') return String(args.name || '') + (args.daily_time ? ' · ' + args.daily_time : (args.interval_minutes ? ' · ' + args.interval_minutes + ' phút' : ''));
  if (name === 'cancel_scheduled_task') return String(args.id || '');
  if (name === 'read_file') {
    const a = args.start_line ? ':' + args.start_line : '';
    return String(args.path || '') + a;
  }
  if (name === 'web_search') return String(args.query || '');
  if (name === 'fetch_url' || name === 'browser_preview' || name === 'browser_open' || name === 'browser_navigate') return String(args.url || '');
  if (name === 'browser_click') return String(args.selector || args.text || '');
  if (name === 'browser_type') return (args.selector ? String(args.selector) + ' · ' : '') + String(args.text || '').slice(0, 40) + (args.press_enter ? ' · Enter' : '');
  if (name === 'browser_scroll') return String(args.direction || 'down') + ' · ' + String(args.amount || 600) + 'px';
  if (name === 'spawn_subagent') return '[' + String(args.role || 'general') + '] ' + String(args.task || '').slice(0, 80);
  if (name === 'use_skill') return String(args.name || '');
  return String(args.path || '');
}

function renderSubagents(ex) {
  const list = ex.subagents || [];
  if (!list.length) return '';
  let h = '<div class="subagents">';
  for (const s of list) {
    const meta = SUB_ROLES[s.role] || SUB_ROLES.general;
    const running = s.status === 'running';
    h += '<div class="subagent' + (running ? ' running' : '') + '">' +
      '<div class="sa-head">' +
      '<span class="sa-role ' + meta.cls + '">' + esc(meta.label) + '</span>' +
      '<span class="sa-task ellipsis">' + esc(s.task || '') + '</span>' +
      (running
        ? '<button class="sa-stop" type="button" data-sub-stop="' + esc(s.id) + '" title="Dừng agent con này">' + SVG.x + '</button>'
        : (s.ok ? '<span class="tool-status ok">' + SVG.check + '</span>' : '<span class="tool-status err">' + SVG.x + '</span>')) +
      '</div>';
    if (running) h += '<div class="sa-note"><span class="spin"></span><span class="ellipsis">' + esc(s.note || 'Đang chạy…') + '</span></div>';
    else if (s.report) h += '<div class="sa-report">' + esc(String(s.report).slice(0, 600)) + '</div>';
    h += '</div>';
  }
  return h + '</div>';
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
    if (st.type === 'notice') {
      html += '<div class="api-notice">' + esc(st.text || '') + '</div>';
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
  html += renderSubagents(ex);
  if (ex.reviewRunning || ex.reviewReport) {
    html += '<div class="review-card"><div class="rv-title">' + (ex.reviewRunning ? '<span class="spin"></span> Đang rà soát độc lập (reviewer)…' : 'Rà soát độc lập (reviewer)') + '</div>' +
      (ex.reviewReport ? '<div class="rv-body">' + esc(ex.reviewReport.slice(0, 4000)) + '</div>' : '') + '</div>';
  }
  const elapsed = ex.startedAt ? Math.max(0, Math.floor((Date.now() - ex.startedAt) / 1000)) : 0;
  const elapsedTxt = elapsed > 0 ? (' · ' + elapsed + 's') : '';
  if (pending) {
    html += '<div class="progress-line"><span></span></div>';
    html += '<div class="thinking"><span class="dots"><i></i><i></i><i></i></span><span>Dyllo Agent đang suy nghĩ…' + elapsedTxt + '</span></div>';
  }
  if (ex.error) {
    html += '<div class="msg-error">' + SVG.warn + '<div>' + esc(ex.error) + '</div></div>';
  }
  html += '</div></div>';
  const answer = answerText(ex);
  const hasText = !!answer;
  const canRetry = isLast && !(chat && isChatRunning(chat.id)) && !!ex.user && !(ex.attachments && ex.attachments.length);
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
  const run = isChatRunning(currentChatId);
  btn.classList.toggle('stop', run);
  btn.title = run ? 'Dừng cuộc trò chuyện này' : 'Gửi (Enter)';
  btn.disabled = !run && !input.value.trim() && !attachments.length;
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
    body.innerHTML = '<div class="changes-empty">Chưa có thay đổi nào.<br>Khi Dyllo Agent ghi hoặc sửa tệp, tệp sẽ hiện ở đây. Bấm vào tệp để xem diff đỏ/xanh.</div>';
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
    html += '<div class="change-row" data-file="' + esc(c.path) + '" data-run="' + esc(c.runId || '') + '" title="' + esc(c.path) + '">' +
      '<span class="fi ' + fi.cls + '">' + fi.svg + '</span>' +
      '<span class="cpath">' + esc(name) + dir + '</span>' +
      '<span class="plus">+' + (c.added || 0) + '</span>' +
      '<span class="minus">−' + (c.removed || 0) + '</span>' +
      '<span class="chg-actions">' +
      '<button class="chg-btn ok" type="button" data-chg-accept="' + esc(c.path) + '" title="Chấp nhận thay đổi tệp này">✓</button>' +
      '<button class="chg-btn no" type="button" data-chg-reject="' + esc(c.path) + '" data-run="' + esc(c.runId || '') + '" title="Từ chối: khôi phục tệp về trước khi sửa">✕</button>' +
      '</span></div>';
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

function renderDiffLinesHtml(lines) {
  let h = '';
  for (const ln of (Array.isArray(lines) ? lines : [])) {
    const t = ln.t || 'ctx';
    if (t === 'hunk') {
      h += '<div class="diff-line hunk"><span class="dsign"></span><span class="dtext">' + esc(ln.text || '') + '</span></div>';
      continue;
    }
    const oldNo = (ln.old != null) ? String(ln.old) : '';
    const newNo = (ln.new != null) ? String(ln.new) : '';
    const sign = t === 'add' ? '+ ' : (t === 'del' ? '- ' : '  ');
    const lineNo = t === 'add' ? newNo : oldNo;
    h += '<div class="diff-line ' + esc(t) + '">' +
      '<span class="dno">' + esc(lineNo) + '</span>' +
      '<span class="dsign">' + esc(sign.trim()) + '</span>' +
      '<span class="dtext">' + esc(ln.text || '') + '</span></div>';
  }
  return h;
}

async function renderDiffPreview() {
  const body = $('#panel-body');
  const path = previewPath;
  const runId = previewRunId || '';
  body.innerHTML = '<div class="preview"><div class="preview-head">' +
    '<button class="icon-btn sm" type="button" data-act="back-changes" title="Quay lại danh sách thay đổi">' + SVG.back + '</button>' +
    '<span class="pname" title="' + esc(path) + '">' + esc(path) + '</span>' +
    '<button class="mini-btn" type="button" data-act="open-full-preview" title="Xem nội dung tệp đầy đủ">Xem tệp</button>' +
    '</div><div class="preview-meta">Đang tải diff…</div></div>';
  let d;
  try {
    d = await invoke('get_file_diff', { path, runId: runId || null });
  } catch (e) {
    const meta = body.querySelector('.preview-meta');
    if (meta) meta.textContent = String(e && e.message ? e.message : e);
    return;
  }
  if (previewPath !== path || previewMode !== 'diff') return;
  const lines = (d && Array.isArray(d.lines)) ? d.lines : [];
  const metaText = (d && d.found)
    ? ('Diff đỏ/xanh · +' + (d.added || 0) + ' −' + (d.removed || 0) + (d.is_new ? ' · tệp mới' : '') + (d.is_deleted ? ' · đã xoá' : '') + (d.truncated ? ' · đã rút gọn' : ''))
    : ((d && d.message) || 'Không có diff cho tệp này.');
  let html = '<div class="preview"><div class="preview-head">' +
    '<button class="icon-btn sm" type="button" data-act="back-changes" title="Quay lại danh sách thay đổi">' + SVG.back + '</button>' +
    '<span class="pname" title="' + esc(path) + '">' + esc(path) + '</span>' +
    '<span class="diff-head-actions">' +
    '<button class="mini-btn" type="button" data-chg-accept="' + esc(path) + '" title="Chấp nhận thay đổi tệp này">✓ Chấp nhận</button>' +
    '<button class="mini-btn danger" type="button" data-chg-reject="' + esc(path) + '" data-run="' + esc(runId) + '" title="Khôi phục tệp về trước khi sửa">✕ Từ chối</button>' +
    '<button class="mini-btn" type="button" data-act="open-full-preview" title="Xem nội dung tệp đầy đủ">Xem tệp</button>' +
    '</span></div>' +
    '<div class="preview-meta">' + esc(metaText) + '</div>';
  if (lines.length) {
    html += '<div class="diff-pane">' + renderDiffLinesHtml(lines) + '</div>';
  } else {
    html += '<div class="changes-empty">' + esc(metaText) + '<br>Tệp có thể chưa được Dyllo sửa trong phiên có lưu bản sao hoàn tác.</div>';
  }
  html += '</div>';
  body.innerHTML = html;
}

function openDiffPreview(path, runId) {
  previewPath = path;
  previewMode = 'diff';
  previewRunId = runId || '';
  ui.panel = true;
  if (ui.tab !== 'changes') ui.tab = 'changes';
  $('#app').classList.remove('panel-collapsed');
  saveUi();
  renderTopbar();
  renderPanel();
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
      '<button class="mini-btn" type="button" data-act="doc-edit-open" title="Sửa tài liệu">Sửa</button>' +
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
  liveLastErrKey = '';
  body.innerHTML = '<div class="web-preview">' +
    '<div class="web-live">' +
      '<div class="web-bar"><span class="web-live-title">CHROME ẨN · XEM TRỰC TIẾP</span>' +
      '<span id="web-live-state" class="web-live-state">Chưa mở</span></div>' +
      '<div id="web-live-box" class="web-live-box"><div class="web-live-empty">Chưa có phiên Chrome ẩn. Khi Dyllo Agent gọi browser_navigate, trang sẽ hiện trực tiếp ở đây.</div></div>' +
      '<div id="web-live-url" class="web-live-url"></div>' +
      '<div id="web-live-errs" class="web-live-errs"><div class="web-live-noerr">Không có lỗi trang.</div></div>' +
    '</div>' +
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
let liveTimer = null;
let liveBusy = false;
let liveLastErrKey = '';
function liveErrKind(k) {
  return ({ exception: 'Lỗi JS', console: 'console.error', log: 'Log', http: 'HTTP', network: 'Mạng' })[k] || 'Lỗi';
}
function stopLivePoll() {
  if (liveTimer) { clearInterval(liveTimer); liveTimer = null; }
}
function ensureLivePoll() {
  stopLivePoll();
  pollLive();
  liveTimer = setInterval(pollLive, 1500);
}
async function pollLive() {
  if (liveBusy) return;
  if (!ui.panel || ui.tab !== 'web') { stopLivePoll(); return; }
  const ov = $('#settings-overlay');
  if (ov && !ov.classList.contains('hidden')) return;
  liveBusy = true;
  try {
    const r = await invoke('browser_live');
    if (!ui.panel || ui.tab !== 'web') return;
    const box = $('#web-live-box');
    const st = $('#web-live-state');
    const u = $('#web-live-url');
    const errs = $('#web-live-errs');
    if (!box) return;
    if (r && r.running && r.frame) {
      let img = box.querySelector('img');
      if (!img) {
        box.innerHTML = '';
        img = document.createElement('img');
        img.className = 'web-live-img';
        img.alt = 'Chrome ẩn';
        box.appendChild(img);
      }
      img.src = r.frame;
      if (st) { st.textContent = 'Đang chạy'; st.className = 'web-live-state on'; }
      if (u) u.textContent = (r.title ? r.title + ' — ' : '') + (r.url || '');
    } else {
      if (box.querySelector('img')) {
        box.innerHTML = '<div class="web-live-empty">Chưa có phiên Chrome ẩn. Khi Dyllo Agent gọi browser_navigate, trang sẽ hiện trực tiếp ở đây.</div>';
      }
      if (st) { st.textContent = 'Chưa mở'; st.className = 'web-live-state'; }
      if (u) u.textContent = '';
    }
    const list = (r && Array.isArray(r.errors)) ? r.errors : [];
    const key = JSON.stringify(list);
    if (key !== liveLastErrKey && errs) {
      liveLastErrKey = key;
      if (!list.length) {
        errs.innerHTML = '<div class="web-live-noerr">Không có lỗi trang.</div>';
      } else {
        errs.innerHTML = '<div class="web-live-errtitle">LỖI TRÊN TRANG (' + list.length + ')</div>' + list.map((e) =>
          '<div class="web-live-err"><b>' + esc(liveErrKind(e.kind)) + '</b> ' + esc(e.text || '') +
          (e.url ? ' <span class="web-live-errurl">' + esc(e.url) + '</span>' : '') + '</div>').join('');
      }
    }
  } catch (e) {}
  finally { liveBusy = false; }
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
  if (!ui.panel) { stopLivePoll(); return; }
  $$('.ptab').forEach((t) => t.classList.toggle('active', t.dataset.tab === ui.tab));
  if (ui.tab === 'web') {
    renderWebPreview();
    ensureLivePoll();
  } else {
    stopLivePoll();
    if (ui.tab === 'changes') {
      if (previewPath && previewMode === 'diff') renderDiffPreview();
      else renderChanges();
    } else if (previewPath) {
      renderPreview();
    } else {
      renderTree();
    }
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
  previewMode = 'file';
  $('#app').classList.remove('panel-collapsed');
  saveUi();
  renderTopbar();
  renderPanel();
}

function openPreview(path) {
  previewPath = path;
  previewMode = 'file';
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
    await invoke('save_settings', { baseUrl: settings.base_url, apiKey: settings.api_key, model: name, reasoning: settings.reasoning || '', maxChatTokens: Number(settings.max_chat_tokens || 0), ...guardArgs() });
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
async function handleFileDiffClick(file, runId) {
  if (!file || !/^[a-zA-Z0-9_.\-\/]+$/.test(file)) { toast('Đường dẫn không hợp lệ.'); return; }
  openDiffPreview(file, runId || '');
}

function renderConfirmDiffHtml(diff) {
  if (!diff || typeof diff !== 'object') return '';
  const lines = Array.isArray(diff.lines) ? diff.lines : [];
  if (!lines.length) return '';
  return renderDiffLinesHtml(lines);
}

function showConfirm(command, reason, chatLabel, diff) {
  confirmOpen = true;
  $('#confirm-cmd').textContent = command;
  const r = $('#confirm-reason');
  if (r) {
    r.textContent = reason ? ('Lý do: ' + reason) : '';
    r.classList.toggle('hidden', !reason);
  }
  const c = $('#confirm-chat');
  if (c) {
    c.textContent = chatLabel ? ('Từ cuộc trò chuyện: ' + chatLabel) : '';
    c.classList.toggle('hidden', !chatLabel);
  }
  $('#confirm-overlay').classList.remove('hidden');
  const dbox = $('#confirm-diff');
  if (dbox) {
    const html = renderConfirmDiffHtml(diff);
    if (html) {
      dbox.innerHTML = html;
      dbox.classList.remove('hidden');
    } else {
      dbox.innerHTML = '';
      dbox.classList.add('hidden');
    }
  }
}
function hideConfirm() {
  confirmOpen = false;
  $('#confirm-overlay').classList.add('hidden');
  const dbox = $('#confirm-diff');
  if (dbox) {
    dbox.innerHTML = '';
    dbox.classList.add('hidden');
  }
}

function showAsk(question, options, chatLabel) {
  askOpen = true;
  $('#ask-question').textContent = question || '';
  const c = $('#ask-chat');
  if (c) {
    c.textContent = chatLabel ? ('Từ cuộc trò chuyện: ' + chatLabel) : '';
    c.classList.toggle('hidden', !chatLabel);
  }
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
function enqueuePrompt(p) {
  promptQueue.push(p);
  showNextPrompt();
}
function showNextPrompt() {
  if (confirmOpen || askOpen) return;
  const p = promptQueue.shift();
  if (!p) return;
  const chat = chats.find((c) => c.id === p.chatId);
  const label = chat ? (chat.title || 'Cuộc trò chuyện') : '';
  if (p.type === 'confirm') {
    pendingConfirm = p;
    showConfirm(p.command, p.reason, label, p.diff);
  } else {
    pendingAsk = p;
    showAsk(p.question, p.options, label);
  }
}
function finishConfirm(ok) {
  const p = pendingConfirm;
  pendingConfirm = null;
  hideConfirm();
  const args = { ok, chatId: (p && p.chatId) || '' };
  if (p && p.requestId != null) args.requestId = p.requestId;
  invoke('answer_confirm', args).catch(() => {});
  setTimeout(showNextPrompt, 30);
}
function finishAsk(text) {
  const p = pendingAsk;
  pendingAsk = null;
  hideAsk();
  const args = { answer: text || '', chatId: (p && p.chatId) || '' };
  if (p && p.requestId != null) args.requestId = p.requestId;
  invoke('answer_question', args).catch(() => {});
  setTimeout(showNextPrompt, 30);
}
function sendAskAnswer(text) {
  if (!askOpen) return;
  finishAsk(text);
}
function clearPromptsForChat(chatId) {
  if (!chatId) return;
  promptQueue = promptQueue.filter((p) => p.chatId !== chatId);
  if (pendingConfirm && pendingConfirm.chatId === chatId) {
    pendingConfirm = null;
    hideConfirm();
    setTimeout(showNextPrompt, 30);
  }
  if (pendingAsk && pendingAsk.chatId === chatId) {
    pendingAsk = null;
    hideAsk();
    setTimeout(showNextPrompt, 30);
  }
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
function mcpKvText(obj) { return Object.keys(obj || {}).map((k) => k + '=' + String(obj[k] == null ? '' : obj[k])).join('\n'); }
function parseKvLines(text) {
  const out = {};
  for (const line of String(text || '').split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const i = t.indexOf('=');
    if (i <= 0) continue;
    out[t.slice(0, i).trim()] = t.slice(i + 1).trim();
  }
  return out;
}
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
    const cmd = cfg.url ? ('HTTP · ' + cfg.url) : [cfg.command || ''].concat(Array.isArray(cfg.args) ? cfg.args : []).join(' ');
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
  const u = $('#mcp-url');
  if (u) u.value = cfg.url || '';
  const h = $('#mcp-headers');
  if (h) h.value = mcpKvText(cfg.headers);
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
  const url = (($('#mcp-url') || {}).value || '').trim();
  if (!name) return { err: 'Nhập tên server MCP.' };
  if (!/^[A-Za-z0-9_-]{1,40}$/.test(name)) return { err: 'Tên chỉ dùng chữ, số, dấu _ hoặc - (tối đa 40 ký tự).' };
  if (!command && !url) return { err: 'Nhập lệnh chạy server (ví dụ npx) hoặc URL server MCP từ xa.' };
  if (url && !/^https?:\/\//i.test(url)) return { err: 'URL server MCP phải bắt đầu bằng http:// hoặc https://.' };
  const args = ($('#mcp-args').value || '').split(/\r?\n/).map((x) => x.trim()).filter(Boolean);
  const env = parseKvLines($('#mcp-env').value);
  const headers = parseKvLines(($('#mcp-headers') || {}).value);
  return { name, cfg: { command: url ? '' : command, args: url ? [] : args, env: url ? {} : env, url, headers: url ? headers : {} } };
}
function fillSettingsForm() {
  $('#set-base').value = settings.base_url || '';
  $('#set-key').value = settings.api_key || '';
  fillModelSelect(settings.model);
  $('#set-reason').value = settings.reasoning || '';
  const mt = $('#set-max-tokens');
  if (mt) mt.value = String(Number(settings.max_chat_tokens || 0) || 0);
  const rpm = $('#set-rpm');
  if (rpm) rpm.value = String(Number(settings.max_requests_per_minute || 120) || 120);
  const conc = $('#set-concurrent');
  if (conc) conc.value = String(Number(settings.max_concurrent_requests || 4) || 4);
  const ret = $('#set-retries');
  if (ret) ret.value = String(Number(settings.max_requests_per_retry || 4) || 4);
  const kb = $('#set-body-kb');
  if (kb) kb.value = String(Math.round(Number(settings.max_request_body_bytes || 1500000) / 1000) || 1500);
  const trim = $('#set-trim');
  if (trim) trim.checked = settings.enable_context_trim !== false;
  const pct = $('#set-trim-pct');
  if (pct) pct.value = String(Number(settings.context_trim_percent || 70) || 70);
  const apv = $('#set-approve-files');
  if (apv) apv.checked = !!settings.approve_file_changes;
  const asr = $('#set-auto-review');
  if (asr) asr.checked = settings.auto_self_review !== false;
  const ens = $('#set-enable-schedules');
  if (ens) ens.checked = settings.enable_schedules !== false;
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
  loadGithub();
  loadOauth();
  loadTtsVoices();
  resetSkillForm();
  resetRuleForm();
  loadShares();
  loadSkills();
  loadRules();
  loadSchedTasks();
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
  stopGhPoll();
  stopOauthPoll();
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
    await invoke('save_settings', { baseUrl, apiKey, model, reasoning, maxChatTokens: Number(settings.max_chat_tokens || 0), ...guardArgs() });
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
  const rpm = Math.max(1, Math.min(2000, Math.floor(Number(($('#set-rpm') || {}).value || 120) || 120)));
  const conc = Math.max(1, Math.min(64, Math.floor(Number(($('#set-concurrent') || {}).value || 4) || 4)));
  const retries = Math.max(1, Math.min(8, Math.floor(Number(($('#set-retries') || {}).value || 4) || 4)));
  const bodyKb = Math.max(64, Math.min(50000, Math.floor(Number(($('#set-body-kb') || {}).value || 1500) || 1500)));
  const enableTrim = !!($('#set-trim') && $('#set-trim').checked);
  const trimPct = Math.max(20, Math.min(95, Math.floor(Number(($('#set-trim-pct') || {}).value || 70) || 70)));
  const approveFiles = !!($('#set-approve-files') && $('#set-approve-files').checked);
  const autoSelfReview = !!($('#set-auto-review') && $('#set-auto-review').checked);
  const enableSchedules = !!($('#set-enable-schedules') && $('#set-enable-schedules').checked);
  if (!apiKey) { toast('Nhập API Key trước khi lưu.'); return; }
  if (!model) { toast('Chọn model trước khi lưu.'); return; }
  try {
    await invoke('save_settings', {
      baseUrl, apiKey, model, reasoning, maxChatTokens: maxTokens,
      maxRequestsPerMinute: rpm, maxConcurrentRequests: conc, maxRequestsPerRetry: retries,
      maxRequestBodyBytes: bodyKb * 1000, enableContextTrim: enableTrim, contextTrimPercent: trimPct,
      approveFileChanges: approveFiles, autoSelfReview, enableSchedules
    });
    settings.base_url = baseUrl;
    settings.api_key = apiKey;
    settings.model = model;
    settings.reasoning = reasoning;
    settings.max_chat_tokens = maxTokens;
    settings.max_requests_per_minute = rpm;
    settings.max_concurrent_requests = conc;
    settings.max_requests_per_retry = retries;
    settings.max_request_body_bytes = bodyKb * 1000;
    settings.enable_context_trim = enableTrim;
    settings.context_trim_percent = trimPct;
    settings.approve_file_changes = approveFiles;
    settings.auto_self_review = autoSelfReview;
    settings.enable_schedules = enableSchedules;
    closeSettings();
    renderTopbar();
    updateComposer();
    toast('Đã lưu cài đặt');
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

/* ------------------------------------------------------------------ */
/* Tao du an tu mau + trang da chia se                                */
/* ------------------------------------------------------------------ */
function plainPath(p) {
  let s = String(p || '');
  if (/^\\\\\?\\UNC\\/i.test(s)) s = '\\\\' + s.slice(8);
  else if (s.startsWith('\\\\?\\')) s = s.slice(4);
  return s;
}
function dirNameOf(p) {
  const s = plainPath(p).replace(/[\\/]+$/, '');
  const i = Math.max(s.lastIndexOf('\\'), s.lastIndexOf('/'));
  let d = i > 0 ? s.slice(0, i) : '';
  if (/^[A-Za-z]:$/.test(d)) d += '\\';
  return d;
}
function renderTemplateList() {
  const box = $('#template-list');
  if (!box) return;
  if (!templatesState.length) {
    box.innerHTML = '<div class="mini-empty">Không có mẫu dự án nào.</div>';
    return;
  }
  let h = '';
  templatesState.forEach((t) => {
    h += '<button type="button" class="tpl-card' + (t.id === templatePicked ? ' on' : '') + '" data-tpl="' + esc(t.id) + '">' +
      '<div class="tpl-name">' + esc(t.name || t.id) + '</div>' +
      '<div class="tpl-desc">' + esc(t.desc || '') + '</div>' +
      (t.hint ? '<div class="tpl-hint">' + esc(t.hint) + '</div>' : '') +
      '</button>';
  });
  box.innerHTML = h;
}
function selectTemplate(id) {
  templatePicked = id;
  renderTemplateList();
}
async function openTemplateModal() {
  $('#template-overlay').classList.remove('hidden');
  const msg = $('#template-msg');
  msg.className = 'tpl-msg';
  msg.textContent = '';
  $('#template-name').value = '';
  const root = String(settings.root || '');
  $('#template-parent').value = root ? dirNameOf(root) : '';
  const box = $('#template-list');
  box.innerHTML = '<div class="mini-empty">Đang đọc…</div>';
  try {
    const list = await invoke('list_templates');
    templatesState = Array.isArray(list) ? list : [];
    if (!templatesState.some((t) => t.id === templatePicked)) templatePicked = templatesState.length ? templatesState[0].id : '';
    renderTemplateList();
  } catch (e) {
    box.innerHTML = '<div class="mini-empty bad">Lỗi đọc mẫu: ' + esc(String(e && e.message ? e.message : e)) + '</div>';
  }
  setTimeout(() => $('#template-name').focus(), 40);
}
function closeTemplateModal() {
  $('#template-overlay').classList.add('hidden');
}
async function browseTemplateParent() {
  try {
    const d = await invoke('pick_directory');
    if (d) $('#template-parent').value = plainPath(d);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}
async function createTemplateProject() {
  const msg = $('#template-msg');
  msg.className = 'tpl-msg';
  const template = templatePicked;
  const name = ($('#template-name').value || '').trim();
  const parent = ($('#template-parent').value || '').trim();
  if (!template) { msg.textContent = 'Chọn một mẫu.'; msg.classList.add('bad'); return; }
  if (!name) { msg.textContent = 'Nhập tên thư mục dự án.'; msg.classList.add('bad'); $('#template-name').focus(); return; }
  if (!parent) { msg.textContent = 'Chọn thư mục cha.'; msg.classList.add('bad'); return; }
  const btn = $('#template-create');
  btn.disabled = true;
  msg.textContent = 'Đang tạo dự án…';
  try {
    const res = await invoke('create_template_project', { template, name, parent });
    const count = (res && Array.isArray(res.files)) ? res.files.length : 0;
    closeTemplateModal();
    toast('Đã tạo dự án ' + basename((res && res.path) || name) + ' (' + count + ' tệp)');
    if (res && res.path) await openProject(res.path);
  } catch (e) {
    msg.className = 'tpl-msg bad';
    msg.textContent = String(e && e.message ? e.message : e);
  }
  btn.disabled = false;
}

function fmtRemain(expires) {
  if (!expires) return 'không hết hạn';
  const ms = Number(expires) - Date.now();
  if (ms <= 0) return 'đã hết hạn';
  const m = Math.ceil(ms / 60000);
  if (m < 60) return 'còn ' + m + ' phút';
  if (m < 1440) return 'còn ' + Math.round(m / 60) + ' giờ';
  return 'còn ' + Math.round(m / 1440) + ' ngày';
}
async function loadShares() {
  const box = $('#share-list');
  if (!box) return;
  try {
    const res = await invoke('list_shares');
    sharesState = (res && Array.isArray(res.shares)) ? res.shares : [];
    renderShares();
  } catch (e) {
    box.innerHTML = '<div class="mini-empty bad">Lỗi đọc trang chia sẻ: ' + esc(String(e && e.message ? e.message : e)) + '</div>';
  }
}
function renderShares() {
  const box = $('#share-list');
  if (!box) return;
  if (!sharesState.length) {
    box.innerHTML = '<div class="mini-empty">Chưa có trang chia sẻ nào. Nhờ agent tạo bảng điều khiển, sơ đồ hoặc báo cáo bằng công cụ share_page.</div>';
    return;
  }
  let h = '';
  sharesState.forEach((s) => {
    h += '<div class="share-row">' +
      '<div class="skill-main"><div class="skill-name">' + esc(s.title || '(không tiêu đề)') + ' <span class="src-tag">' + esc(fmtRemain(s.expires)) + '</span></div>' +
      '<div class="skill-desc share-link" title="' + esc(s.link || '') + '">' + esc(s.link || '(máy chủ web đang tắt)') + '</div></div>' +
      (s.link ? '<button class="btn ghost sm" type="button" data-share-copy="' + esc(s.id) + '">Chép link</button>' : '') +
      '<button class="btn ghost sm danger" type="button" data-share-revoke="' + esc(s.id) + '">Thu hồi</button></div>';
  });
  box.innerHTML = h;
}

/* ------------------------------------------------------------------ */
/* GitHub 1 cham, OAuth, giong doc (trong Cai dat)                   */
/* ------------------------------------------------------------------ */
let ghInfo = null;
async function loadGithub() {
  const st = $('#gh-status');
  if (!st) return;
  st.className = 'web-row web-dim';
  st.textContent = 'Đang kiểm tra…';
  try {
    ghInfo = await invoke('gh_status');
  } catch (e) {
    ghInfo = null;
    st.className = 'web-row web-bad';
    st.textContent = 'Không kiểm tra được GitHub CLI: ' + String(e && e.message ? e.message : e);
    return;
  }
  renderGithub();
}
function renderGithub() {
  const st = $('#gh-status');
  if (!st || !ghInfo) return;
  const codeBox = $('#gh-code');
  const btn = $('#gh-login');
  if (!ghInfo.installed) {
    st.className = 'web-row web-bad';
    st.textContent = 'Chưa cài GitHub CLI (gh). Tải tại cli.github.com rồi mở lại app.';
    if (btn) btn.disabled = true;
    if (codeBox) codeBox.classList.add('hidden');
    return;
  }
  if (btn) btn.disabled = !!ghInfo.running;
  if (ghInfo.logged_in) {
    st.className = 'web-row web-ok';
    st.textContent = 'Đã đăng nhập GitHub' + (ghInfo.user ? ' · ' + ghInfo.user : '') + '. Công cụ github_api đã sẵn sàng.';
    if (codeBox) codeBox.classList.add('hidden');
    return;
  }
  if (ghInfo.running) {
    st.className = 'web-row web-dim';
    st.textContent = 'Đang chờ bạn đăng nhập trên trang GitHub…';
    if (codeBox) {
      codeBox.classList.remove('hidden');
      codeBox.innerHTML = ghInfo.code
        ? 'Mã đăng nhập 1 lần: <b>' + esc(ghInfo.code) + '</b><br>Nhập mã này trên trang GitHub vừa mở (hoặc bấm Đăng nhập GitHub để mở lại trang).'
        : 'Đang mở trang GitHub…';
    }
    return;
  }
  st.className = 'web-row web-bad';
  st.textContent = ghInfo.error ? ghInfo.error : 'Chưa đăng nhập GitHub.';
  if (codeBox) codeBox.classList.add('hidden');
}
let ghPollTimer = null;
function stopGhPoll() { if (ghPollTimer) { clearInterval(ghPollTimer); ghPollTimer = null; } }
function startGhPoll() {
  stopGhPoll();
  let n = 0;
  ghPollTimer = setInterval(async () => {
    n++;
    const ov = $('#settings-overlay');
    if ((ov && ov.classList.contains('hidden')) || n > 150) { stopGhPoll(); return; }
    try {
      ghInfo = await invoke('gh_status');
      renderGithub();
      if (ghInfo.logged_in) {
        stopGhPoll();
        toast('Đã đăng nhập GitHub' + (ghInfo.user ? ' · ' + ghInfo.user : ''));
      } else if (!ghInfo.running && n > 3) {
        stopGhPoll();
      }
    } catch (e) {}
  }, 2000);
}

let oauthState = { providers: [], redirect_uri: '' };
let oauthPollTimer = null;
function stopOauthPoll() { if (oauthPollTimer) { clearInterval(oauthPollTimer); oauthPollTimer = null; } }
function startOauthPoll() {
  stopOauthPoll();
  let n = 0;
  oauthPollTimer = setInterval(async () => {
    n++;
    const ov = $('#settings-overlay');
    if ((ov && ov.classList.contains('hidden')) || n > 120) { stopOauthPoll(); return; }
    const before = (oauthState.providers || []).filter((p) => p.connected).map((p) => p.key).join(',');
    try {
      const r = await invoke('oauth_status');
      oauthState = r || oauthState;
      renderOauth();
      const newly = (oauthState.providers || []).filter((p) => p.connected && before.split(',').indexOf(p.key) < 0);
      if (newly.length) toast('Đã kết nối ' + newly.map((p) => p.label).join(', '));
      if (!(oauthState.providers || []).some((p) => p.waiting)) stopOauthPoll();
    } catch (e) {}
  }, 2500);
}
async function loadOauth() {
  const box = $('#oauth-list');
  if (!box) return;
  try {
    const r = await invoke('oauth_status');
    oauthState = (r && Array.isArray(r.providers)) ? r : { providers: [], redirect_uri: '' };
  } catch (e) {
    box.innerHTML = '<div class="mini-empty bad">Lỗi đọc kết nối ứng dụng: ' + esc(String(e && e.message ? e.message : e)) + '</div>';
    return;
  }
  renderOauth();
  if ((oauthState.providers || []).some((p) => p.waiting)) startOauthPoll();
}
function renderOauth() {
  const box = $('#oauth-list');
  if (!box) return;
  const red = $('#oauth-redirect');
  if (red) {
    red.innerHTML = oauthState.redirect_uri
      ? 'Redirect URI cần thêm vào ứng dụng OAuth: <code>' + esc(oauthState.redirect_uri) + '</code>'
      : '';
  }
  let h = '';
  for (const p of (oauthState.providers || [])) {
    const st = p.connected
      ? '<span class="oauth-on">Đã kết nối' + (p.label_account ? ' · ' + esc(p.label_account) : '') + '</span>'
      : (p.waiting ? '<span class="oauth-wait">Đang chờ đăng nhập…</span>' : '<span class="oauth-off">Chưa kết nối</span>');
    h += '<div class="oauth-row">' +
      '<div class="oauth-head"><div class="oauth-name">' + esc(p.label) + ' ' + st + '</div>' +
      '<div class="oauth-btns">' +
        '<button class="btn ghost sm" type="button" data-oauth-guided="' + esc(p.key) + '">' + (p.has_client ? 'Đăng nhập 1 nút' : 'Hướng dẫn 1 nút') + '</button>' +
        '<button class="btn ghost sm" type="button" data-oauth-cfg="' + esc(p.key) + '">Cấu hình</button>' +
        '<button class="btn ghost sm" type="button" data-oauth-connect="' + esc(p.key) + '">' + (p.connected ? 'Kết nối lại' : 'Kết nối') + '</button>' +
        (p.connected ? '<button class="btn ghost sm danger" type="button" data-oauth-disc="' + esc(p.key) + '">Ngắt</button>' : '') +
      '</div></div>' +
      '<div class="oauth-desc">' + esc(p.hint || '') + '</div>' +
      '<div class="oauth-guided hidden" data-oauth-steps="' + esc(p.key) + '"></div>' +
      '<div class="oauth-cfg hidden">' +
        '<input type="text" data-oauth-cid="' + esc(p.key) + '" placeholder="Client ID" spellcheck="false" autocomplete="off" value="' + esc(p.client_id || '') + '">' +
        '<input type="password" data-oauth-sec="' + esc(p.key) + '" placeholder="' + (p.has_secret ? 'Client Secret (đã lưu — để trống nếu không đổi)' : 'Client Secret') + '" spellcheck="false" autocomplete="off">' +
        '<div class="web-actions">' +
          '<button class="btn ghost sm" type="button" data-oauth-save="' + esc(p.key) + '">Lưu Client ID / Secret</button>' +
          '<button class="btn ghost sm" type="button" data-oauth-save-connect="' + esc(p.key) + '">Lưu &amp; Kết nối</button>' +
        '</div>' +
      '</div></div>';
  }
  box.innerHTML = h || '<div class="mini-empty">Không có ứng dụng OAuth nào.</div>';
}

let ttsVoices = [];
async function runSkillSync(mode, btn) {
  const msg = $('#skill-sync-msg');
  if (btn) btn.disabled = true;
  if (msg) msg.textContent = mode === 'push' ? 'Đang đẩy kỹ năng lên GitHub…' : 'Đang kéo kỹ năng từ GitHub…';
  try {
    const r = await invoke('skills_sync', { mode });
    const text = String(r || '');
    if (msg) msg.textContent = text;
    if (text.indexOf('LỖI') === 0) toast(text, 4500);
    if (mode === 'pull') { try { await loadSkills(); } catch (e) {} }
  } catch (err) {
    if (msg) msg.textContent = 'Lỗi: ' + String(err && err.message ? err.message : err);
  }
  if (btn) btn.disabled = false;
}

async function loadTtsVoices() {
  const sel = $('#tts-voice');
  if (!sel) return;
  let saved = '';
  try { saved = localStorage.getItem('dyllo-tts-voice') || ''; } catch (e) {}
  sel.innerHTML = '<option value="">Giọng mặc định</option>';
  let r = null;
  try { r = await invoke('tts_voices'); } catch (e) {}
  ttsVoices = (r && Array.isArray(r.voices)) ? r.voices : [];
  for (const v of ttsVoices) {
    const o = document.createElement('option');
    o.value = v.name || '';
    o.textContent = (v.name || '') + (v.culture ? ' (' + v.culture + ')' : '');
    sel.appendChild(o);
  }
  if (saved && ttsVoices.some((v) => v.name === saved)) sel.value = saved;
  else {
    const vi = ttsVoices.find((v) => String(v.culture || '').toLowerCase().indexOf('vi') === 0);
    if (vi) sel.value = vi.name;
  }
}

/* ------------------------------------------------------------------ */
/* Ky nang (skills) trong Cai dat                                   */
/* ------------------------------------------------------------------ */
async function loadSkills() {
  try {
    const list = await invoke('list_skills');
    skillsState = Array.isArray(list) ? list : [];
    skillsLoaded = true;
    renderSkillsList();
  } catch (e) {
    skillsLoaded = false;
    const box = $('#skill-list');
    if (box) box.innerHTML = '<div class="mini-empty bad">Lỗi đọc kỹ năng: ' + esc(String(e && e.message ? e.message : e)) + '</div>';
  }
}
function renderSkillsList() {
  const box = $('#skill-list');
  if (!box) return;
  if (!skillsState.length) {
    box.innerHTML = '<div class="mini-empty">Chưa có kỹ năng nào. Điền form bên dưới rồi bấm “Lưu kỹ năng” để thêm mới.</div>';
    return;
  }
  let h = '';
  skillsState.forEach((s, i) => {
    const src = s.source === 'project' ? 'Dự án' : 'Mọi dự án';
    h += '<div class="skill-row' + (s.enabled ? '' : ' off') + '">' +
      '<label class="skill-toggle" title="Bật / tắt kỹ năng"><input type="checkbox" data-skill-toggle="' + i + '"' + (s.enabled ? ' checked' : '') + '><span class="toggle-box"></span></label>' +
      '<div class="skill-main"><div class="skill-name">' + esc(s.name) + ' <span class="src-tag">' + src + '</span></div>' +
      '<div class="skill-desc">' + esc(s.description || '') + '</div></div>' +
      '<button class="btn ghost sm" type="button" data-skill-edit="' + i + '">Sửa</button>' +
      '<button class="btn ghost sm danger" type="button" data-skill-del="' + i + '">Xoá</button></div>';
  });
  box.innerHTML = h;
}
function resetSkillForm() {
  editingSkill = null;
  const set = (id, v) => { const el = $('#' + id); if (el) el.value = v; };
  set('skill-name', '');
  set('skill-desc', '');
  set('skill-body', '');
  set('skill-scope', 'global');
  const en = $('#skill-enabled');
  if (en) en.checked = true;
  const sc = $('#skill-scope');
  if (sc) sc.disabled = false;
  const cancel = $('#skill-cancel');
  if (cancel) cancel.classList.add('hidden');
}
function fillSkillForm(s) {
  editingSkill = { name: s.name, source: s.source || 'global' };
  $('#skill-name').value = s.name || '';
  $('#skill-desc').value = s.description || '';
  $('#skill-body').value = s.body || '';
  $('#skill-enabled').checked = s.enabled !== false;
  $('#skill-scope').value = s.source === 'project' ? 'project' : 'global';
  $('#skill-scope').disabled = false;
  $('#skill-cancel').classList.remove('hidden');
  const body = $('#skill-body');
  if (body) body.scrollIntoView({ block: 'center', behavior: 'smooth' });
}
async function saveSkillForm() {
  const name = $('#skill-name').value.trim();
  const description = $('#skill-desc').value.trim();
  const body = $('#skill-body').value.trim();
  const enabled = $('#skill-enabled').checked;
  const source = $('#skill-scope').value === 'project' ? 'project' : 'global';
  if (!name) { toast('Nhập tên kỹ năng.'); return; }
  if (!body) { toast('Nhập nội dung hướng dẫn của kỹ năng.'); return; }
  try {
    await invoke('save_skill', { name, description, body, enabled, source });
    if (editingSkill && (editingSkill.name !== name || editingSkill.source !== source)) {
      try { await invoke('delete_skill', { name: editingSkill.name, source: editingSkill.source }); } catch (e) {}
    }
    resetSkillForm();
    await loadSkills();
    toast('Đã lưu kỹ năng ' + name);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3500);
  }
}
async function toggleSkill(i, enabled) {
  const s = skillsState[i];
  if (!s) return;
  try {
    await invoke('save_skill', { name: s.name, description: s.description || '', body: s.body || '', enabled: !!enabled, source: s.source || 'global' });
    await loadSkills();
    toast(enabled ? 'Đã bật kỹ năng ' + s.name : 'Đã tắt kỹ năng ' + s.name);
  } catch (e) {
    renderSkillsList();
    toast(String(e && e.message ? e.message : e), 3500);
  }
}
async function deleteSkillByIndex(i) {
  const s = skillsState[i];
  if (!s) return;
  const ok = await askConfirm('Xoá kỹ năng?', 'Kỹ năng “' + s.name + '” sẽ bị xoá khỏi ' + (s.source === 'project' ? 'dự án này' : 'thư mục cấu hình') + '. Bạn không thể hoàn tác.', 'Xoá');
  if (!ok) return;
  try {
    await invoke('delete_skill', { name: s.name, source: s.source || 'global' });
    if (editingSkill && editingSkill.name === s.name && editingSkill.source === (s.source || 'global')) resetSkillForm();
    await loadSkills();
    toast('Đã xoá kỹ năng ' + s.name);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3500);
  }
}

/* ------------------------------------------------------------------ */
/* Luat tu dong (rules) trong Cai dat                               */
/* ------------------------------------------------------------------ */
async function loadRules() {
  try {
    const res = await invoke('get_rules');
    rulesState = res && Array.isArray(res.rules) ? res : { rules: [], errors: [] };
    rulesLoaded = true;
    renderRulesList();
  } catch (e) {
    rulesLoaded = false;
    const box = $('#rule-list');
    if (box) box.innerHTML = '<div class="mini-empty bad">Lỗi đọc luật: ' + esc(String(e && e.message ? e.message : e)) + '</div>';
  }
}
function stripRule(r) {
  return {
    name: r.name || '',
    when: r.when || 'before',
    tool: r.tool || '*',
    match: r.match || '',
    action: r.action || 'note',
    message: r.message || '',
    run: r.run || '',
    timeout_seconds: Number(r.timeout_seconds || 60) || 60,
    enabled: r.enabled !== false
  };
}
function sourceItems(source) {
  return (rulesState.rules || []).filter((r) => (r.source || 'global') === source).map(stripRule);
}
function renderRulesList() {
  const box = $('#rule-list');
  if (!box) return;
  let h = '';
  if (rulesState.errors && rulesState.errors.length) {
    h += '<div class="mini-empty bad">Lỗi đọc tệp luật: ' + esc(rulesState.errors.join(' | ')) + '</div>';
  }
  const idxBy = { global: 0, project: 0 };
  const rows = [];
  for (const r of (rulesState.rules || [])) {
    const src = r.source === 'project' ? 'project' : 'global';
    const idx = idxBy[src]++;
    const whenLabel = r.when === 'after' ? 'Sau' : (r.when === 'both' ? 'Trước & sau' : 'Trước');
    const actLabel = r.action === 'block' ? 'Chặn' : (r.action === 'run' ? 'Chạy lệnh' : 'Ghi chú');
    rows.push('<div class="rule-item' + (r.enabled ? '' : ' off') + '">' +
      '<label class="skill-toggle" title="Bật / tắt luật"><input type="checkbox" data-rule-toggle="' + src + ':' + idx + '"' + (r.enabled ? ' checked' : '') + '><span class="toggle-box"></span></label>' +
      '<div class="rule-main"><div class="rule-name">' + esc(r.name || 'Luật') +
      ' <span class="src-tag">' + (src === 'project' ? 'Dự án' : 'Mọi dự án') + '</span>' +
      ' <span class="rule-badge">' + whenLabel + ' · ' + actLabel + '</span></div>' +
      '<div class="rule-desc">Công cụ: ' + esc(r.tool || '*') + (r.match ? ' · khớp: ' + esc(r.match) : '') + '</div>' +
      ((r.message || r.run) ? '<div class="rule-desc">' + esc(r.message || '') + (r.run ? ' · lệnh: ' + esc(r.run) : '') + '</div>' : '') +
      '</div>' +
      '<button class="btn ghost sm" type="button" data-rule-edit="' + src + ':' + idx + '">Sửa</button>' +
      '<button class="btn ghost sm danger" type="button" data-rule-del="' + src + ':' + idx + '">Xoá</button></div>');
  }
  if (!rows.length) h += '<div class="mini-empty">Chưa có luật nào. Thêm luật ở form bên dưới rồi bấm “Lưu luật”.</div>';
  box.innerHTML = h + rows.join('');
}
function resetRuleForm() {
  editingRule = null;
  const set = (id, v) => { const el = $('#' + id); if (el) el.value = v; };
  set('rule-name', '');
  set('rule-when', 'before');
  set('rule-action', 'note');
  set('rule-tool', '*');
  set('rule-match', '');
  set('rule-message', '');
  set('rule-run', '');
  set('rule-scope', 'global');
  const en = $('#rule-enabled');
  if (en) en.checked = true;
  const cancel = $('#rule-cancel');
  if (cancel) cancel.classList.add('hidden');
  const res = $('#rule-test-result');
  if (res) res.innerHTML = '';
}
function fillRuleForm(r, source, index) {
  editingRule = { source, index };
  $('#rule-name').value = r.name || '';
  $('#rule-when').value = r.when || 'before';
  $('#rule-action').value = r.action || 'note';
  $('#rule-tool').value = r.tool || '*';
  $('#rule-match').value = r.match || '';
  $('#rule-message').value = r.message || '';
  $('#rule-run').value = r.run || '';
  $('#rule-scope').value = source === 'project' ? 'project' : 'global';
  $('#rule-enabled').checked = r.enabled !== false;
  $('#rule-cancel').classList.remove('hidden');
  const name = $('#rule-name');
  if (name) name.scrollIntoView({ block: 'center', behavior: 'smooth' });
}
function readRuleForm() {
  return {
    name: $('#rule-name').value.trim(),
    when: $('#rule-when').value,
    action: $('#rule-action').value,
    tool: $('#rule-tool').value.trim() || '*',
    match: $('#rule-match').value.trim(),
    message: $('#rule-message').value.trim(),
    run: $('#rule-run').value.trim(),
    timeout_seconds: 60,
    enabled: $('#rule-enabled').checked
  };
}
async function persistSource(source, list) {
  const res = await invoke('save_rules', { rules: list, source });
  if (res && Array.isArray(res.rules)) rulesState = res;
  rulesLoaded = true;
  renderRulesList();
}
async function saveRuleForm() {
  const item = readRuleForm();
  const src = $('#rule-scope').value === 'project' ? 'project' : 'global';
  if (item.action === 'run' && !item.run) { toast('Chọn hành động “Chạy lệnh kiểm tra” thì cần nhập lệnh run.'); return; }
  if (!item.name) item.name = item.action === 'block' ? 'Luật chặn' : (item.action === 'run' ? 'Luật kiểm tra' : 'Luật ghi chú');
  try {
    if (editingRule && editingRule.source !== src) {
      const oldItems = sourceItems(editingRule.source);
      if (editingRule.index >= 0 && editingRule.index < oldItems.length) oldItems.splice(editingRule.index, 1);
      await persistSource(editingRule.source, oldItems);
      const newItems = sourceItems(src);
      newItems.push(item);
      await persistSource(src, newItems);
    } else if (editingRule) {
      const items = sourceItems(src);
      if (editingRule.index >= 0 && editingRule.index < items.length) items[editingRule.index] = item;
      else items.push(item);
      await persistSource(src, items);
    } else {
      const items = sourceItems(src);
      items.push(item);
      await persistSource(src, items);
    }
    resetRuleForm();
    await loadRules();
    toast('Đã lưu luật ' + item.name);
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 4000);
  }
}
async function toggleRule(source, index, enabled) {
  try {
    const items = sourceItems(source);
    if (index < 0 || index >= items.length) return;
    items[index].enabled = !!enabled;
    await persistSource(source, items);
    toast(enabled ? 'Đã bật luật' : 'Đã tắt luật');
  } catch (e) {
    renderRulesList();
    toast(String(e && e.message ? e.message : e), 3500);
  }
}
async function deleteRuleByIndex(source, index) {
  const items = sourceItems(source);
  const r = items[index];
  if (!r) return;
  const ok = await askConfirm('Xoá luật?', 'Luật “' + (r.name || 'Luật') + '” sẽ bị xoá khỏi ' + (source === 'project' ? 'dự án này' : 'thư mục cấu hình') + '. Bạn không thể hoàn tác.', 'Xoá');
  if (!ok) return;
  try {
    items.splice(index, 1);
    await persistSource(source, items);
    if (editingRule && editingRule.source === source && editingRule.index === index) resetRuleForm();
    await loadRules();
    toast('Đã xoá luật');
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3500);
  }
}
async function testCurrentRule() {
  const out = $('#rule-test-result');
  if (!out) return;
  let args = {};
  const raw = ($('#rule-test-args').value || '').trim();
  if (raw) {
    try {
      args = JSON.parse(raw);
    } catch (e) {
      out.innerHTML = '<span class="test-err">Tham số thử không phải JSON hợp lệ: ' + esc(String(e && e.message ? e.message : e)) + '</span>';
      return;
    }
    if (!args || typeof args !== 'object' || Array.isArray(args)) {
      out.innerHTML = '<span class="test-err">Tham số thử phải là một đối tượng JSON, ví dụ {"path":"build/app.js"}.</span>';
      return;
    }
  }
  const tool = ($('#rule-test-tool').value || '').trim();
  try {
    const res = await invoke('test_rule', { rule: readRuleForm(), tool, args });
    if (!res || !res.ok) {
      out.innerHTML = '<span class="test-err">' + esc((res && res.error) || 'Không thử được luật.') + '</span>';
      return;
    }
    out.innerHTML = (res.matches ? '<span class="test-hit">KHỚP</span> ' : '<span class="test-miss">KHÔNG KHỚP</span> ') + esc(res.note || '');
  } catch (e) {
    out.innerHTML = '<span class="test-err">Lỗi: ' + esc(String(e && e.message ? e.message : e)) + '</span>';
  }
}

function fmtTime(ms) {
  if (!ms) return '—';
  try {
    const d = new Date(ms);
    const p = (n) => String(n).padStart(2, '0');
    return p(d.getDate()) + '/' + p(d.getMonth() + 1) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
  } catch (e) { return '—'; }
}
async function loadSchedTasks() {
  try {
    const list = await invoke('get_scheduled_tasks');
    schedTasks = Array.isArray(list) ? list : [];
  } catch (e) { schedTasks = []; }
  renderSchedList();
}
function renderSchedList() {
  const box = $('#sched-list');
  if (!box) return;
  if (!schedTasks.length) {
    box.innerHTML = '<div class="mcp-empty">Chưa có tác vụ định kỳ nào. Thêm ở form bên dưới hoặc nhờ agent gọi schedule_task.</div>';
    return;
  }
  let html = '';
  for (const t of schedTasks) {
    const on = t.enabled !== false;
    const dt = String(t.daily_time || '').trim();
    const im = Number(t.interval_minutes || 60);
    const when = dt ? ('Mỗi ngày ' + dt) : ('Mỗi ' + im + ' phút');
    const next = t.next_run_at ? (' · lần tới ' + fmtTime(t.next_run_at)) : '';
    html += '<div class="mcp-row' + (on ? '' : ' off') + '">' +
      '<input type="checkbox" data-sched-toggle="' + esc(t.id || '') + '" title="Bật/tắt tác vụ" ' + (on ? 'checked' : '') + '>' +
      '<div class="mcp-info"><div class="mcp-name">' + esc(t.name || 'Tác vụ') + '</div>' +
      '<div class="mcp-cmd" title="' + esc(t.prompt || '') + '">' + esc(when + next) + ' · ' + esc((t.prompt || '').slice(0, 70)) + '</div></div>' +
      '<button class="mini-btn" type="button" data-sched-run="' + esc(t.id || '') + '" title="Chạy ngay">Chạy</button>' +
      '<button class="mini-btn danger" type="button" data-sched-del="' + esc(t.id || '') + '" title="Xoá tác vụ">Xoá</button>' +
      '</div>';
  }
  box.innerHTML = html;
}
async function addSchedTaskFromForm() {
  const name = ($('#sched-name').value || '').trim() || 'Tác vụ định kỳ';
  const prompt = ($('#sched-prompt').value || '').trim();
  const interval = Math.max(1, Math.min(10080, Math.floor(Number(($('#sched-interval').value || 60) || 60))));
  const daily = ($('#sched-daily').value || '').trim();
  const enabled = !!($('#sched-enabled') && $('#sched-enabled').checked);
  const msg = $('#sched-msg');
  if (!prompt) { if (msg) msg.textContent = 'Nhập nội dung việc cần làm.'; return; }
  if (daily && !/^\d{1,2}:\d{2}$/.test(daily)) { if (msg) msg.textContent = 'Giờ HH:MM không hợp lệ (vd 08:30).'; return; }
  const item = { name, prompt, interval_minutes: interval, daily_time: daily, enabled };
  try {
    const list = await invoke('save_scheduled_tasks', { tasks: schedTasks.concat([item]) });
    schedTasks = Array.isArray(list) ? list : [];
    $('#sched-name').value = ''; $('#sched-prompt').value = ''; $('#sched-interval').value = ''; $('#sched-daily').value = '';
    if (msg) msg.textContent = 'Đã thêm tác vụ.';
    renderSchedList();
    toast('Đã thêm tác vụ định kỳ');
  } catch (e) {
    if (msg) msg.textContent = String(e && e.message ? e.message : e);
    toast(String(e && e.message ? e.message : e), 4000);
  }
}
async function toggleSched(id, enabled) {
  const next = schedTasks.map((t) => (t.id === id ? Object.assign({}, t, { enabled }) : t));
  try {
    const list = await invoke('save_scheduled_tasks', { tasks: next });
    schedTasks = Array.isArray(list) ? list : next;
    renderSchedList();
  } catch (e) { toast(String(e && e.message ? e.message : e), 4000); }
}
async function deleteSched(id) {
  try {
    const list = await invoke('delete_scheduled_task', { id });
    schedTasks = Array.isArray(list) ? list : [];
    renderSchedList();
    toast('Đã xoá tác vụ định kỳ');
  } catch (e) { toast(String(e && e.message ? e.message : e), 4000); }
}
async function runSchedNow(id) {
  try {
    await invoke('run_scheduled_task_now', { taskId: id });
    toast('Đã bắt đầu chạy tác vụ định kỳ', 3000);
  } catch (e) { toast(String(e && e.message ? e.message : e), 4500); }
}

/* ------------------------------------------------------------------ */
/* Thao tac chat                                                       */
/* ------------------------------------------------------------------ */
function newChat() {
  currentChatId = null;
  previewPath = null;
  previewMode = 'file';
  attachments = [];
  renderAttachments();
  renderAll();
  renderWorktreeUi();
  $('#input').focus();
}

async function openChat(id) {
  const chat = chats.find((c) => c.id === id);
  if (!chat) return;
  const rootForChat = chat.root || '';
  if (rootForChat && rootForChat !== (settings.root || '')) {
    if (!chat.originRoot) {
      try {
        const st0 = await invoke('git_repo_status', { path: rootForChat });
        if (chat.worktree && (!st0 || !st0.is_repo)) {
          // worktree da bi xoa: tao lai tu repo goc neu con.
          const origin = chat.worktree.repo || rootForChat;
          const wt = await invoke('worktree_create', { chatId: chat.id, repo: origin });
          if (wt && wt.path) {
            chat.root = wt.path;
            chat.worktree = { branch: wt.branch, path: wt.path, repo: wt.repo };
            saveChats();
          }
        } else if (chat.worktree && st0 && st0.is_repo && !chat.originRoot) {
          // chat co worktree nhung thieu originRoot -> lay repo goc tu worktree metadata.
          chat.originRoot = (st0.root || chat.worktree.repo || rootForChat);
          saveChats();
        }
      } catch (e) {}
    }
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
  activeChatId = id;
  previewPath = null;
  previewMode = 'file';
  attachments = [];
  renderAttachments();
  toggleModelMenu(false);
  toggleAttachMenu(false);
  renderAll();
  renderWorktreeUi();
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
    previewMode = 'file';
    attachments = [];
    renderAttachments();
    currentChatId = null;
    toggleModelMenu(false);
    toggleAttachMenu(false);
    renderAll();
    renderWorktreeUi();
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
    previewMode = 'file';
    attachments = [];
    renderAttachments();
    // Doi thu muc thi khong giu cuoc tro chuyen cua thu muc cu.
    const cur = currentChat();
    if (cur && (cur.root || '') !== root) currentChatId = null;
    renderAll();
    renderWorktreeUi();
    toast('Thư mục làm việc: ' + basename(root));
  } catch (e) {
    toast(String(e && e.message ? e.message : e), 3200);
  }
}

function stopChat(id) {
  if (!id) return;
  invoke('stop_agent', { chatId: id }).catch(() => {});
}

async function onSend() {
  if (isChatRunning(currentChatId)) {
    stopChat(currentChatId);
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
    steps: [], subagents: [], done: false, error: null, stopped: false, startedAt: Date.now(), durationMs: 0,
    suggestions: [], feedback: null, undoId: '', undone: false, tokens: null
  };
  chat.exchanges.push(ex);
  chat.updatedAt = Date.now();
  runningChats.add(chat.id);
  activeChatId = chat.id;
  activeExIndex = chat.exchanges.length - 1;
  saveChats();
  renderTopbar();
  renderSidebar();
  if (currentChatId === chat.id) renderMessages(true);
  updateComposer();
  try {
    await invoke('send_message', { text, history: history || [], attachments: atts.map((a) => ({ name: a.name, kind: a.kind, path: a.path || '', data_url: a.data_url || '' })), autoApprove: $('#auto-run').checked, chatId: chat.id });
  } catch (e) {
    ex.error = String(e && e.message ? e.message : e);
    ex.done = true;
    runningChats.delete(chat.id);
    saveChats();
    renderSidebar();
    if (currentChatId === chat.id) renderMessages();
    updateComposer();
  }
  if (currentChatId === chat.id) input.focus();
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
  const chat = currentChat();
  if (!chat || isChatRunning(chat.id) || ei !== chat.exchanges.length - 1) return;
  const ex = chat.exchanges[ei];
  if (!ex || !ex.user || (ex.attachments && ex.attachments.length)) return;
  const history = rebuildHistory(chat, ei);
  chat.exchanges.splice(ei, 1);
  chat.apiMessages = history;
  await beginExchange(chat, ex.user, [], history);
}

function notifyChatDone(chat, ex) {
  const bg = chat.id !== currentChatId || document.hidden;
  const title = chat.title || 'Cuộc trò chuyện';
  if (ex.error) {
    if (bg) {
      toast('Lỗi trong “' + title + '”: ' + String(ex.error).slice(0, 120), 6000);
      invoke('notify_user', { title: 'Dyllo Agent gặp lỗi', body: title + ': ' + String(ex.error).slice(0, 140) }).catch(() => {});
    }
  } else if (bg) {
    toast('Xong: ' + title, 5000);
    invoke('notify_user', { title: 'Dyllo Agent đã trả lời xong', body: title }).catch(() => {});
  } else {
    toast('Dyllo Agent đã trả lời xong');
  }
}

function handleEvent(ev) {
  if (!ev || !ev.type) return;
  if (ev.type === 'confirm_request') {
    enqueuePrompt({ type: 'confirm', command: ev.command || '', reason: ev.reason || '', chatId: ev.chat_id || '', requestId: ev.request_id, diff: ev.diff || null });
    return;
  }
  if (ev.type === 'ask_request') {
    enqueuePrompt({ type: 'ask', question: ev.question || '', options: ev.options || [], chatId: ev.chat_id || '', requestId: ev.request_id });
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
  if (ev.type === 'scheduled_start' || ev.type === 'scheduled_updated') {
    if (ev.type === 'scheduled_start') toast('Đang chạy tác vụ định kỳ: ' + (ev.title || ''), 4000);
    syncChatsFromBackend();
    return;
  }
  if (ev.type === 'scheduled_done') {
    syncChatsFromBackend();
    return;
  }
  const targetId = ev.chat_id || activeChatId || currentChatId;
  const chat = chats.find((c) => c.id === targetId) || chats.find((c) => c.id === currentChatId);
  if (!chat) return;
  const ex = chat.exchanges.slice().reverse().find((x) => !x.done && !x.error) || chat.exchanges[chat.exchanges.length - 1];
  if (!ex) return;
  const isActive = chat.id === currentChatId;
  if (ev.type === 'web_preview') {
    if (isActive) openWebTab(ev.url || '');
    return;
  }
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
    case 'subagent_start':
      ex.subagents = ex.subagents || [];
      ex.subagents.push({ id: ev.id || '', role: ev.role || 'general', task: ev.task || '', status: 'running', note: 'Đang khởi động…', ok: false, report: '' });
      break;
    case 'subagent_update': {
      const s = (ex.subagents || []).find((x) => x.id === ev.id);
      if (s && s.status === 'running' && ev.note) s.note = ev.note;
      break;
    }
    case 'subagent_end': {
      const s = (ex.subagents || []).find((x) => x.id === ev.id);
      if (s) {
        s.status = 'done';
        s.ok = !!ev.ok;
        s.report = ev.report || '';
        s.note = '';
      }
      break;
    }
    case 'review_start':
      ex.reviewRunning = true;
      if (isActive) { renderMessages(); toast('Đang rà soát độc lập thay đổi (reviewer)…', 4000); }
      break;
    case 'review_end':
      ex.reviewRunning = false;
      ex.reviewReport = ev.report || '';
      saveChats();
      break;
    case 'usage': {
      const cost = typeof ev.cost_usd === 'number' ? ev.cost_usd : null;
      ex.tokens = { in: ev.tokens_in || 0, out: ev.tokens_out || 0, cost_usd: cost };
      const tt = chatTotal(chat);
      chat.tokens = { in: tt.in, out: tt.out, cost_usd: tt.cost };
      if (isActive) updateUsage();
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
        old.added = (old.added || 0) + (ev.added || 0);
        old.removed = (old.removed || 0) + (ev.removed || 0);
      } else {
        chat.changes.push({ path: ev.path, added: ev.added || 0, removed: ev.removed || 0, runId: ex.undoId || '' });
      }
      if (isActive) refreshPanelSoon();
      break;
    }
    case 'artifact': {
      chat.changes = chat.changes || [];
      if (!chat.changes.find((c) => c.path === ev.path)) chat.changes.push({ path: ev.path, added: 0, removed: 0 });
      if (isActive) {
        refreshPanelSoon();
        openPreview(ev.path);
      }
      break;
    }
    case 'tree_changed':
      if (isActive) refreshPanelSoon();
      break;
    case 'undo_ready': {
      ex.undoId = ev.id || '';
      if (chat.changes && Array.isArray(ev.files)) {
        const set = new Set(ev.files);
        for (const c of chat.changes) {
          if (set.has(c.path)) c.runId = ex.undoId;
        }
        saveChats();
      }
      break;
    }
    case 'history_compacted':
      if (isActive) toast('Đã nén lịch sử trò chuyện để tiết kiệm token.', 4000);
      break;
    case 'payload_trimmed':
      ex.steps.push({ type: 'notice', text: ev.message || 'Đã rút gọn ngữ cảnh/ảnh để tránh giới hạn body của meoai.' });
      if (isActive) toast(ev.message || 'Đã rút gọn ngữ cảnh để tránh giới hạn meoai.', 5000);
      break;
    case 'scheduled_start':
    case 'scheduled_done':
      if (ev.type === 'scheduled_start') toast('Đang chạy tác vụ định kỳ: ' + (ev.title || ''), 4000);
      else toast('Tác vụ định kỳ đã xong', 4000);
      break;
    case 'api_notice':
      if (isActive) toast(ev.message || 'Đang chờ để tránh giới hạn tần suất.', 5000);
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
      clearPromptsForChat(chat.id);
      break;
    case 'done':
      runningChats.delete(chat.id);
      clearPromptsForChat(chat.id);
      ex.done = true;
      ex.durationMs = Date.now() - (ex.startedAt || Date.now());
      chat.updatedAt = Date.now();
      saveChats();
      renderSidebar();
      if (isActive) updateComposer();
      if (isActive) refreshPanelSoon();
      notifyChatDone(chat, ex);
      break;
  }
  if (isActive) renderMessages();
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
  $('#btn-template').onclick = openTemplateModal;
  $('#template-close').onclick = closeTemplateModal;
  $('#template-cancel').onclick = closeTemplateModal;
  $('#template-browse').onclick = browseTemplateParent;
  $('#template-create').onclick = createTemplateProject;
  $('#template-list').onclick = (e) => { const c = e.target.closest('[data-tpl]'); if (c) selectTemplate(c.dataset.tpl); };
  $('#template-overlay').onclick = (e) => { if (e.target === $('#template-overlay')) closeTemplateModal(); };
  $('#template-name').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); createTemplateProject(); } });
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
    const stop = e.target.closest('.ci-stop');
    if (stop) {
      e.stopPropagation();
      stopChat(stop.dataset.stop);
      return;
    }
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
        if (isChatRunning(chat.id)) { stopChat(chat.id); runningChats.delete(chat.id); }
        if (chat.worktree) {
          try { await invoke('worktree_discard', { chatId: chat.id }); } catch (e) {}
        }
        chats = chats.filter((c) => c.id !== chat.id);
        if (currentChatId === chat.id) { currentChatId = null; activeChatId = null; previewPath = null; }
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
  const wtBtn = $('#btn-worktree');
  if (wtBtn) wtBtn.onclick = onWorktreeClick;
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
    const subStop = e.target.closest('[data-sub-stop]');
    if (subStop) {
      const id = subStop.dataset.subStop;
      subStop.disabled = true;
      invoke('stop_subagent', { id }).catch(() => {});
      const ch = currentChat();
      for (const x of ((ch && ch.exchanges) || [])) {
        const s = (x.subagents || []).find((y) => y.id === id);
        if (s && s.status === 'running') s.note = 'Đang dừng…';
      }
      renderMessages();
      return;
    }
    const chip = e.target.closest('.sugg-chip');
    if (chip) {
      if (isChatRunning(currentChatId)) return;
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
        previewMode = 'file';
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
    const chgAccept = e.target.closest('[data-chg-accept]');
    if (chgAccept) {
      e.stopPropagation();
      const p = chgAccept.dataset.chgAccept;
      const ch = currentChat();
      if (ch && ch.changes) {
        ch.changes = ch.changes.filter((c) => c.path !== p);
        saveChats();
        if (previewPath === p && previewMode === 'diff') { previewPath = null; previewMode = 'file'; }
        renderPanel();
        toast('Đã chấp nhận thay đổi tệp.');
      }
      return;
    }
    const chgReject = e.target.closest('[data-chg-reject]');
    if (chgReject) {
      e.stopPropagation();
      const p = chgReject.dataset.chgReject;
      const run = chgReject.dataset.run || '';
      const ok = await askConfirm('Từ chối thay đổi tệp?', 'Tệp “' + p + '” sẽ được khôi phục về trạng thái trước khi Dyllo sửa (hoặc xoá nếu là tệp mới tạo). Bạn có thể thực hiện lại sau.', 'Khôi phục');
      if (!ok) return;
      try {
        const res = await invoke('revert_file_change', { runId: run || null, path: p });
        const ch = currentChat();
        if (ch && ch.changes) ch.changes = ch.changes.filter((c) => c.path !== p);
        if (previewPath === p && previewMode === 'diff') { previewPath = null; previewMode = 'file'; }
        treeCache.clear();
        saveChats();
        renderPanel();
        toast(res && res.removed ? 'Đã xoá tệp mới tạo và từ chối thay đổi.' : 'Đã khôi phục tệp về trạng thái trước khi sửa.');
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 4500);
      }
      return;
    }
    const backChg = e.target.closest('[data-act="back-changes"]');
    if (backChg) {
      previewPath = null;
      previewMode = 'file';
      renderPanel();
      return;
    }
    const openFull = e.target.closest('[data-act="open-full-preview"]');
    if (openFull) {
      if (previewPath) openPreview(previewPath);
      return;
    }
    const docEdit = e.target.closest('[data-act="doc-edit-open"]');
    if (docEdit) {
      const p = previewPath || '';
      const isPptx = p.toLowerCase().endsWith('.pptx');
      const isXlsx = p.toLowerCase().endsWith('.xlsx');
      const tip = isPptx ? 'Nhập JSON {\"slide\":1,\"title\":\"...\",\"bullets\":[\"a\"]} (hoặc {\"op\":\"replace\",\"find\":\"a\",\"replace\":\"b\"})'
        : (isXlsx ? 'Nhập JSON {\"op\":\"set_cell\",\"row\":2,\"col\":1,\"value\":123} hoặc {\"op\":\"replace\",\"find\":\"a\",\"replace\":\"b\"}'
          : 'Nhập JSON {\"op\":\"replace\",\"find\":\"cũ\",\"replace\":\"mới\"} hoặc {\"op\":\"append\",\"text\":\"thêm\"}');
      const raw = await askText('Sửa tài liệu ' + p, tip);
      if (!raw) return;
      let args = null;
      try { args = JSON.parse(raw); } catch (err) { toast('JSON không hợp lệ: ' + String(err && err.message ? err.message : err), 4500); return; }
      if (!args || typeof args !== 'object') { toast('Cần một đối tượng JSON.'); return; }
      if (isPptx && !args.op && (args.title || args.bullets)) { args = { op: 'set_slide', ...args }; }
      const payload = Object.assign({ path: p }, args);
      try {
        const res = await invoke('edit_document', { args: payload });
        toast(String((res && res.message) || res || 'Đã sửa tài liệu'), 4500);
        renderPanel();
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 5000);
      }
      return;
    }
    const dirBtn = e.target.closest('[data-dir]');
    if (dirBtn) {
      const p = dirBtn.dataset.dir;
      if (treeExpanded.has(p)) treeExpanded.delete(p); else treeExpanded.add(p);
      treeSeq++;
      renderTreePreserveScroll();
      return;
    }
    const fileBtn = e.target.closest('[data-file]');
    if (fileBtn) {
      if (fileBtn.classList.contains('change-row')) {
        handleFileDiffClick(fileBtn.dataset.file, fileBtn.dataset.run || '');
      } else {
        openPreview(fileBtn.dataset.file);
      }
      return;
    }
    const back = e.target.closest('[data-act="back-preview"]');
    if (back) { previewPath = null; previewMode = 'file'; renderPanel(); return; }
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
  $('#confirm-allow').onclick = () => finishConfirm(true);
  $('#confirm-deny').onclick = () => finishConfirm(false);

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
  $('#share-list').onclick = async (e) => {
    const cp = e.target.closest('[data-share-copy]');
    if (cp) {
      const s = sharesState.find((x) => x.id === cp.dataset.shareCopy);
      if (!s || !s.link) return;
      const ok = await copyText(s.link);
      toast(ok ? 'Đã sao chép link' : 'Không sao chép được');
      return;
    }
    const rv = e.target.closest('[data-share-revoke]');
    if (rv) {
      const id = rv.dataset.shareRevoke;
      rv.disabled = true;
      try {
        await invoke('revoke_share', { id });
        toast('Đã thu hồi trang chia sẻ');
        await loadShares();
      } catch (err) {
        rv.disabled = false;
        toast(String(err && err.message ? err.message : err), 3200);
      }
    }
  };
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
  /* GitHub 1 cham */
  const ghLogin = $('#gh-login');
  if (ghLogin) ghLogin.onclick = async () => {
    ghLogin.disabled = true;
    try {
      const r = await invoke('gh_login_start');
      ghInfo = Object.assign({}, ghInfo || {}, { installed: true, logged_in: false, running: true, code: (r && r.code) || '', error: '' });
      renderGithub();
      toast('Đã mở trang đăng nhập GitHub. Nhập mã 1 lần (nếu có) để hoàn tất.');
      setTimeout(loadGithub, 1200);
      startGhPoll();
    } catch (e) {
      ghLogin.disabled = false;
      toast(String(e && e.message ? e.message : e), 4500);
    }
  };
  const ghRefresh = $('#gh-refresh');
  if (ghRefresh) ghRefresh.onclick = () => loadGithub();
  /* OAuth */
  const oauthList = $('#oauth-list');
  if (oauthList) oauthList.onclick = async (e) => {
    const msg = $('#oauth-msg');
    const guidedBtn = e.target.closest('[data-oauth-guided]');
    if (guidedBtn) {
      const key = guidedBtn.dataset.oauthGuided;
      try {
        const r = await invoke('oauth_guided', { key, openConsole: true });
        const box = oauthList.querySelector('[data-oauth-steps="' + key + '"]');
        if (box) {
          const steps = (r && Array.isArray(r.steps)) ? r.steps : [];
          box.innerHTML = '<div class="oauth-steps-title">Các bước kết nối ' + esc(r.label || key) + '</div>' +
            steps.map((s) => '<div class="oauth-step">' + esc(s) + '</div>').join('') +
            ((r && r.redirect_uri) ? '<div class="oauth-step-redirect">Redirect URI: <code>' + esc(r.redirect_uri) + '</code> <button class="mini-btn" type="button" data-oauth-copy="' + esc(r.redirect_uri) + '">Sao chép</button></div>' : '');
          box.classList.remove('hidden');
          const row = guidedBtn.closest('.oauth-row');
          const form = row && row.querySelector('.oauth-cfg');
          if (form && !(r && r.configured)) form.classList.remove('hidden');
        }
        if (msg) msg.textContent = (r && Array.isArray(r.notes) && r.notes.length) ? r.notes.join(' ') : '';
        await loadOauth();
        if (r && r.configured) startOauthPoll();
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 4500);
      }
      return;
    }
    const copyBtn = e.target.closest('[data-oauth-copy]');
    if (copyBtn) {
      const ok = await copyText(copyBtn.dataset.oauthCopy || '');
      toast(ok ? 'Đã sao chép Redirect URI' : 'Không sao chép được');
      return;
    }
    const cfgBtn = e.target.closest('[data-oauth-cfg]');
    if (cfgBtn) {
      const row = cfgBtn.closest('.oauth-row');
      const form = row && row.querySelector('.oauth-cfg');
      if (form) form.classList.toggle('hidden');
      return;
    }
    const saveBtn = e.target.closest('[data-oauth-save]') || e.target.closest('[data-oauth-save-connect]');
    if (saveBtn) {
      const doConnect = saveBtn.hasAttribute('data-oauth-save-connect');
      const key = saveBtn.dataset.oauthSave || saveBtn.dataset.oauthSaveConnect;
      const row = saveBtn.closest('.oauth-row');
      const cidEl = row && row.querySelector('[data-oauth-cid]');
      const secEl = row && row.querySelector('[data-oauth-sec]');
      const cid = cidEl ? String(cidEl.value || '').trim() : '';
      const sec = secEl ? String(secEl.value || '').trim() : '';
      saveBtn.disabled = true;
      try {
        const r = await invoke('oauth_save', { key, clientId: cid, clientSecret: sec });
        oauthState = r || oauthState;
        renderOauth();
        toast('Đã lưu Client ID / Secret');
        if (doConnect) {
          try {
            const c = await invoke('oauth_connect', { key });
            if (msg) msg.textContent = c && c.url ? 'Nếu trình duyệt không tự mở, dùng link đăng nhập: ' + c.url : '';
            toast('Đã mở trang đăng nhập trong trình duyệt. Hoàn tất rồi quay lại đây.');
            await loadOauth();
            startOauthPoll();
          } catch (errConn) {
            toast(String(errConn && errConn.message ? errConn.message : errConn), 4500);
          }
        }
      } catch (err) {
        saveBtn.disabled = false;
        toast(String(err && err.message ? err.message : err), 4000);
      }
      return;
    }
    const connBtn = e.target.closest('[data-oauth-connect]');
    if (connBtn) {
      const key = connBtn.dataset.oauthConnect;
      try {
        const r = await invoke('oauth_connect', { key });
        if (msg) msg.textContent = r && r.url ? 'Nếu trình duyệt không tự mở, dùng link đăng nhập: ' + r.url : '';
        toast('Đã mở trang đăng nhập trong trình duyệt. Hoàn tất rồi quay lại đây.');
        await loadOauth();
        startOauthPoll();
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 4500);
      }
      return;
    }
    const discBtn = e.target.closest('[data-oauth-disc]');
    if (discBtn) {
      const key = discBtn.dataset.oauthDisc;
      try {
        const r = await invoke('oauth_disconnect', { key });
        oauthState = r || oauthState;
        renderOauth();
        if (msg) msg.textContent = '';
        toast('Đã ngắt kết nối ứng dụng');
      } catch (err) {
        toast(String(err && err.message ? err.message : err), 4000);
      }
    }
  };
  /* Giong doc Windows */
  const ttsRefresh = $('#tts-refresh');
  if (ttsRefresh) ttsRefresh.onclick = () => loadTtsVoices();
  const ttsVoice = $('#tts-voice');
  if (ttsVoice) ttsVoice.onchange = (e) => { try { localStorage.setItem('dyllo-tts-voice', e.target.value || ''); } catch (err) {} };
  const ttsTest = $('#tts-test');
  if (ttsTest) ttsTest.onclick = async () => {
    ttsTest.disabled = true;
    try {
      await invoke('tts_speak', { text: 'Xin chào, đây là giọng đọc của Dyllo Agent.', voice: (ttsVoice && ttsVoice.value) || null });
    } catch (err) {
      toast('Không đọc được: ' + String(err && err.message ? err.message : err), 4500);
    }
    ttsTest.disabled = false;
  };
  $('#mcp-save').onclick = async () => {
    if (!mcpLoaded) { toast('Chưa đọc được cấu hình MCP. Đóng rồi mở lại Cài đặt.', 3200); return; }
    const r = readMcpForm();
    if (r.err) { toast(r.err, 3200); return; }
    const prev = mcpServers[r.name] || {};
    const cfg = { command: r.cfg.command, args: r.cfg.args, env: r.cfg.env, url: r.cfg.url, headers: r.cfg.headers };
    if (prev.disabled) cfg.disabled = true;
    mcpServers[r.name] = cfg;
    renderMcpList();
    await persistMcp('Đã lưu server MCP ' + r.name);
    fillMcpForm('', {});
    const msg = $('#mcp-msg');
    if (msg) msg.textContent = 'Đã lưu "' + r.name + '". Server tự khởi động ở lượt chat sau.';
  };
  /* Ky nang & luat trong Cai dat */
  const skillPushBtn = $('#skill-push');
  if (skillPushBtn) skillPushBtn.onclick = () => runSkillSync('push', skillPushBtn);
  const skillPullBtn = $('#skill-pull');
  if (skillPullBtn) skillPullBtn.onclick = () => runSkillSync('pull', skillPullBtn);
  $('#skill-save').onclick = saveSkillForm;
  $('#skill-cancel').onclick = resetSkillForm;
  $('#skill-list').onchange = (e) => {
    const cb = e.target.closest('[data-skill-toggle]');
    if (!cb) return;
    toggleSkill(+cb.dataset.skillToggle, cb.checked);
  };
  $('#skill-list').onclick = (e) => {
    const ed = e.target.closest('[data-skill-edit]');
    if (ed) {
      const s = skillsState[+ed.dataset.skillEdit];
      if (s) fillSkillForm(s);
      return;
    }
    const del = e.target.closest('[data-skill-del]');
    if (del) deleteSkillByIndex(+del.dataset.skillDel);
  };
  $('#rule-save').onclick = saveRuleForm;
  $('#rule-cancel').onclick = resetRuleForm;
  $('#rule-test').onclick = testCurrentRule;
  $('#rule-list').onchange = (e) => {
    const cb = e.target.closest('[data-rule-toggle]');
    if (!cb) return;
    const parts = String(cb.dataset.ruleToggle || '').split(':');
    if (parts.length === 2) toggleRule(parts[0], +parts[1], cb.checked);
  };
  $('#rule-list').onclick = (e) => {
    const ed = e.target.closest('[data-rule-edit]');
    if (ed) {
      const parts = String(ed.dataset.ruleEdit || '').split(':');
      if (parts.length === 2) {
        const items = sourceItems(parts[0]);
        if (items[+parts[1]]) fillRuleForm(items[+parts[1]], parts[0], +parts[1]);
      }
      return;
    }
    const del = e.target.closest('[data-rule-del]');
    if (del) {
      const parts = String(del.dataset.ruleDel || '').split(':');
      if (parts.length === 2) deleteRuleByIndex(parts[0], +parts[1]);
    }
  };
  /* Tac vu dinh ky trong Cai dat */
  const schedAdd = $('#sched-add');
  if (schedAdd) schedAdd.onclick = addSchedTaskFromForm;
  const schedList = $('#sched-list');
  if (schedList) {
    schedList.onchange = (e) => {
      const cb = e.target.closest('[data-sched-toggle]');
      if (cb) toggleSched(cb.dataset.schedToggle, cb.checked);
    };
    schedList.onclick = (e) => {
      const run = e.target.closest('[data-sched-run]');
      if (run) { runSchedNow(run.dataset.schedRun); return; }
      const del = e.target.closest('[data-sched-del]');
      if (del) deleteSched(del.dataset.schedDel);
    };
  }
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
  try {
    const ids = await invoke('get_running');
    (ids || []).forEach((id) => { if (id) runningChats.add(id); });
  } catch (e) {}
  await listen('chats_changed', async () => {
    if (runningChats.size) return;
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
