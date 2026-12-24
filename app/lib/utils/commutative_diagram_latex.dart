import 'math_segments.dart';

const _maxDiagramDepth = 8;
const _maxBraceDepth = 64;
const _maxMatrixDim = 32;
const _maxXyDim = 16;
const _maxSliceLength = 16000;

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

const _oneArgLabelCommands = {
  'mathrm',
  'mathbf',
  'mathit',
  'mathsf',
  'mathtt',
  'mathbb',
  'mathcal',
  'mathfrak',
  'boldsymbol',
  'bm',
  'bold',
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
  'operatorname',
  'hat',
  'widehat',
  'bar',
  'overline',
  'underline',
  'vec',
  'tilde',
  'widetilde',
  'dot',
  'ddot',
  'breve',
  'acute',
  'grave',
  'check',
};

const _rejectedXyLabelCommands = {
  'frac',
  'dfrac',
  'tfrac',
  'binom',
  'dbinom',
  'tbinom',
  'overset',
  'underset',
  'sqrt',
  'xrightarrow',
  'xleftarrow',
  'xleftrightarrow',
  'xRightarrow',
  'xLeftarrow',
  'xLeftrightarrow',
  'SI',
  'qty',
  'num',
  'si',
  'unit',
  'ce',
  'cancel',
  'bcancel',
  'xcancel',
  'left',
  'right',
  'begin',
  'end',
  'verb',
  'label',
};

const _supportedXyStyles = {
  '->',
  '<-',
  '<->',
  '=>',
  '<=',
  '<=>',
  '<==>',
  '=',
};

const _supportedXyDirs = {'r', 'l', 'd', 'u'};

final _cdHint = RegExp(r'\\(?:begin\{CD\}|xymatrix)(?![A-Za-z])');
final _controlWord = RegExp(r'\\([A-Za-z]+)');
final _envTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _asciiLetter = RegExp(r'[A-Za-z]');
final _whitespaceChar = RegExp(r'\s');
final _horizontalSpace = RegExp(r'[ \t]*');
final _spacingArg = RegExp(
  r'[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);
final _xyModifier = RegExp(
  r'@(?:1(?![0-9A-Za-z])|![0RC]?(?![0-9A-Za-z])|[RCMWHL][=+\-][0-9]+(?:\.[0-9]+)?(?:pt|pc|in|bp|cm|mm|dd|cc|sp|ex|em))',
);

/// Normalizes AMS `amscd` (`\begin{CD}...\end{CD}`) and orthogonal `xypic`
/// (`\xymatrix{...}`) commutative diagrams into borderless `\begin{matrix}`
/// grids using extensible arrow commands so Panache renders 2D handwritten
/// diagrams without changing the Rust renderer.
String normalizeCommutativeDiagramLatex(
  String source, {
  bool forPreview = false,
}) {
  if (!withinMathBudget(source) || !_cdHint.hasMatch(source)) {
    return source;
  }
  return _normalize(source, 0, forPreview: forPreview);
}

/// Returns the end offset and whether `@1` inline mode was specified for a
/// valid orthogonal `\xymatrix` expression starting at its leading backslash.
({int end, bool inline})? xymatrixCommandSpan(String source, int start) {
  if (_isEscaped(source, start) || !source.startsWith(r'\xymatrix', start)) {
    return null;
  }
  final afterWord = start + 9;
  if (afterWord < source.length && _asciiLetter.hasMatch(source[afterWord])) {
    return null;
  }
  final maxEnd = (start + _maxSliceLength).clamp(0, source.length);
  final parsed = _parseXymatrix(source, afterWord, 0, maxEnd: maxEnd);
  return parsed == null ? null : (end: parsed.end, inline: parsed.inline);
}

/// Returns the end offset of a valid orthogonal `\xymatrix` expression starting
/// at its leading backslash, or `null` otherwise.
int? xymatrixCommandEnd(String source, int start) =>
    xymatrixCommandSpan(source, start)?.end;

int _nextLineBreak(String source, int start, int maxEnd) {
  final lf = source.indexOf('\n', start);
  final cr = source.indexOf('\r', start);
  var res = -1;
  if (lf != -1 && (cr == -1 || lf < cr)) {
    res = lf;
  } else if (cr != -1) {
    res = cr;
  }
  return (res != -1 && res < maxEnd) ? res : -1;
}

int _skipComment(String source, int start, int maxEnd) {
  final nl = _nextLineBreak(source, start, maxEnd);
  return nl == -1 ? maxEnd : nl;
}

int _skipWhitespaceAndComments(String source, int start, int maxEnd) {
  var i = start;
  while (i < maxEnd) {
    if (_whitespaceChar.hasMatch(source[i])) {
      i++;
      continue;
    }
    if (source[i] == '%') {
      i = _skipComment(source, i, maxEnd);
      continue;
    }
    break;
  }
  return i;
}

bool _isEscaped(String source, int index) {
  var backslashes = 0;
  var i = index;
  while (i > 0 && source[--i] == r'\') {
    backslashes++;
  }
  return backslashes.isOdd;
}

int? _verbEnd(String source, int afterVerbWord, int maxEnd) {
  var i = afterVerbWord;
  final star = i < maxEnd && source[i] == '*';
  if (star) i++;
  if (i >= maxEnd) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (!star && _asciiLetter.hasMatch(delim)) return null;
  final lineEnd = _nextLineBreak(source, i + 1, maxEnd);
  final limit = lineEnd == -1 ? maxEnd : lineEnd;
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && close < limit) {
    return close + 1;
  }
  return null;
}

