+++
id = "insular-0185"
title = "Slim PLAN.md to architecture charter, decision ledger and deferred ideas"
state = "done"
owner = "pi"
attempts = 1
created = "2026-12-31T20:48:30Z"
+++

Follow-up from the 2026-12-31 user decision: trailchart now owns the task queue and per-card evidence, so PLAN.md should stop acting as a ticket list, resume checklist and conventions dump. Keep it as a slim architecture/spec charter + decision ledger + deferred-ideas list.

Scope:
- Keep in PLAN.md: short status header, detailed-specifications index (plan/*.md), §1 Destination, §2 Scope (including invariants), §3 Vocabulary, §11 Decisions log, §12 Decision ledger, §18 Deferred ideas. Preserve every existing §11 decision row and §12 entry (append-only history; add one row recording this process change).
- Remove from PLAN.md: §13 Risks, §14 Conventions, §15 Repository layout, §17 How to resume/Definition of ready and the long milestone-status status header. Replace the header with a short status/date plus a pointer that trailchart (trailchart/insular/) owns tasks, acceptance criteria, state and done evidence.
- Preserve still-live removed content in the right place: move the dependency allowlist to plan/architecture.md (updating its stale rows) and reference it from AGENTS.md; move risks to plan/architecture.md (or keep only if still useful); avoid duplicating style/Rust/site/git conventions already covered by AGENTS.md/principles.
- Mark plan/milestones.md as historical/superseded by the trailchart board at the top; do not rewrite its old ticket history, and drop it from PLAN.md's active spec index.
- Update AGENTS.md: PLAN.md is the slim architecture/spec charter + decision ledger + deferred-ideas list; trailchart owns tickets/status/acceptance criteria/done evidence; per-card decisions belong in card evidence/docs/research, append PLAN §11 only for durable architectural/dependency decisions; update stale references to PLAN §10/§14/§9.8/§7.8 to plan/*.md or trailchart.
- Update active docs/research references that point at removed PLAN sections (e.g. research/runtime-size.md §14 dependency policy) to their new home.

Acceptance:
- PLAN.md contains only the short header/spec index + §1-3 + §11-12 + §18; all existing decision rows preserved; no removed-section content lost where still live.
- AGENTS.md, plan/architecture.md, plan/milestones.md and research references updated consistently; no stale instructions to update PLAN tickets/milestones or append §11 per card.
- Grep confirms no active references to removed PLAN sections remain.
- ./scripts/check.sh green.

## Done evidence

PLAN slimmed; trailchart owns work tracking
