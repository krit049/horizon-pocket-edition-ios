// The mod builds Worker against a GitHub that is a table in memory: `node --test`.
import assert from "node:assert/strict";
import test from "node:test";
import {
  BUILDER,
  buildableLists,
  builderPlans,
  buildKey,
  handle,
  Ledger,
  olderLists,
  readMods,
  records,
  WORKFLOW,
} from "./worker.js";

const REPO = "someone/horizon-pocket-edition-ios";
const TAG = "v1.1.0-shared-worlds-mods";
const DEVICE = "0123456789abcdef0123456789abcdef";
const NOW = Date.parse("2026-11-24T12:00:00Z");

/// A KV namespace: `get` and `put` over a Map, the lifetimes noted.
function store() {
  const map = new Map();
  return {
    map,
    ttl: new Map(),
    async get(key) {
      return map.get(key) ?? null;
    },
    async put(key, value, options) {
      map.set(key, value);
      this.ttl.set(key, options?.expirationTtl);
    },
  };
}

/// GitHub's API for one repository: its artifacts, its workflows' runs, and what was asked of it.
/// `buildable`: the repository's list of the mods a build can take (none: the file can't be read).
/// `builder`: the repository's word on the mod builder (packaging/ios/mod-builder.json; none: no
/// such file), `builderRuns` that workflow's runs (none: the workflow is not there) and
/// `builderDispatch` what starting it answers.
function github({
  artifacts = [],
  runs = [],
  jobs = {},
  dispatch = 204,
  buildable = null,
  rerun = 201,
  builder = null,
  builderRuns = null,
  builderDispatch = 204,
  stop = 202,
  olderMods = null,
} = {}) {
  const asked = [];
  const lists = [];
  const fetcher = async (url, init = {}) => {
    const { pathname, searchParams, hostname } = new URL(url);
    if (hostname === "raw.githubusercontent.com") {
      // The public files: asked for without the token.
      assert.equal(init.headers?.authorization, undefined);
      lists.push(pathname);
      if (pathname === `/${REPO}/main/packaging/ios/mod-builder.json`) {
        if (builder === null) return new Response("not found", { status: 404 });
        if (builder === "down") return new Response("try later", { status: 503 });
        return typeof builder === "string" ? new Response(builder) : Response.json(builder);
      }
      // The release's own list of the older-format mods it builds (none: no such file).
      if (pathname.endsWith("/packaging/ios/older-mods.json")) {
        // Only this test's release has one; another release's is not there, as before 1.1.2.
        if (pathname !== `/${REPO}/${TAG}/packaging/ios/older-mods.json`) {
          return new Response("not found", { status: 404 });
        }
        if (olderMods === null) return new Response("not found", { status: 404 });
        if (olderMods === "down") return new Response("unavailable", { status: 503 });
        return Response.json({ engine: "starling-0.9.0", mods: olderMods });
      }
      assert.equal(pathname, `/${REPO}/main/packaging/ios/catalog-buildable.json`);
      if (buildable === null) return new Response("not found", { status: 404 });
      return typeof buildable === "string"
        ? new Response(buildable)
        : Response.json({ engine: "starling-0.9.0", mods: buildable });
    }
    asked.push({ method: init.method ?? "GET", pathname, body: init.body, init });
    assert.equal(init.headers.authorization, "Bearer token");
    const base = `/repos/${REPO}/actions`;
    if (pathname === `${base}/artifacts`) {
      const name = searchParams.get("name");
      return Response.json({ artifacts: artifacts.filter((a) => a.name === name) });
    }
    // GitHub's `event` filter lists a run only once its index has it (`listedByEvent: false`: not
    // yet, as on 2026-12-02 for hours); the plain list has every run at once.
    const listed = (list) => {
      const event = searchParams.get("event");
      if (!event) return list;
      return list.filter(
        (r) => r.listedByEvent !== false && (r.event ?? "workflow_dispatch") === event,
      );
    };
    if (pathname === `${base}/workflows/${WORKFLOW}/runs`) {
      return Response.json({ workflow_runs: listed(runs) });
    }
    if (pathname === `${base}/workflows/${WORKFLOW}/dispatches`) {
      return new Response(null, { status: dispatch });
    }
    if (pathname === `${base}/workflows/${BUILDER}/runs`) {
      if (builderRuns === null) return new Response("not found", { status: 404 });
      return Response.json({ workflow_runs: listed(builderRuns) });
    }
    if (pathname === `${base}/workflows/${BUILDER}/dispatches`) {
      return new Response(null, { status: builderDispatch });
    }
    if (/\/runs\/\d+\/rerun-failed-jobs$/.test(pathname)) {
      assert.equal(init.method, "POST");
      return new Response(null, { status: rerun });
    }
    if (/\/runs\/\d+\/force-cancel$/.test(pathname)) {
      assert.equal(init.method, "POST");
      return new Response(null, { status: stop });
    }
    if (/\/runs\/\d+\/cancel$/.test(pathname)) {
      assert.equal(init.method, "POST");
      return new Response(null, { status: stop });
    }
    const job = /\/runs\/(\d+)\/jobs$/.exec(pathname);
    if (job) return Response.json({ jobs: jobs[job[1]] ?? [] });
    const zip = /\/artifacts\/(\d+)\/zip$/.exec(pathname);
    if (zip) {
      assert.equal(init.redirect, "manual");
      return new Response(null, {
        status: 302,
        headers: { location: `https://files.example/${zip[1]}?sig=short` },
      });
    }
    return new Response("not found", { status: 404 });
  };
  return { fetcher, asked, lists };
}

/// A fresh service each time: what it read of the repository's files is forgotten.
const env = (more = {}) => {
  builderPlans.clear();
  olderLists.clear();
  return { REPO, GITHUB_TOKEN: "token", LIMITS: store(), ...more };
};

const post = (body) =>
  new Request("https://builds.example/v1/build", { method: "POST", body: JSON.stringify(body) });

const get = (path) => new Request(`https://builds.example${path}`);

const asking = (mods = ["waymap@1.2.0", "appleskin@3.0.1"], more = {}) =>
  post({ tag: TAG, mods, device: DEVICE, ...more });

test("the same mods in any order are the same build", async () => {
  const a = readMods(["waymap@1.2.0", "appleskin@3.0.1"], 24).mods;
  const b = readMods(["appleskin@3.0.1", "waymap@1.2.0"], 24).mods;
  assert.deepEqual(a, ["appleskin@3.0.1", "waymap@1.2.0"]);
  assert.deepEqual(a, b);
  assert.equal(await buildKey(TAG, a), await buildKey(TAG, b));
  assert.match(await buildKey(TAG, a), /^[0-9a-f]{24}$/);
  // Another edition, another version of a mod: another build.
  assert.notEqual(await buildKey(TAG, a), await buildKey("v1.1.0", a));
  assert.notEqual(await buildKey(TAG, a), await buildKey(TAG, ["appleskin@3.0.2", "waymap@1.2.0"]));
});

