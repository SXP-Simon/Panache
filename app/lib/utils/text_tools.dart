import 'algorithm_latex.dart';
import 'document_latex.dart';
import 'math_environment_latex.dart';
import 'math_segments.dart';
import 'image_data.dart';
import 'image_markers.dart';
import 'inference_latex.dart';
import 'markdown_literals.dart';
import 'tensor_latex.dart';
import 'verb_literal.dart';

// Single-pass left-to-right protection ("first open wins") for inline backtick
// spans and top-level non-math `\verb` / `\verb*` literals. Math and safe
// literal segments protect embedded `\verb` spans from being rewritten.
({String text, String Function(String) restore}) _protectInlineCodeAndVerbs(
  String source, {
  String Function(String)? encodeLiteral,
  bool texSafeToken = false,
}) {
  if (!source.contains('`') && !source.contains(r'\verb')) {
    return (text: source, restore: (value) => value);
  }
  final tokenStart = texSafeToken ? tableCodeTokenStart : markdownTokenStart;
  var prefix = '${tokenStart}CODE';
  while (source.contains(prefix)) {
    prefix += tokenStart;
  }
  final values = MarkdownPlaceholders(
    prefix,
    texSafeToken ? '\u2421' : '\uE111',
  );
  String save(String value) => values.save(
    value.isNotEmpty && encodeLiteral != null ? encodeLiteral(value) : value,
  );

  // Track exact math/safe-literal spans so `\verb` inside formulas stays raw.
  final mathRanges = source.contains(r'\verb')
      ? <({int start, int end})>[
          for (final segment in scanMathSegments(source))
            if (segment.math || segment.safeMathLiteral)
              (start: segment.start, end: segment.end),
        ]
      : const <({int start, int end})>[];

  final out = StringBuffer();
  final unmatchedLengths = <int>{};
  var rangeIndex = 0;
  var cursor = 0;
  while (cursor < source.length) {
    while (rangeIndex < mathRanges.length &&
        mathRanges[rangeIndex].end <= cursor) {
      rangeIndex++;
    }
    final active =
        rangeIndex < mathRanges.length &&
            cursor >= mathRanges[rangeIndex].start &&
            cursor < mathRanges[rangeIndex].end
        ? mathRanges[rangeIndex]
        : null;
    final ch = source.codeUnitAt(cursor);
    if (ch == 92) {
      // '\'
      final verb = matchVerbLiteral(source, cursor);
      if (verb != null) {
        out.write(active != null ? source.substring(cursor, verb.end) : save(verb.body));
        cursor = verb.end;
        continue;
      }
      out.writeCharCode(ch);
      cursor++;
      continue;
    }
    if (ch == 96) {
      // '`'
      var openEnd = cursor + 1;
      while (openEnd < source.length && source.codeUnitAt(openEnd) == 96) {
        openEnd++;
      }
      final length = openEnd - cursor;
      var closeStart = -1;
      if (!unmatchedLengths.contains(length)) {
        var scan = openEnd;
        while (scan < source.length) {
          final nextTick = source.indexOf('`', scan);
          if (nextTick < 0) break;
          var runEnd = nextTick + 1;
          while (runEnd < source.length && source.codeUnitAt(runEnd) == 96) {
            runEnd++;
          }
          if (runEnd - nextTick == length) {
            closeStart = nextTick;
            break;
          }
          scan = runEnd;
        }
        if (closeStart < 0) unmatchedLengths.add(length);
      }
      if (closeStart >= 0) {
        var body = source.substring(openEnd, closeStart).replaceAll('\n', ' ');
        if (body.startsWith(' ') &&
            body.endsWith(' ') &&
            body.trim().isNotEmpty) {
          body = body.substring(1, body.length - 1);
        }
        out.write(save(body));
        cursor = closeStart + length;
        continue;
      }
      out.write(source.substring(cursor, openEnd));
      cursor = openEnd;
      continue;
    }
    out.writeCharCode(ch);
    cursor++;
  }
  return (text: out.toString(), restore: values.restore);
}

String expandImages(String text, Map<String, String> images) {
  if (images.isEmpty || !text.contains('![')) return text;
  return _outsideCode(text, (plain) => _expandImages(plain, images));
}

String _expandImages(String text, Map<String, String> images) {
  var result = text.replaceAllMapped(
    RegExp(r'!\[(插图[ \t]*[#:_-]?[ \t]*(\d+)(?:\|[^\]]+)?)\](?!\()'),
    (m) => images[m[2]] == null ? m[0]! : '\n![${m[1]}](${images[m[2]]})\n',
  );
  result = result.replaceAllMapped(
    RegExp(r'!\[([^\]]*)\]\(img:?_?(\d+)\)'),
    (m) => images[m[2]] == null ? m[0]! : '\n![${m[1]}](${images[m[2]]})\n',
  );
  return result;
}

