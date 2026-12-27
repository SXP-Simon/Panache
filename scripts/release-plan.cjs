"use strict";

const fs = require("node:fs");
const { execFileSync, spawnSync } = require("node:child_process");
const { MANIFEST, REQUIRED_WORKFLOWS, approvedRun, packageName, releaseVersion, sourceSha, validateManifest, waitForWorkflow } = require("./flutter-release.cjs");
const { releaseNotes } = require("./prepare-release.cjs");

// The published manifest retains its original build SHA across the main history rewrite.
const published118 = "9f12198f601b4e2a698d877861c6bc1cfdbddc01";
const rebased118 = "5e8623b0a1640374a35183e23d44d5775faa59cf";

function readReleaseCommit(sha, tag) {
  const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trimEnd();
  const changed = git("diff", "--name-only", sha + "^", sha).split("\n").sort();
  if (git("show", "-s", "--format=%s", sha) !== "chore(release): " + tag ||
      git("show", sha + ":VERSION") !== tag.slice(1) ||
      changed.join("\n") !== "CHANGELOG.md\nVERSION") {
    throw new Error("Expected a matching version commit updating VERSION and CHANGELOG.md.");
  }
  return releaseNotes(git("show", sha + ":CHANGELOG.md"), tag);
}

async function planRelease({ repository, sha, tag, signing }, io) {
  sourceSha(sha);
  const version = releaseVersion(tag);
  if (!await io.isAncestor(sha, "refs/remotes/origin/main")) {
    throw new Error("The tagged commit must be on main.");
  }
  const previous = await io.latest();
  const pin = previous.assets.find((asset) => asset.name === MANIFEST);
  if (!pin) throw new Error("The latest stable release has no Flutter source manifest.");
  const baseline = validateManifest(await io.manifest(pin.id), repository, previous.tag_name);
  if (sha === baseline.flutter_sha) {
    throw new Error("This Flutter commit was already released.");
  }
  let previousSource = baseline.flutter_sha;
  if (baseline.release_tag === "v1.18.0" && previousSource === published118) {
    if (io.tree(published118) !== io.tree(rebased118)) throw new Error("Rebased v1.18.0 source tree mismatch.");
    previousSource = rebased118;
  }
  if (!await io.isAncestor(previousSource, sha)) throw new Error("The tag must descend from the previous release.");
  if (version.build_number <= baseline.build_number) throw new Error("Release versions must increase.");

  const notes = io.notes(sha, tag);
  const qualityRuns = {};
  for (const workflow of REQUIRED_WORKFLOWS) {
    qualityRuns[workflow] = approvedRun(await io.runs(workflow, sha), sha, repository);
  }
  return {
    manifest: {
      schema_version: 1,
      repository,
      product_name: "Panache",
      release_tag: tag,
      ...version,
      flutter_sha: sha,
      quality_runs: qualityRuns,
      android_initial_status: signing ? "release-signing-configured" : "skipped-missing-release-signing-secrets",
      android_policy: "Release-signed APKs only.",
      ios_policy: "Unsigned arm64 device IPA. Sign with your own certificate and provisioning profile before installation.",
    },
    notes,
  };
}

