import 'commutative_diagram_latex.dart';
import 'inference_latex.dart';
import 'markdown_literals.dart';
import 'math_environment_latex.dart';
import 'verb_literal.dart';

class MathSegment {
  const MathSegment(
    this.start,
    this.end,
    this.body, {
    this.math = false,
    this.display = false,
    this.safeMathLiteral = false,
  });
  final int start, end;
  final String body;
  final bool math, display, safeMathLiteral;
}

bool _escaped(String s, int i) {
  var count = 0;
  while (i > 0 && s[--i] == r'\') {
    count++;
  }
  return count.isOdd;
}

bool withinMathBudget(String s) {
  if (s.length > 16000) return false;
  var depth = 0;
  for (var i = 0; i < s.length; i++) {
    if (s[i] == r'\') {
      i++;
      continue;
    }
    if (s[i] == '{' && ++depth > 64) return false;
    if (s[i] == '}') depth--;
  }
  return true;
}

final _leftPrefix = RegExp(r'\\left(?![a-zA-Z])');
bool _isAsciiLetter(int cu) =>
    (cu >= 0x41 && cu <= 0x5A) || (cu >= 0x61 && cu <= 0x7A);

bool _isAsciiDigit(int cu) => cu >= 0x30 && cu <= 0x39;

bool _isHorizontalSpace(int cu) => cu == 0x20 || cu == 0x09;

int _skipHorizontalSpaces(String text, int pos, int limit) {
  while (pos < limit && _isHorizontalSpace(text.codeUnitAt(pos))) {
    pos++;
  }
  return pos;
}

int _bracedGroupEnd(String text, int start, int limit) {
  if (start >= limit || text.codeUnitAt(start) != 0x7B) return start;
  var depth = 1;
  for (var i = start + 1; i < limit; i++) {
    final cu = text.codeUnitAt(i);
    if (cu == 0x5C) {
      if (i + 1 >= limit) return start;
      i++;
      continue;
    }
    if (cu == 0x60 || cu == 0x24) return start;
    if (cu == 0x7B) {
      depth++;
    } else if (cu == 0x7D && --depth == 0) {
      return i + 1;
    }
  }
  return start;
}

const _nonDelimiterKeywords = {'left', 'right', 'middle', 'begin', 'end'};
const _nonScriptKeywords = {
  'left',
  'right',
  'middle',
  'begin',
  'end',
  'limits',
  'nolimits',
};

int _delimiterTokenEnd(String text, int pos, int limit) {
  pos = _skipHorizontalSpaces(text, pos, limit);
  if (pos >= limit) return -1;
  final cu = text.codeUnitAt(pos);
  if (cu == 0x7B) {
    final end = _bracedGroupEnd(text, pos, limit);
    return end > pos ? end : -1;
  }
  if (cu == 0x5C) {
    if (pos + 1 >= limit) return -1;
    final next = text.codeUnitAt(pos + 1);
    if (_isAsciiLetter(next)) {
      var q = pos + 2;
      while (q < limit && _isAsciiLetter(text.codeUnitAt(q))) {
        q++;
      }
      final word = text.substring(pos + 1, q);
      return _nonDelimiterKeywords.contains(word) ? -1 : q;
    }
    return _isHorizontalSpace(next) ? -1 : pos + 2;
  }
  if (cu == 0x60 || cu == 0x24) return -1;
  if (cu >= 0xD800 &&
      cu <= 0xDBFF &&
      pos + 1 < limit &&
      text.codeUnitAt(pos + 1) >= 0xDC00 &&
      text.codeUnitAt(pos + 1) <= 0xDFFF) {
    return pos + 2;
  }
  return pos + 1;
}

int _consumePrimes(String text, int end, int limit) {
  if (end >= limit || text.codeUnitAt(end) != 0x27) return end;
  var q = end;
  while (q < limit && text.codeUnitAt(q) == 0x27) {
    q++;
  }
  if (q < limit && _isAsciiLetter(text.codeUnitAt(q))) return end;
  return q;
}