String _replaceEmbeddedImages(
  String text,
  String? Function(RegExpMatch match, int end) replacement,
) {
  final opening = RegExp(r'!\[([^\]]*)\]\((data:image/[^;)\s]+;base64,)');
  final result = StringBuffer();
  var cursor = 0;
  for (final match in opening.allMatches(text)) {
    if (match.start < cursor) continue;
    final end = text.indexOf(')', match.end);
    if (end < 0) break;
    final value = replacement(match, end);
    if (value == null) continue;
    result
      ..write(text.substring(cursor, match.start))
      ..write(value);
    cursor = end + 1;
  }
  if (cursor == 0) return text;
  result.write(text.substring(cursor));
  return result.toString();
}

String collapseImages(String text, Map<String, String> images) =>
    !text.contains('data:image/')
    ? text
    : _outsideCode(
        text,
        (plain) => _replaceEmbeddedImages(plain, (match, end) {
          final payload = compactImagePayload(plain.substring(match.end, end));
          if (payload == null) return null;
          final data = '${match[2]}$payload';
          final existing = images.entries
              .where((e) => e.value == data)
              .firstOrNull;
          final id = existing?.key ?? nextIllustrationId(images, text);
          images[id] = data;
          final alt = match[1]!;
          final scale = alt.contains('|') ? '|${alt.split('|').last}' : '';
          return '![插图 $id$scale]';
        }),
      );

String _outsideCode(String text, String Function(String) transform) {
  final output = StringBuffer();
  var cursor = 0;
  for (final range in illustrationTextRanges(text)) {
    output.write(text.substring(cursor, range.start));
    output.write(transform(text.substring(range.start, range.end)));
    cursor = range.end;
  }
  output.write(text.substring(cursor));
  return output.toString();
}

// Literal ranges from the shared scanner keep their original spelling unless replaced.
String _replaceSegments(
  String text,
  String? Function(String, MathSegment) replacement,
) {
  final out = StringBuffer();
  var cursor = 0;
  for (final segment in scanMathSegments(text)) {
    final value = replacement(text.substring(segment.start, segment.end), segment);
    if (value == null) continue;
    out.write(text.substring(cursor, segment.start));
    out.write(value);
    cursor = segment.end;
  }
  if (cursor == 0) return text;
  out.write(text.substring(cursor));
  return out.toString();
}

final _diagramSource = RegExp(r'\\begin\{(?:circuitikz|tikzcd|tikzpicture)\}');

// Exclude CJK Lo characters so prose like *说明* still cleans as emphasis,
// while covering Latin, Greek, math alphanumerics, letterlike symbols, digits,
// combining marks, and Unicode super/subscripts.
const _nonCjkWord =
    r'\p{Lu}\p{Ll}\p{Lt}\p{Lm}\p{Nd}_\u00B2\u00B3\u00B9\u2070-\u209F\u2100-\u214F';
final _singleStarEmphasis = RegExp(
  '(^|(?<![$_nonCjkWord\'\\p{M}\\)\\]}⟩〛⟧⟫⌉⌋⌝⌟|‖′″‴⁗°\\uE102\\uE132])\'|'
  '[^$_nonCjkWord*\'\\p{M}\\)\\]}⟩〛⟧⟫⌉⌋⌝⌟|‖′″‴⁗°\\uE102\\uE132])'
  '\\*([^\\s*][^*\\n]*?)\\*(?=[^$_nonCjkWord*]|\$)',
  unicode: true,
);
final _mathScriptBase = RegExp(
  r'[\p{L}\p{N}\p{M}\p{Sm}\p{So}\u00B2\u00B3\u00B9\u2070-\u209F\u2100-\u214F'
  r')\]\}⟩〛⟧⟫⌉⌋⌝⌟|‖′″‴⁗°\uE101\uE111\uE131\u2060\u2064]',
  unicode: true,
);

bool _hasMathScriptBase(String source, int index) {
  while (index > 0 && source.codeUnitAt(index - 1) == 0x27) {
    index--;
  }
  if (index <= 0) return false;
  final cu = source.codeUnitAt(index - 1);
  var prevStart = index - 1;
  if (cu >= 0xDC00 && cu <= 0xDFFF && index >= 2) {
    final high = source.codeUnitAt(index - 2);
    if (high >= 0xD800 && high <= 0xDBFF) prevStart = index - 2;
  }
  final prev = source.substring(prevStart, index);
  return prev != '_' && _mathScriptBase.hasMatch(prev);
}

