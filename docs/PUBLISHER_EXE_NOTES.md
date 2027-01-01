# Facts read from the publisher-supplied golf.exe

Provenance: this build of golf.exe was sent to the project owner by the publisher. Its PE header is plain (.text, .rdata, .data, .rsrc, no SafeDisc sections or strings). The protected disc exe, the earlier no-CD exe and the patch exes are still not used.

Method: only facts are written down here (rules, names, thresholds), in our own words, so the game code stays an independent implementation. No code from the exe is copied. Game text is paraphrased, not reproduced.

## Confirmed by the exe's text

- Course types: Municipal, Daily Fee, Country Club, plus Resort. A Daily Fee course is 6 or more holes. Skilled employees need it.
- Basic employees: Club Pro, Ranger, Groundskeeper, Soda Vendor. The Ranger works near a tee and speeds play on that hole, so placement matters (our Ranger effect is global for now).
- The Groundskeeper removes weeds. The Soda Vendor feeds hungry golfers and earns a little extra revenue.
- Happy golfers pay higher fees, unhappy golfers pay less. Fees are paid at the end of each hole. Fee levels can be raised (the SGA rating raises them).
- Hole classes and their meaning: Freeway = length; Precise = accuracy; Heroic = length plus imagination; Strategic = accuracy plus imagination; Classic = all three; Breather = easy hole.
- Two ratings per course: skill rating and fun rating. Golfers have an attitude. Top 18 and Top 100 hole listings exist, plus a 100 star rating achievement.
- Debt ladder: at each year end in the red the board is concerned (two years to return to positive cash), then very worried (one more year), then the contract is terminated and the player picks Sandbox Mode or the main menu (docs/DECODE_WORLD2.md 6.5).
- Membership: member tiers Member, Silver, Gold, Platinum. Members buy home lots, golf carts, and the roster can decline.
- Tournaments: prizes can be doubled for passing the stricter SGA evaluation; named prize levels of $500,000 and $1,000,000 appear as achievements.
- Lots can be sold for cash. Four difficulties are chosen at start.

## Not yet found (numbers)

Starting cash, fee amounts, wages, upkeep, day length and the rating formulas are numeric constants in code, not strings. Finding them needs a closer look at the code and data tables.

## Numbers found in the code (first pass; confidence noted)

- Money is stored in units of $100. A state dump in the exe prints cash as stored value x 100. Confidence: high.
- New game starting cash is a stored value of 1000, so $100,000. Confidence: high (a plain constant plus a flag term).
- Two other start paths store 10000 ($1,000,000) and 100000 ($10,000,000) when a special game flag is set. These look like the sandbox / unlocked modes. Which is which, and what the extra constant 0x3fff unlocks, is not yet confirmed. Confidence: low.
- A global tick counter drives the economy. Time is counted in blocks of 1024 ticks, with a 500 entry history ring for cash and ratings. The charge interval shrinks with game speed (1024 / (speed + 2) ticks). Confidence: medium.
- Each active staff-like record is charged 1 stored unit ($100) per interval, and a second loop charges small per-item costs (stored values 2 to 7) looked up from a table. What those records are (employees, maintenance, repairs) is not yet confirmed. Confidence: low.
- The "two years to return to positive cash" ladder is a three step message sequence (concern, worry, termination) in a separate screen function. The thresholds that trigger it are not yet traced.

## Not found yet

Green fee amounts and the fee formula, wage per employee type, building prices, difficulty differences, rating formulas, SGA thresholds.

## Green fee and golfer mood (from the Ghidra decompile of the publisher exe)

Confidence: medium. The structure is read from the code; the meaning of some inputs is inferred.

- Money is stored in units of 100 (display multiplies by 100).
- Fee per hole, in units: the golfer's mood value, doubled when one global setting equals 2, plus 2 for each of two hole flags (probably Top 100 and Top 18), plus an airstrip bonus, plus, when the hole type value is above 3, 2 and 3 more unless the value is exactly 4.
- Initial mood: 3 plus a random 0 to 2, or 4 on difficulty 0.
- After each hole mood falls by (hole field + 6 + holes played) * (mood - 1 + difficulty) * (difficulty + 1) / ((course factor * 5 + 15) * 8), integer division. The hole field and course factor are not decoded; the game uses 0.
- Mood smoothing uses old * 7 / 8 + new (not used by the game yet).
- Not yet decoded: the events that raise mood, the club fun and skill ratings. The game's +1 for par or better is a placeholder.

## Golfer mood events (decompile of the golfer event routine, around line 71400 of golf_decomp.c)

Confidence: the deltas are read directly from the code; what in-game situation each event id means is NOT decoded yet (only a few can be guessed from call sites).

- One routine takes (golfer, event id, argument). Each event changes the golfer's mood by a small delta. The mood is then clamped to -10..10 and the change is also tallied per employee-or-building slot and per map tile (good and bad counters).
- Positive deltas of +1: events 1, 6, 7 (only when the argument is 0), 0xb, 0x16, 0x1c, 0x1d, 0x20, 0x21, 0x22, 0x2c, 0x2e. Event 0x3b gives +1 when a flag on the golfer's slot is set.
- Negative: events 2, 4, 5-type and 0x15, 0x18, 0x1e, 0x14, 0x2b, 0xa, 8, 3 give -2 (event 3 and 8 and 0x14 included); event 9 and 0x24 give -3; events 0xc, 0xd, 0xe, 0xf, 0x1a give -1; event 0x17 gives -1, or -2 on any difficulty above 0; 0x2f gives -2; 0x41 gives -2 above difficulty 1.
- Some events depend on difficulty: 0x27 and 0x36 give +1 only on the two easiest difficulties; 0x33-0x35 give +1 only on difficulty 0.
- Threshold events: 0x12 gives +1 when a golfer counter exceeds 7; 0x19 when another counter exceeds 7; 0x1b when a counter exceeds 59.
- From call sites: events 1, 2, 3, 0xd come from the golfer's ball-position terrain checks (ground type under the ball, for example water or rough), 0xc from a shot that leaves the playing area. Treat these as guesses.
- A golfer whose mood drops below -10 leaves the course.

## Hole and club ratings (course statistics pass 0x42dea0, Course Report 0x44fb30)

Confidence: high (arithmetic read from the machine code).
- The pass runs every frame and recomputes everything. Per open hole: every skill class starts with 8 rounds at par; the
  average strokes (hundredths) of the classes lacking Length, Accuracy or Imagination minus the full-skill class give the
  three differentials; club skill is their sum over holes, club fun the sum of hole fun = mood sum * 100 /
  (planned shots / 2 + 4 + tee shots).
- A skill makes the hole's type when its differential is at least 50 (25 on the easiest difficulty), unless it is the
  weakest and below 100 (50 on the easiest; the report always uses 100). Types: Breather, Freeway, Precise, Challenge,
  Creative, Heroic, Strategic, Classic. The first hole of each type is announced once.
- With 10 or more finished rounds a hole is too hard above (6 - difficulty) / 3 strokes over par on average and too easy
  below (3 - difficulty) / 6 under. A variety counter compares each hole with the one before (type, dogleg, slope remarks,
  par, heading within about 56 degrees).
- Top 100: fees collected above $20,000 and score above 200; Top 18: above $40,000 and 300; score = the three
  differentials, raised to fun * 3 on the easiest difficulty and fun * 2 on the next; too hard or too easy holes cannot win.
  Awards are absolute, not a ranking.
- The report: yards as stored, average strokes of finished rounds, minutes = time / plays / 40, fun, the differentials,
  type, average fee, revenue and profit = fees - build cost - maintenance (one unit per open hole each charge interval).
  The total row adds the averages, divides fun and the differentials by the open holes, and (an exe bug, kept) shows the
  last hole's minutes past the hour.

## Terrain table (static table at 0x4c1a40 in the publisher exe, 0x30 bytes per entry)

Confidence: the table layout is read from the exe; "cost" is the byte the build menu multiplies by 100 and shows after "Cost:" (medium).

Cost per tile in units of 100 by tile id: tee 5, green 10, fairway 3, firm fairway 3, rough 1, deep rough 2, mound 4, sand trap 6, waste bunker 4, pot bunker 8, ravine 10, brush 4, rocks 4, tree 10, pine 10, palm 10, elm 25, water 50, wetlands 2, marsh 6, building 0. A second byte per entry (1 to 8 for most; water 8, out of bounds 8, tee 0) looks like a hazard severity and is not used yet.

Course ranks named in the exe text: Municipal, Golf Club, Country Club, Championship (upgrade messages mention beyond 9 holes for upgraded buildings).

## Clubs and shot planning (partial)

Confidence: low to medium; only the outline is read.
- The exe names 14 clubs by index 0..13: Putter, Sand Wedge, Lob Wedge, 9 Iron down to 2 Iron, 4 Wood, 3 Wood, Driver (names table around 0x4c51b0).
- The golfer's club index is chosen in the shot planner (around line 15290 of golf_decomp.c) from the distance to the target after scoring candidate landing spots; the planner weighs the terrain value under each spot (the second byte per entry of the terrain table) times distance, with a 5 added when two risky spots are found. The club is then derived as (max range - needed range) * 60 / (3 * max range), clamped to 1..11, with 5 forced and 13 (putter) used on a green.
- Superseded by "Golfers and shots" below: the club is only a label; distance, spread and skill scaling are decoded there.

## Maximum range and ball flight (golf_decomp.c, functions near 0x422530 and 0x422bxx)

Confidence: medium for the structure and constants (read directly), low for what the golfer fields mean (names are my guesses).

Maximum range for a shot (before clamping to 330):
- Start: 150. Add a base term: on difficulty 0, 25 (40 for golfers with a certain flag, probably the pro flag); on other difficulties, a per-golfer byte times 50 / 3.
- Pro-type golfers get another 50. A Length-type skill digit d (flag bit 0) adds d * 4 - 20; an Accuracy-type digit (flag bit 1, tee shots only) adds (digit - 5) * 6.
- A positive mood-like byte adds up to 3/24 of the total. Pros add 15 times a global setting.
- Lies: take the terrain table's second byte (hazard severity, capped 0..3) and subtract severity * total / 8; any lie other than the tee then cuts a further fifth.
- Result is capped at 330 (0x14a).

