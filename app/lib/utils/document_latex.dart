import 'markdown_literals.dart';

const _maxDocInputChars = 64000;
const _maxEnvBodyChars = 16000;
const _maxOutputGrowth = 16000;
const _maxDocDepth = 16;
const _maxEnvStackDepth = 64;
const _maxListDepth = 4;
const _maxListItems = 200;
const _maxBracketArgChars = 256;
const _maxHeadingChars = 512;
const _maxTextttChars = 512;

const _verbatimEnvs = {'verbatim', 'verbatim*', 'lstlisting', 'minted'};
const _listEnvs = {'enumerate', 'itemize', 'description'};
const _wrapperEnvs = {'center', 'quote', 'quotation', 'flushleft'};

const _theoremLabels = <String, (String zh, String en)>{
  'theorem': ('定理', 'Theorem'),
  'thm': ('定理', 'Theorem'),
  'lemma': ('引理', 'Lemma'),
  'lem': ('引理', 'Lemma'),
  'proposition': ('命题', 'Proposition'),
  'prop': ('命题', 'Proposition'),
  'corollary': ('推论', 'Corollary'),
  'cor': ('推论', 'Corollary'),
  'definition': ('定义', 'Definition'),
  'defn': ('定义', 'Definition'),
  'example': ('例', 'Example'),
  'ex': ('例', 'Example'),
  'exercise': ('练习', 'Exercise'),
  'problem': ('题目', 'Problem'),
  'remark': ('注', 'Remark'),
  'rem': ('注', 'Remark'),
  'note': ('注记', 'Note'),
  'claim': ('断言', 'Claim'),
  'fact': ('事实', 'Fact'),
  'conjecture': ('猜想', 'Conjecture'),
  'axiom': ('公理', 'Axiom'),
  'assumption': ('假设', 'Assumption'),
};

const _proofLabels = <String, ({String zh, String en, bool needsQed})>{
  'proof': (zh: '证明', en: 'Proof', needsQed: true),
  'proof*': (zh: '证明', en: 'Proof', needsQed: true),
  'solution': (zh: '解', en: 'Solution', needsQed: false),
  'solution*': (zh: '解', en: 'Solution', needsQed: false),
  'sol': (zh: '解', en: 'Solution', needsQed: false),
  'answer': (zh: '答', en: 'Answer', needsQed: false),
};

String _stripStar(String name) =>
    name.endsWith('*') ? name.substring(0, name.length - 1) : name;

(String zh, String en)? _theoremLabel(String name) =>
    _theoremLabels[_stripStar(name)];

bool _isSupportedDocEnv(String name) =>
    _listEnvs.contains(name) ||
    _wrapperEnvs.contains(name) ||
    _proofLabels.containsKey(name) ||
    _theoremLabel(name) != null;

final _cjk = RegExp(r'[\u3400-\u9fff]');
final _envTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _headingCmd = RegExp(
  r'\\(section|subsection|subsubsection|paragraph)\*?(?![A-Za-z])',
);
final _labelTrailing = RegExp(r'[ \t]*\\label\{[^{}\r\n]{0,128}\}');
final _leadingLabel = RegExp(r'[ \t\r\n]*\\label\{[^{}\r\n]{0,128}\}[ \t\r\n]*');
final _noindentCmd = RegExp(r'\\noindent(?![A-Za-z])[ \t]*');
final _parCmd = RegExp(r'\\par(?![A-Za-z])[ \t]*');
final _qedCmd = RegExp(r'\\qed(?:here)?(?![A-Za-z])');
final _itemCmd = RegExp(r'\\item(?![A-Za-z])');
final _tightlistCmd = RegExp(r'\\tightlist(?![A-Za-z])');
final _setlengthCmd = RegExp(r'\\setlength(?![A-Za-z])');
final _singleControlWord = RegExp(r'\\[A-Za-z]+');
final _verbCmd = RegExp(r'\\verb(\*)?');
final _textttCmd = RegExp(r'\\texttt(?![A-Za-z])');
final _cjkOpenPunct = RegExp(r'[（【《“‘「『〔［｛( \t\r\n]');
final _descEndPunct = RegExp(r'[:：.。;；,，!！?？)）\]】—-]$');
final _headingEndPunct = RegExp(r'[:：.。]$');
final _trailingTitlePunct = RegExp(r'[:：.]+$');
final _mdListMarker = RegExp(r'^[-*+]$');
final _preparedCodeFrame = RegExp(
  '$preparedCodeOpen(?:[^$preparedCodeSeparator]|'
  '$preparedCodeSeparator$preparedCodeSeparator)*$preparedCodeClose',
);
final _markdownToken = RegExp(
  '${RegExp.escape(markdownTokenStart)}+[A-Za-z0-9]+[\uE101\uE111\uE113]',
);
final _tableToken = RegExp(
  '${RegExp.escape(tableCodeTokenStart)}+[A-Za-z0-9]+\u2421',
);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _fullLineComment = RegExp(r'[ \t]*%[^\r\n]*(?:\r\n|\r|\n|$)');
final _enumCounterToken = RegExp(r'\\(arabic|alph|Alph|roman|Roman)\*');
final _safeEnumAffix = RegExp(r'^[()（）\[\]【】.、:：\-—\s\u3400-\u9fffA-Za-z0-9]*$');

/// Linear-time output buffer tracking trailing characters and pending newlines
/// without calling [StringBuffer.toString] inside scanning loops.
class _OutBuffer {
  final _chunks = <String>[];
  String _tail = '';
  bool pendingNewline = false;

  bool get isEmpty => _chunks.isEmpty && _tail.isEmpty;