// Protect Panache explicit scripts (`_(...)`, `^(...)`, `^*`, `_*`, `^{*}`,
// `_{*}`, and staggered `\u2060` anchors) in O(N) time before Markdown emphasis removal.
String _protectMathScripts(String source, String Function(String) save) {
  if (!source.contains('_') && !source.contains('^')) return source;
  final closes = <int, int>{};
  final stack = <int>[];
  for (var i = 0; i < source.length; i++) {
    final ch = source[i];
    if (ch == r'\') {
      if (i + 1 < source.length && source[i + 1] != '\n') i++;
      continue;
    }
    if (ch == '\n') {
      stack.clear();
    } else if (ch == '(') {
      stack.add(i);
    } else if (ch == ')' && stack.isNotEmpty) {
      closes[stack.removeLast()] = i;
    }
  }
  final out = StringBuffer();
  var cursor = 0;
  for (var i = 0; i < source.length; i++) {
    final ch = source[i];
    if ((ch != '^' && ch != '_') || !_hasMathScriptBase(source, i)) continue;
    final next = i + 1 < source.length ? source[i + 1] : '';
    var matchEnd = -1;
    if (next == '*' && (i + 2 >= source.length || source[i + 2] != '*')) {
      matchEnd = i + 2;
    } else if (next == '{' && source.startsWith('{*}', i + 1)) {
      matchEnd = i + 4;
    } else if (next == '{' && i > 0 && source.codeUnitAt(i - 1) == 0x2060) {
      matchEnd = i + 2;
    } else if (next == '(') {
      final close = closes[i + 1];
      if (close != null && close > i + 2) {
        final closedAsItalic =
            ch == '_' &&
            close + 1 < source.length &&
            source[close + 1] == '_' &&
            (close + 2 >= source.length ||
                (source[close + 2] != '(' && source[close + 2] != '{'));
        if (!closedAsItalic) matchEnd = close + 1;
      }
    }
    if (matchEnd > i) {
      out
        ..write(source.substring(cursor, i))
        ..write(save(source.substring(i, matchEnd)));
      cursor = matchEnd;
      i = matchEnd - 1;
    }
  }
  if (cursor == 0) return source;
  out.write(source.substring(cursor));
  return out.toString();
}

