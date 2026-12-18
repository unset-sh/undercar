# Local bundle installation

The installer copies shared guidance from an exact commit in a local, non-bare Git checkout into an explicitly chosen directory. It makes no network requests, edits no client settings or repository entrypoints, and starts no services. Git with `--no-lazy-fetch` support and Bun are required; tested with Git 2.54.0 and Bun 1.4.4 on macOS. No package installation is needed.

From the Undercar checkout, run:

```sh
bun scripts/install-bundle.ts /path/to/undercar FULL_40_CHARACTER_COMMIT /path/to/install-root
```

Replace the arguments with a reviewed full commit and an install root outside the source checkout. Branch names, tags and abbreviated commits are rejected. The command disables Git replacement objects and lazy fetching for every Git read. Uncommitted changes and replacement refs are not included. Missing local objects cause an error without fetching them; prepare a complete source checkout separately before retrying. Choose a temporary install root when evaluating it.

The resulting release is `<install-root>/<commit>/`. It contains `guidance/`, `skills/`, `vendor/ponytail/`, an optional root `LICENSE` if present at the pin, and `bundle.json`. Relative paths, source bytes and vendor licence/provenance files are preserved; installed files are data written with mode 0644 subject to the caller’s umask. Repository-specific entrypoints, research docs, tests and installer code are excluded.

`bundle.json` records the format version, commit and each source file's SHA-256. The command prints the release path, revision, manifest SHA-256 (`hash`) and `installed` or `verified` status as JSON. Retain the revision and hash together for a future consumer pin; automatic pin writing and client entrypoint generation are not implemented. The hash identifies the content manifest; it does not replace reviewing the source commit.

## Repeat installs and rollback

Re-running the same command verifies the manifest, file inventory and exact bytes against that Git commit. It refuses changes, missing/extra files, empty extra directories and symlinks instead of repairing or overwriting them. Symlinks and submodules within the source bundle are also rejected.

A different commit installs alongside previous releases. There is no `latest` pointer and no automatic cleanup. Re-selecting a previous revision/path lets a future consumer return to it; this installer does not modify consumers or their pins. Repository removal and shared-release deletion are not implemented.

Each revision has an exclusive install lock. Cooperating installers cannot publish that revision concurrently. New files are prepared and verified in a temporary sibling directory before rename; normal failures clean up only that attempt's staging directory and lock. A killed process can leave a lock/staging directory: inspect it and confirm no installer is active before manually removing those specific leftovers. Never delete a release to bypass a verification error. Installation directories must be owned and controlled by the invoking user; protection against other processes deliberately modifying files during installation is outside this local tool's scope.

## Filesystem checks

```sh
bun test scripts/install-bundle.test.ts
```

Tests create and remove temporary Git repositories and install roots. They cover committed bytes, preserved relative links/notices, stable repeat installs, two versions and return to the prior pin, corrupt/missing/extra content, unsupported source entries, locks and CLI errors. Regression checks also cover replacement refs and a local-file partial clone with missing blobs, confirming no fetch subprocess or release publication. No services, global configuration changes or model runs are involved.

This is the local installer slice only. Cross-client discovery and shared-file loading remain unverified, Claude testing is deferred, and Stage 0 remains partial. See the [plan](plan.md#shared-local-installation-and-minimal-repository-entrypoints) for the remaining entrypoint and migration work.