int _trailingScriptArgEnd(
  String text,
  int start,
  int limit, {
  required bool allowUnbracedSingleChar,
  required bool isSubscript,
}) {
  final p = _skipHorizontalSpaces(text, start, limit);
  final argHadSpace = p > start;
  if (p >= limit) return start;
  final cu = text.codeUnitAt(p);
  if (cu == 0x7B) {
    final end = _bracedGroupEnd(text, p, limit);
    return end > p ? end : start;
  }
  if (cu == 0x5C) {
    if (p + 1 >= limit) return start;
    final next = text.codeUnitAt(p + 1);
    if (_isAsciiLetter(next)) {
      var q = p + 2;
      while (q < limit && _isAsciiLetter(text.codeUnitAt(q))) {
        q++;
      }
      final word = text.substring(p + 1, q);
      return _nonScriptKeywords.contains(word) ? start : q;
    }
    return (next == 0x2A || next == 0x2B || next == 0x2D) ? p + 2 : start;
  }
  if (!allowUnbracedSingleChar || argHadSpace) return start;
  final isValidChar =
      _isAsciiLetter(cu) ||
      _isAsciiDigit(cu) ||
      cu == 0x2A ||
      cu == 0x2B ||
      cu == 0x2D;
  if (!isValidChar) return start;
  if (isSubscript && _isAsciiLetter(cu) && p + 1 < limit) {
    final after = text.codeUnitAt(p + 1);
    if (_isAsciiLetter(after) || after == 0x5F) return start;
  }
  return p + 1;
}

int _consumePrimesAndAdjacentSup(String text, int end, int limit) {
  final primeEnd = _consumePrimes(text, end, limit);
  if (primeEnd == end) return end;
  var out = primeEnd;
  if (out < limit && text.codeUnitAt(out) == 0x5E) {
    final supEnd = _trailingScriptArgEnd(
      text,
      out + 1,
      limit,
      allowUnbracedSingleChar: true,
      isSubscript: false,
    );
    if (supEnd > out + 1) out = supEnd;
  }
  return out;
}

int _trailingDelimiterScriptsEnd(String text, int pos, int limit) {
  var end = pos;
  var hasCarrier = false;
  // Optional empty script carrier {} (e.g. \right\vert{}_{-1}^{1}).
  final carrierOpen = _skipHorizontalSpaces(text, end, limit);
  if (carrierOpen < limit && text.codeUnitAt(carrierOpen) == 0x7B) {
    final carrierClose = _skipHorizontalSpaces(text, carrierOpen + 1, limit);
    if (carrierClose < limit && text.codeUnitAt(carrierClose) == 0x7D) {
      final afterCarrier = _skipHorizontalSpaces(text, carrierClose + 1, limit);
      if (afterCarrier < limit &&
          (text.codeUnitAt(afterCarrier) == 0x5F ||
              text.codeUnitAt(afterCarrier) == 0x5E)) {
        end = carrierClose + 1;
        hasCarrier = true;
      }
    }
  }
  // Optional adjacent derivative primes (and immediately following ^<arg>,
  // matching flutter_math_fork TexParser lines 259-290).
  final afterPrimes = _consumePrimesAndAdjacentSup(text, end, limit);
  var hasPrime = afterPrimes > end;
  var hasSup = hasPrime;
  end = afterPrimes;

  var hasSub = false;
  while (end < limit) {
    final next = _skipHorizontalSpaces(text, end, limit);
    final hadSpace = next > end;
    if (next >= limit) break;
    final op = text.codeUnitAt(next);
    if (op != 0x5F && op != 0x5E) break;
    final isSub = op == 0x5F;
    if ((isSub && hasSub) || (!isSub && hasSup)) break;
    final argEnd = _trailingScriptArgEnd(
      text,
      next + 1,
      limit,
      allowUnbracedSingleChar: !hadSpace,
      isSubscript: isSub,
    );
    if (argEnd <= next + 1) break;
    end = argEnd;
    if (isSub) {
      hasSub = true;
      if (!hasPrime && !hasSup) {
        final primeEnd = _consumePrimesAndAdjacentSup(text, end, limit);
        if (primeEnd > end) {
          hasPrime = true;
          hasSup = true;
          end = primeEnd;
        }
      }
    } else {
      hasSup = true;
    }
  }
  if (hasCarrier && !hasSub && !hasSup) {
    return _consumePrimes(text, pos, limit);
  }
  return end;
}

