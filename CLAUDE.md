# River Returns You (`baba_yaga`)

A top-down action RPG in Bevy (Rust) by one developer, who usually reads on a phone: keep replies
short, lead with the result, and show it (a clip or an enlarged sheet).

**Where the work is.** Everything current is on `mvp/village-and-moor`, draft PR #9 into the fork's
`main`. Its description lists what is in and what is missing; keep it true. Push there:
`git push origin HEAD:mvp/village-and-moor`. The design, rules and tracker are claude.ai artifacts,
listed in `claude/README.md` of the project "Bevy Arpg Game".

## The loop

`cargo` can't run in a cloud session (crates.io is blocked). CI is the compiler, the web build is the
test.

1. Change code or art. After art: `tools/sprites/rebuild.sh`.
2. `python3 tools/fmt.py` formats the changed Rust files as CI's nightly does, comments too.
3. Commit, push, `tools/playtest/ci.sh`. It prints lints with file and line. Failing tests show no
   detail, so work out which one your change could break.
4. `tools/playtest/ci.sh deploy`, `tools/playtest/setup.sh`, then film it: `tools/playtest/README.md`.
5. Look at the frames yourself before saying that it works. For blows also `frames.py`, which finds
   single frames that are wrong.

CI doesn't run shaders. After a change to a `.wesl`, run `tools/playtest/flesh.py` or `stains.py`: a
shader that a browser refuses makes the game quit when a map loads, with every check green.

When you clean up or move art code, keep the pixels of every frame and compare them after. When you
write a check, break something on purpose to see it fail.

Bevy's own source helps with shaders and rendering:
`git clone --depth 1 --branch v0.20.1 --filter=blob:none --sparse https://github.com/bevyengine/bevy`.

## Where things are

| To change | Go to |
|---|---|
| Any number that decides how a fight feels: speeds, swings, reach, dodge, knockback, hit-stop, gore | `src/tuning.rs` |
| The blows of a weapon and their order: `KNIGHT_SWORD` and the like, each a list | `src/tuning.rs` |
| Swings, what they hit, the freeze and jolt of a blow | `src/combat/swing.rs`, `impact.rs` |
| Dodge, input and keys | `src/character/player/dodge.rs`, `input.rs` |
| Which frame shows, facing | `src/character/animation.rs`, `kinematics.rs` |
| Who attacks when, circling | `src/character/enemy/pack.rs`, `warrior.rs`, `risen.rs` |
| Dust, sparks, the slash of a hit | `src/vfx/dust.rs`, `blows.rs`, `star.rs` |
| A body that stirs and stands up as a Risen | `src/character/enemy/remains.rs`, `src/vfx/remains.rs`, `tools/sprites/rise.py` |
| The infection: how bad it looks when, and the glitch itself | `src/vfx/infection.rs`, `src/vfx/flesh.wesl` |
| Blood on bodies, blood on the ground (both shaders) | `src/vfx/flesh.*`, `src/vfx/stains.*` |
| Attacks of the fighters: poses, arm, smears; a new blow or fighter | `tools/sprites/blows/` and its README |
| Standing, walks, the dodge | `tools/sprites/mend/` and its README |
| The slash of a hit by an axe | `tools/sprites/draw_impact.py` |
| Maps | `assets/config/map_recipes.ron`, `props.ron` |

Numbers and drawings must agree. `tools/sprites/blows/check.py` says where they don't, and CI runs it
and fails if a committed sheet is not what the tools draw.

## What the owner wants to see

Learned from his reviews. Don't undo these without asking.

- Hand always on the hilt, sword in the right hand in all four directions, blade of one length.
- Sword blows look like Drifter, which he chose of five on 2026-12-28 ("so good"): big crescents of two
  true circles, white with a second tone inside (river green for the knight, ember for the warrior,
  gray for the Risen), which go in shards. No other mark of the hit than the victim white for a moment
  and square bits of light. Red cuts and ribbons he liked least.
- No sword on the middle frames of a blow, only the smear. Before and after, sword and forearm in one
  line, at most a little lag, never a bent wrist; elbows that bend as elbows do.
- The knight's row is swipe, swipe back, chop. Nothing wiggles between them. The warrior chops: that
  raised sword was the warning he read best.
- Blows cross straight ahead of the fighter on the frame that hurts.
- Where there are sparks (axe) they are few and pale yellow, with a small white slash.
- Blood is a shader, never a sprite sheet, and sits on the body, never on air.
- The pace is slow for the scale of the world. The dodge makes up for it, and kicks up the ground.
- Hitboxes forgive the player.
- The healing tome looks ugly in hand: leave it out of films.
- No PixelLab generations unless he says so: he had none left. Fix pixels with code. Of what was tried,
  posing from a 3D rig was rejected as wobbly, and walks stitched from generated frames stuttered.
- The infection (2026-12-28, his idea) looks like a damaged file: rows of the sprite's own pixels slip
  out of place, other ones every frame. Bright purple and green, which belong to nothing else, only as
  sparse specks that flicker in random places, and a few that get away with a short trail, turning at
  right angles. He turned down colored outlines, veins and smears, and a body that waves instead of
  tearing before it stands up. It is
  on a body that will rise and on every Risen, always. The Risen writhes, moves too big, with an arm too
  long, and winds up for almost a second. Before he strikes, and before a body stands up, all of it
  stops dead: that is the warning.
- All other art keeps to the 81 colors of `tools/art/palette.py`.

## Not done yet

- Every warrior stands up again as a Risen after 8 s (`REMAINS_RISE_SECONDS`), and nothing the player
  can do stops it. The Bible has him hold interact on the body for that ("tending", Mechanics 3).
  Until it is in, each warrior is two fights. A Risen pays nothing the second time and stays down.
- The Risen still has his generated walk and idle. The walk could be a `gait.py` cycle with a limp.
- The Bible wants a rising drone while a body stirs. The game has no sound.
- The axe, staves, shields and bare hands use an older character sheet: no 3/4 art, and the dodge
  shows a walking frame.
- A chop still hurts as wide an arc as a swipe, though its smear is narrow. The owner knows.
- A warrior woken by a blow from his side often walks into the knight and shoves for seconds without
  swinging (seen in films, not looked into). One who has seen him first attacks as he should.
- The inventory says "Press ESC to unpause", which does nothing on the web (there it is I).
- A careful bot without healing dies about two thirds across the Moor: check the camps for difficulty.
- How the web build runs on real phones and laptops is unmeasured.
