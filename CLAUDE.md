# Blood and Bones (`baba_yaga`)

A top-down action RPG in Bevy (Rust) by one developer, who usually reads on a phone: keep replies
short, lead with the result, and show it (a clip or an enlarged sheet).

**Where the work is.** Everything current is on `mvp/village-and-moor`, draft PR #9 into the fork's
`main`. Its description lists what is in and what is missing; keep it true. Push there:
`git push origin HEAD:mvp/village-and-moor`. The design, rules and tracker are claude.ai artifacts,
listed in `claude/README.md` of the project "Bevy Arpg Game". The name is a stand-in (since 2027-01-01);
before that it was River Returns You, which the artifacts still say.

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
| Blood in a Risen, still wind | `src/vfx/unreturned.rs`, `flesh.wesl`; his worn kit and empty face: `tools/sprites/worn.py` |
| Blood drawn into a body until it starts to stand | `src/vfx/remains.rs`; how hard: `thirst` in `src/character/enemy/remains.rs` |
| A sword: its length, thickness and tones, at every angle | `tools/sprites/mend/sword.py`; swords put into generated frames: `rearmed.py` |
| The beast of bones | `src/character/enemy/leavings.rs`, `LEAVINGS_*` in `src/tuning.rs`, `tools/sprites/leavings.py` |
| A blow that is stopped | `ThrownOpen` in `src/combat/swing.rs`; its frames: `STOPPED` in `tools/sprites/blows/fighters` |
| Tending: kneeling, breaths, what it pays | `src/character/player/tending.rs`, `src/vfx/rest.rs`, `tools/sprites/kneel.py` |
| Which blow an enemy picks, and what he goes on into | `src/character/enemy/pack.rs`, numbers in `src/tuning.rs` |
| Day and night: the light of every hour, how long a day is | `SKY`, `DAY_SECONDS` in `src/world/day.rs` |
| What shines in the dark: eyes, blades, spells, fires | `src/vfx/lights.rs`, `src/world/map/props/life.rs` |
| The light of tending | `src/vfx/rest.rs`, `Warmth` in `src/world/map/sky.rs` (Firefly's lights are never brighter than noon) |
| Bats: hanging, diving, biting | `src/character/enemy/bat.rs`, `src/vfx/bats.rs` |
| Spells: gathering, broken casts, what they leave | `src/combat/projectile.rs`, `src/vfx/spells.rs` |
| Dying grass, grooves, prints in the ground | `src/vfx/stains.*` |
| Blood on bodies, blood on the ground (both shaders) | `src/vfx/flesh.*`, `src/vfx/stains.*` |
| Attacks of the fighters: poses, arm, smears; a new blow or fighter | `tools/sprites/blows/` and its README |
| Standing, walks, the dodge | `tools/sprites/mend/` and its README |
| The mages: robe, hood, staff, their cast | `tools/sprites/mage.py` |
| The slash of a hit by an axe | `tools/sprites/draw_impact.py` |
| The Moor | `tools/maps/moor.py` (writes it into `map_recipes.ron`, checks the room between things, draws it with `--look`) |
| Other maps | `assets/config/map_recipes.ron`, `props.ron` |

Numbers and drawings must agree. `tools/sprites/blows/check.py` says where they don't, and CI runs it
and fails if a committed sheet is not what the tools draw.

## What the owner wants to see

Learned from his reviews. Don't undo these without asking.

- Hand always on the hilt, sword in the right hand in all four directions. In every frame of every animation
  it is the same sword, in shape and size. Draw it with `sword.py` and bend nothing after that.
- Sword blows look like Drifter, which he chose of five on 2026-12-28 ("so good"): big crescents of two
  true circles, white with gray inside, the same for everyone ("no blue or orange", 2027-01-01), which go
  in shards. They lie over every character, on a layer of their own. No other mark of the hit than the victim white for a moment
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
- The dead must fit the realistic dark world. He tried a glitch look of his own idea (torn pixel rows,
  bright purple and green) and turned it down on 2026-12-30: "the colors and effects clash too much".
  So: no neon, no glitches, nothing outside the palette. Turned down before: colored outlines, veins,
  a body that waves, and on 2027-01-01 kit that rattles and a long shadow. Nor any more void than
  the black where a face should be, which he likes: no open ribs, black arms or torn wounds. "Blood only is
  best": it crawls back from the first stirring, hardly at first and harder toward the end, but never crazy, and stops the moment he starts to stand up. Blood and bone are what power is made of in this world.
- Tending is the kneel: on one knee, head bowed, the same face as ever, hands quiet. Arms held out with open
  palms looked bad to him. What is seen of it is subtle: a very faint, small glow, which is light on the knight and the body, never a
  picture of a glow, and at the end a few
  shimmering groups of 1 or 2 pixels.
- Cut for now (2027-01-01): a rising cut off the knees, and Risen hauling comrades up.
- Day turns to night and back, warm at sunrise and sunset and cool between. Nights are quite dark: away from
  fires little can be seen.
- Maps have room to fight, and every thing on them stands where it does for a reason.
- The Risen writhes, moves too big, with an arm too long, and winds up long. Before he strikes, and
  before a body stands up, all of it stops dead, the wind too: that is the warning.
- Gold means giving back, nothing else.
- All art keeps to the 81 colors of `tools/art/palette.py`.

## Not done yet

- A warrior pays experience when he is laid to rest, not when he falls, and his Risen pays nothing. His
  loot still drops when he falls. The owner hasn't said yet whether that should wait too.
- The Risen still has his generated walk and idle. The walk could be a `gait.py` cycle with a limp.
- The Bible wants a rising drone while a body stirs. The game has no sound.
- The axe, staves, shields and bare hands use an older character sheet: no 3/4 art, and the dodge
  shows a walking frame.
- A chop still hurts as wide an arc as a swipe, though its smear is narrow. The owner knows.
- The inventory says "Press ESC to unpause", which does nothing on the web (there it is I).
- How hard the Moor is for a player is unknown: the bot (`tools/playtest/hero.py`) sees every wind-up and is
  told where everyone is, in the dark too.
- Potions are drunk from the inventory, which stops the game. There is no key for it.
- How the web build runs on real phones and laptops is unmeasured. Nights cost the most: Firefly goes over the
  whole screen for every light in view, and the camp and the gate have many. In the headless browser a night
  frame takes about four times as long as a day one. By day `list_visible_lights` leaves lights out. Drawing
  each light only where it reaches needs a change in the `bevy_firefly` fork.