String cleanMarkdown(
  String text, {
  String tableMode = 'latex',
  bool english = false,
  String Function(String)? transformMath,
  bool carryLiteralCode = false,
}) {
  const quotedStart = '$markdownTokenStart\uFDD1';
  const quotedTableStart = '$tableCodeTokenStart\u2421';
  var s = text
      .replaceAll(markdownTokenStart, quotedStart)
      .replaceAll(tableCodeTokenStart, quotedTableStart)
      .replaceAll('\r\n', '\n')
      .replaceAll('\r', '\n');
  final preparedCode = protectPreparedCode(s);
  s = preparedCode.text;
  String encodeLiteral(String value) =>
      encodePreparedCode(preparedCode.restore(value));
  final code = protectMarkdownCode(
    s,
    inline: false,
    encodeLiteral: carryLiteralCode ? encodeLiteral : null,
  );
  s = code.text;
  final algPrefixes = MarkdownPlaceholders(
    '${markdownTokenStart}HWALG',
    '\uE101',
  );
  final docBullets = MarkdownPlaceholders(
    '${markdownTokenStart}HWBUL',
    '\uE101',
  );
  if (transformMath != null) {
    s = normalizeAlgorithmLatex(s, protectLinePrefix: algPrefixes.save);
    s = normalizeDocumentLatex(s, protectListMarker: docBullets.save);
  }
  final protected = MarkdownPlaceholders('${markdownTokenStart}HW', '\uE101');
  final mathScripts = MarkdownPlaceholders(
    '${markdownTokenStart}HWSCRIPT',
    '\uE102',
  );

  // A diagram can contain pipes and Markdown-looking labels. Mask its entire
  // source before table recognition so an unsupported diagram stays editable.
  s = _replaceSegments(
    s,
    (source, _) =>
        !source.startsWith('`') && _diagramSource.hasMatch(source)
        ? protected.save(source)
        : null,
  );

  // Hide code and top-level `\verb` before converting tables so cells keep the same literal boundary.
  final earlyCode = carryLiteralCode
      ? _protectInlineCodeAndVerbs(
          s,
          encodeLiteral: encodeLiteral,
          texSafeToken: true,
        )
      : null;
  s = earlyCode?.text ?? s;
  if (tableMode == 'latex') {
    s = _convertMarkdownTables(s, protected.save);
  }

  var hasCopiedMath = false;
  s = _replaceSegments(s, (source, segment) {
    if (segment.math && source.startsWith(r'\\')) hasCopiedMath = true;
    // Links and images retain the existing Markdown extraction rules.
    if (source.startsWith('![') ||
        source.startsWith('[') ||
        source.startsWith('`') ||
        (!segment.math &&
            source.startsWith(r'\verb') &&
            matchVerbLiteral(source, 0)?.end == source.length)) {
      return null;
    }
    final fenced = RegExp(r'^(`{3,}|~{3,})[^\n]*\n([\s\S]*?)\1$')
        .firstMatch(source);
    return protected.save(fenced?[2] ?? source);
  });
  final bodyCode = earlyCode ?? _protectInlineCodeAndVerbs(s);
  if (earlyCode == null) s = bodyCode.text;
  final inferenceProtected = MarkdownPlaceholders(
    '${markdownTokenStart}HWINF',
    '\uE101',
  );
  final bareMath = StringBuffer();
  var cursor = 0;
  for (final match in RegExp(r'\\left\b').allMatches(s)) {
    if (match.start < cursor) continue;
    final end = bareDelimiterEnd(s, match.start);
    if (end <= match.start) continue;
    bareMath.write(s.substring(cursor, match.start));
    bareMath.write(protected.save(s.substring(match.start, end)));
    cursor = end;
  }
  bareMath.write(s.substring(cursor));
  var unprotectedImages = bareMath.toString();
  final bareInference = StringBuffer();
  cursor = 0;
  for (final match in RegExp(r'\\(?:inferrule|infer)(?![A-Za-z])')
      .allMatches(unprotectedImages)) {
    if (match.start < cursor) continue;
    final end = bareInferenceSpanEnd(unprotectedImages, match.start);
    if (end == null || end <= match.start) continue;
    bareInference.write(unprotectedImages.substring(cursor, match.start));
    bareInference.write(
      inferenceProtected.save(unprotectedImages.substring(match.start, end)),
    );
    cursor = end;
  }
  bareInference.write(unprotectedImages.substring(cursor));
  unprotectedImages = bareInference.toString();
  final bareTensor = StringBuffer();
  cursor = 0;
  for (final match in RegExp(r'\\(?:tensor|indices)(?![A-Za-z])')
      .allMatches(unprotectedImages)) {
    if (match.start < cursor) continue;
    final end = ctanTensorOrIndicesEnd(unprotectedImages, match.start);
    if (end == null || end <= match.start) continue;
    bareTensor.write(unprotectedImages.substring(cursor, match.start));
    bareTensor.write(protected.save(unprotectedImages.substring(match.start, end)));
    cursor = end;
  }
  bareTensor.write(unprotectedImages.substring(cursor));
  unprotectedImages = bareTensor.toString().replaceAllMapped(
    RegExp(r'\{\}[_^]'),
    (match) => protected.save(match[0]!),
  );
  s = _replaceEmbeddedImages(
    unprotectedImages,
    (match, end) =>
        protected.save(unprotectedImages.substring(match.start, end + 1)),
  );
  s = s.replaceAllMapped(
    RegExp(
      r'!\[[^\]]*\]\(img:?_?\d+\)|!\[插图(?:[ \t]*[#:_-]?[ \t]*\d+)?(?:\|[^\]]+)?\](?!\()',
    ),
    (m) {
      return protected.save(m[0]!);
    },
  );
  s = s.replaceFirst(
    RegExp(r'^---[ \t]*\n(?=[ \t]*[\w-]+[ \t]*:)[\s\S]*?\n---[ \t]*(?:\n|$)'),
    '',
  );
  s = s
      .replaceAll(RegExp(r'<!--[\s\S]*?-->'), '')
      .replaceAll(RegExp(r'<br\s*/?>', caseSensitive: false), '\n');
  s = s
      .replaceAll(RegExp(r'<hr\s*/?>', caseSensitive: false), '\n---\n')
      .replaceAll(
        RegExp(
          r'''</?(?:p|div|span|strong|em|b|i|u|s|del|strike|sub|sup|pre|code|blockquote|ul|ol|li|h[1-6]|table|thead|tbody|tr|td|th)(?:\s+(?:class|id|style|title|lang|dir)\s*=\s*(?:"[^"]*"|'[^']*'|[^\s<>]+))*\s*/?>''',
          caseSensitive: false,
        ),
        '',
      );
  s = s.replaceAllMapped(RegExp(r'~~~[^\n]*\n([\s\S]*?)~~~'), (m) => m[1]!);
  s = stripMarkdownLinks(s);
  s = s.replaceAll(RegExp(r'&#(?:x0*20|0*32);', caseSensitive: false), ' ');
  final beforeEscaped = s;
  s = s.replaceAllMapped(
    RegExp(r'^([ \t]*\d{1,9})\\\.(?=[ \t])', multiLine: true),
    (m) => '${m[1]}.',
  );
  s = s.replaceAllMapped(
    RegExp(r'^([ \t]*)\\(#{1,6})(?=[ \t])', multiLine: true),
    (m) => '${m[1]}${m[2]}',
  );
  for (final (escaped, plain) in [
    (r'\*\*\*', '***'),
    (r'\_\_\_', '___'),
    (r'\*\*', '**'),
    (r'\_\_', '__'),
  ]) {
    s = _replacePairedUnescaped(s, escaped, plain, singleLine: true);
  }
  final hasEscapedMarkdown = s != beforeEscaped;
  if (hasCopiedMath || hasEscapedMarkdown) {
    // Chat exports also escape hard line breaks alongside escaped Markdown or math.
    // At this point math, code, paths and embedded images are masked.
    s = s.replaceAllMapped(
      RegExp(r'\\(?=\n|$)'),
      (m) => _hasEvenSlashes(s, m.start) ? '' : m[0]!,
    );
  }
  s = _protectMathScripts(s, mathScripts.save);
  s = _cleanLines(s, tableMode, english);
  for (final marker in ['***', '___', '**', '__', '~~', '==']) {
    s = _stripPairedMarker(s, marker);
  }
  s = _stripSingleEmphasis(s, '*');
  s = _stripSingleEmphasis(s, '_');
  // Unescape Markdown literal \*; unescape \_ only where it cannot become a bare TeX subscript.
  s = s.replaceAllMapped(
    RegExp(r'\\\*'),
    (m) => _hasEvenSlashes(s, m.start) ? '*' : m[0]!,
  );
  s = s.replaceAllMapped(RegExp(r'\\_'), (m) {
    if (!_hasEvenSlashes(s, m.start)) return m[0]!;
    final before =
        m.start > 0 && RegExp(r'[a-zA-Z0-9]').hasMatch(s[m.start - 1]);
    final after =
        m.end < s.length &&
        RegExp(r'^(?:\{|\\[a-zA-Z]+|[a-zA-Z0-9]|[+-])')
            .hasMatch(s.substring(m.end));
    return (before && after) ? r'\_' : '_';
  });
  s = protected.restore(inferenceProtected.restore(mathScripts.restore(s)));
  s = _trimKeepIdeographic(
    s
        .split('\n')
        .where((line) => line.trim().isNotEmpty && line.trim() != '---')
        .join('\n'),
  );
  // Keep literal code masked until both cleanup stages have finished.
  if (transformMath != null) {
    s = _trimKeepIdeographic(
      transformMath(s)
          .split('\n')
          .where((line) => line.trim().isNotEmpty)
          .join('\n'),
    );
  }
  s = docBullets.restore(algPrefixes.restore(s));
  return preparedCode
      .restore(code.restore(bodyCode.restore(s)))
      .replaceAll(quotedStart, markdownTokenStart)
      .replaceAll(quotedTableStart, tableCodeTokenStart);
}