test("what is not a catalog mod is refused before GitHub hears of it", async () => {
  const { fetcher, asked } = github();
  for (const mods of [
    [],
    "waymap@1.2.0",
    ["waymap"],
    ["Waymap@1.2.0"],
    ["waymap@1.2.0; rm -rf /"],
    ["../waymap@1"],
    ["waymap@1.2.0", "waymap@1.3.0"],
    Array.from({ length: 25 }, (_, i) => `mod${i}@1`),
  ]) {
    const response = await handle(asking(mods), env(), fetcher, NOW);
    assert.equal(response.status, 400, JSON.stringify(mods));
    assert.ok((await response.json()).error);
  }
  for (const body of [
    { tag: "main", mods: ["waymap@1"], device: DEVICE },
    { tag: "v1.1.0-other", mods: ["waymap@1"], device: DEVICE },
    { tag: TAG, mods: ["waymap@1"], device: "me" },
    { tag: TAG, mods: ["waymap@1"] },
  ]) {
    assert.equal((await handle(post(body), env(), fetcher, NOW)).status, 400);
  }
  const broken = new Request("https://builds.example/v1/build", { method: "POST", body: "{" });
  assert.equal((await handle(broken, env(), fetcher, NOW)).status, 400);
  assert.equal(asked.length, 0);
});

test("current runner policy keeps the requested release and artifact key", async () => {
  const { fetcher, asked } = github();
  const result = await handle(asking(), env({ MOD_BUILD_REF: "main" }), fetcher, NOW);
  assert.equal(result.status, 202);
  const key = await buildKey(TAG, ["appleskin@3.0.1", "waymap@1.2.0"]);
  assert.deepEqual(JSON.parse(asked.find(a => a.method === "POST").body), {
    ref: "main", inputs: { mods: "appleskin@3.0.1,waymap@1.2.0", key, release_tag: TAG },
  });
});

test("a new build is started once, at the release's own tag", async () => {
  const { fetcher, asked } = github();
  const e = env();
  const response = await handle(asking(), e, fetcher, NOW);
  assert.equal(response.status, 202);
  const { key, state } = await response.json();
  assert.equal(state, "queued");
  assert.equal(key, await buildKey(TAG, ["appleskin@3.0.1", "waymap@1.2.0"]));
  const started = asked.filter((a) => a.method === "POST");
  assert.equal(started.length, 1);
  assert.deepEqual(JSON.parse(started[0].body), {
    ref: TAG,
    inputs: { mods: "appleskin@3.0.1,waymap@1.2.0", key },
  });
  // Counted for the device and for the day, and remembered for the moment GitHub takes to list it.
  assert.equal(e.LIMITS.map.get(`d:2026-11-24:${DEVICE}`), "1");
  assert.equal(e.LIMITS.map.get("g:2026-11-24"), "1");
  assert.equal(e.LIMITS.map.get(`k:${key}`), String(NOW));
  // Asked again a moment later (GitHub lists no run yet): the same build, not a second one.
  const again = await handle(asking(["waymap@1.2.0", "appleskin@3.0.1"]), e, fetcher, NOW + 5000);
  assert.deepEqual(await again.json(), { key, state: "queued" });
  assert.equal(asked.filter((a) => a.method === "POST").length, 1);
  assert.equal(e.LIMITS.map.get(`d:2026-11-24:${DEVICE}`), "1");
});

test("a build under way or finished is found, not started again", async () => {
  const key = await buildKey(TAG, ["appleskin@3.0.1", "waymap@1.2.0"]);
  const running = github({
    runs: [
      { id: 7, display_title: "mod-build 000000000000000000000000", status: "completed" },
      {
        id: 8,
        display_title: `mod-build ${key}`,
        status: "in_progress",
        run_started_at: "2026-11-24T11:50:00Z",
      },
    ],
  });
  const during = await handle(asking(), env(), running.fetcher, NOW);
  assert.deepEqual(await during.json(), {
    key,
    state: "building",
    since: "2026-11-24T11:50:00Z",
  });
  assert.equal(running.asked.filter((a) => a.method === "POST").length, 0);

  const done = github({
    artifacts: [
      { id: 41, name: `mod-build-${key}`, expired: true, created_at: "2026-11-01T00:00:00Z" },
      {
        id: 42,
        name: `mod-build-${key}`,
        expired: false,
        created_at: "2026-11-24T11:58:00Z",
        size_in_bytes: 123456789,
        expires_at: "2026-12-01T11:58:00Z",
      },
    ],
  });
  const ready = await handle(asking(), env(), done.fetcher, NOW);
  assert.deepEqual(await ready.json(), {
    key,
    state: "ready",
    size: 123456789,
    expires: "2026-12-01T11:58:00Z",
  });
  assert.equal(done.asked.filter((a) => a.method === "POST").length, 0);
  // Its file: GitHub's own link, handed on.
  const link = await handle(get(`/v1/build/${key}/ipa`), env(), done.fetcher, NOW);
  assert.equal(link.status, 302);
  assert.equal(link.headers.get("location"), "https://files.example/42?sig=short");
});

test("a failed build says where it failed and waits an hour", async () => {
  const key = await buildKey(TAG, ["appleskin@3.0.1", "waymap@1.2.0"]);
  const failed = (updated) =>
    github({
      runs: [
        {
          id: 9,
          display_title: `mod-build ${key}`,
          status: "completed",
          conclusion: "failure",
          updated_at: updated,
        },
      ],
      jobs: {
        9: [
          { conclusion: "success", steps: [{ name: "Check the request", conclusion: "success" }] },
          { conclusion: "failure", steps: [{ name: "Build the game", conclusion: "failure" }] },
        ],
      },
    });
  const fresh = failed("2026-11-24T11:40:00Z");
  const told = await handle(asking(), env(), fresh.fetcher, NOW);
  assert.deepEqual(await told.json(), {
    key,
    state: "failed",
    since: "2026-11-24T11:40:00Z",
    reason: "The build failed at: Build the game.",
  });
  assert.equal(fresh.asked.filter((a) => a.method === "POST").length, 0);
  // The app reads the same.
  const read = await handle(get(`/v1/build/${key}`), env(), fresh.fetcher, NOW);
  assert.equal((await read.json()).state, "failed");
  // An hour on, asking again tries again.
  const old = failed("2026-11-24T10:30:00Z");
  const retried = await handle(asking(), env(), old.fetcher, NOW);
  assert.equal(retried.status, 202);
  assert.equal(old.asked.filter((a) => a.method === "POST").length, 1);
});

test("a build GitHub had no machine for is started again, a few times", async () => {
  const key = await buildKey(TAG, ["appleskin@3.0.1", "waymap@1.2.0"]);
  // As GitHub lists it: the run failed, its build job cancelled with no step ever run.
  const unstarted = (more = {}, most = {}) =>
    github({
      runs: [
        {
          id: 9,
          display_title: `mod-build ${key}`,
          status: "completed",
          conclusion: "failure",
          run_attempt: 1,
          updated_at: "2026-11-24T11:40:00Z",
          ...more,
        },
      ],
      jobs: {
        9: [
          { conclusion: "success", steps: [{ name: "Check the request", conclusion: "success" }] },
          { conclusion: "cancelled", steps: [] },
          { conclusion: "skipped", steps: [] },
        ],
      },
      ...most,
    });
  const reruns = (g) => g.asked.filter((a) => a.pathname.endsWith("/rerun-failed-jobs")).length;
  // The app that waits reads the state: that starts the same run again, once, and counts for
  // nobody's day.
  const first = unstarted();
  const e = env();
  const read = await handle(get(`/v1/build/${key}`), e, first.fetcher, NOW);
  assert.deepEqual(await read.json(), { key, state: "queued" });
  assert.equal(reruns(first), 1);
  const again = await handle(get(`/v1/build/${key}`), e, first.fetcher, NOW);
  assert.deepEqual(await again.json(), { key, state: "queued" });
  const asked = await handle(asking(), e, first.fetcher, NOW);
  assert.equal((await asked.json()).state, "queued");
  assert.equal(reruns(first), 1);
  assert.deepEqual([...e.LIMITS.map.keys()], [`r:${key}`]);
  assert.equal(first.asked.filter((a) => a.pathname.endsWith("/dispatches")).length, 0);
  // The third try was the last: then it failed, and says what it was.
  const last = unstarted({ run_attempt: 3 });
  const told = await handle(get(`/v1/build/${key}`), env(), last.fetcher, NOW);
  assert.deepEqual(await told.json(), {
    key,
    state: "failed",
    since: "2026-11-24T11:40:00Z",
    reason: "GitHub had no machine free for the build.",
  });
  assert.equal(reruns(last), 0);
  // A run cancelled by hand stays cancelled, and so does one GitHub won't start again.
  const byHand = unstarted({ conclusion: "cancelled" });
  const left = await handle(get(`/v1/build/${key}`), env(), byHand.fetcher, NOW);
  assert.equal((await left.json()).state, "failed");
  assert.equal(reruns(byHand), 0);
  const refused = unstarted({}, { rerun: 403 });
  const kept = await handle(get(`/v1/build/${key}`), env(), refused.fetcher, NOW);
  assert.equal((await kept.json()).state, "failed");
  // A build that failed at a step is not started again by itself (the test above).
});

