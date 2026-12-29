"""Giao diện chính của Dyllo Agent (cửa sổ app, kiểu thanh bên + khung chat)."""

from __future__ import annotations

import json
import os
import queue
import sys
import threading
import time
import tkinter as tk
import tkinter.ttk as ttk
import uuid
from pathlib import Path
from tkinter import filedialog

import dyllo
from dyllo_cards import ConfirmDialog, PromptDialog, ReasoningCard, ToolCard
from dyllo_panel import WorkspacePanel
from dyllo_theme import (
    ACCENT, ACCENT_DARK, ACCENT_HOVER, BG, BLUE, BORDER, BTN_DARK, BTN_DARK_HOVER,
    CARD, CARD_HOVER, CHIP_BG, CODE_BG, DIM, ERR_BG, FONTS, GREEN, MUTED, PINK, RED,
    SIDEBAR, TEXT, USER_BG, YELLOW, attach_hover_click, fmt_dur, fmt_tokens,
    init_style, mix, rel_time, rounded_points, setup_fonts, short,
)
from dyllo_widgets import MarkdownView, RoundedButton, ScrollFrame

APP_DIR = Path(__file__).resolve().parent
CHATS_DIR = APP_DIR / "chats"
SEARCH_HINT = "Tìm cuộc trò chuyện…"
NEW_TITLE = "Cuộc trò chuyện mới"


def load_all_chats() -> list:
    chats: list = []
    if CHATS_DIR.is_dir():
        for f in CHATS_DIR.glob("*.json"):
            try:
                data = json.loads(f.read_text(encoding="utf-8"))
            except Exception:  # noqa: BLE001
                continue
            if not isinstance(data, dict) or not data.get("id") or not isinstance(data.get("items"), list):
                continue
            data.setdefault("title", NEW_TITLE)
            data.setdefault("project", str(Path.home()))
            data.setdefault("messages", [])
            data.setdefault("created", 0)
            data.setdefault("updated", data.get("created") or 0)
            data.setdefault("tokens_in", 0)
            data.setdefault("tokens_out", 0)
            chats.append(data)
    chats.sort(key=lambda c: c.get("updated", 0), reverse=True)
    return chats


def save_chat_file(chat: dict) -> None:
    if not chat or not chat.get("items"):
        return
    try:
        CHATS_DIR.mkdir(parents=True, exist_ok=True)
        path = CHATS_DIR / f"{chat['id']}.json"
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(chat, ensure_ascii=False, indent=1), encoding="utf-8")
        os.replace(tmp, path)
    except OSError:
        pass


def short_model(mid: str) -> str:
    s = str(mid or "").split("/")[-1]
    return s if len(s) <= 30 else s[:29] + "…"


