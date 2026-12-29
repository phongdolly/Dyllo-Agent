"""Màu sắc, phông chữ và hàm dùng chung cho giao diện Dyllo Agent."""

from __future__ import annotations

import time
import tkinter as tk
import tkinter.font as tkfont
import tkinter.ttk as ttk

BG = "#0d0e13"
SIDEBAR = "#0a0b10"
PANEL = "#0f1017"
CARD = "#161823"
CARD_HOVER = "#1e2130"
BORDER = "#252838"
ACCENT = "#b9a3ff"
ACCENT_HOVER = "#cdbbff"
ACCENT_DARK = "#7c5cf0"
TEXT = "#eceaf5"
MUTED = "#9a97ad"
DIM = "#6c6a80"
GREEN = "#6ee7a0"
RED = "#ff7b8a"
RED_HOVER = "#ff98a4"
YELLOW = "#f5c97a"
BLUE = "#7cc4ff"
PINK = "#f29ad0"
USER_BG = "#272346"
CODE_BG = "#0a0b11"
CHIP_BG = "#1c1a33"
ERR_BG = "#2a141b"
BTN_DARK = "#2f2a4a"
BTN_DARK_HOVER = "#40396a"

FONTS: dict = {}


def setup_fonts() -> None:
    FONTS.clear()
    fam = "Segoe UI"
    sym = "Segoe UI Symbol"
    FONTS.update({
        "hero": tkfont.Font(family=fam, size=22, weight="bold"),
        "h1": tkfont.Font(family=fam, size=19, weight="bold"),
        "h2": tkfont.Font(family=fam, size=12, weight="bold"),
        "brand": tkfont.Font(family=fam, size=13, weight="bold"),
        "title": tkfont.Font(family=fam, size=11, weight="bold"),
        "ui": tkfont.Font(family=fam, size=10),
        "ui_bold": tkfont.Font(family=fam, size=10, weight="bold"),
        "small": tkfont.Font(family=fam, size=9),
        "small_bold": tkfont.Font(family=fam, size=9, weight="bold"),
        "tiny": tkfont.Font(family=fam, size=8),
        "md": tkfont.Font(family=fam, size=10),
        "md_bold": tkfont.Font(family=fam, size=10, weight="bold"),
        "md_italic": tkfont.Font(family=fam, size=10, slant="italic"),
        "md_h1": tkfont.Font(family=fam, size=14, weight="bold"),
        "md_h2": tkfont.Font(family=fam, size=11, weight="bold"),
        "mono": tkfont.Font(family="Consolas", size=9),
        "mono_small": tkfont.Font(family="Consolas", size=8),
        "icon": tkfont.Font(family=fam, size=11),
        "sym": tkfont.Font(family=sym, size=10),
        "sym_small": tkfont.Font(family=sym, size=9),
        "send": tkfont.Font(family=fam, size=12, weight="bold"),
    })


def init_style(root: tk.Misc) -> None:
    style = ttk.Style(root)
    try:
        style.theme_use("clam")
    except tk.TclError:
        pass
    style.configure(
        "Dark.Vertical.TScrollbar", troughcolor=BG, background=BORDER,
        bordercolor=BG, darkcolor=BORDER, lightcolor=BORDER, arrowcolor=MUTED,
        relief="flat", width=8,
    )
    style.map("Dark.Vertical.TScrollbar", background=[("active", MUTED)])
    style.layout("Dark.Vertical.TScrollbar", [
        ("Vertical.Scrollbar.trough", {
            "sticky": "ns",
            "children": [("Vertical.Scrollbar.thumb", {"expand": "1", "sticky": "nswe"})],
        }),
    ])
    style.configure(
        "Dark.Horizontal.TScrollbar", troughcolor=CODE_BG, background=BORDER,
        bordercolor=CODE_BG, darkcolor=BORDER, lightcolor=BORDER, arrowcolor=MUTED,
        relief="flat", width=8,
    )
    style.map("Dark.Horizontal.TScrollbar", background=[("active", MUTED)])
    style.layout("Dark.Horizontal.TScrollbar", [
        ("Horizontal.Scrollbar.trough", {
            "sticky": "ew",
            "children": [("Horizontal.Scrollbar.thumb", {"expand": "1", "sticky": "nswe"})],
        }),
    ])
    style.configure(
        "Dark.TCombobox", fieldbackground=CARD, background=CARD, foreground=TEXT,
        arrowcolor=TEXT, bordercolor=BORDER, lightcolor=BORDER, darkcolor=BORDER,
        selectbackground=CARD, selectforeground=TEXT, padding=6, arrowsize=14,
    )
    style.map(
        "Dark.TCombobox",
        fieldbackground=[("readonly", CARD)],
        foreground=[("readonly", TEXT)],
        selectbackground=[("readonly", CARD)],
        selectforeground=[("readonly", TEXT)],
        bordercolor=[("focus", ACCENT_DARK)],
        lightcolor=[("focus", ACCENT_DARK)],
        darkcolor=[("focus", ACCENT_DARK)],
    )
    root.option_add("*TCombobox*Listbox.background", CARD)
    root.option_add("*TCombobox*Listbox.foreground", TEXT)
    root.option_add("*TCombobox*Listbox.selectBackground", ACCENT_DARK)
    root.option_add("*TCombobox*Listbox.selectForeground", "#ffffff")
    root.option_add("*TCombobox*Listbox.font", "Segoe UI 9")


