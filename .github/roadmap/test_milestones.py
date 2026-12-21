"""Offline checks for the native milestone projection."""

import unittest
from unittest.mock import patch

from milestones import plan, reconcile
from sync import managed_block


class Milestones(unittest.TestCase):
    def setUp(self):
        self.tasks = {
            "AET-001": {"status": "Completed", "milestones": ["M00"]},
            "AET-002": {"status": "Planned", "milestones": ["M07"]},
            "AET-003": {"status": "Planned", "milestones": []},
            "AET-004": {"status": "Planned", "milestones": ["M00", "M07"]},
        }
        self.names = {"M00": "First", "M07": "Later"}
        self.links = {key: i for i, key in enumerate(self.tasks, 11)}
        self.issues = {
            n: {"number": n, "state": "closed" if n == 11 else "open",
                "title": f"{k}: task", "body": managed_block(k, "body")}
            for k, n in self.links.items()
        }
        self.remote = {
            1: {"number": 1, "title": "M00 · First", "state": "closed"},
            2: {"number": 2, "title": "M07 · Later", "state": "open"},
        }

    def test_missing_or_pending_issue_prevents_closure(self):
        for state in ["open", "missing"]:
            self.issues[11]["state"] = state
            if state == "missing":
                del self.issues[11]
            create, assign, _ = plan(self.tasks, self.names, {}, self.issues)
            self.assertEqual(create, [("M00 · First", "open"), ("M07 · Later", "open")])
            self.assertFalse(assign)

    def test_links_do_not_override_identity_or_existing_milestone(self):
        for changes in [{"body": ""}, {"title": "Other"}, {"pull_request": {}},
                        {"milestone": {"number": 99}}]:
            issues = self.issues | {12: self.issues[12] | changes}
            _, _, conflicts = plan(self.tasks, self.names, self.remote, issues, self.links)
            self.assertEqual(conflicts, ["AET-002"])
        with self.assertRaises(ValueError):
            plan(self.tasks, self.names, self.remote, self.issues, {})
        self.links["AET-002"] = 11
        self.assertEqual(plan(self.tasks, self.names, self.remote, self.issues,
                              self.links)[2], ["AET-002"])

    def test_preexisting_metadata_preserved(self):
        self.remote[2]["title"] = "M07 · Different"
        self.assertEqual(plan(self.tasks, self.names, self.remote, self.issues)[2], ["M07"])

    @patch("milestones.time.sleep")
    def test_two_phases_only_write_once(self, _sleep):
        remote = {}
        writes = []

        def fake_api(endpoint, method="GET", **fields):
            if method == "GET":
                if endpoint.startswith("issues/"):
                    return self.issues[int(endpoint.split("/")[1])]
                return remote if endpoint == "milestones" else self.issues
            writes.append((endpoint, method, fields))
            if method == "POST":
                number = len(remote) + 1
                remote[number] = fields | {"number": number}
                return remote[number]
            issue = self.issues[int(endpoint.split("/")[1])]
            issue["milestone"] = remote[fields["milestone"]]
            return issue

        with patch("milestones.api", fake_api):
            reconcile(self.tasks, self.names, None, False)
            self.assertFalse(writes)
            for links in (None, None, self.links, self.links):
                reconcile(self.tasks, self.names, links, True)
        self.assertEqual(writes, [
            ("milestones", "POST", {"title": "M00 · First", "state": "closed"}),
            ("milestones", "POST", {"title": "M07 · Later", "state": "open"}),
            ("issues/11", "PATCH", {"milestone": 1}),
            ("issues/12", "PATCH", {"milestone": 2}),
        ])

    def test_intervening_manual_assignment_stops_the_run(self):
        current = self.issues[11] | {"milestone": {"number": 99}}
        with patch("milestones.api", side_effect=[self.remote, self.issues, current]) as api:
            with self.assertRaisesRegex(ValueError, "concurrent changes"):
                reconcile(self.tasks, self.names, self.links, True)
        self.assertEqual(api.call_count, 3)


if __name__ == "__main__":
    unittest.main()
