# Sword blows

Every attack of the knight and the Kingdom warrior, body and smear, drawn by rule in the 81 colours round
generated bodies. One file for each fighter in `fighters/`: which body, which angles, frame by frame. The
rest is shared. No generations are needed for a new blow, nor for a new fighter who has any attack drawn.

| File | What |
|---|---|
| `fighters/*.py` | a fighter: his bodies without the sword arm, what that arm looks like, his blows |
| `kit.py` | the arm from its joints, `Fighter`, `Blow`, and who is in the game (`ROSTER`, `DRAFTS`) |
| `smears.py` | the smears of a swipe and a chop; writes `assets/vfx/swings.png` |
| `look.py` | look at all of it without the game: a sheet, a film, a grid to read places off |
| `check.py` | fails if a rule breaks, also between the art and `src/` |
| `rules.py` | reads `src/tuning.rs` and the sheet layouts for those two |

A pose is `(body, upper arm, forearm[, lag])`. Angles are degrees on screen, counterclockwise from the
right: 0 right, 90 up, 180 left, 270 down. Going west they are those going east, turned round by the kit.

A blow can also `lean` the whole body, by frame, and draw the arm `long`er than it is: the Risen does.

## Change a blow

Edit its poses, then `python3 tools/sprites/blows/check.py` and `look.py sheet`. When it is right,
`tools/sprites/rebuild.sh`. Times, reach and what hurts are in `src/tuning.rs`.

## Add a blow to a row

1. A `const` in `src/tuning.rs` and its place in the weapon's list, such as `KNIGHT_SWORD`.
2. A `Blow` at the same place in the fighter's `blows`. Start it in the pose the one before it ends in.
3. `check.py` names what no longer agrees: rows in `src/configuration/assets.rs`, and `*_SMEARS` and
   the dodge's rows in `src/character/animation.rs`.

An enemy makes only the first of his blows until he is given a `Combo`.

## Add a fighter

`fighters/risen.py` was made this way, from generated frames that nobody had cleaned.

1. Put his strips in `../pixellab34` and name them in `sheet34.py` (`BODIES`, `OUTPUTS`).
2. Pick four drawn bodies in each direction: at rest, sword up, lunge, end. Look at them with
   `look.py grid g.png WHO attack east 0 6 7`.
3. Copy `fighters/risen.py`. For each body read off the grid: boxes that hold the old arm and sword, which go;
   boxes that they hid, which are filled with cloth; the shoulder. Let the boxes that only hold sword run
   to the edge of the cell.
4. Give him poses: draw back, up, held there, the hit, two frames of rest, back to standing. The body on the
   frame that hurts is the lunge. Copy the angles of a fighter who does something like it.
5. Name him in `DRAFTS` in `kit.py`. Now `check.py` and `look.py` work on him, and the game doesn't show him.
6. Once the owner has said yes: move him to `ROSTER`, give him his row in `src/character/animation.rs`,
   `HitMark::WhiteOut` in `tuning.rs`, and run `rebuild.sh`.

## What was learned

- **Draw the arm from its joints.** Moving a drawn arm about, or a sword in a drawn hand, always came out
  bent somewhere. Two bones of one length can't.
- **Sword and forearm are one line.** A heavy sword isn't swung from the wrist. The sword may trail by
  up to 10 degrees while the arm speeds up.
- **No sword on the quick frames.** A blade and a smear on one frame never agree. The smear is the sword on
  the frame that hurts and the one or two after it.
- **A row of blows is one movement.** Each starts in the pose the last one ended in.
- **One look, one idea.** Of five the owner chose the plainest: white crescent, gray
  inside, the same for everyone (2027-01-01), shards as it goes, the victim white for a moment. Red lines and ribbons were the first to go.
- **The telegraph is the raised sword held still**, with a glint. He read the chop best of all.
- **The victim shows in front of the smear**, or the hit can't be seen.
- **The cell is bigger than you think.** What lies outside is cut off without a word: 96 px for bodies, 160
  for smears, and `check.py` measures the room.
- **Compare pixels when you move code about.** This folder was rewritten once, and every frame came out the
  same because it was compared, not looked at.
