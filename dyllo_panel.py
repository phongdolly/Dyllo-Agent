"""Bảng bên phải của Dyllo Agent: cây tệp, danh sách thay đổi và xem trước tệp."""

from __future__ import annotations

import tkinter as tk
import tkinter.ttk as ttk
from pathlib import Path

import dyllo
from dyllo_theme import (
    ACCENT, ACCENT_DARK, BG, BLUE, BORDER, CARD, CARD_HOVER, CHIP_BG, CODE_BG,
    DIM, FONTS, GREEN, MUTED, PANEL, PINK, RED, SIDEBAR, TEXT, YELLOW,
    attach_hover_click, fmt_size, mix, short,
)
from dyllo_widgets import ScrollFrame

PANEL_WIDTH = 336
MAX_PREVIEW_BYTES = 400_000
MAX_ENTRIES = 400
SKIP_DIRS = {
    ".git", "node_modules", "__pycache__", ".venv", "venv", "env", "dist", "build",
    ".next", ".idea", ".vscode", "chats", ".mypy_cache", ".pytest_cache",
}

KIND_COLORS = {
    ".py": BLUE, ".js": YELLOW, ".ts": BLUE, ".jsx": YELLOW, ".tsx": BLUE,
    ".html": PINK, ".css": PINK, ".json": YELLOW, ".md": ACCENT,
    ".cmd": GREEN, ".bat": GREEN, ".sh": GREEN, ".txt": MUTED,
}


def file_color(name: str) -> str:
    return KIND_COLORS.get(Path(name).suffix.lower(), MUTED)


def diff_stats(chat: dict | None) -> list:
    """Các tệp Dyllo Agent đã ghi/sửa trong cuộc trò chuyện, kèm số dòng thêm/bớt."""
    if not chat:
        return []
    order: list = []
    stats: dict = {}
    for item in chat.get("items") or []:
        if not isinstance(item, dict) or item.get("kind") != "tool":
            continue
        if item.get("ok") is False:
            continue
        name = str(item.get("name") or "")
        args = item.get("args") if isinstance(item.get("args"), dict) else {}
        if name not in ("write_file", "replace_in_file"):
            continue
        path = str(args.get("path") or "").strip()
        if not path:
            continue
        if name == "write_file":
            add = len(str(args.get("content") or "").splitlines())
            rem = 0
        else:
            add = len(str(args.get("new_text") or "").splitlines())
            rem = len(str(args.get("old_text") or "").splitlines())
        if path not in stats:
            stats[path] = {"path": path, "add": 0, "rem": 0, "count": 0}
            order.append(path)
        stats[path]["add"] += add
        stats[path]["rem"] += rem
        stats[path]["count"] += 1
    return [stats[p] for p in order]


