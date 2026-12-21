"""Project the roadmap onto native GitHub milestones. Read-only by default."""

import argparse
import json
from pathlib import Path
import subprocess
import time

from catalog import REPO, load
from sync import TITLE, issue_index, markers


def api(endpoint, method="GET", **fields):
    command = ["gh", "api", "--hostname", "github.com", "--method", method,
               f"repos/{REPO}/{endpoint}"]
    collection = method == "GET" and endpoint in ("issues", "milestones")
    if collection:
        command.extend(["--paginate", "--slurp", "-F", "per_page=100", "-f", "state=all"])
    for key, value in fields.items():
        command.extend(["-F" if type(value) is int else "-f", f"{key}={value}"])
    response = json.loads(subprocess.check_output(command))
    if collection:
        return {item["number"]: item for page in response for item in page}
    return response


def verified(key, issue):
    if not issue or "pull_request" in issue:
        return False
    title = TITLE.match(issue["title"])
    body = issue.get("body") or ""
    start, end = markers(key)
    return (title is not None and f"AET-{title[1]}" == key and
            body.count(start) == body.count(end) == 1 and body.index(start) < body.index(end))


def plan(tasks, names, milestones, issues, links=None):
    index = issue_index(issues.values())
    create, assign, conflicts = [], [], []
    if links is not None and set(links) != set(tasks):
        raise ValueError("Issue links must cover exactly the current task board")
    for code, name in names.items():
        title = f"{code} · {name}"
        matches = [m for m in milestones.values()
                   if m["title"] == code or m["title"].startswith(code + " ")]
        keys = [key for key, t in tasks.items() if t["milestones"] == [code]]
        if not keys:
            raise ValueError(f"No unique tasks for {code}")
        finished = code in {f"M{i:02}" for i in range(7)} and all(
            tasks[k]["status"] == "Completed" and verified(k, index.get(k))
            and index[k]["state"] == "closed" for k in keys)
        state = "closed" if finished else "open"
        if not matches:
            create.append((title, state))
            continue
        if len(matches) != 1 or matches[0]["title"] != title or matches[0]["state"] != state:
            conflicts.append(code)
            continue
        if links is None:
            continue
        target = matches[0]["number"]
        for key in keys:
            issue = index.get(key)
            if (not verified(key, issue) or type(links[key]) is not int or
                    issue["number"] != links[key]):
                conflicts.append(key)
                continue
            current = issue.get("milestone")
            if current is None:
                assign.append((key, links[key], target))
            elif current["number"] != target:
                conflicts.append(key)
    return create, assign, conflicts


def reconcile(tasks, names, links, apply):
    milestones = api("milestones")
    issues = api("issues", sort="created", direction="asc")
    create, assign, conflicts = plan(tasks, names, milestones, issues, links)
    print(f"milestones={len(milestones)} create={len(create)} assign={len(assign)} "
          f"conflicts={len(conflicts)}", flush=True)
    for title, state in create:
        print(f"create {title} ({state})")
    if not apply:
        for key, number, target in assign:
            print(f"plan {key} #{number} -> milestone {target}")
    if conflicts:
        raise ValueError("Review existing metadata: " + ", ".join(conflicts))
    if links is not None and create:
        raise ValueError("Create and verify milestones before assigning issues")
    if not apply or not (create or assign):
        return
    for title, state in create:
        item = api("milestones", "POST", title=title, state=state)
        if (item["title"], item["state"]) != (title, state):
            raise ValueError(f"Unexpected milestone response for {title}")
        print(f"created milestone {item['number']}", flush=True)
        time.sleep(1)
    next_write = time.monotonic()
    for key, number, target in assign:
        # A long run should never overwrite an intervening manual assignment.
        time.sleep(max(0, next_write - time.monotonic()))
        current = api(f"issues/{number}")
        if (not verified(key, current) or current["number"] != number or
                current.get("milestone") is not None):
            raise ValueError(f"Review concurrent changes to {key}")
        issue = api(f"issues/{number}", "PATCH", milestone=target)
        if (not verified(key, issue) or issue["number"] != number or
                (issue.get("milestone") or {}).get("number") != target):
            raise ValueError(f"Unexpected issue response for {key}")
        print(f"assigned {key} #{number} to milestone {target}", flush=True)
        next_write = time.monotonic() + 1
    # Re-read both resources after mutations. Never retry a write implicitly.
    remaining = plan(tasks, names, api("milestones"),
                     api("issues", sort="created", direction="asc"), links)
    if any(remaining):
        raise ValueError("Remote state changed. Review a fresh preview before resuming.")
    print("Verified: no remaining writes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--links", type=Path, help="Assign issues from verified sync.py links")
    parser.add_argument("--apply", action="store_true", help="Apply after previewing")
    args = parser.parse_args()
    reconcile(*load(), json.loads(args.links.read_text()) if args.links else None, args.apply)
