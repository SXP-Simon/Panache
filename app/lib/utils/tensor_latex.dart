import 'math_segments.dart';

const _maxTensorDepth = 16;
const _maxBraceDepth = 64;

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

const _rejectedIndexCommands = {
  'verb',
  'begin',
  'end',
  'left',
  'right',
  'frac',
  'dfrac',
  'tfrac',
  'sqrt',
  'binom',
  'dbinom',
  'tbinom',
};

const _oneArgIndexCommands = {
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

final _tensorHint = RegExp(r'\\(?:tensor|indices)(?![A-Za-z])');
final _tensorCommandPrefix = RegExp(r'\\(tensor|indices)(?![A-Za-z])');
final _controlWord = RegExp(r'\\([A-Za-z]+)');
final _asciiLetter = RegExp(r'[A-Za-z]');
final _horizontalSpace = RegExp(r'[ \t]*');
final _whitespaceChar = RegExp(r'\s');

/// Normalizes CTAN `tensor` package macros (`\tensor`, `\tensor*`, `\indices`,
/// `\indices*`) into explicit empty-base slot sequences so staggered upper and
/// lower indices preserve their exact horizontal ordering.
String normalizeTensorLatex(String source) {
  if (!withinMathBudget(source) || !_tensorHint.hasMatch(source)) {
    return source;
  }
  return _normalize(source, 0);
}

/// Attempts to expand a CTAN `\tensor` invocation immediately after `\tensor`.
/// Returns `null` when the arguments do not match CTAN's 2-argument index-slot
/// syntax (for example, 3-argument `\tensor{T}{\mu}{\nu}`).
({String output, int end})? tryExpandCtanTensorAt(
  String source,
  int afterTensorWord,
) {
  if (!withinMathBudget(source)) return null;
  return _expandTensor(source, afterTensorWord, 0);
}

/// Returns the end offset of a valid CTAN `\tensor` invocation starting after
/// the `\tensor` control word, or `null` if it is not CTAN syntax.
int? ctanTensorCommandEnd(String source, int afterTensorWord) =>
    tryExpandCtanTensorAt(source, afterTensorWord)?.end;

/// Returns the end offset of a valid CTAN `\tensor` or `\indices` invocation
/// starting at the leading backslash, or `null` otherwise.
int? ctanTensorOrIndicesEnd(String source, int commandStart) {
  final m = _tensorCommandPrefix.matchAsPrefix(source, commandStart);
  if (m == null) return null;
  final prevLf = source.lastIndexOf('\n', commandStart);
  final prevCr = source.lastIndexOf('\r', commandStart);
  final lineStart = (prevLf > prevCr ? prevLf : prevCr) + 1;
  final nextBreak = _nextLineBreak(source, commandStart);
  final lineEnd = nextBreak == -1 ? source.length : nextBreak;
  if (lineEnd - lineStart > 16000) return null;
  final line = source.substring(lineStart, lineEnd);
  final localAfter = m.end - lineStart;
  final parsed = m[1] == 'tensor'
      ? _expandTensor(line, localAfter, 0)
      : _expandIndices(line, localAfter, 0);
  return parsed == null ? null : lineStart + parsed.end;
}

int _nextLineBreak(String source, int start) {
  final lf = source.indexOf('\n', start);
  final cr = source.indexOf('\r', start);
  if (lf == -1) return cr;
  if (cr == -1) return lf;
  return lf < cr ? lf : cr;
}

int _skipComment(String source, int start) {
  final nl = _nextLineBreak(source, start);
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

int? _verbEnd(String source, int afterVerbWord) {
  var i = afterVerbWord;
  final star = i < source.length && source[i] == '*';
  if (star) i++;
  if (i >= source.length) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (!star && _asciiLetter.hasMatch(delim)) return null;
  final lineEnd = _nextLineBreak(source, i + 1);
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

bool _hasVerb(String source) {
  for (var i = 0; i < source.length; i++) {
    final c = source[i];
    if (c == '%') {
      final nl = _nextLineBreak(source, i);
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

({String body, int end})? _readBracedArg(String source, int start) {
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
        final stop = _verbEnd(source, word.end);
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

String _normalize(String source, int depth) {
  if (depth > _maxTensorDepth || !_tensorHint.hasMatch(source)) {
    return source;
  }
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      final end = _skipComment(source, i);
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
      final stop = _verbEnd(source, word.end);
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
    if (name == 'tensor' || name == 'indices') {
      final parsed = name == 'tensor'
          ? _expandTensor(source, word.end, depth)
          : _expandIndices(source, word.end, depth);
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

({String output, int end})? _expandTensor(
  String source,
  int afterCommand,
  int depth,
) {
  var pos = _horizontalSpace.matchAsPrefix(source, afterCommand)!.end;
  if (pos < source.length && source[pos] == '*') {
    pos = _horizontalSpace.matchAsPrefix(source, pos + 1)!.end;
  }
  if (pos < source.length && source[pos] == '[') {
    final closeBracket = source.indexOf(']', pos + 1);
    if (closeBracket < 0) return null;
    if (source.substring(pos + 1, closeBracket).trim().isNotEmpty) {
      return null;
    }
    pos = closeBracket + 1;
  }
  final baseArg = _readBracedArg(source, pos);
  if (baseArg == null ||
      baseArg.body.trim().isEmpty ||
      _hasVerb(baseArg.body)) {
    return null;
  }
  final specArg = _readBracedArg(source, baseArg.end);
  if (specArg == null || _hasVerb(specArg.body)) {
    return null;
  }
  final slots = _parseIndexSlots(specArg.body, depth + 1);
  if (slots == null || slots.isEmpty) return null;
  final base = _normalize(baseArg.body, depth + 1);
  final out = StringBuffer('{$base}${slots[0].op}${_formatSlot(slots[0].items)}');
  for (var s = 1; s < slots.length; s++) {
    out.write('{}${slots[s].op}${_formatSlot(slots[s].items)}');
  }
  return (output: out.toString(), end: specArg.end);
}

({String output, int end})? _expandIndices(
  String source,
  int afterCommand,
  int depth,
) {
  var pos = _horizontalSpace.matchAsPrefix(source, afterCommand)!.end;
  if (pos < source.length && source[pos] == '*') {
    pos = _horizontalSpace.matchAsPrefix(source, pos + 1)!.end;
  }
  final specArg = _readBracedArg(source, pos);
  if (specArg == null || _hasVerb(specArg.body)) {
    return null;
  }
  final slots = _parseIndexSlots(specArg.body, depth + 1);
  if (slots == null || slots.isEmpty) return null;
  final out = StringBuffer();
  for (final slot in slots) {
    out.write('{}${slot.op}${_formatSlot(slot.items)}');
  }
  return (output: out.toString(), end: specArg.end);
}

String _formatSlot(List<String> items) =>
    items.length == 1 ? '{${items[0]}}' : '{${items.map((x) => '{$x}').join()}}';

List<({String op, List<String> items})>? _parseIndexSlots(String spec, int depth) {
  if (depth > _maxTensorDepth) return null;
  final slots = <({String op, List<String> items})>[];
  var i = _skipWhitespaceAndComments(spec, 0);
  while (i < spec.length) {
    final op = spec[i];
    if (op != '^' && op != '_') return null;
    i = _skipWhitespaceAndComments(spec, i + 1);
    if (i >= spec.length) return null;

    final String itemBody;
    final c = spec[i];
    if (c == '{') {
      final arg = _readBracedArg(spec, i);
      if (arg == null || arg.body.trim().isEmpty) return null;
      itemBody = _normalize(arg.body, depth);
      i = arg.end;
    } else if (c == r'\') {
      final word = _controlWord.matchAsPrefix(spec, i);
      if (word != null) {
        final cmd = word[1]!;
        if (_rejectedIndexCommands.contains(cmd)) return null;
        if (_oneArgIndexCommands.contains(cmd)) {
          final arg = _readBracedArg(spec, word.end);
          if (arg == null) return null;
          itemBody = spec.substring(i, arg.end);
          i = arg.end;
        } else {
          itemBody = word[0]!;
          i = word.end;
        }
      } else {
        if (i + 1 >= spec.length) return null;
        itemBody = spec.substring(i, i + 2);
        i += 2;
      }
    } else if ('{}_^%&#~'.contains(c)) {
      return null;
    } else {
      itemBody = c;
      i++;
    }

    if (slots.isNotEmpty && slots.last.op == op) {
      slots.last.items.add(itemBody);
    } else {
      slots.add((op: op, items: [itemBody]));
    }
    i = _skipWhitespaceAndComments(spec, i);
  }
  return slots.isEmpty ? null : slots;
}
