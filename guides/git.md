- **Notes are not part of the code.** `undercar/` has branches of its own, so its files never go
  into your commit. Share them with `undercar save "Why"`, and never push to `undercar/...` by hand.
- **A rule and the code for it are two pull requests.** Link each in the other, and say which one
  has to be merged first.
- **Merge main into your branch** instead of rebasing once it is pushed. Others often build on it.
- **No line about an AI in a commit,** also if your client adds one by itself.
- **The title says in one short line what the pull request brings,** written like an instruction.
  The text says why, what changed, where to look, what was really checked and what is not certain.
  The rest is folded away.
- **The owner reads the description and not all of the code.** Point to the places that need eyes,
  like a highlighter, and say why.
