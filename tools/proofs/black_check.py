# SPDX-License-Identifier: GPL-3.0-or-later
"""Task B1 (issue #4): a screenshot of a session shows a world, not black under the HUD.

    python tools/proofs/black_check.py <shot.png>
Prints `ok <n> % black` or `bad <n> % black`, exit 0 / 1. Bad: more than 60 % of the pixels
are black (red, green and blue under 8). A drawn track in daylight has under 1 %; the black
world of issue #4 had 98.6 % (the HUD is the rest).
"""
import sys

from PIL import Image

rgb = Image.open(sys.argv[1]).convert("RGB").tobytes()
black = sum(1 for i in range(0, len(rgb), 3) if max(rgb[i : i + 3]) < 8) / (len(rgb) / 3)
print(f"{'bad' if black > 0.6 else 'ok'} {100 * black:.1f} % black")
sys.exit(black > 0.6)
