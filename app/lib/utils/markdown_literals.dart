// Quote a literal occurrence at the document boundary before inserting tokens.
const markdownTokenStart = '\uFDD0';
// The TeX text parser accepts this temporary table token, unlike noncharacters.
const tableCodeTokenStart = '\u2420';

/// Only exact tokens issued by this cleanup stage can restore a saved value.
class MarkdownPlaceholders {
  MarkdownPlaceholders(this.prefix, this.suffix);

  final String prefix;
  final String suffix;
  final _values = <String, String>{};
  late final _pattern = RegExp('${RegExp.escape(prefix)}[0-9]+$suffix');

  String save(String value) {
    final token = '$prefix${_values.length}$suffix';
    _values[token] = value;
    return token;
  }

  String restore(String text) => _values.isEmpty
      ? text
      : text.replaceAllMapped(_pattern, (match) {
          final token = match[0]!;
          return _values[token] ?? token;
        });
}

// Invisible delimiters carry literal Markdown through the prepared text string.
// Doubling the separator quotes it inside the frame. Keep in sync with Rust text/literal.rs.
const preparedCodeSeparator = '\u2063';
const preparedCodeOpen = '\u2063\u2060';
const preparedCodeClose = '\u2063\u2064';
final _preparedCode = RegExp(
  '$preparedCodeOpen(?:[^$preparedCodeSeparator]|'
  '$preparedCodeSeparator$preparedCodeSeparator)*$preparedCodeClose',
);

String encodePreparedCode(String value) =>
    '$preparedCodeOpen${value.replaceAll(preparedCodeSeparator, preparedCodeSeparator * 2)}$preparedCodeClose';

({String text, String Function(String) restore}) protectPreparedCode(
  String source,
) {
  final values = MarkdownPlaceholders(
    '${tableCodeTokenStart}PREPARED',
    '\u2421',
  );
  return (
    text: source.replaceAllMapped(
      _preparedCode,
      (span) => values.save(span[0]!),
    ),
    restore: values.restore,
  );
}

final _fenceLine = RegExp(r'^( {0,3})(`{3,}|~{3,})(.*)$', multiLine: true);
final _tickRuns = RegExp(r'`+');

Iterable<
  ({int start, int end, int bodyStart, int bodyEnd, int indent, bool block})
>
editableCodeSpans(String text) sync* {
  if (!text.contains('`') && !text.contains('~~~')) return;
  RegExpMatch? opening;
  var cursor = 0;
  for (final line in _fenceLine.allMatches(text)) {
    final mark = line[2]!;
    if (opening == null) {
      if (mark[0] != '`' || !line[3]!.contains('`')) opening = line;
      continue;
    }
    final fence = opening[2]!;
    if (mark[0] != fence[0] ||
        mark.length < fence.length ||
        line[3]!.trim().isNotEmpty) {
      continue;
    }
    yield* _inlineSpans(text, cursor, opening.start);
    final start = opening.end + 1;
    yield (
      start: opening.start,
      end: line.end,
      bodyStart: start,
      bodyEnd: line.start > start ? line.start - 1 : start,
      indent: opening[1]!.length,
      block: true,
    );
    cursor = line.end;
    opening = null;
  }
  yield* _inlineSpans(text, cursor, text.length);
}

Iterable<
  ({int start, int end, int bodyStart, int bodyEnd, int indent, bool block})
>
_inlineSpans(String text, int start, int end) sync* {
  final runs = _tickRuns.allMatches(text.substring(start, end)).toList();
  for (final (a, b) in _pairedRuns(runs)) {
    yield (
      start: start + a.start,
      end: start + b.end,
      bodyStart: start + a.end,
      bodyEnd: start + b.start,
      indent: 0,
      block: false,
    );
  }
}

Iterable<(RegExpMatch, RegExpMatch)> _pairedRuns(List<RegExpMatch> runs) sync* {
  final nextByLength = <int, int>{};
  final nextRun = List<int?>.filled(runs.length, null);
  for (var i = runs.length - 1; i >= 0; i--) {
    final length = runs[i].end - runs[i].start;
    nextRun[i] = nextByLength[length];
    nextByLength[length] = i;
  }
  for (var index = 0; index < runs.length; index++) {
    final opening = runs[index];
    final closing = nextRun[index];
    if (closing == null) continue;
    yield (opening, runs[closing]);
    index = closing;
  }
}

