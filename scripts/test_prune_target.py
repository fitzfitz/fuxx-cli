"""Tests for prune-target.sh against a made-up build folder. Run: python3 -I scripts/test_prune_target.py

Each case copies the script into a scratch repo, lays out `target/` as cargo 1.100 does
(`target/<profile>/build/<crate>/<hash>/out/`) with real object files and binaries from `cc -g`,
whose OSO entries name the objects they were linked from, and runs it there. macOS only.
"""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "prune-target.sh"
OLD, NEW, NEWER = 1_000_000, 2_000_000, 3_000_000


class PruneTarget(unittest.TestCase):
    def setUp(self):
        # A space in the path: a list cut at spaces would lose every object a binary uses.
        self.repo = Path(tempfile.mkdtemp(prefix="prune target "))
        self.addCleanup(shutil.rmtree, self.repo)
        (self.repo / "scripts").mkdir()
        shutil.copy(SCRIPT, self.repo / "scripts")

    def obj(self, unit: str, name: str, when: int = OLD) -> Path:
        out = self.repo / "target" / unit / "out"
        out.mkdir(parents=True, exist_ok=True)
        source = self.repo / "main.c"
        source.write_text("int main(void) { return 0; }\n")
        made = out / f"{name}.rcgu.o"
        subprocess.run(["cc", "-g", "-c", source, "-o", made], check=True)
        os.utime(made, (when, when))
        return made

    def link(self, made: Path, name: str, when: int = NEW) -> Path:
        binary = made.parent / name
        subprocess.run(["cc", "-g", made, "-o", binary], check=True)
        os.utime(binary, (when, when))
        return binary

    def prune(self) -> subprocess.CompletedProcess:
        script = self.repo / "scripts" / "prune-target.sh"
        return subprocess.run(["bash", script], capture_output=True, text=True)

    def test_an_object_no_binary_lists_goes_and_a_listed_one_stays(self):
        used = self.obj("debug/build/fuxx/aa", "fuxx-aa.one.new")
        stale = self.obj("debug/build/fuxx/aa", "fuxx-aa.one.old")
        binary = self.link(used, "fuxx")
        ran = self.prune()
        self.assertEqual((used.exists(), stale.exists(), binary.exists()), (True, False, True), ran)
        self.assertIn("removed 1 stale object files", ran.stdout)

    def test_every_workspace_crate_is_pruned_and_no_other(self):
        self.link(self.obj("debug/build/fuxx/aa", "fuxx-aa.one.new"), "fuxx")
        ours = [
            self.obj("debug/build/fuxx-agent/bb", "fuxx_agent-bb.one.old"),
            self.obj("debug/build/xtask/cc", "xtask-cc.one.old"),
        ]
        other = self.obj("debug/build/psm/dd", "psm-dd.one.old")
        ran = self.prune()
        self.assertEqual([o.exists() for o in ours], [False, False], ran)
        self.assertTrue(other.exists(), ran)

    def test_a_build_folder_one_level_deeper_is_pruned(self):
        self.link(self.obj("side/debug/build/fuxx/aa", "fuxx-aa.one.new"), "fuxx")
        stale = self.obj("side/debug/build/fuxx/aa", "fuxx-aa.one.old")
        ran = self.prune()
        self.assertFalse(stale.exists(), ran)

    def test_an_object_newer_than_every_binary_stays(self):
        self.link(self.obj("debug/build/fuxx/aa", "fuxx-aa.one.new"), "fuxx")
        writing = self.obj("debug/build/fuxx/aa", "fuxx-aa.one.next", when=NEWER)
        self.prune()
        self.assertTrue(writing.exists())

    def test_a_binary_that_cannot_be_read_leaves_its_folder_alone(self):
        self.link(self.obj("debug/build/fuxx/aa", "fuxx-aa.one.new"), "fuxx")
        stale = self.obj("debug/build/fuxx/aa", "fuxx-aa.one.old")
        broken = stale.parent.parent.parent / "bb" / "out" / "fuxx"
        broken.parent.mkdir(parents=True)
        broken.write_text("not a binary\n")
        broken.chmod(0o755)
        self.prune()
        self.assertTrue(stale.exists())

    def test_binaries_it_cannot_find_are_said_out_loud(self):
        """The fault this guards: cargo moved its objects and the script went on saying 0."""
        app = self.repo / "target" / "debug" / "fuxx"
        app.parent.mkdir(parents=True)
        app.write_text("")
        app.chmod(0o755)
        ran = self.prune()
        self.assertNotEqual(ran.returncode, 0)
        self.assertIn("layout", ran.stderr)

    def test_no_build_folder_is_no_fault(self):
        ran = self.prune()
        self.assertEqual((ran.returncode, ran.stderr), (0, ""))


if __name__ == "__main__":
    unittest.main()
