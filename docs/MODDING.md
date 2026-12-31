# Modding and content packs

OpenSGolf is built to be modded the way OpenTTD is: the engine holds the rules, and everything a player sees or reads comes
from **packs** that are loaded in order. This document is the design and the record of what is done. Status markers:
**done**, **in progress**, **planned**.

## 1. Packs

A pack is a folder (or a `.zip` of that folder) with a `pack.toml` at its root:

```toml
[pack]
id = "my-desert-courses"          # unique, lower case, letters, digits and dashes
name = "Desert Courses"
version = "1.2.0"                 # semantic version
kind = "mod"                      # base | mod | translation | scenario
api = 4                           # the mod API it was made for (section 12; 1 when left out)
authors = ["Your Name"]
license = "CC-BY-SA-4.0"          # SPDX identifier
description = "Adds two desert properties and a cactus garden."
requires = ["original >= 1.0"]   # other packs this one needs (`original`: the built-in base set)
conflicts = []
```

Kinds:

| Kind | What it is | How many are loaded |
|------|------------|---------------------|
| `base` | A complete set of art, sounds, music, text and data the game can run on. | exactly one |
| `mod` | Adds or overrides data, art, sounds or text. | any number, in the player's order |
| `translation` | Text in one language (`lang/<code>.txt`). | the player's language |
| `scenario` | A course, a starting property, goals and settings. | chosen when a game starts |

Two base sets are planned:

* **`original`**: built into the engine. It reads the art, sounds, music, videos and text of the player's own installed copy
  of SimGolf at runtime and never copies them anywhere. This is the 1:1 game.
* **`opensgolf-free`**: the free base set (GPL-2.0-or-later), with art, sounds and text made for OpenSGolf, so the game runs
  without the original files. It starts as simple placeholder art and is meant to grow through contributions, like OpenGFX
  did for OpenTTD. **done** (first version): see section 10.

Where packs live (**done**): `packs/` in the save folder (`~/.local/share/opensgolf/packs` on Linux,
`~/Library/Application Support/OpenSGolf/packs` on macOS, `%APPDATA%\OpenSGolf\packs` on Windows, or `$OPENSGOLF_SAVE_DIR/packs`),
plus `packs/` next to the program. Each pack is a folder, or a `.zip` with `pack.toml` at its root or in its one top
folder. The browser version keeps the packs the player adds on the start page (*Optional: content packs*) in the browser's
storage. A pack whose id was already found earlier (the save folder is searched first) is listed as a duplicate and not
loaded.

Status: `original` and `opensgolf-free` are built in (crates/sg-core/src/packs.rs, `ORIGINAL` and `FREE`). A `base` pack is
chosen in Preferences > Content or for one run with `--base ID`; it is a layer over the player's game folder, and since a
base set's files stand in for missing ones (folders included, section 2) the game folder may be missing altogether. With no
base set chosen and no original files in the game folder, the game uses `opensgolf-free` and says so. `translation` packs
are loaded last, one at a time, and their `lang/` text is laid over the string table (section 4). `scenario` packs are
chosen when a game starts (section 5).

## 2. Load order and overrides

The base set loads first, then mods in the order the player chooses in **Preferences > Content**, then the translation.
Later packs win. Every pack can:

* **Override files** (**done**): any file under `gfx/`, `sfx/`, `music/`, `video/`, `text/` or `fonts/` replaces the game
  folder's file with the same relative path (case insensitive), e.g. `gfx/Interface/BuildPanel.png` replaces
  `Interface/BuildPanel.pcx` and `sfx/Sounds/Applause.ogg` replaces `Sounds/Applause.wav`. PNG, WebP, PCX, TGA, BMP and FLC
  are accepted for art; WAV and OGG for sound; `text/` takes the game folder's text and character files (TXT, DTA, CHR, GLF, PRO,
  SVE) and `fonts/` its TrueType fonts. A pack's file that the game folder does not have is added to it: folder listings show
  it (stories, characters, heads and textures are found by listing folders), so a base set can stand in for a whole game
  folder.
* **Change data** (**done** for six files, section 3): `data/*.toml` files are merged entry by entry (an entry with the same
  `id` replaces fields of the earlier one; `remove = true` deletes it).
* **Change text** (**done**, section 4): `lang/<code>.txt` lines replace strings with the same key (the player's language,
  then English).

The player's choices (which packs are on, the mods' order, the base set and the translation) are saved under `"content"` in
`settings.json` in the save folder as soon as they are made on the Content screen, and **take effect the next time the game
starts**: the packs are mounted once, before any art, sound or data is read, so a game in progress never changes under the
player. A mod that was never switched on is off: new packs start switched off and go to the end of the order.

**Profiles** (**done**; crates/simgolf/src/content_profiles.rs): *Save profile...* on the Content screen keeps the
current choices (base set, mods with their order and switches, translation) under a name, under `"content_profiles"` in
`settings.json`; *Profiles...* lists them, and *Load* makes a profile's choices the saved ones (from the next start, as
every change there). Packs a profile names that are not installed are left out, and the screen says which.

**Saved games record their packs** (**done**): a save keeps the packs loaded when it was saved, in load order with their
versions and kinds, in its own versioned field (`"packs": {"version": 1, "packs": [{"id": "original", "version": "1.0.0",
"kind": "base"}, ...]}`). Loading a save from *Load Previous Game* while other packs (or other versions) are loaded asks
first (a pack that only brings worlds is only asked about when the save's own world is not on): *switch to the save's packs* (the choices are set to exactly that set, other mods switched off, and the desktop
game starts again and loads the save; on Android and in a browser the player restarts or reloads and loads it again),
*load it with the packs in use*, or *do not load it*. When a pack of the save is not installed, switching is not offered.
Saves made before the record existed load without the question. (Saves loaded by `--load-game`, Play a Championship and
the world map are not asked about.)

Problems never stop the game. A pack with a bad `pack.toml`, a missing or switched off requirement, a requirement loaded
after it, a version that does not match, or a conflict with a loaded pack is not loaded, and the Content screen shows why
(packs that need it are then not loaded either). A data entry with a bad value is left out with a warning on the pack's
row; the rest of the pack loads.

The HD graphics mode (docs/HD.md) is the first override layer: an enabled pack's file wins over the HD upscale of the file it
replaces (which is then loaded the classic way, or at the pack's resolution for a high-resolution pack, section 11);
everything else of HD is unchanged. The order is: enabled pack file > HD pack upscale > original. It stays a local thing that is never
shared, because it is made from the original art.

How it works: every read of a game file goes through `sg_core::fsutil::read_file`, which asks `sg_core::vfs` first, and
`fsutil::exists`, `is_dir` and `list_dir` add the folders and files the packs make inside the game folder. With no packs
enabled nothing is mounted and the reads are exactly what they were.

## 3. Data files

Each file is a list of tables with an `id`. The engine's built-in values are the `original` base set's data;
`sgtool dump-data DIR` writes them out as `DIR/data/*.toml`, with the meaning of every field at the top of each file (the
text comes from the code, crates/sg-core/src/data.rs). The reference is in section 9.

| File | Contents | Status |
|------|----------|--------|
| `data/terrain.toml` | tile types: name, paint and clearing cost, home-site view, bounce, roll, hazard (lie), walking cost, blend class, scenery group, shape flags | **done** (art set and panel slot planned) |
| `data/buildings.toml` | buildings: name, footprint, price | **done** (unlock hole, upgrade levels, effects planned) |
| `data/amenities.toml` | paths, benches, flower beds, ball washers, landmarks, willows, TV towers and booths, bridges: name, footprint, price | **done** (effects, strip art planned) |
| `data/staff.toml` | employee kinds: name, wage, experienced wage | **done** (task, speed, art planned) |
| `data/properties.toml` | the sixteen properties: place, course name, bonus, map position, theme, coast, relief | **done** (emblem planned) |
| `data/economy.toml` | starting money (normal and sandbox), offer slot prices, firing cost, hole maintenance, debt interest, rank thresholds | **done** (fee formula planned) |
| `data/visitors.toml` | the *More visitors* extra's touring pros and celebrities (names, looks, skills, remarks) and how often they come, what they wait for and what they bring | **done** |
| `data/golfers.toml` | name lists, traits, skill ranges, VIP visitors | planned |
| `data/tournaments.toml` | SGA events, purses, entry rules, rival pros | planned |

## 4. Text and translations

All text the engine shows has a key. `lang/en.txt` is plain UTF-8, one string per line, in the OpenTTD style:

```
STR_TIP_COST               :Cost: {COST}
STR_MSG_FIRST_GREENS_FEE   :{GOLFER} has just paid you your first greens fee of {FEE} simoleans!  Golfers pay ...
```

Parameters in braces are filled by the engine. A missing key falls back to English, then to the key itself. The English
file is built into the program (`sg_core::lang`); a translation or a pack's `lang/<code>.txt` is laid over it with
`sg_core::lang::load_overlay`, later overlays winning. The player's language is the `language` setting in `settings.json`
(default `en`, a `Language:` line in Preferences once a translation is installed). docs/TRANSLATING.md has the file
format, the parameters and how to try a translation out.

Packs carry text too (**done**, crates/sg-core/src/packs.rs `load` and `apply`): after the player's language is applied,
every loaded pack's text is laid over the table in load order (the base set, the mods in the player's order, then the
translation):

* a `base` or `mod` pack: its `lang/en.txt` (the English of its own new keys, or its changed English text), then its
  `lang/<code>.txt` for the player's language;
* the chosen `translation` pack: its `lang/<code>.txt` for the player's language; when it has none, its first (usually
  only) file, and the game switches to that language for the run. So a translation pack works by choosing it on the
  Content screen, whatever the `language` setting says.

Later packs win over earlier ones; a key a pack does not have keeps the text it had. A pack can carry keys the engine does
not use yet (for a newer version); they are kept and do nothing.

The `original` base set takes text from the player's copy where the copy has it (the Interface, story and character files).
Text that only exists inside the original program is kept in this repository's `lang/en.txt`, word for word, so the game
reads like the original; that text remains Electronic Arts'. The free base set will carry its own rewritten text so it can
be shared without any of EA's material. Translations are made in the open (planned: Weblate).