String _trimKeepIdeographic(String value) {
  var start = 0;
  while (start < value.length) {
    final ch = value[start];
    if (ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r') {
      start++;
    } else {
      break;
    }
  }
  var end = value.length;
  while (end > start) {
    final ch = value[end - 1];
    if (ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r') {
      end--;
    } else {
      break;
    }
  }
  return value.substring(start, end);
}

bool _hasEvenSlashes(String text, int index) {
  var count = 0;
  while (index > 0 && text[--index] == r'\') {
    count++;
  }
  return count.isEven;
}

// Replace non-empty paired tokens whose opening and closing slashes are unescaped.
String _replacePairedUnescaped(
  String text,
  String marker,
  String replacement, {
  bool singleLine = true,
}) {
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < text.length) {
    final open = text.indexOf(marker, cursor);
    if (open < 0) break;
    if (!_hasEvenSlashes(text, open)) {
      out.write(text.substring(cursor, open + 1));
      cursor = open + 1;
      continue;
    }
    var search = open + marker.length;
    var close = -1;
    while (search < text.length) {
      final candidate = text.indexOf(marker, search);
      if (candidate < 0) break;
      if (singleLine && text.substring(open, candidate).contains('\n')) break;
      if (candidate > open + marker.length &&
          _hasEvenSlashes(text, candidate)) {
        close = candidate;
        break;
      }
      search = candidate + 1;
    }
    if (close < 0) {
      out.write(text.substring(cursor, open + marker.length));
      cursor = open + marker.length;
      continue;
    }
    out
      ..write(text.substring(cursor, open))
      ..write(replacement)
      ..write(text.substring(open + marker.length, close))
      ..write(replacement);
    cursor = close + marker.length;
  }
  out.write(text.substring(cursor));
  return out.toString();
}

String _stripPairedMarker(String text, String marker) =>
    _replacePairedUnescaped(text, marker, '');

String _prevChar(String text, int index) {
  final cu = text.codeUnitAt(index - 1);
  if (cu >= 0xDC00 && cu <= 0xDFFF && index >= 2) {
    final high = text.codeUnitAt(index - 2);
    if (high >= 0xD800 && high <= 0xDBFF) {
      return text.substring(index - 2, index);
    }
  }
  return text[index - 1];
}

String _nextChar(String text, int index) {
  final cu = text.codeUnitAt(index);
  if (cu >= 0xD800 && cu <= 0xDBFF && index + 1 < text.length) {
    final low = text.codeUnitAt(index + 1);
    if (low >= 0xDC00 && low <= 0xDFFF) {
      return text.substring(index, index + 2);
    }
  }
  return text[index];
}

String _stripSingleEmphasis(String text, String mark) {
  final isStar = mark == '*';
  final leftBlock = RegExp(
    isStar
        ? '[$_nonCjkWord*\'\\p{M}\\)\\]}⟩〛⟧⟫⌉⌋⌝⌟|‖′″‴⁗°\\uE102\\uE132]'
        : '[$_nonCjkWord\'\\p{M}′″‴⁗°]',
    unicode: true,
  );
  final leftBeforeQuote = RegExp(
    isStar
        ? '[$_nonCjkWord\'\\p{M}\\)\\]}⟩〛⟧⟫⌉⌋⌝⌟|‖′″‴⁗°\\uE102\\uE132]'
        : '[$_nonCjkWord\'\\p{M}′″‴⁗°]',
    unicode: true,
  );
  final rightBlock = RegExp(
    isStar ? '[$_nonCjkWord*]' : '[$_nonCjkWord]',
    unicode: true,
  );
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < text.length) {
    final open = text.indexOf(mark, cursor);
    if (open < 0) break;
    var prevOk = open == 0;
    if (!prevOk) {
      final prev = _prevChar(text, open);
      if (prev == "'") {
        final beforeQuote = open - prev.length;
        prevOk =
            beforeQuote == 0 ||
            !leftBeforeQuote.hasMatch(_prevChar(text, beforeQuote));
      } else {
        prevOk = !leftBlock.hasMatch(prev);
      }
    }
    final next = open + 1 < text.length ? text[open + 1] : '';
    final startOk =
        next.isNotEmpty &&
        next != '\n' &&
        next.trim().isNotEmpty &&
        next != mark;
    if (!prevOk || !startOk || !_hasEvenSlashes(text, open)) {
      out.write(text.substring(cursor, open + 1));
      cursor = open + 1;
      continue;
    }
    var search = open + 1;
    var close = -1;
    while (search < text.length) {
      final candidate = text.indexOf(mark, search);
      if (candidate < 0 || text.substring(open, candidate).contains('\n')) {
        break;
      }
      final afterOk =
          candidate + 1 >= text.length ||
          !rightBlock.hasMatch(_nextChar(text, candidate + 1));
      final innerLast = text[candidate - 1];
      if (candidate > open + 1 &&
          innerLast.trim().isNotEmpty &&
          afterOk &&
          _hasEvenSlashes(text, candidate)) {
        close = candidate;
        break;
      }
      search = candidate + 1;
    }
    if (close < 0) {
      out.write(text.substring(cursor, open + 1));
      cursor = open + 1;
      continue;
    }
    out
      ..write(text.substring(cursor, open))
      ..write(text.substring(open + 1, close));
    cursor = close + 1;
  }
  out.write(text.substring(cursor));
  return out.toString();
}

