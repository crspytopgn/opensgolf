import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { RoomCore, pausedAt } from "../src/room.js";
import { Club, isUpdate, listed, mismatches, SAVE_EVERY, MAX_PLAYERS } from "../src/club.js";
import { AIM_GAP_MS, AIM_REPEAT_MS, AIMS_FREE } from "../src/club.js";
import worker, { readNewClub, cleanClubName, hide } from "../src/index.js";
import { fakeCtx, fakeNamespace, FakeSocket, memorySql } from "./doshim.mjs";
import { memoryDb } from "./d1shim.mjs";

const vectors = JSON.parse(readFileSync(new URL("./room_vectors.json", import.meta.url), "utf8"));

test("the room matches the game's (shared vectors)", () => {
  const room = new RoomCore(pausedAt(vectors.start.tick, vectors.start.ms));
  for (const s of vectors.steps) assert.deepEqual(room.handle(s.ms, s.player, s.in), s.out, JSON.stringify(s.in));
});

// a game's record (mp/version.rs Compat)
const compat = (over = {}) => ({
  protocol: 1, version: "0.9.0", log: 3, fix_bugs: true, random_trees: false, map: 74, extras: 0, packs: [], ...over,
});
const OWNER = "00000000000000aa", P2 = "00000000000000bb";
const hello = (player, over = {}) => JSON.stringify({ Hello: { protocol: 1, player, nick: player.slice(-2), compat: compat(), tick: 40, ...over } });

let clock = 1_000_000;
const realNow = Date.now;
Date.now = () => clock;

function club(env = {}) {
  const ctx = fakeCtx();
  const c = new Club(ctx, env);
  return { ctx, c };
}

async function made(env = {}) {
  const k = club(env);
  await k.c.fetch(new Request("https://club/init", { method: "POST", body: JSON.stringify({ id: "x".repeat(64), name: "Pine", compat: compat(), owner: OWNER, listed: true }) }));
  return k;
}

async function join(k, player, over) {
  const ws = new FakeSocket();
  k.ctx.acceptWebSocket(ws);
  await k.c.webSocketMessage(ws, hello(player, over));
  return ws;
}

test("a new club starts from its owner's game", async () => {
  clock = 1_000_000;
  const k = await made();
  const early = await join(k, P2);
  assert.equal(early.take()[0].Refused.reason, "the club is starting: try again in a minute");
  const o = await join(k, OWNER);
  const got = o.take();
  assert.deepEqual(got[0].Welcome.clock, pausedAt(40, clock));
  assert.deepEqual(got[1], { SaveAsk: 40 });
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "AAAA" } }));
  const go = o.take();
  assert.equal(go[0].Clock.rate, 1, "the club runs once it has its save");
  assert.deepEqual(go[1].Act.action, { speed: 1 });
});

test("joins are counted for the stats page, and a missing table changes nothing", async () => {
  clock = Date.parse("2026-11-25T12:00:00Z");
  const DB = memoryDb();
  const k = await made({ DB });
  const o = await join(k, OWNER);
  o.take();
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "AAAA" } }));
  await join(k, P2);
  await join(k, P2); // joining again
  const rows = DB.raw.prepare(`SELECT day, player, n FROM activity WHERE mode = 'club' ORDER BY player`).all();
  assert.deepEqual(rows.map((r) => [r.day, r.player, r.n]), [["2026-11-25", OWNER, 1], ["2026-11-25", P2, 2]]);
  DB.raw.exec("DROP TABLE activity");
  const again = await join(k, P2);
  assert.ok(again.take()[0].Welcome, "the join still works");
});

