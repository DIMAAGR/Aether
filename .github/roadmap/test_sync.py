import unittest
from unittest.mock import patch

import catalog
import sync


def issue(number, title, body=None, state="open", labels=()):
    return {"number": number, "title": title, "body": body, "state": state,
            "node_id": f"I_{number}", "labels": [{"name": label} for label in labels]}


class CatalogueTests(unittest.TestCase):
    def test_window_migration_follows_graphics(self):
        tasks, milestones = catalog.load()
        order = list(milestones)
        self.assertEqual(order, [f"M{i:02}" for i in range(8)] + ["M07.5"] + [f"M{i:02}" for i in range(8, 17)])
        for number in ("032", "033", "036", "039", "069"):
            task = tasks["AET-" + number]
            self.assertIn("M06", task["milestones"])
            self.assertNotIn("AET-119", task["dependencies"])
        self.assertIn("AET-036", tasks["AET-032"]["dependencies"])

    def test_infrastructure_has_one_acceptance_milestone(self):
        tasks, _ = catalog.load()
        expected = {
            "M07": (43, 133, 135, 148, 149, 171),
            "M08": (140,),
            "M09": (138, 139),
            "M10": (132, 134),
            "M11": (150, 151),
            "M12": (119, 170),
            "M13": (156,),
            "M14": (157,),
            "M15": (125, 168),
            "M16": (116, 130, 169),
        }
        active = set()
        for milestone, numbers in expected.items():
            for number in numbers:
                key = f"AET-{number:03}"
                active.add(key)
                self.assertEqual(tasks[key]["milestones"], [milestone])
        self.assertEqual(len(active), 22)
        schema = sync.project_schema(tasks)
        self.assertNotIn("Pós-M06", schema["Roadmap milestone"])
        self.assertEqual(len(schema["Roadmap status"]), len(set(schema["Roadmap status"])))
        self.assertEqual(tasks["AET-138"]["status"], "In progress")
        for i in range(10):
            self.assertEqual(tasks[f"AET-{172+i}"]["milestones"], [f"M{7+i:02}"])
        self.assertEqual(tasks["AET-079"]["milestones"], ["M07"])
        self.assertEqual(tasks["AET-138"]["component"], "Security")
        self.assertEqual(tasks["AET-147"]["component"], "Developer Tools")
        self.assertEqual(tasks["AET-135"]["component"], "Architecture")
        self.assertEqual(tasks["AET-143"]["component"], "Performance")
        self.assertTrue(all(tasks[key]["status"] != "Completed" for key in catalog.CONFIG["priorities"]))
        self.assertIn("blob/main/tasks/125-", sync.task_body(tasks["AET-125"], tasks))
        for k in active:
            self.assertTrue(tasks[k]["criteria"]["text"], k)

    def test_sources_and_dashboard(self):
        tasks, names = catalog.load()
        self.assertEqual(len(tasks), len(list((catalog.ROOT / "tasks").glob("[0-9][0-9][0-9]-*.md"))))
        rendered = catalog.block(tasks, names, {"AET-001": 27})
        self.assertIn("/issues/27", rendered)
        for key, task in tasks.items():
            self.assertIn(f"[{key}]({task['path']})", rendered)
            self.assertTrue(task["criteria"]["text"] or task["criteria"]["summary"], key)
        self.assertEqual(tasks["AET-057"]["status"], "Deferred")
        self.assertEqual(tasks["AET-096"]["status"], "Deferred")
        self.assertEqual(tasks["AET-097"]["status"], "Deferred")
        self.assertEqual(tasks["AET-095"]["status"], "Completed")


