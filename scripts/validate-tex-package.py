#!/usr/bin/env python3
"""Validate Panache TeX packages in registration order (Python standard library)."""

import argparse
import json
import re
import sys
from pathlib import Path

BUILTINS = {
    "panache.mhchem-arrows", "panache.boxed", "panache.probability",
    "panache.linear-algebra", "panache.calculus-physics", "panache.logic-sets",
    "panache.siunitx-extra", "panache.thermochem", "panache.ee-signals", "panache.quantum-dirac",
}
ARROWS = {"->", "<-", "<->", "<=>", "rev<=>", "=>", "<=", "<==>", "|->", "hook->", "<-hook", "=="}
CHEMISTRY = "mhchem-reaction-arrows"
PROTECTED = {
    r"\text", r"\textrm", r"\textbf", r"\textit", r"\texttt",
    r"\textsf", r"\textnormal", r"\textup", r"\textmd", r"\textsl",
    r"\textsc", r"\emph", r"\mbox", r"\hbox",
    r"\verb", r"\begin", r"\end", r"\ce",
}
TOKEN = re.compile(r"\\(?:[A-Za-z]+|[\s\S])")
SPACES = re.compile(r"[\t-\r \xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]*")
BRACES = re.compile(r"\\[\s\S]|[{}]")
SLOTS = ("arrowKind", "bodyTemplate", "aboveTemplate", "belowTemplate", "previewTemplate")


def blank(value):
    # Dart String.trim uses Unicode White_Space plus the byte order mark.
    return all(char == "\ufeff" or (char.isspace() and char not in "\x1c\x1d\x1e\x1f")
               for char in value or "")


def typed(value, kind, field):
    if type(value) is not kind:
        raise ValueError(f"{field} 应为 {kind.__name__}")
    return value


def optional(obj, key, kind, default=None):
    value = obj.get(key)
    return default if value is None else typed(value, kind, key)


def records(pkg, key, required, strings):
    for index, item in enumerate(optional(pkg, key, list, [])):
        typed(item, dict, f"{key}[{index}]")
        for field in required:
            typed(item.get(field), int if field == "args" else str, field)
        for field in strings:
            optional(item, field, str)
        yield item


def protected_end(source, offset):
    start = SPACES.match(source, offset).end()
    if not source.startswith("{", start):
        return offset
    depth = 1
    for token in BRACES.finditer(source, start + 1):
        if token[0] == "{":
            depth += 1
        elif token[0] == "}":
            depth -= 1
            if depth == 0:
                return token.end()
    return offset


def protected_verb_end(source, start):
    if start < 0 or start + 6 >= len(source) or not source.startswith(r"\verb", start):
        return None
    backslashes = 0
    cursor = start
    while cursor > 0 and source[cursor - 1] == "\\":
        backslashes += 1
        cursor -= 1
    if backslashes % 2 == 1:
        return None
    delim_index = start + 5
    if delim_index < len(source) and source[delim_index].isascii() and source[delim_index].isalpha():
        return None
    if delim_index < len(source) and source[delim_index] == "*":
        delim_index += 1
    if delim_index >= len(source):
        return None
    delim = source[delim_index]
    code = ord(delim)
    if ((delim.isascii() and delim.isalpha())
            or code > 0xFFFF
            or 0xD800 <= code <= 0xDFFF
            or delim in "{}"
            or blank(delim)):
        return None
    for index in range(delim_index + 1, len(source)):
        if source[index] in "\r\n":
            return index
        if source[index] == delim:
            return index + 1
    return len(source)


def dependencies(rule, chemistry):
    for source in (rule["template"], rule.get("optionalArgDefault") or ""):
        skip = 0
        for token in TOKEN.finditer(source):
            if token.start() < skip:
                continue
            if token[0] in PROTECTED and not (chemistry and token[0] == r"\ce"):
                if token[0] == r"\verb":
                    verb_end = protected_verb_end(source, token.start())
                    skip = verb_end if verb_end is not None else protected_end(source, token.end())
                else:
                    skip = protected_end(source, token.end())
            else:
                yield token[0]