bool _hasVerb(String source) {
  for (var i = 0; i < source.length; i++) {
    final c = source[i];
    if (c == '%') {
      final nl = _nextLineBreak(source, i, source.length);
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

String _stripUnescapedComments(String source) {
  if (!source.contains('%')) return source;
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(source, i);
      if (word != null && word[1] == 'verb') {
        final stop = _verbEnd(source, word.end, source.length);
        final end = stop ?? word.end;
        out.write(source.substring(i, end));
        i = end;
        continue;
      }
      final end = (i + 2).clamp(0, source.length);
      out.write(source.substring(i, end));
      i = end;
      continue;
    }
    if (c == '%') {
      i = _skipComment(source, i, source.length);
      continue;
    }
    out.write(c);
    i++;
  }
  return out.toString();
}

({String body, int end})? _readBracedArg(
  String source,
  int start, {
  int? maxEnd,
}) {
  final limit = maxEnd ?? source.length;
  final pos = _skipWhitespaceAndComments(source, start, limit);
  if (pos >= limit || source[pos] != '{') return null;
  var depth = 1;
  var i = pos + 1;
  while (i < limit) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i, limit);
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(source, i);
      if (word != null && word[1] == 'verb' && word.end <= limit) {
        final stop = _verbEnd(source, word.end, limit);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      i += 2;
      continue;
    }
    if (c == '{') {
      if (++depth > _maxBraceDepth) return null;
    } else if (c == '}') {
      if (--depth == 0) {
        return (body: source.substring(pos + 1, i), end: i + 1);
      }
    }
    i++;
  }
  return null;
}

({String body, int end})? _readBracketArg(
  String source,
  int start, {
  int? maxEnd,
}) {
  final limit = maxEnd ?? source.length;
  final pos = _skipWhitespaceAndComments(source, start, limit);
  if (pos >= limit || source[pos] != '[') return null;
  var braceDepth = 0;
  var i = pos + 1;
  while (i < limit) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i, limit);
      continue;
    }
    if (c == r'\') {
      i += 2;
      continue;
    }
    if (c == '{') {
      if (++braceDepth > _maxBraceDepth) return null;
    } else if (c == '}' && braceDepth > 0) {
      braceDepth--;
    } else if (c == ']' && braceDepth == 0) {
      return (body: source.substring(pos + 1, i), end: i + 1);
    }
    i++;
  }
  return null;
}

