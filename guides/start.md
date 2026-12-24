# Start

- **For work on Undercar itself,** follow [how an agent works here](../00-common/UN-00-02-00-110-001-how-to-work-here.md).
- **[CODES.md](../CODES.md)** lists every topic and what belongs in it. `undercar new` needs a code from there.
- **Before you finish, save what cost you time,** so that the next agent doesn't pay again. If nothing did, save nothing.
  - **A problem where nothing said why:** make a finding with the file where it happens under `files`, not an explanation. Write the exact error if there was one, the cause and the way out. If it belongs to no file, such as a full disk, add it under "If it fails" in [the build note](../00-common/UN-00-03-00-110-001-build-and-test.md) instead.
  - **A situation that broke a change,** found by a review or late by a test, such as two agents saving at once. Write what to try and not how it was repaired. Add it to the finding that names these files, or make one. Say the point in its title, because most agents read only that.
- **Ask first** before you add a service or change the configuration of a client. Keep the licence notices in `vendor/`.
