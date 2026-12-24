import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CLI = Path(__file__).with_name("validate-tex-package.py")


def package(pid="community.test", **rules):
    return {"id": pid, "name": "示例", **rules}


def macro(command, template="x", **options):
    return {"command": command, "args": 0, "template": template, **options}


class PackageValidatorTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)

    def write(self, data, name="测试.panache-tex.json"):
        path = self.directory / name
        path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
        return path

    def run_cli(self, expected, *args):
        result = subprocess.run([sys.executable, str(CLI), "--json", *map(str, args)],
                                capture_output=True, encoding="utf-8", check=False)
        self.assertEqual(result.returncode, expected, result.stderr + result.stdout)
        return json.loads(result.stdout)

    def codes(self, data, expected=1):
        return [i["code"] for i in self.run_cli(expected, self.write(data))]

    def test_roots_and_types(self):
        valid = package(macros=[macro("sumPair", "#1+#2", args=2, optionalArgDefault="")])
        for root in [valid, [valid], {"packages": [valid]}]:
            self.assertEqual(self.codes(root, 0), [])
        for root in [{"packages": {}}, [None], package(tags=[42]),
                     package(examples=[{"input": False}]), package(schemaVersion=True)]:
            self.assertIn("invalid_json", self.codes(root))
        path = self.write({})
        path.write_text("{", encoding="utf-8")
        self.assertEqual(self.run_cli(1, path)[0]["code"], "invalid_json")

    def test_package_identity(self):
        self.assertEqual(self.codes(package("INVALID")), ["invalid_id"])
        self.assertEqual(self.codes(package(schemaVersion=2)), ["schema_version"])
        self.assertEqual(self.codes({"id": "x", "name": "  "}), ["empty_name"])
        for suffix in ("mhchem-arrows", "boxed", "probability", "linear-algebra",
                       "calculus-physics", "logic-sets"):
            path = self.write(package("panache." + suffix))
            self.assertEqual(self.run_cli(1, path)[0]["code"], "builtin_id_reserved")
            self.assertEqual(self.run_cli(0, "--allow-builtin", path), [])
        self.assertEqual(self.codes(package("panache.other"), 0), [])

    def test_arguments_and_drawings(self):
        rules = [macro("foo", "#0#2#10", args=1), macro(r"\foo"),
                 macro("bad1", args=-1), macro("z", optionalArgDefault="")]
        drawings = [
            dict(command="foo", args=0, primitive="arrow", arrowKind="-->"),
            dict(command="b", args=0, primitive="box"),
            dict(command="s", args=0, primitive="stack", bodyTemplate="x", aboveTemplate=" "),
        ]
        codes = self.codes(package(macros=rules, drawings=drawings))
        self.assertCountEqual(codes, ["invalid_placeholder"] * 3 + ["duplicate_command"] * 2
                              + ["invalid_args"] * 2 + ["invalid_command", "invalid_arrow",
                                                       "empty_body", "empty_stack"])
        dynamic = dict(command="a", args=1, primitive="arrow", arrowKind="#1")
        self.assertEqual(self.codes(package(drawings=[dynamic]), 0), [])
        valid_arrows = [
            dict(command=name, args=1, primitive="arrow", arrowKind=kind, aboveTemplate="#1")
            for name, kind in (
                ("arrRevEq", "rev<=>"),
                ("arrMapsto", "|->"),
                ("arrHookR", "hook->"),
                ("arrHookL", "<-hook"),
                ("arrLongEq", "=="),
            )
        ]
        self.assertEqual(self.codes(package(drawings=valid_arrows), 0), [])

    def test_cycles_in_protected_arguments_and_defaults(self):
        text = (
            r"\verb|\a|\verb*+\a+\text{nested{\a}\}}"
            r"\mbox{\a}\hbox{\a}\textnormal{\a}\textsf{\a}\textup{\a}"
            r"\textmd{\a}\textsl{\a}\textsc{\a}\emph{\a}"
            r"\begin{\a}\end{\a}\ce{\a}\\a"
        )
        first = package(macros=[macro("a", text)])
        self.assertEqual(self.codes(first, 0), [])
        self.assertEqual(self.codes([first, package("chem", capabilities=["mhchem-reaction-arrows"])]),
                         ["macro_cycle"])
        self.assertEqual(self.codes(package(macros=[macro("a", "\\verb\U0001F600\\a\U0001F600")])),
                         ["macro_cycle"])
        self.assertEqual(self.codes(package(macros=[
            macro("a", "#1", args=1, optionalArgDefault=r"\b"), macro("b", r"\a")
        ])), ["macro_cycle"])

    def test_rejected_bundle_member_is_atomic(self):
        a = package("a", macros=[macro("one", r"\two"), macro("shared")])
        b = package("b", macros=[macro("two", r"\one"), macro("shared")])
        c = package("c", macros=[macro("two")])
        self.assertEqual(self.codes({"packages": [a, b, c]}), ["macro_cycle"])

    def test_conflict_order_and_strict_output(self):
        a = self.write(package("first", macros=[macro("mark", r"\next")]), "a.panache-tex.json")
        b = self.write(package("second", macros=[macro("next", r"\mark")],
                               drawings=[dict(command="mark", args=0, primitive="box",
                                              bodyTemplate="x")]), "b.panache-tex.json")
        warnings = self.run_cli(0, a, b)
        self.assertEqual(len(warnings), 1)
        self.assertEqual(warnings[0]["severity"], "warning")
        self.assertEqual(warnings[0]["code"], "command_conflict")
        self.assertEqual(warnings[0]["packageId"], "second")
        self.assertEqual(self.run_cli(1, "--strict", self.directory), warnings)

    def test_dart_regex_syntax_and_length(self):
        def check(pattern, valid):
            transform = dict(name="测试", pattern=pattern, replacement="$0")
            self.assertEqual(self.codes(package(transforms=[transform]), 0 if valid else 1),
                             [] if valid else ["invalid_regex"])

        for pattern in ["[", "(", "[z-a]", "(?P<python>x)", "x++", "😀" * 129,
                        r"(?<x>a)\k", r"(?<x>a)(?<x>b)"]:
            check(pattern, False)
        for pattern in ["😀" * 128, r"(?<word>\w+)\k<word>", r"(?<=a+)b", "[^]", r"\q",
                        r"(?i-m:abc)", r"(?<x>a)|(?<x>b)"]:
            check(pattern, True)


if __name__ == "__main__":
    unittest.main()