test("a device and a day have only so many builds", async () => {
  const { fetcher, asked } = github();
  const e = env({ PER_DEVICE_PER_DAY: "2", PER_DAY: "3" });
  const build = (n, device = DEVICE) =>
    handle(post({ tag: TAG, mods: [`mod${n}@1`], device }), e, fetcher, NOW);
  assert.equal((await build(1)).status, 202);
  assert.equal((await build(2)).status, 202);
  const third = await build(3);
  assert.equal(third.status, 429);
  assert.match((await third.json()).error, /2 builds today/);
  // Another device has its own, until the day's are gone.
  const other = "f".repeat(32);
  assert.equal((await build(4, other)).status, 202);
  assert.equal((await build(5, other)).status, 429);
  assert.equal(asked.filter((a) => a.method === "POST").length, 3);
  // Tomorrow there are more.
  const tomorrow = await handle(
    post({ tag: TAG, mods: ["mod6@1"], device: DEVICE }),
    e,
    fetcher,
    NOW + 24 * 60 * 60 * 1000,
  );
  assert.equal(tomorrow.status, 202);
});

test("a mod no build takes is refused before a build is started or counted", async () => {
  buildableLists.clear();
  const list = { waymap: "1.2.0", appleskin: "3.0.1" };
  const { fetcher, asked, lists } = github({ buildable: list });
  const e = env();
  const one = await handle(asking(["waymap@1.2.0", "voice_chat@1.0.3"]), e, fetcher, NOW);
  assert.equal(one.status, 400);
  assert.match((await one.json()).error, /^voice_chat can't be built into the app\./);
  const two = await handle(asking(["freecam_plus@2.0.1", "voice_chat@1.0.3"]), e, fetcher, NOW);
  assert.match((await two.json()).error, /^freecam_plus, voice_chat can't be built/);
  // GitHub was asked nothing, and the device's day is whole.
  assert.equal(asked.length, 0);
  assert.equal(e.LIMITS.map.size, 0);
  // A mod of the list is built, in a newer version too; the list was read once for all of this.
  const fine = await handle(asking(["waymap@1.3.0", "appleskin@3.0.1"]), e, fetcher, NOW);
  assert.equal(fine.status, 202);
  assert.equal(lists.filter((path) => path.endsWith("/catalog-buildable.json")).length, 1);
  // Read again when it is old; a list that can't be read then leaves the one known.
  const later = NOW + 11 * 60 * 1000;
  const gone = github();
  const still = await handle(asking(["voice_chat@1.0.3"]), env(), gone.fetcher, later);
  assert.equal(still.status, 400);
  assert.equal(gone.lists.filter((path) => path.endsWith("/catalog-buildable.json")).length, 1);
  // No list at all (a fork without the file, GitHub's files down, not a list): nothing is refused.
  for (const buildable of [null, "<html>", "{}", '{"mods":{}}', '{"mods":[]}']) {
    buildableLists.clear();
    const none = github({ buildable });
    const open = await handle(asking(["voice_chat@1.0.3"]), env(), none.fetcher, NOW);
    assert.equal(open.status, 202, String(buildable));
  }
  buildableLists.clear();
});

const posts = (asked) => asked.filter((a) => a.method === "POST");
const MODS = ["appleskin@3.0.1", "waymap@1.2.0"];

test("without the builder's word every build is the release's own, as before", async () => {
  // No file, a file that does not read, one that names no branch, one whose releases are not
  // releases: nothing is the builder's.
  for (const builder of [
    null,
    "<html>",
    { tags: [TAG] },
    { ref: "main" },
    { ref: "main", tags: "all" },
    { ref: "main", tags: [TAG, "main"] },
    { ref: "feature/x", tags: [TAG] },
    { ref: "main", tags: [] },
    { ref: "main", tags: ["v1.1.0"] },
  ]) {
    const { fetcher, asked } = github({ builder, builderRuns: [] });
    const e = env();
    const response = await handle(asking(), e, fetcher, NOW);
    assert.equal(response.status, 202, JSON.stringify(builder));
    const { key } = await response.json();
    const started = posts(asked);
    assert.equal(started.length, 1);
    assert.ok(started[0].pathname.endsWith(`/workflows/${WORKFLOW}/dispatches`));
    assert.deepEqual(JSON.parse(started[0].body), {
      ref: TAG,
      inputs: { mods: MODS.join(","), key },
    });
    assert.equal(e.LIMITS.map.get(`w:${key}`), "o");
  }
});

test("an older-format mod the release builds is taken, in its version, and goes the builder's way", async () => {
  buildableLists.clear();
  const olderMods = {
    zoom: { version: "2.0.0", sha256: "native-mods", route: "fast" },
    viahorizon: { version: "0.8.8-dev", sha256: "x", route: "full" },
  };
  // Fast: the builder, like any build of a release it builds; the catalog's list names only
  // the catalog mod.
  {
    const { fetcher, asked } = github({
      builder: { ref: "main", tags: [TAG] },
      builderRuns: [],
      buildable: { appleskin: "3.0.1" },
      olderMods,
    });
    const e = env();
    const response = await handle(asking(["appleskin@3.0.1", "zoom@2.0.0"]), e, fetcher, NOW);
    assert.equal(response.status, 202);
    const { key } = await response.json();
    const started = posts(asked);
    assert.equal(started.length, 1);
    assert.ok(started[0].pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
    assert.equal(JSON.parse(started[0].body).inputs.mods, "appleskin@3.0.1,zoom@2.0.0");
    assert.equal(e.LIMITS.map.get(`w:${key}`), "b");
    // The key is the build's as ever: the same mods are the same build.
    assert.equal(key, await buildKey(TAG, ["appleskin@3.0.1", "zoom@2.0.0"]));
  }
  // One that needs the whole game: the release's own workflow, though the builder builds it.
  {
    const { fetcher, asked } = github({
      builder: { ref: "main", tags: [TAG] },
      builderRuns: [],
      buildable: { appleskin: "3.0.1" },
      olderMods,
    });
    buildableLists.clear();
    const e = env();
    const response = await handle(asking(["viahorizon@0.8.8-dev", "zoom@2.0.0"]), e, fetcher, NOW);
    assert.equal(response.status, 202);
    const { key } = await response.json();
    const started = posts(asked);
    assert.equal(started.length, 1);
    assert.ok(started[0].pathname.endsWith(`/workflows/${WORKFLOW}/dispatches`));
    assert.deepEqual(JSON.parse(started[0].body), {
      ref: TAG,
      inputs: { mods: "viahorizon@0.8.8-dev,zoom@2.0.0", key },
    });
    assert.equal(e.LIMITS.map.get(`w:${key}`), "o");
  }
  // Another version than the release builds, and a mod neither list has: refused, nothing started.
  for (const [mods, says] of [
    [["zoom@1.0.0"], /zoom 1\.0\.0 is not the version this app's release builds \(2\.0\.0\)/],
    [["nothere@1.0.0"], /nothere can't be built/],
  ]) {
    const { fetcher, asked } = github({ buildable: { appleskin: "3.0.1" }, olderMods });
    const response = await handle(asking(mods), env(), fetcher, NOW);
    assert.equal(response.status, 400);
    assert.match((await response.json()).error, says);
    assert.equal(posts(asked).length, 0);
    buildableLists.clear();
  }
  buildableLists.clear();
});

test("a release's older-mods list that can't be read now asks again for a mod that may be on it", async () => {
  // A mod the catalog's list doesn't have: older or not, and how built, isn't known now.
  buildableLists.clear();
  {
    const { fetcher, asked } = github({ buildable: { appleskin: "3.0.1" }, olderMods: "down" });
    const response = await handle(asking(["zoom@2.0.0"]), env(), fetcher, NOW);
    assert.equal(response.status, 503);
    assert.match((await response.json()).error, /^GitHub did not give this release's list/);
    assert.equal(posts(asked).length, 0);
  }
  // Only catalog mods: nothing waits on that list.
  {
    const { fetcher, asked } = github({ buildable: { appleskin: "3.0.1" }, olderMods: "down" });
    const response = await handle(asking(["appleskin@3.0.1"]), env(), fetcher, NOW);
    assert.equal(response.status, 202);
    assert.equal(posts(asked).length, 1);
  }
  buildableLists.clear();
});

test("a release the builder builds is started with it, on its branch, as a player's build", async () => {
  const { fetcher, asked, lists } = github({
    builder: { ref: "main", tags: ["v1.1.1", TAG] },
    builderRuns: [],
  });
  const e = env();
  const response = await handle(asking(), e, fetcher, NOW);
  assert.equal(response.status, 202);
  const { key, state } = await response.json();
  assert.equal(state, "queued");
  // The same key as ever: the build is found by it whichever workflow made it.
  assert.equal(key, await buildKey(TAG, MODS));
  const started = posts(asked);
  assert.equal(started.length, 1);
  assert.ok(started[0].pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
  assert.deepEqual(JSON.parse(started[0].body), {
    ref: "main",
    inputs: { tag: TAG, mods: MODS.join(","), key, serve: "true" },
  });
  assert.equal(e.LIMITS.map.get(`w:${key}`), "b");
  assert.equal(e.LIMITS.ttl.get(`w:${key}`), 24 * 60 * 60);
  assert.equal(e.LIMITS.map.get(`d:2026-11-24:${DEVICE}`), "1");
  // The repository's word is read once for a while, not for every request.
  const again = await handle(asking(), e, fetcher, NOW + 5000);
  assert.deepEqual(await again.json(), { key, state: "queued" });
  assert.equal(posts(asked).length, 1);
  assert.equal(lists.filter((path) => path.endsWith("/mod-builder.json")).length, 1);
  // Another release, which the builder does not build: its own workflow, at its tag.
  const other = await handle(
    post({ tag: "v1.0.0", mods: MODS, device: DEVICE }),
    e,
    fetcher,
    NOW + 6000,
  );
  assert.equal(other.status, 202);
  const last = posts(asked).at(-1);
  assert.ok(last.pathname.endsWith(`/workflows/${WORKFLOW}/dispatches`));
  assert.equal(JSON.parse(last.body).ref, "v1.0.0");
});

test("a release newer than the branch's builder is built by the builder at its own tag", async () => {
  const { fetcher, asked } = github({
    builder: { ref: "main", tags: ["v1.1.1", TAG], from_tag: [TAG] },
    builderRuns: [],
  });
  const e = env();
  const response = await handle(asking(), e, fetcher, NOW);
  assert.equal(response.status, 202);
  const { key } = await response.json();
  const started = posts(asked);
  assert.equal(started.length, 1);
  assert.ok(started[0].pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
  assert.deepEqual(JSON.parse(started[0].body), {
    ref: TAG,
    inputs: { tag: TAG, mods: MODS.join(","), key, serve: "true" },
  });
  assert.equal(e.LIMITS.map.get(`w:${key}`), "b");
  // A release the builder builds on its branch: there, as before.
  const other = await handle(
    post({ tag: "v1.1.1", mods: MODS, device: DEVICE }),
    e,
    fetcher,
    NOW + 6000,
  );
  assert.equal(other.status, 202);
  const last = posts(asked).at(-1);
  assert.ok(last.pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
  assert.equal(JSON.parse(last.body).ref, "main");
});

test("a builder's word naming a release it does not build, or no list, is not taken", async () => {
  for (const builder of [
    { ref: "main", tags: ["v1.1.1"], from_tag: [TAG] },
    { ref: "main", tags: [TAG], from_tag: TAG },
  ]) {
    const { fetcher, asked } = github({ builder, builderRuns: [] });
    const response = await handle(asking(), env(), fetcher, NOW);
    assert.equal(response.status, 202);
    // As without the builder's word: the release's own workflow, at its tag.
    const started = posts(asked);
    assert.equal(started.length, 1);
    assert.ok(started[0].pathname.endsWith(`/workflows/${WORKFLOW}/dispatches`));
    assert.equal(JSON.parse(started[0].body).ref, TAG);
  }
});

test("the builder's word is read again after a while, and kept when it can't be read", async () => {
  const on = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [] });
  const e = env();
  await handle(asking(), e, on.fetcher, NOW);
  assert.ok(posts(on.asked)[0].pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
  // Minutes later the file can't be fetched: the builder stays on.
  const down = github({ builder: "down", builderRuns: [] });
  await handle(asking(["waymap@1.2.0"]), e, down.fetcher, NOW + 5 * 60 * 1000);
  assert.ok(posts(down.asked)[0].pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
  // Later the file is gone (the builder was turned off): the release builds itself.
  const off = github({ builder: null, builderRuns: [] });
  await handle(asking(["appleskin@3.0.1"]), e, off.fetcher, NOW + 10 * 60 * 1000);
  assert.ok(posts(off.asked)[0].pathname.endsWith(`/workflows/${WORKFLOW}/dispatches`));
});

test("when the builder can't be started the release builds itself", async () => {
  for (const builderDispatch of [404, 422, 500]) {
    const { fetcher, asked } = github({
      builder: { ref: "main", tags: [TAG] },
      builderRuns: [],
      builderDispatch,
    });
    const e = env();
    const response = await handle(asking(), e, fetcher, NOW);
    assert.equal(response.status, 202, String(builderDispatch));
    const { key } = await response.json();
    const started = posts(asked);
    assert.equal(started.length, 2);
    assert.ok(started[0].pathname.endsWith(`/workflows/${BUILDER}/dispatches`));
    assert.ok(started[1].pathname.endsWith(`/workflows/${WORKFLOW}/dispatches`));
    assert.deepEqual(JSON.parse(started[1].body), {
      ref: TAG,
      inputs: { mods: MODS.join(","), key },
    });
    // Remembered as the release's own build, and counted once.
    assert.equal(e.LIMITS.map.get(`w:${key}`), "o");
    assert.equal(e.LIMITS.map.get(`d:2026-11-24:${DEVICE}`), "1");
  }
});

test("a build the builder is making is found by its key, and only where it was started", async () => {
  const key = await buildKey(TAG, MODS);
  const running = {
    id: 9,
    display_title: `mod-build ${key}`,
    status: "in_progress",
    created_at: "2026-11-24T11:50:00Z",
    run_started_at: "2026-11-24T11:51:00Z",
  };
  // Remembered as the builder's: its workflow alone is asked.
  const mine = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [running] });
  const e = env();
  e.LIMITS.map.set(`w:${key}`, "b");
  const during = await handle(get(`/v1/build/${key}`), e, mine.fetcher, NOW);
  assert.deepEqual(await during.json(), { key, state: "building", since: "2026-11-24T11:51:00Z" });
  assert.equal(mine.asked.filter((a) => a.pathname.endsWith(`/${WORKFLOW}/runs`)).length, 0);
  assert.equal(mine.lists.length, 0);
  // Remembered as the release's own: the builder's is not asked, nor the repository's word.
  const own = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [running] });
  const o = env();
  o.LIMITS.map.set(`w:${key}`, "o");
  const none = await handle(get(`/v1/build/${key}`), o, own.fetcher, NOW);
  assert.deepEqual(await none.json(), { key, state: "none" });
  assert.equal(own.asked.filter((a) => a.pathname.endsWith(`/${BUILDER}/runs`)).length, 0);
  assert.equal(own.lists.length, 0);
  // Nobody remembers (a day went by): both are asked, and the newer run is the build's.
  const older = {
    id: 5,
    display_title: `mod-build ${key}`,
    status: "completed",
    conclusion: "failure",
    created_at: "2026-11-24T09:00:00Z",
    updated_at: "2026-11-24T09:30:00Z",
  };
  const both = github({
    builder: { ref: "main", tags: [TAG] },
    runs: [older],
    builderRuns: [running],
  });
  const found = await handle(get(`/v1/build/${key}`), env(), both.fetcher, NOW);
  assert.equal((await found.json()).state, "building");
  // And a build asked for while the builder makes it is not started again.
  const again = await handle(asking(), env(), both.fetcher, NOW);
  assert.equal((await again.json()).state, "building");
  assert.equal(posts(both.asked).length, 0);
  // Without the builder's word, and with no such workflow, only the release's own run counts.
  const before = github({ runs: [older] });
  const failed = await handle(get(`/v1/build/${key}`), env(), before.fetcher, NOW);
  assert.equal((await failed.json()).state, "failed");
  assert.equal(before.asked.filter((a) => a.pathname.endsWith(`/${BUILDER}/runs`)).length, 0);
  const absent = github({ builder: { ref: "main", tags: [TAG] }, runs: [older] });
  const still = await handle(get(`/v1/build/${key}`), env(), absent.fetcher, NOW);
  assert.equal((await still.json()).state, "failed");
});

test("a waiting build says how many builds are ahead of it", async () => {
  const key = await buildKey(TAG, MODS);
  const other = (id, status, created_at, more = {}) => ({
    id,
    display_title: `mod-build ${String(id).padStart(24, "0")}`,
    status,
    created_at,
    ...more,
  });
  const mine = {
    id: 20,
    display_title: `mod-build ${key}`,
    status: "queued",
    created_at: "2026-11-24T11:50:00Z",
  };
  // GitHub lists the newest first.
  const builderRuns = [
    // Asked for after it: behind it.
    other(22, "queued", "2026-11-24T11:55:00Z"),
    other(21, "in_progress", "2026-11-24T11:52:00Z"),
    mine,
    // Asked for before it and not finished: waiting, or being made.
    other(19, "queued", "2026-11-24T11:49:00Z"),
    other(18, "in_progress", "2026-11-24T11:40:00Z"),
    other(17, "queued", "2026-11-24T11:30:00Z"),
    // Finished: no longer in the way.
    other(16, "completed", "2026-11-24T11:00:00Z", { conclusion: "success" }),
    // Not a player's build (a trial of the builder): not counted.
    {
      id: 15,
      display_title: "mod-builder trial · v1.1.1 · zoom@1.0.0",
      status: "queued",
      created_at: "2026-11-24T10:00:00Z",
    },
  ];
  const line = github({ builder: { ref: "main", tags: [TAG] }, builderRuns });
  const e = env();
  e.LIMITS.map.set(`w:${key}`, "b");
  const waiting = await handle(get(`/v1/build/${key}`), e, line.fetcher, NOW);
  assert.deepEqual(await waiting.json(), {
    key,
    state: "queued",
    since: "2026-11-24T11:50:00Z",
    ahead: 3,
  });
  // The same build asked for again is found waiting, with the same word.
  const again = await handle(asking(MODS), e, line.fetcher, NOW);
  assert.equal((await again.json()).ahead, 3);
  assert.equal(posts(line.asked).length, 0);
  // The first in line has none ahead; one being made says nothing of a line.
  const first = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [mine] });
  const next = await handle(get(`/v1/build/${key}`), e, first.fetcher, NOW);
  assert.equal((await next.json()).ahead, 0);
  const made = github({
    builder: { ref: "main", tags: [TAG] },
    builderRuns: [{ ...mine, status: "in_progress" }, other(19, "queued", "2026-11-24T11:49:00Z")],
  });
  const during = await handle(get(`/v1/build/${key}`), e, made.fetcher, NOW);
  assert.deepEqual(await during.json(), {
    key,
    state: "building",
    since: "2026-11-24T11:50:00Z",
  });
  // The release's own workflow counts its own line the same way.
  const own = github({ runs: [mine, other(19, "queued", "2026-11-24T11:49:00Z")] });
  const old = await handle(get(`/v1/build/${key}`), env(), own.fetcher, NOW);
  assert.equal((await old.json()).ahead, 1);
});

test("the player who started a build can stop it, while nobody else waits for it", async () => {
  const key = await buildKey(TAG, MODS);
  const OTHER = "fedcba9876543210fedcba9876543210";
  const stopping = (device = DEVICE) =>
    new Request(`https://builds.example/v1/build/${key}/cancel`, {
      method: "POST",
      body: JSON.stringify({ device }),
    });
  const waiting = {
    id: 30,
    display_title: `mod-build ${key}`,
    status: "queued",
    // Made as it was asked for (GitHub makes a run when it is asked to).
    created_at: "2026-11-24T12:00:01Z",
  };
  const stops = (g) => g.asked.filter((a) => a.pathname.endsWith("/cancel"));
  // Asked for by this device: the builder is started, and who started it is remembered.
  const e = env();
  const fresh = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [] });
  assert.equal((await handle(asking(MODS), e, fresh.fetcher, NOW)).status, 202);
  assert.equal(e.LIMITS.map.get(`o:${key}`), DEVICE);
  // Another device may not stop it, nor one that names no device.
  const line = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [waiting] });
  const theirs = await handle(stopping(OTHER), e, line.fetcher, NOW);
  assert.equal((await theirs.json()).stopped, false);
  assert.equal((await handle(stopping("me"), e, line.fetcher, NOW)).status, 400);
  assert.equal(stops(line).length, 0);
  // The one who started it may: GitHub is asked to cancel that run, once.
  const mine = await handle(stopping(), e, line.fetcher, NOW);
  assert.deepEqual(await mine.json(), { key, stopped: true });
  assert.equal(stops(line).length, 1);
  assert.ok(stops(line)[0].pathname.endsWith("/runs/30/cancel"));
  // Stopped, it is as if never asked for: the same mods can be built again at once.
  const stopped = { ...waiting, status: "completed", conclusion: "cancelled" };
  const after = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [stopped] });
  const gone = await handle(get(`/v1/build/${key}`), e, after.fetcher, NOW);
  assert.deepEqual(await gone.json(), { key, state: "none" });
  const again = await handle(asking(MODS), e, after.fetcher, NOW);
  assert.equal(again.status, 202);
  assert.equal(posts(after.asked).filter((a) => a.pathname.endsWith("/dispatches")).length, 1);
  // A run someone else cancelled (by hand, on GitHub) still says it failed.
  const byHand = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [stopped] });
  const failed = await handle(get(`/v1/build/${key}`), env(), byHand.fetcher, NOW);
  assert.equal((await failed.json()).state, "failed");

  // Once another player asks for the same build, it is theirs too: nobody stops it.
  const two = env();
  const begun = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [] });
  await handle(asking(MODS), two, begun.fetcher, NOW);
  const shared = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [waiting] });
  const second = await handle(asking(MODS, { device: OTHER }), two, shared.fetcher, NOW);
  assert.equal((await second.json()).state, "queued");
  const kept = await handle(stopping(), two, shared.fetcher, NOW);
  assert.equal((await kept.json()).stopped, false);
  assert.equal(stops(shared).length, 0);
  // The one who started it asking again does not make it shared.
  const one = env();
  await handle(asking(MODS), one, begun.fetcher, NOW);
  await handle(asking(MODS), one, shared.fetcher, NOW);
  assert.equal((await (await handle(stopping(), one, shared.fetcher, NOW)).json()).stopped, true);

  // A build that has been made, or that nobody here started, is left alone; so is a wrong method.
  const done = { ...waiting, status: "completed", conclusion: "success" };
  const over = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [done] });
  const late = env();
  await handle(asking(MODS), late, begun.fetcher, NOW);
  assert.equal((await (await handle(stopping(), late, over.fetcher, NOW)).json()).stopped, false);
  assert.equal((await (await handle(stopping(), env(), line.fetcher, NOW)).json()).stopped, false);
  assert.equal((await handle(get(`/v1/build/${key}/cancel`), e, line.fetcher, NOW)).status, 405);
  assert.equal(stops(over).length, 0);
});