def check_cycles(macros, chemistry, report):
    finished = set()
    for start in macros:
        if start in finished:
            continue
        # Use an explicit DFS stack so long valid chains need no recursion limit.
        path = {start: 0}
        stack = [(start, dependencies(macros[start], chemistry))]
        while stack:
            name, edges = stack[-1]
            dep = next(edges, None)
            if dep is None:
                stack.pop()
                del path[name]
                finished.add(name)
            elif dep in path:
                cycle = [node for node, _ in stack[path[dep]:]] + [dep]
                report("macro_cycle", " -> ".join(cycle), dep)
            elif dep in macros and dep not in finished:
                path[dep] = len(stack)
                stack.append((dep, dependencies(macros[dep], chemistry)))


def check_regex(pattern):
    """Parse ECMAScript RegExp syntax without evaluating untrusted patterns."""
    units = pattern.encode("utf-16-le", "surrogatepass")
    if len(units) > 512:
        raise ValueError("正则表达式超过 256 个 UTF-16 单元")
    # Dart constructs RegExp without the unicode flag, including inside ranges.
    source = "".join(chr(units[i] + 256 * units[i + 1]) for i in range(0, len(units), 2))
    names = set()
    # A name may occur in different alternatives, never on the same path.
    branch_names = set()
    sibling_names = set()
    references = []
    groups = []
    repeatable = False
    i = 0

    def group_name(at):
        end = source.find(">", at)
        name = source[at:end]
        def decode_escape(match):
            value = int(match[1] or match[2], 16)
            if value > 0x10ffff:
                raise ValueError("捕获组名称含无效的 Unicode 转义")
            return chr(value)

        name = re.sub(r"\\u(?:\{([0-9A-Fa-f]+)\}|([0-9A-Fa-f]{4}))", decode_escape, name)
        name = name.encode("utf-16-le", "surrogatepass").decode("utf-16-le", "surrogatepass")
        identifier = name.replace("$", "_")
        if (end < 0 or not identifier or not identifier[0].isidentifier()
                or not identifier.replace("\u200c", "_").replace("\u200d", "_").isidentifier()):
            raise ValueError("无效的捕获组名称")
        return name, end + 1

    def escape(at, in_class):
        if at == len(source):
            raise ValueError("未完成的正则转义")
        char = source[at]
        at += 1
        if char in "dDsSwW":
            return None, at
        if char in "xu":
            size = 2 if char == "x" else 4
            digits = source[at:at + size]
            if len(digits) == size and re.fullmatch("[0-9a-fA-F]+", digits):
                return int(digits, 16), at + size
        if char == "c" and re.match(r"[A-Za-z0-9_]" if in_class else "[A-Za-z]", source[at:]):
            return ord(source[at]) % 32, at + 1
        if in_class and char in "01234567":
            octal = re.match("[0-7]{0,2}" if char < "4" else "[0-7]?", source[at:])[0]
            return int(char + octal, 8), at + len(octal)
        if in_class and char == "k":
            references.append(None)
        return ord({"b": "\b", "t": "\t", "n": "\n", "r": "\r", "v": "\v",
                    "f": "\f"}.get(char, char)), at

    def class_atom(at):
        if source[at] == "\\":
            return escape(at + 1, True)
        return ord(source[at]), at + 1

    while i < len(source):
        char = source[i]
        i += 1
        quantifier = char in "*+?"
        if char == "{":
            span = re.match(r"([0-9]+)(?:,([0-9]*))?\}", source[i:])
            if span:
                if span[2] and int(span[2]) < int(span[1]):
                    raise ValueError("重复次数上界小于下界")
                quantifier = True
                i += span.end()
        if quantifier:
            if not repeatable:
                raise ValueError("重复符前缺少表达式")
            if source.startswith("?", i):
                i += 1
            repeatable = False
        elif char == "(":
            lookbehind = False
            if source.startswith("?", i):
                prefix = re.match(r"\?(?:[:=!]|<[=!])", source[i:])
                if prefix:
                    lookbehind = prefix[0] in ("?<=", "?<!")
                    i += prefix.end()
                elif source.startswith("?<", i):
                    name, i = group_name(i + 2)
                    if name in branch_names or any(name in parent for _, parent, _ in groups):
                        raise ValueError("重复的捕获组名称")
                    names.add(name)
                    branch_names.add(name)
                else:
                    flags = re.match(r"\?([ims]*)(?:-([ims]+))?:", source[i:])
                    if not flags:
                        raise ValueError("无效的正则分组")
                    all_flags = flags[1] + (flags[2] or "")
                    if len(set(all_flags)) != len(all_flags):
                        raise ValueError("正则分组标志重复")
                    i += flags.end()
            groups.append((lookbehind, branch_names, sibling_names))
            branch_names, sibling_names = set(), set()
            repeatable = False
        elif char == ")":
            if not groups:
                raise ValueError("多余的右括号")
            child_names = branch_names | sibling_names
            lookbehind, branch_names, sibling_names = groups.pop()
            branch_names.update(child_names)
            repeatable = not lookbehind
        elif char == "|":
            sibling_names.update(branch_names)
            branch_names = set()
            repeatable = False
        elif char == "[":
            if source.startswith("^", i):
                i += 1
            while i < len(source) and source[i] != "]":
                first, i = class_atom(i)
                if source.startswith("-", i) and i + 1 < len(source) and source[i + 1] != "]":
                    last, i = class_atom(i + 1)
                    if first is not None and last is not None and first > last:
                        raise ValueError("无效的字符范围")
            if i == len(source):
                raise ValueError("字符类未闭合")
            i += 1
            repeatable = True
        elif char == "\\":
            repeatable = source[i:i + 1] not in ("b", "B")
            if source.startswith("k", i):
                references.append(i + 2 if source.startswith("k<", i) else None)
            _, i = escape(i, False)
        else:
            repeatable = char not in "^$|"
    if groups:
        raise ValueError("正则分组未闭合")
    if names and any(at is None or group_name(at)[0] not in names for at in references):
        raise ValueError("引用了未知的命名捕获组")