({String body, int end})? _matchEnvironmentBody(
  String source,
  int afterBegin,
  String envName,
) {
  final stack = <String>[envName];
  var i = afterBegin;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i, source.length);
      continue;
    }
    if (c != r'\') {
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(source, i);
    if (word != null && word[1] == 'verb') {
      final stop = _verbEnd(source, word.end, source.length);
      i = stop ?? word.end;
      continue;
    }
    final tag = _envTag.matchAsPrefix(source, i);
    if (tag == null) {
      i += 2;
      continue;
    }
    final name = tag[2]!;
    if (tag[1] == 'begin') {
      stack.add(name);
      if (stack.length > _maxBraceDepth) return null;
    } else {
      if (stack.removeLast() != name) return null;
      if (stack.isEmpty) {
        return (body: source.substring(afterBegin, i), end: tag.end);
      }
    }
    i = tag.end;
  }
  return null;
}

String _escapeAmpersandsInTextBoxBody(String body) {
  final out = StringBuffer();
  for (var i = 0; i < body.length; i++) {
    final c = body[i];
    if (c == r'\' && i + 1 < body.length) {
      out.write(body.substring(i, i + 2));
      i++;
      continue;
    }
    out.write(c == '&' ? r'\&' : c);
  }
  return out.toString();
}

String _cleanCell(String raw) {
  final stripped = _stripUnescapedComments(raw);
  final out = StringBuffer();
  var i = 0;
  var endsWithControlWord = false;
  while (i < stripped.length) {
    final c = stripped[i];
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(stripped, i);
      if (word != null && word[1] == 'label') {
        final arg = _readBracedArg(stripped, word.end);
        if (arg != null) {
          if (endsWithControlWord &&
              arg.end < stripped.length &&
              _asciiLetter.hasMatch(stripped[arg.end])) {
            out.write(' ');
            endsWithControlWord = false;
          }
          i = arg.end;
          continue;
        }
      }
      if (word != null && _literalBoxCommands.contains(word[1])) {
        final arg = _readBracedArg(stripped, word.end);
        if (arg != null) {
          out.write('\\${word[1]}{${_escapeAmpersandsInTextBoxBody(arg.body)}}');
          endsWithControlWord = false;
          i = arg.end;
          continue;
        }
      }
      final chunk =
          word?[0] ?? stripped.substring(i, (i + 2).clamp(0, stripped.length));
      out.write(chunk);
      endsWithControlWord = word != null;
      i += chunk.length;
      continue;
    }
    out.write(c);
    endsWithControlWord = endsWithControlWord && _asciiLetter.hasMatch(c);
    i++;
  }
  return out.toString().trim();
}

String _normalize(String source, int depth, {bool forPreview = false}) {
  if (depth > _maxDiagramDepth || !_cdHint.hasMatch(source)) {
    return source;
  }
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      final end = _skipComment(source, i, source.length);
      out.write(source.substring(i, end));
      i = end;
      continue;
    }
    if (c != r'\') {
      out.write(c);
      i++;
      continue;
    }
    final word = _controlWord.matchAsPrefix(source, i);
    if (word == null) {
      final end = (i + 2).clamp(0, source.length);
      out.write(source.substring(i, end));
      i = end;
      continue;
    }
    final name = word[1]!;
    if (name == 'verb') {
      final stop = _verbEnd(source, word.end, source.length);
      final end = stop ?? word.end;
      out.write(source.substring(i, end));
      i = end;
      continue;
    }
    if (_literalBoxCommands.contains(name)) {
      final arg = _readBracedArg(source, word.end);
      final end = arg?.end ?? word.end;
      out.write(source.substring(i, end));
      i = end;
      continue;
    }
    if (name == 'begin') {
      final tag = _envTag.matchAsPrefix(source, i);
      if (tag != null && tag[2] == 'CD') {
        final env = _matchEnvironmentBody(source, tag.end, 'CD');
        if (env != null) {
          final converted = _convertCd(
            env.body,
            depth + 1,
            forPreview: forPreview,
          );
          out.write(converted ?? source.substring(i, env.end));
          i = env.end;
          continue;
        }
      }
    }
    if (name == 'xymatrix') {
      final parsed = _parseXymatrix(
        source,
        word.end,
        depth + 1,
        maxEnd: (i + _maxSliceLength).clamp(0, source.length),
        forPreview: forPreview,
      );
      if (parsed != null) {
        out.write(parsed.output);
        i = parsed.end;
        continue;
      }
    }
    out.write(word[0]);
    i = word.end;
  }
  return out.toString();
}