test("a stop is never lost: too early, asked twice, slow to take, or a build no machine took", async () => {
  const key = await buildKey(TAG, MODS);
  const stopping = () =>
    new Request(`https://builds.example/v1/build/${key}/cancel`, {
      method: "POST",
      body: JSON.stringify({ device: DEVICE }),
    });
  const builder = { ref: "main", tags: [TAG] };
  const waiting = {
    id: 31,
    display_title: `mod-build ${key}`,
    status: "queued",
    created_at: "2026-11-24T12:00:01Z",
  };
  const paths = (g) => posts(g.asked).map((a) => a.pathname.split("/").slice(-2).join("/"));
  // Tapped as the build was asked for, before the request reached the service: asked again,
  // and once a minute has gone with no request, nothing was started.
  const unknown = env();
  const none = github({ builder, builderRuns: [] });
  for (const at of [NOW, NOW + 30_000]) {
    const early = await (await handle(stopping(), unknown, none.fetcher, at)).json();
    assert.deepEqual([early.stopped, early.again], [false, true]);
  }
  const nothing = await handle(stopping(), unknown, none.fetcher, NOW + 61_000);
  assert.deepEqual(await nothing.json(), { key, stopped: true });
  assert.equal(posts(none.asked).length, 0);
  const e = env();
  const begun = github({ builder, builderRuns: [] });
  assert.equal((await handle(asking(MODS), e, begun.fetcher, NOW)).status, 202);
  // Asked to stop before GitHub lists the run: nothing is stopped yet, and the app asks again.
  const early = await handle(stopping(), e, begun.fetcher, NOW + 1000);
  assert.deepEqual(await early.json(), {
    key,
    stopped: false,
    again: true,
    why: "The build is just starting.",
  });
  // Listed now: GitHub is asked to stop it.
  const line = github({ builder, builderRuns: [waiting] });
  const first = await handle(stopping(), e, line.fetcher, NOW + 3000);
  assert.deepEqual(await first.json(), { key, stopped: true });
  assert.deepEqual(paths(line).slice(-1), ["31/cancel"]);
  // Asked again while GitHub is stopping it: stopped, and GitHub is not asked twice.
  const twice = await handle(stopping(), e, line.fetcher, NOW + 10_000);
  assert.deepEqual(await twice.json(), { key, stopped: true });
  assert.equal(paths(line).filter((p) => p.endsWith("cancel")).length, 1);
  // Still going half a minute on: stopped by force.
  const slow = await handle(stopping(), e, line.fetcher, NOW + 40_000);
  assert.deepEqual(await slow.json(), { key, stopped: true });
  assert.deepEqual(paths(line).slice(-1), ["31/force-cancel"]);
  // Over, stopped: said stopped however often it is asked, and the build is as never asked for.
  const ended = { ...waiting, status: "completed", conclusion: "cancelled" };
  const after = github({ builder, builderRuns: [ended] });
  assert.deepEqual(await (await handle(stopping(), e, after.fetcher, NOW + 60_000)).json(), {
    key,
    stopped: true,
  });
  assert.equal(posts(after.asked).length, 0);
  const gone = await handle(get(`/v1/build/${key}`), e, after.fetcher, NOW + 61_000);
  assert.deepEqual(await gone.json(), { key, state: "none" });

  // One no machine took (GitHub gave it up), stopped by its player: never started again.
  const two = env();
  await handle(asking(MODS), two, begun.fetcher, NOW);
  const untaken = { ...waiting, id: 32, status: "completed", conclusion: "failure" };
  const lost = github({
    builder,
    builderRuns: [untaken],
    jobs: { 32: [{ conclusion: "cancelled", steps: [] }] },
  });
  assert.deepEqual(await (await handle(stopping(), two, lost.fetcher, NOW + 5000)).json(), {
    key,
    stopped: true,
  });
  const left = await handle(get(`/v1/build/${key}`), two, lost.fetcher, NOW + 6000);
  assert.deepEqual(await left.json(), { key, state: "none" });
  assert.equal(paths(lost).filter((p) => p.includes("rerun")).length, 0);
});

