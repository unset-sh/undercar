import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { lstat, mkdir, mkdtemp, readFile, readdir, realpath, rename, rm, writeFile } from "node:fs/promises";
import { isAbsolute, join, relative, resolve } from "node:path";

const roots = ["guidance", "skills", "vendor/ponytail"];
const required = ["guidance/contract.md", "guidance/router.md", "guidance/ponytail.md",
  "skills/investigation/SKILL.md", "skills/resume-handoff/SKILL.md",
  "vendor/ponytail/LICENSE", "vendor/ponytail/PROVENANCE.md",
  "vendor/ponytail/skills_ponytail_SKILL.md", "vendor/ponytail/skills_ponytail-review_SKILL.md"];
const sha256 = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");

function git(repo: string, ...args: string[]): Buffer {
  try {
    return execFileSync("git", ["--no-replace-objects", "--no-lazy-fetch", "-C", repo, ...args], {
      maxBuffer: 32 * 1024 * 1024, stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (cause) {
    throw new Error("Git read failed: use a local checkout with the pinned commit and all required objects available. Automatic fetching is disabled; Git must support --no-lazy-fetch.", { cause });
  }
}

async function exists(path: string) {
  try { return await lstat(path); }
  catch (error) { if ((error as NodeJS.ErrnoException).code === "ENOENT") return undefined; throw error; }
}

async function filesUnder(directory: string, prefix = ""): Promise<string[]> {
  const files: string[] = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const name = prefix + entry.name;
    if (entry.isDirectory()) {
      const children = await filesUnder(join(directory, entry.name), name + "/");
      if (!children.length) throw new Error(`Unexpected empty installed directory: ${name}`);
      files.push(...children);
    }
    else if (entry.isFile()) files.push(name);
    else throw new Error(`Unsupported installed entry: ${name}`);
  }
  return files.sort();
}

async function verify(directory: string, expected: Map<string, Buffer>) {
  const stat = await lstat(directory);
  if (!stat.isDirectory() || stat.isSymbolicLink()) throw new Error("Release must be a real directory");
  const actual = await filesUnder(directory);
  if (JSON.stringify(actual) !== JSON.stringify([...expected.keys()].sort())) {
    throw new Error("Installed file inventory differs; refusing to overwrite");
  }
  for (const [name, bytes] of expected) {
    if (!(await readFile(join(directory, name))).equals(bytes)) {
      throw new Error(`Installed file differs: ${name}; refusing to overwrite`);
    }
  }
}

/** Install only committed shared guidance. Never update pins or remove releases. */
export async function installBundle(repo: string, revision: string, destination: string) {
  if (!/^[0-9a-f]{40}$/.test(revision)) throw new Error("Supply a full 40-character Git commit, not a branch or tag");
  repo = await realpath(repo);
  if (git(repo, "rev-parse", "--verify", `${revision}^{commit}`).toString().trim() !== revision) {
    throw new Error("Pin must identify a commit directly");
  }
  const expected = new Map<string, Buffer>();
  const entries = git(repo, "ls-tree", "-rz", "--full-tree", revision, "--", ...roots, "LICENSE").toString().split("\0");
  for (const entry of entries.filter(Boolean)) {
    const match = /^(100644|100755) blob ([0-9a-f]{40})\t(.+)$/.exec(entry);
    if (!match) throw new Error("Bundle contains an unsupported Git entry (symlink or submodule)");
    const [, , object, name] = match;
    if (name.split("/").some(p => p === "." || p === ".." || !p) || name.includes("\\") || isAbsolute(name) || name === "bundle.json") {
      throw new Error(`Unsupported bundle path: ${name}`);
    }
    expected.set(name, git(repo, "cat-file", "blob", object));
  }
  for (const name of required) if (!expected.has(name)) throw new Error(`Missing required bundle file: ${name}`);
  const manifest = Buffer.from(JSON.stringify({ format: 1, revision,
    files: Object.fromEntries([...expected].sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0).map(([name, bytes]) => [name, sha256(bytes)])) }, null, 2) + "\n");
  expected.set("bundle.json", manifest);

  // Resolve existing ancestors before creating anything; never install into the source checkout.
  let ancestor = resolve(destination);
  const tail: string[] = [];
  while (!(await exists(ancestor))) {
    const parent = resolve(ancestor, "..");
    tail.unshift(relative(parent, ancestor));
    ancestor = parent;
  }
  const target = join(await realpath(ancestor), ...tail);
  const checkout = git(repo, "rev-parse", "--show-toplevel").toString().trim();
  const fromCheckout = relative(checkout, target);
  if (!fromCheckout || (!fromCheckout.startsWith(".." + "/") && !isAbsolute(fromCheckout))) {
    throw new Error("Install root must be outside the source checkout");
  }
  await mkdir(target, { recursive: true });
  const release = join(target, revision);
  const lock = join(target, `.${revision}.lock`);
  // Exclusive per-release lock coordinates this installer; never remove someone else's lock.
  await mkdir(lock);
  let staging: string | undefined;
  try {
    if (await exists(release)) {
      await verify(release, expected);
      return { revision, path: release, hash: sha256(manifest), status: "verified" };
    }
    staging = await mkdtemp(join(target, `.${revision}.staging-`));
    for (const [name, bytes] of expected) {
      const path = join(staging, name);
      await mkdir(resolve(path, ".."), { recursive: true });
      await writeFile(path, bytes, { flag: "wx", mode: 0o644 });
    }
    await verify(staging, expected);
    if (await exists(release)) throw new Error("Release appeared during installation; refusing to overwrite");
    await rename(staging, release);
    staging = undefined;
    return { revision, path: release, hash: sha256(manifest), status: "installed" };
  } finally {
    if (staging) await rm(staging, { recursive: true, force: true });
    await rm(lock, { recursive: true });
  }
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  if (args.length !== 3) {
    console.error("Usage: bun scripts/install-bundle.ts <local-repo> <full-commit> <install-root>");
    process.exitCode = 1;
  } else {
    try { console.log(JSON.stringify(await installBundle(args[0], args[1], args[2]), null, 2)); }
    catch (error) { console.error(error instanceof Error ? error.message : String(error)); process.exitCode = 1; }
  }
}
