---
id: 01a2bda8-bbfb-7103-929c-8a045529055b
code: UN-04-02-01-430-001
was: [UN-04-02-01-410-001]
title: "Can a check say that something is gone although it isn't? Try ten situations"
status: current
by: "agent"
files: ["src/plan.rs"]
verified: 2026-12-28 at 776831b
---

# Can a check say that something is gone although it isn't? Try ten situations

Yes, easily: "found nothing" looks the same as "looked at nothing". All tests of the plan check passed, and two reviews then found ten ways to a wrong "holds". Try these with any check that proves an absence:

- **A path with brackets,** such as `app/[id]/page.tsx`. A pattern reads them as a choice of letters and searches another folder.
- **Another spelling of the same path:** `src//old.rs`, `./src/old.rs`, `src/old.rs/`.
- **A pattern that fits only a folder,** such as `packages/old-*`.
- **A form of pattern that the program does not know,** such as `*.{ts,js}`.
- **A slip of the pen** in a path or folder that never existed.
- **A file that was not read:** a new one whose name suggests a secret, one that is too large, or one in another encoding.
- **A link or a submodule** in the named place.
- **A name that begins inside another hit,** such as `a.a` in `xa.a.a`.
- **A line in a list inside a list,** or below a second label. It was left out without a word.
- **A comparison with the newest main branch** instead of the point where the change began. It blames a change for what others did.

**Seen with:** the first two versions of [plan.rs](../../src/plan.rs), each tried in throwaway repositories.

**Fix:** done there. [Tests](../../tests/plan.rs) go through them.
