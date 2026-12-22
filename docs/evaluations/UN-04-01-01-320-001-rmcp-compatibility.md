---
id: 01a28d7a-b940-7b58-80e9-80b84f3f5a98
ata: UN-04-01-01-320-001
title: Does rmcp build with Undercar’s pinned Rust toolchain?
status: current
scope: unset-sh/undercar
tags: [mcp]
related: [UN-04-01-01-330-001]
sources:
  - id: S1
    url: "https://github.com/unset-sh/undercar/tree/570dcf428797ee0a4a70f3a583cd6ebae6df48c8"
    revision: "570dcf428797ee0a4a70f3a583cd6ebae6df48c8"
  - id: S2
    url: "https://crates.io/crates/rmcp/3.16.0"
    revision: "3.16.0"
---

# Does rmcp build with Undercar’s pinned Rust toolchain?

Yes, on Apple Silicon macOS with Rust and Cargo 1.97.0. We verified the source, manifest, lockfile and toolchain against Git [S1]. Only the temporary manifest added exact rmcp 3.16.0 with defaults off and `base64`, `macros`, `server` and `transport-io` enabled [S2].

After fetching packages, `cargo check --all-targets`, the debug build and Clippy with warnings denied passed with `--locked --offline` on `aarch64-apple-darwin`. Cargo retained every original package version. Lockfile entries grew from 155 to 190. The host build tree grew from 127 to 158 distinct packages.

The crate declares Rust 1.88 and Apache-2.0 [S2]. Its stdio feature enables Tokio networking. No rmcp HTTP or client features were active.

The temporary lockfile stayed outside Git. No handlers ran. Other platforms, SDK integration, negotiation and [CLI parity](../notes/UN-04-01-01-310-001-local-mcp.md) remain unverified.
