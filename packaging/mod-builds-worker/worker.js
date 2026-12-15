// Horizon PE's mod builds: what the app asks when a player wants the app with catalog mods in it.
//
// An iPhone runs no code its app did not ship with, so a mod is compiled into the app itself. That
// build is this repository's `mod-build` workflow on GitHub; starting one takes a GitHub account
// with rights here, which a player doesn't have and shouldn't need. This Worker holds one token
// that may start that workflow and nothing else, and does three things for the app:
//
//   POST /v1/build            { tag, mods: ["id@version", ...], device }   start (or find) a build
//   GET  /v1/build/<key>      where that build stands (waiting: how many builds are ahead of it)
//   GET  /v1/build/<key>/ipa  the finished build's file (a redirect to GitHub's own short-lived link)
//   POST /v1/build/<key>/cancel  { device }   stop a build under way that only this device asked for
//
// A build is named by its key: the release tag and the sorted mods, hashed. The same request from
// anyone is the same build, made once. The Worker keeps no account, no address and no list of what
// anyone asked for: only counters (how many builds a device and everyone started today), which
// expire. `device` is a random number the app makes at its first start.
//
// Bindings (wrangler.toml, README.md): GITHUB_TOKEN (secret), REPO, LEDGER (the Durable Object
// `Ledger`, the records), LIMITS (KV, the records before 2026-12-02), and optionally
// PER_DEVICE_PER_DAY, PER_DAY, MAX_MODS.
//
// Two workflows build: `mod-build.yml`, at the release's own tag, compiles the whole game each
// time; `mod-builder.yml`, on a branch, compiles a release's game once and after that only the
// mods (README.md "The mod builder"). Which releases the second one builds is the repository's
// own word, packaging/ios/mod-builder.json on its main branch: without that file, or for a
// release it does not name, everything is the first workflow's, as it always was.

export const WORKFLOW = "mod-build.yml";
export const BUILDER = "mod-builder.yml";
// This repository's release tags, the three editions': the workflow at that tag builds itself.
const TAG = /^v\d{1,3}\.\d{1,3}\.\d{1,3}(-shared-worlds(-mods)?)?$/;
// A catalog mod and its version, as the registry's index names them.
const MOD = /^([a-z0-9][a-z0-9_]{0,63})@([0-9A-Za-z][0-9A-Za-z.+_-]{0,31})$/;
const DEVICE = /^[0-9a-f]{32}$/;
const KEY = /^[0-9a-f]{24}$/;
const REPO = /^[A-Za-z0-9_.-]{1,100}\/[A-Za-z0-9_.-]{1,100}$/;
// A build that failed is not started again at once: the same source fails the same way.
const FAILED_HOLD_MS = 60 * 60 * 1000;
// GitHub lists a run a few seconds after it is asked for: meanwhile the key is remembered as
// started, so two requests a moment apart start one build.
const STARTED_TTL = 180;
// The catalog's mods a build can take (the repository's packaging/ios/catalog-buildable.json, on
// its main branch): read at most this often.
const BUILDABLE_FRESH_MS = 10 * 60 * 1000;
// A build GitHub found no machine for is started again by itself, this many times in all.
const MOST_ATTEMPTS = 3;
/// The lists read, by repository: { at, ids }.
export const buildableLists = new Map();
// Which releases the mod builder builds (packaging/ios/mod-builder.json): read at most this often,
// so turning it on or off is felt within minutes.
const BUILDER_FRESH_MS = 2 * 60 * 1000;
// A branch the builder runs on: a plain name.
const BRANCH = /^[A-Za-z0-9._-]{1,100}$/;
// Which workflow a build was started with is remembered this long (seconds): its run is then
// looked for in that workflow alone.
const STARTED_BY_TTL = 24 * 60 * 60;
// A build stopped by its player that GitHub has not finished stopping this long after is stopped
// by force (milliseconds): GitHub's own stop takes a moment, its forced one never waits.
const FORCE_AFTER_MS = 30 * 1000;

// Who started a build, whether anyone else asked for it meanwhile, and that it was stopped, are
// remembered this long (seconds): `o:<key>`, `s:<key>`, `c:<key>`. A build is a few minutes'
// work, an hour with a line.
const ASKED_BY_TTL = 6 * 60 * 60;