List<String> _splitTopLevelRows(String source) {
  final rows = <String>[];
  var start = 0;
  var braceDepth = 0;
  var envDepth = 0;
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i, source.length);
      continue;
    }
    if (c == '{' && !_isEscaped(source, i)) {
      braceDepth++;
      i++;
      continue;
    }
    if (c == '}' && !_isEscaped(source, i)) {
      if (braceDepth > 0) braceDepth--;
      i++;
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(source, i);
      if (word != null && word[1] == 'verb') {
        final stop = _verbEnd(source, word.end, source.length);
        i = stop ?? word.end;
        continue;
      }
      final tag = _envTag.matchAsPrefix(source, i);
      if (tag != null) {
        if (tag[1] == 'begin') {
          envDepth++;
        } else if (envDepth > 0) {
          envDepth--;
        }
        i = tag.end;
        continue;
      }
      if (braceDepth == 0 && envDepth == 0 && source.startsWith(r'\\', i)) {
        rows.add(source.substring(start, i));
        var next = i + 2;
        if (next < source.length && source[next] == '*') next++;
        final optLen = _horizontalSpace.matchAsPrefix(source, next)!.end;
        if (optLen < source.length && source[optLen] == '[') {
          final lenMatch = _spacingArg.matchAsPrefix(source, optLen + 1);
          if (lenMatch != null) next = lenMatch.end;
        }
        i = next;
        start = i;
        continue;
      }
      i = word?.end ?? (i + 2).clamp(0, source.length);
      continue;
    }
    i++;
  }
  rows.add(source.substring(start));
  if (rows.length > 1 && _stripUnescapedComments(rows.last).trim().isEmpty) {
    rows.removeLast();
  }
  return rows;
}

List<String>? _splitTopLevelCells(String row) {
  final cells = <String>[];
  var start = 0;
  var braceDepth = 0;
  var envDepth = 0;
  var i = 0;
  while (i < row.length) {
    final c = row[i];
    if (c == '%') {
      i = _skipComment(row, i, row.length);
      continue;
    }
    if (c == '{' && !_isEscaped(row, i)) {
      braceDepth++;
      i++;
      continue;
    }
    if (c == '}' && !_isEscaped(row, i)) {
      if (braceDepth > 0) braceDepth--;
      i++;
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(row, i);
      if (word != null && _literalBoxCommands.contains(word[1])) {
        final arg = _readBracedArg(row, word.end);
        i = arg?.end ?? word.end;
        continue;
      }
      final tag = _envTag.matchAsPrefix(row, i);
      if (tag != null) {
        if (tag[1] == 'begin') {
          envDepth++;
        } else if (envDepth > 0) {
          envDepth--;
        }
        i = tag.end;
        continue;
      }
      i = word?.end ?? (i + 2).clamp(0, row.length);
      continue;
    }
    if (braceDepth == 0 && envDepth == 0 && c == '&') {
      cells.add(row.substring(start, i));
      start = i + 1;
    }
    i++;
  }
  if (braceDepth != 0 || envDepth != 0) return null;
  cells.add(row.substring(start));
  return cells;
}

({String body, int end})? _readCdDelimited(
  String source,
  int start,
  String delim,
) {
  final out = StringBuffer();
  var i = start;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i, source.length);
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(source, i);
      final end = word?.end ?? (i + 2).clamp(0, source.length);
      out.write(source.substring(i, end));
      i = end;
      continue;
    }
    if (c == '{') {
      final braced = _readBracedArg(source, i);
      if (braced == null) return null;
      out.write(source.substring(i, braced.end));
      i = braced.end;
      continue;
    }
    if (c == delim) {
      return (body: out.toString(), end: i + 1);
    }
    out.write(c);
    i++;
  }
  return null;
}

