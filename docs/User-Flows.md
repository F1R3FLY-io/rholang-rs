---
doc_type: user_flows
version: "1.0"
last_updated: "2026-12-21"
---

# User flows

## FLOW-002 — Parse a source and continue

**Persona** — Compiler consumer

**Related Stories:** [US-002](UserStories.md)

**Implemented in:** [EPIC-002](ToDos.md)

1. Select the maintained parser revision and the revision used by the node.
2. Run the syntax cases from the parser test plan on each revision.
3. Record the result, then parse a valid source on the same worker.
4. Provide the first verified revision to the node maintainer.

**Acceptance** — Both revisions have explicit results and the consumer can identify the tested change.