// Bare paired delimiters are one formula region, not paths or Markdown links.
int bareDelimiterEnd(String text, int start) {
  if (start < 0 ||
      start >= text.length ||
      _escaped(text, start) ||
      _leftPrefix.matchAsPrefix(text, start) == null) {
    return start;
  }
  var limit = text.length;
  for (var i = start; i < text.length; i++) {
    final cu = text.codeUnitAt(i);
    if (cu == 0x0A || cu == 0x0D) {
      limit = i;
      break;
    }
  }
  var depth = 0;
  for (var i = start; i < limit; i++) {
    final cu = text.codeUnitAt(i);
    if (cu == 0x60 || cu == 0x24) {
      return start;
    }
    if (cu != 0x5C) continue;
    if (i + 1 >= limit) return start;
    final next = text.codeUnitAt(i + 1);
    if (!_isAsciiLetter(next)) {
      i++;
      continue;
    }
    var q = i + 2;
    while (q < limit && _isAsciiLetter(text.codeUnitAt(q))) {
      q++;
    }
    final word = text.substring(i + 1, q);
    if (word == 'left') {
      depth++;
      final openEnd = _delimiterTokenEnd(text, q, limit);
      if (openEnd < 0) return start;
      i = openEnd - 1;
    } else if (word == 'middle' && depth > 0) {
      final midEnd = _delimiterTokenEnd(text, q, limit);
      if (midEnd < 0) return start;
      i = midEnd - 1;
    } else if (word == 'right') {
      depth--;
      if (depth < 0) return start;
      final closeEnd = _delimiterTokenEnd(text, q, limit);
      if (closeEnd < 0) return start;
      if (depth == 0) {
        return _trailingDelimiterScriptsEnd(text, closeEnd, limit);
      }
      i = closeEnd - 1;
    } else {
      i = q - 1;
    }
  }
  return start;
}

// A linear sum copied as Unicode groups its limits with parentheses. TeX
// would attach only the opening parenthesis to the sum.
final _linearSum = RegExp(r'∑\\?_\(([^(){}\\\r\n]+)\)\^\(([^(){}\\\r\n]+)\)');
String _sumTex(Match m) => '\\sum_{${m[1]}}^{${m[2]}}';

final _copiedLimit = RegExp(
  r'lim(?:[ \t]*_[ \t]*|[ \t]+)([a-zA-Zα-ω])[ \t]*→[ \t]*([+−-]?∞)',
);
final _copiedSum = RegExp(
  r'∑\(([a-zA-Z][ \t]*=[ \t]*\d+)\)([⁰¹²³⁴⁵⁶⁷⁸⁹ⁿ]+)',
);

String _copiedSumTex(Match match) {
  const superscripts = '⁰¹²³⁴⁵⁶⁷⁸⁹ⁿ';
  const ordinary = '0123456789n';
  final upper = match[2]!
      .split('')
      .map((c) => ordinary[superscripts.indexOf(c)])
      .join();
  return '\\sum_{${match[1]}}^{$upper}';
}

// Leave TeX commands (including literal text arguments) to the TeX parser.
String _delimitedBody(String body) =>
    body.contains('∑') && !RegExp(r'\\(?!_)').hasMatch(body)
    ? body.replaceAllMapped(_linearSum, _sumTex)
    : body;

