# Sword looks

Four other ways to show the blows of the knight and the warrior, next to the crescents of `../mend`.
Nothing here is generated: the bodies are the mended ones, the rest is drawn by rule in the 81 colours.

| File | What |
|---|---|
| `poses.py` | which body each attack frame uses, the fist, the sword's angle, and whether it shows |
| `smears.py` | the smear for every attack frame, 160px cells |
| `marks.py` | what is seen where a blow lands, 96px cells |
| `sheets.py` | writes `assets/vfx/swing_*.png` and `impact_*.png`; `../sheet34.py` packs the bodies |

Angles are degrees past straight ahead, so one line describes a cut in all four directions. On the
first frame that hurts the smear's middle or the sword itself is at 0. That frame is `hit_frame` here
and `strike` in `src/combat/looks.rs`.

`../rebuild.sh` redraws everything. Columns and rows are also in `src/configuration/assets.rs` and
`LookRows` in `src/character/animation.rs`.
