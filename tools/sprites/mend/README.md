# Mending drawn animation

Goes over the knight's and the Kingdom warrior's approved PixelLab frames (`../pixellab34`) and
repairs what makes them flicker or fall apart in motion. The drawing stays: poses, folds, faces and
frame counts are the approved ones.

| Problem in the strips | What happens here |
|---|---|
| Blades bend, change length or shrink to a stub | The old blade is cut out, the body behind it closed up, and one straight sword drawn from the hand at the frame's angle (`sword.py`). |
| Head and trunk are drawn a little differently in every frame, so they boil | Standing and walking use one upper body, moved in whole pixels. |
| Legs, capes and arms jump from one walk frame to the next | `gait.py` draws them from their joints: bones of one length, a foot on the ground that goes back at an even pace, a cloak with a wave running down it. The knight runs, the warrior jogs. |
| Frames that hold one pose are three slightly different drawings | They share one, and only the sword moves on. |
| Smears that had little to do with the sword | `trail.py` draws white crescents, each the space between two circles: the outer one is the path of the sword's tip, and on the frames that hurt its middle is straight ahead of the fighter (`SWEEP`). On the quickest frames the smear is the sword, and no blade is drawn. |
| Facing west the knight held his sword in his left hand | It moves to the far hand. |

    python3 tools/sprites/mend/check.py                          # the rules, measured
    python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets
    python3 tools/sprites/draw_fx.py assets
    python3 tools/sprites/mend/wounds.py src/vfx/wounds          # where wounds are on every frame
    python3 tools/sprites/mend/bench.py assets bench.html        # look at every frame

## Changing a cut

`CUT` in `warrior.py` and `knight.py` is one line per frame: which drawn frame to use, where the
hand is and the sword's angle on screen (degrees counterclockwise from the right). The check fails
if the cut turns back on itself, the trunk wobbles, or something leaves its cell.

New PixelLab frames go into `../pixellab34` first. If the old sword isn't cut out cleanly, that is
`without_sword` for the warrior and the boxes in `OLD` for the knight.
