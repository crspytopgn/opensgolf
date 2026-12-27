// A shared club: one Durable Object per club, holding the players' WebSockets (hibernating: an idle club costs nothing),
// the club's clock and the order of actions (room.js), the latest save and every action since it.
//
// The server never runs the game. Every player's game plays the same ticks with the same actions in the same order
// (crates/simgolf/src/mp/lockstep.rs), so any player's save is everyone's game. A joiner is sent the latest save and the
// actions since it and plays up to the clock; the room asks the longest-on player for a new save now and then, so a
// joiner has little to catch up. Nobody on: the clock stops (the club is paused), and goes on when someone joins.
//
// Messages: crates/simgolf/src/mp/session.rs ToServer and ToGame, as serde JSON.
//
// Copyright the OpenSGolf contributors. GPL-2.0-or-later.

import { noteActivity } from "./activity.js";
import { RoomCore, pausedAt, tickAt, withRate, LEAD_MS, TICK_MS } from "./room.js";

/** The network protocol (mp/version.rs PROTOCOL). */
export const PROTOCOL = 1;
/** Players on at once. */
export const MAX_PLAYERS = 4;
/** The largest message from a game, in characters (a save is the big one). */
export const MAX_MESSAGE = 4 * 1024 * 1024;
/** The largest action, in characters. */
export const MAX_ACTION = 4096;
/** Ticks between saves asked for (about 3 minutes at normal speed). */
export const SAVE_EVERY = 2000;
/** Hashes kept per club, for the out-of-step check. */
const CHECKS_KEPT = 32;
/** A player's unchanged aim within this long of their last one is not passed on, in ms. Games up to 0.9.18 send the
 * pro's aim every frame while aiming in a shared club (60 actions a second for one unchanged aim). */
export const AIM_REPEAT_MS = 2_000;
/** Aims passed on before an unchanged one is held back. The game's aim lock (sg-core pro.rs aim_lock, 10 when the pro
 * starts aiming) counts down one per aim applied, and a swing is refused until it is 0: holding back a still pointer's
 * aims from the start would leave a click doing nothing for up to 20 s. */
export const AIMS_FREE = 12;
/** A pause this long in a player's aims ends their aiming spell, in ms: the next aims (the next shot's, at the same tile
 * when the pointer has not moved) count down the lock again. The aiming frame sends an aim every frame while it is up;
 * between shots (the swing taking effect, the ball's flight, the pro's walk) it sends none. Without it, a still pointer's
 * next shot had its aims held back from the first when the last shot's swing came from another player, or when an older
 * game's aims went on for the moment its own swing took to come back. */
export const AIM_GAP_MS = 1_000;
/** How long actions wait in memory before they are stored together as one row, in ms. A building player sends many
 * actions a second (a brush dragged, ground raised); one row per action, its delete at the next save and the room's
 * row rewritten each time came to about four storage rows written per action, enough for one busy club to use up the
 * account's free daily Durable Object writes in an hour. A pending timer keeps the object from hibernating, so nothing
 * waiting is lost to that; a redeploy drops the sockets too, and the games load again. */
export const FLUSH_MS = 2000;

/** The parts of a game's Compat that differ from the club's (mp/version.rs Compat::check), by name. */
export function mismatches(ours, club) {
  if (!ours || typeof ours !== "object") return ["protocol"];
  const parts = [];
  if (ours.protocol !== club.protocol) parts.push("protocol");
  if (ours.version !== club.version) parts.push("version");
  if (ours.log !== club.log) parts.push("log");
  if (ours.fix_bugs !== club.fix_bugs || ours.random_trees !== club.random_trees) parts.push("rules");
  if (ours.map !== club.map) parts.push("map");
  if (ours.extras !== club.extras) parts.push("extras");
  if (JSON.stringify(ours.packs) !== JSON.stringify(club.packs)) parts.push("packs");
  return parts;
}

