import { afterEach, beforeEach, expect, test } from "bun:test";
import { execFileSync } from "node:child_process";
import { cp, mkdtemp, mkdir, readFile, readdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { pathToFileURL } from "node:url";
import { join, resolve } from "node:path";
import { createHash } from "node:crypto";
import { installBundle } from "./install-bundle";

let temporary: string, repo: string, destination: string, first: string;
const source = resolve(import.meta.dir, "..");
function git(...args: string[]) {
  return execFileSync("git", ["-C", repo, ...args], { encoding: "utf8", env: {
    ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1",
    GIT_AUTHOR_NAME: "Fixture", GIT_AUTHOR_EMAIL: "fixture@example.invalid",
    GIT_COMMITTER_NAME: "Fixture", GIT_COMMITTER_EMAIL: "fixture@example.invalid",
  }}).trim();
}
function commit() {
  git("add", ".");
  git("-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-qm", "Fixture");
  return git("rev-parse", "HEAD");
}
beforeEach(async () => {
  temporary = await mkdtemp(join(tmpdir(), "undercar-installer-test-"));
  repo = join(temporary, "source repo"); destination = join(temporary, "shared releases");
  await mkdir(repo);
  git("init", "-q");
  for (const name of ["guidance", "skills", "vendor/ponytail"]) {
    await mkdir(resolve(repo, name, ".."), { recursive: true });
    await cp(join(source, name), join(repo, name), { recursive: true });
  }
  await writeFile(join(repo, "README.md"), "Repository-specific text, not shared guidance\n");
  first = commit();
});
afterEach(async () => { await rm(temporary, { recursive: true, force: true }); });

test("installs committed bytes, preserves relative links and notices, and verifies repeat installs", async () => {
  const committed = await readFile(join(repo, "guidance/contract.md"));
  await writeFile(join(repo, "guidance/contract.md"), "uncommitted changes");
  const result = await installBundle(repo, first, destination);
  expect(result.status).toBe("installed");
  expect(await readFile(join(result.path, "guidance/contract.md"))).toEqual(committed);
  const manifestBytes = await readFile(join(result.path, "bundle.json"));
  const manifest = JSON.parse(manifestBytes.toString());
  expect(manifest.revision).toBe(first);
  expect(result.hash).toBe(createHash("sha256").update(manifestBytes).digest("hex"));
  for (const [name, hash] of Object.entries(manifest.files)) {
    expect(createHash("sha256").update(await readFile(join(result.path, name))).digest("hex")).toBe(hash);
    if (name.endsWith(".md")) {
      const text = await readFile(join(result.path, name), "utf8");
      for (const [, target] of text.matchAll(/\]\(([^)]+)\)/g)) {
        if (/^[a-z]+:|^#/.test(target)) continue;
        expect(await Bun.file(resolve(result.path, name, "..", target.split("#")[0])).exists()).toBe(true);
      }
    }
  }
  expect(await Bun.file(join(result.path, "vendor/ponytail/LICENSE")).exists()).toBe(true);
  expect(await Bun.file(join(result.path, "README.md")).exists()).toBe(false);
  expect((await installBundle(repo, first, destination)).status).toBe("verified");
  expect(await readdir(destination)).toEqual([first]);
});

test("a new pin preserves the previous release and can return to it", async () => {
  const old = await installBundle(repo, first, destination);
  const previousBytes = await readFile(join(old.path, "guidance/contract.md"));
  await writeFile(join(repo, "guidance/contract.md"), "New release\n");
  const second = commit();
  const next = await installBundle(repo, second, destination);
  expect(await readdir(destination)).toHaveLength(2);
  expect(await readFile(join(old.path, "guidance/contract.md"))).toEqual(previousBytes);
  expect(await readFile(join(next.path, "guidance/contract.md"), "utf8")).toBe("New release\n");
  const rollback = await installBundle(repo, first, destination);
  expect(rollback.status).toBe("verified"); expect(rollback.hash).toBe(old.hash);
});

test("modified installed files are rejected and never overwritten", async () => {
  const result = await installBundle(repo, first, destination);
  const file = join(result.path, "guidance/contract.md");
  await writeFile(file, "local edit");
  await expect(installBundle(repo, first, destination)).rejects.toThrow("refusing to overwrite");
  expect(await readFile(file, "utf8")).toBe("local edit");
  expect(await readdir(destination)).toEqual([first]);
});

test("extra and missing files are rejected", async () => {
  const result = await installBundle(repo, first, destination);
  const extra = join(result.path, "extra.md"); await writeFile(extra, "keep me");
  await expect(installBundle(repo, first, destination)).rejects.toThrow("inventory");
  expect(await readFile(extra, "utf8")).toBe("keep me");
  await rm(extra); await rm(join(result.path, "guidance/router.md"));
  await expect(installBundle(repo, first, destination)).rejects.toThrow("inventory");
});

