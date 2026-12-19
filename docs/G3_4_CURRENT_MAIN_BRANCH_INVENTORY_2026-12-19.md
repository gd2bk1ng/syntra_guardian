# G3.4 Current-Main Branch Inventory — 2026-12-19

**Repository:** `gd2bk1ng/syntra_guardian`  
**Exact main checkpoint:** `2fae62b6bd02ed5bd4a677a89a134dc05f066186`  
**Purpose:** point-in-time reconciliation of remote branch refs with pull-request history.  
**Status:** inventory reconciled; final historical-branch disposition remains OPEN.

## 1. Repository-wide count

A fresh GitHub read-back found 93 remote branch refs and 93 pull-request records. There are 92 unique PR head branch names because PRs #33 and #75 share one branch name.

| Current disposition | Branch refs | Evidence / notes |
|---|---:|---|
| Associated with at least one merged PR | 78 | Includes retained feature branches whose PRs were merged by rebase. |
| Open draft PR heads | 10 | PRs #36–#45; dependency-ordered future-agent work; not technically accepted or merged. |
| Closed, unmerged PR heads | 2 | PRs #59 and #72; remote refs preserved. |
| Historical refs with no PR record | 2 | Legacy G2 pre-rebase and rebased refs; preserved for evidence and intent review. |
| Current `main` | 1 | Exact SHA recorded above. |
| **Total** | **93** | Point-in-time read-back; not a deletion authorization. |

## 2. Open future-agent stack

The following PRs remain OPEN / DRAFT / UNMERGED:

- #36 — isolated capability coordinator prototype;
- #37 — capability coordinator invariant/adversarial tests;
- #38 — counter-exhaustion tests;
- #39 — process-local one-time authorization consumption;
- #40 — authenticated/durable authorization ingress design;
- #41 — canonical authorization document v1;
- #42 — Phase B Slice B approval-ingress design;
- #43 — Slice B security-design amendments;
- #44 — Slice B implementation plan;
- #45 — SyntraKey foundation assessment.

Successful hosted checks do not constitute technical acceptance, independent security review, or authorization to merge this stack. The PRs remain in their existing dependency order. No rebase, merge, close, or branch mutation was performed as part of this inventory.

## 3. Closed, unmerged and historical references

An isolated temporary Git repository fetched the exact `main` checkpoint above and the four non-open historical refs. The counts below are `git rev-list --left-right --count main...branch`: first number is commits reachable only from current main; second is commits reachable only from the branch.

| Branch | PR association | Main-only commits | Branch-only commits | Disposition |
|---|---|---:|---:|---|
| `docs/g2-p2-mainline-status-reconciliation` | PR #59, closed/unmerged | 116 | 1 | Preserve; superseded documentation history, closed without merge. |
| `docs/g3-4-control-reconciliation` | PR #72, closed/unmerged | 66 | 1 | Preserve; closed/unmerged historical G3.4 documentation. |
| `archive/g2-p2-sha256-app-permissions-pre-rebase` | No PR record | 234 | 66 | Preserve; divergent legacy G2 history. |
| `g2/g2-p2-sha256-app-permissions-rebased` | No PR record | 234 | 51 | Preserve; divergent legacy G2 history. |

All four branch tips have trees that differ from current `main`. The closed PR heads #59/#72 each retain one branch-only commit on an older base; their PR records and historical purpose are known. The two orphaned G2 refs have dozens of branch-only commits and no PR record establishing intent or disposition. They are not safe deletion candidates based on age, naming, or branch-only counts.

## 4. Handling decision

- No remote branch was deleted, rewritten, rebased, or forcibly updated.
- No local worktree was modified by this inventory.
- Historical G2/G3 evidence and the ten active Phase B draft PRs are retained.
- A merged PR's branch may remain useful as audit evidence; rebase merge means the old feature commit need not be an ancestor of current `main`.
- Patch-equivalence, branch names, age, and successful CI alone are insufficient grounds for branch deletion.
- Final branch disposition remains OPEN until PRs #36–#45 pass their separate technical-acceptance gate or are explicitly abandoned, and the four historical refs receive an intent/content decision.

This is a point-in-time inventory, not evidence of independent review, source-code safety, or SOC 2 operating effectiveness.