String _formatVerticalArrow(
  String shaft,
  String left,
  String right, {
  bool forPreview = false,
}) {
  if (!forPreview) {
    final kind = switch (shaft) {
      r'{\downarrow}' => 'down',
      r'{\uparrow}' => 'up',
      r'{\updownarrow}' => 'updown',
      r'{\Downarrow}' => 'ddown',
      r'{\Uparrow}' => 'dup',
      r'{\Updownarrow}' => 'dupdown',
      r'{\Vert}' => 'eq',
      _ => null,
    };
    if (kind != null) {
      final buf = StringBuffer('{\\vphantom{\\text{panache:varrow:$kind}}');
      if (left.isNotEmpty) {
        buf.write('{\\vphantom{\\text{panache:left}}$left}');
      }
      if (right.isNotEmpty) {
        buf.write('{\\vphantom{\\text{panache:right}}$right}');
      }
      buf.write('$shaft}');
      return buf.toString();
    }
  }
  if (left.isEmpty && right.isEmpty) return shaft;
  final parts = <String>[];
  if (left.isNotEmpty) parts.add('{$left}\\,');
  parts.add(shaft);
  if (right.isNotEmpty) parts.add('\\,{$right}');
  return '{${parts.join()}}';
}

String _formatHorizontalArrow(String cmd, String above, String below) {
  if (cmd == '=') {
    if (above.isEmpty && below.isEmpty) return '{=}';
    if (above.isNotEmpty && below.isNotEmpty) {
      return '\\overset{$above}{\\underset{$below}{=}}';
    }
    return above.isNotEmpty ? '\\overset{$above}{=}' : '\\underset{$below}{=}';
  }
  if (below.isEmpty) return '$cmd{$above}';
  return '$cmd[$below]{$above}';
}

String? _convertCd(String body, int depth, {bool forPreview = false}) {
  if (depth > _maxDiagramDepth || _hasVerb(body)) return null;
  final rawRows = _splitTopLevelRows(body);
  if (rawRows.isEmpty || rawRows.length > _maxMatrixDim) return null;
  final rows = <List<String>>[];
  var maxCols = 0;

  for (final rawRow in rawRows) {
    final row = _parseCdRow(rawRow, forPreview: forPreview);
    if (row == null) return null;
    if (row.length > _maxMatrixDim) return null;
    rows.add(row);
    if (row.length > maxCols) maxCols = row.length;
  }
  if (maxCols == 0 ||
      maxCols > _maxMatrixDim ||
      rows.every((row) => row.every((cell) => cell.isEmpty))) {
    return null;
  }
  return _emitMatrix(rows, maxCols);
}