test("a build stopped and asked for again at once is a new build, not the one being stopped", async () => {
  const key = await buildKey(TAG, MODS);
  const stopping = () =>
    new Request(`https://builds.example/v1/build/${key}/cancel`, {
      method: "POST",
      body: JSON.stringify({ device: DEVICE }),
    });
  const builder = { ref: "main", tags: [TAG] };
  const old = {
    id: 40,
    display_title: `mod-build ${key}`,
    status: "in_progress",
    created_at: "2026-11-24T11:50:00Z",
  };
  const e = env();
  await handle(asking(MODS), e, github({ builder, builderRuns: [] }).fetcher, NOW - 600_000);
  const line = github({ builder, builderRuns: [old] });
  assert.deepEqual(await (await handle(stopping(), e, line.fetcher, NOW)).json(), {
    key,
    stopped: true,
  });
  // Asked for again while GitHub is still stopping it: a new build is started, not joined.
  const again = await handle(asking(MODS), e, line.fetcher, NOW + 2000);
  assert.equal(again.status, 202);
  assert.deepEqual(await again.json(), { key, state: "queued" });
  assert.equal(posts(line.asked).filter((a) => a.pathname.endsWith("/dispatches")).length, 1);
  // The stopped run ends before GitHub lists the new one: the build waits, it has not failed.
  const ended = { ...old, status: "completed", conclusion: "cancelled" };
  const between = github({ builder, builderRuns: [ended] });
  const waiting = await handle(get(`/v1/build/${key}`), e, between.fetcher, NOW + 4000);
  assert.deepEqual(await waiting.json(), { key, state: "queued" });
  // Listed: the new one is the build.
  const fresh = { ...old, id: 41, status: "queued", created_at: "2026-11-24T12:00:03Z" };
  const listed = github({ builder, builderRuns: [fresh, ended] });
  const now = await handle(get(`/v1/build/${key}`), e, listed.fetcher, NOW + 6000);
  assert.equal((await now.json()).state, "queued");
  // And it can be stopped in its turn.
  assert.deepEqual(await (await handle(stopping(), e, listed.fetcher, NOW + 8000)).json(), {
    key,
    stopped: true,
  });
  assert.ok(posts(listed.asked).at(-1).pathname.endsWith("/runs/41/cancel"));
});