def validate(pkg, report, allow_builtin):
    typed(pkg, dict, "package")
    pid = typed(pkg.get("id"), str, "id")
    name = typed(pkg.get("name"), str, "name")
    if pid in BUILTINS and not allow_builtin:
        report("builtin_id_reserved", "此 ID 已由内置包使用")
        return {}, {}, False
    if optional(pkg, "schemaVersion", int, 1) != 1:
        report("schema_version", "仅支持 schemaVersion 1")
    if not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,63}", pid):
        report("invalid_id", "无效的包 ID")
    if blank(name):
        report("empty_name", "包名称不能为空")
    for field in ("version", "description", "author"):
        optional(pkg, field, str)
    for field in ("builtIn", "defaultEnabled"):
        optional(pkg, field, bool)
    for field in ("tags", "capabilities"):
        for value in optional(pkg, field, list, []):
            typed(value, str, field)
    chemistry = CHEMISTRY in (pkg.get("capabilities") or [])
    macros, drawings = {}, {}
    for key, rules, fields in (("macros", macros, ("template",)), ("drawings", drawings, SLOTS)):
        required = "template" if key == "macros" else "primitive"
        for rule in records(pkg, key, ("command", "args", required),
                            (*fields, "optionalArgDefault", "description", "example")):
            command = rule["command"]
            if not command.startswith("\\"):
                command = "\\" + command
            if not re.fullmatch(r"\\[A-Za-z]+", command):
                report("invalid_command", "命令名只能使用英文字母", command)
            if command in macros or command in drawings:
                report("duplicate_command", "同包命令重名", command)
            rules[command] = rule
            args = rule["args"]
            if not 0 <= args <= 9 or (rule.get("optionalArgDefault") is not None and args < 1):
                report("invalid_args", "参数总数或可选参数设置无效", command)
            for field in fields:
                for match in re.finditer(r"#([0-9]+)", rule.get(field) or ""):
                    if len(match[1]) != 1 or not 1 <= int(match[1]) <= args:
                        report("invalid_placeholder", f"{field} 引用了 {match[0]}", command)
            if key == "macros":
                continue
            primitive = rule["primitive"]
            if primitive not in ("arrow", "box", "stack"):
                raise ValueError("未知的 primitive")
            if optional(rule, "boxStyle", str, "solid") not in ("solid", "dashed", "double", "doubleLine"):
                raise ValueError("未知的 boxStyle")
            if primitive == "arrow":
                arrow = rule.get("arrowKind") or ""
                if arrow not in ARROWS and not re.search("#[1-9]", arrow):
                    report("invalid_arrow", "无效的箭头种类", command)
            elif blank(rule.get("bodyTemplate")):
                report("empty_body", "缺少主体模板", command)
            if primitive == "stack" and blank(rule.get("aboveTemplate")) and blank(rule.get("belowTemplate")):
                report("empty_stack", "堆叠需要至少一个标注", command)
    for rule in records(pkg, "transforms", ("name", "pattern", "replacement"), ("description",)):
        try:
            check_regex(rule["pattern"])
        except ValueError as error:
            report("invalid_regex", f"{rule['name']}: {error}")
    for _ in records(pkg, "examples", ("input",), ("expected", "note")):
        pass
    check_cycles(macros, chemistry, report)
    return macros, drawings, chemistry