test("a joiner gets the save and every action since it, in order", async () => {
  clock = 1_000_000;
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "SAVE" } }));
  clock += 870;
  await k.c.webSocketMessage(o, JSON.stringify({ Act: { paint: [1, 2] } }));
  await k.c.webSocketMessage(o, JSON.stringify({ Act: "undo" })); // refused
  await k.c.webSocketMessage(o, JSON.stringify({ Act: { cheat: 3 } })); // refused
  o.take();
  const j = await join(k, P2);
  const got = j.take();
  assert.equal(got[0].Welcome.me, 2);
  assert.deepEqual(got[1], { Save: { tick: 40, data: "SAVE", extra: "" } });
  assert.deepEqual(got.slice(2, 4).map((m) => m.Act.action), [{ speed: 1 }, { paint: [1, 2] }]);
  assert.deepEqual(got[4], { Players: [{ me: 1, nick: "aa" }, { me: 2, nick: "bb" }] });
  assert.equal(got.length, 5);
  // both get the next action, stamped ahead
  clock += 87;
  await k.c.webSocketMessage(j, JSON.stringify({ Act: "sync" }));
  const a = o.take().at(-1), b = j.take().at(-1);
  assert.deepEqual(a, b);
  assert.equal(a.Act.player, 2);
  assert.equal(a.Act.tick, 40 + 11); // the clock runs from LEAD_MS after the save (957 + 700 - 700 ms)
});

test("a game that can't stay in step is refused, saying why", async () => {
  const k = await made();
  await join(k, OWNER);
  const ws = await join(k, P2, { compat: compat({ version: "0.8.9", random_trees: true }) });
  assert.deepEqual(ws.take()[0].Refused.parts, ["version", "rules"]);
  assert.ok(ws.closed);
  assert.deepEqual(mismatches(compat({ packs: ["a@1.0.0"] }), compat()), ["packs"]);
  const old = await join(k, P2, { protocol: 2 });
  assert.equal(old.take()[0].Refused.reason, "update the game");
});

test("a later release brings a club up to itself, once nobody is on", async () => {
  clock = 2_000_000;
  const DB = memoryDb();
  const k = await made({ DB });
  const later = { compat: compat({ version: "0.10.0" }), updates: true };
  // a club with no save yet has only its owner's game to start from
  assert.deepEqual((await join(k, P2, later)).take()[0].Refused.parts, ["version"]);
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "OLD", extra: "E" } }));
  await k.c.webSocketMessage(o, JSON.stringify({ Act: { paint: [1, 2] } }));
  // someone is playing it: it stays theirs
  assert.deepEqual((await join(k, P2, later)).take()[0].Refused.parts, ["playing", "version"]);
  assert.ok((await join(k, P2)).take()[0].Welcome, "their own version still joins");
  for (const ws of k.ctx.getWebSockets()) {
    ws.close();
    await k.c.webSocketClose(ws);
  }
  assert.deepEqual((await join(k, P2, { compat: compat({ version: "0.9.29" }) })).take()[0].Refused.parts, ["version"], "a game that can't");
  // nobody on: the course and what was done since its save go on in the new release
  const j = await join(k, P2, later);
  const got = j.take();
  assert.equal(got[0].Welcome.me, 2, "the same seat");
  assert.equal(got[0].Welcome.from, "0.9.0", "the game can say what happened");
  assert.ok(got.some((m) => m.SaveAsk >= 40), "and gives the club a save of its own");
  assert.deepEqual(got[1], { Save: { tick: 40, data: "OLD", extra: "E" } });
  assert.ok(got.some((m) => m.Act?.action?.paint));
  const row = DB.raw.prepare(`SELECT version, compat FROM clubs`).get();
  assert.deepEqual([row.version, JSON.parse(row.compat).version], ["0.10.0", "0.10.0"], "the list says so");
  // and stays there: the older game is told which version it needs, also after the object is made again
  assert.deepEqual((await join({ ctx: k.ctx, c: new Club(k.ctx, {}) }, OWNER)).take()[0].Refused.parts, ["version"]);
  assert.equal((await join(k, OWNER, later)).take()[0].Welcome.from, undefined);
});

test("0.9.29 goes on with a club of 0.9.28", async () => {
  clock = 2_000_000;
  const DB = memoryDb();
  const k = await made({ DB });
  const [old, now] = ["0.9.28", "0.9.29"].map((version) => ({ compat: compat({ version }) }));
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "OLD", extra: "E" } }));
  k.c.info = { ...k.c.info, compat: old.compat };
  assert.equal(listed(old.compat, 1).version, "0.9.28", "being played: it stays theirs");
  assert.deepEqual((await join(k, P2, now)).take()[0].Refused.parts, ["playing", "version"]);
  for (const ws of k.ctx.getWebSockets()) {
    ws.close();
    await k.c.webSocketClose(ws);
  }
  assert.equal(listed(old.compat, 0).version, "0.9.29");
  assert.equal(listed(compat({ version: "0.9.27" }), 0).version, "0.9.27");
  assert.deepEqual((await join(k, P2, { compat: compat({ version: "0.9.31" }) })).take()[0].Refused.parts, ["version"]);
  assert.equal((await join(k, P2, now)).take()[0].Welcome.from, "0.9.28");
  assert.deepEqual((await join(k, OWNER, old)).take()[0].Refused.parts, ["version"]);
});

