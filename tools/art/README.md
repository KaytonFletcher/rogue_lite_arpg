# Art scripts

Most of the game's art is built by these scripts, so it stays in one style: a fixed palette, alpha
0 or 255, native resolution. They need Python 3 with `numpy`, `pillow` and `scipy`. Run them from the
repo root; running one again changes nothing until its source or its rules change.

| Script | Builds |
|---|---|
| `tools/tileset/build_ground.py` | The painted ground of each zone (village, moor, ash) in `assets/tilesets/ground`. Takes some minutes. |
| `tools/tileset/build_atlas.py` | `assets/tilesets/tile_atlas.png`: walls, wood floors, ground marks and haze. |
| `tools/art/pack_props.py` (with `critters.py`) | Houses, trees, clutter, villagers and small animals with their shadows in `assets/props`, and `assets/config/props.ron`. |
| `tools/sprites/sheet34.py tools/sprites/pixellab34 assets` | The 3/4 characters: sword knight, warrior and Risen. The knight and warrior are drawn by the skeleton in `tools/sprites/rig` (see its README); `rig/check.py` measures the result. |
| `tools/sprites/lpc_sheet.py` | The knight's older axe, staff and unarmed sheets. |
| `tools/sprites/draw_fx.py assets` | Blade smears, coins, potion, spells, and the item pictures in the palette. |
| `tools/ui/build_ui.py`, `build_font.py` | Bars, slots, icons, boards, and the pixel font. |

Shared by all of them:

- `palette.py`: the 81 style colours by ramp (`c("earth", 3)`) and one colour set per ground zone.
- `audit.py`: checks art. Palette, alpha and upscaling fail the run, and CI runs it on the built
  art; speckle, clusters and dither are only reported. `--silhouettes OUT.png` draws every frame
  as a solid shape.
- `clean.py IN.png OUT.png`: turns outside art into on-style art. It removes a flat background,
  makes alpha binary, undoes upscaling, snaps to the palette and removes speckle. Pick ramps by
  meaning (`--ramps steel,banner,ash,earth`), so colours can't leak into the wrong role.

Built PNGs are kept out of Git LFS in `.gitattributes`, because cloud sessions can't upload LFS
objects. Add a line there before committing a built PNG in a new place.
