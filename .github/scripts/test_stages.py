#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The stages of release.yml: nothing is published before every other job is green."""
import json
import re
import runpy
import shutil
import tempfile
import unittest
from pathlib import Path

WORKFLOWS = Path(__file__).resolve().parents[1] / "workflows"


# The macOS files join a release that is already public.
LATER = ["notarize-macos", "publish-macos"]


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
        self.assertEqual(self.needs("publish"), set(self.jobs) - {"publish", *LATER})
        self.assertEqual(self.needs("green"), set(self.jobs) - {"publish", "green", *LATER})

    def test_the_macos_files_come_only_after_the_release(self):
        self.assertEqual(self.needs("notarize-macos"), self.needs("publish") | {"publish"})
        self.assertEqual(self.needs("publish-macos"), self.needs("notarize-macos") | {"notarize-macos"})
        for name in LATER:
            self.assertEqual(key(self.jobs[name], "if"), "${{ !inputs.dry_run }}")

    def test_no_job_before_publish_can_be_skipped_or_run_after_a_red_one(self):
        self.assertEqual([name for name, job in self.jobs.items() if key(job, "if")], ["publish", *LATER])
        self.assertIn("github.event_name != 'pull_request'", key(self.jobs["publish"], "if"))
        self.assertNotRegex(key(self.jobs["publish"], "if"), r"always|cancelled|failure")
        self.assertEqual([name for name, job in self.jobs.items() if key(job, "continue-on-error")], [])

    def test_a_newer_push_cancels_every_job_but_publish(self):
        groups = {}
        for name, job in self.jobs.items():
            group, cancel = re.search(r"^    concurrency:\n      group: (.*)\n      cancel-in-progress: (.*)$", job, re.M).groups()
            self.assertEqual(cancel, "false" if name in ("publish", *LATER) else "true", name)
            self.assertIn("${{ github.ref }}", group, name)
            # The parts of a matrix would cancel each other in one group.
            self.assertEqual("strategy.job-index" in group, "\n      matrix:" in job, name)
            self.assertNotIn(group, groups, name)
            groups[group] = name
        head = (WORKFLOWS / "release.yml").read_text().split("\njobs:\n")[0]
        self.assertNotRegex(head, r"(?m)^concurrency:")

    def test_each_rust_cache_restorer_can_save_on_beta(self):
        for name, job in jobs("ci.yml").items():
            for step in re.split(r"^      - ", job, flags=re.M):
                if "./.github/actions/setup-rust" not in step or re.search(r'^          cache: "false"$', step, re.M):
                    continue
                self.assertRegex(step, r'(?m)^          cache-key: \S+$', name)
                self.assertIn("cache-save: ${{ github.event_name == 'push' && github.ref == 'refs/heads/beta' }}", step, name)

    def test_only_publish_writes(self):
        self.assertEqual([name for name, job in self.jobs.items() if re.search(r"^      [\w-]+: write", job, re.M)], ["publish", "publish-macos"])

    def test_a_step_with_a_release_secret_is_off_in_a_pull_request(self):
        """The secrets belong to the organization: only the `if` of the step keeps them from a pull request."""
        secret = r"secrets\.(?!GITHUB_TOKEN\b)\w+"
        guarded = 0
        for name, job in self.jobs.items():
            if name in ("publish", *LATER):
                continue
            head, *steps = re.split(r"^      - ", job, flags=re.M)
            # A comparison with an empty text tells only whether the secret exists.
            self.assertNotRegex(head, secret + r"(?! != '')\b", name)
            for step in steps:
                if re.search(secret, step):
                    guarded += 1
                    self.assertRegex(step, r"(?m)^        if: github\.event_name != 'pull_request' && ", f"{name}: {step[:60]}")
        self.assertEqual(guarded, 2)

    def test_every_job_reads_the_commit_of_the_run(self):
        refs = {name: re.findall(r"^          ref: (.*)$", job, re.M) for name, job in self.jobs.items()}
        # semantic-release needs the branch itself, so `version` stops when the branch has moved.
        self.assertEqual(refs.pop("version"), ["${{ github.event_name == 'pull_request' && github.sha || github.ref_name }}"])
        self.assertIn('if [[ "${sha}" != "${GITHUB_SHA}" ]]; then', self.jobs["version"])
        self.assertLessEqual({ref for found in refs.values() for ref in found}, {"${{ needs.version.outputs.sha }}"})

    def test_the_called_stages_start_only_from_here_and_get_no_secret(self):
        called = [key(job, "uses") for job in self.jobs.values() if key(job, "uses")]
        self.assertEqual(len(called), 2)
        for path in called:
            text = (WORKFLOWS / re.match(r"\./\.github/workflows/(\S+)", path)[1]).read_text()
            self.assertEqual(re.findall(r"^  (\w+):", text.split("\non:\n")[1].split("\npermissions:")[0], re.M), ["workflow_call"])
            self.assertNotIn("secrets.", text)
            called_jobs = jobs(path.split()[0].rsplit("/", 1)[1])
            for name, job in called_jobs.items():
                if condition := key(job, "if"):
                    artifact_guard = re.fullmatch(
                        r"\$\{\{ !cancelled\(\) && needs\.([\w-]+)\.result == 'success'"
                        r" && needs\.([\w-]+)\.outputs\.([\w-]+) != '' \}\}", condition
                    )
                    self.assertIsNotNone(artifact_guard, f"{path}: {name}")
                    planner, producer, output = artifact_guard.groups()
                    self.assertEqual(set(re.findall(r"[\w-]+", key(job, "needs") or "")), {planner, producer})
                    self.assertRegex(called_jobs[producer], rf"(?m)^      {output}: .*\.outputs\.artifact-id \}}\}}$")
            self.assertNotRegex(text, r"(?m)^          ref: ")
        self.assertNotIn("secrets: inherit", "".join(self.jobs.values()))

    def test_the_release_commit_keeps_versioned_files_outside_workflows(self):
        root = WORKFLOWS.parents[1]
        plugins = json.loads((root / ".releaserc.json").read_text())["plugins"]
        committed = next(p[1]["assets"] for p in plugins if p[0] == "@semantic-release/git")
        with tempfile.TemporaryDirectory() as folder:
            tree = Path(folder)
            files = [root / "Cargo.toml", root / "Cargo.lock", *root.glob("crates/**/Cargo.toml"),
                     *root.glob("crates/*/data/*.metainfo.xml"),
                     *(f for f in (WORKFLOWS / "packages").rglob("*") if f.is_file())]
            for file in files:
                copy = tree / file.relative_to(root)
                copy.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(file, copy)
            runpy.run_path(str(WORKFLOWS / "packages/release_version.py"))["synchronize"](tree, "9.9.9")
            changed = [str(file.relative_to(root)) for file in files
                       if (tree / file.relative_to(root)).read_bytes() != file.read_bytes()]
        self.assertFalse(any(path.startswith(".github/workflows/") for path in committed))
        self.assertLessEqual({path for path in changed if not path.startswith(".github/workflows/")}, set(committed))


if __name__ == "__main__":
    unittest.main()
