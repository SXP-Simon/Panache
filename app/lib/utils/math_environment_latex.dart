import 'math_segments.dart';

const _literalBoxCommands = {
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
  'textnormal',
  'textsf',
  'textup',
  'textmd',
  'mbox',
  'hbox',
  'fbox',
};

const _forbiddenNestedMathEnvs = {
  'subequations',
  'eqnarray',
  'eqnarray*',
  'displaymath',
  'math',
};

const _maxEnvDepth = 64;
const _maxLeftEqnDepth = 8;

final _asciiLetter = RegExp(r'[A-Za-z]');
final _controlWord = RegExp(r'\\([A-Za-z]+)');
final _envTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _outerOpenEnv = RegExp(
  r'\\begin\{(subequations|eqnarray\*?|displaymath|math)\}',
);
final _metadataHint = RegExp(r'\\(?:label|nonumber|notag)(?![A-Za-z])');
final _horizontalSpace = RegExp(r'[ \t]*');
final _lineComment = RegExp(r'%[^\r\n]*');
final _whitespaceChar = RegExp(r'\s');
final _lineBreakChar = RegExp(r'[\r\n]');
final _dimensionSpacingArg = RegExp(
  r'[ \t]*\[[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);
final _crCommand = RegExp(r'\\cr(?![A-Za-z])');
final _labelCommand = RegExp(r'\\label(?![A-Za-z])');
final _starOpt = RegExp(r'[ \t]*\*');
final _leadCommentLine = RegExp(r'[ \t]*(?:%[^\r\n]*)?\r?\n');
final _emptyResidue = RegExp(
  r'\\(?:begin|end)\{[A-Za-z0-9*]+\}'
  r'|\\(?:mathrm|mathbf|mathit|mathsf|mathtt)\{\s*\}'
  r'|\\(?:displaystyle|textstyle|scriptstyle|scriptscriptstyle)(?![A-Za-z])'
  r'|\\(?:q?quad|enspace|thinspace|medspace|thickspace)(?![A-Za-z])'
  r'|\\[,;:! ]|\\\\|(?<!\\)\\cr(?![A-Za-z])|[&~\s]+',
);

/// Returns the index of the next `\n` or `\r` at or after [start], or `-1`.
int nextLineBreak(String source, int start) {
  final lf = source.indexOf('\n', start);
  final cr = source.indexOf('\r', start);
  if (lf == -1) return cr;
  if (cr == -1) return lf;
  return lf < cr ? lf : cr;
}

/// Returns the index immediately after a closed `\verb` or `\verb*` span,
/// where [afterVerbWord] points right after the `verb` control word.
int? verbCommandEnd(String source, int afterVerbWord) {
  var i = afterVerbWord;
  final star = i < source.length && source[i] == '*';
  if (star) i++;
  if (i >= source.length) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (!star && _asciiLetter.hasMatch(delim)) return null;
  final lineEnd = nextLineBreak(source, i + 1);
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

/// Reads a balanced `{...}` argument starting at or after [start] (skipping
/// whitespace), ignoring escaped characters and `\verb`/`\verb*` spans.
({String body, int end})? readBracedArg(String source, int start) {
  var pos = start;
  while (pos < source.length && _whitespaceChar.hasMatch(source[pos])) {
    pos++;
  }
  if (pos >= source.length || source[pos] != '{') return null;
  var depth = 1;
  var i = pos + 1;
  while (i < source.length) {
    final c = source[i];
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(source, i);
      if (word != null && word[1] == 'verb') {
        final stop = verbCommandEnd(source, word.end);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      i += 2;
      continue;
    }
    if (c == '{') {
      if (++depth > _maxEnvDepth) return null;
    } else if (c == '}') {
      if (--depth == 0) {
        return (body: source.substring(pos + 1, i), end: i + 1);
      }
    }
    i++;
  }
  return null;
}

/// Returns true when [source] contains an unescaped `\verb` command outside
/// `%` comments.
bool hasVerbCommand(String source) {
  for (var i = 0; i < source.length; i++) {
    final c = source[i];
    if (c == '%') {
      final nl = nextLineBreak(source, i);
      i = nl == -1 ? source.length : nl;
      continue;
    }
    if (c != r'\') continue;
    final word = _controlWord.matchAsPrefix(source, i);
    if (word != null) {
      if (word[1] == 'verb') return true;
      i = word.end - 1;
    } else {
      i++;
    }
  }
  return false;
}

int _skipComment(String source, int start) {
  final nl = nextLineBreak(source, start);
  return nl == -1 ? source.length : nl;
}

int _skipWhitespaceAndComments(String source, int start) {
  var i = start;
  while (i < source.length) {
    if (_whitespaceChar.hasMatch(source[i])) {
      i++;
      continue;
    }
    if (source[i] == '%') {
      i = _skipComment(source, i);
      continue;
    }
    break;
  }
  return i;
}

bool _endsWithControlWord(String value) {
  var i = value.length;
  while (i > 0 && _asciiLetter.hasMatch(value[i - 1])) {
    i--;
  }
  if (i == value.length) return false;
  var backslashes = 0;
  while (i > 0 && value[i - 1] == r'\') {
    backslashes++;
    i--;
  }
  return backslashes.isOdd;
}

void _separateAfterRemovedLabel(StringBuffer out, String source, int nextIdx) {
  if (nextIdx < source.length &&
      _asciiLetter.hasMatch(source[nextIdx]) &&
      _endsWithControlWord(out.toString())) {
    out.write(' ');
  }
}

/// Removes unescaped `%` line comments while preserving escaped `\%` tokens.
String _stripUnescapedComments(String value) {
  if (!value.contains('%')) return value;
  final out = StringBuffer();
  var i = 0;
  while (i < value.length) {
    final c = value[i];
    if (c == r'\') {
      final end = (i + 2).clamp(0, value.length);
      out.write(value.substring(i, end));
      i = end;
      continue;
    }
    if (c == '%') {
      i = _skipComment(value, i);
      continue;
    }
    out.write(c);
    i++;
  }
  return out.toString();
}

bool _isEffectivelyEmptyMath(String value) {
  var residual = _stripUnescapedComments(value);
  while (true) {
    final next = residual.replaceAll(_emptyResidue, '');
    if (next == residual) return residual.isEmpty;
    residual = next;
  }
}

bool _hasNoVisibleSource(String value) {
  var i = 0;
  while (i < value.length) {
    if (_whitespaceChar.hasMatch(value[i])) {
      i++;
      continue;
    }
    if (value[i] == '%') {
      i = _skipComment(value, i);
      continue;
    }
    return false;
  }
  return true;
}

int _backtickSpanEnd(String text, int start) {
  var count = 1;
  while (start + count < text.length && text[start + count] == '`') {
    count++;
  }
  final fence = '`' * count;
  var end = text.indexOf(fence, start + count);
  while (end >= 0 &&
      ((end > 0 && text[end - 1] == '`') ||
          (end + count < text.length && text[end + count] == '`'))) {
    end = text.indexOf(fence, end + count);
  }
  final newline = nextLineBreak(text, start);
  if (end >= 0) return end + count;
  return count >= 3 || newline < 0 ? text.length : newline;
}

/// Finds the end offset immediately after the matching `\end{name}`, where
/// [contentStart] points right after `\begin{name}`. Skips `%` comments,
/// backtick code spans, and `\verb`/`\verb*` spans.
int? _findMatchingEnvEnd(String text, int contentStart, String name) {
  final stack = <String>[name];
  var i = contentStart;
  while (i < text.length) {
    final c = text[i];
    if (c == '`') {
      i = _backtickSpanEnd(text, i);
      continue;
    }
    if (c == '%') {
      i = _skipComment(text, i);
      continue;
    }
    if (c != r'\') {
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(text, i);
    if (word != null && word[1] == 'verb') {
      final stop = verbCommandEnd(text, word.end);
      if (stop != null) {
        i = stop;
        continue;
      }
      i = word.end;
      continue;
    }
    final tag = _envTag.matchAsPrefix(text, i);
    if (tag == null) {
      i += word != null ? word[0]!.length : 2;
      continue;
    }
    i = tag.end;
    if (tag[1] == 'begin') {
      stack.add(tag[2]!);
      if (stack.length > _maxEnvDepth) return null;
    } else {
      if (stack.removeLast() != tag[2]) return null;
      if (stack.isEmpty) return i;
    }
  }
  return null;
}

bool _containsEnv(String source, Set<String> names) {
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i);
      continue;
    }
    if (c != r'\') {
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(source, i);
    if (word != null && word[1] == 'verb') {
      final stop = verbCommandEnd(source, word.end);
      i = stop ?? word.end;
      continue;
    }
    if (word != null && _literalBoxCommands.contains(word[1])) {
      final arg = readBracedArg(source, word.end);
      if (arg != null) {
        i = arg.end;
        continue;
      }
      i = word.end;
      continue;
    }
    final tag = _envTag.matchAsPrefix(source, i);
    if (tag != null && tag[1] == 'begin' && names.contains(tag[2])) {
      return true;
    }
    i += word != null ? word[0]!.length : 2;
  }
  return false;
}

/// Strips `\label{...}`, `\nonumber`, and `\notag` outside `%` comments,
/// `\verb`/`\verb*`, and literal box commands (`\text`, `\textrm`, etc.).
/// When [allowEmpty] is false (default), returns [mathSource] unchanged if
/// stripping leaves only empty residue. Inserts a separating space when
/// removing `\label{...}` would glue a preceding control word to a letter.
String stripEquationMetadata(String mathSource, {bool allowEmpty = false}) {
  if (!withinMathBudget(mathSource) || !_metadataHint.hasMatch(mathSource)) {
    return mathSource;
  }
  final out = StringBuffer();
  var changed = false;
  var i = 0;
  while (i < mathSource.length) {
    final c = mathSource[i];
    if (c == '%') {
      final end = _skipComment(mathSource, i);
      out.write(mathSource.substring(i, end));
      i = end;
      continue;
    }
    if (c != r'\') {
      out.write(c);
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(mathSource, i);
    if (word == null) {
      final end = (i + 2).clamp(0, mathSource.length);
      out.write(mathSource.substring(i, end));
      i = end;
      continue;
    }
    final name = word[1]!;
    if (name == 'verb') {
      final stop = verbCommandEnd(mathSource, word.end);
      final end = stop ?? word.end;
      out.write(mathSource.substring(i, end));
      i = end;
      continue;
    }
    if (_literalBoxCommands.contains(name)) {
      final arg = readBracedArg(mathSource, word.end);
      final end = arg?.end ?? word.end;
      out.write(mathSource.substring(i, end));
      i = end;
      continue;
    }
    if (name == 'nonumber' || name == 'notag') {
      changed = true;
      i = word.end;
      continue;
    }
    if (name == 'label') {
      final arg = readBracedArg(mathSource, word.end);
      if (arg != null && !hasVerbCommand(arg.body)) {
        changed = true;
        _separateAfterRemovedLabel(out, mathSource, arg.end);
        i = arg.end;
        continue;
      }
      out.write(word[0]);
      i = word.end;
      continue;
    }
    out.write(word[0]);
    i = word.end;
  }
  if (!changed) return mathSource;
  final result = out.toString();
  if (!allowEmpty && _isEffectivelyEmptyMath(result)) return mathSource;
  return result;
}

/// Normalizes outer `subequations`, `eqnarray`/`eqnarray*`, `displaymath`, and
/// `math` environments within a single math formula source. Unsupported or
/// malformed structures return [source] verbatim.
String normalizeMathEnvironments(String source) {
  if (!withinMathBudget(source) || !source.contains(r'\begin{')) {
    return source;
  }
  return _normalizeOuter(
    source,
    allowSubequations: true,
    allowMathWrapper: true,
  );
}

String _normalizeOuter(
  String s, {
  required bool allowSubequations,
  required bool allowMathWrapper,
}) {
  final lead = _skipWhitespaceAndComments(s, 0);
  final open = _outerOpenEnv.matchAsPrefix(s, lead);
  if (open == null) return s;
  final name = open[1]!;
  final close = _findMatchingEnvEnd(s, open.end, name);
  if (close == null) return s;
  final trail = _skipWhitespaceAndComments(s, close);
  if (trail != s.length) return s;
  final inner = s.substring(open.end, close - '\\end{$name}'.length);

  switch (name) {
    case 'subequations':
      if (!allowSubequations) return s;
      final trimmed = trimSubequationsInner(inner);
      // Inside a math-delimited subequations block ($$...$$), inline \begin{math}
      // is invalid as display payload; standalone subequations is handled at text level.
      if (_containsEnv(trimmed, const {'subequations', 'math'})) return s;
      final stripped = stripEquationMetadata(trimmed, allowEmpty: true);
      if (_isEffectivelyEmptyMath(stripped)) return s;
      final normalized = _normalizeOuter(
        stripped,
        allowSubequations: false,
        allowMathWrapper: true,
      );
      return normalized.trim();
    case 'displaymath':
    case 'math':
      if (!allowMathWrapper) return s;
      if (_containsEnv(inner, _forbiddenNestedMathEnvs)) return s;
      if (_hasNoVisibleSource(inner)) return s;
      return inner.trim();
    case 'eqnarray':
    case 'eqnarray*':
      if (!allowMathWrapper) return s;
      return _convertEqnarrayBody(inner) ?? s;
    default:
      return s;
  }
}

String _escapeLiteralBoxAmpersands(String boxSource) {
  final out = StringBuffer();
  var i = 0;
  while (i < boxSource.length) {
    final c = boxSource[i];
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(boxSource, i);
      if (word != null && word[1] == 'verb') {
        final stop = verbCommandEnd(boxSource, word.end);
        final end = stop ?? word.end;
        out.write(boxSource.substring(i, end));
        i = end;
        continue;
      }
      final end = (i + 2).clamp(0, boxSource.length);
      out.write(boxSource.substring(i, end));
      i = end;
      continue;
    }
    if (c == '&') {
      out.write(r'\&');
    } else {
      out.write(c);
    }
    i++;
  }
  return out.toString();
}

String? _cleanEqnarrayCell(String cell, {int leftEqnDepth = 0}) {
  if (leftEqnDepth > _maxLeftEqnDepth) return null;
  final out = StringBuffer();
  var i = 0;
  while (i < cell.length) {
    final c = cell[i];
    if (c != r'\') {
      out.write(c);
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(cell, i);
    if (word == null) {
      final end = (i + 2).clamp(0, cell.length);
      out.write(cell.substring(i, end));
      i = end;
      continue;
    }
    final name = word[1]!;
    if (name == 'verb') {
      final stop = verbCommandEnd(cell, word.end);
      final end = stop ?? word.end;
      out.write(cell.substring(i, end));
      i = end;
      continue;
    }
    if (_literalBoxCommands.contains(name)) {
      final arg = readBracedArg(cell, word.end);
      if (arg == null) {
        out.write(word[0]);
        i = word.end;
      } else {
        final prefix = cell.substring(i, arg.end - arg.body.length - 1);
        out.write('$prefix${_escapeLiteralBoxAmpersands(arg.body)}}');
        i = arg.end;
      }
      continue;
    }
    if (name == 'nonumber' || name == 'notag') {
      i = word.end;
      continue;
    }
    if (name == 'label') {
      final arg = readBracedArg(cell, word.end);
      if (arg == null || hasVerbCommand(arg.body)) return null;
      _separateAfterRemovedLabel(out, cell, arg.end);
      i = arg.end;
      continue;
    }
    if (name == 'lefteqn') {
      final arg = readBracedArg(cell, word.end);
      if (arg == null) return null;
      final inner = _cleanEqnarrayCell(
        arg.body,
        leftEqnDepth: leftEqnDepth + 1,
      );
      if (inner == null) return null;
      if (inner.isNotEmpty) out.write('{$inner}');
      i = arg.end;
      continue;
    }
    out.write(word[0]);
    i = word.end;
  }
  return out.toString().trim();
}

String? _convertEqnarrayBody(String body) {
  if (_containsEnv(body, _forbiddenNestedMathEnvs)) return null;
  final rows = <List<String>>[];
  var currentRow = <String>[];
  var currentCell = StringBuffer();
  final envStack = <String>[];
  var braceDepth = 0;

  void finishRow() {
    currentRow.add(currentCell.toString());
    currentCell = StringBuffer();
    rows.add(currentRow);
    currentRow = <String>[];
  }

  var i = 0;
  while (i < body.length) {
    final c = body[i];
    if (c == '%') {
      i = _skipComment(body, i);
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(body, i);
      if (word != null && word[1] == 'verb') {
        final stop = verbCommandEnd(body, word.end);
        final end = stop ?? word.end;
        currentCell.write(body.substring(i, end));
        i = end;
        continue;
      }
      if (word != null && _literalBoxCommands.contains(word[1])) {
        final arg = readBracedArg(body, word.end);
        final end = arg?.end ?? word.end;
        currentCell.write(body.substring(i, end));
        i = end;
        continue;
      }
      if (braceDepth == 0 && envStack.isEmpty) {
        if (i + 1 < body.length && body[i + 1] == r'\') {
          var end = i + 2;
          final starMatch = _starOpt.matchAsPrefix(body, end);
          if (starMatch != null) end = starMatch.end;
          final spaceArg = _dimensionSpacingArg.matchAsPrefix(body, end);
          if (spaceArg != null) end = spaceArg.end;
          finishRow();
          i = end;
          continue;
        }
        final cr = _crCommand.matchAsPrefix(body, i);
        if (cr != null) {
          finishRow();
          i = cr.end;
          continue;
        }
      }
      if (braceDepth == 0) {
        final tag = _envTag.matchAsPrefix(body, i);
        if (tag != null) {
          if (tag[1] == 'begin') {
            envStack.add(tag[2]!);
            if (envStack.length > _maxEnvDepth) return null;
          } else {
            if (envStack.isEmpty || envStack.removeLast() != tag[2]) {
              return null;
            }
          }
          currentCell.write(tag[0]);
          i = tag.end;
          continue;
        }
      }
      final end = word?.end ?? (i + 2).clamp(0, body.length);
      currentCell.write(body.substring(i, end));
      i = end;
      continue;
    }
    if (c == '{') {
      if (++braceDepth > _maxEnvDepth) return null;
      currentCell.write(c);
      i++;
      continue;
    }
    if (c == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
      currentCell.write(c);
      i++;
      continue;
    }
    if (c == '&' && braceDepth == 0 && envStack.isEmpty) {
      currentRow.add(currentCell.toString());
      currentCell = StringBuffer();
      i++;
      continue;
    }
    currentCell.write(c);
    i++;
  }
  if (braceDepth != 0 || envStack.isNotEmpty) return null;
  currentRow.add(currentCell.toString());
  rows.add(currentRow);

  final formattedRows = <String>[];
  for (final rawCells in rows) {
    if (rawCells.length > 3) return null;
    final cleaned = <String>[];
    for (final rawCell in rawCells) {
      final value = _cleanEqnarrayCell(rawCell);
      if (value == null) return null;
      cleaned.add(value);
    }
    if (cleaned.every((cell) => cell.isEmpty)) continue;
    final c0 = cleaned[0];
    if (cleaned.length == 1) {
      formattedRows.add('$c0 &');
    } else if (cleaned.length == 2) {
      final c1 = cleaned[1];
      formattedRows.add(c1.isEmpty ? '$c0 &' : '$c0 & $c1');
    } else {
      final c1 = cleaned[1];
      final c2 = cleaned[2];
      if (c1.isNotEmpty && c2.isNotEmpty) {
        formattedRows.add('$c0 & $c1 $c2');
      } else if (c1.isNotEmpty) {
        formattedRows.add('$c0 & $c1');
      } else if (c2.isNotEmpty) {
        formattedRows.add('$c0 & $c2');
      } else {
        formattedRows.add('$c0 &');
      }
    }
  }
  if (formattedRows.isEmpty) return null;
  return '\\begin{aligned}\n${formattedRows.join(' \\\\\n')}\n\\end{aligned}';
}

/// Validates a `\begin{subequations}...\end{subequations}` block at [start]
/// and returns its opening wrapper end (same line only, preserving line breaks),
/// closing tag start, and closing tag end.
({int openEnd, int closeStart, int closeEnd})? matchValidSubequationsAt(
  String text,
  int start,
) {
  const openTag = r'\begin{subequations}';
  const closeTag = r'\end{subequations}';
  if (!text.startsWith(openTag, start)) return null;
  final contentStart = start + openTag.length;
  final closeEnd = _findMatchingEnvEnd(text, contentStart, 'subequations');
  if (closeEnd == null) return null;
  final full = text.substring(start, closeEnd);
  if (!withinMathBudget(full)) return null;
  final closeStart = closeEnd - closeTag.length;
  final rawInner = text.substring(contentStart, closeStart);
  if (_containsEnv(rawInner, const {'subequations'})) return null;

  var openEnd = contentStart;
  openEnd = _horizontalSpace.matchAsPrefix(text, openEnd)!.end;
  final labelMatch = _labelCommand.matchAsPrefix(text, openEnd);
  if (labelMatch != null) {
    final arg = _readSameLineBracedArg(text, labelMatch.end);
    if (arg != null && !hasVerbCommand(arg.body)) {
      openEnd = arg.end;
      openEnd = _horizontalSpace.matchAsPrefix(text, openEnd)!.end;
    }
  }
  final comment = _lineComment.matchAsPrefix(text, openEnd);
  if (comment != null) openEnd = comment.end;
  return (openEnd: openEnd, closeStart: closeStart, closeEnd: closeEnd);
}

({String body, int end})? _readSameLineBracedArg(String source, int start) {
  final pos = _horizontalSpace.matchAsPrefix(source, start)!.end;
  if (pos >= source.length || source[pos] != '{') return null;
  final arg = readBracedArg(source, pos);
  if (arg == null) return null;
  if (source.substring(pos, arg.end).contains(_lineBreakChar)) return null;
  return arg;
}

/// Removes optional leading/trailing `\label{...}` metadata, wrapper comments,
/// and outer blank padding inside a `subequations` body in linear time.
/// Malformed labels or labels containing `\verb` are left intact.
String trimSubequationsInner(String rawInner) {
  var start = 0;
  final end = rawInner.length;

  while (start < end) {
    final leadLine = _leadCommentLine.matchAsPrefix(rawInner, start);
    if (leadLine != null) {
      start = leadLine.end;
      continue;
    }
    final afterWs = _horizontalSpace.matchAsPrefix(rawInner, start)!.end;
    final label = _labelCommand.matchAsPrefix(rawInner, afterWs);
    if (label == null) break;
    final arg = readBracedArg(rawInner, label.end);
    if (arg == null || arg.end > end || hasVerbCommand(arg.body)) break;
    var next = _horizontalSpace.matchAsPrefix(rawInner, arg.end)!.end;
    final comment = _lineComment.matchAsPrefix(rawInner, next);
    if (comment != null && comment.end <= end) next = comment.end;
    if (next < end && rawInner[next] == '\r') next++;
    if (next < end && rawInner[next] == '\n') next++;
    start = next;
  }

  final body = rawInner.substring(start, end);
  final cutAt = _trailingMetadataStart(body);
  return (cutAt == null ? body : body.substring(0, cutAt))
      .replaceFirst(RegExp(r'^[ \t]+(?=\r?\n)'), '')
      .trimRight();
}

/// Single linear forward pass returning the start offset of a trailing run of
/// valid `\label{...}` tags, `%` comments, and whitespace outside `\verb` and
/// literal box commands (`\text`, `\textrm`, etc.).
int? _trailingMetadataStart(String text) {
  int? runStart;
  var sawLabel = false;
  var i = 0;
  while (i < text.length) {
    final c = text[i];
    if (_whitespaceChar.hasMatch(c)) {
      i++;
      continue;
    }
    if (c == '%') {
      i = _skipComment(text, i);
      continue;
    }
    if (c != r'\') {
      runStart = null;
      sawLabel = false;
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(text, i);
    if (word == null) {
      runStart = null;
      sawLabel = false;
      i += 2;
      continue;
    }
    final name = word[1]!;
    if (name == 'verb') {
      final stop = verbCommandEnd(text, word.end);
      runStart = null;
      sawLabel = false;
      i = stop ?? word.end;
      continue;
    }
    if (_literalBoxCommands.contains(name)) {
      final arg = readBracedArg(text, word.end);
      runStart = null;
      sawLabel = false;
      i = arg?.end ?? word.end;
      continue;
    }
    if (name == 'label') {
      final arg = readBracedArg(text, word.end);
      if (arg != null && !hasVerbCommand(arg.body)) {
        runStart ??= i;
        sawLabel = true;
        i = arg.end;
        continue;
      }
    }
    runStart = null;
    sawLabel = false;
    i = word.end;
  }
  return sawLabel ? runStart : null;
}
