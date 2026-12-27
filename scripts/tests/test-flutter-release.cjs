"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFileSync, spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const { gzipSync, gunzipSync } = require("node:zlib");
const { test } = require("node:test");
const { formatReleaseNotes, planRelease } = require("../release-plan.cjs");
const { REQUIRED_WORKFLOWS, androidVersionCode, verifyAndroidPackage, packageName, stagePackage, verifyPackages } = require("../flutter-release.cjs");

const sha256 = (data) => createHash("sha256").update(data).digest("hex");
const repository = "SXP-Simon/Panache";
const oldSha = "a".repeat(40);
const sha = "b".repeat(40);
const stableTag = "v1.15.0";
const input = { repository, sha, signing: true, tag: "v1.16.0" };

function run(overrides = {}) {
  return {
    id: 2,
    head_sha: sha,
    head_branch: "main",
    event: "push",
    status: "completed",
    conclusion: "success",
    head_repository: { full_name: repository },
    ...overrides,
  };
}

function fixture() {
  return {
    isAncestor: () => true,
    latest: () => ({ tag_name: stableTag, assets: [{ id: 1, name: "Flutter-source.json" }] }),
    manifest: () => ({
      schema_version: 1,
      repository,
      release_tag: stableTag,
      product_name: "Panache",
      version: "1.15.0",
      build_number: 1_015_000,
      flutter_sha: oldSha,
      quality_runs: Object.fromEntries(REQUIRED_WORKFLOWS.map((name) => [name, { id: 1, head_sha: oldSha }])),
    }),
    notes: (target, tag) => {
      assert.equal(target, sha);
      return "Release notes for " + tag;
    },
    runs: (workflow, target) => {
      assert.ok(REQUIRED_WORKFLOWS.includes(workflow));
      assert.equal(target, sha);
      return [run()];
    },
  };
}

test("a release requires an explicitly supplied stable version", async () => {
  for (const tag of [undefined, "", "v1.16.0-beta.1"]) {
    await assert.rejects(planRelease({ ...input, tag }, fixture()), /stable semantic release tag/);
  }
});

test("a release pins exact successful main checks and preserves Android upgrade codes", async () => {
  const { manifest } = await planRelease(input, fixture());
  assert.equal(manifest.release_tag, "v1.16.0");
  assert.equal(manifest.flutter_sha, sha);
  assert.deepEqual(Object.keys(manifest.quality_runs), REQUIRED_WORKFLOWS);
  assert.equal(manifest.android_initial_status, "release-signing-configured");
  const versionCode = androidVersionCode(manifest.build_number, "android-arm64-v8a");
  assert.equal(verifyAndroidPackage(
    "package: name='io.github.sxpsimon.handwriting' versionCode='" + versionCode + "' versionName='1.16.0'",
    "android-arm64-v8a",
    manifest,
  ), versionCode);
});

test("release notes link each package directly and omit Android when unsigned", async () => {
  const common = ["windows-x64.zip", "macos-arm64.zip", "linux-x64.tar.gz", "ios-unsigned.ipa"];
  const mobile = ["android-arm64-v8a.apk", "android-x86_64.apk"];
  for (const signing of [true, false]) {
    const { manifest, notes } = await planRelease({ ...input, signing }, fixture());
    const body = formatReleaseNotes(manifest, notes);
    const suffixes = signing ? [...common, ...mobile] : common;
    const urls = suffixes.map((suffix) =>
      `https://github.com/SXP-Simon/Panache/releases/download/v1.16.0/Flutter-Panache-1.16.0-${suffix}`);
    assert.deepEqual([...body.matchAll(/\[下载\]\(([^)]+)\)/gu)].map((match) => match[1]), urls);
    assert.deepEqual([...body.matchAll(/\[备用下载\]\(([^)]+)\)/gu)].map((match) => match[1]),
      urls.map((url) => `https://gh-proxy.com/${url}`));
    assert.ok(body.startsWith("## 按设备下载安装\n"));
    const install = body.split("## 更新内容")[0];
    assert.ok(install.includes("[`panache-app`](https://aur.archlinux.org/packages/panache-app)"));
    assert.ok(install.includes("yay -S panache-app"));
    assert.ok(body.includes("| 你的设备 | GitHub | 国内备用下载 |"));
    assert.ok(body.endsWith("\n## 更新内容\n\n" + notes + "\n"));
    assert.doesNotMatch(body, /Flutter \/ Rust|Windows x64 ·|Source:/u);
    assert.ok(install.includes("未签名") && install.includes("Apple 账户签名才能安装"));
    assert.ok(install.includes("AltStore Classic") && install.includes("My Apps → +"));
    assert.ok(install.includes("7 天") && install.includes("Refresh All"));
    assert.ok(install.includes("备份草稿") && install.includes("覆盖安装"));
    const docs = `https://github.com/${repository}/blob/${manifest.release_tag}/docs`;
    assert.ok(install.includes(`[安装、续签与升级指南](${docs}/ios.zh-CN.md)`));
    assert.ok(install.includes(`[iOS installation guide in English](${docs}/ios.md)`));
    // Older clients show the first five bullets as the update summary.
    assert.doesNotMatch(install, /^\s*[-*+]\s+/mu);
    assert.equal(install.includes(".apk.gz"), signing);
    assert.equal(install.includes("手动安装请下载表中的"), signing);
  }
});

