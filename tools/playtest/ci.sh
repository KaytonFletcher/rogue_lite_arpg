#!/bin/bash
# Waits for the checks of the pushed commit and prints what failed, file and line. CI is the compiler:
# cargo can't run in a cloud session.
#
#   tools/playtest/ci.sh            until lints and tests are done (about 5 minutes)
#   tools/playtest/ci.sh deploy     until the web build is up for setup.sh (about 15 minutes)
cd "$(dirname "$0")/../.."
repo=repos/KaytonFletcher/rogue_lite_arpg/commits/$(git rev-parse HEAD)
until=${1:-Clippy}
for _ in $(seq 100); do
    runs=$(gh api "$repo/check-runs" --jq '.check_runs[]|[.name,.status,.conclusion,.id]|@tsv' 2>/dev/null)
    if grep -q $'\tfailure\t' <<<"$runs"; then
        echo "$runs"
        for id in $(awk -F'\t' '$3=="failure"{print $4}' <<<"$runs"); do
            gh api "repos/KaytonFletcher/rogue_lite_arpg/check-runs/$id/annotations" \
                --jq '.[]|[.path,.start_line,.message]|@tsv'
        done
        exit 1
    fi
    waiting=$(grep -v "^build\|^deploy" <<<"$runs" | grep -vc $'\tcompleted\t')
    [ "$until" = deploy ] && ! grep -q "^deploy"$'\t'"completed" <<<"$runs" && waiting=1
    [ -n "$runs" ] && [ "$(wc -l <<<"$runs")" -gt 6 ] && [ "$waiting" = 0 ] && { echo "$runs"; exit; }
    sleep 15
done
echo "$runs"
echo "still waiting"
exit 2