def mix(c1: str, c2: str, t: float) -> str:
    """Trộn hai màu #rrggbb. t = 0 cho c1, t = 1 cho c2."""
    try:
        t = max(0.0, min(1.0, float(t)))
        a = [int(c1[i:i + 2], 16) for i in (1, 3, 5)]
        b = [int(c2[i:i + 2], 16) for i in (1, 3, 5)]
        return "#" + "".join(f"{int(round(x + (y - x) * t)):02x}" for x, y in zip(a, b))
    except (ValueError, IndexError, TypeError):
        return c1


def rounded_points(x1: float, y1: float, x2: float, y2: float, r: float) -> list:
    return [
        x1 + r, y1, x2 - r, y1, x2, y1, x2, y1 + r,
        x2, y2 - r, x2, y2, x2 - r, y2, x1 + r, y2,
        x1, y2, x1, y2 - r, x1, y1 + r, x1, y1,
    ]


def display_lines(txt: tk.Text) -> int:
    """Số dòng hiển thị (đã tính xuống dòng mềm) mà nội dung chiếm."""
    try:
        content = str(txt.get("1.0", "end-1c"))
        res = txt.count("1.0", "end", "displaylines")
    except tk.TclError:
        return 1
    if isinstance(res, (tuple, list)):
        n = int(res[0]) if res and res[0] is not None else 0
    else:
        try:
            n = int(res or 0)
        except (TypeError, ValueError):
            n = 0
    if n <= 0:
        n = content.count("\n") + 1
    elif content.endswith("\n"):
        n -= 1
    return max(1, n)


def short(text: str, n: int) -> str:
    text = " ".join(str(text or "").split())
    return text if len(text) <= n else text[: n - 1] + "…"


def fmt_dur(secs: float) -> str:
    secs = float(secs or 0)
    if secs < 10:
        return f"{secs:.1f} giây"
    if secs < 60:
        return f"{secs:.0f} giây"
    m = int(secs // 60)
    s = int(secs % 60)
    return f"{m} phút {s} giây" if s else f"{m} phút"


def fmt_secs(secs: float) -> str:
    secs = float(secs or 0)
    if secs < 60:
        return f"{secs:.1f}s"
    m = int(secs // 60)
    s = int(secs % 60)
    return f"{m}m {s}s"


def fmt_tokens(n: int) -> str:
    n = int(n or 0)
    if n >= 1_000_000:
        return f"{n / 1_000_000:.1f}M"
    if n >= 1000:
        return f"{n / 1000:.1f}K"
    return str(n)


def fmt_size(n: int) -> str:
    n = int(n or 0)
    if n < 1024:
        return f"{n} B"
    if n < 1024 * 1024:
        return f"{n / 1024:.1f} KB"
    return f"{n / (1024 * 1024):.1f} MB"


def rel_time(ts: float) -> str:
    diff = max(0.0, time.time() - float(ts or 0))
    if diff < 60:
        return "vừa xong"
    if diff < 3600:
        return f"{int(diff // 60)} phút"
    if diff < 86400:
        return f"{int(diff // 3600)} giờ"
    if diff < 172800:
        return "hôm qua"
    if diff < 7 * 86400:
        return f"{int(diff // 86400)} ngày"
    return time.strftime("%d/%m", time.localtime(ts))


def paint_tree(widget: tk.Misc, color: str) -> None:
    try:
        widget.configure(bg=color)
    except tk.TclError:
        pass
    for ch in widget.winfo_children():
        paint_tree(ch, color)


def attach_hover_click(widget: tk.Misc, normal: str, hover: str, command=None) -> None:
    """Đổi màu nền khi rê chuột và gọi command khi bấm (cả các widget con)."""

    def enter(_e=None) -> None:
        paint_tree(widget, hover)

    def leave(_e=None) -> None:
        def check() -> None:
            try:
                if not widget.winfo_exists():
                    return
                w = widget.winfo_containing(*widget.winfo_pointerxy())
            except tk.TclError:
                return
            node = w
            while node is not None:
                if node is widget:
                    return
                node = getattr(node, "master", None)
            paint_tree(widget, normal)

        try:
            widget.after(25, check)
        except tk.TclError:
            pass

    def click(_e=None) -> None:
        if command is not None:
            command()

    def bind_all(w: tk.Misc) -> None:
        w.bind("<Enter>", enter, add="+")
        w.bind("<Leave>", leave, add="+")
        if command is not None:
            w.bind("<Button-1>", click, add="+")
            try:
                w.configure(cursor="hand2")
            except tk.TclError:
                pass
        for ch in w.winfo_children():
            bind_all(ch)

    bind_all(widget)
