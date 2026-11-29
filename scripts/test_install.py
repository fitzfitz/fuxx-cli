"""Tests for install.sh (chore 39) against a made-up release. Run: python3 -I scripts/test_install.py

Each case builds a small fake fuxx.app (fuxx's bundle id, version 9.9.9, ad-hoc signed), zips it
as the release does (ditto), writes the release JSON the GitHub API would answer with file://
links, and runs the script into a scratch Applications folder. Nothing outside the scratch
folder is touched: FUXX_NO_OPEN keeps the script from quitting or opening any app.
"""

import hashlib
import json
import plistlib
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "install.sh"
BUNDLE_ID = "io.github.fitzfitz.fuxx"
VERSION = "9.9.9"


def make_app(where: Path, bundle_id: str = BUNDLE_ID, version: str = VERSION) -> Path:
    app = where / "fuxx.app"
    macos = app / "Contents" / "MacOS"
    macos.mkdir(parents=True)
    exe = macos / "fuxx"
    exe.write_text("#!/bin/sh\necho fake fuxx\n")
    exe.chmod(0o755)
    with open(app / "Contents" / "Info.plist", "wb") as f:
        plistlib.dump(
            {
                "CFBundleIdentifier": bundle_id,
                "CFBundleShortVersionString": version,
                "CFBundleExecutable": "fuxx",
                "CFBundlePackageType": "APPL",
            },
            f,
        )
    subprocess.run(["codesign", "-s", "-", "--force", str(app)], check=True, capture_output=True)
    return app


class InstallTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="fuxx-install-"))
        self.home = self.tmp / "home"
        self.home.mkdir()
        self.dest = self.tmp / "Applications"
        self.dest.mkdir()

    def tearDown(self):
        for p in self.tmp.rglob("*"):
            if p.is_dir():
                p.chmod(0o755)
        shutil.rmtree(self.tmp)

    def release(self, app_dir: Path, digest: str | None = None, quarantine: bool = True) -> Path:
        """Zip `app_dir`'s fuxx.app, write the release JSON for it; its path."""
        zip_path = self.tmp / f"fuxx-{VERSION}.zip"
        subprocess.run(
            ["ditto", "-c", "-k", "--keepParent", str(app_dir / "fuxx.app"), str(zip_path)],
            check=True,
        )
        if quarantine:
            subprocess.run(
                ["xattr", "-w", "com.apple.quarantine", "0081;00000000;Safari;", str(zip_path)],
                check=True,
            )
        sha = hashlib.sha256(zip_path.read_bytes()).hexdigest()
        api = self.tmp / "latest.json"
        api.write_text(
            json.dumps(
                {
                    "tag_name": f"v{VERSION}",
                    "assets": [
                        {"name": "notes.txt", "browser_download_url": "file:///nope", "digest": None},
                        {
                            "name": f"fuxx-{VERSION}.zip",
                            "browser_download_url": zip_path.as_uri(),
                            "digest": f"sha256:{digest or sha}",
                        },
                    ],
                }
            )
        )
        return api

    def run_script(
        self, api: Path, dest: Path | None = None, extra: dict | None = None
    ) -> subprocess.CompletedProcess:
        env = {
            "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
            "HOME": str(self.home),
            "FUXX_API": api.as_uri(),
            "FUXX_DEST": str(dest or self.dest),
            "FUXX_NO_OPEN": "1",
            **(extra or {}),
        }
        return subprocess.run(["/bin/sh", str(SCRIPT)], env=env, capture_output=True, text=True)

    def built(self, **kw) -> Path:
        src = self.tmp / "build"
        src.mkdir(exist_ok=True)
        make_app(src, **kw)
        return src

    def version_at(self, app: Path) -> str:
        with open(app / "Contents" / "Info.plist", "rb") as f:
            return plistlib.load(f)["CFBundleShortVersionString"]

    def test_installs_the_app_without_the_quarantine_flag(self):
        r = self.run_script(self.release(self.built()))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        app = self.dest / "fuxx.app"
        self.assertEqual(self.version_at(app), VERSION)
        flag = subprocess.run(
            ["xattr", "-p", "com.apple.quarantine", str(app)], capture_output=True
        )
        self.assertNotEqual(flag.returncode, 0, "quarantine flag left on the app")
        self.assertIn("9.9.9", r.stdout)

    def test_a_wrong_checksum_installs_nothing(self):
        r = self.run_script(self.release(self.built(), digest="0" * 64))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("checksum", (r.stdout + r.stderr).lower())
        self.assertFalse((self.dest / "fuxx.app").exists())

    def test_an_app_that_isnt_fuxx_is_refused_and_the_old_one_stays(self):
        old = self.tmp / "old"
        old.mkdir()
        make_app(old, version="1.0.0")
        shutil.copytree(old / "fuxx.app", self.dest / "fuxx.app", symlinks=True)
        r = self.run_script(self.release(self.built(bundle_id="com.example.other")))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("not fuxx", (r.stdout + r.stderr).lower())
        self.assertEqual(self.version_at(self.dest / "fuxx.app"), "1.0.0")

    def test_an_older_fuxx_is_replaced(self):
        old = self.tmp / "old"
        old.mkdir()
        make_app(old, version="1.0.0")
        shutil.copytree(old / "fuxx.app", self.dest / "fuxx.app", symlinks=True)
        r = self.run_script(self.release(self.built()))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.version_at(self.dest / "fuxx.app"), VERSION)
        self.assertEqual(sorted(p.name for p in self.dest.iterdir()), ["fuxx.app"])

    def test_an_unwritable_folder_falls_back_to_the_home_applications(self):
        self.dest.chmod(0o555)
        r = self.run_script(self.release(self.built()))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue((self.home / "Applications" / "fuxx.app").is_dir())
        self.assertIn(str(self.home / "Applications"), r.stdout)


    def test_inside_a_fuxx_terminal_it_never_quits_fuxx(self):
        # The review's Important 2: quitting fuxx would close the terminal running the script.
        # Inside fuxx (FUXX_SESSION set), it swaps the app in place and asks you to reopen it.
        old = self.tmp / "old"
        old.mkdir()
        make_app(old, version="1.0.0")
        shutil.copytree(old / "fuxx.app", self.dest / "fuxx.app", symlinks=True)
        r = self.run_script(self.release(self.built()), extra={"FUXX_SESSION": "s1"})
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.version_at(self.dest / "fuxx.app"), VERSION)
        self.assertNotIn("quitting", r.stdout)
        self.assertIn("quit fuxx and open it again", r.stdout.lower())
        # The running app's files stay until it quits: kept as fuxx.app.previous, which the new
        # fuxx deletes once it has started (as after its own updates).
        self.assertEqual(self.version_at(self.dest / "fuxx.app.previous"), "1.0.0")


if __name__ == "__main__":
    unittest.main()
