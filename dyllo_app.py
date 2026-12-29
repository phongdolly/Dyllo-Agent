#!/usr/bin/env python3
"""Dyllo Agent - mở giao diện cửa sổ.

Chạy:  nhấp đúp Dyllo-Agent.cmd  (hoặc: pythonw dyllo_app.py)
Giao diện nằm trong dyllo_gui.py và các tệp dyllo_theme / dyllo_widgets / dyllo_cards.
"""

from __future__ import annotations

import sys

from dyllo_gui import main

if __name__ == "__main__":
    sys.exit(main())