// Horizon PE: the records (the daily counters, who asked for a build and when) are kept by a
// Durable Object with its own SQLite store (`LEDGER`, the class `Ledger`): Cloudflare's free plan
// takes 100,000 writes a day there and 1,000 in KV, which a busy day ran out of (145 builds of
// seven records, 2026-12-01: every build was refused for the rest of the day, issue 29). What KV
// still holds from before the move is read until it has all lapsed: its records live two days at
// most.
const KV_READ_UNTIL = Date.parse("2026-12-05T00:00:00Z");
// The Durable Object clears lapsed records this often.
const SWEEP_MS = 24 * 60 * 60 * 1000;
/// The builder's word read, by repository: { at, plan }, `plan` null when it builds nothing.
export const builderPlans = new Map();

const json = (body, status = 200) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
  });

const refuse = (status, error, more = {}) => json({ error, ...more }, status);

const number = (value, fallback) => {
  const n = Number.parseInt(value ?? "", 10);
  return Number.isFinite(n) && n >= 0 ? n : fallback;
};

/// The mods of a request, checked, one version an id, sorted: the same set is the same list.
export function readMods(mods, most) {
  if (!Array.isArray(mods) || mods.length === 0) return { error: "No mods were chosen." };
  if (mods.length > most) return { error: `A build takes at most ${most} mods.` };
  const seen = new Map();
  for (const mod of mods) {
    const match = typeof mod === "string" ? MOD.exec(mod) : null;
    if (!match) return { error: "A mod is not named as the catalog names it (id@version)." };
    if (seen.has(match[1])) return { error: `${match[1]} was chosen twice.` };
    seen.set(match[1], mod);
  }
  return { mods: [...seen.keys()].sort().map((id) => seen.get(id)) };
}

