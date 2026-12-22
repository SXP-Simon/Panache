import 'math_segments.dart';

enum UnconvertedTexKind {
  unknownEnvironment,
  unknownCommand,
  unmatchedDelimiter,
}

/// A leftover TeX command or math delimiter detected in visible editor text
/// after running "Prepare text", with exact UTF-16 offsets and issue category.
class UnconvertedTexSpan {
  const UnconvertedTexSpan({
    required this.start,
    required this.end,
    required this.snippet,
    this.kind = UnconvertedTexKind.unknownCommand,
  });

  final int start;
  final int end;
  final String snippet;
  final UnconvertedTexKind kind;
}

final _leftoverTexPattern = RegExp(
  r'\\(?:begin|end)\{[^{}\n]{1,32}\}'
  r'|\\[a-zA-Z]{2,}(?:\{[^{}\n]{0,24}\})?'
  r'|\\[\[\]()]'
  r'|\$\$?',
);

final _ignoredWindowsPath = RegExp(r'[A-Za-z]:\\|\\\\[A-Za-z0-9_.-]+\\');
final _safeInlineLiteral = RegExp(r'⟦[^⟧]*⟧');

UnconvertedTexKind _classifySnippet(String raw) {
  if (raw.startsWith(r'\begin{') || raw.startsWith(r'\end{')) {
    return UnconvertedTexKind.unknownEnvironment;
  }
  if (raw == r'$' ||
      raw == r'$$' ||
      raw == r'\(' ||
      raw == r'\)' ||
      raw == r'\[' ||
      raw == r'\]') {
    return UnconvertedTexKind.unmatchedDelimiter;
  }
  return UnconvertedTexKind.unknownCommand;
}