test("a build GitHub had no machine for is started again in the builder too", async () => {
  const key = await buildKey(TAG, MODS);
  const { fetcher, asked } = github({
    builder: { ref: "main", tags: [TAG] },
    builderRuns: [
      {
        id: 31,
        display_title: `mod-build ${key}`,
        status: "completed",
        conclusion: "failure",
        run_attempt: 1,
        created_at: "2026-11-24T11:00:00Z",
        updated_at: "2026-11-24T11:45:00Z",
      },
    ],
    jobs: { 31: [{ name: "Build the app", conclusion: "cancelled", steps: [] }] },
  });
  const e = env();
  e.LIMITS.map.set(`w:${key}`, "b");
  const response = await handle(get(`/v1/build/${key}`), e, fetcher, NOW);
  assert.deepEqual(await response.json(), { key, state: "queued" });
  const again = posts(asked);
  assert.equal(again.length, 1);
  assert.ok(again[0].pathname.endsWith("/runs/31/rerun-failed-jobs"));
});

test("a file a pull request's run kept under a build's name is nobody's build", async () => {
  const key = await buildKey(TAG, MODS);
  const file = (id, run) => ({
    id,
    name: `mod-build-${key}`,
    expired: false,
    created_at: `2026-11-24T11:5${id}:00Z`,
    size_in_bytes: 1000 + id,
    expires_at: "2026-12-01T11:58:00Z",
    workflow_run: run,
  });
  // The newest is a fork's (its code came from another repository): the repository's own is the build.
  const mixed = github({
    artifacts: [
      file(1, { id: 70, repository_id: 5, head_repository_id: 5 }),
      file(2, { id: 71, repository_id: 5, head_repository_id: 99 }),
    ],
  });
  const ready = await handle(get(`/v1/build/${key}`), env(), mixed.fetcher, NOW);
  assert.equal((await ready.json()).size, 1001);
  const link = await handle(get(`/v1/build/${key}/ipa`), env(), mixed.fetcher, NOW);
  assert.equal(link.headers.get("location"), "https://files.example/1?sig=short");
  // Only a fork's: there is no build, and none is handed out.
  const forked = github({ artifacts: [file(2, { id: 71, repository_id: 5, head_repository_id: 99 })] });
  const none = await handle(get(`/v1/build/${key}`), env(), forked.fetcher, NOW);
  assert.deepEqual(await none.json(), { key, state: "none" });
  assert.equal((await handle(get(`/v1/build/${key}/ipa`), env(), forked.fetcher, NOW)).status, 404);
});