class WorkspacePanel(tk.Frame):
    """Bảng bên phải: tab Tệp, tab Thay đổi và màn xem trước tệp."""

    def __init__(self, parent: tk.Misc, app):
        super().__init__(parent, bg=PANEL, width=PANEL_WIDTH)
        self.pack_propagate(False)
        self.app = app
        self.tab = "files"
        self._expanded: set = set()
        self._cache: dict = {}
        self._preview_path: str | None = None
        self._preview_text: str = ""
        self._preview_lines: list = []
        self._tab_widgets: dict = {}

        tk.Frame(self, bg=BORDER, width=1).pack(side="left", fill="y")

        inner = tk.Frame(self, bg=PANEL)
        inner.pack(side="left", fill="both", expand=True)

        header = tk.Frame(inner, bg=PANEL, height=46)
        header.pack(fill="x")
        header.pack_propagate(False)
        tabs = tk.Frame(header, bg=PANEL)
        tabs.pack(side="left", padx=(10, 0), pady=(8, 0))
        for key, label in (("files", "TỆP"), ("changes", "THAY ĐỔI")):
            box = tk.Frame(tabs, bg=PANEL)
            box.pack(side="left", padx=(0, 4))
            lbl = tk.Label(box, text=label, bg=PANEL, fg=MUTED, font=FONTS["small_bold"],
                           padx=8, pady=5, cursor="hand2")
            lbl.pack()
            bar = tk.Frame(box, bg=PANEL, height=2)
            bar.pack(fill="x")
            lbl.bind("<Button-1>", lambda e, k=key: self.set_tab(k))
            lbl.bind("<Enter>", lambda e, k=key: self._hover_tab(k, True))
            lbl.bind("<Leave>", lambda e, k=key: self._hover_tab(k, False))
            self._tab_widgets[key] = (lbl, bar)

        self.close_btn = tk.Label(header, text="✕", bg=PANEL, fg=MUTED, font=FONTS["sym_small"],
                                  padx=8, pady=6, cursor="hand2")
        self.close_btn.pack(side="right", padx=(0, 8), pady=(8, 0))
        self.close_btn.bind("<Button-1>", lambda e: self.app._hide_panel())
        self.close_btn.bind("<Enter>", lambda e: self.close_btn.configure(fg=TEXT))
        self.close_btn.bind("<Leave>", lambda e: self.close_btn.configure(fg=MUTED))

        self.refresh_btn = tk.Label(header, text="↻", bg=PANEL, fg=MUTED, font=FONTS["sym"],
                                    padx=8, pady=5, cursor="hand2")
        self.refresh_btn.pack(side="right", padx=(0, 2), pady=(8, 0))
        self.refresh_btn.bind("<Button-1>", lambda e: self.refresh(force=True))
        self.refresh_btn.bind("<Enter>", lambda e: self.refresh_btn.configure(fg=TEXT))
        self.refresh_btn.bind("<Leave>", lambda e: self.refresh_btn.configure(fg=MUTED))

        tk.Frame(inner, bg=BORDER, height=1).pack(fill="x")
        self.body = tk.Frame(inner, bg=PANEL)
        self.body.pack(fill="both", expand=True)
        self._style_tabs()

    # ------------------------------------------------------------ tab

    def _hover_tab(self, key: str, inside: bool) -> None:
        lbl, _bar = self._tab_widgets[key]
        if key == self.tab:
            return
        lbl.configure(fg=TEXT if inside else MUTED)

    def _style_tabs(self) -> None:
        for key, (lbl, bar) in self._tab_widgets.items():
            active = key == self.tab
            lbl.configure(fg=TEXT if active else MUTED)
            bar.configure(bg=ACCENT if active else PANEL)

    def set_tab(self, tab: str) -> None:
        self.tab = tab if tab in ("files", "changes") else "files"
        self._preview_path = None
        self._style_tabs()
        self.rebuild()

    def refresh(self, force: bool = False) -> None:
        if force:
            self._cache.clear()
        if self._preview_path is not None:
            self._load_preview()
        self.rebuild()

    def rebuild(self) -> None:
        for w in self.body.winfo_children():
            w.destroy()
        self._style_tabs()
        if self._preview_path is not None:
            self._build_preview()
        elif self.tab == "changes":
            self._build_changes()
        else:
            self._build_files()

    # ------------------------------------------------------------ tab Tệp

    def _workdir(self) -> Path:
        try:
            return Path(self.app.workdir)
        except Exception:  # noqa: BLE001
            return Path.home()

    def _list_dir(self, path: Path) -> list:
        key = str(path)
        if key in self._cache:
            return self._cache[key]
        items: list = []
        try:
            entries = list(path.iterdir())
        except OSError:
            entries = []
        dirs, files = [], []
        for p in entries:
            name = p.name
            if name.startswith(".") or name in SKIP_DIRS:
                continue
            try:
                if p.is_dir():
                    dirs.append((p, True))
                else:
                    files.append((p, False))
            except OSError:
                continue
        dirs.sort(key=lambda x: x[0].name.lower())
        files.sort(key=lambda x: x[0].name.lower())
        items = (dirs + files)[:MAX_ENTRIES]
        self._cache[key] = items
        return items

    def _build_files(self) -> None:
        root = self._workdir()
        head = tk.Frame(self.body, bg=PANEL)
        head.pack(fill="x", padx=12, pady=(10, 6))
        tk.Label(head, text="▸ " + (root.name or str(root)), bg=PANEL, fg=TEXT,
                 font=FONTS["small_bold"], anchor="w").pack(fill="x")
        tk.Label(head, text=short(str(root), 46), bg=PANEL, fg=DIM, font=FONTS["tiny"],
                 anchor="w").pack(fill="x", pady=(2, 0))

        scroll = ScrollFrame(self.body, PANEL)
        scroll.pack(fill="both", expand=True)
        inner = scroll.inner
        if not root.is_dir():
            tk.Label(inner, text="Thư mục không tồn tại.", bg=PANEL, fg=RED,
                     font=FONTS["small"], padx=14, pady=10).pack(anchor="w")
            return
        items = self._list_dir(root)
        if not items:
            tk.Label(inner, text="Thư mục trống.", bg=PANEL, fg=DIM,
                     font=FONTS["small"], padx=14, pady=10).pack(anchor="w")
            return
        for p, is_dir in items:
            self._tree_row(inner, p, is_dir, 0, "")
        scroll.refresh()

    def _tree_row(self, parent: tk.Misc, path: Path, is_dir: bool, depth: int,
                  parent_rel: str) -> None:
        rel = f"{parent_rel}/{path.name}" if parent_rel else path.name
        row = tk.Frame(parent, bg=PANEL, cursor="hand2")
        row.pack(fill="x")
        pad = 10 + depth * 14
        if is_dir:
            opened = rel in self._expanded
            arrow = tk.Label(row, text="▾" if opened else "▸", bg=PANEL, fg=MUTED,
                             font=FONTS["tiny"], width=2, anchor="w")
            arrow.pack(side="left", padx=(pad, 0), pady=4)
            name = tk.Label(row, text=path.name, bg=PANEL, fg=TEXT, font=FONTS["small"],
                            anchor="w", pady=4)
            name.pack(side="left", fill="x", expand=True)
            self._bind_tree_row(row, [arrow, name], rel, is_dir, path)
            if opened:
                kids = self._list_dir(path)
                if not kids:
                    tk.Label(parent, text="(trống)", bg=PANEL, fg=DIM, font=FONTS["tiny"],
                             anchor="w").pack(fill="x", padx=(pad + 20, 0))
                for cp, cdir in kids:
                    self._tree_row(parent, cp, cdir, depth + 1, rel)
        else:
            tk.Label(row, text="", bg=PANEL, width=2).pack(side="left", padx=(pad, 0))
            dot = tk.Label(row, text="●", bg=PANEL, fg=file_color(path.name),
                           font=FONTS["tiny"])
            dot.pack(side="left", padx=(0, 4))
            name = tk.Label(row, text=path.name, bg=PANEL, fg="#cfc9de", font=FONTS["small"],
                            anchor="w", pady=4)
            name.pack(side="left", fill="x", expand=True, padx=(0, 8))
            self._bind_tree_row(row, [dot, name], rel, is_dir, path)

    def _bind_tree_row(self, row: tk.Frame, widgets: list, rel: str, is_dir: bool,
                       path: Path) -> None:
        def paint(color: str) -> None:
            row.configure(bg=color)
            for w in widgets:
                try:
                    w.configure(bg=color)
                except tk.TclError:
                    pass

        def click(_e=None) -> None:
            if is_dir:
                if rel in self._expanded:
                    self._expanded.discard(rel)
                else:
                    self._expanded.add(rel)
                self.rebuild()
            else:
                self.show_file(rel)

        for w in [row] + widgets:
            w.bind("<Button-1>", click)
            w.bind("<Enter>", lambda e: paint(CARD))
            w.bind("<Leave>", lambda e: paint(PANEL))

    # ------------------------------------------------------------ tab Thay đổi

    def _build_changes(self) -> None:
        stats = diff_stats(self.app.chat)
        head = tk.Frame(self.body, bg=PANEL)
        head.pack(fill="x", padx=12, pady=(10, 4))
        if stats:
            tk.Label(head, text=f"{len(stats)} tệp đã thay đổi trong cuộc trò chuyện này.",
                     bg=PANEL, fg=TEXT, font=FONTS["small_bold"], anchor="w").pack(fill="x")
            tk.Label(head, text="Bấm vào một tệp để xem nội dung hiện tại.",
                     bg=PANEL, fg=DIM, font=FONTS["tiny"], anchor="w").pack(fill="x", pady=(2, 0))
        scroll = ScrollFrame(self.body, PANEL)
        scroll.pack(fill="both", expand=True)
        inner = scroll.inner
        if not stats:
            box = tk.Frame(inner, bg=PANEL)
            box.pack(fill="x", padx=16, pady=26)
            tk.Label(box, text="✎", bg=PANEL, fg=DIM, font=FONTS["h1"]).pack()
            tk.Label(box, text="Chưa có thay đổi", bg=PANEL, fg=TEXT,
                     font=FONTS["ui_bold"]).pack(pady=(8, 2))
            tk.Label(box, text="Khi Dyllo Agent ghi hoặc sửa tệp, tệp sẽ hiện ở đây.",
                     bg=PANEL, fg=DIM, font=FONTS["small"], wraplength=250,
                     justify="center").pack()
            return
        for st in stats:
            path = str(st["path"])
            row = tk.Frame(inner, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
            row.pack(fill="x", padx=10, pady=3)
            body = tk.Frame(row, bg=CARD)
            body.pack(fill="x", padx=10, pady=8)
            left = tk.Frame(body, bg=CARD)
            left.pack(side="left", fill="x", expand=True)
            p = Path(path)
            tk.Label(left, text=p.name, bg=CARD, fg=TEXT, font=FONTS["small_bold"],
                     anchor="w").pack(fill="x")
            parent_txt = str(p.parent)
            if parent_txt and parent_txt != ".":
                tk.Label(left, text=short(parent_txt, 30), bg=CARD, fg=DIM,
                         font=FONTS["tiny"], anchor="w").pack(fill="x", pady=(1, 0))
            stat = tk.Frame(body, bg=CARD)
            stat.pack(side="right", padx=(6, 0))
            tk.Label(stat, text="+" + str(st["add"]), bg=CARD, fg=GREEN,
                     font=FONTS["small_bold"]).pack(side="left")
            if st["rem"]:
                tk.Label(stat, text="−" + str(st["rem"]), bg=CARD, fg=RED,
                         font=FONTS["small_bold"]).pack(side="left", padx=(4, 0))
            attach_hover_click(row, CARD, CARD_HOVER, lambda r=path: self.show_file(r))
        scroll.refresh()

    # ------------------------------------------------------------ xem trước tệp

    def show_file(self, rel: str) -> None:
        self._preview_path = str(rel)
        self._load_preview()
        self.rebuild()

    def _back(self) -> None:
        self._preview_path = None
        self.rebuild()

    def _load_preview(self) -> None:
        rel = self._preview_path or ""
        self._preview_text = ""
        self._preview_lines = []
        self._preview_error = ""
        try:
            full = dyllo.resolve_path(self._workdir(), rel)
            if not full.is_file():
                self._preview_error = "Tệp không còn tồn tại."
                return
            data = full.read_bytes()[:MAX_PREVIEW_BYTES]
            if b"\x00" in data[:4096]:
                self._preview_error = "Tệp nhị phân, không xem trước được."
                return
            text = data.decode("utf-8", errors="replace")
            more = full.stat().st_size > MAX_PREVIEW_BYTES
            self._preview_text = text
            self._preview_lines = text.splitlines()
            if more:
                self._preview_lines.append("… (tệp dài, chỉ hiện phần đầu)")
        except (ValueError, OSError) as e:
            self._preview_error = str(e)

    def _copy_preview(self, btn: tk.Label) -> None:
        try:
            self.clipboard_clear()
            self.clipboard_append(self._preview_text)
        except tk.TclError:
            return
        btn.configure(text="✓ Đã chép", fg=GREEN)

        def reset() -> None:
            try:
                if btn.winfo_exists():
                    btn.configure(text="Sao chép", fg=MUTED)
            except tk.TclError:
                pass

        try:
            self.after(1400, reset)
        except tk.TclError:
            pass

    def _build_preview(self) -> None:
        rel = self._preview_path or ""
        top = tk.Frame(self.body, bg=PANEL)
        top.pack(fill="x", padx=10, pady=(8, 6))
        back = tk.Label(top, text="‹ Quay lại", bg=PANEL, fg=MUTED, font=FONTS["small"],
                        cursor="hand2", padx=4, pady=2)
        back.pack(side="left")
        back.bind("<Button-1>", lambda e: self._back())
        back.bind("<Enter>", lambda e: back.configure(fg=TEXT))
        back.bind("<Leave>", lambda e: back.configure(fg=MUTED))
        copy_btn = tk.Label(top, text="Sao chép", bg=PANEL, fg=MUTED, font=FONTS["small"],
                            cursor="hand2", padx=4, pady=2)
        copy_btn.pack(side="right")
        copy_btn.bind("<Button-1>", lambda e: self._copy_preview(copy_btn))
        copy_btn.bind("<Enter>", lambda e: copy_btn.configure(fg=ACCENT))
        copy_btn.bind("<Leave>", lambda e: copy_btn.configure(fg=MUTED))

        p = Path(rel)
        info = tk.Frame(self.body, bg=PANEL)
        info.pack(fill="x", padx=14, pady=(0, 8))
        title_row = tk.Frame(info, bg=PANEL)
        title_row.pack(fill="x")
        tk.Label(title_row, text="●", bg=PANEL, fg=file_color(p.name),
                 font=FONTS["tiny"]).pack(side="left", padx=(0, 5))
        tk.Label(title_row, text=p.name, bg=PANEL, fg=TEXT, font=FONTS["ui_bold"],
                 anchor="w").pack(side="left", fill="x", expand=True)
        if self._preview_error:
            tk.Label(info, text=short(rel, 44), bg=PANEL, fg=DIM, font=FONTS["tiny"],
                     anchor="w").pack(fill="x", pady=(3, 0))
            tk.Label(self.body, text=self._preview_error, bg=PANEL, fg=YELLOW,
                     font=FONTS["small"], justify="left", anchor="w",
                     wraplength=280).pack(fill="x", padx=14, pady=12)
            return
        meta = f"{short(rel, 30)} · {len(self._preview_lines)} dòng · {fmt_size(len(self._preview_text.encode('utf-8', errors='replace')))}"
        tk.Label(info, text=meta, bg=PANEL, fg=DIM, font=FONTS["tiny"],
                 anchor="w").pack(fill="x", pady=(3, 0))

        box = tk.Frame(self.body, bg=CODE_BG, highlightbackground=BORDER, highlightthickness=1)
        box.pack(fill="both", expand=True, padx=10, pady=(0, 10))
        txt = tk.Text(box, wrap="none", bg=CODE_BG, fg="#d8d0ee", bd=0,
                      highlightthickness=0, padx=10, pady=8, font=FONTS["mono"],
                      cursor="arrow", selectbackground=ACCENT_DARK, width=20, height=10)
        hsb = ttk.Scrollbar(box, orient="horizontal", command=txt.xview,
                            style="Dark.Horizontal.TScrollbar")
        txt.configure(xscrollcommand=hsb.set)
        hsb.pack(side="bottom", fill="x")
        txt.pack(side="left", fill="both", expand=True)
        txt.insert("1.0", self._preview_text)
        txt.configure(state="disabled")
        txt.bind("<Button-1>", lambda e: txt.focus_set())
