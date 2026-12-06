// The Monday post in the community Discord: this week's challenge and last week's top 3, sent by the Worker's own cron
// (wrangler.toml [triggers]) at midday UK time. GitHub's scheduled workflows can start hours late (one ran at midnight),
// Cloudflare's cron starts on the minute. The post says the same as tools/weekly_challenge.py "new", which is still
// there for posting by hand (Actions > Weekly challenge posts). The webhook is the DISCORD_CHALLENGE_WEBHOOK secret;
// without it nothing is sent.
//
// Copyright the OpenSGolf contributors. GPL-2.0-or-later.

import { previousWeekId, weekId } from "./challenge.js";

const PAGE = "https://crspytopgn.github.io/opensgolf/weekly.html";
const PLAY = "https://crspytopgn.github.io/opensgolf/";
const DOWNLOAD = "https://github.com/crspytopgn/opensgolf/releases/latest";

// the same words as the game (multiplayer/lang/en.txt STR_MP_GOAL_*, STR_MP_KIND_*)
const GOALS = { cash: "the most cash", fun: "the highest fun rating", members: "the most members", skill: "the highest skill rating" };
const MEASURES = { cash: "Cash", fun: "Fun", members: "Members", skill: "Skill" };
const KINDS = { budget: "Twist: you start with half the usual money.", nine: "Twist: your course may have 9 holes at most." };
const MEDALS = ["🥇", "🥈", "🥉"];

/** The hour (0 to 23) in London at `d`: GMT in winter, BST in summer. */
export function londonHour(d) {
  return Number(new Intl.DateTimeFormat("en-GB", { timeZone: "Europe/London", hour: "2-digit", hourCycle: "h23" }).format(d));
}

/** The weekday in London at `d`: "Mon", "Tue", ... */
export function londonWeekday(d) {
  return new Intl.DateTimeFormat("en-GB", { timeZone: "Europe/London", weekday: "short" }).format(d);
}

/**
 * Whether a cron run meant for `scheduled` posts: only the one that falls on 12 o'clock on a Monday in London (the cron
 * runs at 11:00 and 12:00 UTC on Mondays), and never one that starts more than an hour late. The Monday check also
 * guards against a misread cron weekday (Cloudflare counts 1 = Sunday), which once sent the post a day early.
 */
export function postsNow(scheduled, now) {
  return londonWeekday(scheduled) === "Mon" && londonHour(scheduled) === 12
    && now.getTime() - scheduled.getTime() < 3600000;
}

const cleanNick = (nick) => [...String(nick)].filter((c) => /[\p{L}\p{N} \-_.]/u.test(c)).join("").slice(0, 24) || "anon";

function scoreText(measure, n) {
  // as the game shows it: the club keeps skill in hundredths
  if (measure === "skill") return (n / 100).toFixed(2);
  if (measure === "cash") return n >= 0 ? `$${n.toLocaleString("en-US")}` : `-$${(-n).toLocaleString("en-US")}`;
  return n.toLocaleString("en-US");
}

function rowsText(b, count) {
  const m = b.challenge.measure;
  return b.rows.slice(0, count).map((r) => {
    const mark = r.place <= 3 ? MEDALS[r.place - 1] : `${r.place}.`;
    return `${mark} **${cleanNick(r.nick)}**: ${MEASURES[m]} ${scoreText(m, r.score)}`;
  }).join("\n");
}

function describe(c) {
  const lines = [`Goal: have **${GOALS[c.measure]}** when ${c.endYear} ends.`,
    `${c.theme[0].toUpperCase()}${c.theme.slice(1)} land, ${c.difficulty} difficulty.`];
  if (KINDS[c.kind]) lines.push(KINDS[c.kind]);
  return lines;
}

const howToPlay = () => "Everyone gets the same land and the same start. Play it in the game: **Start New Game > Multiplayer > "
  + `Weekly challenge**. [Play in your browser](${PLAY}) or [download](${DOWNLOAD}).`;

const players = (n) => (n >= 50 ? "50+ players" : `${n} player${n !== 1 ? "s" : ""}`);

function weekEndText(now) {
  const sunday = new Date(now.getTime() + (7 - (now.getUTCDay() || 7)) * 86400000);
  const month = sunday.toLocaleString("en-GB", { month: "long", timeZone: "UTC" });
  return `The week runs until the end of Sunday ${sunday.getUTCDate()} ${month} (UTC).`;
}

/** The Monday post's webhook payload; `boardOf(week)` gives a week's public board ({challenge, rows}). */
export async function mondayPost(boardOf, now) {
  const b = await boardOf(weekId(now));
  const c = b.challenge;
  const embeds = [{
    title: `⛳ This week's challenge (${c.id})`,
    url: PAGE,
    description: [...describe(c), "", howToPlay(), weekEndText(now)].join("\n"),
    color: 0x2f8f4e,
  }];
  const last = await boardOf(previousWeekId(now));
  if (last.rows.length) {
    const lc = last.challenge;
    embeds.push({
      title: `🏆 Last week (${lc.id}): ${GOALS[lc.measure]}`,
      url: `${PAGE}?c=${lc.id}`,
      description: `${rowsText(last, 3)}\n\n${players(last.rows.length)} on the board. Well played!`,
      color: 0xe0a800,
    });
  }
  return { username: "OpenSGolf Weekly Challenge", allowed_mentions: { parse: [] }, embeds };
}

/** Sends the Monday post to `webhook`; throws if Discord says no, so the run shows as failed. */
export async function sendMondayPost(webhook, boardOf, now, fetcher = fetch) {
  const r = await fetcher(webhook, {
    method: "POST",
    headers: { "Content-Type": "application/json", "User-Agent": "opensgolf-weekly" },
    body: JSON.stringify(await mondayPost(boardOf, now)),
  });
  if (!r.ok) throw new Error(`Discord answered ${r.status}`);
}
