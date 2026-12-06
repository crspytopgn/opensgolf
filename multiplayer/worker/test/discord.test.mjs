import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { memoryDb } from "./d1shim.mjs";
import worker, { storeResult, readResult, board } from "../src/index.js";
import { londonHour, mondayPost, postsNow } from "../src/discord.js";

test("only the Monday run that is midday in London posts, in winter and in summer", () => {
  const at = (s) => new Date(s);
  // winter (GMT): 12:00 UTC is midday
  assert.equal(londonHour(at("2026-11-30T12:00:00Z")), 12);
  assert.ok(postsNow(at("2026-11-30T12:00:00Z"), at("2026-11-30T12:00:20Z")));
  assert.ok(!postsNow(at("2026-11-30T11:00:00Z"), at("2026-11-30T11:00:20Z")));
  // summer (BST): 11:00 UTC is midday
  assert.ok(postsNow(at("2026-06-01T11:00:00Z"), at("2026-06-01T11:00:20Z")));
  assert.ok(!postsNow(at("2026-06-01T12:00:00Z"), at("2026-06-01T12:00:20Z")));
  // a run that starts more than an hour late never posts (the post that went out at midnight)
  assert.ok(!postsNow(at("2026-11-30T12:00:00Z"), at("2026-12-01T00:45:00Z")));
  // never on another day, even at midday (a cron weekday of 1 is Sunday on Cloudflare and posted a day early)
  assert.ok(!postsNow(at("2026-12-06T12:00:00Z"), at("2026-12-06T12:00:20Z")));
  assert.ok(!postsNow(at("2026-06-07T11:00:00Z"), at("2026-06-07T11:00:20Z")));
  assert.ok(postsNow(at("2026-12-07T12:00:00Z"), at("2026-12-07T12:00:20Z")));
});

test("the cron names Monday, not a number (Cloudflare counts 1 = Sunday)", () => {
  const toml = readFileSync(new URL("../wrangler.toml", import.meta.url), "utf8");
  const crons = JSON.parse(toml.match(/^crons\s*=\s*(\[.*\])/m)[1]);
  assert.ok(crons.length > 0);
  for (const c of crons) assert.equal(c.split(" ")[4], "MON");
});

test("the Monday post: this week's challenge and last week's top 3", async () => {
  const db = memoryDb();
  const last = new Date("2026-11-25T12:00:00Z"); // 2026-W48
  const r = (player, nick, cash) => readResult({
    protocol: 1, challenge: "2026-W48", player, nick, group: "", platform: "linux", version: "0.9.9", cheats: false,
    facts: { year: 2002, cash, holes: 9, fun: 100, skill: 1234, members: 40, rank: 1 },
  }, last);
  await storeResult(db, r("0123456789abcdef", "Alice", 90000), last);
  await storeResult(db, r("1123456789abcdef", "Bob", 50000), last);
  const now = new Date("2026-11-30T12:00:00Z"); // Monday of 2026-W49
  const p = await mondayPost((c) => board(db, c, "", ""), now);
  assert.equal(p.username, "OpenSGolf Weekly Challenge");
  assert.deepEqual(p.allowed_mentions, { parse: [] });
  assert.equal(p.embeds.length, 2);
  assert.equal(p.embeds[0].title, "⛳ This week's challenge (2026-W49)");
  assert.match(p.embeds[0].description, /The week runs until the end of Sunday 6 December \(UTC\)\.$/);
  assert.match(p.embeds[1].title, /^🏆 Last week \(2026-W48\): /);
  assert.ok(p.embeds[1].description.startsWith("🥇 **Alice**"), p.embeds[1].description);
  assert.match(p.embeds[1].description, /2 players on the board\. Well played!$/);
  // nobody on last week's board: only this week's challenge
  assert.equal((await mondayPost((c) => board(memoryDb(), c, "", ""), now)).embeds.length, 1);
});

test("the cron sends one post to the webhook, only when it is set and midday in London", async () => {
  const db = memoryDb();
  const sent = [];
  const real = globalThis.fetch;
  globalThis.fetch = async (url, init) => { sent.push({ url, body: JSON.parse(init.body) }); return new Response(null, { status: 204 }); };
  try {
    const t = Date.parse("2026-11-30T12:00:00Z");
    // the test runs now, long after these times: pretend the clock is at the scheduled time
    const RealDate = Date;
    globalThis.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [t + 5000])); } static now() { return t + 5000; } };
    try {
      await worker.scheduled({ scheduledTime: t, cron: "0 12 * * 1" }, { DB: db });
      assert.equal(sent.length, 0); // no webhook: nothing
      await worker.scheduled({ scheduledTime: t - 3600000, cron: "0 11 * * 1" }, { DB: db, DISCORD_CHALLENGE_WEBHOOK: "https://hook" });
      assert.equal(sent.length, 0); // 11:00 in London in winter
      await worker.scheduled({ scheduledTime: t, cron: "0 12 * * 1" }, { DB: db, DISCORD_CHALLENGE_WEBHOOK: "https://hook" });
      assert.equal(sent.length, 1);
      assert.equal(sent[0].url, "https://hook");
      assert.equal(sent[0].body.embeds[0].title, "⛳ This week's challenge (2026-W49)");
    } finally {
      globalThis.Date = RealDate;
    }
  } finally {
    globalThis.fetch = real;
  }
});
