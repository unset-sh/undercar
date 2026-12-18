# Undercar

Read [the working contract](guidance/contract.md), then use the [local router](guidance/router.md) to load only the relevant guidance. Apply [Ponytail adaptations](guidance/ponytail.md) when using the vendored foundation.

This repository currently contains local guidance only. No service, database, endpoint or package runtime is configured. Do not invent build commands or attempt an Undercar connection. Keep commands and conventions specific to this repository here; keep reusable procedures in guidance and skills.

Changes to shared guidance require human review before promotion. Preserve source pins and licence notices. Do not change unrelated client configuration, install plugins or add services as part of guidance maintenance. Use reviewable branches and PRs. Keep commits free of AI attribution.

Validation currently means checking relative links, skill frontmatter and source hashes, then reviewing the diff. Cross-client behavior remains unverified until exercised in each actual client.
