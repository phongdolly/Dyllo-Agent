"""Widget cơ bản cho giao diện Dyllo Agent: vùng cuộn, nút bo góc, hiển thị markdown."""

from __future__ import annotations

import re
import tkinter as tk
import tkinter.ttk as ttk

from dyllo_theme import (
    ACCENT, ACCENT_DARK, ACCENT_HOVER, BG, BORDER, CODE_BG, DIM, FONTS, TEXT,
    display_lines, rounded_points,
)

_CODE_RE = re.compile(
    r"(?P<com>#.*$|//.*$)"
    r"|(?P<str>\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`)"
    r"|(?P<num>\b\d+(?:\.\d+)?\b)"
    r"|(?P<kw>\b(?:def|class|return|if|elif|else|for|while|in|not|and|or|import|from|as|with|try|except|finally|raise|pass|break|continue|lambda|yield|None|True|False|self|function|const|let|var|new|async|await|export|default|typeof|instanceof|null|undefined|true|false|this|public|private|static|void|int|float|str|bool|print|switch|case|catch|throw|del|global|nonlocal|assert|is)\b)"
)


class ScrollFrame(tk.Frame):
    """Khung có thể cuộn dọc. Nội dung đặt trong thuộc tính .inner."""

    def __init__(self, parent: tk.Misc, bg: str = BG, scrollbar: bool = True):
        super().__init__(parent, bg=bg)
        self.canvas = tk.Canvas(self, bg=bg, highlightthickness=0, bd=0)
        self.vsb = None
        if scrollbar:
            self.vsb = ttk.Scrollbar(
                self, orient="vertical", command=self.canvas.yview,
                style="Dark.Vertical.TScrollbar",
            )
            self.vsb.pack(side="right", fill="y")
        self.canvas.pack(side="left", fill="both", expand=True)
        self.inner = tk.Frame(self.canvas, bg=bg)
        self._win = self.canvas.create_window((0, 0), window=self.inner, anchor="nw")
        self.inner.bind("<Configure>", self._on_inner)
        self.canvas.bind("<Configure>", self._on_canvas)
        self._scroll_target = self.canvas

    def _on_inner(self, _e=None) -> None:
        self.refresh()

    def _on_canvas(self, e) -> None:
        self.canvas.itemconfigure(self._win, width=e.width)
        self.refresh()

    def refresh(self) -> None:
        try:
            self.canvas.configure(scrollregion=self.canvas.bbox("all"))
            if self.vsb is not None:
                bbox = self.canvas.bbox("all")
                need = bool(bbox and (bbox[3] - bbox[1]) > self.canvas.winfo_height() + 1)
                if need and not self.vsb.winfo_ismapped():
                    self.vsb.pack(side="right", fill="y", before=self.canvas)
                elif not need and self.vsb.winfo_ismapped():
                    self.vsb.pack_forget()
        except tk.TclError:
            pass

    def scroll_to_bottom(self) -> None:
        try:
            self.update_idletasks()
            self.canvas.yview_moveto(1.0)
        except tk.TclError:
            pass

    def scroll_top(self) -> None:
        try:
            self.canvas.yview_moveto(0.0)
        except tk.TclError:
            pass