/// Scans visible editor text (skipping fenced/inline code, URLs, file paths,
/// circuitikz blocks, and `⟦...⟧` structured math literals) for unconverted
/// TeX commands or leftover math delimiters.
List<UnconvertedTexSpan> findUnconvertedTexSpans(
  String text, {
  int limit = 20,
}) {
  if (text.isEmpty || (!text.contains(r'\') && !text.contains(r'$'))) {
    return const [];
  }
  final excluded = <(int, int)>[
    for (final segment in scanMathSegments(text))
      if ((!segment.math && !segment.safeMathLiteral) ||
          segment.body.startsWith(r'\begin{circuitikz}'))
        (segment.start, segment.end),
    for (final m in _safeInlineLiteral.allMatches(text)) (m.start, m.end),
    for (final m in _ignoredWindowsPath.allMatches(text))
      (m.start, _pathEnd(text, m.end)),
  ];
  final spans = <UnconvertedTexSpan>[];
  for (final match in _leftoverTexPattern.allMatches(text)) {
    if (_overlaps(match.start, match.end, excluded)) continue;
    final absStart = match.start;
    final absEnd = match.end;
    // Ignore currency like "$100" when "$" is immediately followed by digits.
    if (match[0] == r'$' &&
        absEnd < text.length &&
        RegExp(r'\d').hasMatch(text[absEnd])) {
      continue;
    }
    final raw = match[0]!.trim();
    final kind = _classifySnippet(raw);
    var snippet = raw;
    if (snippet.length > 28) {
      snippet = '${snippet.substring(0, 27)}…';
    }
    spans.add(
      UnconvertedTexSpan(
        start: absStart,
        end: absEnd,
        snippet: snippet,
        kind: kind,
      ),
    );
    if (spans.length >= limit) return spans;
  }
  return spans;
}

Set<UnconvertedTexKind> unconvertedTexKinds(List<UnconvertedTexSpan> spans) => {
  for (final span in spans) span.kind,
};

/// Builds a copy-ready prompt users can paste directly into an AI assistant
/// (ChatGPT, DeepSeek, Claude, etc.) so it rewrites only the unsupported TeX
/// fragments into standard Panache-compatible LaTeX while keeping all other
/// text and already-converted formulas untouched.
String buildUnconvertedTexAiPrompt(
  String text,
  List<UnconvertedTexSpan> spans, {
  bool chinese = true,
}) {
  final kinds = unconvertedTexKinds(spans);
  final uniqueSnippets = <String>[];
  for (final span in spans) {
    if (!uniqueSnippets.contains(span.snippet)) {
      uniqueSnippets.add(span.snippet);
    }
  }

  // Collect affected lines (1-indexed) so the AI sees exact context even when
  // the full document is long.
  final lines = text.split('\n');
  final lineStarts = <int>[];
  var offset = 0;
  for (final line in lines) {
    lineStarts.add(offset);
    offset += line.length + 1;
  }
  final affectedLineNumbers = <int>{};
  for (final span in spans) {
    var lineIdx = 0;
    for (var i = 0; i < lineStarts.length; i++) {
      if (lineStarts[i] <= span.start) {
        lineIdx = i;
      } else {
        break;
      }
    }
    affectedLineNumbers.add(lineIdx);
  }
  final sortedLines = affectedLineNumbers.toList()..sort();
  final includeFullText = text.length <= 2400;

  final buf = StringBuffer();
  if (chinese) {
    buf.writeln('我在使用 Panache 手写生成器「整理文本」时，下面这几处公式代码无法自动识别：');
    buf.writeln(uniqueSnippets.map((s) => '- `$s`').join('\n'));
    buf.writeln();
    buf.writeln('请帮我按以下规则修改：');
    if (kinds.contains(UnconvertedTexKind.unknownEnvironment)) {
      buf.writeln('- 把不常见的环境（\\begin{...}...\\end{...}）改写成标准 aligned、cases、pmatrix/bmatrix，或直接拆成普通多行推导；');
    }
    if (kinds.contains(UnconvertedTexKind.unknownCommand)) {
      buf.writeln('- 把自定义宏或生僻 LaTeX 命令改写成标准基础 LaTeX（如 \\frac{a}{b}、\\sqrt{x}、\\sum、\\int、上标 ^、下标 _）或常见可读符号；');
    }
    if (kinds.contains(UnconvertedTexKind.unmatchedDelimiter)) {
      buf.writeln('- 补齐成对的 \$...\$ / \$\$...\$\$ 定界符，或删掉多余未闭合的 \$、\\[、\\]；');
    }
    buf.writeln('- 只修改上面列出的报错片段，保持其余题目文字、题号和已经转换好的公式完全不变；');
    buf.writeln('- 直接输出修改后的纯文本结果，方便我复制粘贴回去。');
    buf.writeln();
    if (includeFullText) {
      buf.writeln('原文如下：');
      buf.writeln('```text');
      buf.writeln(text.trimRight());
      buf.writeln('```');
    } else {
      buf.writeln('涉及的原文行如下（共 ${sortedLines.length} 行）：');
      buf.writeln('```text');
      for (final idx in sortedLines.take(16)) {
        buf.writeln('第 ${idx + 1} 行：${lines[idx]}');
      }
      buf.writeln('```');
    }
  } else {
    buf.writeln(
      'When running "Prepare text" in Panache, these LaTeX fragments could not be converted automatically:',
    );
    buf.writeln(uniqueSnippets.map((s) => '- `$s`').join('\n'));
    buf.writeln();
    buf.writeln('Please rewrite them following these rules:');
    if (kinds.contains(UnconvertedTexKind.unknownEnvironment)) {
      buf.writeln(
        '- Replace unsupported environments (\\begin{...}...\\end{...}) with standard aligned, cases, pmatrix/bmatrix, or plain multi-line steps.',
      );
    }
    if (kinds.contains(UnconvertedTexKind.unknownCommand)) {
      buf.writeln(
        '- Replace custom macros or rare commands with basic standard LaTeX (\\frac{a}{b}, \\sqrt{x}, \\sum, \\int, ^, _) or plain readable symbols.',
      );
    }
    if (kinds.contains(UnconvertedTexKind.unmatchedDelimiter)) {
      buf.writeln(
        '- Fix or remove unmatched math delimiters (\$, \$\$, \\[, \\], \\(, \\)).',
      );
    }
    buf.writeln(
      '- Only change the listed fragments; keep all surrounding prose, numbering, and already-converted formulas identical.',
    );
    buf.writeln('- Output the updated plain text directly so I can paste it back.');
    buf.writeln();
    if (includeFullText) {
      buf.writeln('Source text:');
      buf.writeln('```text');
      buf.writeln(text.trimRight());
      buf.writeln('```');
    } else {
      buf.writeln('Affected lines (${sortedLines.length} total):');
      buf.writeln('```text');
      for (final idx in sortedLines.take(16)) {
        buf.writeln('Line ${idx + 1}: ${lines[idx]}');
      }
      buf.writeln('```');
    }
  }
  return buf.toString().trimRight();
}

int _pathEnd(String text, int start) {
  var i = start;
  while (i < text.length && !RegExp(r'\s').hasMatch(text[i])) {
    i++;
  }
  return i;
}

bool _overlaps(int start, int end, List<(int, int)> ranges) {
  for (final (a, b) in ranges) {
    if (start < b && end > a) return true;
  }
  return false;
}
