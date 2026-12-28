# Sword looks

The knight's string of three (there, back, chop) and the warrior's chop, for the looks Crescent and
Drifter of `src/combat/looks.rs`. Nothing here is generated: the bodies are the mended ones of `../mend`
with their sword arm taken off, the rest is drawn by rule in the 81 colours.

| File | What |
|---|---|
| `arms.py` | the bodies without an arm, the arm from shoulder, elbow and fist, and the poses of every blow |
| `smears.py` | both sorts of smear for every attack frame, 160px cells |
| `check.py` | fails if an elbow, a wrist or the string breaks a rule |
| `sheets.py` | writes `assets/vfx/swing_*.png`; `../sheet34.py` packs the bodies |

A pose is a body, the angle of the upper arm, that of the forearm, and how far the sword trails it.
Degrees go counterclockwise on screen from the right. Each blow starts in the pose the last one ended
in. On the first frame that hurts, `hit_frame` here and `strike` in `looks.rs`, the smear lies straight
ahead.

`../rebuild.sh` redraws everything. Columns and rows are also in `src/configuration/assets.rs` and
`LookRows` in `src/character/animation.rs`.