// A TeX row break may have an optional length, e.g. \\[2pt]. Skip that
// token when looking for the end of a copied display, including inside arrays.
final _copiedDelimiter = RegExp(r'(?<!\\)(\\{2}|\\{4})([\[\]()])');
final _spacingArgument = RegExp(
  r'[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);

final _slashRun = RegExp(r'\\+');
final _controlToken = RegExp(r'[a-zA-Z{}|%&#$_,;:! ]');
final _rowEnvironment = RegExp(
  r'\\begin\{(?:equation\*?|aligned|align\*?|alignat\*?|alignedat|eqnarray\*?|gather\*?|gathered|split|multline(?:d|\*?)|flalign\*?|cases\*?|dcases\*?|rcases\*?|[pbBvV]?(?:small)?matrix\*?|d?array|subarray)\}',
);
final _copiedAlignedRow = RegExp(r'(?<!\\)\\{3}[ \t]+&');
final _copiedSubscript = RegExp(
  r'\\\\|(\\(?:lim|liminf|limsup|sum|prod|int|right(?:\||\\(?:[|]|rvert|rVert))))'
  r'(?:\\|\\{3})_(?=[{a-zA-Z0-9]|\\[a-zA-Z])',
);

// Consume row breaks before looking for the next command.
String _restoreCopiedSubscripts(String body) =>
    body.replaceAllMapped(_copiedSubscript, (m) {
      final base = m[1];
      return base == null ? m[0]! : '${base}_';
    });

String _copiedBody(String body, int width) {
  // Some exporters escape every slash, including those in command names or
  // control symbols. Require a control word or symbol and consistent widths
  // throughout before decoding the whole body. A row directly followed by a
  // command is one run of 3.
  final runs = _slashRun.allMatches(body);
  final uniform =
      runs.any(
        (m) =>
            m.end - m.start == width &&
            _controlToken.matchAsPrefix(body, m.end) != null,
      ) &&
      runs.every((m) => (m.end - m.start) % width == 0);
  if (uniform) {
    return _delimitedBody(
      body.replaceAllMapped(
        _slashRun,
        (m) => r'\' * ((m.end - m.start) ~/ width),
      ),
    );
  }

  // Other exports escape only punctuation. Preserve their ordinary commands
  // and standard row breaks, including a break just before a letter.
  final hasRows = _rowEnvironment.hasMatch(body);
  final decoded = body.replaceAllMapped(RegExp(r'\\{2,}'), (match) {
    final count = match.end - match.start;
    final next = match.end < body.length ? body[match.end] : '';
    if (count == width &&
        (',;:!'.contains(next) || (!hasRows && '{}|%&#\$_'.contains(next)))) {
      return r'\';
    }
    final escapedRow = count == width * 2;
    final rowWithSpace =
        next == ' ' && (count == width + 1 || count == width * 2 + 1);
    if (hasRows && (escapedRow || rowWithSpace)) {
      return r'\\';
    }
    return match[0]!;
  });
  return _delimitedBody(_restoreCopiedSubscripts(decoded));
}

/// Match the same escaped delimiters in prose and Markdown table rows.
MathSegment? copiedMathAt(String text, int start) {
  final open = _copiedDelimiter.matchAsPrefix(text, start);
  if (open == null) return null;
  final display = open[2] == '[';
  if ((!display && open[2] != '(') ||
      (display && _spacingArgument.matchAsPrefix(text, open.end) != null)) {
    return null;
  }
  final close = display ? ']' : ')';
  for (final next in _copiedDelimiter.allMatches(text, open.end)) {
    if (next[2] == '[' &&
        _spacingArgument.matchAsPrefix(text, next.end) != null) {
      continue;
    }
    if (next[2] != close) return null;
    final body = text.substring(open.end, next.start);
    if (body.contains('`') || (!display && body.contains('\n'))) return null;
    final valid = next[1] == open[1] && withinMathBudget(body);
    return MathSegment(
      start,
      next.end,
      valid ? _copiedBody(body, open[1]!.length) : body,
      math: valid,
      display: display,
      safeMathLiteral: !valid,
    );
  }
  return null;
}

final _env = RegExp(r'^\\(begin|end)\{([a-zA-Z][a-zA-Z0-9*]*)\}');

// Explicit math and literal ranges share one scanner so conversion and Markdown
// cleanup agree about where source must be preserved.
List<MathSegment> scanMathSegments(
  String text, {
  int Function(String, int)? packageCommandEnd,
  bool includeBareCommands = false,
}) {
  final result = <MathSegment>[];
  final links = _LinkDelimiters(text);
  var braceDepth = 0;
  for (var cursor = 0; cursor < text.length;) {
    if (packageCommandEnd != null && text[cursor] == r'\') {
      final end = packageCommandEnd(text, cursor);
      if (end > cursor) {
        if (includeBareCommands) {
          result.add(MathSegment(cursor, end, text.substring(cursor, end), math: true));
        }
        cursor = end;
        continue;
      }
    }
    if (text.startsWith(r'\left', cursor)) {
      final end = bareDelimiterEnd(text, cursor);
      if (end > cursor) {
        cursor = end;
        continue;
      }
    }
    final segment = _segmentAt(text, cursor, links, braceDepth);
    if (segment == null) {
      if (text[cursor] == '{' && !_escaped(text, cursor)) braceDepth++;
      if (text[cursor] == '}' && braceDepth > 0 && !_escaped(text, cursor)) {
        braceDepth--;
      }
      cursor += text.startsWith(r'\\', cursor) ? 2 : 1;
    } else {
      result.add(segment);
      cursor = segment.end;
    }
  }
  return result;
}

MathSegment? _segmentAt(
  String text,
  int start,
  _LinkDelimiters links,
  int braceDepth,
) {
  final c = text[start];
  if (c == '`' || (c == '~' && text.startsWith('~~~', start))) {
    final end = _codeEnd(text, start, c);
    return MathSegment(start, end, text.substring(start, end));
  }
  if (c == '⟦') {
    final end = _matrixEnd(text, start);
    return MathSegment(
      start,
      end,
      text.substring(start, end),
      safeMathLiteral: true,
    );
  }
  if (c == '∑' && braceDepth == 0) {
    final sum = _linearSum.matchAsPrefix(text, start);
    if (sum != null) {
      return MathSegment(start, sum.end, _sumTex(sum), math: true);
    }
    final copied = _copiedSum.matchAsPrefix(text, start);
    if (copied != null) {
      return MathSegment(start, copied.end, _copiedSumTex(copied), math: true);
    }
  }
  if (c == 'l' &&
      braceDepth == 0 &&
      (start == 0 || RegExp(r'[ \t\r\n=]').hasMatch(text[start - 1]))) {
    final limit = _copiedLimit.matchAsPrefix(text, start);
    if (limit != null) {
      return MathSegment(
        start,
        limit.end,
        '\\lim_{${limit[1]}\\to${limit[2]}}',
        math: true,
      );
    }
  }
  if (braceDepth == 0 && text.startsWith(r'\\', start)) {
    final copied = copiedMathAt(text, start);
    if (copied != null) return copied;
  }
  final boundary =
      start == 0 || RegExp(r'''[\s"'([{:：，；]''').hasMatch(text[start - 1]);
  if (!boundary && !{'h', 'f', r'\', r'$', '!', '['}.contains(c)) return null;
  final tail = text.substring(start, (start + 512).clamp(0, text.length));
  final literal =
      _pathEnd(text, start, tail, boundary, braceDepth) ?? links.endAt(start);
  if (literal != null) {
    return MathSegment(start, literal, text.substring(start, literal));
  }
  if ((c != r'\' && c != r'$') ||
      text.startsWith(r'\\', start) ||
      _escaped(text, start)) {
    return null;
  }
  if (c == r'\') {
    final verb = matchVerbLiteral(text, start);
    if (verb != null) {
      return MathSegment(start, verb.end, text.substring(start, verb.end));
    }
  }
  final enclosure = RegExp(r'^\\(?:A?boxed|fbox)\s*\{').firstMatch(tail);
  if (enclosure != null) return _enclosure(text, start, start + enclosure.end);
  final xy = xymatrixCommandSpan(text, start);
  if (xy != null) {
    final body = text.substring(start, xy.end);
    final valid = withinMathBudget(body);
    return MathSegment(
      start,
      xy.end,
      body,
      math: valid,
      display: !xy.inline,
      safeMathLiteral: !valid,
    );
  }
  final bpEnd = bussproofDisplayEnd(text, start);
  if (bpEnd != null) {
    final body = text.substring(start, bpEnd);
    final valid = withinMathBudget(body);
    return MathSegment(start, bpEnd, body, math: valid, safeMathLiteral: !valid);
  }
  final env = _env.firstMatch(tail);
  if (env != null && env[1] == 'begin') return _environment(text, start, env);
  if (env != null && env[1] == 'end' && env[2] == 'subequations') {
    final end = start + env.end;
    return MathSegment(
      start,
      end,
      text.substring(start, end),
      safeMathLiteral: true,
    );
  }
  final delimiter = _Delimiter.at(text, start);
  return delimiter == null
      ? null
      : _delimitedMath(text, start, tail, delimiter);
}

class _LinkDelimiters {
  // Index link delimiters once: incomplete pasted links must not scan the rest
  // of a long document again at every opening bracket.
  _LinkDelimiters(this.text);
  final String text;
  late final _index = _buildIndex();

  ({Map<int, int> ends, List<int> brackets}) _buildIndex() {
    final linkEnds = <int, int>{}, brackets = <int>[];
    final parentheses = <int>[];
    for (var i = 0; i < text.length; i++) {
      if (text[i] == r'\') {
        i++;
        continue;
      }
      if (text[i] == ']') brackets.add(i);
      if (text[i] == '(') parentheses.add(i);
      if (text[i] == ')' && parentheses.isNotEmpty) {
        linkEnds[parentheses.removeLast()] = i + 1;
      }
    }
    return (ends: linkEnds, brackets: brackets);
  }

  int? nextBracket(int start) {
    final brackets = _index.brackets;
    var low = 0, high = brackets.length;
    while (low < high) {
      final middle = (low + high) ~/ 2;
      if (brackets[middle] < start) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    return low == brackets.length ? null : brackets[low];
  }

  int? endAt(int start) {
    final image = text.startsWith('![', start);
    if (!image && text[start] != '[') return null;
    final bracket = nextBracket(start + (image ? 2 : 1));
    if (bracket == null) return null;
    if (!image && text.substring(start + 1, bracket).contains('\n')) {
      return null;
    }
    var end = bracket + 1;
    if (end < text.length && text[end] == '(') {
      final close = _index.ends[end];
      if (!image) {
        if (close == null) return null;
        final dest = text.substring(end + 1, close - 1);
        if (!isMarkdownLinkDestination(dest)) return null;
      }
      end = close ?? text.length;
    }
    return image || (end > bracket + 1 && text[end - 1] == ')') ? end : null;
  }
}

int _codeEnd(String text, int start, String c) {
  var count = 1;
  while (start + count < text.length && text[start + count] == c) {
    count++;
  }
  final fence = c * count;
  var end = text.indexOf(fence, start + count);
  while (end >= 0 &&
      ((end > 0 && text[end - 1] == c) ||
          (end + count < text.length && text[end + count] == c))) {
    end = text.indexOf(fence, end + count);
  }
  final newline = text.indexOf('\n', start);
  if (end >= 0) return end + count;
  return count >= 3 || newline < 0 ? text.length : newline;
}

int _matrixEnd(String text, int start) {
  var end = start + 1, depth = 1;
  var quoted = false, escaped = false;
  while (end < text.length && depth > 0) {
    final value = text[end++];
    if (quoted) {
      if (escaped) {
        escaped = false;
      } else if (value == r'\') {
        escaped = true;
      } else if (value == '"') {
        quoted = false;
      }
      continue;
    }
    if (value == '"') {
      quoted = true;
    } else if (value == '⟦') {
      depth++;
    } else if (value == '⟧') {
      depth--;
    }
  }
  return end;
}

int? _pathEnd(
  String text,
  int start,
  String tail,
  bool boundary,
  int braceDepth,
) {
  final url = RegExp(r'^(?:(?:https?|ftp)://|www\.)').hasMatch(tail);
  final rootedPath =
      RegExp(r'^[a-zA-Z]:[\\/]|^\\\\[^\s\\/]+[\\/][^\s]').hasMatch(tail);
  final relativePath =
      !url &&
      !rootedPath &&
      boundary &&
      braceDepth == 0 &&
      RegExp(
        r'''^(?:/[^\s/]+/|\.{1,2}/)[^\s]|^(?:[\p{L}\p{N}_.][\p{L}\p{N}_.-]*[\p{L}\p{N}_.]/(?=\S)(?!\*\\\*)|[\p{L}\p{N}_.-]+[\\/][^\s<>"'{}^=]*\.[a-zA-Z0-9]{1,10}(?=$|[\s.,;:)]))''',
        unicode: true,
      ).hasMatch(tail);
  if (url || rootedPath || relativePath) {
    var end = start;
    final stop = url ? RegExp(r'[\s<>，。；：！？]') : RegExp(r'''[\s<>"'，。；：！？]''');
    while (end < text.length && !stop.hasMatch(text[end])) {
      end++;
    }
    if (relativePath) {
      final token = text.substring(start, end);
      if (RegExp(r'[{}\^=\\]').hasMatch(token) &&
          !RegExp(r'\.[a-zA-Z0-9]{1,10}[.,;:)]*$').hasMatch(token)) {
        return null;
      }
    }
    return end;
  }
  return null;
}

MathSegment _enclosure(String text, int start, int contentStart) {
  var end = contentStart, depth = 1;
  while (end < text.length && depth > 0) {
    if (text[end] == r'\') {
      end += 2;
      continue;
    }
    if (text[end] == '{') depth++;
    if (text[end] == '}') depth--;
    end++;
  }
  final closed = depth == 0;
  if (!closed) end = text.length;
  final body = text.substring(start, end);
  final valid = closed && withinMathBudget(body);
  return MathSegment(start, end, body, math: valid, safeMathLiteral: !valid);
}

/// Offset just after the `\end` that closes an environment, or null.
int? texEnvironmentEnd(String text, int contentStart, String name) {
  final stack = <String>[name];
  var end = contentStart;
  while (end < text.length) {
    if (text[end] == '%' && !_escaped(text, end)) {
      final newline = nextLineBreak(text, end);
      end = newline < 0 ? text.length : newline + 1;
      continue;
    }
    if (text.startsWith(r'\\', end)) {
      end += 2;
      continue;
    }
    final verbEnd = skipProtectedVerbEnd(text, end);
    if (verbEnd != null) {
      end = verbEnd;
      continue;
    }
    final tag = text[end] == r'\'
        ? _env.firstMatch(
            text.substring(end, (end + 100).clamp(0, text.length)),
          )
        : null;
    if (tag == null) {
      end++;
      continue;
    }
    end += tag[0]!.length;
    if (tag[1] == 'begin') {
      stack.add(tag[2]!);
      if (stack.length > 64) {
        return null;
      }
    } else {
      if (stack.removeLast() != tag[2]) {
        return null;
      }
      if (stack.isEmpty) {
        return end;
      }
    }
  }
  return null;
}

MathSegment _environment(String text, int start, RegExpMatch opening) {
  final name = opening[2]!;
  if (name == 'subequations') {
    final matched = matchValidSubequationsAt(text, start);
    if (matched != null) {
      return MathSegment(
        start,
        matched.openEnd,
        text.substring(start, matched.openEnd),
        safeMathLiteral: true,
      );
    }
    final close = texEnvironmentEnd(text, start + opening.end, name);
    final end = close ?? text.length;
    return MathSegment(
      start,
      end,
      text.substring(start, end),
      display: true,
      safeMathLiteral: true,
    );
  }
  final close = texEnvironmentEnd(text, start + opening.end, name);
  final end = close ?? text.length;
  final body = text.substring(start, end);
  // Circuit topology and labels belong to the engine and must stay editable.
  final math = close != null && withinMathBudget(body) && name != 'circuitikz';
  return MathSegment(
    start,
    end,
    body,
    math: math,
    display: name != 'math',
    safeMathLiteral: !math,
  );
}

enum _Delimiter {
  displayDollar(r'$$', r'$$', display: true),
  inlineDollar(r'$', r'$'),
  bracket(r'\[', r'\]', display: true),
  paren(r'\(', r'\)');

  const _Delimiter(this.open, this.close, {this.display = false});
  final String open, close;
  final bool display;

  static _Delimiter? at(String text, int start) {
    for (final delimiter in values) {
      if (text.startsWith(delimiter.open, start)) return delimiter;
    }
    return null;
  }
}

({int end, bool closed}) _closingDelimiter(
  String text,
  int content,
  _Delimiter delimiter,
) {
  final single = delimiter == _Delimiter.inlineDollar;
  var braceDepth = 0;
  var envDepth = 0;
  int? fallbackEnd;
  for (var end = content; end < text.length; end++) {
    if (single && (text[end] == '\n' || text[end] == '\r')) {
      return fallbackEnd == null
          ? (end: end, closed: false)
          : (end: fallbackEnd, closed: true);
    }
    if (single && !_escaped(text, end)) {
      if (text[end] == r'\') {
        final env = _env.matchAsPrefix(
          text.substring(end, (end + 100).clamp(0, text.length)),
        );
        if (env != null) {
          if (env[1] == 'begin') {
            envDepth++;
          } else if (envDepth > 0) {
            envDepth--;
          }
          end += env[0]!.length - 1;
          continue;
        }
      } else if (text[end] == '{') {
        braceDepth++;
        continue;
      } else if (text[end] == '}' && braceDepth > 0) {
        braceDepth--;
        continue;
      }
    }
    if (!text.startsWith(delimiter.close, end) || _escaped(text, end)) continue;
    if (single &&
        ((end > 0 && text[end - 1] == r'$') ||
            (end + 1 < text.length && text[end + 1] == r'$'))) {
      continue;
    }
    if (single && (braceDepth > 0 || envDepth > 0)) {
      fallbackEnd ??= end;
      continue;
    }
    return (end: end, closed: true);
  }
  return fallbackEnd == null
      ? (end: text.length, closed: false)
      : (end: fallbackEnd, closed: true);
}

int? _currencyEnd(
  String text,
  String tail,
  int start,
  int end,
  String body,
  bool closed,
) {
  final amount = RegExp(r'^\$\d[\d,.]*').firstMatch(tail);
  final amountEnd = start + (amount?.end ?? 0);
  final boundary =
      amount != null &&
      (amountEnd >= text.length ||
          !RegExp(r'[a-zA-Z+\-*/^_={\\<>]').hasMatch(text[amountEnd]));
  final currency =
      closed &&
      RegExp(r'^\d[\d,.]*(?:[ \t]+[a-zA-Z]+)*[ \t]*$').hasMatch(body) &&
      ((end + 1 < text.length && RegExp(r'\d').hasMatch(text[end + 1])) ||
          RegExp(r'\s$').hasMatch(body));
  if (currency) return amount == null ? start + 1 : amountEnd;
  if (boundary &&
      (!closed ||
          (end > amountEnd &&
              RegExp(r'^[\s;:!?，。；：！？]+$')
                  .hasMatch(text.substring(amountEnd, end))))) {
    return amountEnd;
  }
  return null;
}

MathSegment _delimitedMath(
  String text,
  int start,
  String tail,
  _Delimiter delimiter,
) {
  final content = start + delimiter.open.length;
  final (:end, :closed) = _closingDelimiter(text, content, delimiter);
  var body = text.substring(content, end);
  if (delimiter == _Delimiter.inlineDollar) {
    final amount = _currencyEnd(text, tail, start, end, body, closed);
    if (amount != null) {
      return MathSegment(start, amount, text.substring(start, amount));
    }
  }
  final valid = closed && withinMathBudget(body);
  // A single-delimited display needs separate evidence of copying: \_ alone
  // is a valid literal underscore, including inside a standard aligned block.
  if (valid &&
      delimiter.display &&
      _rowEnvironment.hasMatch(body) &&
      _copiedAlignedRow.hasMatch(body) &&
      _restoreCopiedSubscripts(body) != body) {
    body = _copiedBody(body, 2);
  }
  return MathSegment(
    start,
    closed ? end + delimiter.close.length : end,
    valid ? _delimitedBody(body) : body,
    math: valid,
    display: delimiter.display,
    safeMathLiteral: !valid,
  );
}