List<String>? _parseCdRow(String rawRow, {bool forPreview = false}) {
  final cols = <String>[];
  var buf = StringBuffer();
  var braceDepth = 0;
  var hasVert = false;
  var i = 0;

  while (i < rawRow.length) {
    final c = rawRow[i];
    if (c == '%') {
      i = _skipComment(rawRow, i, rawRow.length);
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(rawRow, i);
      if (hasVert) {
        if (word != null && word[1] == 'label') {
          final arg = _readBracedArg(rawRow, word.end);
          if (arg == null) return null;
          i = arg.end;
          continue;
        }
        return null;
      }
      if (word != null && _literalBoxCommands.contains(word[1])) {
        final arg = _readBracedArg(rawRow, word.end);
        if (arg == null) return null;
        buf.write('\\${word[1]}{${_escapeAmpersandsInTextBoxBody(arg.body)}}');
        i = arg.end;
        continue;
      }
      final end = word?.end ?? (i + 2).clamp(0, rawRow.length);
      buf.write(rawRow.substring(i, end));
      i = end;
      continue;
    }
    if (c == '{') {
      if (hasVert) return null;
      if (++braceDepth > _maxBraceDepth) return null;
      buf.write(c);
      i++;
      continue;
    }
    if (c == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
      buf.write(c);
      i++;
      continue;
    }
    if (braceDepth > 0) {
      buf.write(c);
      i++;
      continue;
    }
    if (c == '&') return null;
    if (c != '@') {
      if (hasVert && !_whitespaceChar.hasMatch(c)) return null;
      buf.write(c);
      i++;
      continue;
    }
    if (i + 1 >= rawRow.length) return null;
    final op = rawRow[i + 1];
    switch (op) {
      case '@':
        if (hasVert) return null;
        buf.write('@');
        i += 2;
      case '(' || ')':
        if (hasVert) return null;
        i += 2;
      case '>' || '<':
        final first = _readCdDelimited(rawRow, i + 2, op);
        if (first == null) return null;
        final second = _readCdDelimited(rawRow, first.end, op);
        if (second == null) return null;
        cols.add(_cleanCell(buf.toString()));
        final cmd = op == '>' ? r'\xrightarrow' : r'\xleftarrow';
        cols.add(
          _formatHorizontalArrow(
            cmd,
            _cleanCell(first.body),
            _cleanCell(second.body),
          ),
        );
        buf = StringBuffer();
        hasVert = false;
        i = second.end;
      case '=':
        cols.add(_cleanCell(buf.toString()));
        cols.add('{=}');
        buf = StringBuffer();
        hasVert = false;
        i += 2;
      case '.':
        cols.add(_cleanCell(buf.toString()));
        cols.add('');
        buf = StringBuffer();
        hasVert = false;
        i += 2;
      case 'V' || 'A' || '|':
        final String cell;
        final int nextPos;
        if (op == '|') {
          cell = _formatVerticalArrow(
            r'{\Vert}',
            '',
            '',
            forPreview: forPreview,
          );
          nextPos = i + 2;
        } else {
          final left = _readCdDelimited(rawRow, i + 2, op);
          if (left == null) return null;
          final right = _readCdDelimited(rawRow, left.end, op);
          if (right == null) return null;
          final shaft = op == 'V' ? r'{\downarrow}' : r'{\uparrow}';
          cell = _formatVerticalArrow(
            shaft,
            _cleanCell(left.body),
            _cleanCell(right.body),
            forPreview: forPreview,
          );
          nextPos = right.end;
        }
        if (!hasVert) {
          if (_cleanCell(buf.toString()).isNotEmpty) return null;
          buf = StringBuffer(cell);
          hasVert = true;
        } else {
          cols.add(_cleanCell(buf.toString()));
          cols.add('');
          buf = StringBuffer(cell);
        }
        i = nextPos;
      default:
        return null;
    }
  }
  if (braceDepth != 0) return null;
  cols.add(_cleanCell(buf.toString()));
  return cols;
}

({String body, int end})? _readXyLabel(
  String source,
  int start,
  int maxEnd,
) {
  var pos = _skipWhitespaceAndComments(source, start, maxEnd);
  if (pos < maxEnd && source[pos] == '-') {
    pos = _skipWhitespaceAndComments(source, pos + 1, maxEnd);
  }
  if (pos >= maxEnd) return null;
  final c = source[pos];
  if (c == '{') {
    final arg = _readBracedArg(source, pos, maxEnd: maxEnd);
    return arg == null ? null : (body: _cleanCell(arg.body), end: arg.end);
  }
  if (c == r'\') {
    final word = _controlWord.matchAsPrefix(source, pos);
    if (word != null && word.end <= maxEnd) {
      if (_rejectedXyLabelCommands.contains(word[1])) return null;
      if (_oneArgLabelCommands.contains(word[1])) {
        final arg = _readBracedArg(source, word.end, maxEnd: maxEnd);
        if (arg == null) return null;
        return (
          body: _cleanCell(source.substring(pos, arg.end)),
          end: arg.end,
        );
      }
      return (body: word[0]!, end: word.end);
    }
    if (pos + 1 < maxEnd) {
      return (body: source.substring(pos, pos + 2), end: pos + 2);
    }
    return null;
  }
  if ('|@^_[]{}()<>+-*!:'.contains(c)) return null;
  return (body: c, end: pos + 1);
}

typedef _XyArrow = ({
  String dir,
  String style,
  String caret,
  String under,
  int end,
});

