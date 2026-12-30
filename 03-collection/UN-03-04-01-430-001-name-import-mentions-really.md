---
id: 01a2be5e-ceb0-7304-8a90-bea020f486f4
code: UN-03-04-01-430-001
was: [UN-03-04-01-410-001]
title: "Is a name that an import mentions really the file you think? Try these cases"
status: current
by: "agent"
files: [src/imports.rs, src/near.rs, src/plan.rs]
verified: 2026-12-28 at 1de08d9
---

# Is a name that an import mentions really the file you think? Try these cases

Often not. The first map of connected files compared words, and its tests passed. Readers then found wrong facts in four rounds, each time with a few lines of code. Try these with anything that says "A uses B":

- **A package that is called like a file,** such as `path`, `url` or `logging`.
- **A copy of a public package for a test,** which has the same name, and even the same version, as the one that the project gets from its registry.
- **A file that only passes names on.** It can rename them, define one itself, or take the same name from two places.
- **Two types with a function of the same name.** In Rust nearly every type has a `new`.
- **A parameter or a loop variable that is called like an imported file.** Afterwards `pump.flow()` means something else.
- **A name that the change removed.** Its users are what counts, and the new code no longer knows it.
- **Code that was made to be odd:** lists nested 3,000 deep, a chain of 10,000 calls, 400 files that pass on each other.
- **A folder with more than 10,000 files.** One slow step for each file adds up.

**Seen with:** [imports.rs](../../src/imports.rs) and [near.rs](../../src/near.rs), each tried in throwaway repositories.

**Fix:** done there. What is left open is called a guess, or the answer counts it as not looked at. [Tests](../../tests/near.rs) go through the common cases.

**Also:** a debug build of the package check in [plan.rs](../../src/plan.rs) ran over 3 minutes on a project with 3,000 files, because it built its patterns anew for each file. Small tests never show that.