class Registry:
    def __init__(self):
        self.macros = {}
        self.owners = {}
        self.chemistry = False
        self.issues = []

    def register(self, pkg, path, index, allow_builtin):
        pid = pkg.get("id") if isinstance(pkg, dict) else None

        def report(code, message, command=None, severity="error"):
            issue = dict(file=str(path), index=index, severity=severity, code=code, message=message)
            if isinstance(pid, str):
                issue["packageId"] = pid
            if command is not None:
                issue["command"] = command
            self.issues.append(issue)

        start = len(self.issues)
        try:
            macros, drawings, chemistry = validate(pkg, report, allow_builtin)
        except ValueError as error:
            report("invalid_json", str(error))
            return
        if len(self.issues) != start:
            return
        merged = {**self.macros, **macros}
        for name in drawings:
            merged.pop(name, None)
        chemistry = self.chemistry or chemistry
        check_cycles(merged, chemistry, report)
        if len(self.issues) != start:
            return
        self.macros, self.chemistry = merged, chemistry
        for name in (*macros, *drawings):
            if name in self.owners:
                report("command_conflict", f"{pid} 覆盖 {self.owners[name]} 的定义", name, "warning")
            self.owners[name] = pid


def reject_constant(token):
    raise ValueError(f"无效 JSON 常量 {token}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", type=Path, nargs="+", help="文件或包含 *.panache-tex.json 的目录")
    parser.add_argument("--strict", action="store_true", help="warning 也返回失败")
    parser.add_argument("--json", action="store_true", help="输出 JSON 诊断数组")
    parser.add_argument("--allow-builtin", action="store_true", help="允许内置包 ID")
    args = parser.parse_args()
    registry = Registry()
    for path in args.paths:
        files = sorted(path.rglob("*.panache-tex.json")) if path.is_dir() else [path]
        if not files:
            registry.issues.append(dict(file=str(path), severity="error", code="no_files",
                                        message="目录中没有 *.panache-tex.json"))
        for file in files:
            try:
                root = json.loads(file.read_text(encoding="utf-8-sig"), parse_constant=reject_constant)
                if isinstance(root, dict) and "packages" in root:
                    entries = typed(root["packages"], list, "packages")
                else:
                    entries = root if isinstance(root, list) else [root]
                for index, pkg in enumerate(entries):
                    registry.register(pkg, file, index, args.allow_builtin)
            except (OSError, ValueError, RecursionError) as error:
                registry.issues.append(dict(file=str(file), severity="error", code="invalid_json",
                                            message=str(error)))
    if args.json:
        print(json.dumps(registry.issues, ensure_ascii=False, indent=2))
    elif registry.issues:
        for issue in registry.issues:
            where = " ".join(str(issue[k]) for k in ("file", "packageId", "command") if k in issue)
            print(f"{where}: {issue['severity']} [{issue['code']}] {issue['message']}")
    else:
        print("校验通过")
    return int(any(i["severity"] == "error" or args.strict for i in registry.issues))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="backslashreplace")
    sys.stderr.reconfigure(encoding="utf-8", errors="backslashreplace")
    sys.exit(main())