test("only the same game in a later release is an update", () => {
  const update = (ours, club = {}) => isUpdate(compat(ours), compat(club), mismatches(compat(ours), compat(club)));
  assert.ok(update({ version: "0.9.10" }, { version: "0.9.9" }), "by number, not by letter");
  assert.ok(update({ version: "0.10.0", log: 4 }));
  assert.ok(update({ packs: ["a@1.0.1", "b@2.0"] }, { packs: ["a@1.0.0", "b@2.0"] }), "a newer pack");
  assert.ok(!update({}), "the same game");
  assert.ok(!update({ version: "0.8.9" }));
  assert.ok(!update({ version: "0.10.0", log: 2 }));
  assert.ok(!update({ version: "0.10.0", random_trees: true }), "other rules");
  assert.ok(!update({ version: "0.10.0", packs: ["a@1.0.0"] }), "another pack");
  assert.ok(!update({ version: "0.10.0", packs: ["a@1.0.0"] }, { packs: ["a@1.0.1"] }), "an older pack");
  assert.ok(!update({ version: "0.10.0", packs: ["b@1.0.0"] }, { packs: ["a@1.0.0"] }));
});

test("nobody on: the club stops, and goes on when someone joins", async () => {
  clock = 2_000_000;
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  await k.c.webSocketMessage(o, JSON.stringify({ Speed: 4 }));
  clock += 870; // the 4x clock runs from 700 ms on: 170 ms = 7 ticks
  o.close();
  await k.c.webSocketClose(o);
  const stopped = k.c.room.clock;
  assert.equal(stopped.rate, 0);
  assert.equal(stopped.base_tick, 47);
  clock += 3_600_000;
  // the object is made again (hibernation): the clock comes back from storage
  const again = new Club(k.ctx, {});
  assert.deepEqual(again.room.clock, stopped);
  const k2 = { ctx: k.ctx, c: again };
  const j = await join(k2, P2);
  const got = j.take();
  assert.equal(got[0].Welcome.clock.base_tick, 47);
  const resumed = got.find((m) => m.Clock);
  assert.equal(resumed.Clock.rate, 4, "at the speed it had");
});

test("joining twice drops the first socket", async () => {
  const k = await made();
  const a = await join(k, OWNER);
  const b = await join(k, OWNER);
  assert.ok(a.closed);
  assert.equal(b.take()[0].Welcome.me, 1);
  assert.equal(k.c.players().length, 1);
});

test("the club is full at MAX_PLAYERS", async () => {
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  for (let i = 1; i < MAX_PLAYERS; i++) await join(k, (0x100 + i).toString(16).padStart(16, "0"));
  const ws = await join(k, "ffffffffffffffff");
  assert.equal(ws.take()[0].Refused.reason, "the club is full");
});

test("saves are asked for now and then, and keep the log short", async () => {
  clock = 3_000_000;
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  const p = await join(k, P2);
  clock += 87 * 10;
  await k.c.webSocketMessage(p, JSON.stringify({ Act: "sync" }));
  o.take();
  clock += 87 * SAVE_EVERY;
  await k.c.webSocketMessage(p, JSON.stringify({ Act: "sync" }));
  const ask = o.take().find((m) => m.SaveAsk !== undefined);
  assert.ok(ask, "the longest-on player is asked");
  assert.equal(p.take().find((m) => m.SaveAsk !== undefined), undefined);
  // a save from someone not asked is ignored; from ahead of the clock too
  await k.c.webSocketMessage(p, JSON.stringify({ Save: { tick: ask.SaveAsk, data: "P" } }));
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: ask.SaveAsk + 1000, data: "F" } }));
  assert.equal(k.c.saved().data, "S");
  clock += 87 * 10;
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: ask.SaveAsk, data: "NEW" } }));
  assert.equal(k.c.saved().tick, ask.SaveAsk);
  assert.ok(k.c.since(0).every((m) => m.Act.tick >= ask.SaveAsk), "the log keeps only what came after the save");
  assert.ok(k.c.sql.exec(`SELECT last FROM chunks`).toArray().every((r) => r.last >= ask.SaveAsk));
  // the asked player leaving hands the ask on
  clock += 87 * SAVE_EVERY * 2;
  await k.c.webSocketMessage(p, JSON.stringify({ Act: "sync" }));
  p.take();
  o.close();
  await k.c.webSocketClose(o);
  assert.ok(p.take().some((m) => m.SaveAsk !== undefined));
});

