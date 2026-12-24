import 'tex_package.dart';
import 'tex_package_builtins.dart';

String minimalTexPackageTemplateJson() => r'''{
  "schemaVersion": 1, "id": "custom.my-notation", "name": "我的记号 / My Notation",
  "version": "1.0.0", "author": "Notebook", "description": "Indexed terms, steps and frames.", "tags": ["notation"],
  "macros": [
    {"command": "\\mynoteterm", "args": 2, "optionalArgDefault": "i", "template": "#2_{#1}", "description": "Index a term.", "example": "\\mynoteterm[j]{x}"}
  ],
  "drawings": [
    {"command": "\\mynotestep", "args": 1, "primitive": "arrow", "arrowKind": "->", "aboveTemplate": "#1", "previewTemplate": "\\xrightarrow{#1}", "description": "Label a step.", "example": "\\mynotestep{f}"},
    {"command": "\\mynoteframe", "args": 1, "primitive": "box", "boxStyle": "solid", "bodyTemplate": "#1", "previewTemplate": "\\boxed{#1}", "description": "Frame a result.", "example": "\\mynoteframe{x}"}
  ],
  "transforms": [],
  "examples": [
    {"input": "\\mynoteterm{x}"}, {"input": "\\mynoteterm[j]{x}"},
    {"input": "\\mynotestep{f}"}, {"input": "\\mynoteframe{x}"}
  ]
}''';

String buildTexPackageAiPrompt({
  required bool zh,
  Iterable<TexPackage> installedPackages = const [],
}) {
  final builtIns = builtInTexPackages();
  final installed = installedPackages.isEmpty ? builtIns : installedPackages;
  final ids = {
    for (final package in [...builtIns, ...installed]) package.id,
  };
  final commands = {
    for (final p in installed) ...[
      for (final m in p.macros) m.command,
      for (final d in p.drawings) d.command,
    ],
  }.toList()..sort();
  const native =
      r'\dv \pdv \abs \norm \SI \qty \unit \si \num \ang \numrange \SIrange \qtyrange \numlist \SIlist \qtylist \numproduct \SIproduct \qtyproduct \ce \bra \ket \braket';

  return [
    if (zh)
      r'''你是 Panache TeX 扩展包作者。根据末尾需求，只返回一个可直接用于「粘贴 JSON 导入」的 JSON 对象。不要代码围栏、说明、注释或尾逗号。JSON 字符串里的每个 LaTeX 反斜杠写成 \\。

包字段：schemaVersion 为整数 1；id 最长 64 个字符，匹配 ^[a-z0-9][a-z0-9._-]{0,63}$，不得占用内置或已安装 ID。name 建议用“中文名 / English Name”；version 为语义版本字符串，如 "1.0.0"；author、description 为字符串，tags 为字符串数组。macros、drawings、transforms、examples 为对象数组，无规则时填 []。
• macros：command 是以 \ 开头、后接 ASCII 字母的唯一命令。args 是 0..9 的整数。设置字符串 optionalArgDefault 时，args 包含可选的 #1（至少 1）；\cmd[值]{必选} 读取中括号，省略时使用默认值，其余参数用花括号。template 为 LaTeX，只引用已声明的 #1..#9，不允许直接或间接递归；每个公式最多展开 128 次。description 说明用途，example 给出调用示例。
• drawings：command、args、optionalArgDefault、description、example 同上。primitive 选 "arrow"、"box" 或 "stack"。arrow 必填 arrowKind（"->"、"<-"、"<->"、"<=>"、"rev<=>"、"=>"、"<="、"<==>"、"|->"、"hook->"、"<-hook"、"=="）。box 的 boxStyle 选 "solid"、"dashed" 或 "double"。box 和 stack 必填 bodyTemplate。arrow 和 stack 可用 aboveTemplate / belowTemplate 放置上下标注，stack 至少填一个。previewTemplate 可选，为公式预览提供标准 KaTeX/LaTeX。
• transforms：宏展开前按序替换。name 为名称，pattern 为 Dart/ECMAScript RegExp 字符串（不超过 512 字符；为通过当前导入校验，请控制在 256 个 UTF-16 单元内）。避免嵌套量词等可能导致灾难性回溯的写法。replacement 用 $1..$9 引用捕获组；description 说明替换目的。
• examples：input 是不带外层 $...$ 的 LaTeX 表达式，可选 note 写明预期效果。为每条新命令提供可运行示例。'''
    else
      r'''You author Panache TeX extension packages. Fulfil the request at the end. Return a single valid JSON object ready for Paste JSON (Import pasted JSON) in Panache. No Markdown fences, explanations, comments or trailing commas. Escape each LaTeX backslash as \\ inside JSON strings.

Package fields: schemaVersion is the integer 1. id must match ^[a-z0-9][a-z0-9._-]{0,63}$ (64 characters maximum). Never reuse a reserved built-in or installed ID. For name, prefer "中文名 / English Name". version is a semver string such as "1.0.0". author and description are strings; tags is a string array. macros, drawings, transforms and examples are arrays of objects; use [] for unused arrays.
• macros: command is a unique control word starting with \ followed by ASCII letters only. args is an integer from 0..9. If optionalArgDefault is a string, args includes optional #1 and must be at least 1. In \cmd[value]{required}, [...] supplies #1; omitting it uses the default. Remaining arguments use braces. template is LaTeX using only declared placeholders #1..#9. Avoid direct and indirect recursion; allow at most 128 expansions per formula. Supply a description and an example call.
• drawings: command, args, optionalArgDefault, description and example follow the same conventions. Choose primitive "arrow", "box" or "stack". An arrow requires arrowKind ("->", "<-", "<->", "<=>", "rev<=>", "=>", "<=", "<==>", "|->", "hook->", "<-hook", "=="). For a box choose boxStyle "solid", "dashed" or "double". Both box and stack require bodyTemplate. Use aboveTemplate / belowTemplate for arrow or stack labels; a stack needs at least one. Optional previewTemplate supplies standard KaTeX/LaTeX for Formula Preview.
• transforms: applied in order before macro expansion. Supply name, pattern (Dart/ECMAScript RegExp string, at most 512 characters; stay within 256 UTF-16 units for the current importer), replacement (capture groups $1..$9) and description. Avoid nested quantifiers and other patterns with catastrophic backtracking.
• examples: input is a LaTeX expression without outer $...$ delimiters. Optional note describes the expected effect. Include a working example for every new command.''',
    zh
        ? '避免冲突，不得覆盖以下 ID 或命令。'
        : 'Avoid collisions. Never override these IDs or commands.',
    'ID: ${ids.join(', ')}',
    '${zh ? '已安装命令' : 'Installed commands'}: ${commands.join(' ')}',
    '${zh ? '原生命令' : 'Native commands'}: $native',
    zh
        ? '已验证的最小示例（按需求另取名称）：'
        : 'Verified minimal reference (choose fresh names for your request):',
    '```json\n${minimalTexPackageTemplateJson()}\n```',
    zh ? '我的 LaTeX 需求：[填写所需命令、参数、调用示例与预期输出]' : 'My LaTeX requirements: [Enter desired commands, arguments, sample calls and expected output]',
  ].join('\n\n');
}
