#!/bin/bash
# Gets everything ready to play the branch's deployed web build in a headless browser.
#
#   tools/playtest/setup.sh [PR]        (default: 9; the folder pr-N of the gh-pages branch)
#
# Run it again after every deploy to fetch the new build. Everything lands in .playtest/, which git
# ignores: the browser, the build in V/ (the game as it is) and M/ (starts on the Moor), and films.
set -e
cd "$(dirname "$0")/../.."
root=$PWD work=${PLAYTEST_DIR:-$PWD/.playtest} pr=${1:-9}
mkdir -p "$work"
python3 -c "import playwright, cv2, scipy" 2>/dev/null ||
    pip install --break-system-packages -q playwright opencv-python-headless scipy

# A copy of the browser, with the faster software renderer where the machine has one.
if [ ! -d "$work/browser" ]; then
    shell=$(ls -d /opt/pw-browsers/chromium_headless_shell-*/chrome-headless-shell-linux64 \
        ~/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64 2>/dev/null | head -1)
    [ -n "$shell" ] || { echo "no headless Chromium: run 'playwright install chromium-headless-shell'"; exit 1; }
    cp -rL "$shell" "$work/browser"
    [ -f /opt/swiftshader-llvm-fast/libvk_swiftshader.so ] &&
        cp /opt/swiftshader-llvm-fast/libvk_swiftshader.so "$work/browser/"
fi

git fetch -q --depth 1 origin "+gh-pages:refs/remotes/origin/gh-pages"
rm -rf "$work/V" "$work/pr-$pr"
git archive origin/gh-pages "pr-$pr" | tar x -C "$work"
mv "$work/pr-$pr" "$work/V"
python3 tools/playtest/arena.py M --moor
echo "build of $(git log -1 --format='%cr' origin/gh-pages) is in $work"
