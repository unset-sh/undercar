# Testing and verification

Use the repository's runner, fixtures and required checks. Derive expectations from the requirement or supported contract, not by copying implementation logic. Test observable behavior and real integration boundaries; avoid mocks that remove the behavior under test.

For a reproduced bug or new testable behavior, observe a meaningful failing assertion where practical, implement the smallest complete change and verify it passes. Setup/import failures are not regression proof. Trivial edits need no ceremonial tests; behavior-preserving refactors can reuse existing coverage.

Read actual command outputs and tie results to the relevant revision/environment. Verify affected callers as well as the edited function. Do not weaken assertions to get green or trust an agent's success report alone. Reuse still-applicable evidence; rerun affected checks after changes, not merely because another message is written. Report failures and unverified gaps honestly.