class DylloApp:
    def __init__(self, root: tk.Tk):
        self.root = root
        self.cfg = dyllo.load_config()
        self.workdir = Path.home()
        self.models: list = []
        self.chats: list = load_all_chats()
        self.chat: dict | None = None
        self.q: "queue.Queue[tuple]" = queue.Queue()
        self.agent = None
        self.busy = False
        self._turn: dict | None = None
        self._turn_body = None
        self._turn_status = None
        self._spin = 0
        self._settings_win = None
        self._settings_models_box = None
        self._settings_status = None
        self._pending_confirms: list = []
        self._md_views: list = []
        self._tool_cards: list = []
        self._reason_cards: list = []
        self._wrap_labels: list = []
        self._user_bubbles: list = []
        self._error_labels: list = []
        self._resize_job = None
        self._last_chat_w = 0
        self._input_lines = 1
        self.welcome = None
        self._search_active = False
        self.panel = None
        self.panel_visible = False

        setup_fonts()
        root.title(f"Dyllo Agent {dyllo.VERSION}")
        root.configure(bg=BG)
        sw, sh = root.winfo_screenwidth(), root.winfo_screenheight()
        w, h = min(1380, max(1020, sw - 60)), min(860, max(620, sh - 80))
        root.geometry(f"{w}x{h}+{max(0, (sw - w) // 2)}+{max(0, (sh - h) // 2 - 10)}")
        root.minsize(980, 620)
        init_style(root)
        self.auto_var = tk.BooleanVar(master=root, value=False)

        self._build_ui()

        root.protocol("WM_DELETE_WINDOW", self._on_close)
        root.bind_all("<MouseWheel>", self._on_mousewheel)
        root.bind("<Control-n>", lambda e: (self._new_chat(), "break")[1])
        root.bind("<Control-f>", self._focus_search)
        root.bind("<Control-b>", lambda e: (self._toggle_sidebar(), "break")[1])
        root.bind("<Control-Shift-e>", lambda e: (self._toggle_panel(), "break")[1])
        root.bind("<Control-Shift-E>", lambda e: (self._toggle_panel(), "break")[1])
        root.bind("<Control-comma>", lambda e: (self._open_settings(), "break")[1])

        if self.chats:
            self._select_chat(self.chats[0]["id"])
        else:
            self._new_chat()
        if w >= 1100:
            self._show_panel("files")
        self.root.after(60, self._poll)
        self.root.after(180, self._tick)
        self.root.after(150, lambda: self._apply_wrap_widths())
        self.root.after(200, self.input.focus_set)
        if not self.cfg.get("api_key") or not self.cfg.get("model"):
            self.root.after(400, self._open_settings)
        elif self.cfg.get("api_key"):
            self._load_models_async()

    # ------------------------------------------------------------ khung chung

    def _build_ui(self) -> None:
        self._build_sidebar()
        self.main = tk.Frame(self.root, bg=BG)
        self.main.pack(side="left", fill="both", expand=True)
        self._build_topbar()
        self.body = tk.Frame(self.main, bg=BG)
        self.body.pack(fill="both", expand=True)
        self.chat_area = tk.Frame(self.body, bg=BG)
        self.chat_area.pack(side="left", fill="both", expand=True)
        self._build_composer()
        self._build_chat()
        self.panel = WorkspacePanel(self.body, self)

    # ------------------------------------------------------------ thanh bên

    def _build_sidebar(self) -> None:
        self.sidebar = tk.Frame(self.root, bg=SIDEBAR, width=276)
        self.sidebar.pack(side="left", fill="y")
        self.sidebar.pack_propagate(False)
        tk.Frame(self.sidebar, bg=BORDER, width=1).pack(side="right", fill="y")

        head = tk.Frame(self.sidebar, bg=SIDEBAR)
        head.pack(fill="x", padx=16, pady=(18, 14))
        mark = tk.Canvas(head, width=34, height=34, bg=SIDEBAR, highlightthickness=0, bd=0)
        mark.pack(side="left")
        mark.create_polygon(rounded_points(1, 1, 33, 33, 10), smooth=True, splinesteps=20, fill=ACCENT_DARK)
        mark.create_polygon(rounded_points(1, 1, 33, 27, 10), smooth=True, splinesteps=20, fill=ACCENT)
        mark.create_text(17, 16, text="D", fill="#1a102e", font=FONTS["brand"])
        brand = tk.Frame(head, bg=SIDEBAR)
        brand.pack(side="left", padx=(10, 0))
        tk.Label(brand, text="Dyllo Agent", bg=SIDEBAR, fg=TEXT, font=FONTS["brand"], anchor="w").pack(anchor="w")
        tk.Label(brand, text="AI coding agent", bg=SIDEBAR, fg=DIM, font=FONTS["tiny"], anchor="w").pack(anchor="w")
        tk.Label(head, text="v" + dyllo.VERSION, bg=SIDEBAR, fg=DIM, font=FONTS["tiny"]).pack(side="right", pady=(2, 0))

        RoundedButton(self.sidebar, "＋  Cuộc trò chuyện mới", self._new_chat, bg=ACCENT,
                      fg="#1a102e", hover=ACCENT_HOVER, font_key="small_bold",
                      padx=38, pady=9, radius=10).pack(anchor="w", padx=16, pady=(0, 8))
        self._sidebar_action("▤  Mở thư mục làm việc…", self._change_dir)

        sf = tk.Frame(self.sidebar, bg=BORDER)
        sf.pack(fill="x", padx=16, pady=(8, 8))
        sin = tk.Frame(sf, bg=CARD)
        sin.pack(fill="x", padx=1, pady=1)
        tk.Label(sin, text="⌕", bg=CARD, fg=DIM, font=FONTS["sym"]).pack(side="left", padx=(9, 2))
        self.search_box = tk.Entry(sin, bg=CARD, fg=TEXT, insertbackground=ACCENT, relief="flat",
                                   bd=0, highlightthickness=0, font=FONTS["small"], width=20)
        self.search_box.pack(side="left", fill="x", expand=True, padx=(0, 8), pady=7)
        self._set_search_placeholder()
        self.search_box.bind("<FocusIn>", self._on_search_focus_in)
        self.search_box.bind("<FocusOut>", self._on_search_focus_out)
        self.search_box.bind("<KeyRelease>", self._on_search_key)

        bottom = tk.Frame(self.sidebar, bg=SIDEBAR)
        bottom.pack(side="bottom", fill="x")
        tk.Frame(bottom, bg=BORDER, height=1).pack(fill="x", padx=14, pady=(4, 8))
        card = tk.Frame(bottom, bg=CARD)
        card.pack(fill="x", padx=14, pady=(0, 8))
        tk.Label(card, text="TOKEN ĐÃ DÙNG", bg=CARD, fg=DIM, font=FONTS["tiny"],
                 anchor="w").pack(fill="x", padx=10, pady=(7, 0))
        self.tokens_lbl = tk.Label(card, text="0 vào · 0 ra", bg=CARD, fg=TEXT,
                                   font=FONTS["small_bold"], anchor="w")
        self.tokens_lbl.pack(fill="x", padx=10, pady=(1, 8))
        self._sidebar_action("⚙  Cài đặt", self._open_settings, parent=bottom, pady=(0, 8))

        self.sidebar_scroll = ScrollFrame(self.sidebar, SIDEBAR)
        self.sidebar_scroll.pack(fill="both", expand=True, padx=(0, 2), pady=(0, 4))
        self.sidebar_list = self.sidebar_scroll.inner

    def _sidebar_action(self, text: str, command, parent: tk.Misc | None = None,
                        pady=1) -> tk.Frame:
        holder = parent if parent is not None else self.sidebar
        row = tk.Frame(holder, bg=SIDEBAR, cursor="hand2")
        row.pack(fill="x", padx=10, pady=pady)
        lbl = tk.Label(row, text=text, bg=SIDEBAR, fg="#cfc9de", font=FONTS["small"],
                       anchor="w", padx=8, pady=7)
        lbl.pack(fill="x")

        def paint(color: str, fg: str) -> None:
            row.configure(bg=color)
            lbl.configure(bg=color, fg=fg)

        for w in (row, lbl):
            w.bind("<Enter>", lambda e: paint(CARD, TEXT))
            w.bind("<Leave>", lambda e: paint(SIDEBAR, "#cfc9de"))
            w.bind("<Button-1>", lambda e: command())
        return row

    # ------------------------------------------------------------ tìm kiếm

    def _set_search_placeholder(self) -> None:
        self.search_box.delete(0, "end")
        self.search_box.insert(0, SEARCH_HINT)
        self.search_box.configure(fg=DIM)
        self._search_active = False

    def _on_search_focus_in(self, _e=None) -> None:
        if not self._search_active:
            self.search_box.delete(0, "end")
            self.search_box.configure(fg=TEXT)
            self._search_active = True

    def _on_search_focus_out(self, _e=None) -> None:
        if self._search_active and not self.search_box.get().strip():
            self._set_search_placeholder()

    def _on_search_key(self, _e=None) -> None:
        if self._search_active:
            self._refresh_sidebar()

    def _focus_search(self, _e=None):
        if not self.sidebar.winfo_ismapped():
            self.sidebar.pack(side="left", fill="y", before=self.main)
            self.root.after(60, self._apply_wrap_widths)
        self.search_box.focus_set()
        self._on_search_focus_in()
        return "break"

    # ------------------------------------------------------------ cuộn chuột

    def _on_mousewheel(self, event):
        try:
            node = self.root.winfo_containing(event.x_root, event.y_root)
        except tk.TclError:
            return None
        while node is not None:
            target = getattr(node, "_scroll_target", None)
            if target is not None:
                try:
                    first, last = target.yview()
                except tk.TclError:
                    return None
                if float(first) > 0.0 or float(last) < 1.0:
                    target.yview_scroll(int(-event.delta / 120), "units")
                    return "break"
            node = getattr(node, "master", None)
        return None

    def _toggle_sidebar(self) -> None:
        if self.sidebar.winfo_ismapped():
            self.sidebar.pack_forget()
        else:
            self.sidebar.pack(side="left", fill="y", before=self.main)
        self.root.after(80, self._apply_wrap_widths)

    def _update_dir_label(self) -> None:
        name = self.workdir.name or str(self.workdir)
        if len(name) > 24:
            name = name[:23] + "…"
        self.project_btn.configure(text="▸  " + name + "  ▾")

    def _update_tokens_label(self) -> None:
        tin = int(self.chat.get("tokens_in") or 0) if self.chat else 0
        tout = int(self.chat.get("tokens_out") or 0) if self.chat else 0
        self.tokens_lbl.configure(text=f"{fmt_tokens(tin)} vào · {fmt_tokens(tout)} ra")

    # ------------------------------------------------------------ thanh trên

    def _build_topbar(self) -> None:
        top = tk.Frame(self.main, bg=BG, height=58)
        top.pack(fill="x")
        top.pack_propagate(False)

        self.toggle_btn = tk.Label(top, text="☰", bg=BG, fg=MUTED, font=FONTS["icon"],
                                   cursor="hand2", padx=10)
        self.toggle_btn.pack(side="left", padx=(14, 4))
        self.toggle_btn.bind("<Button-1>", lambda e: self._toggle_sidebar())
        self.toggle_btn.bind("<Enter>", lambda e: self.toggle_btn.configure(fg=TEXT))
        self.toggle_btn.bind("<Leave>", lambda e: self.toggle_btn.configure(fg=MUTED))

        self.project_btn = tk.Label(top, text="", bg=CARD, fg=TEXT, font=FONTS["small_bold"],
                                    padx=12, pady=6, cursor="hand2")
        self.project_btn.pack(side="left", padx=(4, 0))
        self.project_btn.bind("<Button-1>", lambda e: self._change_dir())
        self.project_btn.bind("<Enter>", lambda e: self.project_btn.configure(bg=CARD_HOVER))
        self.project_btn.bind("<Leave>", lambda e: self.project_btn.configure(bg=CARD))

        self.title_lbl = tk.Label(top, text="", bg=BG, fg=MUTED, font=FONTS["small"], anchor="w")
        self.title_lbl.pack(side="left", padx=(14, 8))

        self.gear_btn = tk.Label(top, text="⚙", bg=BG, fg=MUTED, font=FONTS["icon"],
                                 cursor="hand2", padx=10)
        self.gear_btn.pack(side="right", padx=(0, 14))
        self.gear_btn.bind("<Button-1>", lambda e: self._open_settings())
        self.gear_btn.bind("<Enter>", lambda e: self.gear_btn.configure(fg=TEXT))
        self.gear_btn.bind("<Leave>", lambda e: self.gear_btn.configure(fg=MUTED))

        self.files_btn = tk.Label(top, text="▤  Tệp", bg=CARD, fg=MUTED, font=FONTS["small_bold"],
                                  padx=12, pady=6, cursor="hand2")
        self.files_btn.pack(side="right", padx=(0, 6))
        self.files_btn.bind("<Button-1>", lambda e: self._toggle_panel())
        self.files_btn.bind("<Enter>", lambda e: self.files_btn.configure(bg=CARD_HOVER))
        self.files_btn.bind("<Leave>", lambda e: self._style_panel_btn())

        tk.Frame(self.main, bg=BORDER, height=1).pack(fill="x")
        self._update_dir_label()
        self._update_title_label()

    def _update_title_label(self) -> None:
        try:
            title = ""
            if self.chat is not None and self.chat.get("items"):
                title = short(str(self.chat.get("title") or ""), 46)
            self.title_lbl.configure(text=title)
        except (AttributeError, tk.TclError):
            pass

    def _update_model_label(self) -> None:
        cur = self.cfg.get("model") or ""
        name = short_model(cur) if cur else "chọn model"
        self.model_mb.configure(text="✦ " + name + "  ▾")
        self._update_model_menu()

    def _update_model_menu(self) -> None:
        menu = self.model_menu
        menu.delete(0, "end")
        cur = self.cfg.get("model") or ""
        ids = list(self.models)
        if cur and cur not in ids:
            ids.insert(0, cur)
        if not ids:
            menu.add_command(label="Chưa có model", state="disabled")
        for mid in ids:
            mark = "●  " if mid == cur else "     "
            menu.add_command(label=mark + short_model(mid),
                             command=lambda m=mid: self._set_model(m))
        menu.add_separator()
        menu.add_command(label="Cài đặt API…", command=self._open_settings)

    def _set_model(self, mid: str) -> None:
        if not mid or mid == self.cfg.get("model"):
            return
        self.cfg["model"] = mid
        try:
            dyllo.save_config(self.cfg)
        except OSError:
            pass
        self._update_model_label()

    # ------------------------------------------------------------ ô nhập

    def _build_composer(self) -> None:
        outer = tk.Frame(self.chat_area, bg=BG)
        outer.pack(fill="x", side="bottom")
        self.composer_col = tk.Frame(outer, bg=BG)
        self.composer_col.pack(fill="x", padx=26, pady=(4, 14))
        self.composer_border = tk.Frame(self.composer_col, bg=BORDER)
        self.composer_border.pack(fill="x")
        box = tk.Frame(self.composer_border, bg=CARD)
        box.pack(fill="both", expand=True, padx=1, pady=1)

        self.input = tk.Text(
            box, height=2, wrap="word", bg=CARD, fg=TEXT, insertbackground=ACCENT,
            insertwidth=2, relief="flat", bd=0, highlightthickness=0, font=FONTS["ui"],
            padx=14, pady=12, undo=True, width=30,
        )
        self.input.pack(fill="x")
        self.placeholder = tk.Label(self.input, text="Nhắn việc bạn muốn Dyllo Agent làm…",
                                    bg=CARD, fg=DIM, font=FONTS["ui"], cursor="xterm")
        self.placeholder.bind("<Button-1>", lambda e: self.input.focus_set())
        self.input.bind("<Return>", self._on_return)
        self.input.bind("<KeyRelease>", self._on_input_change)
        self.input.bind("<<Paste>>", lambda e: self.root.after(15, self._on_input_change))
        self.input.bind("<FocusIn>", self._on_input_focus_in)
        self.input.bind("<FocusOut>", self._on_input_focus_out)
        self._update_placeholder()

        ctrl = tk.Frame(box, bg=CARD)
        ctrl.pack(fill="x", padx=10, pady=(0, 8))
        left = tk.Frame(ctrl, bg=CARD)
        left.pack(side="left")
        self.model_mb = tk.Menubutton(
            left, text="", bg=CHIP_BG, fg=ACCENT, activebackground=CARD_HOVER,
            activeforeground=TEXT, font=FONTS["small_bold"], bd=0, highlightthickness=0,
            cursor="hand2", padx=10, pady=4,
        )
        self.model_menu = tk.Menu(
            self.model_mb, tearoff=0, bg=CARD, fg=TEXT, activebackground=ACCENT_DARK,
            activeforeground="#ffffff", disabledforeground=DIM, bd=0,
            activeborderwidth=0, font=FONTS["small"],
        )
        self.model_mb.configure(menu=self.model_menu)
        self.model_mb.pack(side="left")
        self._update_model_label()
        tk.Checkbutton(left, text="Tự chạy lệnh", variable=self.auto_var, bg=CARD, fg=MUTED,
                       activebackground=CARD, activeforeground=TEXT, selectcolor="#2a2240",
                       font=FONTS["small"], bd=0, highlightthickness=0,
                       cursor="hand2").pack(side="left", padx=(10, 0))
        tk.Label(left, text="Enter để gửi · Shift+Enter xuống dòng", bg=CARD, fg=DIM,
                 font=FONTS["tiny"]).pack(side="left", padx=(10, 0))
        right = tk.Frame(ctrl, bg=CARD)
        right.pack(side="right")
        self.send_btn = RoundedButton(right, "↑", self._send, bg=ACCENT, fg="#1a102e",
                                      hover=ACCENT_HOVER, font_key="send", padx=12, pady=5,
                                      radius=16)
        self.send_btn.pack(side="right")

    def _on_input_focus_in(self, _e=None) -> None:
        try:
            self.composer_border.configure(bg=ACCENT_DARK)
        except tk.TclError:
            pass
        self._update_placeholder()

    def _on_input_focus_out(self, _e=None) -> None:
        try:
            self.composer_border.configure(bg=BORDER)
        except tk.TclError:
            pass
        self._update_placeholder()

    def _on_return(self, event=None):
        if event is not None and (event.state & 0x0001):
            return None
        self._send()
        return "break"

    def _on_input_change(self, _e=None):
        self._update_placeholder()
        self._grow_input()
        return None

    def _update_placeholder(self) -> None:
        try:
            empty = not self.input.get("1.0", "end-1c").strip()
        except tk.TclError:
            return
        if empty:
            self.placeholder.place(x=16, y=13)
        else:
            self.placeholder.place_forget()

    def _grow_input(self) -> None:
        try:
            content = self.input.get("1.0", "end-1c")
            res = self.input.count("1.0", "end", "displaylines")
            n = int(res[0]) if isinstance(res, (tuple, list)) and res else int(res or 0)
            if content.endswith("\n"):
                n -= 1
            n = max(n, content.count("\n") + 1 if content else 1)
            lines = max(2, min(n, 8))
            if lines != self._input_lines:
                self._input_lines = lines
                self.input.configure(height=lines)
        except (tk.TclError, TypeError, ValueError):
            pass

    def _set_busy_ui(self, busy: bool) -> None:
        if busy:
            self.send_btn.configure_button("■", self._stop, bg=BTN_DARK, fg=TEXT,
                                           hover=BTN_DARK_HOVER)
        else:
            self.send_btn.configure_button("↑", self._send, bg=ACCENT, fg="#1a102e",
                                           hover=ACCENT_HOVER)

    # ------------------------------------------------------------ vùng chat

    def _build_chat(self) -> None:
        self.chat_scroll = ScrollFrame(self.chat_area, BG)
        self.chat_scroll.pack(fill="both", expand=True)
        self.chat_inner = self.chat_scroll.inner
        self.chat_col = tk.Frame(self.chat_inner, bg=BG)
        self.chat_col.pack(fill="x", padx=(26, 26), pady=(6, 16))
        self.chat_scroll.canvas.bind("<Configure>", self._on_chat_canvas, add="+")

    def _on_chat_canvas(self, event) -> None:
        if abs(event.width - self._last_chat_w) < 2:
            return
        self._last_chat_w = event.width
        if self._resize_job is not None:
            try:
                self.root.after_cancel(self._resize_job)
            except tk.TclError:
                pass
        self._resize_job = self.root.after(70, self._apply_wrap_widths)

    def _pad(self) -> int:
        w = self.chat_scroll.canvas.winfo_width()
        if w <= 1:
            w = 980
        return max(26, (w - 860) // 2)

    def _content_width(self) -> int:
        w = self.chat_scroll.canvas.winfo_width()
        if w <= 1:
            w = 980
        return max(300, w - 2 * self._pad() - 6)

    def _apply_wrap_widths(self) -> None:
        self._resize_job = None
        try:
            cw = self._content_width()
            pad = self._pad()
            self.chat_col.pack_configure(padx=(pad, pad))
            self.composer_col.pack_configure(padx=(pad, pad))
            for view in list(self._md_views):
                try:
                    if view.winfo_exists():
                        view.set_px(cw - 4)
                except tk.TclError:
                    self._md_views.remove(view)
            for card in list(self._tool_cards) + list(self._reason_cards):
                try:
                    if card.winfo_exists():
                        card.set_px(cw - 20)
                except tk.TclError:
                    pass
            for lbl, frac in list(self._wrap_labels):
                try:
                    if lbl.winfo_exists():
                        lbl.configure(wraplength=max(160, int(cw * frac)))
                except tk.TclError:
                    pass
        except tk.TclError:
            pass

    def scroll_bottom_soon(self) -> None:
        try:
            self.root.after(25, self._scroll_bottom)
        except tk.TclError:
            pass

    def _scroll_bottom(self) -> None:
        if self.busy or self._turn is not None:
            self.chat_scroll.scroll_to_bottom()

    # ------------------------------------------------------------ bảng bên phải

    def _show_panel(self, tab: str | None = None) -> None:
        if self.panel is None:
            return
        want = tab or (self.panel.tab if self.panel_visible else "files")
        self.panel.set_tab(want)
        if not self.panel_visible:
            self.panel_visible = True
            self.panel.pack(side="right", fill="y", before=self.chat_area)
        self._style_panel_btn()
        self.root.after(80, self._apply_wrap_widths)

    def _hide_panel(self) -> None:
        if self.panel is not None and self.panel_visible:
            self.panel.pack_forget()
        self.panel_visible = False
        self._style_panel_btn()
        self.root.after(80, self._apply_wrap_widths)

    def _toggle_panel(self, tab: str | None = None) -> None:
        if self.panel_visible and tab is None:
            self._hide_panel()
        else:
            self._show_panel(tab)

    def _style_panel_btn(self) -> None:
        try:
            if self.panel_visible:
                self.files_btn.configure(bg=CHIP_BG, fg=ACCENT)
            else:
                self.files_btn.configure(bg=CARD, fg=MUTED)
        except (AttributeError, tk.TclError):
            pass

    def _refresh_panel(self, tab: str | None = None) -> None:
        if self.panel is None or not self.panel_visible:
            return
        try:
            if tab:
                self.panel.set_tab(tab)
            else:
                self.panel.refresh()
        except tk.TclError:
            pass

    def _render_chat(self, chat: dict) -> None:
        self._turn = None
        self._turn_body = None
        self._turn_status = None
        self._md_views = []
        self._tool_cards = []
        self._reason_cards = []
        self._wrap_labels = []
        self._user_bubbles = []
        self._error_labels = []
        for w in self.chat_col.winfo_children():
            w.destroy()
        self.welcome = None
        items = chat.get("items") or []
        if not items:
            self._build_welcome()
        else:
            for item in items:
                kind = item.get("kind")
                if kind == "user":
                    self._add_user_bubble(str(item.get("text") or ""))
                    self._begin_turn_frames(active=False)
                elif kind == "assistant":
                    self._add_markdown(str(item.get("text") or ""))
                elif kind == "reasoning":
                    self._add_reasoning(str(item.get("text") or ""))
                elif kind == "tool":
                    self._add_tool(item, running=False)
                elif kind == "error":
                    self._add_error(str(item.get("text") or ""))
                elif kind == "turn_end":
                    if self._turn_status is not None:
                        self._set_turn_status(self._turn_status,
                                              str(item.get("status") or "done"),
                                              float(item.get("duration") or 0))
                    changed = [str(x) for x in (item.get("changed") or []) if x]
                    if changed:
                        self._add_changed_chip(changed)
        self._apply_wrap_widths()
        if items:
            self.root.after(30, self._scroll_bottom)
        else:
            self.chat_scroll.scroll_top()

    def _set_turn_status(self, label, status: str, dur: float) -> None:
        try:
            if status == "stopped":
                label.configure(text="Đã dừng", fg=MUTED)
            elif status == "error":
                label.configure(text="Có lỗi", fg=RED)
            else:
                label.configure(text="Đã làm xong trong " + fmt_dur(dur), fg=MUTED)
        except tk.TclError:
            pass

    # ------------------------------------------------------------ màn hình chào

    def _build_welcome(self) -> None:
        w = tk.Frame(self.chat_col, bg=BG)
        w.pack(fill="x", pady=(20, 10))
        self.welcome = w
        hero = tk.Canvas(w, height=152, bg=BG, highlightthickness=0, bd=0)
        hero.pack(fill="x")
        self._draw_hero(hero, max(320, self._content_width()), 152)
        hero.bind("<Configure>", lambda e, c=hero: self._draw_hero(c, e.width, 152))
        tk.Label(w, text="GỢI Ý BẮT ĐẦU", bg=BG, fg=DIM, font=FONTS["tiny"],
                 anchor="w").pack(fill="x", pady=(18, 8))
        grid = tk.Frame(w, bg=BG)
        grid.pack(fill="x")
        grid.columnconfigure(0, weight=1, uniform="sug")
        grid.columnconfigure(1, weight=1, uniform="sug")
        suggestions = [
            ("Tóm tắt thư mục này", "Liệt kê tệp và cho biết thư mục này làm gì.",
             "Liệt kê các tệp trong thư mục này và cho tôi biết thư mục này làm gì.",
             "▤", BLUE),
            ("Tạo trang web đầu tiên", "Làm trang giới thiệu bản thân bằng HTML, CSS.",
             "Tạo một trang web giới thiệu bản thân đơn giản bằng HTML và CSS trong thư mục này.",
             "◈", PINK),
            ("Sửa lỗi trong dự án", "Tìm lỗi và sửa gọn, ít thay đổi.",
             "Tìm và sửa lỗi trong dự án này. Sửa ít và gọn thôi.",
             "✎", YELLOW),
            ("Viết script Python", "Viết một script nhỏ rồi chạy thử.",
             "Viết một script Python đơn giản trong thư mục này rồi chạy thử.",
             "▶", GREEN),
            ("Giải thích mã nguồn", "Đọc một tệp và giải thích nó làm gì.",
             "Đọc các tệp mã nguồn trong thư mục này và giải thích ngắn gọn chúng làm gì.",
             "⌕", GREEN),
            ("Viết README cho dự án", "Tạo README dễ đọc cho dự án.",
             "Viết một README ngắn gọn, dễ đọc cho dự án trong thư mục này.",
             "★", ACCENT),
        ]
        for i, (title, desc, prompt, glyph, color) in enumerate(suggestions):
            card = self._suggestion_card(grid, title, desc, prompt, glyph, color)
            card.grid(row=i // 2, column=i % 2, sticky="nsew",
                      padx=(0 if i % 2 == 0 else 6, 6 if i % 2 == 0 else 0),
                      pady=(0, 10))

    def _draw_hero(self, canvas: tk.Canvas, w: int, h: int) -> None:
        try:
            canvas.delete("all")
        except tk.TclError:
            return
        w = max(60, int(w))
        h = max(60, int(h))
        top_c = "#221a44"
        for y in range(h):
            canvas.create_line(0, y, w, y, fill=mix(top_c, BG, y / max(1, h - 1)))
        cx, cy = w - 110, 20
        for r, col in ((110, "#2a2152"), (74, "#33285f"), (44, "#3d2f72")):
            canvas.create_oval(cx - r, cy - r, cx + r, cy + r, outline=col, width=1)
        canvas.create_polygon(rounded_points(0.5, 0.5, w - 0.5, h - 0.5, 16),
                              smooth=True, splinesteps=28, fill="", outline=BORDER)
        canvas.create_text(24, 40, text="✦", fill=ACCENT, font=FONTS["h1"], anchor="w")
        canvas.create_text(24, 78, text="Chào bạn, tôi là Dyllo Agent.", fill=TEXT,
                           font=FONTS["hero"], anchor="w")
        folder = self.workdir.name or str(self.workdir)
        canvas.create_text(
            24, 112,
            text=f"Tôi làm việc trong thư mục {folder}. Nhắn việc bạn muốn làm, hoặc chọn một gợi ý bên dưới.",
            fill=MUTED, font=FONTS["ui"], anchor="w", width=max(200, w - 160), justify="left",
        )

    def _suggestion_card(self, parent: tk.Misc, title: str, desc: str, prompt: str,
                         glyph: str = "✦", color: str = ACCENT) -> tk.Frame:
        card = tk.Frame(parent, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        inner = tk.Frame(card, bg=CARD)
        inner.pack(fill="both", expand=True, padx=14, pady=12)
        top = tk.Frame(inner, bg=CARD)
        top.pack(fill="x")
        tile = tk.Canvas(top, width=28, height=28, bg=CARD, highlightthickness=0, bd=0)
        tile.pack(side="left")
        tile.create_polygon(rounded_points(1, 1, 27, 27, 9), smooth=True, splinesteps=18,
                            fill=mix(color, CARD, 0.78))
        tile.create_text(14, 14, text=glyph, fill=color, font=FONTS["sym_small"])
        tk.Label(top, text=title, bg=CARD, fg=TEXT, font=FONTS["ui_bold"],
                 anchor="w").pack(side="left", padx=(10, 0))
        d = tk.Label(inner, text=desc, bg=CARD, fg=MUTED, font=FONTS["small"],
                     justify="left", anchor="w", wraplength=300)
        d.pack(fill="x", pady=(8, 0))
        self._wrap_labels.append((d, 0.4))
        attach_hover_click(card, CARD, CARD_HOVER, lambda: self._use_suggestion(prompt))
        return card

    def _hide_welcome(self) -> None:
        if self.welcome is not None:
            try:
                if self.welcome.winfo_exists():
                    self.welcome.destroy()
            except tk.TclError:
                pass
        self.welcome = None

    def _use_suggestion(self, prompt: str) -> None:
        if self.busy:
            return
        self.input.delete("1.0", "end")
        self.input.insert("1.0", prompt)
        self._on_input_change()
        self.input.focus_set()
        self._send()

    # ------------------------------------------------------------ khối tin nhắn

    def _add_user_bubble(self, text: str) -> None:
        row = tk.Frame(self.chat_col, bg=BG)
        row.pack(fill="x", pady=(14, 6))
        bubble = tk.Frame(row, bg=USER_BG)
        bubble.pack(side="right")
        lbl = tk.Label(bubble, text=text, bg=USER_BG, fg=TEXT, font=FONTS["ui"],
                       justify="left", wraplength=460, padx=14, pady=10)
        lbl.pack()
        self._user_bubbles.append(lbl)
        self._wrap_labels.append((lbl, 0.74))
        self.scroll_bottom_soon()

    def _begin_turn_frames(self, active: bool) -> None:
        wrap = tk.Frame(self.chat_col, bg=BG)
        wrap.pack(fill="x", pady=(0, 8))
        status = tk.Label(wrap, text="Đang làm việc." if active else "", bg=BG,
                          fg=ACCENT, font=FONTS["small"], anchor="w")
        status.pack(fill="x", pady=(0, 2))
        body = tk.Frame(wrap, bg=BG)
        body.pack(fill="x")
        self._turn = {
            "frame": wrap, "status": status, "body": body, "start": time.time(),
            "changed": [], "base_in": 0, "base_out": 0, "chat": None, "tools": {},
        }
        self._turn_body = body
        self._turn_status = status

    def _ensure_body(self) -> tk.Frame:
        if self._turn_body is None or not self._turn_body.winfo_exists():
            self._begin_turn_frames(active=False)
        return self._turn_body

    def _add_markdown(self, text: str) -> None:
        body = self._ensure_body()
        wrap = tk.Frame(body, bg=BG)
        wrap.pack(fill="x", pady=(2, 2))
        head = tk.Frame(wrap, bg=BG)
        head.pack(fill="x", pady=(0, 5))
        badge = tk.Canvas(head, width=20, height=20, bg=BG, highlightthickness=0, bd=0)
        badge.pack(side="left")
        badge.create_polygon(rounded_points(0.5, 0.5, 19.5, 19.5, 6), smooth=True,
                             splinesteps=16, fill=ACCENT)
        badge.create_text(10, 10, text="D", fill="#1a102e", font=FONTS["small_bold"])
        tk.Label(head, text="Dyllo Agent", bg=BG, fg=ACCENT, font=FONTS["small_bold"]).pack(
            side="left", padx=(7, 0))
        view = MarkdownView(wrap, text, self._content_width() - 6)
        view.pack(anchor="w")
        self._md_views.append(view)
        self._add_msg_actions(wrap, text)
        self.scroll_bottom_soon()

    def _add_msg_actions(self, parent: tk.Misc, text: str) -> None:
        row = tk.Frame(parent, bg=BG)
        row.pack(anchor="w", pady=(3, 8))
        btn = tk.Label(row, text="Sao chép", bg=BG, fg=DIM, font=FONTS["tiny"],
                       cursor="hand2", padx=4, pady=2)
        btn.pack(side="left")

        def copy(_e=None) -> None:
            try:
                self.root.clipboard_clear()
                self.root.clipboard_append(text)
            except tk.TclError:
                return
            btn.configure(text="✓ Đã chép", fg=GREEN)

            def reset() -> None:
                try:
                    if btn.winfo_exists():
                        btn.configure(text="Sao chép", fg=DIM)
                except tk.TclError:
                    pass

            try:
                row.after(1400, reset)
            except tk.TclError:
                pass

        def leave(_e=None) -> None:
            if "Đã chép" not in str(btn.cget("text")):
                btn.configure(fg=DIM)

        btn.bind("<Button-1>", copy)
        btn.bind("<Enter>", lambda e: btn.configure(fg=ACCENT))
        btn.bind("<Leave>", leave)

    def _add_reasoning(self, text: str) -> None:
        body = self._ensure_body()
        card = ReasoningCard(body, self, text)
        card.set_px(self._content_width() - 20)
        card.pack(fill="x", pady=(0, 6))
        self._reason_cards.append(card)
        self.scroll_bottom_soon()

    def _add_tool(self, item: dict, running: bool) -> ToolCard:
        body = self._ensure_body()
        args = item.get("args") if isinstance(item.get("args"), dict) else {}
        card = ToolCard(body, self, str(item.get("name") or ""), args, running=running)
        card.set_px(self._content_width() - 20)
        card.pack(fill="x", pady=(0, 6))
        if not running:
            card.finish(str(item.get("result") or ""), bool(item.get("ok")),
                        float(item.get("duration") or 0))
        self._tool_cards.append(card)
        self.scroll_bottom_soon()
        return card

    def _add_error(self, text: str) -> None:
        body = self._ensure_body()
        wrap = tk.Frame(body, bg=ERR_BG)
        wrap.pack(fill="x", pady=(0, 8))
        tk.Frame(wrap, bg=RED, width=3).pack(side="left", fill="y")
        lbl = tk.Label(wrap, text="Lỗi: " + text, bg=ERR_BG, fg=RED, font=FONTS["small"],
                       justify="left", anchor="w", padx=10, pady=8,
                       wraplength=max(200, self._content_width() - 40))
        lbl.pack(side="left", fill="x", expand=True)
        self._error_labels.append(lbl)
        self._wrap_labels.append((lbl, 1.0))
        self.scroll_bottom_soon()

    def _add_changed_chip(self, files: list) -> None:
        names = [str(f) for f in files if f]
        if not names:
            return
        shown = ", ".join(names[:3]) + (f" và {len(names) - 3} tệp khác" if len(names) > 3 else "")
        body = self._ensure_body()
        chip = tk.Frame(body, bg=CHIP_BG, cursor="hand2")
        chip.pack(anchor="w", pady=(0, 10))
        tk.Label(chip, text=f"✎  Đã sửa {len(names)} tệp: {shown}", bg=CHIP_BG, fg=ACCENT,
                 font=FONTS["small"], padx=10, pady=6).pack(side="left")
        tk.Label(chip, text="Xem thay đổi →", bg=CHIP_BG, fg=TEXT, font=FONTS["small_bold"],
                 padx=10, pady=6).pack(side="left")
        attach_hover_click(chip, CHIP_BG, "#2c2450", lambda: self._show_panel("changes"))
        self.scroll_bottom_soon()

    # ------------------------------------------------------------ gửi và nhận

    def _send(self, _e=None):
        if self.busy:
            return "break"
        text = self.input.get("1.0", "end-1c").strip()
        if not text:
            return "break"
        if not self.cfg.get("api_key") or not self.cfg.get("model"):
            self._open_settings()
            if not self.cfg.get("api_key") or not self.cfg.get("model"):
                return "break"
        if not self.workdir.is_dir():
            self._change_dir()
            if not self.workdir.is_dir():
                return "break"
        if self.chat is None:
            self._new_chat()
        chat = self.chat
        if chat is None:
            return "break"
        self.input.delete("1.0", "end")
        self._on_input_change()
        if not chat.get("items"):
            self._hide_welcome()
            one = " ".join(text.split())
            chat["title"] = (one[:42] + "…") if len(one) > 42 else one
            self._update_title_label()
        chat["project"] = str(self.workdir)
        chat.setdefault("messages", [])
        chat["updated"] = time.time()
        if not any(c.get("id") == chat.get("id") for c in self.chats):
            self.chats.insert(0, chat)
        chat["items"].append({"kind": "user", "text": text})
        self._add_user_bubble(text)
        self._start_turn(chat, text)
        self._refresh_sidebar()
        self._save_chat(chat)
        return "break"

    def _start_turn(self, chat: dict, text: str) -> None:
        self._begin_turn_frames(active=True)
        self._turn["base_in"] = int(chat.get("tokens_in") or 0)
        self._turn["base_out"] = int(chat.get("tokens_out") or 0)
        self._turn["chat"] = chat
        agent = dyllo.Agent(
            self.cfg, self.workdir, auto_approve=bool(self.auto_var.get()),
            on_event=lambda ev: self.q.put(("event", ev)),
            confirm_fn=self._confirm_thread,
            emit=lambda s: None,
            messages=list(chat.get("messages") or []),
        )
        self.agent = agent
        self.busy = True
        self._set_busy_ui(True)
        started = time.time()

        def work() -> None:
            stopped = False
            try:
                agent.ask(text)
                stopped = agent.stop_event.is_set()
            except Exception as e:  # noqa: BLE001
                self.q.put(("event", {"type": "error", "message": f"{type(e).__name__}: {e}"}))
            self.q.put((
                "turn_finish", stopped, time.time() - started, agent.history(),
                list(agent.changed_files), agent.tokens_in, agent.tokens_out,
            ))

        threading.Thread(target=work, daemon=True).start()

    def _stop(self) -> None:
        if self.agent is not None and self.busy:
            self.agent.stop_event.set()
            self.send_btn.set_enabled(False)

    def _confirm_thread(self, command: str) -> bool:
        done = threading.Event()
        holder: dict = {}
        self._pending_confirms.append((done, holder))
        self.q.put(("confirm", command, done, holder))
        done.wait()
        try:
            self._pending_confirms.remove((done, holder))
        except ValueError:
            pass
        return bool(holder.get("ok"))

    # ------------------------------------------------------------ vòng lặp sự kiện

    def _poll(self) -> None:
        try:
            while True:
                ev = self.q.get_nowait()
                kind = ev[0]
                if kind == "event":
                    self._on_event(ev[1])
                elif kind == "models":
                    self._on_models(ev[1], ev[2])
                elif kind == "confirm":
                    _, command, done, holder = ev
                    ok = False
                    try:
                        self.root.lift()
                        ok = ConfirmDialog.ask(
                            self.root, "Dyllo Agent hỏi", "Cho phép chạy lệnh này?",
                            detail=command, confirm_text="Cho phép", cancel_text="Từ chối",
                        )
                    finally:
                        holder["ok"] = ok
                        done.set()
                elif kind == "turn_finish":
                    self._finish_live_turn(ev)
        except queue.Empty:
            pass
        try:
            self.root.after(60, self._poll)
        except tk.TclError:
            pass

    def _on_event(self, ev: dict) -> None:
        t = ev.get("type")
        turn = self._turn
        if turn is None:
            return
        chat = turn.get("chat")
        if t == "usage" and chat is not None:
            chat["tokens_in"] = turn.get("base_in", 0) + int(ev.get("tokens_in") or 0)
            chat["tokens_out"] = turn.get("base_out", 0) + int(ev.get("tokens_out") or 0)
            self._update_tokens_label()
        elif t == "reasoning":
            text = str(ev.get("text") or "").strip()
            if text:
                if chat is not None:
                    chat["items"].append({"kind": "reasoning", "text": text})
                self._add_reasoning(text)
        elif t == "assistant":
            text = str(ev.get("text") or "").strip()
            if text:
                if chat is not None:
                    chat["items"].append({"kind": "assistant", "text": text})
                self._add_markdown(text)
        elif t == "tool_start":
            tid = str(ev.get("id") or "")
            item = {
                "kind": "tool", "name": str(ev.get("name") or ""),
                "args": ev.get("args") if isinstance(ev.get("args"), dict) else {},
                "result": "", "ok": None, "duration": 0.0,
            }
            if chat is not None:
                chat["items"].append(item)
            card = self._add_tool(item, running=True)
            if tid:
                turn.setdefault("tools", {})[tid] = (card, item)
        elif t == "tool_end":
            tid = str(ev.get("id") or "")
            pair = turn.get("tools", {}).pop(tid, None)
            if pair is not None:
                card, item = pair
                item["result"] = str(ev.get("result") or "")
                item["ok"] = bool(ev.get("ok"))
                item["duration"] = round(float(ev.get("duration") or 0), 2)
                card.finish(item["result"], item["ok"], float(ev.get("duration") or 0))
        elif t == "file_changed":
            path = str(ev.get("path") or "")
            if path:
                turn.setdefault("changed", []).append(path)
        elif t == "error":
            msg = str(ev.get("message") or "Lỗi không xác định")
            turn["had_error"] = True
            if chat is not None:
                chat["items"].append({"kind": "error", "text": msg})
            self._add_error(msg)
        elif t == "stopped":
            turn["stopped"] = True

    def _finish_live_turn(self, ev: tuple) -> None:
        _, stopped_flag, dur, history, changed, tin, tout = ev
        turn = self._turn
        chat = turn.get("chat") if turn else None
        self.busy = False
        self.agent = None
        self._set_busy_ui(False)
        if chat is None or turn is None:
            self._turn = None
            return
        status = "done"
        if stopped_flag or turn.get("stopped"):
            status = "stopped"
        elif turn.get("had_error"):
            status = "error"
        chat["messages"] = history
        chat["updated"] = time.time()
        chat["tokens_in"] = int(turn.get("base_in") or 0) + int(tin or 0)
        chat["tokens_out"] = int(turn.get("base_out") or 0) + int(tout or 0)
        changed = [str(x) for x in (changed or []) if x]
        chat["items"].append({
            "kind": "turn_end", "status": status, "duration": round(float(dur or 0), 1),
            "changed": changed,
        })
        self._set_turn_status(turn.get("status"), status, float(dur or 0))
        if changed:
            self._add_changed_chip(changed)
        self._save_chat(chat)
        self._update_tokens_label()
        self._refresh_panel()
        self._turn = None
        self._turn_body = None
        self._turn_status = None
        self._refresh_sidebar()
        self.input.focus_set()
        self.scroll_bottom_soon()

    def _tick(self) -> None:
        try:
            if self.busy and self._turn is not None and self._turn.get("status") is not None:
                lbl = self._turn["status"]
                if lbl.winfo_exists():
                    dur = time.time() - float(self._turn.get("start") or time.time())
                    stopping = self.agent is not None and self.agent.stop_event.is_set()
                    if stopping:
                        lbl.configure(text="Đang dừng…", fg=YELLOW)
                    else:
                        dots = "." * (1 + (self._spin % 3))
                        self._spin += 1
                        lbl.configure(text=f"Đang làm việc{dots}  {fmt_dur(dur)}", fg=ACCENT)
            self.root.after(180, self._tick)
        except tk.TclError:
            pass

    # ------------------------------------------------------------ danh sách model

    def _fetch_models_safe(self, cfg: dict) -> tuple:
        try:
            return dyllo.fetch_models(cfg), ""
        except Exception as e:  # noqa: BLE001
            return [], str(e)

    def _load_models_async(self) -> None:
        cfg = dict(self.cfg)
        threading.Thread(target=lambda: self.q.put(("models", *self._fetch_models_safe(cfg))),
                         daemon=True).start()

    def _on_models(self, ids: list, err: str) -> None:
        if ids:
            self.models = list(ids)
            self._update_model_menu()
        box = self._settings_models_box
        if box is None:
            return
        try:
            if not box.winfo_exists():
                self._settings_models_box = None
                return
            cur = box.get().strip()
            vals = list(self.models)
            if cur and cur not in vals:
                vals.insert(0, cur)
            box.configure(values=vals)
            st = self._settings_status
            if st is not None and st.winfo_exists():
                if ids:
                    st.configure(text=f"Đã kết nối. Có {len(ids)} model.", fg=GREEN)
                elif err:
                    st.configure(text="Không lấy được danh sách model: " + err, fg=RED)
        except tk.TclError:
            self._settings_models_box = None

    def _save_chat(self, chat: dict | None) -> None:
        save_chat_file(chat) if chat else None

    # ------------------------------------------------------------ thanh bên: danh sách

    def _refresh_sidebar(self) -> None:
        for w in self.sidebar_list.winfo_children():
            w.destroy()
        q = self.search_box.get().strip().lower() if self._search_active else ""
        cur_id = self.chat.get("id") if self.chat else None
        chats = [
            c for c in sorted(self.chats, key=lambda c: c.get("updated", 0), reverse=True)
            if not q or q in str(c.get("title") or "").lower()
            or q in str(c.get("project") or "").lower()
        ]
        groups: dict = {}
        order: list = []
        for c in chats:
            proj = str(c.get("project") or "")
            if proj not in groups:
                groups[proj] = []
                order.append(proj)
            groups[proj].append(c)
        for proj in order:
            name = (Path(proj).name if proj else "") or "Khác"
            tk.Label(self.sidebar_list, text="THƯ MỤC · " + name.upper(), bg=SIDEBAR, fg=DIM,
                     font=FONTS["tiny"], anchor="w").pack(fill="x", padx=16, pady=(12, 4))
            for c in groups[proj]:
                self._sidebar_item(c, c.get("id") == cur_id)
        if not chats:
            msg = ("Không tìm thấy cuộc trò chuyện." if q
                   else "Chưa có cuộc trò chuyện. Hãy nhắn việc đầu tiên cho Dyllo Agent.")
            tk.Label(self.sidebar_list, text=msg, bg=SIDEBAR, fg=DIM, font=FONTS["small"],
                     wraplength=220, justify="left").pack(anchor="w", padx=16, pady=12)
        self.sidebar_scroll.refresh()

    def _sidebar_item(self, chat: dict, active: bool) -> None:
        norm = CARD if active else SIDEBAR
        row = tk.Frame(self.sidebar_list, bg=norm, cursor="hand2")
        row.pack(fill="x", padx=8, pady=1)
        bar = tk.Frame(row, bg=ACCENT if active else norm, width=3)
        bar.pack(side="left", fill="y")
        bar.pack_propagate(False)
        inner = tk.Frame(row, bg=norm)
        inner.pack(side="left", fill="x", expand=True, padx=(8, 8), pady=6)
        title = str(chat.get("title") or NEW_TITLE)
        title = title if len(title) <= 24 else title[:23] + "…"
        tl = tk.Label(inner, text=title, bg=norm, fg=TEXT if active else "#cfc9de",
                      font=FONTS["small"], anchor="w")
        tl.pack(side="left", fill="x", expand=True)
        rt = tk.Label(inner, text=rel_time(chat.get("updated", 0)), bg=norm, fg=DIM,
                      font=FONTS["tiny"])
        rt.pack(side="right", padx=(4, 0))
        widgets = (row, inner, tl, rt, bar)

        def paint(color: str) -> None:
            row.configure(bg=color)
            inner.configure(bg=color)
            tl.configure(bg=color)
            rt.configure(bg=color)

        def on_leave(_e=None) -> None:
            def check() -> None:
                try:
                    if not row.winfo_exists():
                        return
                    w = row.winfo_containing(*row.winfo_pointerxy())
                except tk.TclError:
                    return
                node = w
                while node is not None:
                    if node is row:
                        return
                    node = getattr(node, "master", None)
                paint(norm)

            try:
                row.after(25, check)
            except tk.TclError:
                pass

        cid = str(chat.get("id") or "")
        for w in widgets:
            w.bind("<Button-1>", lambda e, c=cid: self._select_chat(c))
            w.bind("<Button-3>", lambda e, c=chat: self._show_chat_menu(c, e.x_root, e.y_root))
            if not active:
                w.bind("<Enter>", lambda e: paint(CARD_HOVER))
                w.bind("<Leave>", on_leave)

    # ------------------------------------------------------------ thao tác chat

    def _select_chat(self, chat_id: str) -> None:
        if self.busy:
            return
        target = next((c for c in self.chats if c.get("id") == chat_id), None)
        if target is None:
            return
        self.chat = target
        self.workdir = Path(str(target.get("project") or str(Path.home())))
        self._update_dir_label()
        self._update_title_label()
        self._update_tokens_label()
        self._render_chat(target)
        self._refresh_sidebar()
        self._refresh_panel()
        self._update_placeholder()

    def _new_chat(self) -> None:
        if self.busy:
            return
        if self.chat is not None and not self.chat.get("items"):
            self._render_chat(self.chat)
            return
        now = time.time()
        chat = {
            "id": time.strftime("%Y%m%d-%H%M%S") + "-" + uuid.uuid4().hex[:6],
            "title": NEW_TITLE, "project": str(self.workdir), "created": now,
            "updated": now, "items": [], "messages": [], "tokens_in": 0, "tokens_out": 0,
        }
        self.chat = chat
        self._update_dir_label()
        self._update_title_label()
        self._update_tokens_label()
        self._render_chat(chat)
        self._refresh_sidebar()
        self._refresh_panel()
        self._update_placeholder()
        self.input.focus_set()

    def _change_dir(self) -> None:
        if self.busy:
            return
        chosen = filedialog.askdirectory(initialdir=str(self.workdir), parent=self.root,
                                         title="Chọn thư mục làm việc")
        if not chosen:
            return
        self.workdir = Path(chosen)
        self._update_dir_label()
        if self.chat is not None and not self.chat.get("items"):
            self.chat["project"] = str(self.workdir)
            self._render_chat(self.chat)
        else:
            self._new_chat()
        self._refresh_sidebar()
        self._refresh_panel("files")

    def _show_chat_menu(self, chat: dict, x: int, y: int) -> None:
        m = tk.Menu(self.root, tearoff=0, bg=CARD, fg=TEXT, activebackground=ACCENT_DARK,
                    activeforeground="#ffffff", bd=0, activeborderwidth=0, font=FONTS["small"])
        m.add_command(label="Đổi tên", command=lambda: self._rename_chat(chat))
        m.add_command(label="Xoá cuộc trò chuyện", command=lambda: self._delete_chat(chat))
        try:
            m.tk_popup(x, y)
        finally:
            m.grab_release()

    def _rename_chat(self, chat: dict) -> None:
        if self.busy:
            return
        new = PromptDialog.ask(self.root, "Đổi tên cuộc trò chuyện", "Tên mới:",
                               initial=str(chat.get("title") or ""))
        if new and new.strip():
            chat["title"] = new.strip()[:80]
            self._save_chat(chat)
            self._update_title_label()
            self._refresh_sidebar()

    def _delete_chat(self, chat: dict) -> None:
        if self.busy:
            return
        ok = ConfirmDialog.ask(
            self.root, "Xoá cuộc trò chuyện",
            f'Xoá "{chat.get("title") or NEW_TITLE}"? Không lấy lại được.',
            confirm_text="Xoá", cancel_text="Huỷ", danger=True,
        )
        if not ok:
            return
        try:
            (CHATS_DIR / f"{chat['id']}.json").unlink(missing_ok=True)
        except OSError:
            pass
        self.chats = [c for c in self.chats if c.get("id") != chat.get("id")]
        if self.chat is not None and self.chat.get("id") == chat.get("id"):
            if self.chats:
                self._select_chat(self.chats[0]["id"])
            else:
                self.chat = None
                self._new_chat()
        else:
            self._refresh_sidebar()

    def _on_close(self) -> None:
        if self.busy:
            ok = ConfirmDialog.ask(
                self.root, "Đóng Dyllo Agent", "Dyllo Agent đang làm việc. Dừng lại và đóng app?",
                confirm_text="Dừng và đóng", cancel_text="Ở lại",
            )
            if not ok:
                return
            if self.agent is not None:
                self.agent.stop_event.set()
        for done, _holder in list(self._pending_confirms):
            try:
                done.set()
            except Exception:  # noqa: BLE001
                pass
        self._save_chat(self.chat)
        try:
            self.root.destroy()
        except tk.TclError:
            pass

    # ------------------------------------------------------------ cài đặt

    def _open_settings(self) -> None:
        win = self._settings_win
        if win is not None:
            try:
                if win.winfo_exists():
                    win.deiconify()
                    win.lift()
                    return
            except tk.TclError:
                pass
        win = tk.Toplevel(self.root)
        self._settings_win = win
        win.withdraw()
        win.title("Cài đặt Dyllo Agent")
        win.configure(bg=BG)
        win.transient(self.root)
        win.resizable(False, False)
        wrap = tk.Frame(win, bg=BG, padx=26, pady=22)
        wrap.pack(fill="both", expand=True)
        tk.Label(wrap, text="Cài đặt Dyllo Agent", bg=BG, fg=TEXT, font=FONTS["h2"],
                 anchor="w").pack(fill="x")
        tk.Label(wrap, text="Dùng API Key của meoai.top hoặc API tương thích OpenAI.",
                 bg=BG, fg=MUTED, font=FONTS["small"], anchor="w").pack(fill="x", pady=(4, 16))

        base_var = tk.StringVar(value=self.cfg.get("base_url") or dyllo.DEFAULT_BASE_URL)
        key_var = tk.StringVar(value=self.cfg.get("api_key") or "")
        model_var = tk.StringVar(value=self.cfg.get("model") or "")

        def add_label(text: str) -> None:
            tk.Label(wrap, text=text, bg=BG, fg="#c9c2da", font=FONTS["small_bold"],
                     anchor="w").pack(fill="x", pady=(0, 4))

        def add_entry(var: tk.StringVar, show: str = "") -> tk.Entry:
            e = tk.Entry(
                wrap, textvariable=var, show=show, bg=CARD, fg=TEXT, insertbackground=ACCENT,
                relief="flat", highlightthickness=1, highlightbackground=BORDER,
                highlightcolor=ACCENT_DARK, font=FONTS["ui"], width=52,
            )
            e.pack(fill="x", ipady=6, pady=(0, 12))
            return e

        add_label("Base URL")
        add_entry(base_var)

        add_label("API Key")
        key_row = tk.Frame(wrap, bg=BG)
        key_row.pack(fill="x", pady=(0, 12))
        key_entry = tk.Entry(
            key_row, textvariable=key_var, show="•", bg=CARD, fg=TEXT,
            insertbackground=ACCENT, relief="flat", highlightthickness=1,
            highlightbackground=BORDER, highlightcolor=ACCENT_DARK, font=FONTS["ui"],
            width=44,
        )
        key_entry.pack(side="left", fill="x", expand=True, ipady=6)
        key_btn = tk.Label(key_row, text="Hiện", bg=CARD, fg=MUTED, font=FONTS["small"],
                           padx=12, pady=8, cursor="hand2")
        key_btn.pack(side="left", padx=(8, 0))

        def toggle_key(_e=None) -> None:
            if key_entry.cget("show"):
                key_entry.configure(show="")
                key_btn.configure(text="Ẩn")
            else:
                key_entry.configure(show="•")
                key_btn.configure(text="Hiện")

        key_btn.bind("<Button-1>", toggle_key)

        add_label("Model")
        model_row = tk.Frame(wrap, bg=BG)
        model_row.pack(fill="x", pady=(0, 6))
        values = list(self.models)
        cur = model_var.get().strip()
        if cur and cur not in values:
            values.insert(0, cur)
        models_box = ttk.Combobox(
            model_row, textvariable=model_var, values=values, style="Dark.TCombobox",
            font=FONTS["ui"], width=42,
        )
        models_box.pack(side="left", fill="x", expand=True)
        self._settings_models_box = models_box
        status_lbl = tk.Label(wrap, text="", bg=BG, fg=MUTED, font=FONTS["small"],
                              anchor="w", justify="left")
        status_lbl.pack(fill="x", pady=(2, 12))
        self._settings_status = status_lbl

        def fetch() -> None:
            base = (base_var.get().strip() or dyllo.DEFAULT_BASE_URL).rstrip("/")
            key = key_var.get().strip()
            if not key:
                status_lbl.configure(text="Nhập API Key trước khi lấy danh sách model.", fg=YELLOW)
                return
            status_lbl.configure(text="Đang lấy danh sách model…", fg=MUTED)
            tmp = {"base_url": base, "api_key": key, "model": model_var.get().strip()}
            threading.Thread(
                target=lambda: self.q.put(("models", *self._fetch_models_safe(tmp))),
                daemon=True,
            ).start()

        def close_settings() -> None:
            self._settings_models_box = None
            self._settings_status = None
            self._settings_win = None
            try:
                win.destroy()
            except tk.TclError:
                pass

        def cancel(_e=None) -> None:
            close_settings()

        def save(_e=None) -> None:
            new_cfg = dict(self.cfg)
            new_cfg["base_url"] = (base_var.get().strip() or dyllo.DEFAULT_BASE_URL).rstrip("/")
            new_cfg["api_key"] = key_var.get().strip()
            new_cfg["model"] = model_var.get().strip()
            try:
                dyllo.save_config(new_cfg)
            except OSError as e:
                status_lbl.configure(text=f"Không lưu được cấu hình: {e}", fg=RED)
                return
            self.cfg = new_cfg
            self._update_model_label()
            close_settings()
            if self.cfg.get("api_key"):
                self._load_models_async()
            self.input.focus_set()

        btn_row = tk.Frame(wrap, bg=BG)
        btn_row.pack(fill="x", pady=(6, 0))
        RoundedButton(btn_row, "Lấy danh sách model", fetch, bg=CARD, fg=TEXT,
                      hover=CARD_HOVER, font_key="small_bold", padx=12, pady=7, radius=8,
                      outline=BORDER).pack(side="left")
        RoundedButton(btn_row, "Lưu", save, bg=ACCENT, fg="#1a102e", hover=ACCENT_HOVER,
                      font_key="small_bold", padx=18, pady=7, radius=8).pack(side="right")
        RoundedButton(btn_row, "Huỷ", cancel, bg=CARD, fg=TEXT, hover=CARD_HOVER,
                      font_key="small_bold", padx=14, pady=7, radius=8,
                      outline=BORDER).pack(side="right", padx=(0, 8))
        win.bind("<Return>", save)
        win.bind("<Escape>", cancel)
        win.protocol("WM_DELETE_WINDOW", cancel)
        win.update_idletasks()
        x = self.root.winfo_rootx() + (self.root.winfo_width() - win.winfo_reqwidth()) // 2
        y = self.root.winfo_rooty() + max(30, (self.root.winfo_height() - win.winfo_reqheight()) // 2)
        win.geometry(f"+{max(20, x)}+{max(20, y)}")
        win.deiconify()
        win.lift()
        win.grab_set()

        def focus_key() -> None:
            try:
                if win.winfo_exists() and key_entry.winfo_exists():
                    key_entry.focus_set()
            except tk.TclError:
                pass

        self.root.after(60, focus_key)


def main() -> int:
    for name in ("stdout", "stderr"):
        if getattr(sys, name) is None:
            try:
                setattr(sys, name, open(os.devnull, "w", encoding="utf-8"))
            except OSError:
                pass
    root = tk.Tk()
    try:
        root.tk.call("tk", "scaling", 1.25)
    except tk.TclError:
        pass
    DylloApp(root)
    root.mainloop()
    return 0


if __name__ == "__main__":
    sys.exit(main())