  String get lastChar {
    if (pendingNewline) return '\n';
    if (_tail.isNotEmpty) return _tail[_tail.length - 1];
    if (_chunks.isEmpty) return '';
    final last = _chunks.last;
    return last[last.length - 1];
  }

  void write(String s) {
    if (s.isEmpty) return;
    if (pendingNewline) {
      if (!s.startsWith('\n') && !s.startsWith('\r')) {
        _push('\n');
      }
      pendingNewline = false;
    }
    _push(s);
  }

  void _push(String s) {
    // Keep trailing horizontal spaces isolated in `_tail` so trims stay O(1).
    var split = s.length;
    while (split > 0 && (s[split - 1] == ' ' || s[split - 1] == '\t')) {
      split--;
    }
    if (split == 0) {
      _tail = '$_tail$s';
      return;
    }
    if (_tail.isNotEmpty) {
      _chunks.add(_tail);
      _tail = '';
    }
    _chunks.add(s.substring(0, split));
    if (split < s.length) _tail = s.substring(split);
  }

  void dropTrailingSpaces(int maxCount) {
    if (maxCount <= 0) return;
    if (maxCount >= _tail.length) {
      _tail = '';
    } else {
      _tail = _tail.substring(0, _tail.length - maxCount);
    }
  }

  void writeBlock(String text) {
    pendingNewline = false;
    _tail = '';
    if (_chunks.isNotEmpty) {
      final last = _chunks.last;
      final end = last[last.length - 1];
      if (end != '\n' && end != '\r') _chunks.add('\n');
    }
    _push(text);
  }

  @override
  String toString() => _tail.isEmpty ? _chunks.join() : '${_chunks.join()}$_tail';
}

class _DocBudget {
  int growth = 0;
  bool canAdd(int delta) {
    if (delta <= 0) return true;
    if (growth + delta > _maxOutputGrowth) return false;
    growth += delta;
    return true;
  }
}

class _QedTracker {
  bool seen = false;
}

class _DocContext {
  const _DocContext({
    required this.depth,
    required this.enumDepth,
    required this.listDepth,
    required this.stripFullLineComments,
    required this.budget,
    this.protectListMarker,
    this.qed,
  });

  final int depth;
  final int enumDepth;
  final int listDepth;
  final bool stripFullLineComments;
  final _DocBudget budget;
  final String Function(String)? protectListMarker;
  final _QedTracker? qed;

  _DocContext child({
    int? enumDepth,
    int? listDepth,
    bool? stripFullLineComments,
    _QedTracker? qed,
    bool keepQed = true,
  }) => _DocContext(
    depth: depth + 1,
    enumDepth: enumDepth ?? this.enumDepth,
    listDepth: listDepth ?? this.listDepth,
    stripFullLineComments: stripFullLineComments ?? this.stripFullLineComments,
    budget: budget,
    protectListMarker: protectListMarker,
    qed: keepQed ? (qed ?? this.qed) : qed,
  );
}

