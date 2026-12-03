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
const _literalSeparator = '\u2063';
const _literalOpen = '\u2063\u2060';
const _literalClose = '\u2063\u2064';
final _preparedCode = RegExp(
  '$_literalOpen(?:[^$_literalSeparator]|'
  '$_literalSeparator$_literalSeparator)*$_literalClose',
);

String encodePreparedCode(String value) =>
    '$_literalOpen${value.replaceAll(_literalSeparator, _literalSeparator * 2)}$_literalClose';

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

({String text, String Function(String) restore}) protectMarkdownCode(
  String source, {
  bool inline = true,
  String Function(String)? encodeLiteral,
  bool texSafeToken = false,
  bool preserveCodeEdits = false,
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
    final opening = RegExp(r'^( {0,3})(`{3,}|~{3,})(.*)$').firstMatch(line);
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
    if (preserveCodeEdits && end == lines.length) {
      output.addAll(lines.skip(index));
      break;
    }
    index = end;
    final kept = preserveCodeEdits
        ? body
        : body.where((line) => line.trim().isNotEmpty);
    output.add(save(kept.join('\n')));
  }
  final joined = output.join('\n');
  final result = StringBuffer();
  final runs = inline
      ? RegExp(r'`+').allMatches(joined).toList()
      : <RegExpMatch>[];
  final nextByLength = <int, int>{};
  final nextRun = List<int?>.filled(runs.length, null);
  for (var i = runs.length - 1; i >= 0; i--) {
    final length = runs[i].end - runs[i].start;
    nextRun[i] = nextByLength[length];
    nextByLength[length] = i;
  }
  var cursor = 0;
  for (var index = 0; index < runs.length; index++) {
    final opening = runs[index];
    final closing = nextRun[index];
    if (closing == null) continue;
    var value = joined
        .substring(opening.end, runs[closing].start)
        .replaceAll('\n', ' ');
    if (value.startsWith(' ') &&
        value.endsWith(' ') &&
        value.trim().isNotEmpty) {
      value = value.substring(1, value.length - 1);
    }
    result.write(joined.substring(cursor, opening.start));
    result.write(save(value));
    cursor = runs[closing].end;
    index = closing;
  }
  result.write(joined.substring(cursor));
  return (text: result.toString(), restore: values.restore);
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
  for (final match in RegExp(r'!?\[([^\]\n]*)\]\(').allMatches(source)) {
    if (match.start < cursor) continue;
    final end = closes[match.end - 1];
    if (end == null) continue;
    output.write(source.substring(cursor, match.start));
    output.write(match[1]);
    cursor = end;
  }
  output.write(source.substring(cursor));
  return output.toString();
}

/// Valid transport frames, with their original and decoded payload boundaries.
Iterable<({int start, int end, int bodyStart, int bodyEnd, String body})>
preparedCodeSpans(String text) sync* {
  for (final span in _preparedCode.allMatches(text)) {
    final start = span.start + _literalOpen.length;
    final end = span.end - _literalClose.length;
    yield (
      start: span.start,
      end: span.end,
      bodyStart: start,
      bodyEnd: end,
      body: text
          .substring(start, end)
          .replaceAll(_literalSeparator * 2, _literalSeparator),
    );
  }
}

int preparedSeparatorCount(String text) =>
    _literalSeparator.allMatches(text).length;