/// The build's name: the tag and the mods, hashed. The workflow computes it again and refuses a
/// request whose key is not this (tools/mod_build_key.py).
export async function buildKey(tag, mods) {
  const bytes = new TextEncoder().encode(`${tag}\n${mods.join(",")}`);
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return [...hash.slice(0, 12)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/// The ids of the catalog's mods a build can take, or null when the list can't be read: then
/// nothing is refused by it, and a mod no build takes fails in the build itself, as before.
async function buildable(repo, fetcher, now) {
  const known = buildableLists.get(repo);
  if (known && now - known.at < BUILDABLE_FRESH_MS) return known.ids;
  try {
    const response = await fetcher(
      `https://raw.githubusercontent.com/${repo}/main/packaging/ios/catalog-buildable.json`,
      { headers: { "user-agent": "horizon-pe-mod-builds" } },
    );
    if (!response.ok) return known?.ids ?? null;
    const mods = (await response.json())?.mods;
    if (!mods || typeof mods !== "object" || Array.isArray(mods)) return known?.ids ?? null;
    const ids = new Set(Object.keys(mods));
    if (ids.size === 0) return known?.ids ?? null;
    buildableLists.set(repo, { at: now, ids });
    return ids;
  } catch {
    return known?.ids ?? null;
  }
}

/// The older-format mods each release builds, by `repo@tag`: { at, mods }.
export const olderLists = new Map();

/// The older-format mods the release `tag` builds (its own packaging/ios/older-mods.json): a Map
/// of id to { version, full }, `full` when a build with it compiles the whole game. A release
/// without the file builds none (an empty Map); null when it can't be read now, and nothing was
/// read of it before.
async function older(repo, tag, fetcher, now) {
  const at = `${repo}@${tag}`;
  const known = olderLists.get(at);
  if (known && now - known.at < BUILDABLE_FRESH_MS) return known.mods;
  const keep = (mods) => {
    olderLists.set(at, { at: now, mods });
    return mods;
  };
  try {
    const response = await fetcher(
      `https://raw.githubusercontent.com/${repo}/${tag}/packaging/ios/older-mods.json`,
      { headers: { "user-agent": "horizon-pe-mod-builds" } },
    );
    if (response.status === 404) return keep(new Map());
    if (!response.ok) return known?.mods ?? null;
    const said = (await response.json())?.mods;
    if (!said || typeof said !== "object" || Array.isArray(said)) return known?.mods ?? null;
    return keep(
      new Map(
        Object.entries(said)
          .filter(([, m]) => typeof m?.version === "string")
          .map(([id, m]) => [id, { version: m.version, full: m.route === "full" }]),
      ),
    );
  } catch {
    return known?.mods ?? null;
  }
}

/// Of `mods` (`id@version`), why one the release builds as an older-format mod is asked for in
/// another version than it builds; else null.
export function olderVersion(mods, olderMods) {
  for (const mod of mods) {
    const [id, version] = mod.split("@");
    const known = olderMods?.get(id);
    if (known && known.version !== version) {
      return `${id} ${version} is not the version this app's release builds (${known.version}). Install it from the Catalog again and build.`;
    }
  }
  return null;
}

/// What the repository says the mod builder builds: { ref, tags, fromTag }, the branch it runs on,
/// the releases it builds, and those of them it runs from the release's own tag instead (a
/// release newer than the branch's builder, which only that release's builder knows how to
/// build: 1.1.2's older-format mods while main is 1.1.1's). Null when it says nothing (no file,
/// or one that does not read): then no build is the builder's. A file that can't be fetched this
/// once leaves what was known.
async function builder(repo, fetcher, now) {
  const known = builderPlans.get(repo);
  if (known && now - known.at < BUILDER_FRESH_MS) return known.plan;
  const keep = (plan) => {
    builderPlans.set(repo, { at: now, plan });
    return plan;
  };
  try {
    const response = await fetcher(
      `https://raw.githubusercontent.com/${repo}/main/packaging/ios/mod-builder.json`,
      { headers: { "user-agent": "horizon-pe-mod-builds" } },
    );
    if (response.status === 404) return keep(null);
    if (!response.ok) return known?.plan ?? null;
    const said = await response.json();
    const tags = Array.isArray(said?.tags) ? said.tags : null;
    const fromTag = said?.from_tag === undefined ? [] : said.from_tag;
    if (
      typeof said?.ref !== "string" ||
      !BRANCH.test(said.ref) ||
      !tags ||
      !tags.every((tag) => typeof tag === "string" && TAG.test(tag)) ||
      !Array.isArray(fromTag) ||
      !fromTag.every((tag) => tags.includes(tag))
    ) {
      return keep(null);
    }
    return keep({ ref: said.ref, tags: new Set(tags), fromTag: new Set(fromTag) });
  } catch {
    return known?.plan ?? null;
  }
}

/// Why these mods are not built, when one of them is a mod no build takes; else null.
export function unbuildable(mods, ids) {
  if (!ids) return null;
  const not = mods.map((mod) => mod.split("@")[0]).filter((id) => !ids.has(id));
  if (not.length === 0) return null;
  return not.length === 1
    ? `${not[0]} can't be built into the app. Turn it off and build again.`
    : `${not.join(", ")} can't be built into the app. Turn them off and build again.`;
}

function settings(env) {
  const repo = env.REPO ?? "";
  if (!REPO.test(repo) || !env.GITHUB_TOKEN) return null;
  return {
    repo,
    token: env.GITHUB_TOKEN,
    perDevice: number(env.PER_DEVICE_PER_DAY, 6),
    perDay: number(env.PER_DAY, 300),
    maxMods: number(env.MAX_MODS, 24),
  };
}

/// GitHub's API for this repository, with the Worker's token.
function github(s, fetcher) {
  return (path, init = {}) =>
    fetcher(`https://api.github.com/repos/${s.repo}${path}`, {
      ...init,
      headers: {
        authorization: `Bearer ${s.token}`,
        accept: "application/vnd.github+json",
        "x-github-api-version": "2022-11-28",
        "user-agent": "horizon-pe-mod-builds",
        ...(init.headers ?? {}),
      },
    });
}

/// Whether a run of this repository's own code made the artifact. A pull request from a fork
/// runs the fork's workflows, which may keep a file under any name: such a file is nobody's
/// build. (GitHub says where a run's code came from; a file it says nothing of is taken as before.)
const ours = (a) =>
  !a.workflow_run ||
  a.workflow_run.head_repository_id == null ||
  a.workflow_run.head_repository_id === a.workflow_run.repository_id;

/// The finished build's artifact, if GitHub still keeps it.
async function artifact(api, key) {
  const response = await api(`/actions/artifacts?name=mod-build-${key}&per_page=10`);
  if (!response.ok) throw new Error(`GitHub answered ${response.status} for the build's file`);
  const { artifacts = [] } = await response.json();
  return (
    artifacts
      .filter((a) => !a.expired && a.name === `mod-build-${key}` && ours(a))
      .sort((a, b) => Date.parse(b.created_at) - Date.parse(a.created_at))[0] ?? null
  );
}

/// The newest run of `workflow` for this key, among the workflow's last hundred.
///
/// Horizon PE: the plain list, filtered here. GitHub's own `event=workflow_dispatch` filter can lag
/// hours behind (2026-12-02: its newest run was from the morning): a build it did not list was
/// taken for none, the app said it waited in line while it was being made, and the same mods were
/// started again. The plain list is current. Only runs asked for (a dispatch) count.
async function runOf(api, key, workflow) {
  const response = await api(`/actions/workflows/${workflow}/runs?per_page=100`);
  // The builder's workflow may not be there (a repository that never had it): then it has no runs.
  if (response.status === 404 && workflow === BUILDER) return null;
  if (!response.ok) throw new Error(`GitHub answered ${response.status} for the builds`);
  const { workflow_runs: all = [] } = await response.json();
  const runs = all.filter((r) => (r.event ?? "workflow_dispatch") === "workflow_dispatch");
  const found = runs.find((r) => r.display_title === `mod-build ${key}`) ?? null;
  if (!found) return null;
  // The builds ahead of it: players' builds of this workflow asked for before it that are not
  // finished, waiting or being made. GitHub lends a few machines at a time and takes builds
  // roughly in the order they were asked for, so this is what a waiting build waits for; the
  // app says it, and nobody takes the wait for a build that hangs.
  const asked = Date.parse(found.created_at);
  const ahead = runs.filter(
    (r) =>
      r.id !== found.id &&
      r.status !== "completed" &&
      typeof r.display_title === "string" &&
      r.display_title.startsWith("mod-build ") &&
      Date.parse(r.created_at) < asked,
  ).length;
  return { ...found, ahead };
}

/// The newest run for this key. The workflow it was started with is remembered for a day
/// (`w:<key>`) and looked in alone; a build nobody remembers is looked for in the release's own
/// workflow, and in the builder's too when the repository has the builder's word (`plan`, asked
/// for only then).
async function run(api, kv, key, plan) {
  const by = kv ? await kv.get(`w:${key}`) : null;
  if (by === "b") return runOf(api, key, BUILDER);
  const own = await runOf(api, key, WORKFLOW);
  if (by === "o" || !(await plan())) return own;
  const built = await runOf(api, key, BUILDER);
  if (!own || !built) return own ?? built;
  return Date.parse(built.created_at) > Date.parse(own.created_at) ? built : own;
}

/// Why a run failed, in a line: the step that stopped it. `unstarted`: no step failed and a job
/// was given up before any machine took it (GitHub's Macs were all busy: it cancels such a job
/// after a while), which is no fault of the mods.
async function failure(api, id) {
  const plain = { reason: "The build failed.", unstarted: false };
  try {
    const response = await api(`/actions/runs/${id}/jobs?per_page=30`);
    if (!response.ok) return plain;
    const { jobs = [] } = await response.json();
    for (const job of jobs) {
      const step = (job.steps ?? []).find((s) => s.conclusion === "failure");
      if (step) return { reason: `The build failed at: ${step.name}.`, unstarted: false };
    }
    const never = (j) => j.conclusion === "cancelled" && (j.steps ?? []).length === 0;
    if (jobs.some(never)) {
      return { reason: "GitHub had no machine free for the build.", unstarted: true };
    }
    const job = jobs.find((j) => j.conclusion && j.conclusion !== "success");
    return job
      ? { reason: `The build ${job.conclusion.replace("_", " ")}.`, unstarted: false }
      : plain;
  } catch {
    return plain;
  }
}

/// Where the build with this key stands. `plan`: the mod builder's word, asked for when needed.
export async function state(api, kv, key, plan = async () => null) {
  const file = await artifact(api, key);
  if (file) {
    return { key, state: "ready", size: file.size_in_bytes, expires: file.expires_at };
  }
  const latest = await run(api, kv, key, plan);
  // Asked for a moment ago (`k:<key>`, when): a run made well before is an earlier build's (one
  // its player stopped, one that failed an hour ago), and the new one is not listed yet.
  const asked = kv ? Number(await kv.get(`k:${key}`)) : 0;
  if (latest && asked > 1 && Date.parse(latest.created_at) < asked - 30_000) {
    return { key, state: "queued" };
  }
  if (latest && latest.status !== "completed") {
    const since = latest.run_started_at ?? latest.created_at;
    if (latest.status === "in_progress") return { key, state: "building", since };
    // Waiting for a machine: how many builds are ahead of it.
    return { key, state: "queued", since, ahead: latest.ahead ?? 0 };
  }
  if (latest && latest.conclusion !== "success") {
    // Stopped by the player who asked for it (`cancel`): as if never asked for, so the same
    // mods can be built again at once.
    if (kv && (await kv.get(`c:${key}`)) === String(latest.id)) return { key, state: "none" };
    const why = await failure(api, latest.id);
    // A build no machine took is started again, the same run: whoever asks next (the app that
    // waits for it reads its state every little while) sets it going, a few times at most. A
    // run someone cancelled by hand is left alone.
    if (
      kv &&
      why.unstarted &&
      latest.conclusion === "failure" &&
      (latest.run_attempt ?? 1) < MOST_ATTEMPTS
    ) {
      // GitHub lists the run as queued a moment after it is asked to: meanwhile it is remembered.
      if (await kv.get(`r:${key}`)) return { key, state: "queued" };
      const again = await api(`/actions/runs/${latest.id}/rerun-failed-jobs`, { method: "POST" });
      if (again.ok) {
        await kv.put(`r:${key}`, "1", { expirationTtl: STARTED_TTL });
        return { key, state: "queued" };
      }
    }
    return { key, state: "failed", since: latest.updated_at, reason: why.reason };
  }
  // Asked for a moment ago, not listed yet.
  if (kv && (await kv.get(`k:${key}`))) return { key, state: "queued" };
  // Never built, or built and its file has expired.
  return { key, state: "none" };
}

const day = (now) => new Date(now).toISOString().slice(0, 10);

/// The records, as KV's `get` and `put` (with `expirationTtl`, seconds): kept by the Durable
/// Object when the Worker has one (`LEDGER`), else in KV (`LIMITS`) as before; null without
/// either. A record the Object has not got is looked for in KV while KV may still hold one from
/// before the move ([`KV_READ_UNTIL`]).
export function records(env, now) {
  const kv = env.LIMITS ?? null;
  if (!env.LEDGER) return kv;
  const ledger = env.LEDGER.get(env.LEDGER.idFromName("records"));
  const call = async (ask) => {
    const answer = await ledger.fetch("https://ledger/", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ ...ask, now }),
    });
    if (!answer.ok) throw new Error(`The build service's records did not answer (${answer.status}).`);
    return answer.json();
  };
  return {
    async get(key) {
      const { value } = await call({ op: "get", key });
      if (value !== null && value !== undefined) return value;
      if (!kv || now >= KV_READ_UNTIL) return null;
      try {
        return await kv.get(key);
      } catch {
        return null;
      }
    },
    async put(key, value, options) {
      await call({ op: "put", key, value: String(value), ttl: options?.expirationTtl ?? null });
    },
  };
}