class RoundedButton(tk.Canvas):
    def __init__(self, parent: tk.Misc, text: str, command, *, bg: str = ACCENT,
                 fg: str = "#1a102e", hover: str = ACCENT_HOVER, font_key: str = "ui_bold",
                 padx: int = 16, pady: int = 7, radius: int = 11, outline: str = ""):
        self.text = text
        self.command = command
        self.fill = bg
        self.fg = fg
        self.hover = hover
        self.font_key = font_key
        self.padx = padx
        self.pady = pady
        self.radius = radius
        self.outline = outline
        self._enabled = True
        self._hovering = False
        f = FONTS[font_key]
        self._bw = f.measure(text) + padx * 2
        self._bh = f.metrics("linespace") + pady * 2
        try:
            pbg = parent.cget("bg")
        except tk.TclError:
            pbg = BG
        super().__init__(parent, width=self._bw, height=self._bh, bg=pbg,
                         highlightthickness=0, bd=0, cursor="hand2")
        self._draw()
        self.bind("<Enter>", self._on_enter)
        self.bind("<Leave>", self._on_leave)
        self.bind("<Button-1>", self._on_click)

    def _draw(self) -> None:
        self.delete("all")
        fill = self.hover if (self._hovering and self._enabled) else self.fill
        if not self._enabled:
            fill = BORDER
        fg = self.fg if self._enabled else DIM
        pts = rounded_points(0.5, 0.5, self._bw - 0.5, self._bh - 0.5, self.radius)
        kw = {"fill": fill}
        if self.outline:
            kw["outline"] = self.outline
        self.create_polygon(pts, smooth=True, splinesteps=24, **kw)
        self.create_text(self._bw / 2, self._bh / 2, text=self.text, fill=fg,
                         font=FONTS[self.font_key])

    def configure_button(self, text: str, command, *, bg: str | None = None,
                         fg: str | None = None, hover: str | None = None) -> None:
        self.text = text
        self.command = command
        if bg:
            self.fill = bg
        if fg:
            self.fg = fg
        if hover:
            self.hover = hover
        self._enabled = True
        f = FONTS[self.font_key]
        self._bw = f.measure(text) + self.padx * 2
        self._bh = f.metrics("linespace") + self.pady * 2
        self.configure(width=self._bw, height=self._bh, cursor="hand2")
        self._draw()

    def set_enabled(self, enabled: bool) -> None:
        self._enabled = bool(enabled)
        self.configure(cursor="hand2" if enabled else "arrow")
        self._draw()

    def _on_enter(self, _e=None) -> None:
        self._hovering = True
        self._draw()

    def _on_leave(self, _e=None) -> None:
        self._hovering = False
        self._draw()

    def _on_click(self, _e=None) -> None:
        if self._enabled and self.command is not None:
            self.command()


