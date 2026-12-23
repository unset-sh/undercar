---
id: 01a2a3cc-5a10-72b6-ac3d-d5de0f3c08d4
code: UN-04-01-01-520-003
title: "What becomes of a correction by a person?"
status: current
by: [owner, agent]
files: [src/codes.rs, src/hook.rs, src/finish.rs, src/usage.rs, src/templates/guides/start.txt]
checked_by: ["tests/hook.rs#a_correction_is_guidance_and_not_a_rule", "tests/finish.rs#guidance_stops_nobody_and_a_new_rule_is_shown_to_the_reviewer"]
based_on: [UN-04-01-01-520-001]
---

# What becomes of a correction by a person?

It becomes guidance with its situation and reason, once the person says yes, and it never blocks work. The owner decided on 23 December 2026 that corrections must not become hard rules, because a correction is about one situation and the next one can differ. The form below is an agent's choice.

- **The agent offers it,** in one sentence, after it has fixed what was wrong. Undercar cannot tell a correction from any other message, so the guide `start` asks for this. It comes with the first task.
- **It is a note of its own type,** guidance (530), with a list under `**Learned from:**`. The owner wants corrections saved without a second approval, and only the type can tell safely which note needs none. An agent that words a decision as a correction gets a note that says "guidance, not a rule" and binds nobody. What fits no file is a line under "Preferences" in `AGENTS.md`.
- **An agent may do otherwise** if its situation differs, and says why.
- **Guidance for other situations is linked.** The owner asked for this on the same day, so that an agent sees what applies here and what applies elsewhere. The links are normal ones in the text.
- **Only a person makes it a rule or a blocking test.** `undercar check --summary` shows each new rule first and asks whether a person wanted it.
- **The number of times counts.** `undercar log` lists guidance that was corrected again. Nothing changes by itself then.

An agent read about 170 messages that the owner wrote in two days. About 15 corrected something. Most of them changed one decision, a few were misunderstandings that leave nothing to save, and a test could have replaced none of them. The agent sorted them by its own judgement.

**Instead of:**

- **Test first, otherwise a rule:** the agent's first plan. It would have made nearly every correction binding.
- **A decision with a list under `**Learned from:**`,** as it was first: any agent can write that list under a real decision, which would then need no approval.
- **A reminder from the hook after each message:** it would be wrong nearly every time.

**Change it when:** the same corrections keep coming back although agents were shown the guidance.

No agent has used this yet.