String _cleanLines(String source, String tableMode, bool english) {
  final output = <String>[], table = <String>[];
  void flush() {
    if (table.isEmpty) return;
    output.addAll(_formatTable(table, tableMode, english));
    table.clear();
  }

  var listContinuation = false;
  for (var line in source.split('\n')) {
    if (tableMode != 'latex' && RegExp(r'^\s*\|.*\|\s*$').hasMatch(line)) {
      table.add(line);
      continue;
    }
    flush();
    if (line.trim().isEmpty) listContinuation = false;
    final mathSignLine = RegExp(
      '^[ \\t]*[+-][ \\t]+(?:\\\\|${RegExp.escape(markdownTokenStart)}HW)',
    ).hasMatch(line);
    final listItem =
        !mathSignLine && RegExp(r'^[ \t]*(?:>[ \t]*)*[-*+][ \t]+').hasMatch(line);
    if (listItem) listContinuation = true;
    if (listContinuation && RegExp(r'^[ \t]+').hasMatch(line)) {
      line = line.trimLeft();
    } else if (!listItem && !RegExp(r'^[ \t]*>').hasMatch(line)) {
      listContinuation = false;
    }
    if (!line.trimLeft().startsWith('>>>')) {
      line = line.replaceFirst(RegExp(r'^[ \t]*(?:>[ \t]*)+'), '');
    }
    line = line
        .replaceFirst(RegExp(r'^\s*#{1,6}\s+'), '')
        .replaceFirst(RegExp(r'^\s*[-*+]\s+\[[ xX]\]\s+'), '');
    if (!mathSignLine) {
      line = line.replaceFirst(RegExp(r'^\s*[-*+]\s+'), '');
    }
    line = line.replaceFirst(RegExp(r'^\s*(?:\[图片\]\s*)+'), '');
    if (RegExp(r'^\s*([*_\-]\s*){3,}\s*$').hasMatch(line)) line = '---';
    output.add(line.trimRight());
  }
  flush();
  return output.join('\n');
}

Iterable<String> _formatTable(
  List<String> table,
  String tableMode,
  bool english,
) {
  final rows = table
      .where((line) => !RegExp(r'^[\s|:\-]+$').hasMatch(line))
      .map(
        (line) => line
            .trim()
            .replaceAll(RegExp(r'^\||\|$'), '')
            .split('|')
            .map((c) => c.trim())
            .toList(),
      )
      .toList();
  if (rows.isEmpty) return const [];
  if (tableMode == 'list' && rows.length > 1) return _listRows(rows, english);
  if (tableMode == 'aligned') return _alignedRows(rows);
  return rows.map((row) => row.join(tableMode == 'raw_pipe' ? ' | ' : '  '));
}

Iterable<String> _listRows(List<List<String>> rows, bool english) sync* {
  final headers = rows.first;
  for (var i = 1; i < rows.length; i++) {
    final row = rows[i];
    final fields = [
      for (var j = 1; j < row.length; j++)
        '${j < headers.length ? headers[j] : '${english ? 'Column' : '列'}${j + 1}'}: ${row[j].isEmpty ? '-' : row[j]}',
    ];
    yield '$i. ${headers.first}: ${row.first}${fields.isEmpty ? '' : ' (${fields.join('; ')})'}';
  }
}

Iterable<String> _alignedRows(List<List<String>> rows) {
  int width(String value) =>
      value.runes.fold(0, (a, b) => a + (b > 255 ? 2 : 1));
  final widths = <int>[];
  for (final row in rows) {
    for (var i = 0; i < row.length; i++) {
      final size = width(row[i]);
      if (i == widths.length) {
        widths.add(size);
      } else if (size > widths[i]) {
        widths[i] = size;
      }
    }
  }
  return rows.map(
    (r) => [
      for (var i = 0; i < r.length; i++)
        r[i] + ' ' * (widths[i] - width(r[i]) + 2),
    ].join().trimRight(),
  );
}

