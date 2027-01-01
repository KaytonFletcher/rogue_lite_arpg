#!/bin/bash
# Checks the drawing rules, then redraws every sheet and table the fighters need, in order. Run it after
# any change under tools/sprites and commit what it changes. Same input, same output.
set -e
cd "$(dirname "$0")/../.."
python3 -c "import numpy, scipy, PIL" 2>/dev/null ||
    pip install --break-system-packages -q numpy scipy pillow
python3 tools/sprites/mend/check.py
python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets
python3 tools/sprites/leavings.py assets/enemies/leavings.png
python3 tools/sprites/draw_fx.py assets
python3 tools/sprites/draw_impact.py assets
python3 tools/sprites/blows/check.py
python3 tools/sprites/blows/smears.py assets
python3 tools/sprites/mend/wounds.py src/vfx/wounds
python3 tools/art/audit.py assets/vfx/*.png
git status --short assets src/vfx/wounds