/** Whether dotted version `a` is `b` or newer ("1.0.0", "0.9.28"). */
function notOlder(a, b) {
  const n = (v) => (/^\d+(\.\d+){0,3}$/.test(v) ? v.split(".").map(Number) : null);
  const x = n(a), y = n(b);
  if (!x || !y) return a === b;
  for (let i = 0; i < 4; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
  return true;
}

/** Releases that can't bring an older club up themselves (Hello's `updates`, which a later release will send) but go on with
 * the clubs of the one before just the same, by the club's release: 0.9.29 changed nothing a club's save or hash holds. */
const PLAYS_ON = { "0.9.28": "0.9.29" };

/** The record the clubs list shows: a club nobody is on, as the release that can go on with it unaided reads it. */
export function listed(compat, players) {
  const version = PLAYS_ON[compat.version];
  return players || !version ? compat : { ...compat, version };
}

/** Whether a game that differs from the club's (`parts`, from mismatches) is only a later release of it: the same rules
 * and packs, with nothing older. Such a game reads the club's save and actions, so it can bring the club up to itself. */
export function isUpdate(ours, club, parts) {
  if (!parts.length || !isCompat(ours) || parts.some((p) => !["version", "log", "packs"].includes(p))) return false;
  if (!notOlder(ours.version, club.version) || ours.log < club.log || ours.packs.length !== club.packs.length) return false;
  return ours.packs.every((p, i) => {
    const [a, b] = [p.split("@"), club.packs[i].split("@")];
    return a[0] === b[0] && notOlder(a[1] || "", b[1] || "");
  });
}

/** Whether a Compat record is well formed (what a new club is made with). */
export function isCompat(c) {
  return !!c && typeof c === "object" && c.protocol === PROTOCOL && typeof c.version === "string" && c.version.length <= 20
    && Number.isInteger(c.log) && typeof c.fix_bugs === "boolean" && typeof c.random_trees === "boolean"
    && Number.isInteger(c.map) && Number.isInteger(c.extras) && Array.isArray(c.packs) && c.packs.length <= 64
    && c.packs.every((p) => typeof p === "string" && p.length <= 80);
}

const isPlayerId = (s) => typeof s === "string" && /^[0-9a-f]{16,32}$/.test(s);

export class Club {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
    this.sql = ctx.storage.sql;
    this.sql.exec(`CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL)`);
    // the old log (one row per action), still read until the next save clears it; new actions go to `chunks`
    this.sql.exec(`CREATE TABLE IF NOT EXISTS log (seq INTEGER PRIMARY KEY, tick INTEGER NOT NULL, msg TEXT NOT NULL)`);
    // the actions since the save, a few seconds' worth per row: `last` is the row's latest tick, `seq` its last number
    this.sql.exec(`CREATE TABLE IF NOT EXISTS chunks (id INTEGER PRIMARY KEY, last INTEGER NOT NULL, seq INTEGER NOT NULL, msgs TEXT NOT NULL)`);
    this.sql.exec(`CREATE TABLE IF NOT EXISTS save (id INTEGER PRIMARY KEY, tick INTEGER NOT NULL, data TEXT NOT NULL, extra TEXT NOT NULL DEFAULT '')`);
    this.sql.exec(`CREATE TABLE IF NOT EXISTS seats (player TEXT PRIMARY KEY, me INTEGER NOT NULL)`);
    this.checks = new Map(); // tick -> the first hash sent (kept in memory: a lost one only skips a check)
    this.asked = null; // {tick, me}: a save asked for
    this.pending = []; // actions sent but not stored yet (flush)
    this.timer = null;
    this.aims = new Map(); // me -> {text, ms, seen, n}: the player's last aim passed on, their last aim at all, and aims passed since another action or a pause
    this.load();
  }

  // ------------------------------------------------------------ storage

  get(k) {
    const r = this.sql.exec(`SELECT v FROM meta WHERE k = ?`, k).toArray()[0];
    return r ? JSON.parse(r.v) : null;
  }

  put(k, v) {
    this.sql.exec(`INSERT INTO meta (k, v) VALUES (?, ?) ON CONFLICT (k) DO UPDATE SET v = excluded.v`, k, JSON.stringify(v));
  }

  load() {
    this.info = this.get("info"); // {id, name, compat, owner, listed, made}
    const room = this.get("room") || { clock: pausedAt(0, 0), seq: 0, want: 1 };
    // the room's row is written when the clock changes, not per action: the numbers since then are in the log
    const seq = Math.max(room.seq,
      this.sql.exec(`SELECT COALESCE(MAX(seq), 0) AS n FROM chunks`).one().n,
      this.sql.exec(`SELECT COALESCE(MAX(seq), 0) AS n FROM log`).one().n);
    this.room = new RoomCore(room.clock, seq);
    this.want = room.want; // the rate to go on at when someone joins
  }

  saveRoom() {
    this.put("room", { clock: this.room.clock, seq: this.room.nextSeq, want: this.want });
  }

  saved() {
    return this.sql.exec(`SELECT tick, data, extra FROM save WHERE id = 1`).toArray()[0] || null;
  }

  savedTick() {
    const r = this.sql.exec(`SELECT tick FROM save WHERE id = 1`).toArray()[0];
    return r ? r.tick : null;
  }

  /** This player's number in the club (kept, so a player keeps theirs). */
  seat(player) {
    const r = this.sql.exec(`SELECT me FROM seats WHERE player = ?`, player).toArray()[0];
    if (r) return r.me;
    const n = this.sql.exec(`SELECT COALESCE(MAX(me), 0) + 1 AS n FROM seats`).one().n;
    this.sql.exec(`INSERT INTO seats (player, me) VALUES (?, ?)`, player, n);
    return n;
  }

  // ------------------------------------------------------------ sockets

  /** The sockets of players who have been welcomed, oldest first. */
  players(except) {
    return this.ctx.getWebSockets()
      .filter((ws) => ws !== except && ws.deserializeAttachment()?.me)
      .sort((a, b) => a.deserializeAttachment().since - b.deserializeAttachment().since);
  }

  send(ws, m) {
    try {
      ws.send(JSON.stringify(m));
    } catch {
      // the socket closed; its close event tidies up
    }
  }

  broadcast(list) {
    if (!list.length) return;
    for (const ws of this.players()) for (const m of list) this.send(ws, m);
  }

  /** Whether an action is a player's aim the same as their last one, a moment ago (not passed on). Any other action
   * of theirs (a swing, a shot type) starts the count again: the next aims count down the lock and redo the preview. */
  sameAim(me, act, now) {
    if (!act || typeof act !== "object" || !("aim" in act)) {
      this.aims.delete(me);
      return false;
    }
    const text = JSON.stringify(act);
    let last = this.aims.get(me);
    if (last && now - last.seen >= AIM_GAP_MS) last = undefined; // a new aiming spell
    const n = last ? last.n + 1 : 1;
    if (last && n > AIMS_FREE && last.text === text && now - last.ms < AIM_REPEAT_MS) {
      last.seen = now;
      return true;
    }
    this.aims.set(me, { text, ms: now, seen: now, n: Math.min(n, AIMS_FREE + 1) });
    return false;
  }

  /** Stores and sends what the room said. */
  publish(out) {
    let clock = false;
    for (const m of out) {
      if (m.Act) this.pending.push(m);
      if (m.Clock) clock = true;
    }
    if (clock) this.saveRoom();
    if (this.pending.length && this.timer === null) {
      this.timer = setTimeout(() => this.flush(), FLUSH_MS);
      this.timer?.unref?.(); // node (the tests): don't hold the process open
    }
    this.broadcast(out);
  }

  /** Stores the waiting actions as one row. */
  flush() {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
    if (!this.pending.length) return;
    const list = this.pending;
    this.pending = [];
    const last = Math.max(...list.map((m) => m.Act.tick));
    this.sql.exec(`INSERT INTO chunks (last, seq, msgs) VALUES (?, ?, ?)`, last, list.at(-1).Act.seq, JSON.stringify(list));
  }

  /** Every action from `tick` on (stored and waiting), in the order the games play them. */
  since(tick) {
    const list = [];
    for (const r of this.sql.exec(`SELECT msg FROM log WHERE tick >= ?`, tick)) list.push(JSON.parse(r.msg));
    for (const r of this.sql.exec(`SELECT msgs FROM chunks WHERE last >= ? ORDER BY id`, tick)) list.push(...JSON.parse(r.msgs));
    list.push(...this.pending);
    return list.filter((m) => m.Act.tick >= tick).sort((a, b) => a.Act.tick - b.Act.tick || a.Act.seq - b.Act.seq);
  }

  seats() {
    return this.players().map((ws) => {
      const a = ws.deserializeAttachment();
      return { me: a.me, nick: a.nick };
    });
  }

  /** The club list's row (D1, when the Worker has the database), after anyone joins or leaves or a save. */
  async list() {
    if (!this.env.DB || !this.info) return;
    const on = this.players().length;
    const tick = tickAt(this.room.clock, Date.now());
    await this.env.DB.prepare(
      `INSERT INTO clubs (id, name, version, compat, listed, players, tick, made, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
       ON CONFLICT (id) DO UPDATE SET version = ?3, compat = ?4, players = ?6, tick = ?7, at = ?9`,
    ).bind(this.info.id, this.info.name, this.info.compat.version, JSON.stringify(this.info.compat), this.info.listed ? 1 : 0,
      on, tick, this.info.made, new Date().toISOString()).run();
  }

  // ------------------------------------------------------------ requests

  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/init" && request.method === "POST") {
      if (this.info) return new Response("made already", { status: 409 });
      const b = await request.json();
      this.info = { id: b.id, name: b.name, compat: b.compat, owner: b.owner, listed: !!b.listed, made: new Date().toISOString() };
      this.put("info", this.info);
      await this.list();
      return new Response("ok");
    }
    if (url.pathname === "/ws") {
      if (request.headers.get("Upgrade") !== "websocket") return new Response("a WebSocket", { status: 426 });
      if (!this.info) return new Response("no such club", { status: 404 });
      const pair = new WebSocketPair();
      this.ctx.acceptWebSocket(pair[1]);
      return new Response(null, { status: 101, webSocket: pair[0] });
    }
    if (url.pathname === "/state") {
      return Response.json({ info: this.info, clock: this.room.clock, saved: this.savedTick(), on: this.seats() });
    }
    return new Response("not found", { status: 404 });
  }

  async webSocketMessage(ws, text) {
    if (typeof text !== "string" || text.length > MAX_MESSAGE) return this.refuse(ws, "message too big");
    let m;
    try {
      m = JSON.parse(text);
    } catch {
      return this.refuse(ws, "not a message");
    }
    if (!m || typeof m !== "object") return this.refuse(ws, "not a message");
    const a = ws.deserializeAttachment();
    const now = Date.now();
    if (m.Ping !== undefined) return this.send(ws, { Pong: [Number(m.Ping) || 0, now] });
    if (m.Hello) return this.hello(ws, m.Hello, now);
    if (!a?.me) return this.refuse(ws, "say hello first");
    if (m.Act !== undefined) {
      if (JSON.stringify(m.Act).length > MAX_ACTION) return;
      if (m.Act === "undo" || (m.Act && typeof m.Act === "object" && "cheat" in m.Act)) return; // session.rs route: Refused
      if (this.sameAim(a.me, m.Act, now)) return;
      if (m.Act && typeof m.Act === "object" && "speed" in m.Act) this.want = m.Act.speed;
      this.publish(this.room.handle(now, a.me, { Act: m.Act }));
    } else if (m.Speed !== undefined) {
      if (!Number.isInteger(m.Speed)) return;
      this.want = m.Speed;
      this.publish(this.room.handle(now, a.me, { Speed: m.Speed }));
    } else if (m.Save) {
      await this.takeSave(ws, a, m.Save, now);
    } else if (m.Check) {
      this.check(ws, m.Check);
    }
    this.maybeAsk(now);
  }

  refuse(ws, reason, parts = []) {
    this.send(ws, { Refused: { reason, parts } });
    try {
      ws.close(1008, reason.slice(0, 100));
    } catch {
      // closed already
    }
  }

  async hello(ws, h, now) {
    if (h.protocol !== PROTOCOL) return this.refuse(ws, "update the game", ["protocol"]);
    if (!isPlayerId(h.player)) return this.refuse(ws, "bad player id");
    const parts = mismatches(h.compat, this.info.compat);
    // a club is played by one release at a time, and goes on in the next one: a later game that finds nobody on brings
    // the club up to its own version, if it says it can or PLAYS_ON does (others turn down another release's save). Until
    // its players leave, a club being played stays as it is.
    const update = (h.updates === true || PLAYS_ON[this.info.compat.version] === h.compat?.version)
      && isUpdate(h.compat, this.info.compat, parts) && this.savedTick() !== null;
    if (update && this.players(ws).some((o) => o.deserializeAttachment().player !== h.player)) {
      return this.refuse(ws, "the club is being played in an older version of the game: try again when its players have left",
        ["playing", ...parts]);
    }
    if (parts.length && !update) return this.refuse(ws, "this club plays a different game", parts);
    for (const o of this.players(ws)) {
      if (o.deserializeAttachment().player === h.player) {
        o.serializeAttachment(null);
        this.refuse(o, "joined again elsewhere");
      }
    }
    const others = this.players(ws);
    if (others.length >= MAX_PLAYERS) return this.refuse(ws, "the club is full");
    const from = this.info.compat.version;
    if (update) this.updateTo(h.compat);
    const save = this.saved();
    if (!save && h.player !== this.info.owner) return this.refuse(ws, "the club is starting: try again in a minute");
    const me = this.seat(h.player);
    const nick = typeof h.nick === "string" ? h.nick.slice(0, 24) : "";
    ws.serializeAttachment({ me, player: h.player, nick, since: now });
    if (!save) {
      // a new club: its clock starts where the owner's game is, and the owner's game is the first save
      this.room.clock = pausedAt(Math.max(0, h.tick | 0), now);
      this.saveRoom();
      this.send(ws, { Welcome: { me, ms: now, clock: this.room.clock } });
      this.asked = { tick: this.room.clock.base_tick, me };
      this.send(ws, { SaveAsk: this.room.clock.base_tick });
    } else {
      this.send(ws, { Welcome: { me, ms: now, clock: this.room.clock, ...(update && { from }) } });
      this.send(ws, { Save: { tick: save.tick, data: save.data, extra: save.extra } });
      for (const m of this.since(save.tick)) this.send(ws, m);
      if (others.length === 0 && this.room.clock.rate === 0 && this.want > 0) this.publish(this.room.setRate(now, me, this.want));
      if (update) this.askSave(ws, me, now); // the new release's own save, in place of the older one's
    }
    this.broadcast([{ Players: this.seats() }]);
    await this.list();
    await noteActivity(this.env.DB, "club", this.info.id, h.player, new Date(now));
  }

  /** The club goes on in a later release: what a joiner must match from now on. The save and the actions since it are the
   * older game's; every game of the new release plays on from them the same, and the next save is its own. */
  updateTo(compat) {
    const { version, log, packs } = compat;
    this.info = { ...this.info, compat: { ...this.info.compat, version, log, packs } };
    this.put("info", this.info);
    this.checks.clear(); // the older game's hashes
  }

  async takeSave(ws, a, s, now) {
    if (!Number.isInteger(s.tick) || typeof s.data !== "string" || !s.data.length) return;
    const have = this.savedTick();
    if (have !== null && s.tick < have) return;
    if (s.tick > tickAt(this.room.clock, now)) return; // a save from ahead of the clock can't be right
    if (this.asked && this.asked.me !== a.me) return; // only the player asked
    const extra = typeof s.extra === "string" ? s.extra : "";
    this.sql.exec(`INSERT INTO save (id, tick, data, extra) VALUES (1, ?, ?, ?) ON CONFLICT (id) DO UPDATE SET
      tick = excluded.tick, data = excluded.data, extra = excluded.extra`, s.tick, s.data, extra);
    this.sql.exec(`DELETE FROM log WHERE tick < ?`, s.tick);
    this.sql.exec(`DELETE FROM chunks WHERE last < ?`, s.tick);
    this.pending = this.pending.filter((m) => m.Act.tick >= s.tick);
    this.saveRoom(); // the numbers so far, now the log before the save is gone
    this.asked = null;
    if (have === null && this.want > 0) this.publish(this.room.setRate(now, a.me, this.want)); // the new club starts
    await this.list();
  }

  /** Asks the longest-on player for a save when the latest is old (or its asked player left). */
  maybeAsk(now) {
    const list = this.players();
    if (!list.length) return;
    if (this.asked && list.some((ws) => ws.deserializeAttachment().me === this.asked.me)) return;
    const have = this.savedTick();
    if (have === null && this.asked) this.asked = null;
    const tick = tickAt(this.room.clock, now);
    if (have !== null && tick - have < SAVE_EVERY) return;
    this.askSave(list[0], list[0].deserializeAttachment().me, now);
  }

  askSave(ws, me, now) {
    const at = Math.max(tickAt(this.room.clock, now + LEAD_MS), tickAt(this.room.clock, now));
    this.asked = { tick: at, me };
    this.send(ws, { SaveAsk: at });
  }

  check(ws, c) {
    if (!Number.isInteger(c.tick) || typeof c.hash !== "string" || c.hash.length > 32) return;
    const first = this.checks.get(c.tick);
    if (first === undefined) {
      this.checks.set(c.tick, c.hash);
      if (this.checks.size > CHECKS_KEPT) this.checks.delete(this.checks.keys().next().value);
    } else if (first !== c.hash) {
      this.send(ws, { Reload: c.tick });
    }
  }

  async webSocketClose(ws, code) {
    try {
      ws.close(code === 1005 || code === 1006 ? 1000 : code, "bye");
    } catch {
      // closed already
    }
    await this.left(ws);
  }

  async webSocketError(ws) {
    await this.left(ws);
  }

  async left(ws) {
    const a = ws.deserializeAttachment();
    ws.serializeAttachment(null);
    if (!a?.me) return;
    const now = Date.now();
    if (this.players(ws).length === 0) {
      // nobody on: the club stops until someone comes back
      this.flush();
      if (this.room.clock.rate > 0) this.room.clock = withRate(this.room.clock, now, 0);
      this.saveRoom();
      this.asked = null;
      this.aims.clear();
    } else {
      this.broadcast([{ Players: this.seats() }]);
      this.maybeAsk(now);
    }
    await this.list();
  }
}

export { TICK_MS };