## 5. Scenarios and courses

**done** (crates/sg-core/src/scenario.rs, crates/simgolf/src/scenario_ui.rs). A scenario pack (`kind = "scenario"`) holds
`scenario.toml`: the property (or a theme), the money, the difficulty, optionally a saved game to start from (its land,
holes, buildings and date), the texts to show, and the goals. With a scenario pack installed, **Start New Game** first asks
for a normal game (the original's way on) or a scenario (in a build with multiplayer, under *Single player*). The example scenario (`packs/example-scenario-desert-challenge` in the repository; packages no longer carry it) does
not count: with only it, Start New Game goes straight on as in the original (the example still opens in the course editor's *Load scenario*
and starts with `--scenario example-scenario-desert-challenge`). A scenario's goals are checked at each month start; a goal with
`by_year` is missed when that year ends without it. A message says when a goal is reached or missed; when every goal is
reached the scenario is won (`win_text`), when one is missed it is lost (`lose_text`), and either way the game goes on.
**Information > Scenario Goals** lists the goals and how they stand. The goals are saved with the game. A scenario's own
`scripts/` run with the game it starts (section 6).

**Export as scenario**: the Save dialog's *Export as scenario pack* button (or Tab) writes the game as a scenario pack into
the save folder's `packs` (`<id>/pack.toml`, `scenario.toml` and `course.sgs`, the whole game), named after the name
typed. Its scenario starts from the saved game with the game's cash and difficulty and keeps the goals of the scenario it
was played from; add `[[goal]]` tables to make it a challenge. The example is `packs/example-scenario-desert-challenge`.

**The course editor** (**done**; crates/simgolf/src/editor.rs, docs/PLAYING.md "Course editor") makes scenario packs
without writing any TOML: *Course editor...* on the title menu starts it on a property and course size of your choice.
Build the course with the game's tools (free of charge, with no golfers and the calendar stopped), import a heightmap
(sg_core::heightmap: a grey PNG resampled to the map's corners, black sea level, optional water and smoothing; samples in
`tools/heightmaps`), set the tracts owned at the start and those for sale, and fill in the editor box: name, author,
description, welcome, win and lose texts, starting cash, difficulty, sandbox, and up to five goals of the kinds above,
each with an optional deadline. *Save scenario* writes `<id>/pack.toml` (the name, author and description, licence
CC-BY-SA-4.0, version 1.0.0), `scenario.toml` (with `course = "course.sgs"`, `start_money` and the goals) and `course.sgs`
(the course as built, holes included, with the scenario's cash and difficulty) into the save folder's `packs`. *Load
scenario...* takes any scenario pack back into the editor; saving it again without changes writes the same bytes, so a
scenario under version control only changes where you changed it.

To share a scenario made in the editor: zip its folder (`<id>/` with the three files; edit `version`, `license` or
`authors` in pack.toml if you like) and give it to others to put in their packs folder, or submit it to the community
index at github.com/crspytopgn/opensgolf-content with a pull request (section 7: a free licence, no material from the
original game; the course.sgs holds only your course and the game's numbers). Players then find it under Preferences >
Content > *Find more...*.

```toml
[scenario]
name = "Desert Challenge"            # none: the pack's name
description = "Build nine holes near Phoenix on a tight budget."
property = "phoenix"                 # a properties.toml id (section 9); none: the first property of `theme`, else monterey
theme = "desert"                     # parkland | desert | tropical | links (must match `property` when both are given)
start_money = 60000                  # none: the normal start (the starting funds less the property's price)
difficulty = "moderate"              # easy | moderate | difficult | impossible; none: the player picks it
sandbox = false
course = "course.sgs"                # a saved game in the pack to start from (System Functions > Save writes them)
intro = "Welcome to the desert!"     # shown when the game starts
win_text = "The investors are delighted!"
lose_text = "The investors have lost patience."

[[goal]]
id = "nine-holes"                    # for scripts (complete_goal); none: goal-1, goal-2, ...
text = "Open 9 holes by the end of 2002"
holes = 9                            # every condition given must hold at once:
# cash = 150000                      #   at least this much cash
# fun = 30                           #   a fun rating of at least this
# skill = 12.5                       #   a skill rating of at least this (as the status bar shows it)
# members = 20                       #   at least this many members
# rank = "country-club"              #   municipal | daily-fee | country-club | championship (by number of holes)
by_year = 2002                       # must be met by the end of this year (the game starts in 2001); none: any time
```

A wrong value (an unknown property, a goal without a condition, an unknown field) shows on the Start New Game screen and
the scenario cannot be started. A scenario's `requires` must be loaded (they are switched on on the Content screen).

## 6. Scripts

**done** (crates/sg-core/src/script.rs, the game side in crates/simgolf/src/scenario_ui.rs). Game scripts, like OpenTTD's
GameScripts, in [Rhai](https://rhai.rs) (pure Rust, sandboxed, works in the browser): every `scripts/*.rhai` of the
enabled packs (and of the scenario a game was started from) is compiled when a game starts or is loaded, in load order,
files by name. A file defines the hooks it wants (section 12 has more, for a pack's own objects, tools and panels):

| Hook | When |
|------|------|
| `on_start()` | a new game starts (after the scenario's goals are set) |
| `on_month()` | each month start (the game's year has eight months, March to October) |
| `on_year_end()` | each year end (instead of `on_month` that tick) |
| `on_hole_finished(golfer, hole, strokes)` | a golfer holes out; `golfer` is a map: `name`, `hole`, `strokes`, `member`, `pro` |
| `on_building_placed(kind, x, y)` | the player places a building; `kind` is its id (`snack-bar`, section 9), `x`, `y` the tile |

Inside a hook `this` is the pack's own state, a map that is saved with the game (`this.aces = (this.aces ?? 0) + 1`).

What a script can call:

| Function | Gives or does |
|----------|---------------|
| `year()`, `month()` | the date (2001.., 3..10) |
| `cash()`, `fun_rating()`, `skill_rating()`, `members()` | the status bar's figures (`skill_rating()` as shown, e.g. 12.5) |
| `rank()`, `rank_name()` | the course's rank (0 Municipal .. 3 Championship) and its name |
| `difficulty()`, `sandbox()`, `course_name()` | 0 Easy .. 3 Impossible; a sandbox game; the course's name |
| `hole_count()`, `holes()`, `hole_par(n)` | the open holes: an array of maps (`number`, `par`, `yards`) |
| `golfers()` | the golfers on the course (maps as for `on_hole_finished`) |
| `show_message(text)` | a message in the ticker (one at a time, in order) |
| `add_money(amount, reason)` | pays (or, negative, charges) the club, booked as Other income; at most 10,000,000 a call |
| `set_goal(id, text)` | adds a goal (or changes its text) to Information > Scenario Goals |
| `complete_goal(id)`, `fail_goal(id)` | settles one of the pack's goals, or a goal of the scenario the pack is |
| `random(n)` | a number from 0 to n - 1, from the pack's own generator (saved with the game; the game's own random numbers are never touched, so a loaded game goes on the same way) |
| `print(text)`, `debug(value)` | a line in the terminal (`script <pack>: ...`) |

Scripts are sandboxed: Rhai has no file, network or clock access here, `eval` is off, and each hook call is limited (200,000
operations, call depth 32, strings of 16 KB, arrays and maps of 10,000 items). An error (a syntax error, a run-time error, a
limit reached) never stops the game: what that call asked for is dropped, a toast says which pack failed, the terminal shows
the message (`script <pack>: <file>: <hook>: <error>`) and the Content screen shows it on the pack's row. A pack whose
scripts fail ten times is stopped for the session. The example is `packs/example-script-bonus` (a hole-in-one bonus).

## 7. Content service

**done** (crates/sg-core/src/index.rs, the game side in crates/simgolf/src/content.rs and net.rs). An index file
(`index.json`, docs/CONTENT_INDEX.md) lists packs with id, name, version, kind, licence, download address, size and SHA-256
checksum. **Preferences > Content > Find more...** reads the index at the address in `settings.json`
(`"content_index_url"`; by default the community index at github.com/crspytopgn/opensgolf-content), lists the packs the player does not have (or
has in an older version), and downloads the one picked into the save folder's `packs` as `<id>.zip` after checking its
size, checksum, and that its pack.toml has the index's id and version. An older .zip of the pack there is replaced. New
packs are off until switched on, and take effect at the next start.

On the desktop, `https://` addresses are fetched by a small HTTPS client in Rust (ureq with rustls) behind the default
cargo feature `net` (`--no-default-features` leaves it out); in the browser, by the page's `fetch()` (web/opensgolf.js; the
server must allow CORS) and the pack is kept with the packs added on the start page. A `file://` address or a plain path
works everywhere, which is also how to try an index locally. Anyone can submit a pack with a pull request to the index;
packs must have a free licence and must not contain material from the original game.

## 8. Progress

| Step | Status |
|------|--------|
| Licence (GPL-2.0-or-later) and name | done |
| Text keys and `lang/en.txt` (original English text kept) | done: about 1,600 keys, translations by setting or `--lang` (docs/TRANSLATING.md) |
| Pack loader, load order, file overrides (folders and .zip, desktop and browser) | done |
| PNG or WebP for PCX/TGA/BMP art, OGG for WAV sound | done |
| Data files for terrain, buildings, amenities, staff, properties, economy | done |
| `sgtool dump-data` (the built-in tables as a template) | done |
| Example mod (`packs/example-cheap-fairways`) | done |
| Preferences > Content screen | done |
| Data files for golfers and tournaments; the planned fields of section 3 | planned |
| Overrides for the intro videos (sgplay does not read packs yet) | planned |
| Free base set `opensgolf-free`: drawn art, synthesised sounds, own text, OFL fonts (section 10) | done (first version) |
| `text/` and `fonts/` override folders; pack files listed in the game folder | done |
| `--base ID`; falling back to the free set without original files; browser *Play with the free graphics* | done |
| Headless play test on the free set in CI (`tools/freeset_playtest.sh`) | done |
| Free set: hand-made art replacing the drawn pieces, music, more stories | planned |
| Packs' `lang/` text (mods and translation packs) | done |
| Scenario packs, Start New Game choice, goals report, Export as scenario (`packs/example-scenario-desert-challenge`) | done |
| Course editor: scenarios made in the game, heightmap import (`tools/heightmaps`) | done |
| Rhai scripts (`packs/example-script-bonus`) | done |
| Content index and in-game downloader (Preferences > Content > Find more) | done; a public index is not set up yet |
| New object types, tools, panels and map views from packs (section 12, `packs/example-neighbourhood`) | done |
| Remove and update notes on the Content screen; Reload in Information > Mods | done |

## 9. Reference for pack makers

The repository's `packs/example-cheap-fairways/` is a complete small mod to start from. To try a pack, put its folder (or a
.zip of it) in one of the packs folders of section 1, start the game, switch it on in System Functions > Preferences >
Content packs, and start the game again. The terminal shows which packs loaded and every problem found
(`content pack ...: ...`).

### pack.toml

One `[pack]` table; unknown keys are an error.

| Field | Required | Meaning |
|-------|----------|---------|
| `id` | yes | Unique id: lower case letters, digits and dashes (at most 64). `original` is taken by the built-in base set. |
| `name` | yes | The name the Content screen shows. |
| `version` | yes | Numbers separated by dots, e.g. `1.2.0` (`1.2` is the same as `1.2.0`; a `-beta` or `+build` suffix is ignored when versions are compared). |
| `kind` | yes | `base`, `mod`, `translation` or `scenario` (section 1). |
| `authors` | no | List of names. |
| `license` | no | An SPDX identifier, e.g. `CC-BY-SA-4.0`, `CC0-1.0`, `GPL-2.0-or-later`. |
| `description` | no | One or two sentences; shown when the pack is picked on the Content screen. |
| `requires` | no | Packs that must be loaded before this one, each `"id"` or `"id OP VERSION[, OP VERSION]"` with OP one of `>=`, `>`, `<=`, `<`, `=`, `!=`, `^` (same first number, at least this version) or `~` (same first two numbers, at least this version). `original >= 1.0` is the built-in base set. |
| `conflicts` | no | Packs this one cannot be loaded with, in the same form. The check goes both ways. |
| `world` | no | The id of the property this pack adds: its art, sound and text then count only on a course there (*World packs* below; `api = 4`). |
| `scale` | no | `1` (the default), `2` or `4`: the pack's pictures and sprite sheets are that many times the original's size (section 11). |

### Files of a pack

```
my-pack/
  pack.toml
  data/terrain.toml             merged over the tables (section 3; the six files of the table above)
  gfx/Interface/BuildPanel.png  replaces Interface/BuildPanel.pcx of the game folder
  gfx/Data/Textures/...         terrain textures (BMP or TGA in the game; PNG accepted)
  gfx/Flics/...                 sprites and animations: FLC, or a PNG sheet (section 11)
  sfx/Sounds/Applause.ogg       replaces Sounds/Applause.wav
  music/Sounds/...              music lives under Sounds/ in the game folder too
  text/Themes/Standard/...      stories (TXT), characters (CHR, GLF), golfer lists (DTA), terrain descriptions
  text/Themes/Standard/pronames.dta  new names for the pro golfers (below; OpenSGolf 0.9.15 or later, api = 3)
  fonts/manu3_.TTF              the game's fonts (KLEPTO__.TTF for titles, manu3_.TTF for most text)
  video/Flics/...               the intro videos (planned: not read yet)
  lang/en.txt, lang/de.txt      text over the string table (section 4)
  scripts/*.rhai                game scripts (section 6)
  data/objects.toml             new object types, tools, panels and map views (section 12)
  world/icon.png, emblem.png    a world pack's picture on its property's card and its course emblem (World packs)
  world/challenge.toml, medals.png    a world pack's challenge and its medals (World packs)
  world/course.sgs              a world pack's ready-made course (World packs)
  world/tour.toml               a world pack's stop on the World Tour (World packs)
  title/base.png, lit.png, ...  a title screen of your own (below)
  scenario.toml, course.sgs     a scenario pack's scenario and the saved game it starts from (section 5)
  README.md                     anything else is ignored
```

The path under `gfx/`, `sfx/`, `music/`, `video/`, `text/` and `fonts/` is the path in the game folder, matched without
regard to case. The folders take these types: `gfx/` PNG, WebP, PCX, TGA, BMP, FLC; `sfx/` and `music/` WAV, OGG; `video/` BIK,
FLC; `text/` TXT, DTA, CHR, GLF, PRO, SVE; `fonts/` TTF. A file of
another type is ignored. A PNG replaces the PCX, TGA or BMP of the same name and an OGG the WAV of the same name; a file
with the original's own name and type wins over a replacement of another type in the same pack.

A title screen of your own goes in `title/` at the top of the pack, 800 x 600 pictures (PNG or WebP) with soft edges:
`base.png` is the whole screen with the buttons unlit, `lit.png` the buttons lit and the rest clear, `name.png` your
name, drawn over the logo, and `logo.png` the logo for players on the free graphics. The logo itself comes from the
player's own copy of the game, so never put it in the pack. The labels and buttons stay where the original has them.
The pictures may be larger in the same proportions (1600 x 1200 looks sharper on today's screens). So may a world pack's
`world/icon`, `world/emblem` and `world/medals`, and any of them may be PNG or WebP.

What to know about replacement art and sound:

* PNG: 8 bits per channel, not interlaced (greyscale, RGB, palette, with or without alpha). Keep the original's size:
  the game cuts many pictures into parts at fixed places. Where the original uses magenta (255, 0, 255) as transparent,
  so does the replacement; PNG alpha works too.
* WebP: anywhere a PNG goes under `gfx/` (pictures, terrain textures, sprite sheets and their masks and variants, in any
  pack, also one with `scale` above 1), a still WebP of the same name may go instead: `gfx/Data/Textures/Parkland/grass.webp`
  for `Data/Textures/Parkland/grass.bmp`. Lossy or lossless, with or without alpha. Lossy WebP at quality 90 to 95 makes a
  texture pack several times smaller to download. Use lossless WebP for pictures with magenta transparency and for
  palette art (the customise-golfer sheets, `Bodies/`, `Heads/`): lossy compression shifts colours slightly, so magenta
  edges and palette colours would come out wrong. When a pack has a PNG and a WebP of the same name, the PNG is used.
  Object art (`art = "art/house.webp"`, section 12) may be WebP too. WebP needs OpenSGolf 0.9.7 or newer: older versions
  ignore the `.webp` files and draw what is under them.
* Pictures the game reads as palette art (the customise-golfer sheets) take their palette from the PNG's first 256
  colours in the order they appear; more colours are mapped to the nearest of those. Palette files (`*.pcx` the sprites
  are recoloured with) must stay PCX.
* Sprites and animations (`.flc`) are replaced by FLC files or by PNG sprite sheets (section 11).
* Bigger, sharper art than the original's: a high-resolution pack (`scale = 2` or `4`, section 11).
* OGG Vorbis, mono or stereo, any sample rate; WAV 8 or 16 bit PCM. The game converts both to 44.1 kHz stereo.

### Golfer faces

A pack can add faces to Customise Golfer's face picker: each file `gfx/Heads/M_<name>.pcx` (men) or `F_<name>.pcx`
(women) is one more face after the game's own. It is a 140 x 420 PCX (8-bit palette or 24-bit) of three 140 x 140 pictures, one
under the other: happy, neutral, upset, with pure magenta (255, 0, 255) where it is see-through. The type must be
PCX here: the game lists the folder by it.

* Saved games keep a face by its place in the picker, and the files are listed by name. Start the name with a `z`
  (`M_zCyclops.pcx`) so that your face comes after the original's and nobody's golfers change faces.
* A golfer whose face is gone (the pack switched off) is drawn without a head until the pack is on again.

A face may have more expressions. They are up to three more files of the same size and layout in `gfx/Heads/Expressions/`, named after the face:

| File | Top | Middle | Bottom |
|------|-----|--------|--------|
| `Heads/M_zGuest.pcx` (the face itself) | ecstatic | neutral | rage |
| `Heads/Expressions/M_zGuest_2.pcx` | excited | unimpressed | grumpy |
| `Heads/Expressions/M_zGuest_3.pcx` | content | bored | exhausted |
| `Heads/Expressions/M_zGuest_4.pcx` | furious | queasy | nauseous |

Any of the three may be left out: the face then shows its happy, neutral or upset picture instead. The game picks the
picture by the golfer's newest thought, mood and needs: ecstatic, excited or content after something good, by their mood;
grumpy, furious or in a rage after something bad; bored by a dull shot or a wait; exhausted when they need a bench; queasy,
then nauseous when hungry or thirsty for long; unimpressed when their mood is low, else neutral. Play is the same
whatever the face. Versions before 0.9.28 use only the face itself, so the pack works there too and needs no `api` line.

### Pro golfer names

`text/Themes/Standard/pronames.dta` (or `text/Themes/<theme>/pronames.dta` for one theme) renames the professional
golfers of the tournament fields and the touring pros without touching `progolfers.dta`: each pro keeps the looks and
skills of the table in use (the player's own or the free set's), so tournaments, multiplayer and saved games play exactly
as before. The file has a `[men]` and a `[women]` list, one name per line, strongest first, and `*` starts a comment:

```
* My pro names
[men]
Strongest Man
Second Man
[women]
Strongest Woman
```

Each sex's pros are ranked by the sum of their skills and take the list's names in that order; pros past the end of a list
keep their own names, and names are cut at 40 characters. Pros added by a theme's `*.pro` files keep theirs. Packs that
use it need `api = 3` (older games would ignore the file, and refuse the pack instead). A saved game keeps the names its
golfers already had.

### Data files

Every file is TOML. Entries are tables in an array named after the file (`[[terrain]]`, `[[building]]`, `[[amenity]]`,
`[[staff]]`, `[[property]]`, `[[visitor]]`); `economy.toml` is one `[economy]` table and `visitors.toml` has one `[visits]`
table besides its entries. Each entry names its `id`; the fields given replace
the ones of the entry with that id (from the base set or an earlier pack), the others stay. `remove = true` deletes the
entry. A new id makes a new entry.

Rules the engine applies:

* **Money is the game's money as shown**: a fairway costs `300`. The engine counts in hundreds, so every amount must be a
  multiple of 100.
* The slot fields (`tile`, `kind`, `index`) of the built-in entries are fixed: a pack cannot move an entry to another slot.
* The engine has one slot for each built-in id. Removing a built-in entry keeps its built-in values in the game (with a
  warning); a new id is kept but not used yet (with a warning). Both are for packs to come (new terrain, new buildings).
* A wrong value (out of range, wrong type, unknown field) leaves that entry as it was and puts a warning on the pack's row.

#### terrain.toml

| Field | Unit | Meaning |
|-------|------|---------|
| `id`, `tile` | | Built-in ids by tile: 0 `tee`, 1 `green`, 2 `fairway`, 3 `firm-fairway`, 4 `rough`, 5 `deep-rough`, 6 `mounds`, 7 `sand-trap`, 8 `waste-bunker`, 9 `pot-bunker`, 10 `ravine`, 11 `brush`, 12 `rocks`, 13 `tree`, 14 `pine-tree`, 15 `palm-tree`, 16 `elm-tree`, 17 `water`, 18 `wetlands`, 19 `marsh`, 20 `out-of-bounds`, 21 `home-site`, 22 `building`; paint-only ids with a price and nothing else: 23 `water-middle`, 24 `water-deep`, 25 `water-shallow-desert`, 26 `tricky-green`, 27 `sand-bunker`. |
| `name` | text | The exe's name of the type (tract descriptions say "acres of rough, ..."). |
| `cost` | money | Painting one tile (the Build Course panel's figure). |
| `clear_cost` | money | Clearing one tile of it before something is painted or built over it (at most 25500 for tiles 0..22). |
| `view` | points | What one such tile next to a home site adds to the lot's view (with the lie as a factor). |
| `bounce`, `roll` | 0..15 | How a ball bounces and rolls on it (the tooltip's meters). |
| `hazard` | -1..8 | The lie: how hard a shot from it is; -1 is the green (the tooltip's face). |
| `walk` | | Walking cost for golfers and staff (also the tile's draw layer). |
| `class` | | Blend class: tiles of one class blend at their borders (0 tee, 1 green, 2 fairway, 4 rough, 7 sand, 8 waste, 13 trees, 17 water, 18 out of bounds). |
| `group` | | Scenery group: which trees, rocks or grasses are drawn on it. |
| `flags` | bits | Shape: 1 level table, 2 flat at the lowest corner, 4 flat at the highest, 8 height 0; 0x100.. scenery bits. |

```toml
[[terrain]]
id = "fairway"
cost = 100          # was 300

[[terrain]]
id = "rough"
roll = 1            # balls stop sooner in the rough
```

#### buildings.toml and amenities.toml

| Field | Unit | Meaning |
|-------|------|---------|
| `id`, `kind` | | buildings.toml: 5 `home-site`, 6 `putting-green`, 7 `snack-bar`, 8 `pro-shop`, 9 `swim-club`, 10 `driving-range`, 11 `cart-garage`, 12 `marina`, 13 `resort-hotel`, 14 `airstrip`, 15 `clubhouse`. amenities.toml: 0 `pathway`, 1 `benches`, 2 `flower-bed`, 3 `ball-washer`, 4 `landmark`, 16 `willow-tree`, 17 `tv-tower`, 18 `tv-booth`, 19 `scenic-bridge`. |
| `name` | text | The name the panels and messages use. |
| `footprint` | tiles | Edge of the square footprint, 1..8. |
| `price` | money | Price (a building's upgrade costs price x (level + 2) / 2; a home site's price is what preparing the lot costs). |

```toml
[[building]]
id = "snack-bar"
price = 10000
```

#### staff.toml

| Field | Unit | Meaning |
|-------|------|---------|
| `id`, `kind` | | 0 `club-pro`, 1 `ranger`, 2 `groundskeeper`, 3 `soda-vendor`. |
| `name` | text | The kind's name (the hire buttons of the people list). |
| `wage`, `wage_experienced` | money | Wage per pay interval (every 1024 / (difficulty + 2) ticks, with a chance that grows with the course's rank); the hire panel shows it "per week". |

#### properties.toml

| Field | Unit | Meaning |
|-------|------|---------|
| `id`, `index` | | 0 `monterey`, 1 `san-diego`, 2 `rocky-mtns`, 3 `las-vegas`, 4 `phoenix`, 5 `hawaii`, 6 `oahu`, 7 `nova-scotia`, 8 `northeast`, 9 `carolina`, 10 `ireland`, 11 `scotland`, 12 `wales`, 13 `spain`, 14 `florida`, 15 `jamaica` (0..9 on the world map's left arc, 10..15 on the right). |
| `name`, `course`, `bonus` | text | The place, the course's own name and the bonus, as the world map and the messages show them. |
| `map_x`, `map_y` | pixels | The marker on the world map art. |
| `theme` | | `parkland`, `desert`, `tropical` or `links`: the art, sounds and land of the property. |
| `coast` | | `inland` (the owned land is a square), `coast` (the sea runs along one side) or `island` (water all round); also changes the acreage of the offer. |
| `relief` | | `gentle`, `rolling` or `hilly`: how the land is generated. |

The offer of the world map deals the properties to slots by theme (the four dearest slots get four different themes, the
cheapest a Parkland one), so a pack that changes themes changes the deal too.

#### economy.toml

| Field | Unit | Built in | Meaning |
|-------|------|----------|---------|
| `start_funds` | money | 100000 | What a normal game starts with, before the property's price is taken off. |
| `sandbox_funds` | money | 1000000 | What a sandbox game starts with. |
| `offer_prices` | money x 16 | 50000 .. 1000000 | The price of each offer slot of the world map, cheapest first. |
| `firing_cost` | money | 2500 | Firing an employee. |
| `hole_maintenance` | money | 100 | Maintenance of each active hole, charged with the wages. |
| `debt_interest_percent` | percent | 2 | Interest on debt at each month start (whole hundreds, rounded toward zero). |
| `rank_holes` | holes x 3 | [6, 10, 18] | Holes for Daily Fee, Country Club and Championship; fewer than the first is Municipal. |
| `staff_limit` | employees | 20 | The most employees a club may have (the original's 20). At most 100. |
| `staff_limit_high` | employees | 40 | The limit with the *Higher staff limits* extra (docs/PLAYING.md, OpenSGolf extras). At most 100. |
| `staff_limit_most` | employees | 100 | The limit with *Higher staff limits* at its top step. At most 100. |
| `hardcore_staff_limit` | employees | 12 | The limit under the *Hardcore economy* extra (*Higher staff limits* wins over it). |
| `hardcore_wage_percent` | percent | 150 | Wages under Hardcore, in percent of the normal wage. |
| `hardcore_maintenance_percent` | percent | 200 | Hole maintenance under Hardcore. |
| `hardcore_land_percent` | percent | 150 | Prices of properties (world map) and tracts under Hardcore. |
| `hardcore_interest_percent` | percent | 5 | Interest on debt at each month start under Hardcore (instead of `debt_interest_percent`). |
| `hardcore_fee_cap` | money | 600 | The most a golfer pays for one hole under Hardcore. |
| `hardcore_mood_penalty` | mood steps | 1 | What every bad moment costs a golfer's mood on top under Hardcore (0..10). |

The `staff_limit` and `hardcore_*` fields only matter for the port's optional extras, which are off unless the player
turns them on; a pack may leave them out (the built-in values are used).

```toml
[economy]
start_funds = 200000
debt_interest_percent = 5
```

The *Weather that matters* extra (docs/PLAYING.md) reads its own sub-table, `[economy.weather]`; any field may be left out
(its built-in value): `rain_drag` (12), `snow_drag` (30), `heat_drag` (-6): a rolling ball's extra drag on tee, fairway
and green, per mille of its speed each game tick, at full wetness, snow and heat (negative: it runs on; -30..200);
`lush_bounce_percent` (70): how high a ball bounces on the soft ground the day after rain; `rain_turnout_percent` (90),
`snow_turnout_percent` (75), `heat_turnout_percent` (85, at midday): the share of the time new golfers keep coming;
`rain_mood_percent` (30), `snow_mood_percent` (50), `heat_mood_percent` (25): golfers in a hundred teeing off in it who
start a point less happy; `snow_lover_percent` (15): who start a point happier in the snow; `heat_thirst_percent` (75):
how often hunger and thirst grow in a heat wave, in percent of the usual interval (25..400); `heat_percent` (45): heat-wave
days in a hundred desert summer days; `storm_percent` (40): thunderstorm days in a hundred heavy-rain days; `storm_ticks`
(240): how long a storm holds play, in game ticks; `storm_spend` (100, money): what each golfer sheltering spends.

```toml
[economy.weather]
rain_drag = 20
storm_percent = 0
#### visitors.toml

The visitors of the *More visitors* extra (docs/PLAYING.md, OpenSGolf extras; off unless the player ticks it). A new id
adds a visitor: packs can bring their own touring pros and celebrities. They wear the game's own bodies, heads and outfit
colours (no new art is needed or read). Text fields take the pack's own text, or a text key (`STR_...`) the pack's
`lang/*.txt` gives in each language.

`[[visitor]]`:

| Field | Unit | Default | Meaning |
|-------|------|---------|---------|
| `id` | | | The built-in ones: the touring pros `rena-vasquell`, `hugo-brandvold`, `sami-varkonyi`, `lottie-pembrook`, `matteo-kringel`, `ines-marlowe`; the celebrities `brock-stellan`, `marisol-vane`, `arlo-pennington`, `gus-mallory`, `della-starling`, `ziggy-marchetti`, `prudence-oakes`, `felix-nightly`. |
| `kind` | | | `touring-pro` or `celebrity`. |
| `name`, `job` | text | | The name, and the profession the golfer card shows (a celebrity's title in the ticker: "TV Chef Arlo Pennington"). |
| `female`, `married` | true/false | false | |
| `age` | years | 30 | 18..99; the card shows the nearest of the game's age bands (20, 30, 45, 50, 65, 75, 95, plus a year or two). |
| `body`, `head` | | 0 | The body (0..3 of the gender's four) and the stock head (0..18). |
| `skin`, `hair`, `shirt`, `pants`, `hat` | | 0 | Outfit colours: skin 0..3, hair 0..5 (women), the others 0..9 (the swap palettes of Bodies/). |
| `class` | bits | 7 | Skill class: 1 Length, 2 Accuracy, 4 Imagination (1..7). |
| `skills` | 0..10 x 10 | [] | Special skills, Power Hitter .. Luck, in tens of percent (the skills card). A touring pro also always has the draw, fade and backspin shots. |
| `weight` | | 1 | How often this one comes against the others of its kind (0: never). |
| `remarks` | text list | [] | What is said of the course at the end of the round, the unhappiest first, spread over the moods (at most nine); none: the kind's own lines. |

`[visits]` (a month is 1024 game ticks; the rating is the one the VIPs go by: the fun rating on Easy and Normal, the skill
rating in hundredths on Hard and Impossible):

| Field | Default | Meaning |
|-------|---------|---------|
| `pro_chance`, `celebrity_chance` | 10, 5 | Percent of new pairs that bring one, once the course is ready. |
| `pro_holes`, `celebrity_holes` | 9, 6 | Holes open before they come. |
| `pro_rating`, `celebrity_rating` | 400, 250 | The club rating before they come. |
| `pro_gap`, `celebrity_gap` | 2048, 4096 | Game ticks at least between two visits of the kind. |
| `pro_fee_percent`, `celebrity_fee_percent` | 200, 150 | Their green fee, in percent of what an ordinary golfer in their mood would pay. |
| `pro_quick` | true | Touring pros play quickly. |
| `celebrity_crowd` | 6 | Golfers a celebrity draws to the clubhouse beyond the usual arrivals (0..8). |

```toml
[visits]
celebrity_chance = 10

[[visitor]]
id = "dana-fairway"
kind = "celebrity"
name = "Dana Fairway"
job = "Weather Presenter"
female = true
age = 40
head = 5
shirt = 3
remarks = ["Grey skies all round.", "Bright spells.", "Sunshine all day!"]

[[visitor]]
id = "gus-mallory"
weight = 0          # the built-in footballer stays away
```

#### Course size and the economy

The course size (docs/PLAYING.md, "Course size") is the player's choice for a new game, not a data file setting: a pack
cannot change the map's size. The money in `economy.toml` and `properties.toml` is the Original size's, and the engine scales
it for a larger map with edge n (50 on the original's): `start_funds`, `sandbox_funds` and `offer_prices` are multiplied by
n/50 (truncated), a slot's acres by n^2/2500 (rounded), and a tract's price is rolled per tile as on the original's map, so
it grows with the tract's area. A scenario plays at the Original size unless its course is a saved game of another size.
For engine developers: the size is `sg_core::mapsize::n()` (set by `mapsize::set` when a game starts or loads; tests use
`mapsize::scoped`), and the per-tile arrays of `land::Land` and `course::Course` are n x n with (n + 1) x (n + 1) corners.

#### World packs

A pack can bring a new place to build: a property of its own, with its own art, that leaves every other course as it was.
When a pack adds one, the world map of Start New Game (and of F6) gets a button below the globe. It turns the globe to its
other side, where the new properties have the same cards, prices and pins as the original sixteen (a click on the globe
turns it too). There is room for sixteen.

pack.toml names the property, and data/properties.toml adds it:

```toml
[pack]
id = "maple-valley"
name = "Maple Valley"
version = "1.0.0"
kind = "mod"
api = 4
world = "maple-valley"            # the id of the property below
```

```toml
[[property]]
id = "maple-valley"
index = 30                        # 16 to 31, yours for good: saved games know the property by it
name = "Maple Valley"             # the card's first line
course = "Old Mill"               # the course's own name
bonus = "Free Pagoda"             # the card's second line; make it true with the keys below
map_x = 350                       # the pin, on the globe's other side (Europe and Africa to Australia), in the pixels of
map_y = 230                       #   the original's 800 x 600 world map (tools/world_map/pin.py works it out)
theme = "parkland"                # the rules, sounds and file names the place is built on
coast = "inland"
relief = "rolling"
rain = 25                         # optional: percent of days with rain
snow = 20                         # optional: percent of years with snow in early March (0: no morning frost and no autumn colours either)
landmarks = ["pagoda", "barn"]    # optional: these stand near the clubhouse from the start
building = "snack-bar"            # optional: a building beside the clubhouse from the start
scattered = ["stonehenge"]        # optional: 8 less the difficulty of these strewn over the land, taking turns, some with a path and benches round them
shore = ["lighthouse"]            # optional, with coast = "coast": two of these by the sea
spots = 16                        # optional: this many spots of the world's own scenery lie about (needs scenery)
good_times = true                 # optional: one golfer of every pair arrives in a better mood
scenery = true                    # optional: the pack draws its own scenic spots (below)
ponds = 3                         # optional: at least this many ponds, whatever the lie of the land (on the original's map; a larger one gets more, by its area)
wetlands = 2                      # optional: the same for wetlands (a world may draw them as something else, such as a lava field)
molten = true                     # optional: orange ground is molten rock, which glows after dark (Enhanced graphics)
frozen = true                     # optional: winter never ends: lakes of ice, snow instead of rain, no seasons' colours (Enhanced graphics)
airless = true                    # optional: no air: a black sky with stars by day too, no wind, clouds, rain or haze, and no ducks or butterflies (Enhanced graphics)
bare_peaks = true                 # optional: no snow on a Giant map's mountains, only bare rock ("Rock and snow on high ground")
foggy = true                      # optional: fog lies over it most dry mornings and evenings (Enhanced graphics, Time of day)
americas = true                   # optional: it lies in the Americas: the globe turns there while its card is pointed at, with the pin on that side
facilities = true                 # optional: the golf academy and the mini golf can be built there; the pack draws them (see below)

[property.land]                   # optional: what the land is made of, by terrain id; what is left out stays the theme's
streaks = ["tree", "rocks"]       # the long streaks over the whole map, each in turn
creek = "waste-bunker"            # the creek's bed: "water", or dry ground
banks = ["rocks", "brush"]        # patches beside the creek
low = "palm-tree"                 # the patches on low ground
high = "rocks"                    # and on high ground
```

* With `world` set, everything under `gfx/`, `sfx/`, `music/`, `text/` and `fonts/` and the pack's `lang/` files count only
  while a course on that property is open. Name the files as the theme's own are named. `lang/en.txt` is the place to rename
  what you redraw (`STR_LANDMARK_BARN`, `STR_TILE_PALM_TREE`, ...).
* `scenery = true`: scenic spots, which golfers admire, show `Flics/Scenic/World_Scenery` (the world's special sight: on rough,
  rocks and half of the other ground) and `Flics/Scenic/World_Plant` (a plant of the place) in place of the original's roses
  and grasses. Four views, one frame, about 60 pixels wide, each with its `Shadow`. Name them in `lang/en.txt`:
  `STR_THOUGHT_FEATURE_WORLD_SCENERY` and `STR_THOUGHT_FEATURE_WORLD_PLANT`.
* `Interface/ParkLandTerrainButtons.png` and `Interface/parklands layout.png` (or the other themes') are the buttons of the
  terrain and building panels.
* `world/icon.png` is the round picture in the card's ring (46 x 46, clear outside the circle; the game makes the dark one
  of a property you cannot afford). `world/emblem.png` is the course's emblem on the badge, in messages and in the list of
  saved games (80 x 80). Without them the theme's picture and no emblem show.
* `world/challenge.toml` gives the property a goal, with a medal for the year it is reached in. A page shows it when a new
  game starts there, Information > *World Challenge* opens it again with how far the course is, and the best medal won
  hangs on the property's card. A sandbox game, or one that used cheats, wins none.

  ```toml
  [challenge]
  name = "The Midnight Open"
  goal = "Host an SGA tournament on at least nine holes, and have your own pro win it."
  brief = "Said on the page when the game starts."
  win = "Said when the medal is won."
  gold = 5      # the last year on the property for gold, then for silver; any later year is bronze
  silver = 8

  [needs]       # all of them at the same moment
  holes = 9
  won = 1

  [difficult]   # optional, as are [easy] and [impossible]: what that difficulty asks instead (the above is Moderate's)
  goal = "Host an SGA tournament on at least twelve holes, and have your own pro win it."
  needs = { holes = 12, won = 1 }
  ```

  `[needs]` takes `holes`, `par`, `yards`, `longest` (one hole's yards), `par5s`, `good_par5s`,
  `very_good_par5s`, `outstanding_par5s` (by Hole Stats' word for their fun, or better), `downhill`,
  `carries` (holes across water, wetlands, a stream or rocks), `top_holes` (Top 100 holes), `fun`, `skill`, `members`, `profit`
  (since the club came there), `flowers`, `trees` (garden trees), `landmarks` (different ones), `homes`, `celebrities` (homes
  sold to them), `held` and `won` (tournaments) and `buildings = ["marina"]`. The page names them with the `STR_MEDAL_NEED_*`
  texts, which the pack's own `lang/en.txt` may reword. A difficulty's own part may give a `brief` too. The best medal is the
  one that scores most, as in the original's Top 10: bronze 1, silver 2, gold 3, times 1 on Easy up to 4 on Impossible.
* `world/medals.png` is the challenge's medals (450 x 252): gold, silver and bronze side by side, 150 x 210 each, and in the
  row below the same three at 30 x 42.
* `world/course.sgs` is a finished course on the property, to play straight away. Buying the property for a new game then
  asks: the ready-made course, or the empty land. The course comes with its holes, buildings, staff and acres at the card's
  price; the rest of the game (people, cash, difficulty, extras) is the player's own new game. Such a game wins no medal of
  the property's challenge. Play a Championship lists the course too, after the player's own. The file is an ordinary saved
  game made on that property, at the original's map size, with its holes open and outside a tournament.
  Those of OpenSGolf's own worlds were made by a script: it routes nine holes on the land the game draws, has
  the game build them, plays two years on the best few, puts sand or water in the way on holes their golfers find too easy, plays them again and
  keeps the course its golfers like best, without the people and packs
  a player's own save holds (a save with people in it works as well).
* Sound: `sfx/Sounds/GolfAmbience122.ogg` is the background loop during play (about -30 LUFS), `sfx/Sounds/Effects/Moose 2.ogg`
  and `Seriama Amazon.ogg` the calls of the elk and the crane, `music/Sounds/Buy3Short.ogg` the tune of "We're off to ...!"
  and of a story's happy ending, `Buy1Short.ogg` and `Buy4Short.ogg` a story's chapters (about -14 LUFS). Tunes under
  `music/Sounds/Music/Misc_Music/` (any names) are the M key's there, instead of the game's. Those are a Parkland world's names;
  another theme's are its own (`Music/Desert_Music/`, `World/Bagpipe.ogg`, ...).
* Landmarks: `sundial`, `barn`, `cannon`, `stonehenge`, `water-mill`, `rock-face`, `statue`, `lighthouse`, `buddha`,
  `windmill`, `historic-statue`, `easter-island`, `pagoda`, `hatteras`, `oriental-house`, `tarpit`. Buildings:
  `putting-green`, `snack-bar`, `pro-shop`, `swim-club`, `driving-range`, `cart-garage`, `marina`, `resort-hotel`, `airstrip`.
* `facilities = true` offers two buildings of the port's own after the original's, the mini golf from the 13th hole and the
  golf academy from the 14th (docs/PLAYING.md, "Golf academy and mini golf"). The pack draws them, in `gfx/Flics/Bldgs/World/`:
  `academyL1`, `academyL2` (upgraded), `minigolfL1` and `minigolfL2`, each as a sheet and its `.json` with four views, a
  `Shadow` and, if anything is lit at night, a `.glow.png`; `NAME_base` is the flat ground under it and `NAME_anim` what moves
  on it (one row a view). A lot is 3 x 3 tiles, 4 x 4 upgraded, with the sheet's anchor at its middle. In the first view the
  academy's practice mats lie along the lot's lower right side, where the golfers stand; the mini golf's holes are at the
  middle of each side. `gfx/Interface/world layout.png` (150 x 400) is their pictures on the Buildings panel, 75 x 100 each: the mini
  golf on the left, the academy on the right, and downwards the grey one, the grey upgraded one, the colour one and the colour
  upgraded one.
* `[[property.event]]` adds a world event, something that happens now and then on that property's courses only: see below.
* A game saved there opens without the pack too, as an ordinary course of the theme, and gets its art back with the pack.
* A world pack whose only data file is a properties.toml that adds a property does not close multiplayer.
* Numbers 16 to 29 are kept for OpenSGolf's own worlds; take 30 or 31 for yours, and tell us if you publish one.

**Several worlds in one pack.** A pack may bring many worlds: each is a folder `worlds/<property id>/` in it, laid out as a
world pack of its own (`data/properties.toml`, `gfx/`, `lang/`, `world/` and so on; a pack.toml there is not read). The pack's
own pack.toml then has no `world`, and what lies at its top (`gfx/`, `music/`, `lang/`, ...) counts on every course. In a
.zip, `same-files.txt` may list files that are the same as another one instead of holding them again: a line for each, its
name, a tab and the name of the file it is the same as. A picture that is another one in other colours may be a recipe there,
which crates/sg-core/src/recolour.rs describes.

#### World events

An eruption, a stampede, a parade: any number up to 16 on a property, each an entry after the property's own lines.

```toml
[[property.event]]
id = "moose-parade"
name = "Moose Parade"
start = "The moose are coming down the fairway!"   # the ticker, as it starts
end = "The moose have gone home."                  # optional
say = ["That moose has a better hat than I do."]   # optional: up to 8 things golfers say of it
good = true               # it lifts the mood (false: lowers it) of `moved` in a hundred of those who see it
moved = 60
months = [8, 10]          # the months it may start in, 3 (March) to 10 (October)
chance = 60               # in how many years of a hundred it comes
ticks = 900               # how long at least (a month has 1024 ticks); it goes on until its creatures have left
turnout = 100             # how many in a hundred of the usual golfers still come meanwhile
hold = 0                  # ticks all play waits at its start
takings = 100             # money from each golfer on the course; `bill` is what clearing up costs (both in hundreds)
tint = [150, 32, 8]       # the course's light, and how much of it (0 to 100)
tint_strength = 20
shake = 2.0               # the ground shakes, by so many pixels
sound = "Events/Moose.wav"    # under sfx/Sounds, at the start and then every `sound_every` ticks
sound_every = 110

[[property.event.herd]]   # creatures that cross the course from edge to edge, round water and buildings
sprite = "Events/Moose"   # gfx/Flics/Events/Moose.png and .json, MooseShadow.png and .json; or a sprite the game has
count = 9                 # in a line, `gap` tiles apart; `lines` lines, each a way of its own; `spread` tiles to the sides
lines = 2
gap = 1.5
spread = 0.9
speed = 22                # 1024 a tile, a tick
anim = 2                  # ticks a frame
stride = 1                # frames on each time: 2 or more makes a run of a walk with many frames
# delay = 60 (ticks), follows = true (takes the way of the herd before it), through = true (straight on, as a ghost does),
# startles = false (golfers don't wait for it), scale = 1.0, lift = 0.0 (pixels over the ground)

[[property.event.flight]] # the same in the sky: sprite, count, height (pixels), speed, anim, gap, delay, scale

[[property.event.fall]]   # things that fall all over the course; the sheet's views are different things
sprite = "Events/Leaves"
amount = 8.0              # at a time on a hundred tiles
height = 200              # pixels
speed = 2.0               # pixels a tick; below 0: it rises; 0: it stays there for one run of its frames (a firework)
drift = [1.0, -0.5]       # tiles it is carried on its way
sway = 18.0
anim = 2
rest = 50                 # ticks it lies on the ground
# lands = "Events/Splash" (plays once where it lands), sound = "Events/Thud.wav" (as it does), scale = 1.0

[[property.event.stand]]  # stands at a landmark (its id) or at the "clubhouse" while the event lasts
sprite = "Events/Smoke"
at = "windmill"
lift = 90.0
```

Herds keep off water, buildings and landmarks, draw together where the way is narrow, and fade in and out at its ends, among
trees where there are some. On larger courses they cross a part of the land only, so an event lasts about as long on
every size; when a herd makes it last longer than `ticks`, the sound's `sound_every` is stretched by as much.

At most one event comes a year, never during a tournament; a course's first year always has one. Players can turn them off on
the Extras box's Sandbox page, and the Cheats box starts one at once. A sprite under `Events/` replaces nothing of the
original, so its .json must give its layout. A sheet has 4 or 8 views, the first one facing the lower left. To look at one:
`SG_EVENT=moose-parade,200` starts it as if 200 ticks ago, and `SG_EVENT_SEED` picks other ways across the course.

Test hooks: `--property maple-valley` starts a game there (`SG_SLOT=n`, 0 to 15, with the acres and price of that place in the
deal), `--screen property` with `SG_CLICK=396,500` shows the globe's other
side, and `SG_LAND=maple-valley` with `--load-game FILE` opens a finished course as if it stood there.

**Its people.** `world/golfers.toml` gives the property regulars, up to six men and six women, and one star pro. They join
when a new game starts there and stay in its saved games, which open without the pack. Regulars turn up more often than
others; with a file `world/stories/<id>.txt` (a title line that starts with a space, then four scenes: an opening line and
three replies that start with a space, best first) one has a story of their own. The star challenges the player's pro once
nine holes are open and the second year has begun, returns for another match, and plays in every tournament.

```toml
[[golfer]]
id = "hana"                 # also the picture, world/heads/hana.png or .webp: 140 x 420 or up to 4 times
                            # that, three faces: happy, neutral, upset; clear or magenta round them
name = "Hana Mori"          # name and job: 15 letters at most
job = "Tea Master"
female = true
age = 42                    # also: married, traits (0..31), class (1 Length + 2 Accuracy + 4 Imagination)
body = 1                    # 0..3; skin 0..3, hair 0..5, shirt, pants and hat 0..9
bio = "..."
[golfer.sayings]            # signature, good, easy, hard, very-hard, bad, worse, close-call, tree, water, scenic, ugly,
good = "..."                # animal, wait, thirsty, drink, hungry, food, tired, bench

[rival]                     # the same keys, and:
skills = [5, 5, 4, 5, 4, 4, 3, 4, 5, 4]   # the ten skills, 0..10
challenge = "PLAYER, ..."   # PLAYER is the player's pro
again = "..."               # the next challenge while unbeaten
rematch = "..."             # and once beaten
wins = "..."
loses = "..."
```

**Its celebrities.** `world/celebrities.toml` gives the property up to four celebrities of its own, who buy vacation homes there
beside the game's: every second visitor to a home site is one of them until each has a home, and they ask of it what the others ask. They join when a
new game starts there and stay in its saved games; without the pack one of the game's own figures stands in for them.

```toml
[[celebrity]]
name = "Sir Digby Sands"
title = "explorer"          # "International explorer Sir Digby Sands has purchased a vacation home ..."
figure = "Explorer_M"       # gfx/Flics/Celebs/Explorer_M_SQ, _Walk and _Char (.png, .json, and the same with Shadow)
sound = "Celebs/Explorer.wav"   # heard with the signature action: sfx/Sounds/Celebs/Explorer.ogg (or .wav)
kind = 7                    # who stands in, as in celebrities.dta: 0 action star ... 10 athlete; and that figure's
skin = 0                    # skin 0..3, hair, shirt and pants 0..9
```

`_SQ` is the figure standing (25 to 27 pixels tall without a hat, as the original's), `_Walk` one stride (16 frames cross half a tile, so each foot goes back 25 world units while it stands, or it slides) and `_Char` the signature action, which starts and
ends as `_SQ` starts. Each has 8 views and shows a frame every 87 ms. To see them: `--edit "y:X,Y"` sells a home at once.

**Its stop on the World Tour.** With a star (`[rival]` above), a course (`world/course.sgs`) and `world/tour.toml` a world is on
the World Tour of the title screen, which shows once two worlds are: a saved pro plays the stars in turn, each on their own
course, and wins the trophy by beating them all.

```toml
stop = 1                    # the place on the route, 1 to 16; two at one stop follow in the order of their properties
welcome = "..."             # before the first match; PLAYER is the player's pro
again = "..."               # before another try
wins = "..."                # the star's words when they win
loses = "..."               # and when they are beaten
```

The page counts the stops there are, so a second pack can carry the tour on: Far-Flung Fairways has 1 to 10, and a further pack
goes on from 11. A trophy already won stays won when more stars come.

The star keeps their own strengths, but how much skill they bring is the stop's: 20 points at the first and 2, 3, 4 or 5 more at
each further one, by difficulty (the original's famous golfers climb by 5). The stake is the stop times §2,000 a hole.

### For engine developers

The loaders and their tests are in crates/sg-core/src: `packs.rs` (pack.toml, discovery, load order, loading), `vfs.rs`
(the override layers), `zip.rs`, `data.rs` (the schemas, merging, the tables the engine reads through `data::get()` and its
accessors), with the game side in crates/simgolf/src/content.rs (start up, settings, the Content screen). A table the engine
reads moves into `data.rs` by giving it an entry type, a built-in conversion in `Tables::builtin`, a slot in `Data`, and a
test that the merged defaults equal the built-in table (`merged_defaults_equal_the_builtin_tables`).

## 10. The free base set (`opensgolf-free`)

**Done (second version).** The trees, scenic plants, buildings and golfers are sprite sheets rendered offline from models made
in code (tools/freeset_art: a tree grower, a building kit per theme, a posed golfer, rendered through the game's camera), and
the sounds, voices and music are synthesised and composed in code; these files (packs/opensgolf-free/art, about 12 MB, see
its CREDITS.md) are built into the game by crates/sg-core/src/freeset/baked.rs. Buildings get a frame of their own size (a
"frame" text in the sheet) so they are drawn at the world's scale. Everything else is drawn, synthesised and written by the
engine itself (crates/sg-core/src/freeset/) when a file is read: written out it is about 5,500 files and 82 MB, too much to commit, and drawing a
file takes milliseconds. `sgtool freeset DIR` writes it all as a pack folder; packs/opensgolf-free/ in the repository holds
its pack.toml and README and is where hand-made replacements go (a folder or zip with the id `opensgolf-free` is loaded over
the drawn files).

* Every file has the name, size and layout the engine expects of the original's: picture sizes and the boxes of the pieces the
  engine cuts from each sheet, sprite frame sizes, views, frames per view and anchors, sound lengths. Those numbers are in
  `freeset/manifest.txt`, measured from an installed copy by `tools/freeset_layout.py`; nothing else is taken from the
  original (no pixels, palettes, samples or text).
* Pictures are PNG under the original's names (the engine takes a PNG for a PCX, TGA or BMP), except what the engine lists by
  type or reads as palette art: terrain textures are BMP, heads, bodies and palettes PCX.
* Sprites use one palette that keeps the engine's slots: golfer clothes, skin, hat and hair ramps (recoloured by the swap
  palettes in Bodies/), 255 the transparent key; shadow sprites use the shadow ramp.
* Sounds: synthesised effects, voices as vowel babble, jingles as short tunes; no music (the game plays nothing where a file
  is missing).
* Text: own stories, characters, famous golfers, celebrities, terrain descriptions, credits and high scores. Text that lives
  inside the engine (the message lines of lang/en.txt, the built-in roster and tables) is not part of a base set yet.
* Fonts: Liberation Sans Bold (OFL) as both game fonts.

Testing: `tools/freeset_playtest.sh` (CI, Linux) decodes every file with `sgtool check`, starts a new game with no game
folder, builds a hole, plays about three months, saves, loads and opens every report and title screen, failing on any crash
or missing-file or decode message; `packs::tests::the_free_base_set_stands_in_for_a_missing_game_folder` checks the loaders
(textures, swap palettes, sounds, roster, stories, fonts, sprites) against it.

## 11. High-resolution packs and your own art

**Done.** A content pack can bring its own art at two or four times the original's resolution: drawn from scratch by you,
under a licence of your choice, and shared like any other pack. The game draws it at the original's size on screen, so
every layout, cut and click area stays the same; on a big window it is simply sharper. It works in Classic and Enhanced,
with HD mode (docs/HD.md) on or off. The order is: enabled pack file > HD pack upscale > original, file by file, so a pack
may redraw only a few files.

### The pack

Add `scale` to pack.toml:

```toml
[pack]
id = "my-trees"
name = "Hand-drawn trees"
version = "0.1.0"
kind = "mod"
authors = ["Your Name"]
license = "CC-BY-SA-4.0"
scale = 4                      # 1 (default), 2 or 4; 4 is recommended
```

* **Format:** PNG, 8 bits per channel, RGBA, not interlaced, or WebP (see above). Transparency is the alpha channel (soft
  edges are fine).
* **Naming:** each file goes under `gfx/` at the original's path with `.png`: `gfx/Interface/BuildPanel.png` for
  `Interface/BuildPanel.pcx`, `gfx/Data/Textures/Parkland/grass.png` for a terrain texture, `gfx/Flics/Trees/TreeMapleLarge.png`
  for `Flics/Trees/TreeMapleLarge.flc`. Names are not case-sensitive.
* **Sizes:** every picture is exactly `scale` times the original's width and height. A file whose size does not fit is not
  used (the original, or the HD upscale, is drawn instead) and `sgtool pack-check` tells you what it should be.
* In a pack with `scale` above 1 only PNGs and WebPs are read under `gfx/`: a PCX, TGA, BMP or FLC there is ignored. The pictures
  under `Bodies/` and `Heads/` (recoloured from their palette indices) and the palette files (`*Pal*.pcx`) cannot be
  replaced at a higher resolution. A base set must have `scale = 1`.
* Everything that reads a picture some other way than the game's picture loaders gets it scaled down to the original's
  size, so your art shows everywhere.

### Sprite sheets

Any pack (also one with `scale = 1`) may give a sprite as a PNG sheet instead of an FLC:

* one **row per view** (direction), one **column per frame**, view-major as the original stores them;
* every frame the same size: `scale` times the original's frame;
* the **ground point** (the pixel that stands on the ground) where the original's is.

The game reads the frame size, the number of views and frames and the ground point from the file the sheet replaces (the
original, or the free base set's), so in the common case a sheet needs nothing else. `sgtool hd-kit` lists them all.
A `<name>.json` next to the sheet changes the layout, in the original's pixels:

```json
{ "frame": [26, 35], "views": 4, "frames": 2, "anchor": [2, 33], "frame_ms": 300 }
```

All keys are optional (`frames` is frames per view; a two-frame flag instead of the original's sixteen is fine).

The first view of a bench (`Scenic/benW01` and the five benches under `Flowers/`) faces the lower left, as the original's does, and
the views after it face the lower right, the upper right and the upper left. In a **world pack** a bench's first view faces the
lower right instead, and the rest follow in the same order.

* **Shadows** stay separate sheets with the same layout: `TreeMapleLargeShadow.png` for `TreeMapleLargeShadow.flc`, drawn
  in black with the alpha as the shadow's strength (about 40 to 50%).
* **Light after dark** (Enhanced graphics): `<name>.glow.png` at the original's size, a row for each view with one column or a column for each frame, holds what is lit
  by itself at night (windows, lanterns, fire) in its colours, with the alpha as its strength. A sheet with one is not
  searched for windows. OpenSGolf after 0.9.28.
* **Colour variants** (trees and flowers drawn with a `*Pal*.pcx`, golfers' and celebrities' clothes): draw the sprite in
  the colours of the original (the kit's reference shows them). For each pixel the game finds the nearest colour of the
  original sprite's palette and moves the pixel by that colour's change in the variant, so one sheet gives every variant.
  * `<name>.mask.png` (same size as the sheet) limits this to the pixels it covers. For people its colours say what a
    pixel is: red shirt, green trousers, blue skin, yellow hat, magenta (women's) hair, cyan hands and arms; anything
    else (or transparent) keeps its colour.
  * `<name>~<palette>.png` is a variant drawn by hand, used as it is: `TreeMapleLarge~PalRedMaple.png` for the red maple.

### Tools

* `sgtool hd-kit <SimGolf folder> <out> [--scale 4] [--only Flics/Trees]` writes a starter kit: for every original
  picture and sprite a reference PNG at the chosen scale (nearest neighbour, clearly a reference, marked so pack-check
  refuses it), a separate guide layer for each sheet (`<name>.guide.png`: the frame grid in blue, each ground point as a
  red cross), a `template/` pack (pack.toml with the scale, a README with these rules, a LICENSE placeholder for your
  licence, and an empty folder tree like the originals'), and `CHECKLIST.csv` with every file's path, pixel size, frame
  size, frames, views and ground point. **The reference pictures are EA's art for your personal reference only: never
  upload them or put them (or anything traced over them) in a pack.** `--only` may be repeated or take a comma-separated
  list.
* `sgtool pack-check <pack folder> [--game <SimGolf folder>]` checks a pack: pack.toml, the licence, PNG format, every
  picture's and sheet's size against the original (from the free set's layout manifest, or the game folder when given),
  sheet grids and `.json` files, masks and variants, unknown names, kit references and guide layers left in.

### Testing and publishing

1. Put the pack folder in `<save folder>/packs/` (the save folder is in docs/HD.md), start the game and switch the pack on
   in System Functions > Preferences > Game files > Content packs, then start the game again. The terminal says
   `content pack ...` for a sheet or picture it could not use.
2. Run `sgtool pack-check` until it says the pack looks good.
3. Choose a free licence (CC-BY-4.0, CC-BY-SA-4.0 or CC0-1.0 for art), put its text in `LICENSE` and its SPDX id in
   pack.toml, zip the folder and open a pull request to <https://github.com/crspytopgn/opensgolf-content> adding it to
   the index (docs/CONTENT_INDEX.md). Players then find it in Preferences > Game files > Content packs > *Find more*.

How it works: `sg_core::vfs` keeps a high-resolution pack's PNGs apart from the files the classic loaders read
(`vfs::art`); the loaders (`ui::load_pcx`, `load_pcx_alpha`, `split_overlay`, the terrain textures and the sprite loader,
crates/simgolf/src/packart.rs) ask for them first and make the texture at the pack's resolution while reporting the
original's size, as the HD mode does. Every other read gets the picture scaled down (cached). Sheets are cut, scaled and
recoloured by `sg_core::hires`. A sheet is opened when its sprite is first drawn, so a large pack costs memory only for what
is on the course, and a .zip pack is read from the disk as it goes. The Enhanced effects that redraw the classic frames
(sunlight, seasons, lit windows, soft shadows) redraw a high-resolution sheet's in the same way; they leave the HD mode's
upscales alone.

## 12. New objects, tools, panels and map views

**done** (crates/sg-core/src/modkit.rs, the scripts in script.rs, the game side in crates/simgolf/src/mods_ui.rs). A mod can
add things the original game never had, in the way OpenTTD's NewGRFs add vehicles and industries and its GameScripts run
the rules: object types with their own art in `data/objects.toml`, tools, panels and map views, and a script
(section 6) that gives them their behaviour. The example is `packs/example-neighbourhood` (a street, houses, a residents'
association hall, a survey tool, the association's panel and a land value view). Copy it and make it your own: it is CC0.

The game's own buildings, amenities and staff are untouched. A pack's objects live beside them, are saved with the game
(a game saved with them lists the pack, and loading it without the pack says which objects are missing) and are built,
paid for and taken back like the game's own. Open **Information > Mods** in a game to build them, pick up a tool, open a
panel or switch a map view on.

### objects.toml

```toml
[[object]]
id = "nb-house"            # unique; the pack's id as a prefix is a good habit
name = "House"
description = "a family moves in and pays association dues"
category = "Neighbourhood"  # the heading it is listed under in Information > Mods
footprint = [2, 2]          # tiles, 1 to 16 each way
price = 8000                # what building it costs (booked as Facilities)
refund = 2000               # what taking it back gives
upkeep = 0                  # a month, booked as Maintenance
income = 0                  # a month, booked as Other income
upgrade_price = 0           # for scripts that charge for a level
art = "art/house.png"       # a PNG (or WebP) sheet: one row per view, one column per frame
views = 4                   # 1, or 4 (Tab turns it while placing)
frames = 3                  # frames per view, 1 to 256
levels = 3                  # frames are split into this many levels (a script sets the level: a bigger house)
anchor = [70, 96]           # the ground point in a frame (default: bottom middle)
scale = 1                   # 2 or 4 for art drawn at twice or four times the game's size
view = 6                    # what it adds to the view of the tiles round it (-1000 to 1000)
view_radius = 3             # how far that reaches (0 to 16, default 4)
limit = 1                   # at most this many (0: no limit)
holes = 3                   # only once this many holes are open
```

More keys: `animated = true` with `frame_ms` (frames play in turn; needs `levels = 1`), `ground = true` (it lies flat on the
ground, like a path, and does not block the tiles), `terrain = "rough"` (a ground object paints its
tiles this type while it is there; not tee, green, building, home site or out of bounds), `join = true` (a ground object
with 16 frames, picked by which neighbours of the same type it touches: 1 north, 2 east, 4 south, 8 west added up),
`on_water = true` (may stand on water) or `water_only = true`, and `hidden = true` (not in the build list: only scripts
place it). A building (not ground) flattens its tiles and blocks paint, paths and other buildings.

```toml
[[tool]]                    # a pointer for the course: each click calls on_tool
id = "survey"
name = "Survey a lot"
footprint = [1, 1]
drag = false                # true: called for every tile dragged over

[[panel]]                   # a window the script fills (on_panel_open)
id = "association"
name = "Residents' association"

[[overlay]]                 # a map view: one value a tile, coloured from low to high
id = "value"
name = "Home site values"
low = "#c02020a0"           # RGB or RGBA
high = "#20c040a0"
```

Unknown keys are an error (a typo must not pass quietly); the Content screen and the terminal show what is wrong, and the
rest of the pack still loads.

### More hooks

Besides the hooks of section 6:

| Hook | When |
|------|------|
| `on_load()` | a saved game was loaded (`this` is back) |
| `on_day()` | each game day |
| `on_object_placed(obj)`, `on_object_removed(obj)` | one of the pack's objects was built or taken back (by the player or a script) |
| `on_object_clicked(obj)` | the player clicked one on the course |
| `on_tool(tool, x, y, remove)` | the pack's tool was used on tile x, y (`remove`: with Shift or the right button) |
| `on_panel_open(panel)`, `on_panel_button(panel, button)` | the player opened the pack's panel, or pressed one of its buttons |
| `on_answer(question, button)` | the player answered an `ask` |
| `on_overlay_open(overlay)` | the player switched the pack's map view on: time to `set_overlay` |

`obj` is a map: `uid`, `type`, `pack`, `x`, `y` (its north corner), `w`, `h`, `dir`, `level` and `data` (the pack's own
fields, saved with the object). The object hooks, tools, panels and answers go to the pack that owns them only.

### More functions

| Function | Gives or does |
|----------|---------------|
| `tick()`, `day()`, `map_size()` | the game's tick, the day of the year, the land's width in tiles |
| `tile(x, y)`, `owned(x, y)`, `height(x, y)` | a tile's terrain id (`fairway`, `rough`, ...), whether the club owns it, a corner's height |
| `land_value(x, y)` | what a home site there would sell for now |
| `buildings()`, `home_sites()`, `building_at(x, y)` | the game's buildings: maps with `kind`, `x`, `y`, `size`, `level`, `value`, `owner` |
| `objects()`, `objects_of(type)`, `object(uid)`, `object_at(x, y)`, `object_types()` | the packs' objects (maps as for the hooks) and the types loaded |
| `toast(text)` | a short note at the top of the screen |
| `place_object(type, x, y [, dir])` | builds one of the pack's types for free; gives its uid, or -1 when it does not fit |
| `remove_object(uid)`, `set_object_level(uid, n)`, `set_object_data(uid, map)` | changes one of the pack's objects |
| `set_tile(x, y, terrain)` | paints a tile (not under a building, a tee or a green) |
| `set_land_value_bonus(x, y, amount)`, `clear_land_value_bonus()` | adds to (or takes from) what home sites there are worth |
| `set_overlay(id, values, low, high [, legend])` | the map view's values, `map_size()` squared, at `x * map_size() + y`; `()` for none |
| `show_panel(id, spec)`, `close_panel()` | fills and shows the pack's panel (below) |
| `ask(id, text, buttons)` | a question with up to four buttons; the answer comes to `on_answer` |

What a hook asks for happens when the hook returns, in order. The limits are higher than section 6's (2,000,000
operations a call, arrays and maps of 100,000 items, strings of 64 KB) so a script can look at every tile.

A panel's `spec` is a map:

```rhai
show_panel("association", #{
    title: "Residents' association",
    rows: [
        #{ heading: "Level 2" },
        #{ text: "12 families", colour: "#204080" },
        #{ bar: 40, max: 100, label: "Funds" },
        #{ button: "meet", label: "Hold a meeting", enabled: this.funds >= 500 },
        #{ gap: true },
    ],
    buttons: [#{ id: "close", label: "Close" }],
});
```

### Mod API version

`api = 3` in the `[pack]` table of pack.toml says which mod API the pack was made for (1 when it is not given: packs made
up to 0.9.3; 2 from 0.9.4; 3 from 0.9.15, which reads `pronames.dta`; 4 from the release after 0.9.28, which knows `world`). The number goes up when a release changes what packs see in a way that can break them. A pack made for a
newer API than the game's is not loaded, and the Content screen says the game needs updating. Old packs are not kept
working by the game: when one has a problem, the message adds that it was made for an older OpenSGolf, so its maker knows
to update it.

### Determinism and multiplayer

Building, taking back, tool clicks and panel buttons are player actions like the game's own: they go through the action
log, so a replay or a loaded game goes on the same way, and every pack has its own random numbers. Multiplayer (rivals,
leagues, shared clubs) is not offered while a pack with objects, scripts or data files (`data/*.toml`: prices, wages,
starting money and the rest change the game for one player only) is on; it says so and points at Preferences > Content.
Packs that only change art, sound, music or text are fine. A pack that only brings worlds is fine too, and players of a
shared club need it, in the same version, only when the club is on one of its worlds.

### Making a pack in private, then publishing it

A pack in the save folder's `packs/` is only on your computer. Nothing is sent anywhere until you publish it.

1. Make the folder there (or copy `packs/example-neighbourhood` and change the ids), switch it on in Preferences >
   Content and start the game again.
2. Edit the files with the game running. **Information > Mods > Reload** reads the pack's objects and scripts again
   without leaving the game; problems are listed on the same screen and in the terminal.
3. When it is ready, give it a free licence, zip the folder and open a pull request to
   <https://github.com/crspytopgn/opensgolf-content> (docs/CONTENT_INDEX.md). Players then find it in *Find more*, and
   a newer version you publish shows as an update on their Content screen.

Preferences > Content has a **Remove** button on the packs in the save folder that are not loaded now (click it twice).