/// Normalizes common LaTeX document structures (section headings, lists,
/// theorem/proof/solution environments, wrappers, `\noindent`, `\par`, `\qed`)
/// into plain text while preserving math, code, verbatim spans, and unsupported
/// environments verbatim. When called from `cleanMarkdown`, pass
/// [protectListMarker] so generated ASCII `-`/`*`/`+` bullets are not stripped
/// by Markdown list cleanup.
String normalizeDocumentLatex(
  String text, {
  String Function(String)? protectListMarker,
}) {
  if (!text.contains(r'\') || text.length > _maxDocInputChars) return text;
  final ctx = _DocContext(
    depth: 0,
    enumDepth: 0,
    listDepth: 0,
    stripFullLineComments: false,
    budget: _DocBudget(),
    protectListMarker: protectListMarker,
  );
  return _normalizeSlice(text, ctx) ?? text;
}

bool _isEscaped(String s, int i) {
  var count = 0;
  while (i > 0 && s[--i] == r'\') {
    count++;
  }
  return count.isOdd;
}

bool _atLineStart(String s, int i) =>
    i == 0 || s[i - 1] == '\n' || s[i - 1] == '\r';

int? _leadingSpacesOnLine(String s, int i) {
  var p = i;
  while (p > 0 && (s[p - 1] == ' ' || s[p - 1] == '\t')) {
    p--;
  }
  return _atLineStart(s, p) ? i - p : null;
}

int _skipHorizontalSpaces(String s, int i) {
  while (i < s.length && (s[i] == ' ' || s[i] == '\t')) {
    i++;
  }
  return i;
}

int _skipOptionalSpaceAndNewline(String s, int i) {
  var p = _skipHorizontalSpaces(s, i);
  if (p < s.length && s[p] == '\r') {
    p += (p + 1 < s.length && s[p + 1] == '\n') ? 2 : 1;
  } else if (p < s.length && s[p] == '\n') {
    p++;
  }
  return p;
}

int _skipToNextLine(String s, int i) {
  final nl = s.indexOf('\n', i);
  final cr = s.indexOf('\r', i);
  if (nl < 0 && cr < 0) return s.length;
  if (cr >= 0 && (nl < 0 || cr < nl)) {
    return (cr + 1 < s.length && s[cr + 1] == '\n') ? cr + 2 : cr + 1;
  }
  return nl + 1;
}

String _trimHorizontal(String s) {
  var start = 0;
  var end = s.length;
  while (start < end && (s[start] == ' ' || s[start] == '\t')) {
    start++;
  }
  while (end > start && (s[end - 1] == ' ' || s[end - 1] == '\t')) {
    end--;
  }
  return s.substring(start, end);
}

String _trimAsciiWhitespace(String s) {
  var start = 0;
  var end = s.length;
  while (start < end &&
      (s[start] == ' ' ||
          s[start] == '\t' ||
          s[start] == '\r' ||
          s[start] == '\n')) {
    start++;
  }
  while (end > start &&
      (s[end - 1] == ' ' ||
          s[end - 1] == '\t' ||
          s[end - 1] == '\r' ||
          s[end - 1] == '\n')) {
    end--;
  }
  return s.substring(start, end);
}

int? _skipInternalPlaceholder(String s, int i) {
  final ch = s[i];
  if (ch == preparedCodeSeparator && s.startsWith(preparedCodeOpen, i)) {
    return _preparedCodeFrame.matchAsPrefix(s, i)?.end;
  }
  if (ch == markdownTokenStart) {
    return _markdownToken.matchAsPrefix(s, i)?.end;
  }
  if (ch == tableCodeTokenStart) {
    return _tableToken.matchAsPrefix(s, i)?.end;
  }
  return null;
}

int _skipCodeSpan(String s, int start, String fenceChar) {
  var count = 1;
  while (start + count < s.length && s[start + count] == fenceChar) {
    count++;
  }
  final fence = fenceChar * count;
  var end = s.indexOf(fence, start + count);
  while (end >= 0 &&
      ((end > 0 && s[end - 1] == fenceChar) ||
          (end + count < s.length && s[end + count] == fenceChar))) {
    end = s.indexOf(fence, end + count);
  }
  if (end >= 0) return end + count;
  if (count >= 3) return s.length;
  final nl = s.indexOf('\n', start);
  final cr = s.indexOf('\r', start);
  if (nl < 0) return cr < 0 ? s.length : cr;
  return (cr >= 0 && cr < nl) ? cr : nl;
}

int? _skipVerb(String s, int start) {
  final m = _verbCmd.matchAsPrefix(s, start);
  if (m == null || m.end >= s.length) return null;
  final starred = m[1] != null;
  final delim = s[m.end];
  if (delim == '\n' ||
      delim == '\r' ||
      (!starred && (delim == ' ' || delim == '\t' || delim == '*' || _asciiLetter.hasMatch(delim)))) {
    return null;
  }
  for (var i = m.end + 1; i < s.length; i++) {
    if (s[i] == '\n' || s[i] == '\r') return null;
    if (s[i] == delim) return i + 1;
  }
  return null;
}

({String body, int end})? _readBalanced(
  String s,
  int start,
  String open,
  String close, {
  int maxLen = _maxHeadingChars,
  bool allowNewline = true,
}) {
  if (start >= s.length || s[start] != open) return null;
  var depth = 1;
  for (var i = start + 1; i < s.length; i++) {
    final ch = s[i];
    if (!allowNewline && (ch == '\n' || ch == '\r')) return null;
    if (ch == r'\') {
      if (i + 1 < s.length) {
        if (!allowNewline && (s[i + 1] == '\n' || s[i + 1] == '\r')) {
          return null;
        }
        i++;
      }
      continue;
    }
    if (ch == open) {
      depth++;
    } else if (ch == close && --depth == 0) {
      final len = i - (start + 1);
      return len > maxLen ? null : (body: s.substring(start + 1, i), end: i + 1);
    }
    if (i - start > maxLen + 64) return null;
  }
  return null;
}

int? _skipMath(String s, int start) {
  if (s.startsWith(r'$$', start)) {
    for (var i = start + 2; i < s.length - 1; i++) {
      if (s[i] == r'\') {
        i++;
        continue;
      }
      if (s.startsWith(r'$$', i)) return i + 2;
    }
    return s.length;
  }
  if (s.startsWith(r'\[', start) || s.startsWith(r'\(', start)) {
    final closer = s[start + 1] == '[' ? ']' : ')';
    for (var i = start + 2; i < s.length - 1; i++) {
      if (s[i] == r'\') {
        if (s[i + 1] == closer) return i + 2;
        i++;
      }
    }
    return s.length;
  }
  if (s[start] == r'$') {
    for (var i = start + 1; i < s.length; i++) {
      final ch = s[i];
      if (ch == '\n' || ch == '\r') return null;
      if (ch == r'\') {
        i++;
        continue;
      }
      if (ch == r'$') {
        return (i + 1 < s.length && s[i + 1] == r'$') ? null : i + 1;
      }
    }
  }
  return null;
}

int _skipVerbatimEnv(String s, int contentStart, String envName) {
  final endTag = '\\end{$envName}';
  final idx = s.indexOf(endTag, contentStart);
  return idx < 0 ? s.length : idx + endTag.length;
}

/// Shared protected-span skipper used across all four document scanners to
/// prevent rule drift for placeholders, fences (including 1-3 space indented
/// `~~~`), math, `\verb`/`\verb*`, `\texttt{...}`, and verbatim environments.
int? _skipProtectedSpan(
  String s,
  int i,
  int lastCloseBrace, {
  bool skipMath = true,
  bool skipVerbatimEnvs = true,
  bool skipBackslashPair = true,
}) {
  final ph = _skipInternalPlaceholder(s, i);
  if (ph != null) return ph;

  final ch = s[i];
  if (ch == '`') return _skipCodeSpan(s, i, '`');
  if (ch == '~' && s.startsWith('~~~', i)) {
    final lead = _leadingSpacesOnLine(s, i);
    if (lead != null && lead <= 3) return _skipCodeSpan(s, i, '~');
  }
  if (skipMath && ch == r'$' && !_isEscaped(s, i)) {
    final end = _skipMath(s, i);
    if (end != null) return end;
  }
  if (ch == r'\') {
    if (skipBackslashPair && s.startsWith(r'\\', i)) return i + 2;
    if (skipMath && (s.startsWith(r'\[', i) || s.startsWith(r'\(', i))) {
      return _skipMath(s, i);
    }
    final verbEnd = _skipVerb(s, i);
    if (verbEnd != null) return verbEnd;
    if (lastCloseBrace > i) {
      final tt = _textttCmd.matchAsPrefix(s, i);
      if (tt != null) {
        final argStart = _skipHorizontalSpaces(s, tt.end);
        final arg = _readBalanced(s, argStart, '{', '}', maxLen: _maxTextttChars);
        if (arg != null) return arg.end;
      }
    }
    if (skipVerbatimEnvs) {
      final env = _envTag.matchAsPrefix(s, i);
      if (env != null && env[1] == 'begin' && _verbatimEnvs.contains(env[2])) {
        return _skipVerbatimEnv(s, env.end, env[2]!);
      }
    }
  }
  return null;
}

({int bodyEnd, int end})? _findEnvironmentEnd(
  String s,
  int contentStart,
  String envName,
  int lastCloseBrace,
) {
  final stack = <String>[envName];
  var pos = contentStart;
  while (pos < s.length) {
    final skip = _skipProtectedSpan(
      s,
      pos,
      lastCloseBrace,
      skipMath: false,
    );
    if (skip != null) {
      pos = skip;
      continue;
    }
    if (s[pos] == '%' && !_isEscaped(s, pos)) {
      final next = _skipToNextLine(s, pos);
      if (next >= s.length && !s.endsWith('\n') && !s.endsWith('\r')) {
        return null;
      }
      pos = next;
      continue;
    }
    if (s[pos] == r'\') {
      final tag = _envTag.matchAsPrefix(s, pos);
      if (tag != null) {
        final tagName = tag[2]!;
        if (tag[1] == 'begin') {
          stack.add(tagName);
          if (stack.length > _maxEnvStackDepth) return null;
        } else {
          if (stack.removeLast() != tagName) return null;
          if (stack.isEmpty) return (bodyEnd: pos, end: tag.end);
        }
        pos = tag.end;
        continue;
      }
      pos += 2;
      continue;
    }
    pos++;
  }
  return null;
}

String? _normalizeSlice(String source, _DocContext ctx) {
  if (ctx.depth > _maxDocDepth) return source;
  final out = _OutBuffer();
  final lastCloseBrace = source.lastIndexOf('}');
  var i = 0;

  while (i < source.length) {
    if (ctx.stripFullLineComments && _atLineStart(source, i)) {
      final cm = _fullLineComment.matchAsPrefix(source, i);
      if (cm != null) {
        i = cm.end;
        continue;
      }
    }

    final skip = _skipProtectedSpan(source, i, lastCloseBrace);
    if (skip != null) {
      out.write(source.substring(i, skip));
      i = skip;
      continue;
    }

    final ch = source[i];
    if (ch == r'\') {
      final leadSpaces = _leadingSpacesOnLine(source, i);
      if (leadSpaces != null) {
        final hm = _headingCmd.matchAsPrefix(source, i);
        if (hm != null) {
          final parsed = _parseHeading(source, hm.end, ctx);
          if (parsed != null) {
            out.dropTrailingSpaces(leadSpaces);
            var text = parsed.text;
            if (hm[1] == 'paragraph' &&
                parsed.end < source.length &&
                !' \t\r\n'.contains(source[parsed.end]) &&
                !_headingEndPunct.hasMatch(text[text.length - 1])) {
              text = '$text ';
            }
            out.write(text);
            i = parsed.end;
            continue;
          }
        }
      }

      final noindent = _noindentCmd.matchAsPrefix(source, i);
      if (noindent != null) {
        i = noindent.end;
        continue;
      }

      final par = _parCmd.matchAsPrefix(source, i);
      if (par != null) {
        out.pendingNewline = false;
        out.write('\n');
        i = par.end;
        continue;
      }

      final qed = _qedCmd.matchAsPrefix(source, i);
      if (qed != null) {
        final prev = out.lastChar;
        final needSpace = prev.isNotEmpty && !_cjkOpenPunct.hasMatch(prev);
        final rep = needSpace ? '\u3000□' : '□';
        if (!ctx.budget.canAdd(rep.length - (qed.end - i))) return null;
        out.write(rep);
        if (ctx.qed != null) ctx.qed!.seen = true;
        i = qed.end;
        continue;
      }

      final env = _envTag.matchAsPrefix(source, i);
      if (env != null && env[1] == 'begin') {
        final envName = env[2]!;
        final bounds = _findEnvironmentEnd(
          source,
          env.end,
          envName,
          lastCloseBrace,
        );
        if (bounds == null) {
          out.write(source.substring(i));
          return out.toString();
        }
        if (!_isSupportedDocEnv(envName) ||
            bounds.bodyEnd - env.end > _maxEnvBodyChars) {
          out.write(source.substring(i, bounds.end));
          i = bounds.end;
          continue;
        }
        final converted = _convertEnvironment(
          envName,
          source,
          env.end,
          bounds.bodyEnd,
          ctx,
        );
        if (converted == null) {
          out.write(source.substring(i, bounds.end));
          i = bounds.end;
          continue;
        }
        final next = _skipOptionalSpaceAndNewline(source, bounds.end);
        if (!ctx.budget.canAdd(converted.length - (bounds.end - i))) {
          out.write(source.substring(i, bounds.end));
          i = bounds.end;
          continue;
        }
        out.writeBlock(converted);
        out.pendingNewline = next < source.length;
        i = next;
        continue;
      }
    }

    out.write(ch);
    i++;
  }
  return out.toString();
}

({String text, int end})? _parseHeading(
  String source,
  int afterCmd,
  _DocContext ctx,
) {
  var p = _skipHorizontalSpaces(source, afterCmd);
  if (p < source.length && source[p] == '[') {
    final shortArg = _readBalanced(
      source,
      p,
      '[',
      ']',
      maxLen: _maxBracketArgChars,
      allowNewline: false,
    );
    if (shortArg == null) return null;
    p = _skipHorizontalSpaces(source, shortArg.end);
  }
  final titleArg = _readBalanced(source, p, '{', '}', maxLen: _maxHeadingChars);
  if (titleArg == null ||
      titleArg.body.contains(r'\begin{') ||
      titleArg.body.contains(r'\end{')) {
    return null;
  }
  final normTitle = _normalizeSlice(
    titleArg.body,
    ctx.child(stripFullLineComments: false, keepQed: false),
  );
  if (normTitle == null) return null;
  final trimmed = _trimHorizontal(normTitle);
  if (trimmed.isEmpty) return null;
  var end = titleArg.end;
  final lbl = _labelTrailing.matchAsPrefix(source, end);
  if (lbl != null) end = lbl.end;
  return (text: trimmed, end: end);
}

String? _convertEnvironment(
  String envName,
  String source,
  int afterBegin,
  int bodyEnd,
  _DocContext ctx,
) {
  if (_wrapperEnvs.contains(envName)) {
    final probe = _skipHorizontalSpaces(source, afterBegin);
    if (probe < bodyEnd && source[probe] == '[') return null;
    final bodyStart = _skipOptionalSpaceAndNewline(source, afterBegin);
    if (bodyStart > bodyEnd) return null;
    final normBody = _normalizeSlice(
      source.substring(bodyStart, bodyEnd),
      ctx.child(stripFullLineComments: true),
    );
    if (normBody == null) return null;
    final trimmed = _trimAsciiWhitespace(normBody);
    return trimmed.isEmpty ? null : trimmed;
  }
  final thm = _theoremLabel(envName);
  if (thm != null) {
    return _convertTheoremEnv(thm, source, afterBegin, bodyEnd, ctx);
  }
  final prf = _proofLabels[envName];
  if (prf != null) {
    return _convertProofEnv(prf, source, afterBegin, bodyEnd, ctx);
  }
  if (_listEnvs.contains(envName)) {
    return _convertListEnv(envName, source, afterBegin, bodyEnd, ctx);
  }
  return null;
}

({String? title, int bodyStart})? _readOptionalEnvTitle(
  String source,
  int afterBegin,
  int bodyEnd,
) {
  final p = _skipHorizontalSpaces(source, afterBegin);
  if (p < bodyEnd && source[p] == '[') {
    final opt = _readBalanced(
      source,
      p,
      '[',
      ']',
      maxLen: _maxBracketArgChars,
      allowNewline: false,
    );
    if (opt == null || opt.end > bodyEnd || opt.body.contains(r'\begin{')) {
      return null;
    }
    return (title: opt.body, bodyStart: opt.end);
  }
  return (title: null, bodyStart: afterBegin);
}

String? _convertTheoremEnv(
  (String zh, String en) labels,
  String source,
  int afterBegin,
  int bodyEnd,
  _DocContext ctx,
) {
  final head = _readOptionalEnvTitle(source, afterBegin, bodyEnd);
  if (head == null) return null;
  var body = source.substring(head.bodyStart, bodyEnd);
  final lbl = _leadingLabel.matchAsPrefix(body);
  if (lbl != null) body = body.substring(lbl.end);

  String? normTitle;
  if (head.title != null) {
    normTitle = _normalizeSlice(
      head.title!,
      ctx.child(stripFullLineComments: false, keepQed: false),
    );
    if (normTitle == null) return null;
    normTitle = _trimHorizontal(normTitle);
  }
  final normBody = _normalizeSlice(
    body,
    ctx.child(stripFullLineComments: true, keepQed: false),
  );
  if (normBody == null) return null;
  final trimmedBody = _trimAsciiWhitespace(normBody);
  if (trimmedBody.isEmpty) return null;

  final isZh = _cjk.hasMatch(normTitle ?? '') || _cjk.hasMatch(trimmedBody);
  final hasTitle = normTitle != null && normTitle.isNotEmpty;
  final prefix = isZh
      ? (hasTitle ? '${labels.$1}（$normTitle）：' : '${labels.$1}：')
      : (hasTitle ? '${labels.$2} ($normTitle). ' : '${labels.$2}. ');
  return '$prefix$trimmedBody';
}

String? _convertProofEnv(
  ({String zh, String en, bool needsQed}) spec,
  String source,
  int afterBegin,
  int bodyEnd,
  _DocContext ctx,
) {
  final head = _readOptionalEnvTitle(source, afterBegin, bodyEnd);
  if (head == null) return null;
  var body = source.substring(head.bodyStart, bodyEnd);
  final lbl = _leadingLabel.matchAsPrefix(body);
  if (lbl != null) body = body.substring(lbl.end);

  String? normTitle;
  if (head.title != null) {
    normTitle = _normalizeSlice(
      head.title!,
      ctx.child(stripFullLineComments: false, keepQed: false),
    );
    if (normTitle == null) return null;
    normTitle = _trimHorizontal(normTitle).replaceFirst(_trailingTitlePunct, '');
  }

  final qedTracker = _QedTracker();
  final normBody = _normalizeSlice(
    body,
    ctx.child(stripFullLineComments: true, qed: qedTracker, keepQed: false),
  );
  if (normBody == null) return null;
  var trimmedBody = _trimAsciiWhitespace(normBody);
  if (trimmedBody.isEmpty) return null;

  if (spec.needsQed && !qedTracker.seen && !trimmedBody.endsWith('□')) {
    trimmedBody = '$trimmedBody\u3000□';
  }
  final isZh = _cjk.hasMatch(normTitle ?? '') || _cjk.hasMatch(trimmedBody);
  final heading = (normTitle != null && normTitle.isNotEmpty)
      ? normTitle
      : (isZh ? spec.zh : spec.en);
  return '${isZh ? '$heading：' : '$heading. '}$trimmedBody';
}

enum _CounterStyle { arabic, lowerAlpha, upperAlpha, lowerRoman, upperRoman }

class _EnumSpec {
  const _EnumSpec({
    required this.prefix,
    required this.suffix,
    required this.style,
    required this.start,
  });

  final String prefix;
  final String suffix;
  final _CounterStyle style;
  final int start;

  String? format(int n) {
    if (n < 1 || n > 399) return null;
    final token = switch (style) {
      _CounterStyle.arabic => '$n',
      _CounterStyle.lowerAlpha => n <= 26 ? String.fromCharCode(96 + n) : null,
      _CounterStyle.upperAlpha => n <= 26 ? String.fromCharCode(64 + n) : null,
      _CounterStyle.lowerRoman => _toRoman(n).toLowerCase(),
      _CounterStyle.upperRoman => _toRoman(n),
    };
    return token == null ? null : '$prefix$token$suffix';
  }
}

String _toRoman(int n) {
  const table = [
    (100, 'C'),
    (90, 'XC'),
    (50, 'L'),
    (40, 'XL'),
    (10, 'X'),
    (9, 'IX'),
    (5, 'V'),
    (4, 'IV'),
    (1, 'I'),
  ];
  final out = StringBuffer();
  var rem = n;
  for (final (value, sym) in table) {
    while (rem >= value) {
      out.write(sym);
      rem -= value;
    }
  }
  return out.toString();
}

const _benignSpacingFlags = {'nosep', 'wide'};
const _benignSpacingKeys = {
  'itemsep',
  'topsep',
  'parsep',
  'partopsep',
  'leftmargin',
  'labelsep',
  'align',
};
const _benignDescKeys = {'style', 'font'};

List<String>? _splitTopLevelComma(String spec) {
  final out = <String>[];
  var depth = 0;
  var start = 0;
  for (var i = 0; i < spec.length; i++) {
    final ch = spec[i];
    if (ch == r'\') {
      i++;
      continue;
    }
    if (ch == '{' || ch == '[') {
      depth++;
    } else if (ch == '}' || ch == ']') {
      if (depth == 0) return null;
      depth--;
    } else if (ch == ',' && depth == 0) {
      out.add(spec.substring(start, i).trim());
      start = i + 1;
    }
  }
  if (depth != 0) return null;
  out.add(spec.substring(start).trim());
  return out;
}

String _unwrapBraces(String v) {
  final t = v.trim();
  if (t.length >= 2 && t.startsWith('{') && t.endsWith('}')) {
    final b = _readBalanced(t, 0, '{', '}', maxLen: _maxBracketArgChars);
    if (b != null && b.end == t.length) return b.body;
  }
  return t;
}

_EnumSpec? _parseEnumSpec(String? rawSpec, int enumDepth) {
  final defaultSpec = switch (enumDepth) {
    1 => const _EnumSpec(prefix: '', suffix: '.', style: _CounterStyle.arabic, start: 1),
    2 => const _EnumSpec(prefix: '(', suffix: ')', style: _CounterStyle.arabic, start: 1),
    3 => const _EnumSpec(prefix: '', suffix: '.', style: _CounterStyle.lowerAlpha, start: 1),
    _ => const _EnumSpec(prefix: '(', suffix: ')', style: _CounterStyle.lowerRoman, start: 1),
  };
  if (rawSpec == null || rawSpec.trim().isEmpty) return defaultSpec;
  final spec = rawSpec.trim();

  const shortTemplates = <String, (String, String, _CounterStyle)>{
    '1.': ('', '.', _CounterStyle.arabic),
    '1)': ('', ')', _CounterStyle.arabic),
    '(1)': ('(', ')', _CounterStyle.arabic),
    'a.': ('', '.', _CounterStyle.lowerAlpha),
    'a)': ('', ')', _CounterStyle.lowerAlpha),
    '(a)': ('(', ')', _CounterStyle.lowerAlpha),
    'A.': ('', '.', _CounterStyle.upperAlpha),
    'A)': ('', ')', _CounterStyle.upperAlpha),
    '(A)': ('(', ')', _CounterStyle.upperAlpha),
    'i.': ('', '.', _CounterStyle.lowerRoman),
    'i)': ('', ')', _CounterStyle.lowerRoman),
    '(i)': ('(', ')', _CounterStyle.lowerRoman),
    'I.': ('', '.', _CounterStyle.upperRoman),
    'I)': ('', ')', _CounterStyle.upperRoman),
    '(I)': ('(', ')', _CounterStyle.upperRoman),
  };
  final short = shortTemplates[spec];
  if (short != null) {
    return _EnumSpec(prefix: short.$1, suffix: short.$2, style: short.$3, start: 1);
  }

  final entries = _splitTopLevelComma(spec);
  if (entries == null) return null;
  var prefix = defaultSpec.prefix;
  var suffix = defaultSpec.suffix;
  var style = defaultSpec.style;
  var start = 1;
  for (final entry in entries) {
    if (entry.isEmpty || _benignSpacingFlags.contains(entry)) continue;
    final eq = entry.indexOf('=');
    if (eq <= 0) return null;
    final key = entry.substring(0, eq).trim();
    final value = entry.substring(eq + 1).trim();
    if (_benignSpacingKeys.contains(key)) continue;
    if (key == 'start') {
      final parsed = int.tryParse(value);
      if (parsed == null || parsed < 1 || parsed > 100) return null;
      start = parsed;
      continue;
    }
    if (key == 'label') {
      final tpl = _unwrapBraces(value);
      final matches = _enumCounterToken.allMatches(tpl).toList();
      if (matches.length != 1) return null;
      final m = matches.single;
      final pre = tpl.substring(0, m.start);
      final suf = tpl.substring(m.end);
      if (pre.contains(r'\') ||
          suf.contains(r'\') ||
          !_safeEnumAffix.hasMatch(pre) ||
          !_safeEnumAffix.hasMatch(suf)) {
        return null;
      }
      prefix = pre;
      suffix = suf;
      style = switch (m[1]!) {
        'arabic' => _CounterStyle.arabic,
        'alph' => _CounterStyle.lowerAlpha,
        'Alph' => _CounterStyle.upperAlpha,
        'roman' => _CounterStyle.lowerRoman,
        _ => _CounterStyle.upperRoman,
      };
      continue;
    }
    return null;
  }
  return _EnumSpec(prefix: prefix, suffix: suffix, style: style, start: start);
}

const _itemizeLabelMap = <String, String>{
  '•': '•',
  r'\textbullet': '•',
  r'$\bullet$': '•',
  '*': '*',
  r'$\ast$': '*',
  '-': '-',
  '--': '–',
  r'$\circ$': '◦',
};

String? _parseItemizeBullet(String? rawSpec) {
  if (rawSpec == null || rawSpec.trim().isEmpty) return '•';
  final entries = _splitTopLevelComma(rawSpec.trim());
  if (entries == null) return null;
  var bullet = '•';
  for (final entry in entries) {
    if (entry.isEmpty || _benignSpacingFlags.contains(entry)) continue;
    final eq = entry.indexOf('=');
    if (eq <= 0) return null;
    final key = entry.substring(0, eq).trim();
    final value = entry.substring(eq + 1).trim();
    if (_benignSpacingKeys.contains(key)) continue;
    if (key == 'label') {
      final mapped = _itemizeLabelMap[_unwrapBraces(value)];
      if (mapped == null) return null;
      bullet = mapped;
      continue;
    }
    return null;
  }
  return bullet;
}

bool _validateDescriptionSpec(String? rawSpec) {
  if (rawSpec == null || rawSpec.trim().isEmpty) return true;
  final entries = _splitTopLevelComma(rawSpec.trim());
  if (entries == null) return false;
  for (final entry in entries) {
    if (entry.isEmpty || _benignSpacingFlags.contains(entry)) continue;
    final eq = entry.indexOf('=');
    if (eq <= 0) return false;
    final key = entry.substring(0, eq).trim();
    if (!_benignSpacingKeys.contains(key) && !_benignDescKeys.contains(key)) {
      return false;
    }
  }
  return true;
}

String _protectMarker(String raw, _DocContext ctx) =>
    ctx.protectListMarker != null && _mdListMarker.hasMatch(raw)
    ? ctx.protectListMarker!(raw)
    : raw;

String? _convertListEnv(
  String envName,
  String source,
  int afterBegin,
  int bodyEnd,
  _DocContext ctx,
) {
  final nextListDepth = ctx.listDepth + 1;
  if (nextListDepth > _maxListDepth) return null;
  final nextEnumDepth =
      envName == 'enumerate' ? ctx.enumDepth + 1 : ctx.enumDepth;

  final p = _skipHorizontalSpaces(source, afterBegin);
  String? rawSpec;
  var bodyStart = afterBegin;
  if (p < bodyEnd && source[p] == '[') {
    final opt = _readBalanced(
      source,
      p,
      '[',
      ']',
      maxLen: _maxBracketArgChars,
      allowNewline: false,
    );
    if (opt == null || opt.end > bodyEnd) return null;
    rawSpec = opt.body;
    bodyStart = opt.end;
  }

  _EnumSpec? enumSpec;
  String? bullet;
  if (envName == 'enumerate') {
    enumSpec = _parseEnumSpec(rawSpec, nextEnumDepth);
    if (enumSpec == null) return null;
  } else if (envName == 'itemize') {
    bullet = _parseItemizeBullet(rawSpec);
    if (bullet == null) return null;
  } else if (!_validateDescriptionSpec(rawSpec)) {
    return null;
  }

  final split = _splitListItems(source.substring(bodyStart, bodyEnd));
  if (split == null || split.isEmpty || split.length > _maxListItems) {
    return null;
  }

  final lines = <String>[];
  var counter = enumSpec?.start ?? 1;
  final itemCtx = ctx.child(
    enumDepth: nextEnumDepth,
    listDepth: nextListDepth,
    stripFullLineComments: true,
  );

  for (final item in split) {
    String? normLabel;
    if (item.label != null) {
      normLabel = _normalizeSlice(
        item.label!,
        itemCtx.child(stripFullLineComments: false, keepQed: false),
      );
      if (normLabel == null) return null;
      normLabel = _trimHorizontal(normLabel);
    }
    final normBody = _normalizeSlice(item.body, itemCtx);
    if (normBody == null) return null;
    final bodyText = _trimItemBody(normBody);
    if (bodyText.isEmpty && (normLabel == null || normLabel.isEmpty)) {
      return null;
    }

    final listIndent = nextListDepth > 1 ? '\u3000' * (nextListDepth - 1) : '';
    if (envName == 'enumerate') {
      String marker;
      if (normLabel != null) {
        marker = normLabel.isEmpty ? '' : '${_protectMarker(normLabel, ctx)} ';
      } else {
        final formatted = enumSpec!.format(counter);
        if (formatted == null) return null;
        marker = '${_protectMarker(formatted, ctx)} ';
        counter++;
      }
      lines.add('$listIndent$marker$bodyText'.trimRight());
    } else if (envName == 'itemize') {
      final rawMarker = normLabel ?? bullet!;
      final marker = rawMarker.isEmpty ? '' : '${_protectMarker(rawMarker, ctx)} ';
      lines.add('$listIndent$marker$bodyText'.trimRight());
    } else {
      if (normLabel != null && normLabel.isNotEmpty) {
        final isZh = _cjk.hasMatch(normLabel) || _cjk.hasMatch(bodyText);
        final sep = _descEndPunct.hasMatch(normLabel)
            ? ' '
            : (isZh ? '：' : ': ');
        lines.add(
          '$listIndent${bodyText.isEmpty ? normLabel : '$normLabel$sep$bodyText'}',
        );
      } else {
        lines.add('$listIndent$bodyText');
      }
    }
  }
  return lines.join('\n');
}

String _trimItemBody(String text) {
  final trimmed = _trimAsciiWhitespace(text);
  if (trimmed.isEmpty) return '';
  final lastCloseBrace = trimmed.lastIndexOf('}');
  final out = StringBuffer();
  var i = 0;
  while (i < trimmed.length) {
    final skip = _skipProtectedSpan(trimmed, i, lastCloseBrace);
    if (skip != null) {
      out.write(trimmed.substring(i, skip));
      i = skip;
      continue;
    }
    final ch = trimmed[i];
    if (ch == r'\') {
      final env = _envTag.matchAsPrefix(trimmed, i);
      if (env != null && env[1] == 'begin') {
        final bounds = _findEnvironmentEnd(
          trimmed,
          env.end,
          env[2]!,
          lastCloseBrace,
        );
        if (bounds != null) {
          out.write(trimmed.substring(i, bounds.end));
          i = bounds.end;
          continue;
        }
      }
    }
    if (_atLineStart(trimmed, i) && (ch == ' ' || ch == '\t')) {
      i = _skipHorizontalSpaces(trimmed, i);
      continue;
    }
    out.write(ch);
    i++;
  }
  return out.toString();
}

bool _isAllowedListPreamble(String preamble) {
  var p = 0;
  while (p < preamble.length) {
    if (_atLineStart(preamble, p)) {
      final cm = _fullLineComment.matchAsPrefix(preamble, p);
      if (cm != null) {
        p = cm.end;
        continue;
      }
    }
    final ch = preamble[p];
    if (ch == ' ' || ch == '\t' || ch == '\r' || ch == '\n') {
      p++;
      continue;
    }
    final tl = _tightlistCmd.matchAsPrefix(preamble, p);
    if (tl != null) {
      p = tl.end;
      continue;
    }
    final sl = _setlengthCmd.matchAsPrefix(preamble, p);
    if (sl != null) {
      final a1Start = _skipHorizontalSpaces(preamble, sl.end);
      final int? a1End;
      if (a1Start < preamble.length && preamble[a1Start] == '{') {
        a1End = _readBalanced(preamble, a1Start, '{', '}', maxLen: 64)?.end;
      } else {
        a1End = _singleControlWord.matchAsPrefix(preamble, a1Start)?.end;
      }
      if (a1End == null) return false;
      final a2 = _readBalanced(
        preamble,
        _skipHorizontalSpaces(preamble, a1End),
        '{',
        '}',
        maxLen: 64,
      );
      if (a2 == null) return false;
      p = a2.end;
      continue;
    }
    return false;
  }
  return true;
}

List<({String? label, String body})>? _splitListItems(String body) {
  final lastCloseBrace = body.lastIndexOf('}');
  final items = <({String? label, int bodyStart, int end})>[];
  var pos = 0;
  var firstItemPos = -1;
  var lastBodyStart = -1;
  String? lastLabel;

  while (pos < body.length) {
    if (_atLineStart(body, pos)) {
      final cm = _fullLineComment.matchAsPrefix(body, pos);
      if (cm != null) {
        pos = cm.end;
        continue;
      }
    }
    final skip = _skipProtectedSpan(body, pos, lastCloseBrace);
    if (skip != null) {
      pos = skip;
      continue;
    }
    if (body[pos] == r'\') {
      final env = _envTag.matchAsPrefix(body, pos);
      if (env != null && env[1] == 'begin') {
        final bounds = _findEnvironmentEnd(
          body,
          env.end,
          env[2]!,
          lastCloseBrace,
        );
        if (bounds == null) return null;
        pos = bounds.end;
        continue;
      }
      final item = _itemCmd.matchAsPrefix(body, pos);
      if (item != null) {
        if (firstItemPos < 0) {
          firstItemPos = pos;
          if (!_isAllowedListPreamble(body.substring(0, firstItemPos))) {
            return null;
          }
        } else {
          items.add((label: lastLabel, bodyStart: lastBodyStart, end: pos));
          if (items.length >= _maxListItems) return null;
        }
        final optStart = _skipHorizontalSpaces(body, item.end);
        if (optStart < body.length && body[optStart] == '[') {
          final opt = _readBalanced(
            body,
            optStart,
            '[',
            ']',
            maxLen: _maxBracketArgChars,
            allowNewline: false,
          );
          if (opt == null || opt.body.contains(r'\begin{')) return null;
          lastLabel = opt.body;
          lastBodyStart = opt.end;
          pos = opt.end;
        } else {
          lastLabel = null;
          lastBodyStart = item.end;
          pos = item.end;
        }
        continue;
      }
      pos += 2;
      continue;
    }
    pos++;
  }

  if (firstItemPos < 0) return null;
  items.add((label: lastLabel, bodyStart: lastBodyStart, end: body.length));
  return [
    for (final it in items)
      (label: it.label, body: body.substring(it.bodyStart, it.end)),
  ];
}
