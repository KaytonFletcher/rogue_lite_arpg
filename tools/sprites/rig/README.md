# The rig

Draws the knight and the Kingdom warrior standing, walking and attacking. A 3D skeleton is posed,
looked at from the game's 3/4 camera and turned into pixel art in the style palette. PixelLab isn't
involved, so changing an animation costs nothing and never changes the character.

What it guarantees, because of how it is built:

| Rule | How |
|---|---|
| Arms and legs keep their size | Bones have fixed lengths. A pose says where a hand or foot goes, and `two_bones` finds the elbow or knee. A target out of reach is not reached. |
| Hands and joints line up | The forearm ends in the fist, and the sword starts in the fist. Neither has a position of its own. |
| The sword is one sword | One drawing routine for every angle. It lies in the plane of the screen, so it never shortens. Angles snap to ones with even pixel steps, and its thickness is corrected for slant. |
| Always the right hand | All four facings are one motion seen from four sides. Nothing is mirrored. |
| Standard cuts | Every facing shares the same key poses: over the right shoulder, down to the left hip. |
| Trails fit the blade | `smear.py` solves the pose between the drawn frames and paints where the blade went. |
| The same face in every frame | Heads are the approved PixelLab ones (`heads_*.png`), only ever moved. |

`check.py` then measures the finished frames, and exits non-zero when a rule is broken:

    python3 tools/sprites/rig/check.py

## Changing an animation

Edit `clips.py`, run the check, then build the sheets:

    python3 tools/sprites/sheet34.py tools/sprites/pixellab34 assets
    python3 tools/sprites/draw_fx.py assets

To look at every frame with the skeleton on top, build the bench (one HTML file):

    python3 tools/sprites/rig/bench.py assets bench.html [--before FOLDER_WITH_OLD_SHEETS]

Space is the character's own: `r` to its right, `f` forward, `u` up, in art pixels. Hands are given
from their shoulder, feet from the ground under the body, angles in degrees.

- **The attack** is the key poses `COIL` to `SETTLE`. A stronger wind-up is a larger `twist` and a
  hand farther back; more weight in the blow is a lower `hip` and more `lean` in `LOW`.
- **The sword's angle** on screen is one list per facing, counterclockwise from the right.
- **Walking** is `gait(...)`: stride, foot lift, share of the time a foot is planted, bob, lean, arm
  swing. The check prints the ground speed the feet match; put it in `WARRIOR_STRIDE`.
- **Frame counts and times** must match `SwingSpec` in `src/tuning.rs` and the clips in
  `src/character/animation.rs`.

## Files

| File | |
|---|---|
| `space.py` | camera, facings, two-bone solver, pixel snapping |
| `raster.py` | solid shapes to pixels: material by majority, light in ramp steps, lines between parts |
| `figure.py` | `Pose`, `Build` (bone lengths), solving and drawing a frame |
| `blade.py` | the sword |
| `cloth.py` | the cape, a net of points swung by the body |
| `characters.py` | proportions, clothes, colours and swords of each character |
| `clips.py` | the motions |
| `smear.py` | blade trails |
| `build.py` | everything rendered, for `sheet34.py` and `draw_fx.py` |
| `check.py` | the rules, measured |
| `bench.py`, `bench.html` | the viewer |

A new character is a new class in `characters.py` (build, materials, `body`, a `heads_*.png`) and an
entry in `clips.py`. The Risen could move over this way with the warrior's kit in other colours.