Ball flight (per tick, fixed point, one tile = 1024 units): position moves along the heading by speed / 16; height changes by vertical / 32; vertical falls by 64 each tick. Launch values from the target range r (0 to max range): u = r * 20 / 25, speed = u * 33 - u * u / 48 + 64, vertical = speed / 8 + 512. Angle error is drawn at random per shot (extra from the golfer's accuracy), and landing on ground applies a terrain roll friction taken from the terrain table (byte at +0x21; speed shrinks by speed >> friction / 2 for friction under 5, by speed / 64 minus 32 otherwise; water and rough halve it).

## Launch speed and aim error (follow-up)

- The club choice does not set distance: the golfer asks for a range (distance to the target in range units, capped at the maximum range) and the exe solves the launch speed by bisection so the carry is 4/5 of that range; the club is only a display. The solver uses a coarse two-tick step version of the flight. crates/sg-core/src/flight.rs reproduces this; its output carries about 96 percent of the 4/5 target.
- Vertical launch speed = (est / 8) + 512 where est = u * 33 - u * u / 48 + 64 and u = range * 20 / 25.
- Aim error: a random hook or slice amount is drawn per shot (a table-free random value: 50-wide roll, halved under 20, minus 10 under 40, doubled less 50 above) and scaled by skill bytes; it bends the heading every tick. Full scaling by skill is not decoded.
- Scale: 25 range units equal one tile. How many yards a range unit is, and the tick length in seconds, are unknown; the game uses placeholders (TICKS_PER_SECOND = 40).

## Calendar (date stamp routine in the exe, near golf_decomp.c line 8081)

Confidence: medium. The stamp shows month = (ticks and 0x1fff) / 1024 + 3, so months 3 to 10, and day = (ticks and 0x3ff) * 30 / 1024 + 1. One month is 1024 ticks, one day about 34 ticks, and the exe's time wraps every eight months (March to October). The game now uses an eight-month year; the start year is a placeholder.

## Property prices and amenity income (golf_decomp.c, near 0x46f1d0 and the golfer visit code)

Confidence: prices high (table read directly), amenity income medium.
- The property price table in the exe has 16 entries, in units of 100: 500, 600, 700, 800, 1200, 1500, 2000, 2500, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000. The price belongs to an offer slot, not to a place: see "Properties and new-game land" below.
- Amenity visits pay the course in units of 100: building type 7 pays 5; type 6 pays 4 or 8, type 8 pays 6 or 10, type 10 pays 8 or 12, where the lower value applies when the building's upgrade level is below 2.
- The 25-unit charge (-0x19) found earlier is for firing an employee (booked under Salaries), not for removing a building; what a building removal pays back is not decoded.

## Where money moves (search result, negative findings included)

Confidence: low to medium. Direct writes to the cash variable (0x571fd4) in the decompile are: the starting value 1000 units, golfer fees and amenity payments (additions), property purchase (price table), the 25 unit removal charge, a building removal cost in a second routine, golfer wagers, and a few small additions. No direct monthly wage or upkeep deduction was found, and the construction cost deduction was not found either. Cash may also be changed through another alias or a ledger of per-month entries (100-entry table with income and expense columns around 0x584212 to 0x58421e), so the absence is not proof that wages do not exist. Staff wages and upkeep in the game therefore stay placeholders.
- The cash reserve display and the finance graph choose their scale from cash thresholds 2500, 5000, 10000, 25000, 50000 and 100000 units (graph steps 2, 4, 10, 20, 40, 80).

## Construction charges and the yearly ledger (golf_decomp.c, read for facts only)

Confidence: high for the structure, medium for which in-game action fills each ledger column.

- The map is at most 50 x 50 tiles: every per-tile array is 2500 entries with a row stride of 50.
- Terrain work is queued, not paid at once. A queuing routine stores, per tile, the target type and a signed cost byte (units of
  100). When the work on that tile is carried out, the cost byte is added to cash (it is negative for a charge), shown as a floating
  money number at the tile, and added to ledger column 3; the pending entry is then cleared. So money leaves as the crew works.
  The callers of the queuing routine are reached through a table the decompile does not resolve; where the cost byte comes from
  (presumably the terrain table's cost byte) is still to be confirmed.
- The Financial Report keeps one ledger record per year: 10 signed 16-bit values in units of 100, indexed by years since 2001
  (the report prints the year as 2001 + index). Values 0..7 are categories, value 8 is written by the report as their sum.
  The report's labels, read from the exe's data: Greens Fees, Home Sites, Food/Drink, Build course, Facilities, Salaries,
  Maint./Interest, Other, then the total. Writers found in the code:
  - Greens Fees: the per-hole fee routine (it also adds the fee to a running total in the golfer's record);
  - Home Sites: a lot routine (object type 5) subtracts a cost of (stored price / 50 + a tile value / 2) when a lot is cleared;
  - Food/Drink: amenity visits (+2 to +12) and the Soda Vendor: when a vendor reaches a golfer it serves them, the course earns
    2 units ($200), the golfer's thirst field is reset and the golfer gets mood event 0x19 (argument 20);
  - Build course: terrain work as above;
  - Salaries: the only writer found is one action in the employee dialog (the dialog that also offers Hire employee and Rename
    Employee) that charges 25 units ($2,500) for the selected employee. No periodic wage deduction exists in the decompile, so the
    staff appear to cost a one-off amount rather than a running wage; which dialog action this is still needs the UI;
  - Maint./Interest: no direct writer found yet (it may be updated through a pointer);
  - Other: prize style additions, a deduction in a monthly routine, wagers.

## Golfer mood events, completed (event routine and its message table)

Confidence: high. The routine has two switches: the first sets the mood change, the second picks the golfer's thought to show,
indexed by event - 1. Reading both together gives each event's meaning (described in our own words) and its exact amount.
This replaces the event list further up, which had a few amounts wrong (for example a missed easy putt is -1, not -2).
crates/sg-core/src/mood.rs holds the table.

| Event | Meaning | Mood |
|---|---|---|
| 1 | holed a difficult putt | +1 |
| 2 | missed a putt that looked easy | -1 |
| 3 | unhappy with how the shot turned out | -2 |
| 4 | the next shot will not involve what the golfer hoped for | -2 |
| 6 | plans to use the slope of the hill | +1 |
| 7 | (positive, only when the argument is 0) | +1 |
| 8 | cannot find a safe place to aim | -2 |
| 9 | nearly hit by another group's shot | -3 |
| 0xa | no path built where the golfer wants to walk (the hint points at the path tool) | -2 |
| 0xb | scenic view in sight of the next shot | +1 |
| 0xc | ball bounced off a tree | -1 |
| 0xd | ball ended up in a hazard | -1 |
| 0xe | thirsty, needs a soda vendor | -1 |
| 0xf | hungry, needs a snack bar | -1 |
| 0x10, 0x11 | amazed the last shot drew / faded | 0 |
| 0x12 | eating a snack at a snack bar | +1 once a golfer counter is above 7 |
| 0x14 | sees an eyesore in the middle of the hole | -2 |
| 0x15 | frustrated by slow play (the hint suggests a Ranger near the tee) | -2 |
| 0x16 | excited to see a celebrity's vacation home on the course | +1 |
| 0x17 | (negative) | -1, -2 above the easiest difficulty |
| 0x18 | sees weeds (the hint suggests a Groundskeeper) | -2 |
| 0x19 | refreshing drink from a Soda Vendor | +1 once a golfer counter is above 7 |
| 0x1a | tired, needs a bench | -1 |
| 0x1b | resting on a bench | +1 once a golfer counter is above 59 |
| 0x1c | enjoys a feature the player built | +1 |
| 0x1d / 0x1e | likes / dislikes something about this hole | +1 / -2 |
| 0x20, 0x21 | faces an interesting (strategic) decision | +1 |
| 0x23 | quits in frustration | -2 |
| 0x24 | sees an angry golfer | -3 |
| 0x27 | intrigued by the wildlife | +1 on the two easiest difficulties |
| 0x33, 0x34, 0x35 | appreciates a new driving range, pro shop, putting green | +1 on the easiest difficulty |
| 0x36 | uses a club for the first time | +1 on the two easiest difficulties |
| 0x37 to 0x3c | sets up a draw, fade, high or low shot (thought only) | 0 |
| 0x41 | good shot but cannot see where it went | -2 above difficulty 1 |

Events 0x22, 0x2c, 0x2e give +1; 0x2b and 0x2f give -2 (meanings not attached to a thought). The mood is clamped to -10..10 and a
golfer pushed below -10 leaves. The game raises 1, 2, 3 and 0xd from shot outcomes today (the putt distances that count as easy or
tough are placeholders); the rest need the systems that trigger them (needs, benches, wildlife, landmarks, other groups).

## Difficulty (every reader of the difficulty variable, 0 easiest to 3)

Confidence: medium to high; the rules are read directly, some inputs are not decoded.
- Starting mood of an ordinary golfer: 3 + random 0..2, or 4 on Easy (a game setting can override it as value + 4). Pro and
  celebrity golfers start at 3 + random 0..3, or 5 on Easy.
- Mood events: the difficulty-dependent amounts in the table above.
- After each hole: the mood drop (formula above) grows with difficulty.
- SGA skill demand: a skill counts as demanded at 25 hundredths of a stroke on Easy, 50 otherwise; a second rating threshold is
  50 on Easy and 100 otherwise.
- Which golfers come: a candidate from the 100-entry golfer roster is accepted when (its rating - 10)^2 / ((difficulty * 5 + 20) * 2)
  is at most tries / (4 - difficulty) + club reputation / 10 + cash in units / 200. Harder games make strong golfers pickier.
- Waiting: a waiting golfer gives up when a random 0..5 is at least difficulty + 1, so patience falls as difficulty rises.
- The game offers the four difficulties on the property chooser (our own control) and with `--difficulty 0-3`.

## Sounds (golf_publisher.exe machine code plus the decompile)

Confidence: high for the table and the plays listed; the ball and swing sounds' trigger code is not found yet.
- The exe keeps a table of 300 sound slots, 0x6c bytes each, starting at 0x80d840. One start-up routine loads 219 files into
  slots (the file list in the exe matches the folders under Sounds/). Two helpers play slot N: one with volume and three more
  settings, one with a 1000 ms argument (probably a fade). Slots 16 to 24 are loaded twice: first effects, then golfer emotion
  sounds, so their meaning depends on when they are played.
- Plays with a fixed slot, by what the calling routine does:
  - green fee collected: no sound;
  - "Other" income from a golfer (prize style money): `effects/cash.wav`;
  - the two wager outcomes that also book "Other": `effects/taunt009.wav` and `effects/unrest 2.wav`;
  - the SGA hole rating announcements: `Applause.wav` and `ApplauseGood.wav`;
  - the player's own golfer receiving a bad mood event (while a flag is set): `ApplauseBad.wav`;
  - golfer behaviour routine: `effects/belch.wav`, `effects/tada.wav`;
  - course editing routine: `interface/bass up 2.wav` and `bass down 2.wav` (raise, lower), `interface/building.wav`,
    `effects/tree sprout 3.wav`, `effects/palm.wav`, `effects/maple.wav` (tree planting), `effects/camera.wav`,
    `effects/fly.wav`, `effects/club 2 drop no wtr.wav`;
  - `GolfAmbience122.wav` from the ambience routine; `Golf Harp 6/7.wav` from two screen transitions.
- The ball and swing sounds (`Golf sfx/*`, slots 188 and up) are never passed as constants; they are chosen by computed slot
  numbers in code not yet traced. The game keeps its file-name based choice for those.
- Change made: the game no longer plays applause and the cash register on every holed ball.

## Golfer needs (golfer behaviour routine)

Confidence: medium; the counters and thresholds are read directly, the terrain test and the tick length are not decoded.
- Each golfer has a hunger counter and a thirst counter. Every 160 ticks (120 in one golfer state) one of them grows by one:
  hunger when the golfer stands near terrain of three particular kinds or, in the Tropical theme, half the time (and then only for
  some golfer types, on a coin flip); thirst otherwise.
- Once a counter is above 15, the golfer raises the hungry event (0xf) or the thirsty event (0xe) on every fourth update
  (special golfers of one kind are held at 16 instead).
- A snack bar visit (building type 7) raises the snack event (0x12, +1 when hunger was above 7) and resets both counters.
- A Soda Vendor who reaches a golfer serves them: the club earns 2 units under Food/Drink, thirst resets, and the drink event
  (0x19) follows. A vendor will not bother a golfer whose hunger and thirst are both 16 or less and whose tiredness is under 161.
- A third counter, tiredness, drives the bench events (0x1a, 0x1b); see "Golfers and shots" below.
- The game follows these rules with two placeholders: needs update every 4 seconds (160 ticks at the assumed 40 ticks a second),
  and a vendor or snack bar is "reached" by chance or distance instead of by walking there.

## The game tick

Confidence: high.
- A fresh, complete Ghidra 12.1 decompile of golf_publisher.exe now covers the stretch the earlier export lost (0x40f190 to
  0x421b60). Ghidra's own analysis left 13% of the code outside functions; functions were added only where routines really start
  (after padding or a return), which brought coverage to 93%, and all 2,688 functions plus the 18 remaining code runs decompile.
  The 59 KB main frame routine at 0x40f5c0 needed a larger decompiler output buffer. The decompile stays outside the repository.
- One tick is one frame of that main routine. Near its end the game updates the golfers, then the staff, then a third routine,
  and adds one to the tick counter at 0x834170. When bit 0x8 of the game state flags is set, the counter is also rounded up to an
  even number, so updates gated on odd ticks are skipped (a fast mode). Right after, `(tick & 3) <= difficulty` gates a further
  update.
- Frame pacing: the routine notes the time when a frame starts, and at the end waits until (175 + 75 when game-state flag 0x20000 is
  set) / 2 ms have passed, using the 10 ms wait routine. So a tick lasts at least 87 ms at normal speed (about 11.5 ticks a second)
  and 125 ms with that flag. The wait is skipped while another flag (0x59b04c) is set.
- Consequences used by the game: a month (1024 ticks) lasts 89 seconds, a golfer's needs update every 160 ticks (14 seconds), and
  ball flights last their tick count times 87 ms.

## Properties and new-game land (offer routine 0x46f2b0, land generator 0x470a60 and their helpers)

Confidence: high. Every rule below was read from the complete Ghidra decompile and checked against the machine code where the
decompile was unclear. Implemented in `sg-core/src/land.rs`.

### Random numbers and noise
- One generator serves the whole game: a 32-bit LCG, state = state x 1103515245 + 12345. A draw in 0..n-1 takes bits 16..30 of
  the state as a fraction of 32768, multiplies by n and truncates. The state is seeded with the Windows millisecond clock x 37.
- A height noise grid of 16 x 16 random values 0..15 (wrapping) is filled once at start-up (18 x 18 draws). It is read with
  bilinear interpolation (cells of 256 units, 32 sub-steps). The "field" used by the land is two octaves mixed 6:4, times 7,
  divided by 128 and clamped to 0..512.

### Property records (16 records of 0x82 bytes at 0x4c1e90)
Name, bonus text, a marker position on the world map art, and three small numbers: theme (exe order 0 Parkland, 1 Desert,
2 Tropical, 3 Links), coast (0 inland, 1 sea along one side, 2 island) and relief (0 gentle, 1 rolling, 2 hilly).

| # | Property | Theme | Coast | Relief | # | Property | Theme | Coast | Relief |
|---|---|---|---|---|---|---|---|---|---|
| 0 | Monterey | Parkland | 1 | 1 | 8 | Northeast | Parkland | 0 | 1 |
| 1 | San Diego | Parkland | 1 | 0 | 9 | Carolina | Parkland | 0 | 0 |
| 2 | Rocky Mtns. | Parkland | 0 | 2 | 10 | Ireland | Links | 0 | 2 |
| 3 | Las Vegas | Desert | 0 | 0 | 11 | Scotland | Links | 1 | 0 |
| 4 | Phoenix | Desert | 0 | 0 | 12 | Wales | Links | 2 | 1 |
| 5 | Hawaii | Tropical | 1 | 1 | 13 | Spain | Desert | 1 | 1 |
| 6 | Oahu | Tropical | 2 | 0 | 14 | Florida | Tropical | 1 | 0 |
| 7 | Nova Scotia | Links | 1 | 1 | 15 | Jamaica | Tropical | 0 | 1 |

### The offer
At the start of a new game the properties are dealt into 16 offer slots. Slots 12..15 are filled first, at random, with four
different themes. Slots 0..11 then take the remaining properties at random, except that slot 0 must be a Parkland property. A
slot's price is the price table entry of the slot. Its acreage is (slot + 4) x 10, plus 10 (slots 0..3) or 20 (slots 4..15)
for an inland property, minus the same for an island; in sandbox mode every slot has 250 acres and the starting money is
10000 units instead of 1000. The chooser draws each property on its own fixed card (properties 0..9 down the left, 10..15 down
the right) with the acreage and price of the slot it was dealt into, greyed when the price is above the cash.

### The land generator (map 50 x 50 tiles, corner heights 51 x 51, sea level 3)
1. Height scale: 48, 32 or 16 for relief 0, 1, 2; then +1/2 for slots 0..3, +1/4 for slots 4..7, -1/4 for slots 12..15;
   +16 in sandbox mode. Bigger is flatter.
2. Ground: rough. Not in sandbox: slots 8..11 deep rough, slots 12..15 brush; Desert uses rocks for both.
3. Tree streaks: random walks from a random tile, each step moving -1..1 in both directions, each walk at most limit/128 tiles
   where the limit starts at 5000 and grows by 2500 per walk; stop when the walks total more than 1250 tiles or the limit
   reaches 45000. Types by theme: Parkland trees (pines on the far half, all pines at Carolina), Desert pine/rocks alternating,
   Tropical pine then rocks or trees, Links deep rough/brush alternating. 1 tile in 64 becomes a "spot" (see 9).
4. Creek (not on islands): from the far edge, at 16 + rand(16), stepping to whichever of three neighbours has the lowest
   noise, never straight back; water (brush in the Desert). A random side tile at sea level becomes a waste bunker or rocks
   bank (ravine in the Desert). It stops at existing water or the near edge.
5. Coast (coast 1): along the b = 0 side, each row's first w tiles become water, w starting at 5 and moving by -2..2 each row,
   kept in 2..12; the outermost tile of each row is out of bounds.
6. Corner heights: from the noise (finer scale for relief 2), lowered towards the near edge in the Desert, divided by the
   height scale, plus 1, clamped to 3 (4 above Easy)..15. Corners of water, wetlands and marsh tiles are at sea level.
7. 24 patches on a 4 x 6 grid, each a random walk of at least 5 tiles that ends with chance 1/16 per step: low ground gets
   water (Parkland, Tropical), palm (Desert) or rocks (Links); high ground gets rocks (Parkland, Desert) or palm (Tropical,
   Links). The first patch, and on Difficult/Impossible each with chance 1 in 8/(difficulty-1), is wetlands instead.
8. Elm trees become ordinary trees.
9. (4 - difficulty) x 9 wildlife spots on tiles that are not buildings, rough, wetlands, brush/ravine, or water near the coast.
10. Where a tile edge next to water or wetlands has both corners above sea level, the corner is lowered (at 4) or moved up or
    down by one at random.
11. Clubhouse (4 x 4): a random spot with both coordinates in 15..31 on plain ground where the footprint fits. Placing a
    building flattens its corners to the anchor's height and makes its tiles building tiles.
12. The property's feature: Monterey 16 brush spots (the cypresses), Ireland 16 rough spots (the leprechauns), San Diego
    (8 - difficulty) dolphin spots at sea, a free building beside the clubhouse with a 3-tile path (Rocky Mtns. Resort Hotel,
    Phoenix Swim Club plus a landmark, Carolina Putting Green, Scotland the Airstrip slot (drawn as the castle in Links),
    Florida Pro Shop), Nova Scotia two lighthouses on the shore, and (8 - difficulty) landmarks for Hawaii (waterfall pools),
    Oahu (garden pieces), Northeast (battlefield statues and cannons), Wales (standing stones), Spain (vineyards) and Jamaica
    (statues), each with its own ring of tiles around it.
13. Obstacles: one per difficulty step, on plain ground, ringed with brush in the Desert.
14. The first employee starts beside the clubhouse.
15. Owned land: m = the first k with acres x 10 >= 4 (25 - k)^2. Inland: a border m tiles wide all round becomes out of
    bounds (type 20). Coast: the same except on the sea side. Island: each row's border is |row - 25| clamped to 8..50,
    plus m - 12 + rand(3), and becomes water. The map before this step is kept; buying land later restores tiles from it.
16. Water depth: water tiles next to land are shallow, next to shallow water middling, the rest deep.

### Buildings (records of 0x14 bytes ending at 0x4c27f0: name, footprint edge, price in units)
Pathway 1/1, Benches 1/2, Flower Bed 1/5, Ball Washer 1/50, Landmark 1/15, Home Site 2/10, Putting Green 3/100, Snack Bar 2/150,
Pro Shop 2/200, Swim Club 3/300, Driving Range 5/250, Cart Garage 2/400, Marina 2/1000, Resort Hotel 4/2500, Airstrip 6/5000,
Clubhouse 4/200, Willow Tree 1/25, TV Tower 1/10, TV Booth 1/10, Scenic Bridge 1/100. The sprite for a building depends on
the theme (for example the Links set draws the Airstrip slot as a castle); that table is not decoded yet.

### Terrain classes and the out-of-bounds land
At start-up the exe hands Terrain.dll one class per tile type (byte +0x26 of the terrain table): tee 0, green 1, fairway and
firm fairway 2, rough, deep rough, mound, ravine, brush, rocks, wetlands and marsh 4, sand trap and pot bunker 7, waste bunker 8,
the four tree types 13, water 17, out of bounds and buildings 18. In the Desert theme every type with a positive byte +0x22,
except deep rough and sand trap, is sent as class 4. The classes are sent (0x449400) after the theme is loaded, and the Desert's
theme loader (0x43dbe0) has set deep rough's class byte to 5 (0x578466), so in the Desert deep rough (drawn as the green
"Rough") is a class of its own and shows its grass collar against the desert ground, buildings, landmarks and the map's edge
(issue #118). Terrain.dll does not draw out-of-bounds tiles at all.

### Re-check of the facts taken from the first decompile
The routines the port relies on were compared between the earlier decompile and the complete one: 14 are identical, and two
(the course statistics routine and the club planning routine) differ only in how Ghidra typed an array; the formulas are the same.

## Staff (employee routines 0x402970 and 0x402a40, path search 0x42e7e0, weeds in the main loop)

Confidence: high for the rules below (read from the decompile, with the machine code where Ghidra lost arguments). Implemented
in `sg-core/src/staff.rs`.

- Employee records: 64 of 0x4c bytes at 0x585850. Position in map units (1024 per tile), post tile, an active byte, a job code,
  facing 0..7, steps left on the current heading, a wait counter, an animation state (7..10 walking, 11 standing, 12 working),
  an action code with a countdown, the golfer last served and a count of golfers served.
- Jobs: the hire menu offers three choices per kind and maps choice c to job -2 - c/3 (Club Pro -2, Ranger -3,
  Groundskeeper -4, Soda Vendor -5); the third choice of each kind is the experienced version (Celebrity, Marshall, Lawn
  Technician, Refresher), which walks 2 faster, works faster and has its own clips and sounds. A new game creates job -6, the
  player's own pro ("Gary Golf" by default), posted on the clubhouse; it does all four jobs, walks 2 faster, and is drawn with
  golfer clips. Hired staff appear inside the clubhouse with a post 3 tiles off it on each axis (either side at random).
- Each tick an idle employee looks for work. The Groundskeeper (and Gary) looks for weeds within 16 tiles of the post, nearest
  by a measure that counts distance from both the post and the employee. The others look at every golfer standing on neither
  a tee nor a building and within 4 tiles of the post: the Ranger takes golfers not yet hurried and not busy, the Club Pro golfers
  he has not just talked to, the Soda Vendor golfers whose thirst is above 4 (above 0 for the Refresher). Gary takes whichever
  applies; while hole 1 has no par he walks to the tile under the pointer instead (except every other 512 ticks;
  0x40311b). A click on the course picks up any employee record, Gary included (0x41eff5), and the next click posts it.
- Walking: one path decision per tile from a weighted flood out of the target tile (walking cost per ground type, diagonals +1,
  water and out of bounds +16 near the target, paths cost 0 or 1 when the target is a few tiles away, staff pay +1 on greens,
  fairways, tees and sand and half elsewhere, a tile next to another walker +2). Speed per tick is 6 minus the ground's walking
  cost, kept in 2..5, or 6 on a path, +2 experienced, +2 for Gary, 3 when leaving; a straight step moves speed x 32/3 units, a
  diagonal one speed x 8 on each axis. An employee gives way (waits 4..7 ticks) to another just ahead.
- On arrival: the Soda Vendor stops the golfer for 64 ticks and, four counts later (a count is 4 ticks), sells a drink: mood
  event 0x19, +2 units under Food/Drink, thirst back to 0 (the Refresher's drink always counts as quenching). The Club Pro stops
  the golfer for 32 more ticks and then raises event 0x22 (+1), or 0x3a (no change) when an inexperienced pro finds the golfer
  hungry, thirsty or tired. The Ranger marks the golfer as hurried: the golfer's walking speed is one step faster. The
  Groundskeeper pulls a weed (a weed already being worked on goes on the first visit). Each action plays a sound: slots 92..95
  for the four jobs, +4 experienced, +8 for Gary.
- Firing removes the employee at once and costs 25 units under Salaries.
- Weeds: on every tick with (tick & 3) <= difficulty one random tile may sprout a weed, if it has at most three weeds and at least
  one tee, green or fairway on its four sides and one of them is a weed, or (creek and garden tiles) with a chance that grows with
  the neighbouring weeds. Only fairway and rough- or tree-class tiles take weeds. The weed sprite is the theme's
  (dandelion for Parkland and Links, oil slick for Desert, dry grass for Tropical); its sound is slot 34 (`effects/fly.wav`).
- Weed growth (done per tile while drawing, so once per tick): a tile marked as being worked on advances its counter by one
  (with chance 1/8 while a weed stands there) and drops the mark once the counter is past 24. New weeds start marked, so they
  grow first; a grown weed is one a golfer complains about (event 0x18, -2, raised while planning a shot from that tile) and
  one the Groundskeeper must work on (his first visit marks it and sets its counter to the weed animation's frame count minus 3,
  later visits count it down and pull it below 2).
- Weed seeds: besides the generator's 0x1000 tiles, weeds start where unhappy golfers stand (see "Money over time").
- Sound slots are not load order: the loader passes each file's slot in a register. The full table was read from the machine code.

## Drawing objects (sprite registration around 0x43e000 and the object drawing routine 0x463180)

Confidence: high. Implemented in `sg-core/src/objects.rs`.
- At start-up the exe registers every sprite under a number. Building sprites keep their numbers across themes and load a
  different file per theme (so the Airstrip's numbers load the castle in Links, a casino in the Desert and a theme park in the
  Tropics; the Swim Club's load tennis courts in Parkland, a spa in the Desert and stables in Links).
- The drawing routine picks numbers by object kind and level (EXACT, caller 0x4131fc): the number of that kind built less one
  (0x5a8c38[kind], which an upgrade makes 2, so the building's upgrade level), except the snack bar, whose level 2 art shows
  once the course has more than 10 holes:
  clubhouse base 0x1f9 (0x1f8), body 0x1f6 (0x1f7), animation 0x1fa (0x1fb); hotel base 0x1e9, body 0x1e6; airstrip base
  0x1dd, body 0x1da; pro shop base 0x1e3, body 0x1e0; swim club 0x1d7/0x1d4; cart garage 0x1c5/0x1c2; marina 0x1d1/0x1ce;
  putting green 0x1f1/0x1f0; snack bar 0x1ed/0x1ec (level 2: 0x1ef/0x1ee). Some themes skip a base layer.
- Moving layers (EXACT, 0x463180), each queued a step nearer than the body and turning through its frames with the tick
  (`objects::building_layers`; the port left most of these out until 1.0.4): hotel 0x1e8 (upgraded 0x1eb; the Tropics only
  upgraded; the Desert's upgraded one is a lift, with 0x1ea playing as well); airstrip: Parkland 0x1dc / 0x1df, Desert 0x1dc,
  or upgraded 0x1de on the ground with 0x1df and 0x1d9, Links 0x1dc upgraded only; pro shop: Parkland upgraded 0x1e2 and
  0x1e5, Tropics 0x1e4, Links 0x1e2 / 0x1e5; upgraded stables 0x1d9; cart garage: Parkland 0x1c4 / 0x1c7, Desert upgraded
  0x1c7; upgraded heliport 0x1d0 and the lift 0x1d3. The swim club's water (0x1d7 / 0x1d8) is in front of the club.
- The Tropics' theme park has no base; 0x1dc..0x1df are its rides. Level 1: the log flume boat 0x1dc on frame c, where c
  counts from the last of the starts 0, 100, 180, 300, 430, 500, 550, 700, 810, 900 in (tick + 17 kind) mod 1000, and the
  cannon 0x1de on frame tick mod 40. Level 2: 0x1dd with the tick, and the whale's spray 0x1df on frame c. 0x463170 gives
  -1 past a ride's last frame, and nothing is drawn until it starts again.
- A lift (0x1eb, 0x1d3 in the Desert; n frames) goes by i = (tick + 13 b + 7 a) mod 10n: up through its frames, held at the top
  until 4n, down again, and held at the bottom (`objects::play_frame`).
- Landmarks draw as sprite 0x168 + their type (Sundial, Barn, civil war cannon, standing stones, ..., radio tower, oil pump),
  animated by the game tick, facing (their direction + the camera's quarter turn) of four views.
- Ball washer (case 3, EXACT): sprite 0x183 `bldgs/upgrade bwasher` (the same in every theme) in palette 0x3d
  (`bldgs/upgrade bwasherPal`), facing its way; frame 0, or while its tile has the 0x4000 flag (a golfer washing sets it with
  the counter at 0) the tile's counter until it reaches the frame count. The port drew nothing for it before.
- Driving range (case 10, EXACT): drawn tile by tile over its 5 + level square, its direction forced to 0. First column: the
  shop 0x1b6 + level on the anchor tile (level 2 adds the animation 0x1bf except in the Desert) and a platform top 0x1b8
  (0x1c0) with its flat base 0x1b9 (0x1c1) on every other tile. Other columns: fence 0x1be at the middle and the corner of
  the tile's outer edge on the first and last rows. A target green tile (type 1) gets the flag 0x1bd in view 0, its frame
  (column + row + tick) mod frames; tiles (2,2), (4,3), (6,4) the 100, 200, 300 yard signs 0x1ba..0x1bc (column 6 lies outside even the 6-tile range, so the 300 sign never shows). The port drew
  only the range's terrain before (`objects::driving_range`).

## Money over time, fees and quitting (main frame 0x40f5c0, fee routine 0x427380, mood routine 0x467a00)

Confidence: high. Implemented in `sg-core/src/economy.rs` and the game.
- Every 1024/(difficulty+2) ticks each active hole costs 1 unit (Maint./Interest), and each employee's wage is charged when
  rand(4 - difficulty) <= course rank. Wages per charge (units), basic/experienced: Club Pro 3/7, Ranger 2/3,
  Groundskeeper 2/4, Soda Vendor 2/5 (the hire screen shows them times 100 "per week"). Hiring is free; firing costs 25.
- No upkeep exists for terrain, paths, walls or buildings; no taxes, loans or interest on savings.
- At each month start (1024 ticks) debt pays cash/50 (2%, toward zero) under Maint./Interest.
- At each year end (8 months) negative cash moves the board one step (concerned, very worried, contract terminated); the third
  negative year end in a row ends the game, any positive one resets it. Sandbox games pay all costs but skip the board and
  the affordability check.
- An action is affordable when it costs under 1 unit, or no more than the cash, or in sandbox, or while the course has fewer
  than 3 holes.
- Course rank by holes: Municipal under 6, Daily Fee 6..9 (experienced staff), Country Club 10..17 (building upgrades, level 2
  art), Championship 18.
- Green fee per hole = the golfer's mood + 2 (Top 100 hole) + 2 (Top 18 hole) + the Airstrip's level + 2 (Gold member) or
  5 (Platinum member). The player cannot set a fee. (Earlier notes read the type bonus wrongly; corrected.)
- Golfers quit when their mood is below 0 between shots (not below -10).
- Weeds start from golfers: after a negative mood event, with chance (difficulty+1)/6, the golfer's tile gets a new growing
  weed (not on water, nor where a weed or footprint is). This answers the open question in "Staff".

## Placing buildings (main frame near 0x41f3a3, removal 0x40e400)

Confidence: high for the rules listed; the per-kind special cases (flower bed, landmark choice, home site value) partly.
- The cursor's footprint test (0x40db90) decides where a building may go and returns a clearing charge (trees, rocks, water
  under it; halved for a path). The cost is price x (level + 2) / 2 + clearing, booked to Facilities when placed. There is no
  "building lot" and no path needed to build; without a path joining it to the clubhouse a building is not operational
  (no income, monthly warning on Moderate and up).
- Each kind from the Putting Green up exists once, except the Snack Bar: building it again removes the old one and places a
  new one at level + 1 (an upgrade, with its cost); the exe only allows that from 10 holes ("Sorry, upgraded buildings are not
  available until you build beyond 9 holes."). The removal runs only when the kind's level (0x5a8c38) is not 0 (0x41f926,
  every record of the kind goes), and the Snack Bar's level is always 0: the refresh 0x42f340 raises the level of kinds 6 to
  16 but skips 7 (0x42f41e), and the load zeroes entry 7 of both tables (0x40fce9). So any number of Snack Bars may stand,
  each at the base price, its lot never greys out, and their look follows the course size (above), not a level (EXACT).
- Landmark cost (5 x id + 25) x 2 units, free when donated. Home sites need a site value of at least 50 (0x42ef40).
- Removal frees the record and turns the footprint into rough (deep rough on slots 12..15; water under a Marina in Parkland
  and Tropical), clearing its path marks; kinds 0..5 give their price back (landmark (level + 5) x 10).

## Golfers and shots (golfer update 0x4289e0, mood events 0x467a00, hole end 0x427380, planner 0x424120)

Confidence: high; read routine by routine, with the machine code where the decompile lost arguments. Implemented in
`sg-core/src/golfer.rs`, `planner.rs`, `course.rs` and `geom.rs`; docs/GAMELOGIC.md describes the behaviour.
- Golfer records: 152 of 0x100 bytes. Partners are slots g and g^1. Mood is the 16-bit field at +0xa4 (-10..10); the byte at +0x36
  is a separate momentum used only by pro golfers' shots, and it is what the shot planner reads as "mood" (so ordinary golfers
  always plan as if their momentum were below 2).
- Mood events: the event's amount is the table above; then an amount of -1 only counts for an ordinary golfer when the same event
  is among the last 3 (Easy), 5 or 10 (Hard) thoughts or the previous change was negative; other negative amounts become
  (amount - 1) / 2 except for the County commissioner; on Hard settings a negative event can pass event 0x2f to a cheerful
  partner. Snack (0x12), drink (0x19) and bench (0x1b) test hunger > 7, thirst > 7 and tiredness > 59.
- Walking: the speed is 6 minus the ground's walking cost (3..5, 3 when tired), 6 on a path, +1 for hurried golfers and on one
  tick in four; carts run at 8 + 4 per cart garage. Easy golfers walk slower (divisor 7 instead of 5).
- Arrival, detours, give-way, slow play, quitting, the swing and the ball are restated in docs/GAMELOGIC.md; the constants are in
  the code with the exe routine named.
- Quirks kept: the course record announcement compares with the table it has just updated, so it never happens; the ready test
  compares a y offset with a distance; ball tree sounds share slot 8 with a golfer's voice because the loader fills it twice.

## Garden items and undo (building tool 0x41f34e, undo 0x40a4e0)

Confidence: high.
- Paths, benches, flower beds, willows and scenic bridges are tile flags, not objects: a bench sets path + bench (0x220), a flower
  bed 0x5000 and turns the tile to rough, a willow turns it into an elm tile, a bridge sets path + scenic (0x120) on water.
- Each records an undo code and the amount paid; undoing gives exactly that back (booked to Build course). Buildings are never
  refunded: undo on one demolishes it.

## Building holes (painting 0x41fee2, layout pass 0x41353d, open hole 0x40e720)

Confidence: high (layout pass read from the machine code, where the decompiler lost call arguments).
- One hole is built at a time, number `next_hole` (0x5685f0). Painting a tee records it as that hole's back tee (and forward tee
  unless the game has two tees); a tee is one tile, so painting a second one for the same hole is refused with a message.
  Painting a green records the cup when the hole has none yet and the tile is not next to another green (or the tee is already
  down); the cup tile carries the hole number and 0x80. Painting over a hole's tee or cup takes the hole out of play (par 0)
  and lowers `next_hole` to it. With eighteen holes no more tees or new greens can be painted.
- While the hole being built has a tee and a cup, the main frame plans it with a trial golfer record (0x9a): first a golfer of
  the Length and Accuracy classes plans the tee shot only, then one of all three classes plays up to five shots from the tee,
  stopping when a landing is in a hazard (hazard byte above 1) or at the cup. The landings are kept and replayed until a
  terrain refresh clears game flag 0x40000. That refresh is 0x42f7a0 (its `and` at 0x42f929 is the only code that masks
  0x40000 out of the flag word); it has 16 call sites, among them the load (0x40bb19) and the championship course loader (0x40b99a). Neither the Course
  Report (0x44fb30) nor the instant shot analysis (0x41d0e3..0x41d8f3) reaches it through direct calls, so opening them
  plans nothing again (DERIVED: a call graph of direct calls; calls through pointers were not followed). From them: the tee facing (heading to the first landing), the length (sum of the
  shot distances in range units, only when the shots reach the cup), flags 0x1000 / 0x2000 when the cup is more than one height
  step above / below the tee, flags 0x20 / 0x40 when the line to the cup bends more than 1/36 of a turn one way or the other
  (holes shorter than 250 count as straight), and three yardage markers 4, 6 and 8 tiles from the cup on holes longer than 150,
  200 and 250. A marker must stand on fairway clear of its tile's non-fairway edges; the exe tries 25 headings around the line
  toward the first landing and keeps the last that fits.
- Opening (key H, or a click on the cup green of a hole with no par) needs the tee and the cup. Without a planned length it
  uses the straight distance, with a quarter of anything over 250 added. Par: 2 under 51, 3, 4 over 249, 5 over 474, 6 over
  625, after adding 25 to doglegs over 250 and taking 25 per driving-range level off lengths over 300. It clears the hole's
  statistics and the best rounds, sets the heading from the forward tee to the cup, and `next_hole` becomes the first hole
  without a par. Opening hole 1 moves the first employee's post a third of the way from the tee toward the clubhouse.

## Tile decorations: trees and weeds (main frame tile loop 0x413da3)

Confidence: high for the choice of sprite, palette and placement; screen offsets are converted to tiles at the default view.
- Tree (13), pine (14) and palm (15) tiles draw their own trees; elms and scenic tiles are drawn elsewhere. For each of the
  four axes through the tile the exe checks whether the two neighbours are both of the tile's scenery group or both not;
  0 such axes give the small sprite, 1 or 2 the medium, 3 or 4 the large. A tile with a variant byte (painted trees: the
  brush variant, 12..14) takes size `variant % 3` instead.
- Broadleaf: sprites 0x19b..0x19d (maple, Joshua tree, tropical brush), palette 0x25 + ((noise(a*256, b*256) / 32) & 3).
  A fully grown broadleaf with no broadleaf among its eight neighbours is drawn as the scenic elm in Parkland and Links.
- Pine: sprites 0x192..0x194, or the second species 0x198..0x19a where (noise / 13) & 4 (the variant's (v / 3) & 1 for
  painted ones); Desert and Tropical take the species' own palette, Parkland and Links one of four by the noise.
- Palm: sprites 0x195..0x197, palette 0x32 + ((noise(a*128, b*128) / 32) & 3).
- Small pines and palms are drawn as two trees on the tile; other trees once, nudged sideways by ((a + 3b) % 5 - 2) zoom
  units. The view is (a - 2b) & 3.
- A painted tile restarts its growth counter (flag 0x4000); a growing tree shows the counter as its frame, plays its sound
  (0x93 broadleaf, 0x91 pine, 0x92 palm) when it starts and stops growing at its last frame. See "Planting: trees grow".

## Planting: trees grow (tile loops 0x412354 and 0x413da3, brush 0x420561)

Confidence: EXACT for the counter, the frames, the end and the sound (read from the machine code at the addresses given);
DERIVED for the rate (the tile loops are inside the main loop with no branch around them, so they run on every pass);
WEAK for a game loaded mid-growth (the save format was not checked for the counter). Implemented in
`sg_core::decor::sprout_frame` and `App::update_tree_growth`.
- A newly planted tree springs up from a seedling: the tree sprites hold their growth in their own frames. Every tree file has
  4 views of 11 to 16 frames (`Flics/Trees/*.flc`: maples 16, Scots pines 15, palms and tree cacti 13, pines, firs, Joshua
  trees, cacti and the Links trees 12, small and medium spruces 11; the scenic trees: plum and dogwood 15, willow 14,
  scenic elm, Japanese maple and peach 13, cypress and scenic tree 12), frame 0 a sprig a few pixels high and the last the
  grown tree, and
  each `...Shadow.flc` has the same frames, so the shadow grows with the tree (the shadow is drawn with the body's frame).
  Nothing is scaled. The free set's tree sheets have the same frame counts, also drawn as a growing tree. The
  scenic elm (`Flics/Scenic/ScenicElm.flc`) is the one file whose header does not add up: 4 views of 12 frames, but a
  frame count of 52 and 56 frames stored. The exe takes the header as it is (EXACT: the FLC open 0x482c07 keeps the crop
  origin and canvas, 0x48236d builds the view table from offsets 96 and 98 with frames per view + 1 frames per view, the
  sprite loader 0x404120 keeps 12 as the frames per view), so view v starts at stored frame 13 v, and the lone broadleaf
  branch (0x4143d5) draws frame 11 of view (a - 2b) & 3 queued at the tile's point (0x462a30, box 100 x 100, zoom 4,
  palette 0xa6), the trunk's foot (crop origin (199, 168): pixel (41, 72)) on the tile centre. The port read the file as a
  plain animation until 0.5.6 (52 frames, anchored at the middle of the bottom edge), which put the trunk 14 px left of
  and 13 px above the tile centre (issue #93). The free set's elm keeps its own plain 52-frame layout.
- The brush (0x420608) sets the tile's flag 0x4000 and its counter (byte array 0x578804) to 0 on every tile whose type it
  changes, whatever the brush; the same tile repainted with its own type is left alone. The building tool does the same for a
  scenic tree (the willow tool, `place_tile_item`) and for a new flower bed.
- The main loop draws a frame every (0xaf, or 0xfa with game flag 0x20000) / 2 = 87 (125) ms (wait at 0x41e65f, without the
  wait in the fast mode). In each frame the tile loop 0x413da3 reads the counter of a flagged tile and adds one
  (0x413df7; one in eight chances only while a weed stands there), clearing the flag once it is past 24 (0x413dfd). The
  drawing does not stop for the pause (flag 4 only stops the tick at 0x41762f), so a tree planted while paused grows too.
- Tree, pine and palm tiles (0x4142a0, 0x41456b, 0x41477d) draw the counter as the frame of the tree (both trees of a pair),
  play the tree's sound (0x93 / 0x91 / 0x92, volume 100 / 50 / 50, 0x4481b0) when the counter is 0, and clear the flag when the
  counter equals the sprite's frames per view less one (0x53f3e8). So a tree grows in 11 to 16 frames, about 1.0 to 1.4 s, the
  same in every theme and for every brush (woods, pine, palm: maples, Joshua trees, tropical brush, pines, firs, spruces,
  cacti, palms). While growing, a broadleaf is never swapped for the lone scenic elm (that test is in the grown branch,
  0x41439c), so a lone broadleaf grows as a maple and then stands as the elm.
- A scenic tree (scenic elm tile, 0x412c59) grows the same way with sound 0x93; its bed of flowers (0xfc) does not. A flower bed
  piece (0x41338d) shows the counter as its frame and ends the growing at its last frame (counter set to 0xff).
- A weed on the tile: the weed branch (0x41404e) sets the tree's counter to -1, so the tree is drawn grown.
- A tile off the screen (0x42f940 fails, 0x413e23) drops the flag once its counter is past 0: trees planted out of sight are
  grown when next seen, without the sound.
- Gameplay: the flag is read elsewhere only by the golfers' weed complaint (0x425900: a weed counts once its tile is no longer
  flagged), the groundskeeper (0x40342f) and the pointer's tool picture (0x419d53, 0x41a9c8: none over a growing tile). The
  golfers, the ball and the ratings read the tile's type, which changes at once: the tree is there from the click.
- The land generator never sets the flag, so the trees of a new course stand grown.
- The port keeps the frames drawn per planted tile for the drawing only (`App::sprouts`), advanced by the exe's 87 ms frames
  on the clock or by the game's ticks when they come faster, so a grown tree is drawn exactly as before and the simulation's
  tiles are not touched by the drawing; a game loaded shows its trees grown.
- Weeds: crabgrass (0x184) on types that are no hazard, the theme's weed (0x190: dandelion, oil slick in Desert, dry grass in
  Tropical) elsewhere; frame = last frame - (b & 2) - (a & 1), never below (a + 2b) & 3, the growth counter while growing.

## Tile decorations: flags, tee markers, benches, ornamental trees (tile loops 0x410604 and 0x412354)

Confidence: high for sprites, palettes and the rules. Flower beds (0x41266b, `sg_core::decor::flower_bed`): the design byte is
shape var / 5 (pieces 0x1a2 + 6 * shape: single, 1, 2, 3, 4 sides, corner) and colour var % 5 (palette 0x2d + colour, 0xbb
while weedy); the mask of the four orthogonal neighbours that are beds of the same shape on the same level (0x543018) picks
piece and view from the 16-entry table at 0x4c2f28; a gazebo or topiary (0x1b4/0x1b5, palettes 0x96/0xbc) stands in some
2 x 2 blocks. Beds and waterfalls are painted at once in the tile loop (0x4628d0), under the sorted sprite queue (0x462a30).
- Cup tile: the theme's flag pops up (0x185 + theme) while the tile grows, then waves (0x189 + theme) in view
  clamp(mood sum * 100 / (tee shots + planned shots / 2 + 4) / 10, 0, 3); a hole not yet open shows view 1. Palette 0x63.
- Tee of an open hole: two markers, red (par 3), white (par 4) or blue (par 5 and up), either side of the tee across its
  facing: 4 and 2 zoom units out on a diagonal heading, 5 and 3 on a straight one. The exe also rewrites the tee tile's
  variant from the facing and the dogleg flags, which picks the tee's ground texture.
- Bench tile: one seat per heading a golfer can sit facing (0x407400), sprite 0x208 + variant % 7 with its own palette,
  4 and 2.5 zoom units toward that side; a tile with no such heading loses its bench flag.
- Scenic elm tile (the willow tool): a bed of scenic flowers and an ornamental tree, plum, dogwood, elm, Japanese maple,
  cypress, scenic tree or peach by variant & 7, or the willow (coloured by the noise) for 0.

## Buying land and home sites (land screen 0x4587a0, lot value 0x42ef40, main frame 0x417a08)

Confidence: high.
- Nine tracts of 16 x 16 tiles from (1, 1); a tract is for sale while it holds out-of-bounds tiles. Price: f = 5, plus
  2^purchases for each out-of-bounds tile with chance 1/3; price = f * 20 / 100 thousand dollars. The rolls repeat on every
  redraw of the screen (consuming the generator) but the first prices stay. Buying restores the tiles the land generator had
  marked out of bounds. A bought tract keeps a price of $5,000, and clicking it charges that again and still counts as a
  purchase (an exe bug kept as is).
- A home site needs Silver or better members to outnumber the sites, and a lot value of 50: the twelve tiles around the 2 x 2
  lot (rough 12, water 32, trees 25 or more, other lots -16, tees, greens and fairways -8, ...) times the best hole fun over
  distance (fun = mood sum * 1000 / (planned / 2 + 4 + tee shots) + (3 - difficulty) * 100, +100 each for Top 100 and Top 18
  marks; distance in tiles to tee, cup or the far yardage marker, plus 8), divided by 40; a Marina in use adds a third per level.
- Placing sells the lot at once for a quarter of its value (Home Sites); demolishing buys it back for its smoothed value / 50
  plus half its value. At each charge interval every (difficulty + 2)th object, starting at (tick / interval) % (difficulty + 2),
  re-values its site: v = value + v - v / 12. The site shows a sign below 200, a house being built below 600, then a house.
- Path tiles on water are bridges (0x41192c). With no path neighbour on water: a scenic bridge (one of eight looks, the tile's
  low flag bits) for the bridge tool, otherwise a deck end cap on either side. Connected to other water path tiles: the deck
  piece by the four-neighbour path mask (straight, corner, T, cross, with a view per mask), a reflection under straight
  pieces, caps toward dry path neighbours, and a ramp where a straight piece meets land on one side (which ramp view goes
  with which side is inferred from the order of the exe's cases).

## Golfer stories (story table 0x4659a0, pairing 0x45de80, beat 0x466370, choice 0x4669f0)

Confidence: high.
- Every *.txt in the theme's folder (the Standard folder when it has none) is a story: a title line, then four scenes, each an
  opening line and indented replies, best first. The exe stores the file names 100 bytes apart but reads them 50 apart, so
  story id 2i is file i and odd ids are empty; the tutorial id is the OpeningDay file's list index used as an id (kept).
- The first eight letters of the file name are conditions on the pair (genders, marital status, trait bits, ages) and the
  landmark the story gives. A pair gets one of up to three random stories that fit and are not being played on the course;
  the opening pair before tick 0x800 gets the tutorial. After N Happy Endings a pair keeps its story with chance 7/N.
- Pairing also sets both moods to 2 + compatibility (5 less the differing trait bits).
- A beat needs the pair on one hole, both standing, within 0x3000 / (scene + 6) map units, 150 ticks since the last beat on
  the course and the owner's smoothed mood above 4 * scene + 4. The player must be watching (0x428c07..0x428c8e): no ticker
  message up (0x569498), the closest zoom (0x4c2844 at 4) and the owner's screen point, as the golfer drawing last stored it
  (+0x08/+0x0c, -1 when not drawn), inside x 51..749, y 51..449 of the 800 x 600 screen. The partner's reply is
  (mood - 1) / 2, capped below the best after scene 1, nudged by the newest thought and a "stories go well" landmark. The best
  reply passes the scene (owner mood + 1), one less fails quietly, lower fails with owner mood - 1; a failed scene goes back
  and the owner's smoothed mood loses a third.
- The lines show only as bubbles over the two golfers (thought type 0x32 in the thought pass 0x416a15, 0x416b5e..0x416d38),
  at zoom above 2 whatever the thoughts option, while the golfer's bubble timer is 1..7 (7 at the line, one less every 8
  ticks; the partner's starts at 10, so its reply appears about 24 ticks after the opening line). Each is the line, centred
  12 pixels left of the owner or right of the partner, its top at zoom * 10 + 7 (owner) or - 7 (partner) above the pair's
  mid height ((partner y - own y) / 2), on an 11 pixel bar of 15-bit 0x2008 the text's width + 8 wide (0x480b00), with the
  ball piece (0x5a58c4) and the halo head of the golfer's face of the moment at half size (0x473cb0 scale 1/2) 42 pixels
  above the bar: left of the owner's bar (x = bar left - 56), right of the partner's (x = bar right - 12) with the head
  mirrored (scale -1/2, anchored 36 pixels in; where the mirrored draw lands is not decoded, the port centres it there).
  Font and colour as the other thoughts. Nothing else on screen shows them.
- Passing scene 4 is a Happy Ending: the hole is marked in both members' records (worth membership points and a good thought
  later) and the story's landmark type becomes available and free once, if a random walk from the owner reaches rough.

## Special visitors (pairing 0x45de80, verdicts 0x4266b0, celebrity homes 0x417a08)

Confidence: high.
- The second golfer of pair number v = (slot / 2) % 6 becomes a visitor when: v = 1, a CEO (at most 8 a game, CEO k needs hole
  2k + 2); v = 3, the County commissioner (not on islands, rating above (purchases + 2) * (difficulty + 2) * 50); v = 5, the
  Wealthy heiress (rating above (donations + 1)^2 * 25). The rating is fun on the two easier difficulties, skill (hundredths)
  on the harder ones. No visitors in sandbox games. Visitors get four random special skills plus fixed ones, values 1..8.
- A visitor is pleased after playing to the last hole with mood 3 or more: the CEO invests $5,000 ($10,000 at mood 5 or
  more), the commissioner approves an expansion (the land offer follows), the heiress donates a landmark type (free to place
  once). Otherwise only a message.
- Each re-valued home site draws a celebrity; an unowned site worth more than (300 * homes bought + 400) * (difficulty + 2)
  is bought as a vacation home. No money changes hands.


## The player's pro (round start 0x40f190, aiming 0x41b20f, skills 0x409620 and 0x407e00, match money 0x427380)

Confidence: high unless marked.
- Panel button 1 asks for a practice round and drops a pending challenge's flag; button 2 asks for the match while a challenge
  is pending. Both need two holes, no tournament and the pro off the course. The round starts next frame: golfers waiting
  or unstarted on hole 1 go home, an even slot and the next one are made partners; in a match the even one becomes the
  famous golfer (his table skills, stake nibble L*16 + 7), and the odd one the pro (stake nibble 4, his own skills) at his
  employee's place. The employee is hidden while he plays and stands where he finished.
- Each full shot off the green 25 or more yards from the pin waits for the player. The aiming frame snaps to the hovered
  tile's nearest corner when the pointer is closer to it, limits the distance to the shot type's range (high 13/18, low
  1/2), refuses fade, draw and high from a hazard (sound 0x18) and picks a preview club; a click is refused for the first
  ten frames. The real shot goes to the centre of the tile whose corner was chosen. The aim line uses fractions 5, 9, 12,
  15, 16 and 20 of the distance over 20 (16 for the high shot), bending by a sixth of a turn times the shot shape (the
  second point's bend and the heights are medium confidence).
- When a shot of the pro ends on a playable lie and beats (D + 1) times a bar that grows with his skills, difficulty and the
  shot's difficulty, one skill grows (picked at random among those the shot showed: putting for a shot played from the
  green, recovery from a hazard, luck after a tree or a hole-out, driving off the tee, the shot shape, power when the shot
  beat his range, irons for clubs 3..10; up to 100 draws of rand(12), cases by the table at 0x4095f4, and only after 50
  draws, or at once for a hole-out, the fallback: putting when the ball rests on the green, else luck. So a straight Lob
  Wedge approach onto the green, or one whose skills are capped, grows putting: re-read for issues #82 and #83), up to
  6, 8, 10 or 99 by course rank; a new skill starts at 3 - difficulty. Ending in a hazard may
  cost a skill above 3 one point and his momentum.
- A famous golfer challenges when a newcomer with all three skills arrives after the first year, hole L + 3 exists and no
  pro is out; the challenger's skill total is close to 20 + 5L. Each hole of the match is worth 20L units, and the match
  again; a loss or a tie lowers L, a win adds an accomplishment (three skill points).

## SGA tournaments (evaluation 0x44fb30, offer 0x418000, field 0x46c970, checklist 0x46d200, results 0x45a090, cleanup 0x46d0c0)

Confidence: high unless marked.
- The evaluation scores ten criteria from 0 to 10 against the course class (Municipal under 6 holes, Daily Fee to 9, Country
  Club to 17, Championship at 18): length against (ideal holes * 100 / 18) * (5 * class + 57) yards, the number of holes,
  time against 235 minutes, average hole fun against 109, and counts of varied, scenic, length, accuracy and imagination
  holes against the class's count (5, 9, the holes built, 18), and facilities against half of it. Any 0 fails the course.
  The event's name follows the score in steps of 5; the first prize is ((score - 50) / 5 + 5) * (class + 1) * (holes + 1)
  * 2 thousand dollars. A passing evaluation also lights the match button (the exe sets both flags).
- The offer comes when tick % 0x2000 == 0x1000, outside sandbox games, with the pro off the course.
- The field: two players for each hole (slots 2(h - 1) and 2(h - 1) + 1, starting on hole h and playing round), waits that
  make the earlier holes start later, moods 3..6 (5 on Easy); the pro is slot 1. Each famous pro is drawn with a weight
  (rating - 10)^2 / ((5 * difficulty + 20) * 2) against a window that grows with the purse, the club's cash and the number
  of tries; repeats become pro 0 after 800 tries. The roster and member records are saved and come back afterwards.
- The checklist writes the tournament par at once (3; 4 past 299 yards; 5 past 499); an unticked change gets par + 1. TV
  towers (and booths on the last two holes) go up to seven random steps from the green along the hole's facing, on the
  first rough or tree tile from the third step. Smooth greens and deep rough go to the shot planner.
- The leaderboard ranks by strokes against par over the holes played, ties to the lower slot. Prizes run down the top N
  places (purse, then two thirds of the one before). The pro's prize is paid to the club; first place brings 3 trophies,
  second 2, others 1. The cleanup's par restore works on the record after the last hole, so tournament pars stay; the port
  leaves that record alone instead of writing it.

## Play a Championship (title menu, 0x46ddd0; pro files 0x437910 / 0x437fa0)

Confidence: high unless marked.
- The title menu's Play a Championship asks the difficulty, then a course saved for championship play and a pro file
  from the championship folder, then sets cash to 1000 units, the tick to 0x2c00 and the game flags to championship mode
  only, and sets up the tournament field at once (no SGA evaluation; the purse defaults to 20 per hole). In this mode the
  field's pros are drawn with a random share of their weight, the pro starts at the clubhouse with the file's skills,
  every preparation item is taken without asking, the leaderboard names the event by difficulty, no accomplishments are
  earned and no wages are charged; closing the results returns to the title menu.
- A pro file is the 0x230-byte roster record, 25 custom sayings of 50 bytes, 16 skill bytes, the marker "*PCXFILE" and
  a 140 x 420 picture of three portraits. Nothing writes one automatically.

## Celebrity residents (0x4011e0, 0x4012d0, 0x4017d0)

- A celebrity's home site is drawn as one of two houses chosen by the parity of the object's slot (the other four the
  exe loads are never reached). One resident per home walks a 4 x 4 grid of half-tile cells (16 steps a cell), stands,
  and at the lot's edge, one time in 24 (64 in a tournament), plays a voice line and a signature move. Off screen it may
  go indoors for 500 frames. Demolishing the site removes it. No money or mood comes of it.

## Wildlife and water (0x405e30, 0x430360, main frame 0x410d00..0x412abb)

- 128 animal records. A retyped tile draws one in eight times; a random record must be free; up to ten random kinds
  are tested against the habitat type and theme of a tile next to it (the kind table is data that is not available).
  A leader and one young follower (the exe's group loop stops after one) drop in over 20 frames.
- Each animation cycle a leader calms down one time in three, flees from golfers or low balls within two tiles (the
  golfer gets event 0x27, +1 mood below Difficult), keeps to its habitat or rough, and walks, stands, goes down to eat
  or drink and loops; elk walk twice as fast, fleeing animals four times. A blocked step turns right and removes the
  animal one time in a hundred; out of bounds removes it.
- Four fly-overs: a balloon (lands on open ground, burner sound), a sailboat steering along water, a bird of prey per
  theme and a blimp; each appears one time in a hundred when idle (the balloon and blimp from the second year).
- Views (EXACT, 0x430360): an animal, the bird and a four-view sailboat moving along heading h (0 north, 2 east) take view
  ((camera eighths - h - 2) & 7) / 2 (eight-view sprites the same without the halving); the blimp, which always flies
  east, view (camera quarter - 2) & 3; the balloon view (row & 3) whatever the camera, its shadow (tick / 1000) & 3. The
  port had used h / 2 for all of them, so birds and the blimp crossed the screen facing the wrong way.
- Water depth: shore 0, next to the shore 1, open 2. Ripples on the shore below a water tile (two tiles in three),
  rocks and coral by fixed tile formulas in shallow flat water, dolphins every 64 frames on scenic open water, else a
  fountain (a rock in the desert). One splash at a time, 13 frames.

## Golfer thoughts (text routine 0x469b00, bubbles 0x416a15)

- Each mood event's line is chosen by the pair's relationship, the person's roster number, gender, the hole and the
  argument, with the golfer's name, the partner's name and an event noun (terrain, feature on a tile, animal) put in;
  some remarks are said by the partner. The bubble shows while the thought timer is 1..7 (about 56 ticks), white then
  grey below 5, tinted by the sign of the latest mood change.

## Accomplishments, event log and year end (0x46e7b0, 0x46e810, 0x40c6f0, 0x44cff0)

- 22 accomplishments, each earned once (tick and course kept); on Easy and Moderate the challenge, heroic and
  strategic holes are replaced by the first dogleg right, dogleg left and par 5 holes. The board opens twenty frames
  after an award; the pro's three skill points follow it.
- One event log entry a month (type in the high bits, a five-bit argument), shown by the year-end report with this
  year's and last year's cash, fun, skill and membership.
- Those figures come from a 500-month history (cash 0x51b388, fun 0x53e63c, skill 0x5409ac, members 0x520640, indexed by
  month % 500); the report compares this month's slot with the one eight months back. The main frame writes cash, fun and
  skill at each wage charge (every 1024 / (difficulty + 2) ticks, with the member count) and again at every month start
  (tick & 0x3ff == 0); the report itself stores the current member count in this month's slot (EXACT). The port only wrote
  at the charges, which on Medium and Expert never fall on the month start, so a year end showed This Year all zero, red.

## Help for new players: the unfinished tutorial and what the game does show (0x4604f0, 0x45fd80, 0x416305, 0x467a00)

- The exe holds an unfinished tutorial (EXACT, dead code): 0x4604f0 steps a counter (0x567a18) through two camera tours of
  a prepared course, "the SimGolf tutorial" (steps 1 to 11: what makes a hole fun, scenic terrain, doglegs, snack bars,
  benches) and "the Sim Golf Course Tycoon tutorial" (0x15 to 0x1d: holes that test length, accuracy and imagination), each
  step centring the view on a hole of that course and posting its text; any key steps on, Escape loads `Tutorial Save.sve`.
  The main loop runs it only while game flag 0x8000 is set. Nothing sets that flag or starts the counter (its only writes
  are the steps' own + 1 and resets to 0, and it lives in zeroed data, so step 0 returns at once), no menu offers it, and
  neither the prepared course nor `Tutorial Save.sve` is on the disc. The shipped game has no tutorial; the port has none.
- What the shipped game shows a new player, and the port with it: the property's welcome story at tick 0x20 (not in a
  sandbox) and the design tip ("looks hard, plays easy") at tick 0x1400 (in a sandbox too), both spoken by the course
  (0x45fd80); on Easy in the first year the advisor's line over the player's pro (0x416305: build a tee, a green, press H,
  build more holes, paths, buildings, employees, the nearest hole's fun, practice round, tournament); the first-time
  narration of each golfer reaction type (0x467a00's tail, Preferences bit 4, on at the start of a game); the hole opening
  and building unlock messages (0x40e720).

## The clubhouse pair screen (0x459850)

- Clicking the clubhouse (not in a tournament, once a hole is open) lists the golfers waiting, newest first. With two
  picked, they are swapped into the slots of the longest-waiting golfer's pair, marked as picked by hand (no visitor
  replaces them, a story is kept) and tee off at once.

## Report screens (F2 0x4546b0, F3 0x455ed0, F4 0x44f6b0, F5 0x456be0, F8 0x44e770)

- Comments: a hole counts an event when it changed a mood (and keeps its last argument); hole creation clears the
  counters, and at each month start every hole loses an eighth of its plays, mood sum, play time, quits and counters.
  The report lists up to twenty event ids below 50 by their total over the holes, with the hole where each is most
  frequent, total * 100 / tee shots in percent, and colours by the line's tone.
- Histograph: values squashed as v / 2 up to 500 and v / 10 + 200 above; the skill scale doubles above 25.00, the cash
  scale (1 to 80) follows the current cash; one step of 1 to 4 pixels a month; event markers at offsets cycling 10..450.
- Financial report: up to eight years of the ledger, zero cells blank, negatives in dark red (the exe draws a ninth
  column off the screen from the ninth year).
- Routing map: tile (a, b) at ((a + b) * 6 + 106, (b - a) * 3 + 441) coloured by terrain class; tabs for routing,
  employees (work-area ellipses: 24 tiles, 48 for groundskeepers, half again when experienced), course aura and home
  site value.

## Notes from the C++ port (main branch)

## Opening holes, building unlocks and course upgrades (hole-opened handler FUN_0040e720, golf_decomp.c near line 12572)

Confidence: the open rule and the unlock schedule high (read from the code and the unlock counter's start values); the effect wording of each unlock medium; the course stage names and what each stage changes low.
- A hole is built as a tee, then a green, and then it must be opened (the H key). Opening needs both a tee and a green to exist for the hole; otherwise the exe plays its error sound and does nothing. Golfers only play open holes, and the exe's text says a hole must be opened before the next one can be built. A tee already built for a hole must be deleted (right click) before it can be moved. At most 18 holes. The game text also says a building is not operational until a path joins it to the clubhouse.
- Opening a hole: the hole's length in yards is computed from the tee and green positions (a few adjustments: longer when a dogleg flag is set, shorter when the Driving Range upgrade level is high). The hole class from that length: up to 50 yards is class 2, up to 249 class 3, up to 474 class 4, up to 625 class 5, longer class 6 (this is the par). The announcement names the hole, uphill or downhill, and a dogleg left or right, then says it is now open for play.
- Unlock counter (0x5a6364). A normal new game sets it to 6; Sandbox mode sets it to 17 (everything available, money 100000 units, a flag set for all unlocked). A building type with index b can be built when the counter is greater than b. The building type names in the exe's table order (index = unlock level): 0 Pathway, 1 Benches, 2 Flower Bed, 3 Ball Washer, 4 Landmark, 5 Home Site, 6 Putting Green, 7 Snack Bar, 8 Pro Shop, 9 Swim Club, 10 Driving Range, 11 Cart Garage, 12 Marina, 13 Resort Hotel, 14 Airstrip, 15 Clubhouse.
- Each time a hole opens, with n the number of that hole: holes 6, 10 and 18 upgrade the course instead (below); otherwise, if n is greater than (counter minus 5) and the counter is at most 14, the building type at index `counter` unlocks and the counter goes up by one. From a normal start this unlocks Putting Green at hole 2, Snack Bar at 3, Pro Shop at 4, Swim Club at 5, Driving Range at 7, Cart Garage at 8, Marina at 9, Resort Hotel at 11 and Airstrip at 12. Hole 1 unlocks nothing. The build panel marks a locked building with a message that it becomes available later.
- What each unlock does, per the exe's text (effects not yet implemented here): Putting Green helps golfers with imagination improve their putting; Snack Bar feeds hungry golfers and pays extra; Pro Shop lets accurate golfers upgrade equipment; Swim Club starts golfers in a better mood (matched to the slot by the text order; the Tennis Court in this project's list is placed there by guess); Driving Range lets long hitters improve their length; Cart Garage speeds play; Marina raises home and lot values; Resort Hotel keeps golfers from tiring late in a round; Airstrip allows higher green fees. The Ball Washer improves the accuracy of golfers on its hole and cheers them (case 3, index 3, available from the start).
- Course stages: the strings "Municipal", "Golf Club", "Country Club" and "Championship" appear with text saying the course is upgraded, upgraded buildings become buildable, and more experienced employees can be hired for a slightly higher salary. The handler calls its upgrade routine when hole 6, hole 10 and hole 18 open (stage 1, 2 and 3), so those are taken as the thresholds. What the upgrade changes is not decoded.
- The advisor's first-hole script, in the order the exe shows it: build a tee, then a green, then press H to open the hole, then golfers arrive, then build more holes and make them different, add paths, buildings need a path to the clubhouse, flowers and benches cheer golfers, hire employees (the project's advisor text is its own wording).

## Single-player structure: visitors, goals, tournaments, membership, board (exe strings and the visitor handler FUN_004266b0)

Confidence: the list of systems high (the strings and screens exist); the investor payout medium; every threshold and trigger not decoded (marked below).
- Special visitors. Four kinds are announced as "is playing your course today": a corporate CEO (may invest in a seat on the board), a county commissioner (may approve a request to buy more land), a wealthy heiress (may donate a scenic landmark) and an international celebrity (may buy a vacation home on the course). Each has a yes and a no message; the no messages say the visitor will be back if the skill rating or the fun rating is over a figure. Landmarks are placed from the improvements menu and bring one of four effects nearby (golfer stories go happily, skills improve rapidly, no dandelions, happy thoughts). Thresholds and arrival timing: not decoded.
- Investor payout (handler at 0x4266b0): when the visitor leaves happy and the course has a rating tier above 2, the club is paid 5000, or 10000 when the tier is above 4, and the investor count is limited to 8 (the counter must stay below 8). The tier variable's meaning is not decoded.
- Professional accomplishments (a trophy list that also awards skill points for a customised player character): 1st Tournament, First match victory, First 9+ hole course, First 18 hole course, 1st Top 100 hole, 1st Top 18 hole, 1st Classic hole, 1st Challenge hole, 1st Heroic hole, 1st Strategic hole, 1st skill upgrade, 1st $500,000 Tournament, 1st $1,000,000 Tournament, first tournament victory (9+ holes and 18 holes), 1st Grand Slam course (9+ and 18 holes), Grand Slam victory per theme (Parkland, Desert, Tropical, Links), 1st 100 star rating.
- Tournaments. The SGA offers to hold a tournament with a first prize (shown in thousands); the tiers in the text are Jr. Qualifying School, SGA Qualifying School, Jr. Tour Event and Championship, SGA Amateur Championship, Senior SGA Tour Event and Championship, SGA Tour Event, SGA Players Championship, SGA Championship, Mini Slam and Grand Slam. A course that passes the stricter SGA evaluation (after an upgrade) doubles prize money. You start the tournament from a panel button; a leader board and results screen follow; the course cannot be saved during one. Famous golfers can also challenge you to a match with a wager per hole (match play, pay or collect). Offer rules and prize sizes: not decoded.
- Membership. Golfers can become members, graded Member, Silver, Gold and Platinum; there is a Membership Roster screen and a membership count that rises and falls; members pay extra per hole, like customised carts and pay a lot for home sites. A waiting list counter exists. Rules: not decoded.
- Board and finance: already in the port (two years to return to positive cash, concern, worry, termination).
- Golfer stories: a golfer's story has chapters (View Story, Next Chapter) and may end happily (joins the board, places in a tournament, buys a home) or not; the Happy Endings improvement makes stories proceed happily.
- Why golfers leave: too tired, too thirsty, too hungry, waiting too long, thinks the course needs improvement, clubs into the lake. Golfers have thirst, hunger, energy and attitude meters.
- Building improvements: a list of upgrades (higher greens fees, happier golfers, golfers become members, higher property values, faster play, sell lot for cash, helps accurate, hungry, long and imaginative golfers) at 5000 to 20,000; upgraded buildings are not available until the course has more than 9 holes.
- Information screens: Financial Report, Membership Roster, Professional Accomplishments, World Map, Best Scores, Top 10 Designers, SGA Evaluation, keyboard shortcuts.

## The player's character (strings in the exe, character files on the disc)

Confidence: that the system exists and what it offers, high; the details of each part, not decoded.
- At the start of a game the player is offered "customize my character" or to stick with the default, named Gary Golf in the exe. The character can be given a name, a gender and a personality. The text says the player is represented by this character. The advisor lines are written in the first person ("Let's build our first golf hole", "If you hire employees I won't have to do everything myself", "I'm ready for a practice round", "I'm ready to play a tournament"), and a PARTNER token stands for the other golfer, so the advisor speaks as the character.
- Before playing the character's golf skills can be improved with skill points; more skill points are won for each accomplishment on the trophy list; a tournament preparation list can recommend adding three skill points. A warning appears when skill points are left unspent. The character plays the tournaments and matches.
- The character editor lists gender, skin tone, hair colour, pants colour, shirt colour, face, adult or child, body type, with save and load of character files and an "update bio" button. A record shows rounds played, handicap and low round.
- On the disc: Themes/<pack>/*.chr (a character file with sprites and the character's comments in it, about 40 KB each), Themes/Standard/*.glf (golfer files such as the famous golfers) and progolfers.dta and celebrities.dta. The formats of .chr and .glf are not decoded.

## Game clock and the board (decoded)
* The tick counter at 0x834170 drives the calendar: year index = ticks >> 13 (8192 ticks a year), month index = (ticks >> 10) & 7. The year has EIGHT months: March, April, May, June, July, August, September, October. Displayed year = 2001 + year index. (Start year 2001 matches; one tick is a small game step, the real-time length of a tick is not decoded.)
* The year-end screen (function at 0x44cff0) is called when ticks % 8192 == 0 and the screen flag is clear. The same place decays several per-golfer arrays by one eighth.
* Board rule at year end (not in sandbox, flag 0x1000000 of 0x59e7b8): cash (0x571fd4, units of 100) below zero moves a strike counter (0x5a6374): 0 to 1 "The board is concerned about our negative cash situation. You have two years to return to positive cash."; 1 to 2 "The board is very worried about our lingering debt. You have one more year to get out of debt."; the third negative year end "You have been unable to make a profit on this course. Regrettably, the board has terminated your contract." Cash at or above zero resets the counter to 0.

## SGA evaluation and tournaments (decoded, function 0x44fb30; implemented in sg/sga.h, not yet wired to the sim)
* Course grade from the number of open holes H: up to 5 Municipal, 6 to 9 Golf Club, 10 to 17 Country Club, exactly 18 Championship (more than 18 gives no grade).
* Ten criteria, each scored 0 to 10 and drawn as pips; a 0 prints "not acceptable" and makes the total -999; otherwise the total is the sum (max 100). Targets: five, nine, H-1 or 18 holes by grade.
  1. Length of Course: ideal yards = ((target*100)/18) * (grade*5 + 57). Eighteen holes: 10 - (ideal - yards)/100; otherwise 10 + ((yards - ideal) * (grade+4) * 5) / ideal. Clamped.
  2. Number of Holes: 10 - |target - H| * (4 - grade).
  3. Time to Play: 10 - (minutes - 235)/6 (C division); a result of 0 under 301 minutes becomes 1. The minutes are the sum over holes of (hole time total / rounds counted) / 40.
  4. Fun Factor: (fun% - 109)/10 + 10, where fun% averages a per-hole figure that can exceed 100.
  5 to 9. Variety, Scenic, Length, Accuracy, Imagination holes: count - target + 10. Scenic counts a hole when half of one stat plus two more exceeds 7 (the stat meanings are not decoded). Length/accuracy/imagination counts come from a comparison of golfers with and without the skill; the length differential threshold is 25 on difficulty 0 and 50 otherwise.
  10. Facilities on Site: (kinds of facility built - target/2) * 2 + 8, kinds counted from bits 6 to 19 of a built-types mask (0x5a6370).
* Totals of 90 or more spawn extra objects on holes 9 and 18 (object kinds not identified).
* Tournament by total: under 45 Jr. Qualifying School, then every 5 points: SGA Qualifying School, Jr. Tour Event, Jr. Tour Championship, SGA Amateur Championship, Senior SGA Tour Event, Senior SGA Championship, SGA Tour Event, SGA Players Championship, SGA Championship, and from 90 the Mini Slam (Grand Slam for an 18 hole Championship grade course). A total of 0 or less prints "Improvement Required" and no tournament.
* First prize in thousands = (((total - 50)/5) + 5) * (grade + 1) * (H + 1) * 2. Each lower place gets two thirds of the place above. A prize of 0 is replaced by H*20 - 20. When the winner is the player slot (slot 1), the club's cash rises by the prize and a "fame" counter (0x5787cc) rises by 4 - place (at least 1).
* The offer: when ticks % 8192 == 4096 (the start of July), no tournament is pending (0x5a59f8 is -1) and the flags 0x1200000 are clear, the evaluation runs silently and, if it yields a prize, the SGA offers: "The SGA is interested in holding a tournament at your course. 'We'd like to schedule the <name> at your course with a first prize of <n>,000. Open Golf Tournament here as soon as possible.'" Playing the tournament, the field, scoring and leaderboard are not decoded.

## Heights on the screen, elevation edits, the end of a career, tournament pace (decoded)
* The height step at 0x4c2e00 is an int that nothing writes; its initialised value in the publisher exe's .data is 5. The
  ground lifts a corner of height h by (h - 3) * 5 * zoom / 4 pixels (zoom 0x4c2844, 1..4); a balloon climbs while it is
  below corner(x, y) * 5 + 60 (or + 40) (0x40c170 gives 3 off the map).
* The ball in the air (0x415652..0x4157b5) is drawn (5 * zoom * height) / 5 / 16 pixels above its ground point (height +0xdc,
  each division toward zero), so height * zoom / 16; its shadow stays on the ground (sg_core::flight::ball_lift).
* The aim line (0x41bb13..0x41c0bd): the points of sg_core::pro::aim_line are drawn twice, in black one pixel below their
  ground points (the shadow) and in white lifted by 0, A/3/8, A/2/8, A/2/8, A/3/8, 0 (and 0) pixels, A = zoom x distance x
  (3 for the high shot, 0 for option 4, else 2); line width 2 at zoom 4, 1 below (3 with the flag at 0x5a9cbc).
* Elevation (0x41d997 lower, 0x41db46 raise, sounds 0xc8 / 0xc7): heights are the bytes at 0x5a4998 + 51a + b. Vertex: +1
  clamped to 3..13; -1 clamped to 3..13 when the relief byte (0x571ff6 + 46 * site) is 2 (hilly), else to 3..10. Square: the
  lowest corners of the block (a..a+1, b-1..b) +1 while below 13, or the highest -1 while above 3, without touching the
  vertex first. Area: the vertex edit, then 0x406f20 / 0x406f90 over the 5 x 5 vertices with the kernel at 0x4c2f68 (no
  bounds or range checks). Nothing else changes: the refresh 0x42f7a0 only rebuilds the derived levels and wall bits, and
  the terrain wrapper 0x449fa0 walks each DLL tile corner to the exe's height with elevateCorner / lowerCorner.
* The end of a career: see docs/DECODE_WORLD2.md 6.5.
* Tournament pace: the tick advances once per frame (0x41762f) whatever the game mode (only the pause flag 4 stops it), the
  golfers' routine 0x4289e0 runs once per tick, and the year end is skipped only in championship play (0x4182e6, flag
  0x4000000), not in a tournament. In a tournament (flag 0x200000) every golfer walks one speed step faster (the walking
  step in 0x4289e0), the
  cup is smaller and the putting test stricter; nothing skips walking or waiting and time is not compressed. The "fast"
  flag 0x59b04c, which would double walking and skip the frame wait, is never written. A round of four to five hours of
  game time (the SGA's "Time to Play": a hole adds half its ticks and the sum is divided by 40, so 80 ticks a minute) is
  about 18,800 ticks, so an 18 hole tournament runs over two
  game years in the exe too.