test("a game out of step is told to load again", async () => {
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  const p = await join(k, P2);
  o.take(); p.take();
  await k.c.webSocketMessage(o, JSON.stringify({ Check: { tick: 100, hash: "abc" } }));
  await k.c.webSocketMessage(p, JSON.stringify({ Check: { tick: 100, hash: "abd" } }));
  assert.deepEqual(p.take(), [{ Reload: 100 }]);
  assert.deepEqual(o.take(), []);
});

test("a ping is answered with the server's time", async () => {
  const k = await made();
  const ws = new FakeSocket();
  await k.c.webSocketMessage(ws, JSON.stringify({ Ping: 12.5 }));
  assert.deepEqual(ws.take(), [{ Pong: [12.5, clock] }]);
  await k.c.webSocketMessage(ws, JSON.stringify({ Act: "sync" }));
  assert.equal(ws.take()[0].Refused.reason, "say hello first");
});

test("clubs are made through the Worker and listed", async () => {
  clock = realNow();
  const env = { DB: memoryDb() };
  env.CLUB = fakeNamespace(Club, env);
  const d = Buffer.from(JSON.stringify({ protocol: 1, player: OWNER, nick: "M", name: "Pine Valley", compat: compat() })).toString("base64url");
  const r = await worker.fetch(new Request(`https://w/clubs/new?d=${d}`), env);
  const { id } = await r.json();
  assert.match(id, /^[0-9a-f]{64}$/);
  const list = await (await worker.fetch(new Request("https://w/clubs"), env)).json();
  assert.equal(list.clubs.length, 1);
  assert.equal(list.clubs[0].name, "Pine Valley");
  assert.deepEqual(list.clubs[0].compat, compat());
  assert.equal(list.clubs[0].players, 0);
  // someone on: the list says so
  const o = env.CLUB.objects.get(id);
  const ws = new FakeSocket();
  o.ctx.acceptWebSocket(ws);
  await o.obj.webSocketMessage(ws, hello(OWNER));
  const list2 = await (await worker.fetch(new Request("https://w/clubs"), env)).json();
  assert.equal(list2.clubs[0].players, 1);
  assert.equal((await worker.fetch(new Request(`https://w/clubs/${"0".repeat(64)}/state`), env)).status, 401);
  assert.equal((await worker.fetch(new Request(`https://w/clubs/nope/ws`), env)).status, 404);
  // a private club: not in the list, found by its code
  const dp = Buffer.from(JSON.stringify({ protocol: 1, player: OWNER, nick: "M", name: "Hidden Pines", compat: compat(), listed: false })).toString("base64url");
  const { id: pid } = await (await worker.fetch(new Request(`https://w/clubs/new?d=${dp}`), env)).json();
  const list3 = await (await worker.fetch(new Request("https://w/clubs"), env)).json();
  assert.ok(!list3.clubs.some((c) => c.name === "Hidden Pines"));
  const found = await (await worker.fetch(new Request(`https://w/clubs/code/${pid.slice(0, 8).toUpperCase()}`), env)).json();
  assert.equal(found.club.id, pid);
  assert.equal(found.club.name, "Hidden Pines");
  assert.equal((await worker.fetch(new Request("https://w/clubs/code/00000000"), env)).status, pid.startsWith("00000000") ? 200 : 404);
  // an admin hides a club from the list
  assert.equal(await hide(env.DB, { club: id }, new Date()), true);
  assert.ok(!(await (await worker.fetch(new Request("https://w/clubs"), env)).json()).clubs.some((c) => c.id === id));
  assert.equal(cleanClubName("  The   Old Course "), "The Old Course");
  assert.equal(cleanClubName("ab"), null);
  assert.equal(cleanClubName("Sh1t Hills"), null);
  assert.equal(readNewClub({ protocol: 1, player: OWNER, name: "Fine", compat: { ...compat(), protocol: 9 } }), "bad game record");
});