/// Horizon PE: the Durable Object that keeps the records: each a value and when it lapses (null:
/// never). A lapsed one reads as missing, and an alarm clears them once a day. Only this Worker
/// can reach it; the time it is told is the Worker's request's.
export class Ledger {
  constructor(state) {
    this.storage = state.storage;
  }

  async fetch(request) {
    let ask;
    try {
      ask = await request.json();
    } catch {
      return refuse(400, "The request is not JSON.");
    }
    const now = Number.isFinite(ask?.now) ? ask.now : Date.now();
    if (ask?.op === "get" && typeof ask.key === "string") {
      const kept = await this.storage.get(ask.key);
      const live = kept && (kept.until === null || kept.until > now);
      return json({ value: live ? kept.value : null });
    }
    if (ask?.op === "put" && typeof ask.key === "string" && typeof ask.value === "string") {
      const ttl = Number(ask.ttl);
      const until = ask.ttl !== null && Number.isFinite(ttl) && ttl > 0 ? now + ttl * 1000 : null;
      await this.storage.put(ask.key, { value: ask.value, until });
      if ((await this.storage.getAlarm()) === null) await this.storage.setAlarm(now + SWEEP_MS);
      return json({ ok: true });
    }
    return refuse(400, "No such records request.");
  }

  /// Clears the lapsed records, and comes again while any are kept.
  async alarm() {
    const now = Date.now();
    const lapsed = [];
    for (const [key, kept] of await this.storage.list()) {
      if (kept?.until !== null && kept?.until !== undefined && kept.until <= now) lapsed.push(key);
    }
    // The store deletes at most 128 a call.
    for (let i = 0; i < lapsed.length; i += 128) {
      await this.storage.delete(lapsed.slice(i, i + 128));
    }
    if ((await this.storage.list({ limit: 1 })).size > 0) {
      await this.storage.setAlarm(now + SWEEP_MS);
    }
  }
}