class IssueTests(unittest.TestCase):
    def setUp(self):
        self.tasks, _ = catalog.load()
        self.wanted = sync.desired_issues(self.tasks)

    def test_pull_requests_do_not_match(self):
        pr = issue(1, "AET-024: close high heap") | {"pull_request": {}}
        self.assertEqual(sync.issue_index([pr]), {})

    def test_legacy_title_is_never_overwritten(self):
        existing = issue(7, "Aet 093 experimental", "Community context")
        actions, reviews, links = sync.issue_plan(self.tasks, [existing], [])
        self.assertEqual(links, {"AET-093": 7})
        self.assertEqual(reviews[0]["numbers"], [7])
        self.assertFalse(any(action.get("id") == "AET-093" for action in actions))

    def test_repeated_issue_across_pages_is_counted_once(self):
        first = issue(4, "AET-001: one")
        second = issue(5, "AET-002: two")
        with patch.object(sync, "pages", return_value=[first, first, second]) as pages:
            self.assertEqual(sync.list_issues(None), [first, second])
        pages.assert_called_once_with(sync.ISSUES + "?state=all&sort=created&direction=asc", None)

    def test_duplicate_and_broken_markers_fail_closed(self):
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            sync.issue_index([issue(1, "AET-001: one"), issue(2, "AET-001: two")])
        with self.assertRaisesRegex(ValueError, "Malformed"):
            sync.issue_plan(self.tasks, [issue(1, "AET-001: one", sync.markers("AET-001")[0])], [])

    def test_existing_managed_text_preserves_community_content(self):
        want = self.wanted["AET-001"]
        old = "Maintainer intro\n" + sync.managed_block("AET-001", "old") + "\nDiscussion link"
        current = issue(1, "AET-001: existing title", old, labels=("community-label",))
        actions, _, _ = sync.issue_plan(self.tasks, [current], [])
        update = next(action for action in actions if action.get("id") == "AET-001")
        self.assertEqual(update["change"]["body"], "Maintainer intro\n" + want["body"] + "\nDiscussion link")
        self.assertNotIn("title", update["change"])
        self.assertNotIn("community-label", update["remove_labels"])

    def test_repeat_after_application_is_empty(self):
        issues = [issue(i, want["title"], want["body"], want["state"], want["labels"])
                  for i, want in enumerate(self.wanted.values(), 1)]
        labels = [{"name": label} for label in {label for want in self.wanted.values()
                                               for label in want["labels"]}]
        actions, reviews, links = sync.issue_plan(self.tasks, issues, labels)
        self.assertEqual((actions, reviews), ([], []))
        self.assertEqual(len(links), len(self.tasks))

    def test_write_stops_on_concurrent_edit(self):
        before = sync.digest(["Original", "open", []])
        action = {"op": "update_issue", "id": "AET-001", "number": 1, "before": before,
                  "change": {"state": "closed"}, "add_labels": [], "remove_labels": []}
        with patch.object(sync, "request", return_value=issue(1, "AET-001: task", "New notes")) as api:
            with self.assertRaisesRegex(ValueError, "changed"):
                sync.apply_issues([action], "test")
            api.assert_called_once_with(sync.ISSUES + "/1", "test")


class ProjectTests(unittest.TestCase):
    def test_no_project_requires_no_graphql(self):
        with patch.object(sync, "graphql") as api:
            self.assertFalse(sync.project_plan(catalog.load()[0], [], None, None)["ready"])
            api.assert_not_called()

    def test_project_plans_missing_item_and_detects_reconciled_fields(self):
        tasks, _ = catalog.load()
        fields = [
            {"id": f"F{number}", "name": name,
             "options": [{"id": f"{number}-{index}", "name": option}
                         for index, option in enumerate(options)]}
            for number, (name, options) in enumerate(sync.project_schema(tasks).items())
        ]
        project = {"id": "P", "title": "Aether Roadmap", "public": True, "closed": False,
                   "url": "https://example.invalid/project", "viewerCanUpdate": True,
                   "fields": {"nodes": fields},
                   "views": {"nodes": [{"name": name, "layout": spec["layout"]}
                                       for name, spec in catalog.CONFIG["views"].items()]},
                   "items": {"nodes": [], "pageInfo": {"hasNextPage": False}}}
        data = {"viewer": {"login": "owner"}, "user": {"projectV2": project}}
        current = issue(1, "AET-001: first", state="closed")
        with patch.object(sync, "graphql", return_value=data):
            plan = sync.project_plan(tasks, [current], 1, "test")
            self.assertTrue(plan["ready"])
            self.assertEqual(plan["actions"][0]["changes"]["Roadmap status"][2], "Completed")
            self.assertIsNone(plan["actions"][0]["item"])
            changes = plan["actions"][0]["changes"]
            project["items"]["nodes"] = [
                {"id": "PI_1", "isArchived": False, "content": {"id": "I_1"},
                 "fieldValues": {"nodes": [
                     {"field": {"id": field}, "optionId": option}
                     for field, option, _ in changes.values()],
                     "pageInfo": {"hasNextPage": False}}}
            ]
            self.assertEqual(sync.project_plan(tasks, [current], 1, "test")["actions"], [])
            project["viewerCanUpdate"] = False
            blocked = sync.project_plan(tasks, [current], 1, "test")
            self.assertFalse(blocked["ready"])
            self.assertEqual(blocked["actions"], [])

    def test_apply_sets_only_changed_fields(self):
        plan = {"id": "P", "actions": [{"id": "AET-001", "issue": "I_1", "item": "PI_1",
                                        "changes": {"Roadmap status": ["F", "O", "Completed"]}}]}
        with patch.object(sync, "graphql") as api:
            sync.apply_project(plan, "test")
            self.assertEqual(api.call_count, 1)
            self.assertEqual(api.call_args.args[1]["input"]["value"], {"singleSelectOptionId": "O"})
