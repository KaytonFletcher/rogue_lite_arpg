# Mending drawn animation

Goes over the knight's and the Kingdom warrior's approved PixelLab frames (`../pixellab34`) and
repairs what makes them flicker or fall apart in motion. The drawing stays: poses, folds, faces and
frame counts are the approved ones. This is standing, walking and the knight's dodge; attacks are in
`../blows`, which uses the same swords and bodies.

| Problem in the strips | What happens here |
|---|---|
| Blades bend, change length or shrink to a stub | The old blade is cut out, the body behind it closed up, and one straight sword drawn from the hand at the frame's angle (`sword.py`). |
| Head and trunk are drawn a little differently in every frame, so they boil | Standing and walking use one upper body, moved in whole pixels. |
| Legs, capes and arms jump from one walk frame to the next | `gait.py` draws them from their joints: bones of one length, a foot on the ground that goes back at an even pace, a cloak with a wave running down it. The knight runs, the warrior jogs. |
| Facing west the knight held his sword in his left hand | It moves to the far hand. |

    python3 tools/sprites/mend/check.py                          # the rules, measured
    tools/sprites/rebuild.sh                                     # draw everything again

New PixelLab frames go into `../pixellab34` first. If the old sword isn't cut out cleanly, that is
`without_sword` for the warrior and the boxes in `OLD` for the knight.
