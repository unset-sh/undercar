---
id: 01a2c89e-5902-7147-9557-2ce4c715280e
code: UN-01-02-01-010-007
title: "How can a person send or fetch less?"
status: current
by: agent
files: ["src/sync.rs"]
based_on: [UN-01-02-01-010-001]
---

# How can a person send or fetch less?

- **`undercar sync notes --fetch` sends nothing once.** `notes = "fetch"` or `"off"` under `[sync]` in `.undercar.toml` holds for everyone, and `git config undercar.sync.notes fetch` for one machine. A machine can only do less than the file says, never more. A misspelled name under `undercar.` in the Git settings stops sending and fetching, because it may have been meant to switch something off.
- **`save` then keeps notes on this machine,** under a name of their own in Git, so they survive when the folder is deleted. It still joins them with the notes of others. Changed rules stay as edits.
- **The file of the checked-out branch counts,** so an old branch can allow more. The Git setting holds on every branch.
- **With `"off"`, nothing fetches by itself.** A clone without notes says so. A clone with old notes shows them without a warning.
