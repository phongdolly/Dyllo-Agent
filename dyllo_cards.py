"""Thẻ công cụ, thẻ suy nghĩ và hộp thoại cho giao diện Dyllo Agent."""

from __future__ import annotations

import json
import tkinter as tk

from dyllo_theme import (
    ACCENT, ACCENT_DARK, ACCENT_HOVER, BG, BLUE, BORDER, CARD, CARD_HOVER,
    CODE_BG, DIM, FONTS, GREEN, MUTED, PINK, RED, RED_HOVER, TEXT, YELLOW,
    display_lines, fmt_secs, mix, rounded_points, short,
)
from dyllo_widgets import MarkdownView, RoundedButton

TOOL_LABELS = {
    "list_dir": "Xem thư mục",
    "read_file": "Đọc tệp",
    "write_file": "Ghi tệp",
    "replace_in_file": "Sửa tệp",
    "run_command": "Chạy lệnh",
}

TOOL_ICONS = {
    "list_dir": ("▤", BLUE),
    "read_file": ("▤", ACCENT),
    "write_file": ("✎", GREEN),
    "replace_in_file": ("✎", YELLOW),
    "run_command": ("▶", PINK),
}


def icon_tile(parent: tk.Misc, bg: str, glyph: str, color: str, size: int = 24) -> tk.Canvas:
    """Ô vuông bo góc có biểu tượng, dùng cho thẻ công cụ và gợi ý."""
    cv = tk.Canvas(parent, width=size, height=size, bg=bg, highlightthickness=0, bd=0)
    cv.create_polygon(rounded_points(0.5, 0.5, size - 0.5, size - 0.5, size // 3),
                      smooth=True, splinesteps=18, fill=mix(color, bg, 0.78))
    cv.create_text(size / 2, size / 2, text=glyph, fill=color,
                   font=FONTS["sym_small"])
    return cv


def tool_summary(name: str, args: dict) -> str:
    if name == "run_command":
        return short(args.get("command", ""), 80)
    if name in ("list_dir", "read_file", "write_file", "replace_in_file"):
        return short(args.get("path", "."), 80)
    try:
        return short(json.dumps(args, ensure_ascii=False), 80)
    except Exception:  # noqa: BLE001
        return ""


class ToolCard(tk.Frame):
    """Một bước công cụ của Dyllo Agent. Bấm vào để xem chi tiết."""

    def __init__(self, parent: tk.Misc, app, name: str, args: dict, running: bool = True):
        super().__init__(parent, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        self.app = app
        self.name = name
        self.args = args or {}
        self.expanded = False
        self.detail_built = False
        self.detail: tk.Frame | None = None
        self.detail_text: tk.Text | None = None
        self._result: str | None = None
        self._px = 600

        header = tk.Frame(self, bg=CARD)
        header.pack(fill="x")
        glyph, color = TOOL_ICONS.get(name, ("●", ACCENT))
        self._glyph = glyph
        self._icon = icon_tile(header, CARD, glyph, color, 24)
        self._icon.pack(side="left", padx=(9, 0), pady=7)
        self._title = tk.Label(header, text=TOOL_LABELS.get(name, name), bg=CARD,
                               fg=TEXT, font=FONTS["small_bold"])
        self._title.pack(side="left", padx=(9, 8))
        self._status = tk.Label(header, text="đang chạy…" if running else "", bg=CARD,
                                fg=YELLOW, font=FONTS["small"])
        self._status.pack(side="right", padx=(6, 8))
        self._chev = tk.Label(header, text="▸", bg=CARD, fg=DIM, font=FONTS["small"], padx=2)
        self._chev.pack(side="right")
        self._summary = tk.Label(header, text=tool_summary(name, self.args), bg=CARD,
                                 fg=MUTED, font=FONTS["small"], anchor="w")
        self._summary.pack(side="left", fill="x", expand=True)
        for w in (header, self._icon, self._title, self._status, self._chev, self._summary):
            w.configure(cursor="hand2")
            w.bind("<Button-1>", self.toggle)

    def _set_icon(self, glyph: str, color: str) -> None:
        try:
            self._icon.delete("all")
            self._icon.create_polygon(
                rounded_points(0.5, 0.5, 23.5, 23.5, 8), smooth=True, splinesteps=18,
                fill=mix(color, CARD, 0.78),
            )
            self._icon.create_text(12, 12, text=glyph, fill=color, font=FONTS["sym_small"])
        except tk.TclError:
            pass

    def finish(self, result: str, ok: bool, duration: float) -> None:
        self._result = result
        res = str(result or "")
        if "từ chối" in res:
            self._set_icon("–", YELLOW)
            self._status.configure(text="đã từ chối", fg=YELLOW)
        elif ok:
            self._set_icon("✓", GREEN)
            self._status.configure(text="✓ " + fmt_secs(duration), fg=GREEN)
        else:
            self._set_icon("✗", RED)
            self._status.configure(text="✗ " + fmt_secs(duration), fg=RED)

    def toggle(self, _e=None) -> None:
        if not self.detail_built:
            self._build_detail()
        if self.expanded:
            if self.detail is not None:
                self.detail.pack_forget()
            self._chev.configure(text="▸")
            self.expanded = False
        else:
            if self.detail is not None:
                self.detail.pack(fill="x")
            self._chev.configure(text="▾")
            self.expanded = True
            self.app.scroll_bottom_soon()

    def _build_detail(self) -> None:
        self.detail_built = True
        self.detail = tk.Frame(self, bg=CARD)
        self.detail_text = tk.Text(
            self.detail, wrap="word", bg=CODE_BG, fg="#d8d0ee", bd=0,
            highlightthickness=0, padx=10, pady=8, font=FONTS["mono_small"],
            cursor="arrow", selectbackground=ACCENT_DARK, height=2, width=40,
        )
        self.detail_text.pack(anchor="w", padx=12, pady=(0, 10))
        self.detail_text.insert("1.0", self._detail_content())
        self.detail_text.configure(state="disabled")
        self._size_detail()

    def _size_detail(self) -> None:
        if self.detail_text is None:
            return
        unit = max(1, FONTS["mono_small"].measure("0"))
        chars = max(30, int((self._px - 48) / unit))
        self.detail_text.configure(width=chars)
        self.detail_text.update_idletasks()
        self.detail_text.configure(height=max(2, min(display_lines(self.detail_text), 16)))

    def set_px(self, px: int) -> None:
        self._px = max(220, int(px))
        if self.detail_built:
            self._size_detail()

    def _detail_content(self) -> str:
        a = self.args or {}
        name = self.name
        lines: list = []
        if name == "run_command":
            lines.append("$ " + str(a.get("command", "")))
        elif name == "write_file":
            lines.append("Tệp: " + str(a.get("path", "")))
            content = str(a.get("content") or "")
            lines.append(f"Nội dung ({len(content)} ký tự):")
            lines.append(content[:1500] + ("\n… (còn nữa)" if len(content) > 1500 else ""))
        elif name == "replace_in_file":
            lines.append("Tệp: " + str(a.get("path", "")))
            lines.append("--- đoạn cũ ---")
            lines.append(str(a.get("old_text") or "")[:700])
            lines.append("+++ đoạn mới +++")
            lines.append(str(a.get("new_text") or "")[:700])
        elif a:
            try:
                lines.append("Tham số: " + json.dumps(a, ensure_ascii=False)[:500])
            except Exception:  # noqa: BLE001
                pass
        if self._result is not None:
            res = str(self._result)
            lines.append("")
            lines.append("Kết quả:")
            lines.append(res[:3000] + ("\n… (còn nữa)" if len(res) > 3000 else ""))
        return "\n".join(lines).strip() or "(không có chi tiết)"


class ReasoningCard(tk.Frame):
    """Phần suy nghĩ của model, thu gọn sẵn."""

    def __init__(self, parent: tk.Misc, app, text: str):
        super().__init__(parent, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        self.app = app
        self._text = text
        self.expanded = False
        self.detail: tk.Frame | None = None
        self.view: MarkdownView | None = None
        self._px = 600

        header = tk.Frame(self, bg=CARD)
        header.pack(fill="x")
        self._dot = icon_tile(header, CARD, "✦", ACCENT, 22)
        self._dot.pack(side="left", padx=(9, 0), pady=6)
        self._title = tk.Label(header, text="Suy nghĩ của Dyllo Agent", bg=CARD, fg=MUTED,
                               font=FONTS["small_bold"])
        self._title.pack(side="left", padx=(8, 0))
        self._chev = tk.Label(header, text="▸", bg=CARD, fg=DIM, font=FONTS["small"], padx=8)
        self._chev.pack(side="right")
        self._summary = tk.Label(header, text=short(text, 64), bg=CARD, fg=DIM,
                                 font=FONTS["small"], anchor="w")
        self._summary.pack(side="left", fill="x", expand=True, padx=(8, 0))
        for w in (header, self._dot, self._title, self._chev, self._summary):
            w.configure(cursor="hand2")
            w.bind("<Button-1>", self.toggle)

    def toggle(self, _e=None) -> None:
        if self.detail is None:
            self.detail = tk.Frame(self, bg=CARD)
            wrap = tk.Frame(self.detail, bg=CARD)
            wrap.pack(fill="x", padx=12, pady=(0, 10))
            self.view = MarkdownView(wrap, self._text, max(200, self._px - 30),
                                     bg=CARD, fg=MUTED, base_font="small")
            self.view.pack(anchor="w")
        if self.expanded:
            if self.detail is not None:
                self.detail.pack_forget()
            self._chev.configure(text="▸")
            self.expanded = False
        else:
            if self.detail is not None:
                self.detail.pack(fill="x")
            self._chev.configure(text="▾")
            self.expanded = True
            self.app.scroll_bottom_soon()

    def set_px(self, px: int) -> None:
        self._px = max(220, int(px))
        if self.view is not None:
            self.view.set_px(max(200, self._px - 30))


class BaseDialog(tk.Toplevel):
    def __init__(self, parent: tk.Misc, title: str):
        super().__init__(parent)
        self.withdraw()
        self.title(title)
        self.configure(bg=BG)
        self.transient(parent)
        self.resizable(False, False)
        self.result = None
        self._parent = parent
        self.body = tk.Frame(self, bg=BG, padx=24, pady=20)
        self.body.pack(fill="both", expand=True)
        self.bind("<Escape>", lambda e: self._cancel())
        self.protocol("WM_DELETE_WINDOW", self._cancel)

    def _show(self, focus_widget=None) -> None:
        self.update_idletasks()
        try:
            p = self._parent
            px = p.winfo_rootx() + (p.winfo_width() - self.winfo_reqwidth()) // 2
            py = p.winfo_rooty() + (p.winfo_height() - self.winfo_reqheight()) // 2
        except tk.TclError:
            px, py = 200, 200
        self.geometry(f"+{max(20, px)}+{max(20, py)}")
        self.deiconify()
        self.lift()
        self.grab_set()
        self.after(40, lambda: (focus_widget or self).focus_set())

    def _cancel(self, _e=None) -> None:
        self.destroy()


class ConfirmDialog(BaseDialog):
    def __init__(self, parent: tk.Misc, title: str, message: str, detail: str = "",
                 confirm_text: str = "Đồng ý", cancel_text: str = "Huỷ",
                 danger: bool = False):
        super().__init__(parent, title)
        self.result = False
        tk.Label(self.body, text=title, bg=BG, fg=TEXT, font=FONTS["h2"],
                 anchor="w").pack(fill="x")
        tk.Label(self.body, text=message, bg=BG, fg="#cfc9de", font=FONTS["ui"],
                 justify="left", anchor="w", wraplength=440).pack(fill="x", pady=(8, 10))
        if detail:
            txt = tk.Text(self.body, wrap="word", bg=CODE_BG, fg="#d8d0ee", bd=0,
                          highlightthickness=0, padx=10, pady=8,
                          font=FONTS["mono_small"], width=56, height=2, cursor="arrow")
            txt.pack(fill="x", pady=(0, 14))
            txt.insert("1.0", detail[:2000])
            txt.update_idletasks()
            txt.configure(height=max(2, min(display_lines(txt), 8)), state="disabled")
        row = tk.Frame(self.body, bg=BG)
        row.pack(fill="x", pady=(6, 0))
        RoundedButton(row, cancel_text, self._cancel, bg=CARD, fg=TEXT, hover=CARD_HOVER,
                      font_key="small_bold", padx=14, pady=7, radius=8,
                      outline=BORDER).pack(side="right")
        confirm = RoundedButton(
            row, confirm_text, self._confirm,
            bg=RED if danger else ACCENT, fg="#ffffff" if danger else "#1a102e",
            hover=RED_HOVER if danger else ACCENT_HOVER, font_key="small_bold",
            padx=16, pady=7, radius=8,
        )
        confirm.pack(side="right", padx=(0, 8))
        self.bind("<Return>", lambda e: self._confirm())
        self._show(confirm)

    def _confirm(self, _e=None) -> None:
        self.result = True
        self.destroy()

    def _cancel(self, _e=None) -> None:
        self.result = False
        self.destroy()

    @classmethod
    def ask(cls, parent, title: str, message: str, detail: str = "",
            confirm_text: str = "Đồng ý", cancel_text: str = "Huỷ",
            danger: bool = False) -> bool:
        dlg = cls(parent, title, message, detail, confirm_text, cancel_text, danger)
        parent.wait_window(dlg)
        return bool(dlg.result)


class PromptDialog(BaseDialog):
    def __init__(self, parent: tk.Misc, title: str, message: str, initial: str = ""):
        super().__init__(parent, title)
        self.result = None
        tk.Label(self.body, text=title, bg=BG, fg=TEXT, font=FONTS["h2"],
                 anchor="w").pack(fill="x")
        tk.Label(self.body, text=message, bg=BG, fg=MUTED, font=FONTS["small"],
                 anchor="w").pack(fill="x", pady=(6, 8))
        self.var = tk.StringVar(value=initial)
        self.entry = tk.Entry(
            self.body, textvariable=self.var, bg=CARD, fg=TEXT, insertbackground=ACCENT,
            relief="flat", highlightthickness=1, highlightbackground=BORDER,
            highlightcolor=ACCENT_DARK, font=FONTS["ui"], width=44,
        )
        self.entry.pack(fill="x", ipady=6, pady=(0, 14))
        row = tk.Frame(self.body, bg=BG)
        row.pack(fill="x")
        RoundedButton(row, "Huỷ", self._cancel, bg=CARD, fg=TEXT, hover=CARD_HOVER,
                      font_key="small_bold", padx=14, pady=7, radius=8,
                      outline=BORDER).pack(side="right")
        RoundedButton(row, "Lưu", self._ok, bg=ACCENT, fg="#1a102e",
                      hover=ACCENT_HOVER, font_key="small_bold", padx=16, pady=7,
                      radius=8).pack(side="right", padx=(0, 8))
        self.bind("<Return>", lambda e: self._ok())
        self._show(self.entry)
        self.entry.select_range(0, "end")

    def _ok(self, _e=None) -> None:
        self.result = self.var.get()
        self.destroy()

    def _cancel(self, _e=None) -> None:
        self.result = None
        self.destroy()

    @classmethod
    def ask(cls, parent, title: str, message: str, initial: str = ""):
        dlg = cls(parent, title, message, initial)
        parent.wait_window(dlg)
        return dlg.result
