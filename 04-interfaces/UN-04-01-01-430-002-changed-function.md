---
id: 01a2c89e-efbc-77da-9dbf-26454bb7d53f
code: UN-04-01-01-430-002
title: "Does a new line at the end of a Python function count as a change of it?"
status: current
by: "agent"
files: ["src/edited.rs"]
checked_by: ["src/edited.rs#a_function_without_a_closing_brace_grows_at_its_end", "src/edited.rs#a_whole_new_text_changes_the_own_lines_of_what_holds_others", "src/edited.rs#equal_names_and_places_between_functions_are_told_apart", "src/edited.rs#line_ends_do_not_matter"]
---

# Does a new line at the end of a Python function count as a change of it?

For a change of how the hook finds the function that an edit is about to change. Each of these broke a version of it.

- **A line added at the end of a function without braces.** The last statement is the last line, so the new line comes after it. It still belongs to the function, and a new method there belongs to the class.
- **A new function right before or after another.** The other one does not change.
- **Two types with a function of the same name.** Only the notes about the right one come.
- **A file with Windows line ends, or without a line end at the end.** The text of the call has neither.
- **A whole new text for a file,** as `Write` sends it. One new line at the top moves all functions, and none of them changed. A type changes with its own lines or a new function, not with a function that it holds already. The same goes for a function in a function.
- **A file of 1 MiB, with `Write` or with `replace_all` on every function.** The hook has 20 seconds. In a debug build it took 220 seconds once, and 2 after the repair.
- **Several calls at the same time.** The notes come once.
- **An attribute or decorator added right above a function** still counts as a change of what is around it. It looks the same as a new function there.
