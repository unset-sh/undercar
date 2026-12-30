---
id: 01a2c89e-51c2-7409-b584-d758a4fa9eaa
code: UN-04-01-01-010-025
title: "How does an agent see an earlier correction by a person?"
status: current
by: agent
files: ["src/hook.rs#elsewhere", "src/hook.rs#line"]
based_on: [UN-04-01-01-010-002]
---

# How does an agent see an earlier correction by a person?

When a person corrects an agent, the agent offers to save it as guidance, and saves it after a yes. That is a note of the type guidance (530) with a list under `**Learned from:**`, one line for each time. [This decision](UN-04-01-01-520-003-corrections-become-guidance.md) says why it is not a rule.

- **The hook adds one line to it:** it is guidance and not a rule, and an agent whose situation differs does otherwise and says why.
- **Linked guidance comes with it:** up to 2 other pieces that link to it or that it links to, each with its title, first sentences and the words "In another situation". One link in either note is enough. They come in full once the agent opens a file of that situation.
- **It never holds an agent back,** because the check at the end looks only at rules. The page for a second reviewer says that leaving it for a stated reason is no fault.
- **`undercar log` lists it** with how often the same correction came. A second time means that the text did not help, and the person decides what to do with it.
- **`undercar check --summary` shows every new rule first,** so a correction cannot become a rule without a person seeing it.