/// Counts one more build for the device and for everyone today, unless either is at its limit.
async function allow(kv, s, device, now) {
  const [mine, all] = [`d:${day(now)}:${device}`, `g:${day(now)}`];
  const [used, total] = await Promise.all([kv.get(mine), kv.get(all)]);
  if (number(used, 0) >= s.perDevice) {
    return `This device has started ${s.perDevice} builds today. Tomorrow there are more.`;
  }
  if (number(total, 0) >= s.perDay) {
    return "Too many builds were asked for today. Tomorrow there are more.";
  }
  const kept = { expirationTtl: 2 * 24 * 60 * 60 };
  await Promise.all([
    kv.put(mine, String(number(used, 0) + 1), kept),
    kv.put(all, String(number(total, 0) + 1), kept),
  ]);
  return null;
}

async function start(request, env, s, api, fetcher, now) {
  let body;
  try {
    body = await request.json();
  } catch {
    return refuse(400, "The request is not JSON.");
  }
  const { tag, device } = body ?? {};
  if (typeof tag !== "string" || !TAG.test(tag)) {
    return refuse(400, "This app's version has no builds with mods.");
  }
  if (typeof device !== "string" || !DEVICE.test(device)) {
    return refuse(400, "The request names no device.");
  }
  const read = readMods(body.mods, s.maxMods);
  if (read.error) return refuse(400, read.error);
  // The older-format mods the release builds (its own list), in its versions; the rest must be
  // catalog mods a build takes.
  const olderMods = await older(s.repo, tag, fetcher, now);
  const catalogIds = await buildable(s.repo, fetcher, now);
  // The release's list could not be read now, and a mod asked for may be on it: whether it is
  // an older one, and whether it needs the whole game compiled, is not known. Asked again, not
  // refused (the app tries again on a "GitHub did not" answer) and not sent to the wrong
  // builder.
  if (olderMods === null && read.mods.some((mod) => !catalogIds?.has(mod.split("@")[0]))) {
    return refuse(
      503,
      "GitHub did not give this release's list of older-format mods. The app asks again shortly.",
    );
  }
  const wrong = olderVersion(read.mods, olderMods);
  if (wrong) return refuse(400, wrong);
  const catalogMods = read.mods.filter((mod) => !olderMods?.has(mod.split("@")[0]));
  // A mod that changes the game's own source is in the catalog and in no build: said now, not
  // by a build that fails some minutes in and counts against the device's day.
  const not = unbuildable(catalogMods, catalogIds);
  if (not) return refuse(400, not);
  // One older mod that needs the whole game compiled makes the whole build the release's own.
  const whole = read.mods.some((mod) => olderMods?.get(mod.split("@")[0])?.full);
  const key = await buildKey(tag, read.mods);
  const kv = records(env, now);
  const plan = () => builder(s.repo, fetcher, now);
  let known = await state(api, kv, key, plan);
  // One its player stopped, which GitHub is still stopping, is not joined: a new one is started,
  // and found instead (newer).
  if (kv && (known.state === "queued" || known.state === "building")) {
    const stopped = await kv.get(`c:${key}`);
    if (stopped && stopped !== "0") {
      const latest = await run(api, kv, key, plan);
      if (latest && String(latest.id) === stopped) known = { key, state: "none" };
    }
  }
  if (known.state === "ready" || known.state === "queued" || known.state === "building") {
    // Under way, and asked for by someone other than who started it: it is theirs too now, and
    // the one who started it can no longer stop it.
    if (kv && known.state !== "ready") {
      const [owner, shared] = await Promise.all([kv.get(`o:${key}`), kv.get(`s:${key}`)]);
      // Written once: an app asking again while it waits writes nothing more.
      if (owner && owner !== device && shared !== "1") {
        await kv.put(`s:${key}`, "1", { expirationTtl: ASKED_BY_TTL });
      }
    }
    return json(known);
  }
  if (known.state === "failed" && now - Date.parse(known.since) < FAILED_HOLD_MS) {
    return json(known);
  }
  // Without its counters the Worker would start builds for anyone without end.
  if (!kv) return refuse(503, "The build service is not set up (no LIMITS store).");
  const full = await allow(kv, s, device, now);
  if (full) return refuse(429, full);
  const mods = read.mods.join(",");
  const post = (workflow, body) =>
    api(`/actions/workflows/${workflow}/dispatches`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    });
  // A release the mod builder builds: its workflow, on its branch, told the release and that the
  // build is a player's (`serve`: the file is then named as this Worker finds it).
  const fast = await plan();
  let by = "o";
  let asked = null;
  if (!env.MOD_BUILD_REF && fast?.tags.has(tag) && !whole) {
    const ref = fast.fromTag.has(tag) ? tag : fast.ref;
    asked = await post(BUILDER, { ref, inputs: { tag, mods, key, serve: "true" } });
    if (asked.ok) by = "b";
    // The builder can't be started: the release builds itself, as before.
    else asked = null;
  }
  // Use current runner policy even for older tags. Never silently fall back to
  // the saturated release runner if the configured workflow isn't deployed.
  if (env.MOD_BUILD_REF) {
    asked = await post(WORKFLOW, { ref: env.MOD_BUILD_REF, inputs: { mods, key, release_tag: tag } });
    if (!asked.ok) return refuse(502, `Release builder unavailable (${asked.status}).`);
  }
  if (!asked) asked = await post(WORKFLOW, { ref: tag, inputs: { mods, key } });
  if (asked.status === 404 || asked.status === 422) {
    return refuse(400, "This app's version has no builds with mods.");
  }
  if (!asked.ok) return refuse(502, `GitHub did not start the build (${asked.status}).`);
  await Promise.all([
    kv.put(`k:${key}`, String(now), { expirationTtl: STARTED_TTL }),
    kv.put(`w:${key}`, by, { expirationTtl: STARTED_BY_TTL }),
    // Who started it, and nobody else yet: that device alone may stop it (`cancel`).
    kv.put(`o:${key}`, device, { expirationTtl: ASKED_BY_TTL }),
    kv.put(`s:${key}`, "0", { expirationTtl: ASKED_BY_TTL }),
    kv.put(`c:${key}`, "0", { expirationTtl: ASKED_BY_TTL }),
  ]);
  return json({ key, state: "queued" }, 202);
}

