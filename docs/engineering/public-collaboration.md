# Public collaboration preview

The public catalogue covers every numbered task in `tasks/`. The engineering task board remains the source for statuses and dependencies. This review used the local working tree on 7 December 2026.

| AET tasks | Completed | In progress | Planned | Conditional | Blocked | Deferred |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 117 | 50 | 2 | 28 | 34 | 0 | 3 |

The read-only GitHub inventory found zero Issues and excluded pull requests #1, #2 and #3. The dry-run proposes 117 AET Issues, including 50 that would be closed as completed, plus two separately keyed starter Issues. It proposes 12 new roadmap labels. Existing GitHub labels, including `good first issue` and `help wanted`, are reused.

No public Project was visible for the repository owner. The Issue preview is independent of Project provisioning. The Project preview includes the five fields and six requested views, with no item write actions until a public Project can be selected and checked. The installed GitHub integration returned the owner identity but could not read collaborator permissions (403). It exposes no Project operations. The authenticated Project write path remains unverified.

- Local inventory and dry-run JSON are under `target/roadmap/`.
- The guarded publication steps, Project fields, view settings and token split are documented in the [maintainer guide](../../.github/roadmap/README.md).
- The current repository exposes no root license or GitHub license metadata. A project-wide license is an owner decision.

The public catalogue and sync tests ran locally. M00 passed with 135 Rust tests and 30 ART recipe tests. No mutations were made to GitHub during this review.

| Check | Local raw log |
| --- | --- |
| Issue and label preview | `run-20261207-111359.5PGiCPyg` |
| Project preview | `run-20261207-111402.z9h83pKo` |
| Automated tests and repeated preview comparison | `run-20261207-111500.LJrvETrO` |
| M00 | `run-20261207-111316.hkrAM5Cp` |

## Initial publication

The refreshed catalogue includes 118 numbered AET tasks and two starter Issues. GitHub returned 120 Issues, with 52 closed and 68 open. The follow-up Issue dry-run found no pending changes and identified three pull requests separately. The confirmed links drive the generated README dashboard. [Issues](https://github.com/DIMAAGR/Aether/issues) · [Issue link map](../../.github/roadmap/issue-links.json)

The public Aether Roadmap is linked to the repository. It has five managed fields and the Kanban, Roadmap, Performance, Architecture, Compatibility, and Community views. The maintainer's GitHub CLI authorization provided the verified Project write access. Reconciliation after publication found all 120 items with the expected field values and no pending changes. [Aether Roadmap](https://github.com/users/DIMAAGR/projects/1) · [Maintainer guide](../../.github/roadmap/README.md)
