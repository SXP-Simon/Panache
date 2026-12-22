import 'math_segments.dart';

/// A leftover TeX command or math delimiter detected in visible editor text
/// after running "Prepare text", with exact UTF-16 offsets for cursor jump.
class UnconvertedTexSpan {
  const UnconvertedTexSpan({
    required this.start,
    required this.end,
    required this.snippet,
  });

  final int start;
  final int end;
  final String snippet;
}

final _leftoverTexPattern = RegExp(
  r'\\(?:begin|end)\{[^{}\n]{1,32}\}'
  r'|\\[a-zA-Z]{2,}(?:\{[^{}\n]{0,24}\})?'
  r'|\\[\[\]()]'
  r'|\$\$?',
);

final _ignoredWindowsPath = RegExp(r'[A-Za-z]:\\|\\\\[A-Za-z0-9_.-]+\\');
final _safeInlineLiteral = RegExp(r'⟦[^⟧]*⟧');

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
      if (!segment.math || segment.safeMathLiteral) (segment.start, segment.end),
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
    var snippet = match[0]!.trim();
    if (snippet.length > 28) {
      snippet = '${snippet.substring(0, 27)}…';
    }
    spans.add(
      UnconvertedTexSpan(start: absStart, end: absEnd, snippet: snippet),
    );
    if (spans.length >= limit) return spans;
  }
  return spans;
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
