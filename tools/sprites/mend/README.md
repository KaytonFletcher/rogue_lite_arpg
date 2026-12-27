# Mending drawn animation

Goes over the knight's and the Kingdom warrior's approved PixelLab frames (`../pixellab34`) and
repairs what makes them flicker or fall apart in motion. The drawing stays: poses, folds, faces and
frame counts are the approved ones.

| Problem in the strips | What happens here |
|---|---|
| Blades bend, change length or shrink to a stub | The old blade is cut out, the body behind it closed up, and one straight sword drawn from the hand at the frame's angle (`sword.py`). |
| Head and trunk are drawn a little differently in every frame, so they boil | Standing and walking use one upper body, moved in whole pixels. Legs, capes and free arms keep their own frames. |
| Frames that hold one pose are three slightly different drawings | They share one, and only the sword moves on. |
| Thin grey arcs instead of the approved smears | The warrior's four big white PixelLab swings are kept in `../pixellab34/warrior/swing.png`; `trail.py` makes the knight's in their style. For two frames the smear is the sword, and no blade is drawn. |
| Facing west the knight held his sword in his left hand | It moves to the far hand. |

    python3 tools/sprites/mend/check.py                          # the rules, measured
    python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets
    python3 tools/sprites/draw_fx.py assets
    python3 tools/sprites/mend/bench.py assets bench.html        # look at every frame

## Changing a cut

`CUT` in `warrior.py` and `knight.py` is one line per frame: which drawn frame to use, where the
hand is and the sword's angle on screen (degrees counterclockwise from the right). The check fails
if the cut turns back on itself, the trunk wobbles, or something leaves its cell.

New PixelLab frames go into `../pixellab34` first. If the old sword isn't cut out cleanly, that is
`without_sword` for the warrior and the boxes in `OLD` for the knight.