function formatReleaseNotes(manifest, notes) {
  const devices = [
    ["Windows 电脑（Intel 或 AMD，64 位）", "windows-x64"],
    ["Mac（Apple M 系列芯片）", "macos-arm64"],
    ["Linux 电脑（Intel 或 AMD，64 位）", "linux-x64"],
    ["iPhone、iPad（系统 15 及以上，未签名 IPA）", "ios-unsigned"],
  ];
  const android = manifest.android_initial_status === "release-signing-configured";
  if (android) {
    devices.push(
      ["大多数安卓手机和平板", "android-arm64-v8a"],
      ["x86_64 安卓设备或模拟器", "android-x86_64"],
    );
  }
  const base = `https://github.com/${manifest.repository}/releases/download/${manifest.release_tag}`;
  const docs = `https://github.com/${manifest.repository}/blob/${manifest.release_tag}/docs`;
  const rows = devices.map(([device, platform]) => {
    const url = `${base}/${packageName(manifest, platform)}`;
    return `| ${device} | [下载](${url}) | [备用下载](https://gh-proxy.com/${url}) |`;
  });
  return [
    // Older clients stop reading update bullets at headings starting with 下载 or 安装.
    "## 按设备下载安装", "",
    "| 你的设备 | GitHub | 国内备用下载 |",
    "| --- | --- | --- |",
    ...rows, "",
    "**Windows、Mac 和 Linux** 请完整解压后再启动 Panache。",
    ...(android ? [
      "",
      "**安卓** 手动安装请下载表中的 `.apk`。同名的 `.apk.gz` 供应用内更新使用，无需手动下载或解压。",
    ] : []),
    "",
    "**iPhone 和 iPad** 下载未签名的 `.ipa`，用自己的 Apple 账户签名才能安装。" +
      "使用 AltStore Classic 时，点 **My Apps → +** 选择 IPA。免费账户每 7 天需续签一次，到期前连接 AltServer 并点 **Refresh All**。" +
      `升级前请备份草稿，用原账户覆盖安装。查看[安装、续签与升级指南](${docs}/ios.zh-CN.md) · [iOS installation guide in English](${docs}/ios.md)。`,
    "",
    "**Arch Linux x86_64** 用户也可通过 AUR 安装和更新社区维护的 [`panache-app`](https://aur.archlinux.org/packages/panache-app)。使用 yay 时运行 `yay -S panache-app`，再从应用菜单启动 Panache。",
    "", "## 更新内容", "", notes, "",
  ].join("\n");
}

function github(repository) {
  if (!/^[\w.-]+\/[\w.-]+$/u.test(repository ?? "")) throw new Error("Explicit GitHub repository is required.");
  const api = (route, ...args) => JSON.parse(execFileSync(
    "gh", ["api", "repos/" + repository + "/" + route, ...args], { encoding: "utf8" },
  ));
  const deadline = Date.now() + 30 * 60 * 1000;
  return {
    latest: () => api("releases/latest"),
    tree: (commit) => execFileSync("git", ["rev-parse", "--verify", commit + "^{tree}"], { encoding: "utf8" }).trim(),
    isAncestor: (base, head) => spawnSync("git", ["merge-base", "--is-ancestor", base, head]).status === 0,
    notes: readReleaseCommit,
    manifest: (id) => {
      if (!Number.isSafeInteger(id) || id < 1) throw new Error("Invalid manifest asset ID.");
      return api("releases/assets/" + id, "-H", "Accept: application/octet-stream");
    },
    runs: (workflow, sha) => waitForWorkflow({
      workflow, sha, repository, deadline,
      fetchRuns: () => api("actions/workflows/" + workflow + "/runs?head_sha=" + sha + "&per_page=100").workflow_runs,
      onWait: ({ status }) => console.log("Waiting for " + workflow + " at " + sha + ": " + status),
    }),
  };
}

async function main() {
  const repository = process.env.GITHUB_REPOSITORY;
  const signing = process.env.ANDROID_SIGNING_READY === "true";
  const plan = await planRelease({
    repository, sha: execFileSync("git", ["rev-parse", "HEAD^{commit}"], { encoding: "utf8" }).trim(),
    tag: process.env.RELEASE_TAG, signing,
  }, github(repository));
  const manifest = plan.manifest;
  fs.mkdirSync("release-plan", { recursive: true });
  fs.writeFileSync("release-plan/" + MANIFEST, JSON.stringify(manifest, null, 2) + "\n");
  fs.writeFileSync("release-plan/notes.md", formatReleaseNotes(manifest, plan.notes));
  fs.appendFileSync(process.env.GITHUB_OUTPUT, [
    "tag=" + manifest.release_tag,
    "version=" + manifest.version,
    "build_number=" + manifest.build_number,
    "flutter_sha=" + manifest.flutter_sha,
    "android=" + signing,
    "",
  ].join("\n"));
}

module.exports = { planRelease, formatReleaseNotes, readReleaseCommit };
if (require.main === module) main().catch((error) => { console.error(error.message); process.exitCode = 1; });
