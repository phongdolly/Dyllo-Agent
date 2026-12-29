#!/usr/bin/env python3
"""Dyllo Agent - AI agent chay tren may, dung API tuong thich OpenAI.

Cach dung nhanh:
    python dyllo.py setup          # nhap API Key, Base URL, model
    python dyllo.py "nhiệm vụ"      # chạy một nhiệm vụ rồi thoát
    python dyllo.py                # chế độ trò chuyện
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

VERSION = "1.2.0"
APP_DIR = Path(__file__).resolve().parent
CONFIG_PATH = APP_DIR / "config.json"
DEFAULT_BASE_URL = "https://meoai.top/api/v1"
DEFAULT_MAX_STEPS = 40
MAX_READ_LINES = 400
MAX_TOOL_OUTPUT = 12000

SYSTEM_PROMPT = """You are Dyllo Agent, a coding agent running on the user's computer (Windows).
Working directory: {root}

You help the user with files, code and shell commands.
Rules:
- Inspect the working directory and files with tools before you change anything.
- All file paths are relative to the working directory.
- Keep changes small and focused. Never touch files outside the working directory.
- Before you run a shell command, say briefly what the command does.
- After you act, tell the user briefly what you did and what you checked.
- Reply in the same language as the user.
"""


# --------------------------------------------------------------------------
# Cấu hình
# --------------------------------------------------------------------------

def load_config() -> dict:
    cfg = {"base_url": DEFAULT_BASE_URL, "api_key": "", "model": ""}
    if CONFIG_PATH.exists():
        try:
            data = json.loads(CONFIG_PATH.read_text(encoding="utf-8"))
            if isinstance(data, dict):
                for k in cfg:
                    if isinstance(data.get(k), str) and data[k].strip():
                        cfg[k] = data[k].strip()
        except Exception as e:  # noqa: BLE001
            print(f"[Dyllo Agent] Không đọc được {CONFIG_PATH.name}: {e}")
    env_map = {"base_url": "DYLLO_BASE_URL", "api_key": "DYLLO_API_KEY", "model": "DYLLO_MODEL"}
    for k, env in env_map.items():
        v = os.environ.get(env)
        if v and v.strip():
            cfg[k] = v.strip()
    return cfg


def save_config(cfg: dict) -> None:
    data = {
        "base_url": cfg.get("base_url") or DEFAULT_BASE_URL,
        "api_key": cfg.get("api_key") or "",
        "model": cfg.get("model") or "",
    }
    CONFIG_PATH.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


# --------------------------------------------------------------------------
# Gọi API
# --------------------------------------------------------------------------

def api_request(cfg: dict, method: str, path: str, body: dict | None = None,
                timeout: int = 180, retries: int = 4) -> dict:
    url = cfg["base_url"].rstrip("/") + path
    data = json.dumps(body).encode("utf-8") if body is not None else None
    headers = {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Authorization": "Bearer " + cfg["api_key"],
        "User-Agent": "Dyllo-Agent/" + VERSION,
    }
    last = ""
    for attempt in range(retries):
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                raw = r.read().decode("utf-8", errors="replace")
                return json.loads(raw) if raw.strip() else {}
        except urllib.error.HTTPError as e:
            detail = e.read().decode("utf-8", errors="replace")[:600]
            low = detail.lower()
            overload = "high load" in low or "temporarily unavailable" in low
            if overload:
                last = f"Model đang quá tải phía meoai.top (HTTP {e.code}). Thử lại sau ít phút."
            else:
                last = f"HTTP {e.code}: {detail}"
            if (e.code in (429, 500, 502, 503, 504) or overload) and attempt < retries - 1:
                wait = 3 * (attempt + 1)
                print(f"[Dyllo Agent] Lỗi {e.code}, thử lại sau {wait} giây...")
                time.sleep(wait)
                continue
            raise RuntimeError(last) from e
        except urllib.error.URLError as e:
            last = f"Không kết nối được tới {url}: {e.reason}"
            if attempt < retries - 1:
                wait = 2 * (attempt + 1)
                print(f"[Dyllo Agent] Lỗi kết nối, thử lại sau {wait} giây...")
                time.sleep(wait)
                continue
            raise RuntimeError(last) from e
        except TimeoutError as e:
            last = f"Hết thời gian chờ phản hồi từ {url} ({timeout}s)"
            if attempt < retries - 1:
                continue
            raise RuntimeError(last) from e
    raise RuntimeError(last or "Lỗi không xác định")


def chat_completion(cfg: dict, messages: list, tools: list | None = None,
                    timeout: int = 180) -> dict:
    body: dict = {"model": cfg["model"], "messages": messages, "stream": False}
    if tools:
        body["tools"] = tools
    return api_request(cfg, "POST", "/chat/completions", body, timeout=timeout)


def fetch_models(cfg: dict) -> list[str]:
    data = api_request(cfg, "GET", "/models", timeout=60)
    items = data.get("data") if isinstance(data, dict) else data
    ids = []
    for m in items or []:
        if isinstance(m, dict) and m.get("id"):
            ids.append(str(m["id"]))
    return sorted(set(ids))


# --------------------------------------------------------------------------
# Công cụ (tools)
# --------------------------------------------------------------------------

TOOLS = [
    {
        "type": "function",
        "function": {
            "name": "list_dir",
            "description": "List files and folders in a directory.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Directory path relative to the working directory. Use '.' for the current directory."}
                },
                "required": ["path"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "read_file",
            "description": "Read a text file with line numbers.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File path relative to the working directory."},
                    "start_line": {"type": "integer", "description": "First line to read (1-based). Default 1."},
                    "end_line": {"type": "integer", "description": "Last line to read. Default start_line + 399."},
                },
                "required": ["path"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "write_file",
            "description": "Create or overwrite a text file with the full content.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File path relative to the working directory."},
                    "content": {"type": "string", "description": "Full text content of the file."},
                },
                "required": ["path", "content"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "replace_in_file",
            "description": "Replace exact text in an existing file. Use it for small edits instead of rewriting the whole file.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File path relative to the working directory."},
                    "old_text": {"type": "string", "description": "Exact text to find."},
                    "new_text": {"type": "string", "description": "Text to put in its place."},
                },
                "required": ["path", "old_text", "new_text"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "run_command",
            "description": "Run a shell command in the working directory and return its output.",
            "parameters": {
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "Shell command to run."},
                    "timeout_seconds": {"type": "integer", "description": "Timeout in seconds. Default 60, max 600."},
                },
                "required": ["command"],
            },
        },
    },
]


def resolve_path(root: Path, p: str) -> Path:
    raw = (p or ".").strip()
    candidate = Path(raw)
    full = candidate if candidate.is_absolute() else (root / candidate)
    full = full.resolve()
    try:
        full.relative_to(root)
    except ValueError:
        raise ValueError(f"Đường dẫn nằm ngoài thư mục làm việc: {full}") from None
    return full


def confirm(question: str) -> bool:
    try:
        ans = input(question).strip().lower()
    except (EOFError, KeyboardInterrupt):
        return False
    return ans in ("y", "yes", "c", "co", "có")


def tool_list_dir(root: Path, args: dict) -> str:
    target = resolve_path(root, args.get("path") or ".")
    if not target.exists():
        return f"LỖI: không tìm thấy thư mục {args.get('path')}"
    if not target.is_dir():
        return f"LỖI: {args.get('path')} không phải là thư mục"
    entries = sorted(target.iterdir(), key=lambda q: (not q.is_dir(), q.name.lower()))
    lines = []
    for q in entries[:250]:
        if q.is_dir():
            lines.append(q.name + "/")
        else:
            try:
                size = str(q.stat().st_size)
            except OSError:
                size = "?"
            lines.append(f"{q.name}  ({size} bytes)")
    if len(entries) > 250:
        lines.append(f"... và {len(entries) - 250} mục nữa")
    return "\n".join(lines) if lines else "(thư mục trống)"


def tool_read_file(root: Path, args: dict) -> str:
    target = resolve_path(root, args["path"])
    if not target.exists():
        return f"LỖI: không tìm thấy tệp {args['path']}"
    if target.is_dir():
        return "LỖI: đây là thư mục, hãy dùng list_dir"
    with open(target, "r", encoding="utf-8", errors="replace", newline="") as f:
        text = f.read()
    lines = text.splitlines()
    total = len(lines)
    if total == 0:
        return "(tệp trống)"
    start = max(1, int(args.get("start_line") or 1))
    end = int(args.get("end_line") or (start + MAX_READ_LINES - 1))
    end = min(end, total, start + MAX_READ_LINES - 1)
    out = [f"{i}| {lines[i - 1]}" for i in range(start, end + 1)]
    if end < total:
        out.append(f"... (còn {total - end} dòng nữa, tổng {total} dòng)")
    return "\n".join(out)


def tool_write_file(root: Path, args: dict) -> str:
    target = resolve_path(root, args["path"])
    if target.is_dir():
        return "LỖI: đây là thư mục, không ghi đè được"
    content = args.get("content")
    if content is None:
        return "LỖI: thiếu content"
    target.parent.mkdir(parents=True, exist_ok=True)
    with open(target, "w", encoding="utf-8", newline="") as f:
        f.write(content)
    return f"Đã ghi {args['path']} ({len(content.encode('utf-8'))} bytes)."


def tool_replace_in_file(root: Path, args: dict) -> str:
    target = resolve_path(root, args["path"])
    if not target.exists():
        return f"LỖI: không tìm thấy tệp {args['path']}"
    if target.is_dir():
        return "LỖI: đây là thư mục"
    old = args.get("old_text") or ""
    new = args.get("new_text") or ""
    if not old:
        return "LỖI: old_text rỗng"
    with open(target, "r", encoding="utf-8", errors="replace", newline="") as f:
        text = f.read()
    count = text.count(old)
    if count == 0:
        return "LỖI: không tìm thấy old_text trong tệp. Hãy đọc lại tệp trước khi sửa."
    text = text.replace(old, new)
    with open(target, "w", encoding="utf-8", newline="") as f:
        f.write(text)
    return f"Đã thay {count} chỗ trong {args['path']}."


def _kill_process(proc: subprocess.Popen) -> None:
    try:
        if os.name == "nt":
            subprocess.run(
                ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
                capture_output=True,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
        else:
            proc.kill()
    except Exception:  # noqa: BLE001
        try:
            proc.kill()
        except Exception:  # noqa: BLE001
            pass


def tool_run_command(root: Path, args: dict, auto_approve: bool, confirm_fn=None,
                     stop_event: threading.Event | None = None) -> str:
    command = (args.get("command") or "").strip()
    if not command:
        return "LỖI: thiếu command"
    try:
        timeout = int(args.get("timeout_seconds") or 60)
        timeout = max(1, min(timeout, 600))
    except (TypeError, ValueError):
        timeout = 60
    if not auto_approve:
        if confirm_fn is not None:
            ok = confirm_fn(command)
        else:
            print(f"\n[Dyllo Agent] Sắp chạy lệnh: {command}")
            ok = confirm("Cho phép chạy? [y/N] ")
        if not ok:
            return "Người dùng đã từ chối chạy lệnh này. Hãy hỏi họ cách khác."
    try:
        proc = subprocess.Popen(
            command, shell=True, cwd=str(root), stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace",
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
    except OSError as e:
        return f"LỖI: {e}"
    deadline = time.time() + timeout
    stopped = False
    timed_out = False
    while True:
        try:
            stdout, stderr = proc.communicate(timeout=0.15)
            break
        except subprocess.TimeoutExpired:
            if stop_event is not None and stop_event.is_set():
                stopped = True
                _kill_process(proc)
                break
            if time.time() > deadline:
                timed_out = True
                _kill_process(proc)
                break
    if stopped or timed_out:
        try:
            proc.communicate(timeout=2)
        except Exception:  # noqa: BLE001
            pass
        if stopped:
            return "LỖI: người dùng đã dừng lệnh."
        return f"LỖI: lệnh chạy quá {timeout} giây."
    parts = []
    if stdout:
        parts.append(stdout)
    if stderr:
        parts.append("[stderr]\n" + stderr)
    out = "\n".join(parts).strip() or "(không có output)"
    if len(out) > MAX_TOOL_OUTPUT:
        out = out[:MAX_TOOL_OUTPUT] + f"\n... (đã cắt bớt, tổng {len(out)} ký tự)"
    return f"[exit code {proc.returncode}]\n{out}"


def execute_tool(root: Path, name: str, args: dict, auto_approve: bool, confirm_fn=None,
                 stop_event: threading.Event | None = None) -> str:
    try:
        if name == "list_dir":
            return tool_list_dir(root, args)
        if name == "read_file":
            return tool_read_file(root, args)
        if name == "write_file":
            return tool_write_file(root, args)
        if name == "replace_in_file":
            return tool_replace_in_file(root, args)
        if name == "run_command":
            return tool_run_command(root, args, auto_approve, confirm_fn, stop_event)
        return f"LỖI: không có công cụ tên {name}"
    except KeyError as e:
        return f"LỖI: thiếu tham số {e}"
    except ValueError as e:
        return f"LỖI: {e}"
    except Exception as e:  # noqa: BLE001
        return f"LỖI: {type(e).__name__}: {e}"


def brief_args(args: dict) -> str:
    text = json.dumps(args, ensure_ascii=False)
    return text if len(text) <= 140 else text[:140] + "..."


# --------------------------------------------------------------------------
# Vòng lặp agent
# --------------------------------------------------------------------------

class Agent:
    def __init__(self, cfg: dict, root: Path, auto_approve: bool = False,
                 max_steps: int = DEFAULT_MAX_STEPS, show_reasoning: bool = False,
                 emit=None, confirm_fn=None, on_event=None, messages: list | None = None):
        self.emit = emit or print
        self.on_event = on_event
        self.confirm_fn = confirm_fn
        self.cfg = cfg
        self.root = root
        self.auto_approve = auto_approve
        self.max_steps = max_steps
        self.show_reasoning = show_reasoning
        self.messages: list = [
            {"role": "system", "content": SYSTEM_PROMPT.format(root=str(root))}
        ]
        if messages:
            for m in messages:
                if isinstance(m, dict) and m.get("role") and m.get("role") != "system":
                    self.messages.append(m)
        self.tokens_in = 0
        self.tokens_out = 0
        self.changed_files: list[str] = []
        self.stop_event = threading.Event()

    def history(self) -> list:
        """Các tin nhắn hội thoại (bỏ phần system), dùng để lưu lại."""
        return [m for m in self.messages if m.get("role") != "system"]

    def event(self, kind: str, **data) -> None:
        if self.on_event is not None:
            try:
                self.on_event({"type": kind, **data})
            except Exception:  # noqa: BLE001
                pass

    def ask(self, text: str) -> str | None:
        self.messages.append({"role": "user", "content": text})
        final = None
        for step in range(self.max_steps):
            if self.stop_event.is_set():
                self.emit("[Dyllo Agent] Đã dừng theo yêu cầu.")
                self.event("stopped")
                return None
            try:
                resp = chat_completion(self.cfg, self.messages, TOOLS)
            except RuntimeError as e:
                self.emit(f"[Dyllo Agent] Lỗi gọi API: {e}")
                self.event("error", message=str(e))
                return None
            usage = resp.get("usage") or {}
            self.tokens_in += int(usage.get("prompt_tokens") or 0)
            self.tokens_out += int(usage.get("completion_tokens") or 0)
            self.event("usage", tokens_in=self.tokens_in, tokens_out=self.tokens_out)
            choices = resp.get("choices") or []
            if not choices:
                msg_err = "API trả về không có lựa chọn nào: " + str(resp)[:400]
                self.emit("[Dyllo Agent] " + msg_err)
                self.event("error", message=msg_err)
                return None
            msg = choices[0].get("message") or {}
            reasoning = msg.get("reasoning_content") or msg.get("reasoning")
            if reasoning:
                if self.show_reasoning:
                    self.emit(f"[suy nghĩ] {reasoning}")
                self.event("reasoning", text=str(reasoning))
            content = msg.get("content")
            if isinstance(content, list):
                content = "".join(
                    part.get("text", "") for part in content if isinstance(part, dict)
                )
            tool_calls = msg.get("tool_calls") or []
            if content and content.strip():
                self.emit(content.strip())
                final = content.strip()
                self.event("assistant", text=content.strip(), final=not tool_calls)
            if not tool_calls:
                if not content:
                    self.emit("[Dyllo Agent] Model không trả về nội dung.")
                break
            self.messages.append({
                "role": "assistant",
                "content": content or "",
                "tool_calls": tool_calls,
            })
            for tc in tool_calls:
                if self.stop_event.is_set():
                    self.emit("[Dyllo Agent] Đã dừng theo yêu cầu.")
                    self.event("stopped")
                    return final
                fn = tc.get("function") or {}
                name = fn.get("name", "")
                tc_id = tc.get("id", "") or f"call_{step}"
                raw_args = fn.get("arguments") or "{}"
                targs: dict = {}
                parse_err = None
                try:
                    parsed = json.loads(raw_args) if isinstance(raw_args, str) else raw_args
                    if isinstance(parsed, dict):
                        targs = parsed
                except json.JSONDecodeError:
                    parse_err = f"LỖI: arguments không hợp lệ: {str(raw_args)[:200]}"
                self.event("tool_start", id=tc_id, name=name, args=targs)
                duration = 0.0
                ok = False
                if parse_err:
                    result = parse_err
                else:
                    self.emit(f"  -> {name} {brief_args(targs)}")
                    started = time.time()
                    result = execute_tool(self.root, name, targs, self.auto_approve,
                                          self.confirm_fn, self.stop_event)
                    duration = time.time() - started
                    ok = not str(result).startswith("LỖI:") and "Người dùng đã từ chối" not in str(result)
                self.event("tool_end", id=tc_id, name=name, args=targs, result=result,
                           ok=ok, duration=duration)
                if ok and name in ("write_file", "replace_in_file"):
                    path = str(targs.get("path") or "")
                    if path:
                        self.changed_files.append(path)
                        self.event("file_changed", path=path, action=name)
                self.messages.append({
                    "role": "tool",
                    "tool_call_id": tc_id,
                    "content": result,
                })
        else:
            self.emit(f"[Dyllo Agent] Đã đạt giới hạn {self.max_steps} bước. Hãy nhắn tiếp để làm tiếp.")
        self.event("done")
        return final


# --------------------------------------------------------------------------
# Lệnh: setup, models, chat
# --------------------------------------------------------------------------

def cmd_setup() -> int:
    cfg = load_config()
    print("=== Cấu hình Dyllo Agent ===")
    hint = " (Enter để giữ key cũ)" if cfg["api_key"] else ""
    key = input(f"API Key{hint} (dán key roi nhan Enter): ").strip()
    if key:
        cfg["api_key"] = key
    base = input(f"Base URL [{cfg['base_url']}]: ").strip()
    if base:
        cfg["base_url"] = base.rstrip("/")
    ids: list[str] = []
    if cfg["api_key"]:
        try:
            ids = fetch_models(cfg)
            print(f"Đã kết nối {cfg['base_url']}. Có {len(ids)} model:")
            for n, mid in enumerate(ids[:60], 1):
                print(f"  {n:>3}. {mid}")
            if len(ids) > 60:
                print(f"  ... và {len(ids) - 60} model nữa")
        except RuntimeError as e:
            print("Không lấy được danh sách model:", e)
            print("Kiểm tra lại Base URL và API Key (xem mục Tài liệu trong dashboard meoai.top).")
    cur = cfg["model"] or "(chưa có)"
    model = input(f"Model [{cur}]: ").strip()
    if model:
        if model.isdigit() and ids and 1 <= int(model) <= len(ids):
            model = ids[int(model) - 1]
        cfg["model"] = model
    save_config(cfg)
    print(f"Đã lưu cấu hình vào {CONFIG_PATH}")
    print('Thử ngay:  python dyllo.py "xin chào"')
    return 0


def cmd_models() -> int:
    cfg = load_config()
    if not cfg["api_key"]:
        print("Chưa có API Key. Chạy:  python dyllo.py setup")
        return 1
    try:
        ids = fetch_models(cfg)
    except RuntimeError as e:
        print("[Dyllo Agent] Không lấy được danh sách model:", e)
        return 1
    print(f"Base URL: {cfg['base_url']} ({len(ids)} model)")
    for mid in ids:
        print(" -", mid)
    return 0


def cmd_repl(agent: Agent) -> int:
    print(f"Dyllo Agent {VERSION} | model: {agent.cfg['model']} | thư mục: {agent.root}")
    print("Gõ /help để xem lệnh, /exit để thoát.")
    while True:
        try:
            line = input("\nBạn> ").strip()
        except (EOFError, KeyboardInterrupt):
            print()
            break
        if not line:
            continue
        low = line.lower()
        if low in ("/exit", "/quit"):
            break
        if low == "/help":
            print("/clear  xoá lịch sử trò chuyện")
            print("/model [tên]  xem hoặc đổi model")
            print("/yes  bật/tắt tự chạy lệnh không hỏi")
            print("/exit  thoát")
            continue
        if low == "/clear":
            agent.messages = [agent.messages[0]]
            print("Đã xoá lịch sử trò chuyện.")
            continue
        if low.startswith("/model"):
            parts = line.split(None, 1)
            if len(parts) == 2:
                agent.cfg["model"] = parts[1].strip()
                print("Đã đổi model:", agent.cfg["model"])
            else:
                print("Model hiện tại:", agent.cfg["model"])
            continue
        if low == "/yes":
            agent.auto_approve = not agent.auto_approve
            print("Tự chạy lệnh không hỏi:", "BẬT" if agent.auto_approve else "TẮT")
            continue
        print()
        agent.ask(line)
        print(f"[token: {agent.tokens_in} vào, {agent.tokens_out} ra]")
    return 0


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except Exception:  # noqa: BLE001
            pass
    argv = list(sys.argv[1:] if argv is None else argv)
    if argv and argv[0] == "setup":
        return cmd_setup()
    if argv and argv[0] == "models":
        return cmd_models()

    parser = argparse.ArgumentParser(
        prog="dyllo",
        description="Dyllo Agent - AI agent chay tren may, dung API tuong thich OpenAI.",
        epilog="Lệnh phụ:  dyllo setup  |  dyllo models",
    )
    parser.add_argument("task", nargs="*", help="Nhiệm vụ cần làm. Bỏ trống để vào chế độ trò chuyện.")
    parser.add_argument("-C", "--dir", default=".", help="Thư mục làm việc (mặc định: thư mục hiện tại).")
    parser.add_argument("-y", "--yes", action="store_true", help="Tự chạy lệnh shell, không hỏi.")
    parser.add_argument("-m", "--model", help="Đổi model cho lần chạy này.")
    parser.add_argument("--max-steps", type=int, default=DEFAULT_MAX_STEPS, help="Số bước tối đa mỗi nhiệm vụ.")
    parser.add_argument("--show-reasoning", action="store_true", help="In phần suy nghĩ của model nếu có.")
    parser.add_argument("--version", action="version", version="Dyllo Agent " + VERSION)
    args = parser.parse_args(argv)

    cfg = load_config()
    if args.model:
        cfg["model"] = args.model.strip()
    if not cfg["api_key"]:
        print("Chưa có API Key. Chạy:  python dyllo.py setup")
        return 1
    if not cfg["model"]:
        print("Chưa chọn model. Chạy:  python dyllo.py setup")
        return 1
    root = Path(args.dir).resolve()
    if not root.is_dir():
        print("Thư mục không tồn tại:", root)
        return 1

    agent = Agent(cfg, root, auto_approve=args.yes, max_steps=args.max_steps,
                  show_reasoning=args.show_reasoning)
    task = " ".join(args.task).strip()
    if task:
        print(f"Dyllo Agent {VERSION} | model: {cfg['model']} | thư mục: {root}\n")
        final = agent.ask(task)
        print(f"\n[token: {agent.tokens_in} vào, {agent.tokens_out} ra]")
        return 0 if final is not None else 1
    return cmd_repl(agent)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        print("\nĐã dừng.")
        sys.exit(130)