class MarkdownView(tk.Text):
    """Hiển thị chữ kiểu markdown đơn giản (đậm, nghiêng, mã, tiêu đề, gạch đầu dòng)."""

    def __init__(self, parent: tk.Misc, text: str, px: int, bg: str = BG,
                 fg: str = TEXT, base_font: str = "md"):
        super().__init__(
            parent, wrap="word", bg=bg, fg=fg, bd=0, highlightthickness=0,
            padx=0, pady=0, cursor="arrow", font=FONTS[base_font],
            spacing1=1, spacing3=2, selectbackground=ACCENT_DARK,
            inactiveselectbackground=ACCENT_DARK,
        )
        self._px = max(200, int(px))
        self._base = base_font
        self._bg = bg
        self.tag_configure("h1", font=FONTS["md_h1"], foreground="#f5f2ff", spacing1=8, spacing3=5)
        self.tag_configure("h2", font=FONTS["md_h2"], foreground="#d9ccff", spacing1=7, spacing3=3)
        self.tag_configure("h3", font=FONTS["md_bold"], spacing1=4, spacing3=2)
        self.tag_configure("bold", font=FONTS["md_bold"])
        self.tag_configure("italic", font=FONTS["md_italic"])
        self.tag_configure("code", font=FONTS["mono"], background=CODE_BG,
                           foreground="#e3d7ff")
        self.tag_configure("codeblock", font=FONTS["mono"], background=CODE_BG,
                           foreground="#d8d0ee", lmargin1=14, lmargin2=14, rmargin=10,
                           spacing1=2, spacing3=2)
        self.tag_configure("syn_com", foreground="#6f7d95", font=FONTS["mono"])
        self.tag_configure("syn_str", foreground="#a5e6a8", font=FONTS["mono"])
        self.tag_configure("syn_num", foreground="#f5c97a", font=FONTS["mono"])
        self.tag_configure("syn_kw", foreground="#c4a7ff", font=FONTS["mono"])
        self.tag_configure("bullet", lmargin1=12, lmargin2=28)
        self.tag_configure("num", lmargin1=12, lmargin2=32)
        self._render(text)
        self.configure(state="disabled")
        self.set_px(self._px)
        self.bind("<Map>", lambda e: self.after_idle(self._fit))

    def _inline(self, text: str, extra=None) -> None:
        parts = re.split(r"(\*\*[^*]+\*\*|`[^`]+`|(?<!\*)\*[^*\n]+\*(?!\*))", text)
        for part in parts:
            if not part:
                continue
            tags = tuple(t for t in (extra, None) if t)
            if part.startswith("**") and part.endswith("**") and len(part) > 4:
                self.insert("end", part[2:-2], tuple(t for t in (extra, "bold") if t))
            elif part.startswith("`") and part.endswith("`") and len(part) > 2:
                self.insert("end", part[1:-1], tuple(t for t in (extra, "code") if t))
            elif part.startswith("*") and part.endswith("*") and len(part) > 2:
                self.insert("end", part[1:-1], tuple(t for t in (extra, "italic") if t))
            else:
                self.insert("end", part, tags)

    def _has_content(self) -> bool:
        return self.index("end-1c") != "1.0"

    def _ends_nl(self) -> bool:
        try:
            return self.get("end-2c", "end-1c") == "\n"
        except tk.TclError:
            return False

    def _render(self, text: str) -> None:
        self.configure(state="normal")
        lines = str(text or "").replace("\r\n", "\n").replace("\r", "\n").split("\n")
        code_buf: list = []
        in_code = False
        need_sep = False

        def flush_code() -> None:
            nonlocal code_buf
            while code_buf and not code_buf[-1].strip():
                code_buf.pop()
            if code_buf:
                if self._has_content() and not self._ends_nl():
                    self.insert("end", "\n")
                for cl in code_buf:
                    self._insert_code_line(cl)
            code_buf = []

        for line in lines:
            stripped = line.strip()
            if stripped.startswith("```"):
                if in_code:
                    flush_code()
                    in_code = False
                    need_sep = True
                else:
                    in_code = True
                    code_buf = []
                continue
            if in_code:
                code_buf.append(line)
                continue
            if not stripped:
                self.insert("end", "\n")
                need_sep = False
                continue
            if need_sep:
                if self._has_content() and not self._ends_nl():
                    self.insert("end", "\n")
                need_sep = False
            m = re.match(r"^(#{1,6})\s+(.*)$", stripped)
            if m:
                tag = {1: "h1", 2: "h2"}.get(len(m.group(1)), "h3")
                self._inline(m.group(2), tag)
                self.insert("end", "\n", (tag,))
                continue
            m = re.match(r"^[-*•]\s+(.*)$", stripped)
            if m:
                self.insert("end", "•  ", ("bullet",))
                self._inline(m.group(1), "bullet")
                self.insert("end", "\n", ("bullet",))
                continue
            m = re.match(r"^(\d+)[.)]\s+(.*)$", stripped)
            if m:
                self.insert("end", m.group(1) + ".  ", ("num",))
                self._inline(m.group(2), "num")
                self.insert("end", "\n", ("num",))
                continue
            self._inline(stripped)
            self.insert("end", "\n")
        if in_code:
            flush_code()
        while self.get("end-2c", "end-1c") == "\n" and self._has_content():
            self.delete("end-2c", "end-1c")

    def _insert_code_line(self, line: str) -> None:
        base = self.index("end-1c")
        self.insert("end", line + "\n", ("codeblock",))
        if not line.strip():
            return
        for m in _CODE_RE.finditer(line):
            kind = m.lastgroup
            if not kind:
                continue
            try:
                self.tag_add("syn_" + kind, f"{base}+{m.start()}c", f"{base}+{m.end()}c")
            except tk.TclError:
                pass
        self.tag_raise("syn_com")
        self.tag_raise("syn_str")
        self.tag_raise("syn_num")
        self.tag_raise("syn_kw")

    def set_px(self, px: int) -> None:
        self._px = max(200, int(px))
        unit = max(1, FONTS[self._base].measure("0"))
        chars = max(24, int((self._px - 8) / unit))
        self.configure(width=chars)
        self._fit()

    def _fit(self) -> None:
        try:
            self.update_idletasks()
            n = display_lines(self)
            # Tiêu đề và khối mã có khoảng đệm dọc, nên tính theo pixel cho đủ chỗ.
            try:
                yp = self.count("1.0", "end", "ypixels")
                if isinstance(yp, (tuple, list)):
                    yp = int(yp[0]) if yp else 0
                yp = int(yp or 0)
            except (tk.TclError, TypeError, ValueError):
                yp = 0
            if yp > 0:
                try:
                    pad = int(self.cget("spacing1")) + int(self.cget("spacing3"))
                except (tk.TclError, TypeError, ValueError):
                    pad = 0
                ls = max(1, FONTS[self._base].metrics("linespace") + pad)
                n = max(n, (yp + ls - 1) // ls)
            self.configure(height=max(1, n))
        except tk.TclError:
            pass
