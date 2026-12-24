#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The stages of release.yml: nothing is published before every other job is green."""
import re
import unittest
from pathlib import Path

WORKFLOWS = Path(__file__).resolve().parents[1] / "workflows"


def jobs(name):
    """Each job of a workflow: its name and its text."""
    text = (WORKFLOWS / name).read_text().split("\njobs:\n", 1)[1]
    parts = re.split(r"^  ([\w-]+):\n", text, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


def key(job, name):
    """The value of a key of the job itself, on one line."""
    found = re.search(rf"^    {name}: *(.*)$", job, re.M)
    return found and found[1]


class Stages(unittest.TestCase):
    jobs = jobs("release.yml")

    def needs(self, name):
        direct = set(re.findall(r"[\w-]+", key(self.jobs[name], "needs") or ""))
        return direct.union(*(self.needs(job) for job in direct))

    def test_publish_needs_every_other_job(self):
        self.assertEqual(self.needs("publish"), set(self.jobs) - {"publish"})
        self.assertEqual(self.needs("green"), set(self.jobs) - {"publish", "green"})

    def test_no_job_before_publish_can_be_skipped_or_run_after_a_red_one(self):
        self.assertEqual([name for name, job in self.jobs.items() if key(job, "if")], ["publish"])
        self.assertIn("github.event_name != 'pull_request'", key(self.jobs["publish"], "if"))
        self.assertNotRegex(key(self.jobs["publish"], "if"), r"always|cancelled|failure")
        self.assertEqual([name for name, job in self.jobs.items() if key(job, "continue-on-error")], [])

    def test_a_newer_push_cancels_every_job_but_publish(self):
        groups = {}
        for name, job in self.jobs.items():
            group, cancel = re.search(r"^    concurrency:\n      group: (.*)\n      cancel-in-progress: (.*)$", job, re.M).groups()
            self.assertEqual(cancel, "false" if name == "publish" else "true", name)
            self.assertIn("${{ github.ref }}", group, name)
            # The parts of a matrix would cancel each other in one group.
            self.assertEqual("strategy.job-index" in group, "\n      matrix:" in job, name)
            self.assertNotIn(group, groups, name)
            groups[group] = name
        head = (WORKFLOWS / "release.yml").read_text().split("\njobs:\n")[0]
        self.assertNotRegex(head, r"(?m)^concurrency:")

    def test_only_publish_writes(self):
        self.assertEqual([name for name, job in self.jobs.items() if re.search(r"^      [\w-]+: write", job, re.M)], ["publish"])

    def test_the_called_stages_start_only_from_here_and_get_no_secret(self):
        called = [key(job, "uses") for job in self.jobs.values() if key(job, "uses")]
        self.assertEqual(len(called), 2)
        for path in called:
            text = (WORKFLOWS / re.match(r"\./\.github/workflows/(\S+)", path)[1]).read_text()
            self.assertEqual(re.findall(r"^  (\w+):", text.split("\non:\n")[1].split("\npermissions:")[0], re.M), ["workflow_call"])
            self.assertNotIn("secrets.", text)
        self.assertNotIn("secrets: inherit", "".join(self.jobs.values()))

    def test_dependabot_waits_for_the_last_check(self):
        name = key(self.jobs["green"], "name")
        self.assertIn(f"LAST_CHECK: {name}\n", (WORKFLOWS / "dependabot-automerge.yml").read_text())


if __name__ == "__main__":
    unittest.main()
