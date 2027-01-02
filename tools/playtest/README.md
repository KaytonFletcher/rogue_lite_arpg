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

The whole Moor as a careful player plays it, everyone fought, the dead laid to rest, potions drunk, three
to four minutes of play (15 min without pictures, 2 to 3 hours with them, as nights draw slowly; start it with
`setsid nohup` and no time limit):

    python3 tools/playtest/arena.py H --moor --watched --hour 15.3
    python3 tools/playtest/hero.py H try --blind --seed 4                # does he live?
    python3 tools/playtest/hero.py H film --seed 4                       # the same kind of run, filmed

`--watched` has the game write down where everyone is (`src/playtest.rs`), so this bot can play in the dark.
`--hour` begins at an hour of the day, and `--haste 30` lets a day go by in 20 seconds.

Sword blows from all four sides, at 60 frames a second (10 min), as clips that follow the knight:

    GFPS=60 python3 tools/playtest/swings.py now                         # into .playtest/now_*
    python3 tools/playtest/frames.py now_air                             # does he blink between blows?
    python3 tools/playtest/swings_cut.py one Now now clip.mp4
    python3 tools/playtest/swings_cut.py all both.mp4 Before=old Now=now  # two builds side by side

A warrior who is cut down, stands up as a Risen and fights again (10 min):

    GFPS=60 python3 tools/playtest/rising.py rise

One scene at a time, each in its own meadow (5 min; `scenes.py -h` lists them: tending, a body rising,
every move, a clash, bats, mages):

    GFPS=30 python3 tools/playtest/scenes.py tend s_tend

Without a build, in seconds:

    python3 tools/sprites/blows/look.py sheet look.png knight            # every frame, and what it hits
    python3 tools/sprites/blows/look.py film look.mp4 knight             # the same in motion
    python3 tools/playtest/stains.py stains.png         # compiles and shows the blood shader
    python3 tools/playtest/flesh.py flesh.mp4           # the shader on bodies: blood, what soaks into them, ice

`game.py` drives the browser, `bot.py` sees and fights. Everything lands in `.playtest/`, which git
ignores.

How much work a build has with the camp at noon and at night, against an older one (5 min a build):

    cp -r .playtest/V .playtest/V_old                                    # before setup.sh fetches the new one
    python3 tools/playtest/speed.py V_old V

## Good to know

- A run draws about 3 to 5 frames a second. `GFPS=60` films at 60 for judging motion, and takes twice
  as long. Give `duel` a timeout of several minutes and run `moor` in the background.
- The bot finds warriors by matching the exact frames in `assets/enemies/warrior_34.png`. If their
  art has changed since the build, it sees no wind-ups: fetch the new build.
- Look at every single frame between two blows. What reads as a wiggle at full speed was one frame of
  the knight standing, 17 ms long, and no slow motion clip showed it. `frames.py` finds those.
- Judge a pose or an effect on `film.py sheet` at 3x, frame by frame, and motion on the clip. A bot can
  tell whether a dodge works, not whether it feels good. That is for the owner.
- `arena.py` overwrites the hub's recipe inside the wasm. If it says the recipe isn't there,
  `assets/config/map_recipes.ron` has changed its first lines.
