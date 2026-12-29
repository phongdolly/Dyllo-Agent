#!/usr/bin/env python3
"""Dyllo App - giao diện cửa sổ cho Dyllo.

Chạy:  double-click Dyllo.cmd  (hoặc: pythonw dyllo_app.py)
"""

from __future__ import annotations

import queue
import sys
import threading
import tkinter as tk
from pathlib import Path
from tkinter import filedialog, messagebox, scrolledtext, ttk

import dyllo

APP_TITLE = f"Dyllo {dyllo.VERSION}"


class DylloApp:
    def __init__(self, root: tk.Tk):
        self.root = root
        self.cfg = dyllo.load_config()
        self.workdir = Path.home()
        self.models: list[str] = []
        self.q: "queue.Queue[tuple]" = queue.Queue()
        self.agent: dyllo.Agent | None = None
        self.busy = False
        self.models_box: ttk.Combobox | None = None

        root.title(APP_TITLE)
        root.geometry("940x700")
        root.minsize(680, 520)

        self._build_ui()
        self._reset_agent(welcome=True)
        self.root.after(80, self._poll)
        if not self.cfg.get("api_key") or not self.cfg.get("model"):
            self.root.after(250, self._open_settings)
        elif self.cfg.get("api_key"):
            threading.Thread(target=self._load_models, daemon=True).start()

    # ---------------- giao diện ----------------

    def _build_ui(self) -> None:
        # Thanh trên
        top = ttk.Frame(self.root, padding=(10, 8))
        top.pack(fill="x")
        ttk.Label(top, text="Dyllo", font=("Segoe UI", 13, "bold")).pack(side="left")
        ttk.Button(top, text="Cuộc trò chuyện mới", command=self._new_chat).pack(side="right", padx=(6, 0))
        self.model_btn = ttk.Button(top, text="Model...", command=self._open_settings)
        self.model_btn.pack(side="right", padx=(6, 0))
        ttk.Button(top, text="Thư mục...", command=self._change_dir).pack(side="right", padx=(6, 0))
        self.dir_lbl = ttk.Label(top, text="", foreground="#555555")
        self.dir_lbl.pack(side="left", padx=(14, 0))
        self._update_dir_label()
        self._update_model_label()

        # Vùng trò chuyện
        body = ttk.Frame(self.root, padding=(10, 0))
        body.pack(fill="both", expand=True)
        self.chat = scrolledtext.ScrolledText(
            body, state="disabled", wrap="word", padx=12, pady=10,
            font=("Segoe UI", 10), borderwidth=1, relief="solid",
            background="#ffffff",
        )
        self.chat.pack(fill="both", expand=True)
        self.chat.tag_configure("user", foreground="#1a56db", font=("Segoe UI", 10, "bold"), spacing1=8)
        self.chat.tag_configure("bot", foreground="#111111", spacing1=8)
        self.chat.tag_configure("tool", foreground="#6b7280", font=("Consolas", 9), spacing1=4)
        self.chat.tag_configure("info", foreground="#6b7280", font=("Segoe UI", 9, "italic"), spacing1=6)
        self.chat.tag_configure("error", foreground="#b91c1c", spacing1=6)

        # Ô nhập
        bottom = ttk.Frame(self.root, padding=10)
        bottom.pack(fill="x")
        self.input = tk.Text(bottom, height=3, wrap="word", font=("Segoe UI", 10),
                             borderwidth=1, relief="solid")
        self.input.pack(side="left", fill="both", expand=True)
        self.input.bind("<Return>", self._send)
        self.input.bind("<Shift-Return>", lambda e: None)
        right = ttk.Frame(bottom)
        right.pack(side="right", fill="y", padx=(8, 0))
        self.send_btn = ttk.Button(right, text="Gửi", command=self._send)
        self.send_btn.pack(fill="x")
        self.auto_var = tk.BooleanVar(value=False)
        ttk.Checkbutton(right, text="Tự chạy lệnh", variable=self.auto_var).pack(anchor="w", pady=(8, 0))

        self.status = ttk.Label(self.root, text="Sẵn sàng.", foreground="#555555",
                                padding=(12, 0, 12, 8))
        self.status.pack(fill="x")

    def _update_dir_label(self) -> None:
        p = str(self.workdir)
        if len(p) > 48:
            p = "..." + p[-45:]
        self.dir_lbl.configure(text="Thư mục: " + p)

    def _update_model_label(self) -> None:
        m = self.cfg.get("model") or "(chưa chọn)"
        if len(m) > 34:
            m = m[:31] + "..."
        self.model_btn.configure(text="Model: " + m)

    def _append(self, text: str, tag: str) -> None:
        self.chat.configure(state="normal")
        self.chat.insert("end", text + "\n", tag)
        self.chat.configure(state="disabled")
        self.chat.see("end")

    # ---------------- agent ----------------

    def _reset_agent(self, welcome: bool = False) -> None:
        if self.agent is not None and not welcome:
            pass
        self.agent = dyllo.Agent(
            self.cfg, self.workdir,
            auto_approve=bool(self.auto_var.get()),
            emit=lambda s: self.q.put(("agent", s)),
            confirm_fn=self._confirm,
        )
        if welcome:
            self._append(
                f"Chào bạn! Đây là Dyllo. Thư mục làm việc: {self.workdir}\n"
                "Nhắn việc bạn muốn làm. Ví dụ: \"liệt kê các tệp trong thư mục này\".",
                "info",
            )

    def _new_chat(self) -> None:
        if self.busy:
            return
        self._reset_agent()
        self._append("(Cuộc trò chuyện mới)", "info")
        self.status.configure(text="Sẵn sàng.")

    def _change_dir(self) -> None:
        if self.busy:
            return
        chosen = filedialog.askdirectory(initialdir=str(self.workdir), parent=self.root,
                                         title="Chọn thư mục làm việc")
        if not chosen:
            return
        self.workdir = Path(chosen)
        self._update_dir_label()
        self.agent = None
        self._append(f"Đã đổi thư mục làm việc: {self.workdir} (cuộc trò chuyện mới)", "info")
        self.status.configure(text="Sẵn sàng.")

    def _load_models(self) -> None:
        try:
            ids = dyllo.fetch_models(self.cfg)
        except Exception:  # noqa: BLE001
            return
        self.q.put(("models", ids))

    def _confirm(self, command: str) -> bool:
        done = threading.Event()
        holder: dict = {}
        self.q.put(("confirm", command, done, holder))
        done.wait()
        return bool(holder.get("ok"))

    # ---------------- gửi tin ----------------

    def _send(self, event=None) -> str:
        if self.busy:
            return "break"
        text = self.input.get("1.0", "end").strip()
        if not text:
            return "break"
        if not self.cfg.get("api_key") or not self.cfg.get("model"):
            self._open_settings()
            if not self.cfg.get("api_key") or not self.cfg.get("model"):
                return "break"
        if self.agent is None:
            self._reset_agent()
        self.agent.auto_approve = bool(self.auto_var.get())
        self.input.delete("1.0", "end")
        self._append("Bạn: " + text, "user")
        self.busy = True
        self.send_btn.configure(state="disabled")
        self.status.configure(text="Dyllo đang làm việc...")
        threading.Thread(target=self._worker, args=(self.agent, text), daemon=True).start()
        return "break"

    def _worker(self, agent: dyllo.Agent, text: str) -> None:
        try:
            agent.ask(text)
            self.q.put(("done", agent.tokens_in, agent.tokens_out))
        except Exception as e:  # noqa: BLE001
            self.q.put(("agent", f"[Dyllo] Lỗi: {type(e).__name__}: {e}"))
            self.q.put(("done", agent.tokens_in, agent.tokens_out))

    def _poll(self) -> None:
        try:
            while True:
                ev = self.q.get_nowait()
                kind = ev[0]
                if kind == "agent":
                    self._on_agent_text(ev[1])
                elif kind == "models":
                    self.models = ev[1]
                    if self.models_box is not None:
                        try:
                            self.models_box.configure(values=self.models)
                        except tk.TclError:
                            self.models_box = None
                elif kind == "confirm":
                    _, command, done, holder = ev
                    self.root.lift()
                    self.root.focus_force()
                    holder["ok"] = messagebox.askyesno(
                        "Dyllo hỏi",
                        "Cho phép chạy lệnh này?\n\n" + command,
                        parent=self.root,
                    )
                    done.set()
                elif kind == "done":
                    _, tin, tout = ev
                    self.busy = False
                    self.send_btn.configure(state="normal")
                    self.status.configure(text=f"Xong. Token đã dùng: {tin} vào, {tout} ra.")
                    self.input.focus_set()
        except queue.Empty:
            pass
        self.root.after(80, self._poll)

    def _on_agent_text(self, s: str) -> None:
        if s.startswith("  -> "):
            self._append(s, "tool")
        elif s.startswith("[Dyllo]"):
            self._append(s, "error")
        elif s.startswith("[suy nghĩ]"):
            self._append(s, "info")
        else:
            self._append("Dyllo: " + s, "bot")

    # ---------------- cài đặt ----------------

    def _open_settings(self) -> None:
        win = tk.Toplevel(self.root)
        win.title("Cài đặt Dyllo")
        win.transient(self.root)
        win.resizable(False, False)
        self.models_box = None

        frm = ttk.Frame(win, padding=14)
        frm.pack(fill="both", expand=True)

        base_var = tk.StringVar(value=self.cfg.get("base_url") or dyllo.DEFAULT_BASE_URL)
        key_var = tk.StringVar(value=self.cfg.get("api_key") or "")
        model_var = tk.StringVar(value=self.cfg.get("model") or "")

        ttk.Label(frm, text="Base URL").grid(row=0, column=0, sticky="w", pady=(0, 2))
        ttk.Entry(frm, textvariable=base_var, width=58).grid(row=1, column=0, columnspan=2, sticky="we", pady=(0, 10))

        ttk.Label(frm, text="API Key").grid(row=2, column=0, sticky="w", pady=(0, 2))
        key_entry = ttk.Entry(frm, textvariable=key_var, width=58, show="*")
        key_entry.grid(row=3, column=0, columnspan=2, sticky="we", pady=(0, 10))

        ttk.Label(frm, text="Model").grid(row=4, column=0, sticky="w", pady=(0, 2))
        box = ttk.Combobox(frm, textvariable=model_var, width=56, values=self.models)
        box.grid(row=5, column=0, columnspan=2, sticky="we", pady=(0, 14))
        self.models_box = box

        btn_row = ttk.Frame(frm)
        btn_row.grid(row=6, column=0, columnspan=2, sticky="e")

        def save() -> None:
            new_cfg = dict(self.cfg)
            new_cfg["base_url"] = (base_var.get().strip() or dyllo.DEFAULT_BASE_URL).rstrip("/")
            new_cfg["api_key"] = key_var.get().strip()
            new_cfg["model"] = model_var.get().strip()
            try:
                dyllo.save_config(new_cfg)
            except OSError as e:
                messagebox.showerror("Dyllo", f"Không lưu được cấu hình: {e}", parent=win)
                return
            self.cfg = new_cfg
            if self.agent is not None:
                self.agent.cfg = new_cfg
            self._update_model_label()
            self.status.configure(text="Đã lưu cài đặt.")
            self.models_box = None
            win.destroy()
            if self.cfg.get("api_key"):
                threading.Thread(target=self._load_models, daemon=True).start()

        ttk.Button(btn_row, text="Huỷ", command=lambda: (setattr(self, "models_box", None), win.destroy())).pack(side="right")
        ttk.Button(btn_row, text="Lưu", command=save).pack(side="right", padx=(0, 8))

        win.protocol("WM_DELETE_WINDOW", lambda: (setattr(self, "models_box", None), win.destroy()))
        win.bind("<Return>", lambda e: save())
        win.update_idletasks()
        x = self.root.winfo_rootx() + (self.root.winfo_width() - win.winfo_width()) // 2
        y = self.root.winfo_rooty() + 80
        win.geometry(f"+{max(0, x)}+{max(0, y)}")
        key_entry.focus_set()
        win.grab_set()


def main() -> int:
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