test("rejects manifest changes, empty additions and a symlinked release", async () => {
  const result = await installBundle(repo, first, destination);
  const empty = join(result.path, "unowned"); await mkdir(empty);
  await expect(installBundle(repo, first, destination)).rejects.toThrow("Unexpected empty");
  await rm(empty, { recursive: true });
  await writeFile(join(result.path, "bundle.json"), "{}\n");
  await expect(installBundle(repo, first, destination)).rejects.toThrow("bundle.json");
  await rm(result.path, { recursive: true });
  await symlink(repo, result.path);
  await expect(installBundle(repo, first, destination)).rejects.toThrow("real directory");
  expect(await readFile(join(repo, "README.md"), "utf8")).toContain("Repository-specific");
});

test("rejects moving refs, absent commits and incomplete bundles before creating a destination", async () => {
  await expect(installBundle(repo, "HEAD", destination)).rejects.toThrow("full 40-character");
  await expect(installBundle(repo, "0".repeat(40), destination)).rejects.toThrow();
  await rm(join(repo, "guidance/router.md")); const incomplete = commit();
  await expect(installBundle(repo, incomplete, destination)).rejects.toThrow("Missing required");
  expect(await Bun.file(join(destination, first, "bundle.json")).exists()).toBe(false);
  expect(await readdir(temporary)).toEqual(["source repo"]);
});

test("rejects symlinks in source and installed releases", async () => {
  await symlink("../README.md", join(repo, "guidance/link.md"));
  const linked = commit();
  await expect(installBundle(repo, linked, destination)).rejects.toThrow("unsupported Git entry");
  const result = await installBundle(repo, first, destination);
  await symlink(join(repo, "README.md"), join(result.path, "guidance/link.md"));
  await expect(installBundle(repo, first, destination)).rejects.toThrow("Unsupported installed entry");
  expect(await readFile(join(repo, "README.md"), "utf8")).toContain("Repository-specific");
});

test("refuses a source-checkout destination and preserves an existing install lock", async () => {
  await expect(installBundle(repo, first, join(repo, "releases"))).rejects.toThrow("outside the source checkout");
  const lock = join(destination, `.${first}.lock`); await mkdir(lock, { recursive: true });
  await writeFile(join(lock, "owner"), "another installer");
  await expect(installBundle(repo, first, destination)).rejects.toThrow();
  expect(await readFile(join(lock, "owner"), "utf8")).toBe("another installer");
  expect(await readdir(destination)).toEqual([`.${first}.lock`]);
});

test("replacement refs do not change the installed pin or its verification", async () => {
  const original = await readFile(join(repo, "guidance/contract.md"));
  const installed = await installBundle(repo, first, destination);
  await writeFile(join(repo, "guidance/contract.md"), "Different release\n");
  const second = commit();
  git("replace", first, second);
  const verified = await installBundle(repo, first, destination);
  expect(verified.status).toBe("verified");
  expect(verified.hash).toBe(installed.hash);
  const fresh = await installBundle(repo, first, join(temporary, "fresh releases"));
  expect(fresh.hash).toBe(installed.hash);
  expect(await readFile(join(fresh.path, "guidance/contract.md"))).toEqual(original);
});

test("missing partial-clone blobs fail without invoking a fetch or publishing a release", async () => {
  const blob = git("rev-parse", `${first}:guidance/contract.md`);
  git("config", "uploadpack.allowFilter", "true");
  const partial = join(temporary, "partial");
  execFileSync("git", ["-c", "protocol.file.allow=always", "clone", "--quiet", "--filter=blob:none", "--no-checkout",
    pathToFileURL(repo).href, partial], { env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" } });
  const missing = Bun.spawnSync(["git", "--no-lazy-fetch", "-C", partial, "cat-file", "-e", blob]);
  expect(missing.exitCode).not.toBe(0);
  const trace = join(temporary, "git-trace.jsonl");
  const run = Bun.spawnSync([process.execPath, join(source, "scripts/install-bundle.ts"), partial, first, destination], {
    env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1", GIT_TRACE2_EVENT: trace },
  });
  expect(run.exitCode).toBe(1);
  expect(run.stderr.toString()).toContain("all required objects available");
  expect(run.stderr.toString()).toContain("Automatic fetching is disabled");
  const events = (await readFile(trace, "utf8")).trim().split("\n").map(line => JSON.parse(line));
  expect(events.some(event => event.event === "start")).toBe(true);
  expect(events.filter(event => event.event === "child_start")).toHaveLength(0);
  expect((await readdir(temporary)).includes("shared releases")).toBe(false);
  expect(Bun.spawnSync(["git", "--no-lazy-fetch", "-C", partial, "cat-file", "-e", blob]).exitCode).not.toBe(0);
});

test("CLI installs offline and rejects missing arguments", () => {
  const cli = join(source, "scripts/install-bundle.ts");
  const run = Bun.spawnSync([process.execPath, cli, repo, first, destination]);
  expect(run.exitCode).toBe(0);
  expect(JSON.parse(run.stdout.toString()).revision).toBe(first);
  expect(Bun.spawnSync([process.execPath, cli]).exitCode).toBe(1);
});