async function stagedRelease(t, android) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "panache-artifacts-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const { manifest } = await planRelease({ ...input, signing: android }, fixture());
  const output = path.join(root, "out");
  const platforms = ["windows-x64", "linux-x64", "macos-arm64", "ios-unsigned"];
  if (android) platforms.push("android-arm64-v8a", "android-x86_64");
  for (const platform of platforms) {
    const file = path.join(root, packageName(manifest, platform));
    fs.writeFileSync(file, platform.repeat(1024));
    stagePackage(file, output, platform, manifest);
  }
  return { output, manifest };
}

test("the IPA is required even without Android signing and extra files cannot ship", async (t) => {
  const { output, manifest } = await stagedRelease(t, false);
  const verify = () => verifyPackages(output, manifest, false);
  assert.equal(verify().length, 8);
  const ipa = path.join(output, "Flutter-Panache-1.16.0-ios-unsigned.ipa");
  const stray = ipa + ".symbols";
  fs.writeFileSync(stray, "debug");
  assert.throws(verify, /complete expected/);
  fs.unlinkSync(stray);
  fs.unlinkSync(ipa);
  fs.unlinkSync(ipa + ".json");
  assert.throws(verify, /complete expected/);
});

test("each signed APK has an independently verified gzip transfer and a legacy-compatible manifest", async (t) => {
  const { output, manifest } = await stagedRelease(t, true);
  const listed = verifyPackages(output, manifest, true);
  assert.equal(listed.length, 14);
  assert.deepEqual(listed.sort(), fs.readdirSync(output).sort());
  for (const abi of ["arm64-v8a", "x86_64"]) {
    const name = `Flutter-Panache-1.16.0-android-${abi}.apk`;
    const apk = path.join(output, name);
    const info = JSON.parse(fs.readFileSync(apk + ".json", "utf8"));
    const compressed = fs.readFileSync(apk + ".gz");
    const original = fs.readFileSync(apk);
    assert.equal(info.schema_version, 1);
    assert.equal(info.file, name);
    assert.equal(info.sha256, sha256(original));
    assert.deepEqual(info.gzip, { file: name + ".gz", size: compressed.length, sha256: sha256(compressed) });
    assert.deepEqual(gunzipSync(compressed), original);
    assert.equal(compressed.readUInt32LE(4), 0); // No release timestamp in the gzip header.
  }
  assert.throws(() => verifyPackages(output, manifest, false), /complete expected/);
});

test("reject inconsistent metadata, a swapped gzip payload, or a missing transfer", async (t) => {
  const { output, manifest } = await stagedRelease(t, true);
  const verify = () => verifyPackages(output, manifest, true);
  const apk = path.join(output, packageName(manifest, "android-arm64-v8a"));
  const info = JSON.parse(fs.readFileSync(apk + ".json", "utf8"));
  const write = (gzip) => fs.writeFileSync(apk + ".json", JSON.stringify({ ...info, gzip }));
  for (const bad of [undefined, { file: "../other.apk.gz" }, { size: 42 }, { sha256: "0".repeat(64) }]) {
    write(bad && { ...info.gzip, ...bad });
    assert.throws(verify, /Gzip transfer file/);
  }
  const other = gzipSync("not the signed application");
  fs.writeFileSync(apk + ".gz", other);
  write({ ...info.gzip, size: other.length, sha256: sha256(other) });
  assert.throws(verify, /restore the signed APK/);
  fs.unlinkSync(apk + ".gz");
  assert.throws(verify, /ENOENT/);
});

test("missing, fork, old branch, PR, wrong SHA and unsuccessful checks cannot publish", async () => {
  for (const runs of [
    [],
    [run({ event: "pull_request" })],
    [run({ head_sha: oldSha })],
    [run({ head_branch: "flutter" })],
    [run({ head_repository: { full_name: "other/Panache" } })],
    [run(), run({ id: 3, conclusion: "failure" })],
  ]) {
    await assert.rejects(planRelease(input, { ...fixture(), runs: () => runs }), /required trusted workflow/);
  }
});