// Markdown 表格仅在完整分隔行后识别；不完整或超宽数据保持原文。
String _convertMarkdownTables(String source, String Function(String) protect) {
  final lines = source.split('\n');
  final output = <String>[];
  for (var i = 0; i < lines.length; i++) {
    final first = _tableCells(lines[i]);
    final separator = i + 1 < lines.length ? _tableCells(lines[i + 1]) : null;
    if (first == null ||
        separator == null ||
        first.length != separator.length ||
        !separator.every(
          (cell) => RegExp(r'^:?-{3,}:?$').hasMatch(cell.trim()),
        )) {
      output.add(lines[i]);
      continue;
    }
    final rows = <List<String>>[first];
    var end = i + 2;
    var valid = first.length <= 32;
    while (end < lines.length) {
      final row = _tableCells(lines[end]);
      if (row == null) break;
      if (row.length > first.length) valid = false;
      rows.add([...row, for (var n = row.length; n < first.length; n++) '']);
      end++;
    }
    if (rows.length > 32 ||
        rows.length < 2 ||
        lines.sublist(i, end).fold<int>(0, (sum, line) => sum + line.length) >
            16000) {
      valid = false;
    }
    if (!valid) {
      output.add(protect(lines.sublist(i, end).join('\n')));
    } else {
      final body = rows
          .map((row) => row.map(_tableLatexCell).join(' & '))
          .join(
            r' \\ \hline'
            '\n',
          );
      final latex =
          '\\[\n\\begin{array}{|${List.filled(first.length, 'c').join('|')}|}\n\\hline\n$body'
          r' \\ \hline'
          '\n\\end{array}\n\\]';
      output.add(
        protect(
          latex.length <= 16000 ? latex : lines.sublist(i, end).join('\n'),
        ),
      );
    }
    i = end - 1;
  }
  return output.join('\n');
}

// A backslash consumes the next character, even inside code. A backtick run
// must match its opening width and temporarily suspends any surrounding math.
final _tableTokens = RegExp(r'\\.|`+|[$|]', dotAll: true);

Iterable<int> _tableSeparators(String row) sync* {
  String? codeFence, mathEnd;
  var skipUntil = 0;
  for (final match in _tableTokens.allMatches(row)) {
    if (match.start < skipUntil) continue;
    final token = match[0]!;
    if (codeFence != null) {
      if (token == codeFence) codeFence = null;
      continue;
    }
    if (token.startsWith('`')) {
      codeFence = token;
      continue;
    }
    if (mathEnd != null) {
      if (token == mathEnd) mathEnd = null;
      continue;
    }
    if (token == r'\\') {
      final copied = copiedMathAt(row, match.start);
      if (copied != null) skipUntil = copied.end;
      continue;
    }
    if (token == r'\v') {
      final verb = matchVerbLiteral(row, match.start);
      if (verb != null) {
        skipUntil = verb.end;
        continue;
      }
    }
    switch (token) {
      case r'\(':
        mathEnd = r'\)';
      case r'$':
        mathEnd = token;
      case '|':
        yield match.start;
    }
  }
}

List<String>? _tableCells(String line) {
  final row = line.trim();
  if (!row.contains('|') || row.startsWith('⟦')) return null;
  final cells = <String>[];
  var start = 0;
  for (final end in _tableSeparators(row)) {
    if (end > 0) cells.add(row.substring(start, end).trim());
    start = end + 1;
  }
  if (start == 0) return null;
  if (start < row.length) cells.add(row.substring(start).trim());
  return cells.isEmpty ? null : cells;
}

String _tableLatexCell(String cell) {
  // Clean paired decorations before splitting a cell into text and formulas.
  final saved = MarkdownPlaceholders('${markdownTokenStart}CELL', '\uE131');
  final masked = _replaceSegments(cell, (source, _) => saved.save(source));
  cell = saved.restore(cleanMarkdown(masked, tableMode: 'clean'));
  final output = StringBuffer();
  var cursor = 0;
  for (final segment in scanMathSegments(cell)) {
    output.write(_tableText(cell.substring(cursor, segment.start)));
    final value = cell.substring(segment.start, segment.end);
    if (segment.math && value.startsWith(r'\\')) {
      // Carry copied math verbatim through the array parser. In particular,
      // a TeX \| is not a Markdown escape once inside a formula.
      output.write(_escapeTableText(value));
    } else if (value.startsWith(r'\(') && value.endsWith(r'\)')) {
      output.write(value.substring(2, value.length - 2));
    } else if (value.startsWith(r'$$') && value.endsWith(r'$$')) {
      output.write(value.substring(2, value.length - 2));
    } else if (value.startsWith(r'$') &&
        value.endsWith(r'$') &&
        value.length > 1) {
      output.write(value.substring(1, value.length - 1));
    } else if (segment.math &&
        (value.startsWith(r'\begin{math}') ||
            value.startsWith(r'\begin{displaymath}'))) {
      final unwrapped = normalizeMathEnvironments(value);
      output.write(unwrapped == value ? _tableText(value) : unwrapped);
    } else {
      output.write(_tableText(value));
    }
    cursor = segment.end;
  }
  output.write(_tableText(cell.substring(cursor)));
  return output.toString();
}

