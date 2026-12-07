# Aether roadmap synchronization

The engineering task files contain scope, criteria and evidence. `tasks/README.md` provides the current status and dependency rollup. The engineering roadmap supplies milestone membership. `titles.tsv` is the English public title index. The catalogue validates one title and one board row per task file. Additional community proposals have their own keys and do not enter the AET counts.

## Generate and preview locally

Requires Python 3.10 or later and the standard library.

```sh
python3 .github/roadmap/catalog.py --write
python3 .github/roadmap/catalog.py --check
python3 -B -m unittest discover -s .github/roadmap -p 'test_*.py'
mkdir -p target/roadmap
python3 .github/roadmap/catalog.py --inventory > target/roadmap/inventory.json
python3 .github/roadmap/sync.py --dry-run --output target/roadmap/issue-plan.json
```

The generator changes only the marked README block. The preview reads every page of Issues, excludes pull requests and reports existing matches and conflicts. An unmarked Issue with an AET title is linked and left for review. Adoption requires a deliberate edit of its managed block. A duplicate ID or broken marker stops the plan. The plan includes a SHA-256 for review and separates AET Issue proposals from the two starter slices. A local CA bundle can be supplied with `SSL_CERT_FILE` if the Python installation does not load the system trust store.

Review the action JSON before enabling the apply step. Publishing the initial catalogue is a separate decision from exposing the repository or merging the workflow.

## Issues and README links

GitHub Actions runs the local checks on pull requests with contents read. Dispatch the workflow on the default branch with an empty digest to download a preview. Dispatch again with the reviewed digest to apply the Issue plan. The apply job uses the repository-scoped workflow token with Issues write and contents read. For a local write invocation, supply only an Issues-write credential for this repository as `AETHER_ISSUES_TOKEN` and pass `--apply REVIEWED_SHA256`.

The script regenerates the plan before applying and checks existing Issues again at mutation time. It changes only its own body block, the states of managed AET Issues and reserved component or difficulty labels. Community text, titles, comments, assignees and other labels are preserved. Completed AETs close as completed. In-progress, planned, conditional, blocked and deferred AETs retain distinct public status text and Project fields. A community starter Issue can be closed independently.

On interruption or concurrent edits, preview again before resuming. Use a single writer across local runs and Actions. Repeated applies converge from GitHub state rather than relying on an in-memory creation log. Copy the confirmed `issue-links.json` artifact into this directory and run `catalog.py --write` in a normal change when published links need to appear in the README. The workflow emits artifacts and never pushes documentation or commits.

## Provision the user-owned Project

1. In the [owner's Projects list](https://github.com/users/DIMAAGR/projects), create **Aether Roadmap**, set public visibility and link it to the repository in the GitHub UI. Confirm that the target is the owner's Project and record its number in `config.json`. The current null value keeps the README link pointed at the owner's Projects list.
2. With a Projects-capable owner credential in `AETHER_PROJECT_TOKEN`, run `sync.py --scope project-setup --project NUMBER --dry-run --output target/roadmap/project-setup.json`. Inspect `viewerCanUpdate`, public visibility, existing fields and the proposed changes. Apply the reviewed setup digest only after confirming the board. The setup creates missing single-select fields and named view layouts. It leaves existing fields and views in place and reports conflicts or missing options for manual review.
3. Finish view filters and grouping in GitHub. The GraphQL layout setup does not configure all view settings.

| View | Layout | Settings |
| --- | --- | --- |
| Kanban | Board | Group by Roadmap status. |
| Roadmap | Roadmap | Group by Roadmap milestone where applicable. Add dates only for agreed schedules. |
| Performance | Table | Filter `component:Performance`. |
| Architecture | Table | Filter `component:Architecture`. |
| Compatibility | Table | Filter `component:Compatibility`. |
| Community | Table | Filter `label:"help wanted","good first issue"`. |

After publishing the Issues, run `sync.py --scope project --project NUMBER --dry-run --output target/roadmap/project-items.json`. Review the planned item additions and field changes, then apply that plan's digest separately. Only known Issues are added. The managed fields are Roadmap status, Priority, Roadmap milestone, Component and Difficulty. Tasks listed under several milestones retain all memberships in the Issue and README. The Project single-select uses the first milestone in roadmap order. Archived items and unrelated items stay under maintainer control.

Use reconciliation as the movement automation for the Roadmap status field. Keep auto-add and Issue-close auto-movement out of that managed field so they cannot compete with the engineering statuses. The calendar fields and native Project status stay available for maintainer workflows. GitHub Actions' repository token is used for Issues only. Use the narrowest credential supported for a user-owned Project, such as a dedicated Projects-scoped classic token when required. A Project read probe and `viewerCanUpdate` establish visibility and the viewer's role. The token's write scope still needs to be verified separately. The integration available during inventory returned HTTP 403 for the repository collaborator-permission probe and exposed no Projects operations, so remote writes were left unverified. [GitHub Actions and Projects](https://docs.github.com/en/issues/planning-and-tracking-with-projects/automating-your-project/automating-projects-using-actions) · [Project GraphQL reference](https://docs.github.com/en/graphql/reference/projects)
