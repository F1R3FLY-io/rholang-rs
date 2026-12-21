---
doc_type: todos
version: "1.0"
last_updated: "2026-12-21"
mr_status:
  ready: false
  target_branch: dev
---

# Tasks and Epics

Use the [parser test plan](TESTING_STRATEGY.md#parser-result-contract) for the [roadmap](ROADMAP.md#language-integration).

Track [user stories](UserStories.md), [user flows](User-Flows.md), [deferred work](Backlog.md) and [completed work](CompletedTasks.md) separately.

## Active Epics

### EPIC-002 — Parser result contract

```yaml
epic_id: EPIC-002
title: "Parser result contract"
status: pending
priority: p1
user_story: US-002
user_flow: FLOW-002
created_at: "2026-12-21"
claimed_by: null
claimed_at: null
tasks:
  - id: TASK-002-1
    title: "Cover contract formal variants"
    status: pending
    notes: "#106"
    acceptance:
      - "Top-level and nested forms return the approved AST or a structured diagnostic."
      - "The next valid parse succeeds on the same worker."
  - id: TASK-002-2
    title: "Define the result for select syntax"
    status: pending
    notes: "#105"
    acceptance:
      - "The supported form parses or the unsupported form returns its documented diagnostic."
      - "The parser test and the first containing revision are recorded for downstream adoption."
```

## Task States

| Status | Meaning | Next Action |
|--------|---------|-------------|
| `pending` | Not started | Available to claim |
| `in_progress` | Being worked on | Continue or handoff |
| `blocked` | Waiting on dependency | Check `blocked_by` |
| `complete` | Done | Move to CompletedTasks.md |

The parser accepts only these four values. For a task that waits for review, keep `status: in_progress` and set `review_requested_at` and `review_type`. Move deferred work to `docs/Backlog.md`. Do not use `status: deferred`.

---

## Workflow

1. **Find next task**: Use `/nextTask` to identify the highest priority unclaimed task
2. **Claim task**: Set `claimed_by` using [Implementer Identification](https://gitlab.com/smart-assets.io/gitlab-profile/-/blob/master/docs/common/stigmergic-collaboration.md#implementer-identification) format and `status: in_progress`
3. **Implement**: Use `/implement` to execute with full context
4. **Complete**: Mark `status: complete` when acceptance criteria met
5. **Move epic**: When all tasks complete, move epic to `docs/CompletedTasks.md`

---

## References

- **User Stories:** `docs/UserStories.md`
- **Completed Work:** `docs/CompletedTasks.md`
- **Backlog:** `docs/Backlog.md`
- **MR/PR Tracking Standard:** [docs/common/todos-mr_pr-tracking-standard.md](https://gitlab.com/smart-assets.io/gitlab-profile/-/blob/master/docs/common/todos-mr_pr-tracking-standard.md)