/// Stops a build under way that nobody else waits for: the app's "Stop the build". A build is
/// one for everyone who asks for the same mods, so only the device that started it may stop
/// it, and only while no other device has asked for it. Whatever else is the case, the answer
/// says the build goes on (`stopped: false`) and nothing is touched: the app stops following
/// it either way.
///
/// Horizon PE: the app asks until the answer is final, so asking again is safe, and a stop is
/// never lost: a build GitHub does not list yet (it lists a run a few seconds after it is asked
/// to) answers `again`; one asked to stop before is said stopped, and stopped by force once
/// GitHub has taken [`FORCE_AFTER_MS`] over it; one that ended without being made (no machine
/// took it) is never started again (`c:<key>`).
async function cancel(request, env, api, key, plan, now) {
  let body;
  try {
    body = await request.json();
  } catch {
    return refuse(400, "The request is not JSON.");
  }
  const device = body?.device;
  if (typeof device !== "string" || !DEVICE.test(device)) {
    return refuse(400, "The request names no device.");
  }
  const kv = records(env, now);
  const goesOn = (why) => json({ key, stopped: false, why });
  if (!kv) return goesOn("The build service keeps no record of who asked.");
  const [owner, shared] = await Promise.all([kv.get(`o:${key}`), kv.get(`s:${key}`)]);
  // Nobody asked for it, as far as this service knows: the request for it may be on its way (a
  // stop tapped as the build was asked for). Asked again for a minute; after that nothing was
  // started, and there is nothing to stop.
  if (owner === null) {
    const first = Number(await kv.get(`x:${key}`)) || 0;
    if (!first) await kv.put(`x:${key}`, String(now), { expirationTtl: STARTED_TTL });
    if (!first || now - first < 60_000) {
      return json({ key, stopped: false, again: true, why: "The build is just starting." });
    }
    return json({ key, stopped: true });
  }
  if (owner !== device) return goesOn("Another player asked for this build first.");
  if (shared === "1") return goesOn("Another player is waiting for this build too.");
  const latest = await run(api, kv, key, plan);
  if (!latest) return json({ key, stopped: false, again: true, why: "The build is just starting." });
  const stopped = () => json({ key, stopped: true });
  const before = (await kv.get(`c:${key}`)) === String(latest.id);
  const remember = () =>
    Promise.all([
      kv.put(`c:${key}`, String(latest.id), { expirationTtl: ASKED_BY_TTL }),
      kv.put(`f:${key}`, String(now), { expirationTtl: ASKED_BY_TTL }),
    ]);
  if (latest.status === "completed") {
    // Made: its file is there for whoever asks. Anything else is over, and stays so.
    if (latest.conclusion === "success") return goesOn("The build has ended.");
    if (!before) await remember();
    return stopped();
  }
  if (before) {
    const since = Number(await kv.get(`f:${key}`)) || 0;
    if (now - since < FORCE_AFTER_MS) return stopped();
    const forced = await api(`/actions/runs/${latest.id}/force-cancel`, { method: "POST" });
    // 409: it ended this moment, stopped.
    if (!forced.ok && forced.status !== 409) {
      return refuse(502, `GitHub did not stop the build (${forced.status}).`);
    }
    return stopped();
  }
  const asked = await api(`/actions/runs/${latest.id}/cancel`, { method: "POST" });
  // 409: it ended this moment (made: its file is there).
  if (asked.status === 409) return goesOn("The build has ended.");
  if (!asked.ok) return refuse(502, `GitHub did not stop the build (${asked.status}).`);
  await remember();
  return stopped();
}

