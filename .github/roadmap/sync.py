"""Preview and reconcile Aether roadmap metadata. Dry-run is the default."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import time
from urllib.error import HTTPError, URLError
from urllib.parse import quote, urljoin
from urllib.request import HTTPRedirectHandler, Request, build_opener

from catalog import COMMUNITY, CONFIG, GITHUB, REPO, SOURCE, STATUS, load

API = "https://api.github.com"
ISSUES = f"/repos/{REPO}/issues"
RESERVED = "aether:"
MARKER = re.compile(r"<!-- aether-roadmap:(AET-\d{3}|community/[a-z-]+):start -->")
TITLE = re.compile(r"^\s*[\[(]?AET[- ](\d{3})\b", re.I)


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def request(path, token=None, method="GET", body=None):
    headers = {"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2026-03-10"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    if method != "GET" and (path != "/graphql" or body["query"].startswith("mutation")):
        # Keep the apply rate below GitHub's usual write burst limits.
        time.sleep(1.1)
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    try:
        req = Request(API + path, data=data, headers=headers, method=method)
        with build_opener(NoRedirects()).open(req, timeout=30) as response:
            payload = response.read()
            return json.loads(payload) if payload else None
    except HTTPError as error:
        raise ValueError(f"GitHub HTTP {error.code} for {method} {path}") from None
    except URLError as error:
        raise ValueError(f"GitHub connection failed: {error.reason}") from None


def pages(path, token):
    joiner = "&" if "?" in path else "?"
    result = []
    page = 1
    while True:
        batch = request(f"{path}{joiner}per_page=100&page={page}", token)
        result.extend(batch)
        if len(batch) < 100:
            return result
        page += 1


def list_issues(token):
    # Append-only ordering keeps new Issues at the end during pagination.
    # GitHub may still return a boundary Issue on two pages. Preserve the
    # identity check for different Issue numbers with the same roadmap key.
    fetched = pages(ISSUES + "?state=all&sort=created&direction=asc", token)
    return list({issue["number"]: issue for issue in fetched}.values())


def graphql(query, variables, token):
    if not token:
        raise ValueError("AETHER_PROJECT_TOKEN is required to inspect the user-owned Project via GraphQL")
    response = request("/graphql", token, "POST", {"query": query, "variables": variables})
    if response.get("errors"):
        messages = "; ".join(entry["message"] for entry in response["errors"])
        raise ValueError(f"Project GraphQL query failed: {messages}")
    return response["data"]


def markers(key):
    return f"<!-- aether-roadmap:{key}:start -->", f"<!-- aether-roadmap:{key}:end -->"


def managed_block(key, text):
    start, end = markers(key)
    return f"{start}\n{text}\n{end}"


def replace_block(key, old, block):
    start, end = markers(key)
    if old.count(start) != 1 or old.count(end) != 1 or old.index(start) >= old.index(end):
        raise ValueError(f"Malformed managed block on {key}")
    before, rest = old.split(start, 1)
    _, after = rest.split(end, 1)
    return before + block + after


def issue_index(issues):
    index = {}
    for issue in issues:
        if "pull_request" in issue:
            continue
        found = MARKER.findall(issue.get("body") or "")
        title = TITLE.match(issue["title"])
        declared = f"AET-{title[1]}" if title else None
        if len(found) > 1 or (found and declared and found[0] != declared):
            raise ValueError(f"Conflicting identity in Issue #{issue['number']}")
        key = found[0] if found else declared
        if key:
            if key in index:
                raise ValueError(f"Duplicate {key}: Issues #{index[key]['number']} and #{issue['number']}")
            index[key] = issue
    return index


def task_body(task, tasks):
    key = task["id"]
    docs = SOURCE + task["path"]
    deps = ", ".join(f"[{dep}]({SOURCE}{tasks[dep]['path']})" for dep in task["dependencies"])
    state = re.sub(r"(\]\()((?!https?://|mailto:)[^)]+)(\))",
                   lambda m: f"]({urljoin(docs, m[2])})", task["technical_status"])
    criterion = task["criteria"]
    details = criterion["text"]
    if details:
        details = re.sub(r"(\]\()((?!https?://|mailto:)[^)]+)(\))",
                         lambda m: f"]({urljoin(docs, m[2])})", details)
        evidence = f"<details>\n<summary>Acceptance criteria from the task (Portuguese)</summary>\n\n{details}\n\n</details>"
    else:
        evidence = (criterion["summary"] + " " if criterion.get("summary") else "") + f"See the [technical task]({docs})."
    return managed_block(key, "\n".join((
        task["title"] + ".", "",
        f"**Roadmap status** {task['status']}", f"**Engineering status** {state}",
        f"**Milestone** {', '.join(task['milestones']) or 'Cross-cutting'}",
        f"**Dependencies** {deps or 'No numbered AET dependency'} · [Engineering dependency notes]({SOURCE}tasks/README.md)",
        "", f"[Technical task and evidence]({docs})", "", evidence,
    )))


def desired_issues(tasks):
    wanted = {}
    for key, task in tasks.items():
        labels = [f"{RESERVED}component:{task['component'].lower()}",
                  f"{RESERVED}difficulty:{task['difficulty'].lower()}", "aether:roadmap"]
        if key in CONFIG["help_wanted"] and task["status"] != "Completed":
            labels.append("help wanted")
        wanted[key] = {"title": f"{key}: {task['title']}", "body": task_body(task, tasks),
                       "state": "closed" if task["status"] == "Completed" else "open",
                       "labels": sorted(labels)}
    for slug, issue in COMMUNITY.items():
        key = "community/" + slug
        wanted[key] = {"title": issue["title"], "body": managed_block(key, issue["body"]),
                       "state": "open",
                       "labels": ["aether:component:community", "aether:difficulty:beginner",
                                  "documentation", "good first issue", "help wanted"]}
    return wanted


def digest(value):
    return hashlib.sha256(json.dumps(value, ensure_ascii=False, sort_keys=True).encode()).hexdigest()


def issue_plan(tasks, issues, labels):
    index = issue_index(issues)
    existing = {label["name"] for label in labels}
    actions, reviews = [], []
    wanted = desired_issues(tasks)
    for label in sorted(set(label for item in wanted.values() for label in item["labels"]) - existing):
        actions.append({"op": "create_label", "label": label})
    for key, want in wanted.items():
        issue = index.get(key)
        if not issue:
            # Match unmanaged starter proposals by title conservatively and ask for review.
            matches = [i["number"] for i in issues if "pull_request" not in i
                       and i["title"].casefold() == want["title"].casefold()]
            if matches:
                reviews.append({"id": key, "numbers": matches, "reason": "Matching unmanaged title"})
            else:
                actions.append({"op": "create_issue", "id": key, **want})
            continue
        old = issue.get("body") or ""
        if markers(key)[0] not in old:
            reviews.append({"id": key, "numbers": [issue["number"]], "reason": "Unmanaged Issue; link only"})
            continue
        updated = replace_block(key, old, want["body"])
        current_labels = {label["name"] for label in issue["labels"]}
        change = {}
        if old != updated:
            change["body"] = updated
        if issue["state"] != want["state"] and not key.startswith("community/"):
            change["state"] = want["state"]
            change["state_reason"] = "completed" if want["state"] == "closed" else "reopened"
        add = sorted(set(want["labels"]) - current_labels)
        remove = sorted(label for label in current_labels - set(want["labels"])
                        if label.startswith(("aether:component:", "aether:difficulty:")))
        if change or add or remove:
            actions.append({"op": "update_issue", "id": key, "number": issue["number"],
                            "before": digest([old, issue["state"], sorted(current_labels)]),
                            "change": change, "add_labels": add, "remove_labels": remove})
    return actions, reviews, {key: index[key]["number"] for key in tasks if key in index}


def apply_issues(actions, token):
    for action in actions:
        op = action["op"]
        if op == "create_label":
            label = action["label"]
            request(f"/repos/{REPO}/labels", token, "POST",
                    {"name": label, "color": "2e6d87", "description": "Aether roadmap classification"})
        elif op == "create_issue":
            # Check the identity again when rerunning after interruption or racing another writer.
            current = list_issues(token)
            if action["id"] in issue_index(current) or any(
                "pull_request" not in issue and issue["title"].casefold() == action["title"].casefold()
                for issue in current
            ):
                raise ValueError(f"{action['id']} appeared during apply. Generate a fresh plan.")
            new = request(ISSUES, token, "POST", {k: action[k] for k in ("title", "body", "labels")})
            if action["state"] == "closed":
                request(f"{ISSUES}/{new['number']}", token, "PATCH", {"state": "closed", "state_reason": "completed"})
        else:
            path = f"{ISSUES}/{action['number']}"
            issue = request(path, token)
            before = digest([issue.get("body") or "", issue["state"], sorted(l["name"] for l in issue["labels"])])
            if before != action["before"]:
                raise ValueError(f"Issue #{issue['number']} changed; preview again")
            if action["change"]:
                request(path, token, "PATCH", action["change"])
            if action["add_labels"]:
                request(path + "/labels", token, "POST", {"labels": action["add_labels"]})
            for label in action["remove_labels"]:
                request(path + "/labels/" + quote(label, safe=""), token, "DELETE")


FIELD_QUERY = """
query($owner:String!, $number:Int!, $cursor:String) {
  viewer { login }
  user(login:$owner) {
    projectV2(number:$number) {
      id title url public closed viewerCanUpdate
      fields(first:100) { nodes {
        ... on ProjectV2FieldCommon { id name }
        ... on ProjectV2SingleSelectField { options { id name } }
      } }
      views(first:100) { nodes { name layout } }
      items(first:50,after:$cursor) {
        pageInfo { hasNextPage endCursor }
        nodes {
          id isArchived content { ... on Issue { id } }
          fieldValues(first:50) {
            nodes { ... on ProjectV2ItemFieldSingleSelectValue {
              optionId field { ... on ProjectV2SingleSelectField { id } }
            } }
            pageInfo { hasNextPage }
          }
        }
      }
    }
  }
}
"""


def project_schema(tasks):
    return {
        "Roadmap status": list(dict.fromkeys(STATUS.values())),
        "Priority": ["Next", "Unranked"],
        "Roadmap milestone": sorted({t["milestones"][0] if t["milestones"] else "Cross-cutting"
                                    for t in tasks.values()}),
        "Component": sorted({t["component"] for t in tasks.values()} | {"Community"}),
        "Difficulty": ["Beginner", "Intermediate", "Advanced"],
    }


def project_plan(tasks, issues, number, token):
    settings = {"number": number, "fields": project_schema(tasks), "views": CONFIG["views"]}
    if not number:
        return settings | {"ready": False, "reason": "Select a public user-owned Project before synchronization", "actions": []}
    if number < 1:
        raise ValueError("Project number must be positive")
    owner = REPO.split("/")[0]
    items = {}
    cursor = None
    while True:
        data = graphql(FIELD_QUERY, {"owner": owner, "number": number, "cursor": cursor}, token)
        project = (data["user"] or {}).get("projectV2")
        if not project:
            raise ValueError("Project does not exist or the token cannot read it")
        connection = project["items"]
        for item in connection["nodes"]:
            issue_id = (item.get("content") or {}).get("id")
            if not issue_id:
                continue
            if item["fieldValues"]["pageInfo"]["hasNextPage"] or issue_id in items:
                raise ValueError("Project item fields overflow or Issue is duplicated")
            items[issue_id] = item
        if not connection["pageInfo"]["hasNextPage"]:
            break
        cursor = connection["pageInfo"]["endCursor"]
    fields = {field["name"]: field for field in project["fields"]["nodes"] if field}
    safe_project = project["public"] and not project["closed"] and project["viewerCanUpdate"]
    if project["title"] != CONFIG["project_title"]:
        raise ValueError(f"Selected Project title differs from {CONFIG['project_title']}")
    missing = {name: sorted(set(options) - {o["name"] for o in fields.get(name, {}).get("options", [])})
               for name, options in settings["fields"].items()}
    missing = {key: opts for key, opts in missing.items() if opts}
    views = {v["name"]: v["layout"] for v in project["views"]["nodes"]}
    missing_views = [name for name, spec in CONFIG["views"].items() if views.get(name) != spec["layout"]]
    ready = safe_project and not missing and not missing_views
    setup = {
        "create_fields": {name: options for name, options in settings["fields"].items() if name not in fields},
        "create_views": {name: spec["layout"] for name, spec in CONFIG["views"].items() if name not in views},
        "manual": {
            "options": {name: options for name, options in missing.items() if name in fields},
            "view_layout": [name for name in missing_views if name in views],
        },
    }
    index = issue_index(issues)
    actions = []
    if ready:
        for key in desired_issues(tasks):
            if key not in index:
                continue
            issue = index[key]
            t = tasks.get(key)
            if t is None and issue["state"] == "closed":
                state = "Completed"
            else:
                state = t["status"] if t else "Planned"
            values = [state, t["priority"] if t else "Unranked",
                      t["milestones"][0] if t and t["milestones"] else "Cross-cutting",
                      t["component"] if t else "Community", t["difficulty"] if t else "Beginner"]
            item = items.get(issue["node_id"])
            if item and item["isArchived"]:
                continue
            current = {v["field"]["id"]: v["optionId"] for v in item["fieldValues"]["nodes"] if v} if item else {}
            changes = {}
            for name, value in zip(settings["fields"], values, strict=True):
                field = fields[name]
                option = next(o["id"] for o in field["options"] if o["name"] == value)
                if current.get(field["id"]) != option:
                    changes[name] = [field["id"], option, value]
            if changes:
                actions.append({"id": key, "issue": issue["node_id"], "item": item["id"] if item else None,
                                "changes": changes})
    return settings | {"ready": ready, "url": project["url"], "id": project["id"],
                       "viewer": data["viewer"]["login"], "viewerCanUpdate": project["viewerCanUpdate"],
                       "public": project["public"], "setup_ready": safe_project, "setup": setup, "missing_options": missing,
                       "missing_views": missing_views, "actions": actions,
                       "pending_issues": sorted(desired_issues(tasks).keys() - index.keys())}


def apply_setup(plan, token):
    for name, options in plan["setup"]["create_fields"].items():
        values = [{"name": value, "description": f"Aether roadmap: {value}", "color": "BLUE"} for value in options]
        graphql("mutation($input:CreateProjectV2FieldInput!){createProjectV2Field(input:$input){projectV2Field{... on ProjectV2SingleSelectField{id}}}}",
                {"input": {"projectId": plan["id"], "name": name, "dataType": "SINGLE_SELECT",
                           "singleSelectOptions": values}}, token)
    for name, layout in plan["setup"]["create_views"].items():
        graphql("mutation($input:CreateProjectV2ViewInput!){createProjectV2View(input:$input){projectV2View{id}}}",
                {"input": {"projectId": plan["id"], "name": name, "layout": layout}}, token)


def apply_project(plan, token):
    for action in plan["actions"]:
        item = action["item"]
        if not item:
            result = graphql("mutation($input:AddProjectV2ItemByIdInput!){addProjectV2ItemById(input:$input){item{id}}}",
                             {"input": {"projectId": plan["id"], "contentId": action["issue"]}}, token)
            item = result["addProjectV2ItemById"]["item"]["id"]
        for field, option, _ in action["changes"].values():
            graphql("mutation($input:UpdateProjectV2ItemFieldValueInput!){updateProjectV2ItemFieldValue(input:$input){projectV2Item{id}}}",
                    {"input": {"projectId": plan["id"], "itemId": item, "fieldId": field,
                               "value": {"singleSelectOptionId": option}}}, token)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="read only (default)")
    mode.add_argument("--apply", metavar="REVIEWED_SHA256")
    parser.add_argument("--scope", choices=("issues", "project", "project-setup"), default="issues")
    parser.add_argument("--project", type=int, default=CONFIG["project_number"])
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--links-output", type=Path, help="write confirmed AET Issue numbers locally")
    args = parser.parse_args()
    token = os.environ.get("AETHER_ISSUES_TOKEN")
    project_token = os.environ.get("AETHER_PROJECT_TOKEN")
    tasks, _ = load()
    issues = list_issues(token)
    configured_project = args.project if args.scope.startswith("project") else None
    plan = {"repository": REPO, "scope": args.scope,
            "counts": {state: sum(t["status"] == state for t in tasks.values()) for state in STATUS.values()},
            "total_aet": len(tasks), "existing_issues": sum("pull_request" not in i for i in issues),
            "excluded_pull_requests": sorted(i["number"] for i in issues if "pull_request" in i),
            "public_projects": [{"number": p["number"], "title": p["title"]} for p in
                                pages(f"/users/{REPO.split('/')[0]}/projectsV2", None)],
            "project": project_plan(tasks, issues, configured_project, project_token)}
    if args.scope == "issues":
        actions, reviews, links = issue_plan(tasks, issues, pages(f"/repos/{REPO}/labels", token))
        plan.update(actions=actions, review=reviews)
    else:
        links = {key: issue["number"] for key, issue in issue_index(issues).items() if key in tasks}
    plan["issue_links"] = links
    fingerprint = digest(plan)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(plan | {"sha256": fingerprint}, indent=2, ensure_ascii=False) + "\n")
    print(f"{len(tasks)} AET tasks; {plan['existing_issues']} existing Issues; {len(plan['excluded_pull_requests'])} PRs excluded")
    print("Issue actions:", dict(Counter(a["op"] for a in plan.get("actions", []))))
    print("Project ready:", plan["project"]["ready"], "| field actions:", len(plan["project"]["actions"]))
    print(f"Plan {fingerprint} written to {args.output}")
    if args.apply:
        if args.apply != fingerprint:
            raise ValueError("Current plan differs from the reviewed digest. Preview again.")
        if args.scope == "issues":
            if not token:
                raise ValueError("AETHER_ISSUES_TOKEN is required for Issue writes")
            apply_issues(plan["actions"], token)
        elif args.scope == "project-setup":
            if not plan["project"].get("setup_ready"):
                raise ValueError("Project setup preflight failed")
            apply_setup(plan["project"], project_token)
        else:
            if not plan["project"]["ready"]:
                raise ValueError("Project preflight failed")
            apply_project(plan["project"], project_token)
        links = {key: issue["number"] for key, issue in issue_index(list_issues(token)).items()
                 if key in tasks}
    if args.links_output:
        args.links_output.parent.mkdir(parents=True, exist_ok=True)
        args.links_output.write_text(json.dumps(links, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        raise SystemExit(str(error))
