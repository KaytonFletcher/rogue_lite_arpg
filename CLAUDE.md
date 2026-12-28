# River Returns You (`baba_yaga`)

A top-down action RPG in Bevy (Rust) by one developer, who usually reads on a phone: keep replies
short, lead with the result, and show it (a clip or an enlarged sheet).

**Where the work is.** Everything current is on `mvp/village-and-moor`, draft PR #9 into the fork's
`main`. Its description lists what is in and what is missing; keep it true. Push there:
`git push origin HEAD:mvp/village-and-moor`. The design, rules and tracker are claude.ai artifacts,
listed in `claude/README.md` of the project "Bevy Arpg Game".

**This branch, `experiment/sword-looks` (draft PR #10), is a fork of that one** with another way to show
sword blows: the knight swipes there and back and then chops, the warrior chops, and the sword arm is
drawn from its joints. L and K go through the looks while playing: two sorts of smear (Crescent,
Drifter) and how it was Before. Push there, not to #9. The switch and timing are in
`src/combat/looks.rs`, the drawing in `tools/sprites/looks/`, the films in `tools/playtest/looks.py`
and `looks_cut.py`. Once the owner has chosen, take the rest out and bring it to #9.

## The loop

`cargo` can't run in a cloud session (crates.io is blocked). CI is the compiler, the web build is the
test.

1. Change code or art. After art: `tools/sprites/rebuild.sh`.
2. `RUSTUP_TOOLCHAIN=stable rustfmt --edition 2024 FILES`. CI's nightly also wraps comments at 100
   columns, filled greedily; the stable one doesn't, so do that by hand.
3. Commit, push, `tools/playtest/ci.sh`. It prints lints with file and line. Failing tests show no
   detail, so work out which one your change could break.
4. `tools/playtest/ci.sh deploy`, `tools/playtest/setup.sh`, then film it: `tools/playtest/README.md`.
5. Look at the frames yourself before saying that it works.

Bevy's own source helps with shaders and rendering:
`git clone --depth 1 --branch v0.20.1 --filter=blob:none --sparse https://github.com/bevyengine/bevy`.

## Where things are

| To change | Go to |
|---|---|
| Any number that decides how a fight feels: speeds, swings, reach, dodge, knockback, hit-stop, gore | `src/tuning.rs` |
| Swings, what they hit, the freeze and jolt of a blow | `src/combat/swing.rs`, `impact.rs` |
| Dodge, input and keys | `src/character/player/dodge.rs`, `input.rs` |
| Which frame shows, facing | `src/character/animation.rs`, `kinematics.rs` |
| Who attacks when, circling | `src/character/enemy/pack.rs`, `warrior.rs`, `risen.rs` |
| Dust, sparks, the slash of a hit | `src/vfx/dust.rs`, `blows.rs`, `star.rs` |
| Blood on bodies, blood on the ground (both shaders) | `src/vfx/flesh.*`, `src/vfx/stains.*` |
| Poses, cuts, walks, smears of the knight and warrior | `tools/sprites/mend/` and its README |
| The look of the hit slash | `tools/sprites/draw_impact.py` |
| Maps | `assets/config/map_recipes.ron`, `props.ron` |

Every fighter's numbers and frames must agree: `SwingSpec::frames` in `tuning.rs` and `SECONDS` in
`mend/knight.py` or `warrior.py`; `strike` and `SWEEP`. `tools/playtest/hits.py` shows whether they do.

## What the owner wants to see

Learned from his reviews. Don't undo these without asking.

- Hand always on the hilt, sword in the right hand in all four directions, blade of one length.
- Smears are big, plain white, true two-circle crescents. No silver or gold edge, no jagged inside.
  Covering the body is fine. The version that shows the sword too was chosen over smear only.
- On PR #10 he then asked for (2026-12-28): no sword on the middle frames of a blow, only the smear;
  before and after, sword and forearm in one line, at most a little lag, never a bent wrist; elbows
  that bend as elbows do; nothing that wiggles between the blows of a string; the chop third. He
  liked the chop's arm and warning best, the shapes of Crescent and Drifter, and least the red cuts.
- Blows cross straight ahead of the fighter on the frame that hurts.
- Sparks are few and pale yellow. A small white slash marks the contact.
- Blood is a shader, never a sprite sheet, and sits on the body, never on air.
- The pace is slow for the scale of the world. The dodge makes up for it, and kicks up the ground.
- Hitboxes forgive the player.
- The healing tome looks ugly in hand: leave it out of films.
- No PixelLab generations unless he says so: he had none left. Fix pixels with code. Of what was tried,
  posing from a 3D rig was rejected as wobbly, and walks stitched from generated frames stuttered.
- All art keeps to the 81 colors of `tools/art/palette.py`.

## Not done yet

- The Risen still has his generated walk and no re-timed smears; `mend/` only covers the knight and the
  warrior. His walk could be a `gait.py` cycle with a limp.
- The axe, staves, shields and bare hands use an older character sheet: no 3/4 art, and the dodge
  shows a walking frame.
- The knight's crescent hides an enemy for a moment as it is hit. Drawing enemies over it was offered,
  not decided.
- A warrior woken by a blow from his side often walks into the knight and shoves for seconds without
  swinging (seen in films, not looked into). One who has seen him first attacks as he should.
- The inventory says "Press ESC to unpause", which does nothing on the web (there it is I).
- A careful bot without healing dies about two thirds across the Moor: check the camps for difficulty.
- How the web build runs on real phones and laptops is unmeasured.