_XyArrow? _readXyArrow(String source, int afterAr, int maxEnd) {
  var pos = _skipWhitespaceAndComments(source, afterAr, maxEnd);
  var style = '->';
  if (pos < maxEnd && source[pos] == '@') {
    final next = pos + 1;
    if (next >= maxEnd || source[next] != '{') return null;
    final styleArg = _readBracedArg(source, next, maxEnd: maxEnd);
    if (styleArg == null) return null;
    final rawStyle = _stripUnescapedComments(styleArg.body).trim();
    if (!_supportedXyStyles.contains(rawStyle)) return null;
    style = rawStyle;
    pos = _skipWhitespaceAndComments(source, styleArg.end, maxEnd);
  }
  final dirArg = _readBracketArg(source, pos, maxEnd: maxEnd);
  if (dirArg == null) return null;
  final dir = _stripUnescapedComments(dirArg.body).trim();
  if (!_supportedXyDirs.contains(dir)) return null;
  pos = dirArg.end;

  String? caret;
  String? under;
  for (var count = 0; count < 2; count++) {
    final next = _skipWhitespaceAndComments(source, pos, maxEnd);
    if (next >= maxEnd) break;
    final mark = source[next];
    if (mark == '|' || mark == '@' || mark == '[') return null;
    if (mark != '^' && mark != '_') break;
    if (mark == '^' && caret != null) return null;
    if (mark == '_' && under != null) return null;
    final label = _readXyLabel(source, next + 1, maxEnd);
    if (label == null) return null;
    if (mark == '^') {
      caret = label.body;
    } else {
      under = label.body;
    }
    pos = label.end;
  }
  final after = _skipWhitespaceAndComments(source, pos, maxEnd);
  if (after < maxEnd &&
      (source[after] == '|' ||
          source[after] == '^' ||
          source[after] == '_' ||
          source[after] == '@' ||
          source[after] == '[')) {
    return null;
  }
  return (
    dir: dir,
    style: style,
    caret: caret ?? '',
    under: under ?? '',
    end: pos,
  );
}

String _formatXyArrow(_XyArrow arrow, {bool forPreview = false}) {
  switch (arrow.dir) {
    case 'r' || 'l':
      final forward = arrow.dir == 'r';
      final above = forward ? arrow.caret : arrow.under;
      final below = forward ? arrow.under : arrow.caret;
      final cmd = switch (arrow.style) {
        '->' => forward ? r'\xrightarrow' : r'\xleftarrow',
        '<-' => forward ? r'\xleftarrow' : r'\xrightarrow',
        '<->' => r'\xleftrightarrow',
        '=>' => forward ? r'\xRightarrow' : r'\xLeftarrow',
        '<=' => forward ? r'\xLeftarrow' : r'\xRightarrow',
        '<=>' || '<==>' => r'\xLeftrightarrow',
        '=' => '=',
        _ => r'\xrightarrow',
      };
      return _formatHorizontalArrow(cmd, above, below);
    case 'd' || 'u':
      final down = arrow.dir == 'd';
      final left = down ? arrow.under : arrow.caret;
      final right = down ? arrow.caret : arrow.under;
      final shaft = switch (arrow.style) {
        '->' => down ? r'{\downarrow}' : r'{\uparrow}',
        '<-' => down ? r'{\uparrow}' : r'{\downarrow}',
        '<->' => r'{\updownarrow}',
        '=>' => down ? r'{\Downarrow}' : r'{\Uparrow}',
        '<=' => down ? r'{\Uparrow}' : r'{\Downarrow}',
        '<=>' || '<==>' => r'{\Updownarrow}',
        '=' => r'{\Vert}',
        _ => r'{\downarrow}',
      };
      return _formatVerticalArrow(shaft, left, right, forPreview: forPreview);
    default:
      return '';
  }
}