test("tag releases require main history, previous release ancestry, and an increasing version", async () => {
  const io = fixture();
  await assert.rejects(planRelease(input, { ...io, isAncestor: () => false }), /must be on main/);
  await assert.rejects(planRelease(input, { ...io, isAncestor: (base) => base !== oldSha }), /previous release/);
  await assert.rejects(planRelease({ ...input, sha: oldSha }, io), /already released/);
  await assert.rejects(planRelease({ ...input, tag: stableTag }, io), /must increase/);
  const { manifest } = await planRelease({ ...input, signing: false, tag: "v1.15.1" }, io);
  assert.equal(manifest.release_tag, "v1.15.1");
  assert.equal(manifest.android_initial_status, "skipped-missing-release-signing-secrets");
});

test("the first release after the history rewrite requires the exact v1.18.0 trees and ancestry", async () => {
  const published = "9f12198f601b4e2a698d877861c6bc1cfdbddc01";
  const rebased = "5e8623b0a1640374a35183e23d44d5775faa59cf";
  const io = fixture();
  const baseline = {
    ...io.manifest(), release_tag: "v1.18.0", version: "1.18.0", build_number: 1_018_000,
    flutter_sha: published,
    quality_runs: Object.fromEntries(REQUIRED_WORKFLOWS.map((name) => [name, { id: 1, head_sha: published }])),
  };
  const next = { ...input, tag: "v1.18.1" };
  const migrated = {
    ...io,
    latest: () => ({ ...io.latest(), tag_name: baseline.release_tag }),
    manifest: () => baseline,
    tree: (commit) => {
      assert.ok([published, rebased].includes(commit));
      return "d579adae385abc7c637f26a4d6cbaa61f0b6e3b8";
    },
    isAncestor: (base, head) => (base === sha && head === "refs/remotes/origin/main") ||
      (base === rebased && head === sha),
  };
  assert.equal((await planRelease(next, migrated)).manifest.flutter_sha, sha);
  await assert.rejects(planRelease(next, { ...migrated, tree: (commit) => commit }), /tree mismatch/);
  await assert.rejects(planRelease(next, { ...migrated, isAncestor: (base) => base === sha }), /previous release/);
});

test("prepare a dedicated version commit and verify the tagged source after main advances", (t) => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "panache-version-test-"));
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }));
  const options = { cwd, encoding: "utf8" };
  const git = (...args) => execFileSync("git", args, options).trim();
  const write = (name, value) => fs.writeFileSync(path.join(cwd, name), value);
  const prepare = require.resolve("../prepare-release.cjs");
  const plan = require.resolve("../release-plan.cjs");
  const verify = (ref, tag) => spawnSync(process.execPath, [
    "-e", "console.log(require(process.argv[1]).readReleaseCommit(process.argv[2], process.argv[3]))",
    plan, ref, tag,
  ], options);
  git("init", "-q", "-b", "main");
  git("config", "user.name", "Release test");
  git("config", "user.email", "release@example.invalid");
  git("config", "commit.gpgsign", "false");
  git("config", "tag.gpgsign", "false");
  git("config", "core.hooksPath", ".unused-hooks");
  write("VERSION", "1.18.0\n");
  write("CHANGELOG.md", "## 未发布\n\n- Fix mobile layout.\n\n## v1.18.0 (2026-11-21)\n\n- Earlier change.\n");
  git("add", "VERSION", "CHANGELOG.md");
  git("commit", "-qm", "Initial version");
  write("another-file", "Independent change");
  git("add", "another-file");
  execFileSync(process.execPath, [prepare, "v1.18.1"], options);
  assert.equal(git("log", "-1", "--format=%s"), "chore(release): v1.18.1");
  assert.equal(git("show", "HEAD:VERSION"), "1.18.1");
  assert.equal(git("diff", "--cached", "--name-only"), "another-file");
  git("tag", "-a", "v1.18.1", "-m", "Panache v1.18.1");
  git("commit", "-qm", "Unrelated follow-up");
  const published = verify("v1.18.1^{commit}", "v1.18.1");
  assert.equal(published.status, 0, published.stderr);
  assert.equal(published.stdout.trim(), "- Fix mobile layout.");
  assert.notEqual(verify("HEAD", "v1.18.1").status, 0);
  assert.notEqual(verify("v1.18.1^{commit}", "v1.18.2").status, 0);
  assert.notEqual(spawnSync(process.execPath, [prepare, "v1.18.2"], options).status, 0);
  assert.equal(git("status", "--porcelain"), "");
});