test("a build nobody made, a wrong address and a service not set up say so", async () => {
  const { fetcher } = github();
  const none = await handle(get(`/v1/build/${"0".repeat(24)}`), env(), fetcher, NOW);
  assert.deepEqual(await none.json(), { key: "0".repeat(24), state: "none" });
  assert.equal((await handle(get(`/v1/build/${"0".repeat(24)}/ipa`), env(), fetcher, NOW)).status, 404);
  assert.equal((await handle(get("/v1/build/not-a-key"), env(), fetcher, NOW)).status, 400);
  assert.equal((await handle(get("/v1/other"), env(), fetcher, NOW)).status, 404);
  assert.equal((await handle(get("/v1/build"), env(), fetcher, NOW)).status, 405);
  assert.equal((await handle(get("/"), env(), fetcher, NOW)).status, 200);
  // No token, no repository, no counters: nothing is started.
  assert.equal((await handle(asking(), { REPO }, fetcher, NOW)).status, 503);
  assert.equal((await handle(asking(), { GITHUB_TOKEN: "token" }, fetcher, NOW)).status, 503);
  const uncounted = await handle(asking(), { REPO, GITHUB_TOKEN: "token" }, fetcher, NOW);
  assert.equal(uncounted.status, 503);
  // A tag the repository has no workflow at.
  const missing = github({ dispatch: 422 });
  const refused = await handle(asking(), env(), missing.fetcher, NOW);
  assert.equal(refused.status, 400);
  // GitHub down: said, not hidden, as an answer the app asks again after (the release's own
  // list of older mods is the first thing read).
  const down = async () => new Response("no", { status: 500 });
  const unread = await handle(asking(), env(), down, NOW);
  assert.equal(unread.status, 503);
  assert.match((await unread.json()).error, /^GitHub did not/);
});

/// A Durable Object's store (`state.storage`) over a Map: get, put, delete, list and the alarm.
function objectStore() {
  const map = new Map();
  let alarm = null;
  return {
    map,
    async get(key) {
      return map.get(key);
    },
    async put(key, value) {
      map.set(key, structuredClone(value));
    },
    async delete(keys) {
      // As Cloudflare's: at most 128 keys a call.
      assert.ok(keys.length <= 128);
      let n = 0;
      for (const key of keys) n += map.delete(key) ? 1 : 0;
      return n;
    },
    async list(options = {}) {
      const all = [...map.entries()].sort(([a], [b]) => (a < b ? -1 : 1));
      return new Map(options.limit ? all.slice(0, options.limit) : all);
    },
    async getAlarm() {
      return alarm;
    },
    async setAlarm(at) {
      alarm = at;
    },
    alarmAt: () => alarm,
  };
}

/// `Ledger`'s namespace: one object a name, each with its own store, reached by `fetch`.
function ledgers() {
  const objects = new Map();
  return {
    objects,
    idFromName: (name) => `id:${name}`,
    get(id) {
      if (!objects.has(id)) objects.set(id, { store: null, ledger: null });
      const one = objects.get(id);
      if (!one.ledger) {
        one.store = objectStore();
        one.ledger = new Ledger({ storage: one.store });
      }
      return { fetch: (url, init) => one.ledger.fetch(new Request(url, init)) };
    },
  };
}

/// A KV namespace whose day of writes is used up, as the free plan's after 1,000 (issue 29).
function spent() {
  const kv = store();
  kv.put = async () => {
    throw new Error("KV put() limit exceeded for the day.");
  };
  return kv;
}