({String output, int end, bool inline})? _parseXymatrix(
  String source,
  int afterCommand,
  int depth, {
  required int maxEnd,
  bool forPreview = false,
}) {
  if (depth > _maxDiagramDepth) return null;
  var inline = false;
  var pos = _skipWhitespaceAndComments(source, afterCommand, maxEnd);
  while (pos < maxEnd && source[pos] == '@') {
    final mod = _xyModifier.matchAsPrefix(source, pos);
    if (mod == null || mod.end > maxEnd) return null;
    if (mod[0] == '@1') inline = true;
    pos = _skipWhitespaceAndComments(source, mod.end, maxEnd);
  }
  final bodyArg = _readBracedArg(source, pos, maxEnd: maxEnd);
  if (bodyArg == null ||
      _hasVerb(bodyArg.body) ||
      _stripUnescapedComments(bodyArg.body).trim().isEmpty) {
    return null;
  }

  final rawRows = _splitTopLevelRows(bodyArg.body);
  if (rawRows.isEmpty || rawRows.length > _maxXyDim) return null;
  final parsedRows = <List<String>>[];
  var colCount = 0;
  for (final rawRow in rawRows) {
    final cells = _splitTopLevelCells(rawRow);
    if (cells == null || cells.isEmpty || cells.length > _maxXyDim) {
      return null;
    }
    parsedRows.add(cells);
    if (cells.length > colCount) colCount = cells.length;
  }
  final rowCount = parsedRows.length;
  final gridH = rowCount * 2 - 1;
  final gridW = colCount * 2 - 1;
  final grid = List.generate(gridH, (_) => List.filled(gridW, ''));
  final occupied = List.generate(gridH, (_) => List.filled(gridW, false));

  for (var r = 0; r < rowCount; r++) {
    for (var c = 0; c < parsedRows[r].length; c++) {
      final cell = parsedRows[r][c];
      final objectBuf = StringBuffer();
      var braceDepth = 0;
      var i = 0;
      while (i < cell.length) {
        final ch = cell[i];
        if (ch == '%') {
          i = _skipComment(cell, i, cell.length);
          continue;
        }
        if (ch == '{' && !_isEscaped(cell, i)) {
          braceDepth++;
          objectBuf.write(ch);
          i++;
          continue;
        }
        if (ch == '}' && !_isEscaped(cell, i)) {
          if (braceDepth > 0) braceDepth--;
          objectBuf.write(ch);
          i++;
          continue;
        }
        if (ch == r'\') {
          final word = _controlWord.matchAsPrefix(cell, i);
          if (braceDepth == 0 && word != null && word[1] == 'ar') {
            final arrow = _readXyArrow(cell, word.end, cell.length);
            if (arrow == null) return null;
            final (dr, dc) = switch (arrow.dir) {
              'r' => (0, 1),
              'l' => (0, -1),
              'd' => (1, 0),
              'u' => (-1, 0),
              _ => (0, 0),
            };
            final targetR = r * 2 + dr;
            final targetC = c * 2 + dc;
            if (targetR < 0 ||
                targetR >= gridH ||
                targetC < 0 ||
                targetC >= gridW ||
                occupied[targetR][targetC]) {
              return null;
            }
            occupied[targetR][targetC] = true;
            grid[targetR][targetC] = _formatXyArrow(
              arrow,
              forPreview: forPreview,
            );
            i = arrow.end;
            continue;
          }
          final end = word?.end ?? (i + 2).clamp(0, cell.length);
          objectBuf.write(cell.substring(i, end));
          i = end;
          continue;
        }
        objectBuf.write(ch);
        i++;
      }
      grid[r * 2][c * 2] = _cleanCell(objectBuf.toString());
    }
  }

  final keepRows = <int>[];
  for (var r = 0; r < gridH; r++) {
    if (r.isEven || occupied[r].any((flag) => flag)) {
      keepRows.add(r);
    }
  }
  final keepCols = <int>[];
  for (var c = 0; c < gridW; c++) {
    if (c.isEven || occupied.any((row) => row[c])) {
      keepCols.add(c);
    }
  }
  if (keepRows.length > _maxMatrixDim || keepCols.length > _maxMatrixDim) {
    return null;
  }
  final compact = [
    for (final r in keepRows) [for (final c in keepCols) grid[r][c]],
  ];
  return (
    output: _emitMatrix(compact, keepCols.length),
    end: bodyArg.end,
    inline: inline,
  );
}

String _emitMatrix(List<List<String>> rows, int colCount) {
  final lines = [
    for (final row in rows)
      [
        for (var c = 0; c < colCount; c++) c < row.length ? row[c] : '',
      ].join(' & '),
  ];
  return '\\begin{matrix} ${lines.join(r' \\ ')} \\end{matrix}';
}