async function file(api, key) {
  const found = await artifact(api, key);
  if (!found) return refuse(404, "This build's file is gone: build it again.");
  // GitHub answers with a link of its own that needs no token and lasts a minute.
  const link = await api(`/actions/artifacts/${found.id}/zip`, { redirect: "manual" });
  const location = link.headers.get("location");
  if (link.status !== 302 || !location) {
    return refuse(502, `GitHub did not hand the build's file over (${link.status}).`);
  }
  return new Response(null, { status: 302, headers: { location, "cache-control": "no-store" } });
}

export async function handle(request, env, fetcher = fetch, now = Date.now()) {
  const url = new URL(request.url);
  const parts = url.pathname.split("/").filter(Boolean);
  if (parts.length === 0 && request.method === "GET") {
    return json({ service: "horizon-pe-mod-builds", api: 1 });
  }
  if (parts[0] !== "v1" || parts[1] !== "build" || parts.length > 4) {
    return refuse(404, "No such address.");
  }
  const s = settings(env);
  if (!s) return refuse(503, "The build service is not set up (REPO, GITHUB_TOKEN).");
  const api = github(s, fetcher);
  try {
    if (parts.length === 2) {
      if (request.method !== "POST") return refuse(405, "A build is asked for with POST.");
      return await start(request, env, s, api, fetcher, now);
    }
    if (!KEY.test(parts[2])) return refuse(400, "That is not a build's key.");
    const plan = () => builder(s.repo, fetcher, now);
    if (parts.length === 4 && parts[3] === "cancel") {
      if (request.method !== "POST") return refuse(405, "A build is stopped with POST.");
      return await cancel(request, env, api, parts[2], plan, now);
    }
    if (request.method !== "GET") return refuse(405, "A build is read with GET.");
    if (parts.length === 3) {
      return json(await state(api, records(env, now), parts[2], plan));
    }
    if (parts[3] === "ipa") return await file(api, parts[2]);
    return refuse(404, "No such address.");
  } catch (error) {
    return refuse(502, String(error?.message ?? error));
  }
}

export default {
  fetch: (request, env) => handle(request, env),
};