test("with KV's writes used up for the day a build still starts: the records are the Durable Object's", async () => {
  const { fetcher, asked } = github();
  const e = env({ LIMITS: spent(), LEDGER: ledgers() });
  const response = await handle(asking(), e, fetcher, NOW);
  assert.equal(response.status, 202);
  const { key, state } = await response.json();
  assert.equal(state, "queued");
  // Everything the build needs remembered is in the one object the Worker names.
  assert.deepEqual([...e.LEDGER.objects.keys()], ["id:records"]);
  const kept = records(e, NOW);
  assert.equal(await kept.get(`d:2026-11-24:${DEVICE}`), "1");
  assert.equal(await kept.get("g:2026-11-24"), "1");
  assert.equal(await kept.get(`k:${key}`), String(NOW));
  assert.equal(await kept.get(`w:${key}`), "o");
  assert.equal(await kept.get(`o:${key}`), DEVICE);
  assert.equal(await kept.get(`s:${key}`), "0");
  assert.equal(await kept.get(`c:${key}`), "0");
  assert.equal(e.LIMITS.map.size, 0, "nothing written to KV");
  // Asked again a moment later: the same build, not a second one, counted once.
  const again = await handle(asking(), e, fetcher, NOW + 5000);
  assert.deepEqual(await again.json(), { key, state: "queued" });
  assert.equal(asked.filter((a) => a.method === "POST").length, 1);
  assert.equal(await records(e, NOW + 5000).get(`d:2026-11-24:${DEVICE}`), "1");
  // Its state reads from the same records.
  const read = await handle(get(`/v1/build/${key}`), e, fetcher, NOW + 6000);
  assert.deepEqual(await read.json(), { key, state: "queued" });
  // And the device's day still has its limit, kept by the object.
  for (let i = 1; i < 6; i += 1) {
    const other = await handle(asking([`waymap@1.2.${i}`]), e, fetcher, NOW + 10_000 * i);
    assert.equal(other.status, 202, `build ${i + 1}`);
  }
  const seventh = await handle(asking(["waymap@1.3.0"]), e, fetcher, NOW + 70_000);
  assert.equal(seventh.status, 429);
});

test("a record lapses with its lifetime, and the object clears lapsed ones once a day", async () => {
  const storage = objectStore();
  const ledger = new Ledger({ storage });
  const ask = (body) =>
    ledger.fetch(new Request("https://ledger/", { method: "POST", body: JSON.stringify(body) }));
  assert.equal((await ask({ op: "put", key: "k:a", value: "1", ttl: 180, now: NOW })).status, 200);
  assert.equal((await ask({ op: "put", key: "keep", value: "x", ttl: null, now: NOW })).status, 200);
  const value = async (key, now) => (await (await ask({ op: "get", key, now })).json()).value;
  assert.equal(await value("k:a", NOW + 179_000), "1");
  assert.equal(await value("k:a", NOW + 180_000), null);
  assert.equal(await value("nothing", NOW), null);
  assert.equal(await value("keep", NOW + 400 * 24 * 3600 * 1000), "x");
  // Put again, the lifetime starts again.
  await ask({ op: "put", key: "k:a", value: "2", ttl: 180, now: NOW + 200_000 });
  assert.equal(await value("k:a", NOW + 300_000), "2");
  // A sweep is set for a day after the first record, and clears what has lapsed by then.
  assert.equal(storage.alarmAt(), NOW + 24 * 3600 * 1000);
  for (let i = 0; i < 300; i += 1) {
    await ask({ op: "put", key: `d:${i}`, value: "1", ttl: 60, now: NOW });
  }
  await ledger.alarm();
  assert.deepEqual([...storage.map.keys()], ["keep"]);
  assert.ok(storage.alarmAt() > Date.now(), "comes again while records are kept");
  // Nothing it doesn't know is done.
  assert.equal((await ask({ op: "drop", key: "keep" })).status, 400);
  assert.equal(
    (await ledger.fetch(new Request("https://ledger/", { method: "POST", body: "{" }))).status,
    400,
  );
});

test("what KV holds from before the move is read until it has lapsed, the object's first", async () => {
  const key = await buildKey(TAG, MODS);
  const kv = store();
  kv.map.set(`o:${key}`, DEVICE);
  kv.map.set(`w:${key}`, "b");
  const e = env({ LIMITS: kv, LEDGER: ledgers() });
  assert.equal(await records(e, NOW).get(`o:${key}`), DEVICE);
  // Written now, the object's own is read.
  await records(e, NOW).put(`w:${key}`, "o", { expirationTtl: 60 });
  assert.equal(await records(e, NOW).get(`w:${key}`), "o");
  // Once KV's last records have lapsed it is not asked.
  const later = Date.parse("2026-12-05T00:00:00Z");
  assert.equal(await records(e, later).get(`o:${key}`), null);
  // A KV that can't be read is no record.
  const broken = store();
  broken.get = async () => {
    throw new Error("KV get() limit exceeded for the day.");
  };
  assert.equal(await records(env({ LIMITS: broken, LEDGER: ledgers() }), NOW).get("x"), null);
  // Without the object the Worker keeps its records in KV, as before.
  const plain = env();
  assert.equal(records(plain, NOW), plain.LIMITS);
  assert.equal(records({ REPO }, NOW), null);
});

test("a player who waits for another's build is noted once, however often the app asks", async () => {
  const key = await buildKey(TAG, MODS);
  const OTHER = "fedcba9876543210fedcba9876543210";
  const e = env();
  const fresh = github();
  assert.equal((await handle(asking(MODS), e, fresh.fetcher, NOW)).status, 202);
  const waiting = {
    id: 31,
    display_title: `mod-build ${key}`,
    status: "queued",
    created_at: "2026-11-24T12:00:01Z",
  };
  const line = github({ runs: [waiting] });
  let writes = 0;
  const put = e.LIMITS.put.bind(e.LIMITS);
  e.LIMITS.put = async (...args) => {
    writes += 1;
    return put(...args);
  };
  for (let i = 0; i < 5; i += 1) {
    const joined = await handle(asking(MODS, { device: OTHER }), e, line.fetcher, NOW + 1000 * i);
    assert.equal((await joined.json()).state, "queued");
  }
  assert.equal(e.LIMITS.map.get(`s:${key}`), "1");
  assert.equal(writes, 1);
});

test("a build GitHub's event filter does not list yet is found: not said to wait, not started again", async () => {
  const key = await buildKey(TAG, MODS);
  // Being made, but not yet in GitHub's filtered list; and a run of another kind with its name.
  const making = {
    id: 51,
    display_title: `mod-build ${key}`,
    event: "workflow_dispatch",
    status: "in_progress",
    run_started_at: "2026-11-24T12:01:00Z",
    created_at: "2026-11-24T12:00:30Z",
    listedByEvent: false,
  };
  const other = { ...making, id: 52, event: "push", status: "queued", listedByEvent: true };
  const g = github({ builder: { ref: "main", tags: [TAG] }, builderRuns: [other, making] });
  const e = env();
  e.LIMITS.map.set(`w:${key}`, "b");
  const read = await handle(get(`/v1/build/${key}`), e, g.fetcher, NOW + 600_000);
  assert.deepEqual(await read.json(), { key, state: "building", since: "2026-11-24T12:01:00Z" });
  // Asked for again (the app, or another player): found, joined, not started a second time.
  const again = await handle(asking(MODS), e, g.fetcher, NOW + 600_000);
  assert.equal((await again.json()).state, "building");
  assert.equal(posts(g.asked).filter((a) => a.pathname.endsWith("/dispatches")).length, 0);
  // Asked without GitHub's filter.
  for (const a of g.asked.filter((a) => a.pathname.endsWith("/runs"))) {
    assert.equal(new URL(`https://x${a.pathname}`).searchParams.get("event"), null);
  }
});