test("a busy builder's actions are stored a few seconds' worth to a row, and survive the object being made again", async () => {
  clock = 4_000_000;
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  const writes = [];
  const exec = k.c.sql.exec.bind(k.c.sql);
  k.c.sql.exec = (q, ...b) => {
    if (/^\s*(INSERT|UPDATE|DELETE)/i.test(q)) writes.push(q);
    return exec(q, ...b);
  };
  for (let i = 0; i < 200; i++) {
    clock += 20; // fifty actions a second, like a dragged brush
    await k.c.webSocketMessage(o, JSON.stringify({ Act: { raise: [i, 1] } }));
  }
  assert.equal(writes.length, 0, "nothing stored per action");
  k.c.flush();
  assert.equal(writes.length, 1, "one row for the lot");
  o.take();
  // a joiner gets them all, in order
  const j = await join(k, P2);
  const acts = j.take().filter((m) => m.Act).map((m) => m.Act);
  assert.equal(acts.length, 201); // the speed, then 200 raises
  assert.deepEqual(acts.map((a) => a.seq), [...acts.map((a) => a.seq)].sort((x, y) => x - y));
  // made again: the numbers go on from the stored actions, not from the room's row
  k.c.sql.exec = exec;
  const again = new Club(k.ctx, {});
  assert.equal(again.room.nextSeq, k.c.room.nextSeq);
});

test("an unchanged aim sent every frame is passed on now and then, once the aim lock has run down", async () => {
  clock = 8_000_000;
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  o.take();
  const aim = (x) => JSON.stringify({ Act: { aim: { x, y: 5, corner: false } } });
  for (let i = 0; i < 60; i++) {
    clock += 16;
    await k.c.webSocketMessage(o, aim(5));
  }
  assert.equal(o.take().filter((m) => m.Act).length, AIMS_FREE, "a second of the same aim: enough for the lock, then no more");
  await k.c.webSocketMessage(o, aim(6));
  await k.c.webSocketMessage(o, aim(5));
  assert.equal(o.take().filter((m) => m.Act).length, 2, "a changed aim goes at once");
  clock += AIM_REPEAT_MS;
  await k.c.webSocketMessage(o, aim(5));
  assert.equal(o.take().filter((m) => m.Act).length, 1, "and the same one again after a while");
  // a swing (or a shot type): the next shot's aims count down its lock again, even at the same tile
  await k.c.webSocketMessage(o, JSON.stringify({ Act: "swing" }));
  o.take();
  for (let i = 0; i < 60; i++) {
    clock += 16;
    await k.c.webSocketMessage(o, aim(5));
  }
  assert.equal(o.take().filter((m) => m.Act).length, AIMS_FREE);
});

test("a still pointer's next shot counts down its lock again, whoever swung the last one", async () => {
  clock = 9_000_000;
  const k = await made();
  const o = await join(k, OWNER);
  await k.c.webSocketMessage(o, JSON.stringify({ Save: { tick: 40, data: "S" } }));
  const p = await join(k, P2);
  o.take();
  p.take();
  const aim = JSON.stringify({ Act: { aim: { x: 5, y: 5, corner: false } } });
  const spell = async () => {
    for (let i = 0; i < 60; i++) {
      clock += 16;
      await k.c.webSocketMessage(o, aim);
    }
    return p.take().filter((m) => m.Act).length;
  };
  assert.equal(await spell(), AIMS_FREE);
  // the other player swings; the ball flies and the pro walks, then the owner's pointer, not moved, aims again
  await k.c.webSocketMessage(p, JSON.stringify({ Act: "swing" }));
  p.take();
  clock += AIM_GAP_MS + 3_000;
  assert.equal(await spell(), AIMS_FREE, "the next shot's lock runs down at once");
});
