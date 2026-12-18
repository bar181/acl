"""Tests for the ACL checker. Run: python3 -m unittest discover tests"""
import importlib.util
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("acl_check", ROOT / "checker" / "acl_check.py")
acl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(acl)

CASES = [  # (source, output, codes)
    ("It took 180 ms.", "It took 180 s.", ["UNIT_CHANGED"]),
    ("It is −5 °C.", "It is 5 °C.", ["SIGN_CHANGED"]),
    ("Use 40%.", "Use 40.", ["PERCENTAGE_CHANGED"]),
    ("Pressure < 100 kPa.", "Pressure > 100 kPa.", ["OPERATOR_CHANGED"]),
    ("Use at least 4 replicas.", "Use at most 4 replicas.", ["OPERATOR_CHANGED"]),
    ("Pressure 10; volume 20.", "Pressure 20; volume 10.", ["ASSOCIATION_CHANGED"] * 2),
    ("Yield 4.0 × 10⁻⁵ mol/L.", "Yield 4.0 × 10⁻³ mol/L.", ["VALUE_CHANGED"]),
    ("k = 1.38e-23 J/K", "k = 1.38e-32 J/K", ["VALUE_CHANGED"]),
    ("The result was 7.10 mg.", "The result was 7.1 mg.", ["PRECISION_CHANGED"]),
    ("Due 20 June.", "Due 20 July.", ["DATE_CHANGED"]),
    ("See INC-4092.", "See INC-4093.", ["VALUE_ADDED", "VALUE_MISSING"]),
    ("Run `rm -rf /tmp/x` now.", "Run `rm -rf /` now.", ["PROTECTED_MISMATCH", "PROTECTED_MISSING"]),
    ('She said "do not restart the pump".', 'She said "restart the pump".', ["PROTECTED_MISMATCH", "NEGATION_DROP"]),
    ("Do not open valve V-7.", "Open valve V-7.", ["NEGATION_DROP"]),
    ("It may fail.", "It fails.", ["HEDGE_DROP"]),
    # Same value, other form: no finding.
    ("It took 4,200 ms.", "It took 4200 ms.", []),
    ("range 40-65%", "The range is 40% to 65%.", []),
    ("k = 1.2e-3 mol", "k = 1.2 × 10^-3 mol", []),
    ("max 2 people", "At most 2 people.", []),
    ("The layer is 12–15 m thick.", "The layer is 12 to 15 m thick.", []),
    ("Enzymes, also called biocatalysts, lower energy.", 'The source calls enzymes "biocatalysts".', []),
]


def codes(source, output):
    return [line.split()[1] for line in acl.compare(source, output)]


class Python(unittest.TestCase):
    def test_cases(self):
        for source, output, expected in CASES:
            with self.subTest(source=source, output=output):
                self.assertEqual(codes(source, output), expected)

    def test_examples(self):
        source = (ROOT / "examples" / "source.txt").read_text(encoding="utf-8")
        good = (ROOT / "examples" / "output.txt").read_text(encoding="utf-8")
        drifted = (ROOT / "examples" / "drifted.txt").read_text(encoding="utf-8")
        self.assertEqual(acl.compare(source, good), [])
        self.assertEqual(sum(f.startswith("error") for f in acl.compare(source, drifted)), 6)

    def test_fails_closed(self):
        # When in doubt, do not pass: a warning alone is HOLD and exit code 1.
        for source, output, expected in CASES:
            with tempfile.TemporaryDirectory() as folder:
                folder = Path(folder)
                (folder / "a").write_text(source, encoding="utf-8")
                (folder / "b").write_text(output, encoding="utf-8")
                run = subprocess.run([sys.executable, str(ROOT / "checker" / "acl_check.py"), str(folder / "a"), str(folder / "b")], capture_output=True, text=True)
                self.assertEqual((run.stdout.splitlines()[-2], run.returncode), ("verdict HOLD", 1) if expected else ("verdict PASS", 0), source)

    def test_guide_holds_the_same_code(self):
        guide = (ROOT / "docs" / "ACL-GUIDE.md").read_text(encoding="utf-8")
        blocks = dict(re.findall(r"```(python|rust)\n(.*?)\n```", guide, re.S))
        for kind, name in (("python", "acl_check.py"), ("rust", "acl_check.rs")):
            self.assertEqual(blocks[kind] + "\n", (ROOT / "checker" / name).read_text(encoding="utf-8"))

    def test_guide_examples_are_clean(self):
        guide = (ROOT / "docs" / "ACL-GUIDE.md").read_text(encoding="utf-8")
        text = re.findall(r"```text\n(.*?)\n```", guide, re.S)
        self.assertEqual(acl.compare(text[1], text[2]), [])
        self.assertEqual(acl.compare(text[3], text[4]), [])


@unittest.skipUnless(shutil.which("rustc"), "rustc is not installed")
class Rust(unittest.TestCase):
    def test_same_lines_as_python(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            binary = folder / "acl_check"
            subprocess.run(["rustc", "-O", "--edition", "2021", str(ROOT / "checker" / "acl_check.rs"), "-o", str(binary)], check=True)
            for source, output, expected in CASES:
                (folder / "a").write_text(source, encoding="utf-8")
                (folder / "b").write_text(output, encoding="utf-8")
                run = subprocess.run([str(binary), str(folder / "a"), str(folder / "b")], capture_output=True, text=True)
                self.assertEqual(run.stdout.splitlines()[:-2], acl.compare(source, output), source)
                self.assertEqual((run.stdout.splitlines()[-2], run.returncode), ("verdict HOLD", 1) if expected else ("verdict PASS", 0), source)


if __name__ == "__main__":
    unittest.main()