String _tableText(String value) {
  if (value.isEmpty) return '';
  final code = _protectInlineCodeAndVerbs(value);
  value = stripMarkdownLinks(code.text).replaceAll(r'\|', '|');
  final scripts = MarkdownPlaceholders('${markdownTokenStart}TBLSCRIPT', '\uE132');
  value = _protectMathScripts(value, scripts.save);
  for (final marker in ['***', '___', '**', '__', '~~']) {
    value = value.replaceAllMapped(
      RegExp('${RegExp.escape(marker)}(.+?)${RegExp.escape(marker)}'),
      (match) => match[1]!,
    );
  }
  value = value.replaceAllMapped(
    _singleStarEmphasis,
    (match) => '${match[1]}${match[2]}',
  );
  return _escapeTableText(code.restore(scripts.restore(value)));
}

String _escapeTableText(String value) {
  const escapes = <String, String>{
    '\\': r'\textbackslash{}',
    '{': r'\{',
    '}': r'\}',
    '%': r'\%',
    '&': r'\&',
    '#': r'\#',
    '_': r'\_',
    r'$': r'\$',
    '^': r'\textasciicircum{}',
    '~': r'\textasciitilde{}',
  };
  return '\\text{${value.split('').map((c) => escapes[c] ?? c).join()}}';
}

String formatLetter(String body, String signature, String date) {
  final lines = body
      .replaceAll('\r', '')
      .split('\n')
      .map((l) => l.trim())
      .where((l) => l.isNotEmpty)
      .toList();
  return [
    for (var i = 0; i < lines.length; i++)
      if (lines[i].startsWith('>>>') ||
          RegExp(r'^-{3,}$').hasMatch(lines[i]) ||
          (i == 0 && RegExp(r'[：:]$').hasMatch(lines[i])))
        lines[i]
      else
        '　　${lines[i]}',
    ...[signature, date]
        .expand((s) => s.split('\n'))
        .map((s) => s.replaceFirst(RegExp(r'^\s*>>>\s*'), '').trim())
        .where((s) => s.isNotEmpty)
        .map((s) => '>>>$s'),
  ].join('\n');
}

({String body, String signature, String date}) extractLetterEnding(
  String text,
) {
  final lines = text
      .replaceAll('\r\n', '\n')
      .replaceAll('\r', '\n')
      .split('\n');
  final indexes = [
    for (var i = 0; i < lines.length; i++)
      if (lines[i].trim().isNotEmpty) i,
  ];
  final removed = <int>{};
  String strip(String s) => s.replaceFirst(RegExp(r'^\s*>>>\s*'), '').trim();
  bool dateLine(String s) =>
      RegExp(
        r'^(?:\d{4}\s*(?:年|[./-])\s*)?\d{1,2}\s*(?:月|[./-])\s*\d{1,2}\s*日?$',
      ).hasMatch(strip(s)) ||
      RegExp(r'^(?:[〇零一二三四五六七八九]{4}年)?[〇零一二三四五六七八九十廿卅]+月[〇零一二三四五六七八九十廿卅]+日$')
          .hasMatch(strip(s));
  bool signatureLine(String s) {
    final value = strip(s);
    if (value.isEmpty ||
        value.length > 24 ||
        RegExp(r'[。！？!?；;，,：:]$').hasMatch(value) ||
        RegExp(
          r'^(?:祝|愿|请|望|盼|保重|谢谢|感谢|再见|晚安|早安|一切|身体|工作|生活|正文|此致|敬礼|我|我们|你|您)',
        ).hasMatch(value)) {
      return false;
    }
    return RegExp(
          r'^(?:爱你的|想你的|牵挂你的|(?:你的)?(?:儿子|女儿|父亲|母亲|爸爸|妈妈|朋友|同学|学生|晚辈|老师|爱人|丈夫|妻子))',
        ).hasMatch(value) ||
        RegExp(
          r"^[\u3400-\u9fff·]{2,4}$|^[A-Za-z][A-Za-z .'-]{1,30}$|(?:敬上|谨上|谨启)$",
        ).hasMatch(value);
  }

  var date = '', signature = '';
  if (indexes.isNotEmpty) {
    final last = indexes.last;
    final right = lines[last].trimLeft().startsWith('>>>');
    if (dateLine(lines[last]) ||
        (right &&
            indexes.length > 1 &&
            lines[indexes[indexes.length - 2]].trimLeft().startsWith('>>>'))) {
      date = strip(lines[last]);
      removed.add(last);
      final signatures = <String>[];
      for (var i = indexes.length - 2; i >= 0 && signatures.length < 2; i--) {
        final index = indexes[i];
        if (!lines[index].trimLeft().startsWith('>>>') &&
            !signatureLine(lines[index])) {
          break;
        }
        signatures.insert(0, strip(lines[index]));
        removed.add(index);
      }
      signature = signatures.join('\n');
    } else if (right || signatureLine(lines[last])) {
      signature = strip(lines[last]);
      removed.add(last);
    }
  }
  return (
    body: [
      for (var i = 0; i < lines.length; i++)
        if (!removed.contains(i)) lines[i],
    ].join('\n').trim(),
    signature: signature,
    date: date,
  );
}
