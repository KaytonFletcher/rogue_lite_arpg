# Playtest

Plays and films the game without compiling it: a bot in a headless browser runs the web build that CI
deployed. This is how a cloud session sees its own changes.

    tools/playtest/ci.sh deploy                         # push first; waits for the web build (15 min)
    tools/playtest/setup.sh                             # fetch it (again after every deploy)
    python3 tools/playtest/arena.py three "(20,11) (14,6) (20,15)"      # a meadow with 3 warriors
    python3 tools/playtest/play.py duel three run1 --seconds 12          # fight there, dodging
    python3 tools/playtest/play.py moor run2                             # the whole Moor, 15 min
    python3 tools/playtest/film.py sheet look.png run1 40 42 44 46       # look at frames, enlarged
    python3 tools/playtest/film.py cut clip.mp4 run1:40-300 run1:90-110x5 # a clip, then slow motion

One sword look of `src/combat/looks.rs`, from all four sides, at 60 frames a second (10 min each):

    tools/playtest/setup.sh 10
    GFPS=60 python3 tools/playtest/looks.py 1 f1                          # Drifter, into .playtest/f1_*
    python3 tools/playtest/looks_cut.py one Drifter f1 drifter.mp4
    python3 tools/playtest/looks_cut.py all all.mp4 Crescent=f0 Drifter=f1

Without a build, in seconds:

    python3 tools/playtest/hits.py .                    # do blows hurt where the smear is?
    python3 tools/playtest/stains.py stains.png         # compiles and shows the blood shader

`game.py` drives the browser, `bot.py` sees and fights. Everything lands in `.playtest/`, which git
ignores.

## Good to know

- A run draws about 3 to 5 frames a second. `GFPS=60` films at 60 for judging motion, and takes twice
  as long. Give `duel` a timeout of several minutes and run `moor` in the background.
- The bot finds warriors by matching the exact frames in `assets/enemies/warrior_34.png`. If their
  art has changed since the build, it sees no wind-ups: fetch the new build.
- Judge a pose or an effect on `film.py sheet` at 3x, frame by frame, and motion on the clip. A bot can
  tell whether a dodge works, not whether it feels good. That is for the owner.
- `arena.py` overwrites the hub's recipe inside the wasm. If it says the recipe isn't there,
  `assets/config/map_recipes.ron` has changed its first lines.