({String text, String Function(String) restore}) protectMarkdownCode(
  String source, {
  bool inline = true,
  String Function(String)? encodeLiteral,
  bool texSafeToken = false,
}) {
  final tokenStart = texSafeToken ? tableCodeTokenStart : markdownTokenStart;
  var prefix = '${tokenStart}CODE';
  while (source.contains(prefix)) {
    prefix += tokenStart;
  }
  // A fenced block can be temporarily hidden from the inline pass.
  final values = MarkdownPlaceholders(
    prefix,
    texSafeToken ? '\u2421' : (inline ? '\uE111' : '\uE113'),
  );

  String save(String value) => values.save(
    value.isNotEmpty && encodeLiteral != null ? encodeLiteral(value) : value,
  );

  final lines = source.replaceAll(RegExp(r'\r\n?'), '\n').split('\n');
  final output = <String>[];
  for (var index = 0; index < lines.length; index++) {
    final line = lines[index];
    final opening = _fenceLine.firstMatch(line);
    final fence = opening?[2];
    if (fence == null || (fence[0] == '`' && opening![3]!.contains('`'))) {
      output.add(line);
      continue;
    }
    final indent = opening![1]!.length;
    final body = <String>[];
    var end = index + 1;
    for (; end < lines.length; end++) {
      final current = lines[end];
      final closing = RegExp(r'^ {0,3}(`{3,}|~{3,})[ \t]*$')
          .firstMatch(current)?[1];
      if (closing != null &&
          closing[0] == fence[0] &&
          closing.length >= fence.length) {
        break;
      }
      final leading = RegExp(r'^ *').firstMatch(current)![0]!.length;
      body.add(current.substring(indent < leading ? indent : leading));
    }
    index = end;
    output.add(save(body.where((line) => line.trim().isNotEmpty).join('\n')));
  }
  final joined = output.join('\n');
  final result = StringBuffer();
  var cursor = 0;
  final runs = inline ? _tickRuns.allMatches(joined).toList() : <RegExpMatch>[];
  for (final (opening, closing) in _pairedRuns(runs)) {
    var value = joined
        .substring(opening.end, closing.start)
        .replaceAll('\n', ' ');
    if (value.startsWith(' ') &&
        value.endsWith(' ') &&
        value.trim().isNotEmpty) {
      value = value.substring(1, value.length - 1);
    }
    result.write(joined.substring(cursor, opening.start));
    result.write(save(value));
    cursor = closing.end;
  }
  result.write(joined.substring(cursor));
  return (text: result.toString(), restore: values.restore);
}

/// True when `(...)` after `[...]` looks like a Markdown link target rather
/// than a parenthesized question number or math factor such as `(7)` or `(x+1)`.
bool isMarkdownLinkDestination(String destination) {
  var target = destination.trim();
  if (target.isEmpty) return false;
  if (target.startsWith('<') && target.endsWith('>') && target.length > 2) {
    target = target.substring(1, target.length - 1).trim();
  }
  final titleBreak =
      RegExp(r'''\s+(?:"[^"]*"|'[^']*')\s*$''').firstMatch(target);
  if (titleBreak != null) {
    target = target.substring(0, titleBreak.start).trim();
  }
  if (target.isEmpty || RegExp(r'\s').hasMatch(target)) return false;
  if (RegExp(
    r'^(?:(?:https?|ftp)://|mailto:|tel:|data:|img:|www\.|#|\.{1,2}/|/)',
    caseSensitive: false,
  ).hasMatch(target)) {
    return true;
  }
  if (RegExp(r'[\\/]').hasMatch(target)) {
    return RegExp(
          r'(?:^|[\\/])[^\\/\s]+\.[a-zA-Z][a-zA-Z0-9]{0,9}(?:[?#].*)?$',
        ).hasMatch(target) ||
        RegExp(r'^[a-zA-Z0-9_.-]{2,}/').hasMatch(target);
  }
  return RegExp(
    r'^[^\s()]+?\.[a-zA-Z][a-zA-Z0-9]{0,9}(?:[?#].*)?$',
  ).hasMatch(target);
}

String stripMarkdownLinks(String source) {
  final output = StringBuffer();
  final closes = <int, int>{};
  final stack = <int>[];
  for (var i = 0; i < source.length; i++) {
    if (source[i] == r'\') {
      i++;
      continue;
    }
    if (source[i] == '\n') {
      stack.clear();
    } else if (source[i] == '(') {
      stack.add(i);
    } else if (source[i] == ')' && stack.isNotEmpty) {
      closes[stack.removeLast()] = i + 1;
    }
  }
  var cursor = 0;
  for (final match in RegExp(r'(!?)\[([^\]\n]*)\]\(').allMatches(source)) {
    if (match.start < cursor) continue;
    final end = closes[match.end - 1];
    if (end == null) continue;
    final isImage = match[1] == '!';
    final dest = source.substring(match.end, end - 1);
    if (!isImage && !isMarkdownLinkDestination(dest)) continue;
    output.write(source.substring(cursor, match.start));
    output.write(match[2]);
    cursor = end;
  }
  output.write(source.substring(cursor));
  return output.toString();
}

/// Valid transport frames, with their original and decoded payload boundaries.
Iterable<({int start, int end, int bodyStart, int bodyEnd, String body})>
preparedCodeSpans(String text) sync* {
  for (final span in _preparedCode.allMatches(text)) {
    final start = span.start + preparedCodeOpen.length;
    final end = span.end - preparedCodeClose.length;
    yield (
      start: span.start,
      end: span.end,
      bodyStart: start,
      bodyEnd: end,
      body: text
          .substring(start, end)
          .replaceAll(preparedCodeSeparator * 2, preparedCodeSeparator),
    );
  }
}

int preparedSeparatorCount(String text) =>
    preparedCodeSeparator.allMatches(text).length;

/// Split at code boundaries before looking for image references. Offsets always
/// refer to the caller's original string, including in the editable Markdown.
Iterable<({int start, int end})> illustrationTextRanges(String text) sync* {
  Iterable<({int start, int end})> plain(int from, int to) sync* {
    var cursor = from;
    for (final code in editableCodeSpans(text.substring(from, to))) {
      if (cursor < from + code.start) {
        yield (start: cursor, end: from + code.start);
      }
      cursor = from + code.end;
    }
    if (cursor < to) yield (start: cursor, end: to);
  }

  var cursor = 0;
  for (final frame in _preparedCode.allMatches(text)) {
    yield* plain(cursor, frame.start);
    cursor = frame.end;
  }
  yield* plain(cursor, text.length);
}
