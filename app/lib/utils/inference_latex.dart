import 'math_segments.dart';

const _maxInferenceDepth = 16;
const _maxBraceDepth = 64;
const _maxProofCommands = 64;
const _maxStackSize = 32;
const _maxSliceLength = 16000;
const _premiseGap = r' \quad\quad\quad\quad ';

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

const _benignLabelSwitches = {
  'tiny',
  'scriptsize',
  'footnotesize',
  'small',
  'normalsize',
  'large',
  'Large',
  'centering',
};

const _labelWrapperCommands = {
  'textsc',
  'TirName',
  'TirNameStyle',
};

const _benignInferruleKeys = {
  'sep',
  'hsep',
  'vsep',
  'narrower',
  'width',
  'flushleft',
  'center',
  'leftskip',
  'rightskip',
};

const _bussproofRuleArity = {
  'UnaryInfC': 1,
  'UIC': 1,
  'BinaryInfC': 2,
  'BIC': 2,
  'TrinaryInfC': 3,
  'TIC': 3,
  'QuaternaryInfC': 4,
  'QuinaryInfC': 5,
};

const _bussproofNoopCommands = {
  'EnableBpAbbreviations',
  'centering',
};

final _inferenceHint = RegExp(
  r'\\(?:begin\{(?:mathpar|prooftree)\}|inferrule|infer(?![A-Za-z*])|AxiomC|AXC)(?![A-Za-z])',
);
final _inferencePrefix = RegExp(r'\\(inferrule|infer)(?![A-Za-z])');
final _controlWord = RegExp(r'\\([A-Za-z]+)');
final _envTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _asciiLetter = RegExp(r'[A-Za-z]');
final _whitespaceChar = RegExp(r'\s');
final _horizontalSpace = RegExp(r'[ \t]*');
final _spacingArg = RegExp(
  r'[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);
final _pureSpacing = RegExp(
  r'^(?:~|\\[,;:! ]|\\(?:quad|qquad|enspace|thinspace|medspace|thickspace)(?![A-Za-z])|\s)*$',
);
final _mathCommandHint = RegExp(r'[\\^_{}]');
final _plainProseLetters = RegExp(r'[A-Za-z]{2,}\s+[A-Za-z]{2,}');
final _cjkChar = RegExp(r'[\u4e00-\u9fff]');
final _plainProseMathOp = RegExp(r'[\\^_=<>{}+\-:]');
final _blankLine = RegExp(r'(?:\r\n|\r|\n)[ \t]*(?:\r\n|\r|\n)');

/// Normalizes `mathpartir` (`\inferrule`, `\inferrule*`, `mathpar`),
/// `proof.sty` (`\infer`), and `bussproofs` (`prooftree`,
/// `\AxiomC`..`\QuinaryInfC` + `\DisplayProof`) into stacked fractions with
/// optional side labels so Panache renders handwritten horizontal rule bars.
String normalizeInferenceLatex(String source, {bool forPreview = false}) {
  if (!withinMathBudget(source) || !_inferenceHint.hasMatch(source)) {
    return source;
  }
  return _normalize(source, 0, forPreview: forPreview);
}

/// Returns the end offset of a complete inline `bussproofs` proof tree
/// beginning with `\AxiomC` or `\AXC` and ending with `\DisplayProof` or `\DP`.
int? bussproofDisplayEnd(String source, int start) {
  if (_isEscaped(source, start)) return null;
  final isLong = source.startsWith(r'\AxiomC', start);
  final isShort = !isLong && source.startsWith(r'\AXC', start);
  if (!isLong && !isShort) return null;
  final afterWord = start + (isLong ? 7 : 4);
  if (afterWord < source.length && _asciiLetter.hasMatch(source[afterWord])) {
    return null;
  }
  final maxEnd = (start + _maxSliceLength).clamp(0, source.length);
  final parsed = _parseBussproof(
    source,
    start,
    0,
    requireDisplayProof: true,
    maxEnd: maxEnd,
  );
  return parsed?.end;
}

/// Returns the end offset of a valid `\inferrule` or `\infer` invocation
/// starting right after the control word on the same line, or `null`.
int? inferenceCommandEnd(String source, int afterCommandWord, String name) {
  if (name != 'inferrule' && name != 'infer') return null;
  final commandStart = afterCommandWord - name.length - 1;
  if (commandStart < 0 || _isEscaped(source, commandStart)) return null;
  final prevLf = source.lastIndexOf('\n', commandStart);
  final prevCr = source.lastIndexOf('\r', commandStart);
  final lineStart = (prevLf > prevCr ? prevLf : prevCr) + 1;
  final nextBreak = _nextLineBreak(source, commandStart, source.length);
  final lineEnd = nextBreak == -1 ? source.length : nextBreak;
  if (lineEnd - lineStart > _maxSliceLength) return null;
  final parsed = name == 'inferrule'
      ? _parseInferrule(source, afterCommandWord, 0, maxEnd: lineEnd)
      : _parseProofInfer(source, afterCommandWord, 0, maxEnd: lineEnd);
  return parsed?.end;
}

/// Returns the end offset of a bare `\inferrule` or `\infer` invocation
/// starting at its leading backslash, or `null`.
int? bareInferenceSpanEnd(String source, int commandStart) {
  if (_isEscaped(source, commandStart)) return null;
  final m = _inferencePrefix.matchAsPrefix(source, commandStart);
  if (m == null) return null;
  return inferenceCommandEnd(source, m.end, m[1]!);
}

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

({String body, int end})? _readOptionalBracketArg(
  String source,
  int start, {
  int? maxEnd,
}) {
  final limit = maxEnd ?? source.length;
  final pos = _skipWhitespaceAndComments(source, start, limit);
  if (pos >= limit || source[pos] != '[') return null;
  var braceDepth = 0;
  var bracketDepth = 1;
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
      if (++braceDepth > _maxBraceDepth) return null;
    } else if (c == '}') {
      if (braceDepth > 0) braceDepth--;
    } else if (braceDepth == 0) {
      if (c == '[') {
        if (++bracketDepth > _maxBraceDepth) return null;
      } else if (c == ']') {
        if (--bracketDepth == 0) {
          return (body: source.substring(pos + 1, i), end: i + 1);
        }
      }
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

String _normalize(String source, int depth, {bool forPreview = false}) {
  if (depth > _maxInferenceDepth || !_inferenceHint.hasMatch(source)) {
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
      if (tag != null && (tag[2] == 'mathpar' || tag[2] == 'prooftree')) {
        final env = _matchEnvironmentBody(source, tag.end, tag[2]!);
        if (env != null) {
          final converted = tag[2] == 'mathpar'
              ? _convertMathpar(env.body, depth + 1, forPreview: forPreview)
              : _parseBussproof(
                  env.body,
                  0,
                  depth + 1,
                  requireDisplayProof: false,
                  maxEnd: env.body.length,
                  forPreview: forPreview,
                )?.output;
          out.write(converted ?? source.substring(i, env.end));
          i = env.end;
          continue;
        }
      }
    }
    if (name == 'inferrule') {
      final parsed = _parseInferrule(
        source,
        word.end,
        depth,
        maxEnd: source.length,
        forPreview: forPreview,
      );
      if (parsed != null) {
        out.write(parsed.output);
        i = parsed.end;
        continue;
      }
    } else if (name == 'infer') {
      final parsed = _parseProofInfer(
        source,
        word.end,
        depth,
        maxEnd: source.length,
        forPreview: forPreview,
      );
      if (parsed != null) {
        out.write(parsed.output);
        i = parsed.end;
        continue;
      }
    } else if (name == 'AxiomC' || name == 'AXC') {
      final parsed = _parseBussproof(
        source,
        i,
        depth,
        requireDisplayProof: true,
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

String? _buildInferenceRule(
  List<String> premises,
  String conclusion, {
  String? leftLabel,
  String? rightLabel,
  String lineStyle = 'single',
  bool forPreview = false,
}) {
  final trimmedConclusion = conclusion.trim();
  if (trimmedConclusion.isEmpty) return null;
  final activePremises = [
    for (final p in premises)
      if (!_pureSpacing.hasMatch(p)) p.trim(),
  ];
  final left = leftLabel?.trim() ?? '';
  final right = rightLabel?.trim() ?? '';
  if (!forPreview) {
    final numerator = activePremises.isEmpty
        ? r'\;'
        : activePremises.join(r' \vphantom{\text{panache:sep}} ');
    final core =
        '\\frac{\\vphantom{\\text{panache:infer:$lineStyle}}$numerator}{$trimmedConclusion}';
    if (left.isEmpty && right.isEmpty) return core;
    final parts = <String>[];
    if (left.isNotEmpty) parts.add('{\\vphantom{\\text{panache:left}}$left}');
    parts.add(core);
    if (right.isNotEmpty) {
      parts.add('{\\vphantom{\\text{panache:right}}$right}');
    }
    return '{${parts.join()}}';
  }
  final numerator = activePremises.isEmpty
      ? r'\;'
      : activePremises.join(_premiseGap);
  final core = '\\frac{$numerator}{$trimmedConclusion}';
  if (left.isEmpty && right.isEmpty) return core;
  final parts = <String>[];
  if (left.isNotEmpty) parts.add('{$left}\\;');
  parts.add(core);
  if (right.isNotEmpty) parts.add('\\;{$right}');
  return '{${parts.join()}}';
}

String _escapeTextLiteral(String raw) {
  final out = StringBuffer();
  for (var i = 0; i < raw.length; i++) {
    final c = raw[i];
    out.write(switch (c) {
      '\\' => r'\textbackslash{}',
      '{' => r'\{',
      '}' => r'\}',
      '%' => r'\%',
      '&' => r'\&',
      '#' => r'\#',
      '_' => r'\_',
      r'$' => r'\$',
      '^' => r'\textasciicircum{}',
      '~' => r'\textasciitilde{}',
      _ => c,
    });
  }
  return out.toString();
}

String _plainTextToTex(String raw) {
  if (raw.isEmpty) return '';
  final out = StringBuffer();
  var i = 0;
  var buf = StringBuffer();
  void flushBuf() {
    if (buf.isEmpty) return;
    out.write('\\text{${_escapeTextLiteral(buf.toString())}}');
    buf = StringBuffer();
  }

  while (i < raw.length) {
    if (raw[i] == r'\') {
      if (i + 1 < raw.length && raw[i + 1] == r'\') {
        buf.write(r'\');
        i += 2;
        continue;
      }
      if (i + 1 < raw.length && r'%&_$#{}'.contains(raw[i + 1])) {
        buf.write(raw[i + 1]);
        i += 2;
        continue;
      }
      final word = _controlWord.matchAsPrefix(raw, i);
      if (word != null && _literalBoxCommands.contains(word[1])) {
        final arg = _readBracedArg(raw, word.end);
        if (arg != null) {
          flushBuf();
          out.write(
            '\\${word[1]}{${_escapeAmpersandsInTextBoxBody(arg.body)}}',
          );
          i = arg.end;
          continue;
        }
      }
      if (word != null && _benignLabelSwitches.contains(word[1])) {
        i = _horizontalSpace.matchAsPrefix(raw, word.end)!.end;
        continue;
      }
      if (word != null && _labelWrapperCommands.contains(word[1])) {
        final arg = _readBracedArg(raw, word.end);
        if (arg != null) {
          flushBuf();
          out.write('\\text{${_escapeAmpersandsInTextBoxBody(arg.body)}}');
          i = arg.end;
          continue;
        }
      }
    }
    buf.write(raw[i++]);
  }
  flushBuf();
  return out.toString();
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

String _escapeAmpersandsInTextBoxes(String source) {
  if (!source.contains('&')) return source;
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    if (source[i] != r'\') {
      out.write(source[i++]);
      continue;
    }
    final word = _controlWord.matchAsPrefix(source, i);
    if (word != null && _literalBoxCommands.contains(word[1])) {
      final arg = _readBracedArg(source, word.end);
      if (arg != null) {
        out.write('\\${word[1]}{${_escapeAmpersandsInTextBoxBody(arg.body)}}');
        i = arg.end;
        continue;
      }
    }
    final end = word?.end ?? (i + 2).clamp(0, source.length);
    out.write(source.substring(i, end));
    i = end;
  }
  return out.toString();
}

String _stripLabelWrappers(String source) {
  final out = StringBuffer();
  var i = 0;
  var endsWithControlWord = false;
  while (i < source.length) {
    if (source[i] != r'\') {
      final c = source[i++];
      out.write(c);
      endsWithControlWord = endsWithControlWord && _asciiLetter.hasMatch(c);
      continue;
    }
    final word = _controlWord.matchAsPrefix(source, i);
    if (word != null) {
      final name = word[1]!;
      if (_benignLabelSwitches.contains(name)) {
        final next = _horizontalSpace.matchAsPrefix(source, word.end)!.end;
        if (endsWithControlWord &&
            next < source.length &&
            _asciiLetter.hasMatch(source[next])) {
          out.write(' ');
          endsWithControlWord = false;
        }
        i = next;
        continue;
      }
      if (_labelWrapperCommands.contains(name)) {
        final arg = _readBracedArg(source, word.end);
        if (arg != null) {
          final inner = _stripLabelWrappers(arg.body);
          out.write('\\text{${_escapeAmpersandsInTextBoxBody(inner)}}');
          endsWithControlWord = false;
          i = arg.end;
          continue;
        }
      }
      out.write(word[0]);
      endsWithControlWord = true;
      i = word.end;
      continue;
    }
    final end = (i + 2).clamp(0, source.length);
    out.write(source.substring(i, end));
    endsWithControlWord = false;
    i = end;
  }
  return out.toString();
}

String? _convertMixedTextAndMath(
  String input,
  int depth, {
  bool forPreview = false,
}) {
  final out = StringBuffer();
  var i = 0;
  var textStart = 0;
  void flushText(int end) {
    if (end <= textStart) return;
    out.write(_plainTextToTex(input.substring(textStart, end)));
  }

  while (i < input.length) {
    final c = input[i];
    if (c == r'\' && i + 1 < input.length && input[i + 1] == '(') {
      flushText(i);
      final close = _findUnescapedSubstring(input, i + 2, r'\)');
      if (close < 0) return null;
      final math = _normalize(
        input.substring(i + 2, close),
        depth + 1,
        forPreview: forPreview,
      ).trim();
      out.write(_wrapInlineMathPiece(math));
      i = close + 2;
      textStart = i;
      continue;
    }
    if (c == r'$' && !_isEscaped(input, i)) {
      if (i + 1 < input.length && input[i + 1] == r'$') return null;
      flushText(i);
      final close = _findUnescapedDollar(input, i + 1);
      if (close < 0) return null;
      final math = _normalize(
        input.substring(i + 1, close),
        depth + 1,
        forPreview: forPreview,
      ).trim();
      out.write(_wrapInlineMathPiece(math));
      i = close + 1;
      textStart = i;
      continue;
    }
    if (c == r'\') {
      i += 2;
      continue;
    }
    i++;
  }
  flushText(input.length);
  return out.toString();
}

String _wrapInlineMathPiece(String math) {
  if (math.isEmpty) return '';
  if (math.startsWith('^') || math.startsWith('_')) {
    return '{}$math';
  }
  return '{$math}';
}

int _findUnescapedDollar(String source, int start) {
  for (var i = start; i < source.length; i++) {
    if (source[i] == r'\') {
      i++;
      continue;
    }
    if (source[i] == r'$') {
      if (i + 1 < source.length && source[i + 1] == r'$') return -1;
      return i;
    }
  }
  return -1;
}

int _findUnescapedSubstring(String source, int start, String target) {
  for (var i = start; i < source.length; i++) {
    if (source.startsWith(target, i) && !_isEscaped(source, i)) {
      return i;
    }
    if (source[i] == r'\') {
      i++;
    }
  }
  return -1;
}

bool _hasUnescapedInlineMathDelimiter(String source) {
  for (var i = 0; i < source.length; i++) {
    final c = source[i];
    if (c == r'\') {
      if (i + 1 < source.length && source[i + 1] == '(') return true;
      i++;
      continue;
    }
    if (c == r'$') return true;
  }
  return false;
}

String? _formatRuleLabel(String raw, int depth, {bool forPreview = false}) {
  if (depth > _maxInferenceDepth || _hasVerb(raw)) return null;
  final stripped = _stripUnescapedComments(raw).trim();
  if (stripped.isEmpty) return '';
  final cleaned = _stripLabelWrappers(stripped).trim();
  if (cleaned.isEmpty) return '';
  if (_hasUnescapedInlineMathDelimiter(cleaned)) {
    return _convertMixedTextAndMath(cleaned, depth, forPreview: forPreview);
  }
  if (!_mathCommandHint.hasMatch(cleaned)) {
    return '\\text{${_escapeTextLiteral(cleaned)}}';
  }
  final escaped = _escapeAmpersandsInTextBoxes(cleaned);
  return _normalize(escaped, depth + 1, forPreview: forPreview);
}

List<String> _splitTopLevel(
  String source, {
  bool onAmpersand = false,
  bool onAnd = false,
  bool onBlankLine = false,
}) {
  final parts = <String>[];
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
    if (braceDepth == 0 && envDepth == 0 && onBlankLine) {
      final blank = _blankLine.matchAsPrefix(source, i);
      if (blank != null) {
        parts.add(source.substring(start, i));
        i = blank.end;
        start = i;
        continue;
      }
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
      if (braceDepth == 0 && envDepth == 0) {
        if (source.startsWith(r'\\', i)) {
          parts.add(source.substring(start, i));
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
        if (onAnd && word != null && word[1] == 'and') {
          parts.add(source.substring(start, i));
          i = word.end;
          start = i;
          continue;
        }
      }
      i = word?.end ?? (i + 2).clamp(0, source.length);
      continue;
    }
    if (braceDepth == 0 && envDepth == 0 && onAmpersand && c == '&') {
      parts.add(source.substring(start, i));
      i++;
      start = i;
      continue;
    }
    i++;
  }
  parts.add(source.substring(start));
  return parts;
}

List<String> _splitTopLevelCommas(String source) {
  final parts = <String>[];
  var start = 0;
  var braceDepth = 0;
  var parenDepth = 0;
  var bracketDepth = 0;
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == '%') {
      i = _skipComment(source, i, source.length);
      continue;
    }
    if (c == r'\') {
      i += 2;
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}' && braceDepth > 0) {
      braceDepth--;
    } else if (c == '(') {
      parenDepth++;
    } else if (c == ')' && parenDepth > 0) {
      parenDepth--;
    } else if (c == '[') {
      bracketDepth++;
    } else if (c == ']' && bracketDepth > 0) {
      bracketDepth--;
    } else if (c == ',' &&
        braceDepth == 0 &&
        parenDepth == 0 &&
        bracketDepth == 0) {
      parts.add(source.substring(start, i));
      start = i + 1;
    }
    i++;
  }
  parts.add(source.substring(start));
  return parts;
}

int _topLevelEqualsIndex(String entry) {
  var braceDepth = 0;
  var parenDepth = 0;
  var bracketDepth = 0;
  for (var i = 0; i < entry.length; i++) {
    final c = entry[i];
    if (c == '%') {
      i = _skipComment(entry, i, entry.length) - 1;
      continue;
    }
    if (c == r'\') {
      i++;
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}' && braceDepth > 0) {
      braceDepth--;
    } else if (c == '(') {
      parenDepth++;
    } else if (c == ')' && parenDepth > 0) {
      parenDepth--;
    } else if (c == '[') {
      bracketDepth++;
    } else if (c == ']' && bracketDepth > 0) {
      bracketDepth--;
    } else if (c == '=' &&
        braceDepth == 0 &&
        parenDepth == 0 &&
        bracketDepth == 0) {
      return i;
    }
  }
  return -1;
}

({String? left, String? right})? _parseInferruleOptions(
  String rawOpt,
  bool starred,
  int depth, {
  bool forPreview = false,
}) {
  final stripped = _stripUnescapedComments(rawOpt);
  if (!starred) {
    final right = _formatRuleLabel(stripped, depth, forPreview: forPreview);
    return right == null ? null : (left: null, right: right);
  }
  final entries = _splitTopLevelCommas(stripped);
  final hasKeyVal = entries.any((e) => _topLevelEqualsIndex(e) >= 0);
  if (!hasKeyVal) {
    final right = _formatRuleLabel(stripped, depth, forPreview: forPreview);
    return right == null ? null : (left: null, right: right);
  }
  String? leftLabel;
  String? rightLabel;
  String? labLabel;
  for (final entry in entries) {
    final trimmed = entry.trim();
    if (trimmed.isEmpty) continue;
    final eq = _topLevelEqualsIndex(trimmed);
    if (eq < 0) {
      final keyOnly = trimmed.toLowerCase();
      if (_benignInferruleKeys.contains(keyOnly)) continue;
      return null;
    }
    final key = trimmed.substring(0, eq).trim().toLowerCase();
    var value = trimmed.substring(eq + 1).trim();
    if (value.startsWith('{') && value.endsWith('}')) {
      final braced = _readBracedArg(value, 0);
      if (braced != null && braced.end == value.length) {
        value = braced.body;
      }
    }
    switch (key) {
      case 'left':
        leftLabel = _formatRuleLabel(value, depth, forPreview: forPreview);
        if (leftLabel == null) return null;
      case 'right':
        rightLabel = _formatRuleLabel(value, depth, forPreview: forPreview);
        if (rightLabel == null) return null;
      case 'lab' || 'label':
        labLabel = _formatRuleLabel(value, depth, forPreview: forPreview);
        if (labLabel == null) return null;
      default:
        if (!_benignInferruleKeys.contains(key)) return null;
    }
  }
  if (labLabel != null && labLabel.isNotEmpty) {
    if (rightLabel == null || rightLabel.isEmpty) {
      rightLabel = labLabel;
    } else if (leftLabel == null || leftLabel.isEmpty) {
      leftLabel = labLabel;
    }
  }
  return (left: leftLabel, right: rightLabel);
}

({String output, int end})? _parseInferrule(
  String source,
  int afterCommand,
  int depth, {
  required int maxEnd,
  bool forPreview = false,
}) {
  if (depth > _maxInferenceDepth) return null;
  var pos = _skipWhitespaceAndComments(source, afterCommand, maxEnd);
  final starred = pos < maxEnd && source[pos] == '*';
  if (starred) pos = _skipWhitespaceAndComments(source, pos + 1, maxEnd);

  String? leftLabel;
  String? rightLabel;
  final opt = _readOptionalBracketArg(source, pos, maxEnd: maxEnd);
  if (opt != null) {
    final labels = _parseInferruleOptions(
      opt.body,
      starred,
      depth,
      forPreview: forPreview,
    );
    if (labels == null) return null;
    leftLabel = labels.left;
    rightLabel = labels.right;
    pos = opt.end;
  }

  final premisesArg = _readBracedArg(source, pos, maxEnd: maxEnd);
  if (premisesArg == null || _hasVerb(premisesArg.body)) return null;
  final conclusionArg = _readBracedArg(source, premisesArg.end, maxEnd: maxEnd);
  if (conclusionArg == null || _hasVerb(conclusionArg.body)) return null;

  final premiseBody = _stripUnescapedComments(premisesArg.body);
  final rawPremises = _splitTopLevel(premiseBody, onAnd: true);
  final premises = [
    for (final p in rawPremises)
      _normalize(p, depth + 1, forPreview: forPreview),
  ];
  final conclusion = _normalize(
    _stripUnescapedComments(conclusionArg.body),
    depth + 1,
    forPreview: forPreview,
  );
  final output = _buildInferenceRule(
    premises,
    conclusion,
    leftLabel: leftLabel,
    rightLabel: rightLabel,
    forPreview: forPreview,
  );
  return output == null ? null : (output: output, end: conclusionArg.end);
}

({String output, int end})? _parseProofInfer(
  String source,
  int afterCommand,
  int depth, {
  required int maxEnd,
  bool forPreview = false,
}) {
  if (depth > _maxInferenceDepth) return null;
  var pos = _skipWhitespaceAndComments(source, afterCommand, maxEnd);
  if (pos < maxEnd && source[pos] == '*') return null;

  String? rightLabel;
  final opt = _readOptionalBracketArg(source, pos, maxEnd: maxEnd);
  if (opt != null) {
    rightLabel = _formatRuleLabel(opt.body, depth, forPreview: forPreview);
    if (rightLabel == null) return null;
    pos = opt.end;
  }

  final conclusionArg = _readBracedArg(source, pos, maxEnd: maxEnd);
  if (conclusionArg == null || _hasVerb(conclusionArg.body)) return null;
  final premisesArg = _readBracedArg(source, conclusionArg.end, maxEnd: maxEnd);
  if (premisesArg == null || _hasVerb(premisesArg.body)) return null;

  final premiseBody = _stripUnescapedComments(premisesArg.body);
  final rawPremises = _splitTopLevel(premiseBody, onAmpersand: true);
  final premises = [
    for (final p in rawPremises)
      _normalize(p, depth + 1, forPreview: forPreview),
  ];
  final conclusion = _normalize(
    _stripUnescapedComments(conclusionArg.body),
    depth + 1,
    forPreview: forPreview,
  );
  final output = _buildInferenceRule(
    premises,
    conclusion,
    rightLabel: rightLabel,
    forPreview: forPreview,
  );
  return output == null ? null : (output: output, end: premisesArg.end);
}

String _stripMathparMetadata(String body) {
  final out = StringBuffer();
  var i = 0;
  var endsWithControlWord = false;
  while (i < body.length) {
    final c = body[i];
    if (c == '%') {
      i = _skipComment(body, i, body.length);
      continue;
    }
    if (c == r'\') {
      final word = _controlWord.matchAsPrefix(body, i);
      if (word != null && (word[1] == 'mprset' || word[1] == 'label')) {
        final arg = _readBracedArg(body, word.end);
        if (arg != null) {
          if (endsWithControlWord &&
              arg.end < body.length &&
              _asciiLetter.hasMatch(body[arg.end])) {
            out.write(' ');
            endsWithControlWord = false;
          }
          i = arg.end;
          continue;
        }
      }
      final chunk = word?[0] ?? body.substring(i, (i + 2).clamp(0, body.length));
      out.write(chunk);
      endsWithControlWord = word != null;
      i += chunk.length;
      continue;
    }
    out.write(c);
    endsWithControlWord = endsWithControlWord && _asciiLetter.hasMatch(c);
    i++;
  }
  return out.toString();
}

String? _convertMathpar(String body, int depth, {bool forPreview = false}) {
  if (depth > _maxInferenceDepth || _hasVerb(body)) return null;
  final cleaned = _stripMathparMetadata(body);
  final rawItems = _splitTopLevel(
    cleaned,
    onAnd: true,
    onBlankLine: true,
  );
  final items = <String>[];
  for (final raw in rawItems) {
    final trimmed = raw.trim();
    if (trimmed.isEmpty || _pureSpacing.hasMatch(trimmed)) continue;
    final normalized = _normalize(
      trimmed,
      depth + 1,
      forPreview: forPreview,
    ).trim();
    if (normalized.isEmpty) return null;
    items.add(normalized);
  }
  if (items.isEmpty) return null;
  if (items.length == 1) return '{${items.single}}';
  final rows = items.map((item) => '& {$item}').join(r' \\ ');
  return '\\begin{aligned} $rows \\end{aligned}';
}

String? _normalizeBussproofCell(
  String raw,
  int depth, {
  bool forPreview = false,
}) {
  if (depth > _maxInferenceDepth || _hasVerb(raw)) return null;
  final stripped = _stripUnescapedComments(raw).trim();
  if (stripped.isEmpty || _pureSpacing.hasMatch(stripped)) return '';
  if (_hasUnescapedInlineMathDelimiter(stripped)) {
    return _convertMixedTextAndMath(stripped, depth, forPreview: forPreview);
  }
  final norm = _normalize(stripped, depth + 1, forPreview: forPreview).trim();
  if (norm.isEmpty) return '';
  if (!_plainProseMathOp.hasMatch(norm) &&
      (_plainProseLetters.hasMatch(norm) || _cjkChar.hasMatch(norm))) {
    return '\\text{${_escapeTextLiteral(norm)}}';
  }
  return norm;
}

({String output, int end})? _parseBussproof(
  String source,
  int start,
  int depth, {
  required bool requireDisplayProof,
  required int maxEnd,
  bool forPreview = false,
}) {
  if (depth > _maxInferenceDepth) return null;
  final stack = <String>[];
  String? pendingLeft;
  String? pendingRight;
  var lineStyle = 'single';
  var commands = 0;
  var sawDisplayProof = false;
  var i = _skipWhitespaceAndComments(source, start, maxEnd);

  while (i < maxEnd) {
    if (source[i] != r'\') return null;
    final word = _controlWord.matchAsPrefix(source, i);
    if (word == null || word.end > maxEnd) return null;
    final name = word[1]!;
    if (++commands > _maxProofCommands) return null;

    if (name == 'AxiomC' || name == 'AXC') {
      final arg = _readBracedArg(source, word.end, maxEnd: maxEnd);
      if (arg == null) return null;
      final cell = _normalizeBussproofCell(
        arg.body,
        depth + 1,
        forPreview: forPreview,
      );
      if (cell == null) return null;
      if (stack.length >= _maxStackSize) return null;
      stack.add(cell);
      i = _skipWhitespaceAndComments(source, arg.end, maxEnd);
      continue;
    }
    if (name == 'LeftLabel' || name == 'LL') {
      final arg = _readBracedArg(source, word.end, maxEnd: maxEnd);
      if (arg == null) return null;
      final label = _formatRuleLabel(
        arg.body,
        depth + 1,
        forPreview: forPreview,
      );
      if (label == null) return null;
      pendingLeft = label;
      i = _skipWhitespaceAndComments(source, arg.end, maxEnd);
      continue;
    }
    if (name == 'RightLabel' || name == 'RL') {
      final arg = _readBracedArg(source, word.end, maxEnd: maxEnd);
      if (arg == null) return null;
      final label = _formatRuleLabel(
        arg.body,
        depth + 1,
        forPreview: forPreview,
      );
      if (label == null) return null;
      pendingRight = label;
      i = _skipWhitespaceAndComments(source, arg.end, maxEnd);
      continue;
    }
    if (name == 'doubleLine') {
      lineStyle = 'double';
      i = _skipWhitespaceAndComments(source, word.end, maxEnd);
      continue;
    }
    if (name == 'noLine') {
      lineStyle = 'none';
      i = _skipWhitespaceAndComments(source, word.end, maxEnd);
      continue;
    }
    if (name == 'singleLine' || name == 'solidLine') {
      lineStyle = 'single';
      i = _skipWhitespaceAndComments(source, word.end, maxEnd);
      continue;
    }
    final arity = _bussproofRuleArity[name];
    if (arity != null) {
      if (stack.length < arity) return null;
      final arg = _readBracedArg(source, word.end, maxEnd: maxEnd);
      if (arg == null) return null;
      final conclusion = _normalizeBussproofCell(
        arg.body,
        depth + 1,
        forPreview: forPreview,
      );
      if (conclusion == null || conclusion.isEmpty) return null;
      final premises = stack.sublist(stack.length - arity);
      stack.removeRange(stack.length - arity, stack.length);
      final rule = _buildInferenceRule(
        premises,
        conclusion,
        leftLabel: pendingLeft,
        rightLabel: pendingRight,
        lineStyle: lineStyle,
        forPreview: forPreview,
      );
      if (rule == null) return null;
      pendingLeft = null;
      pendingRight = null;
      lineStyle = 'single';
      stack.add(rule);
      i = _skipWhitespaceAndComments(source, arg.end, maxEnd);
      continue;
    }
    if (_bussproofNoopCommands.contains(name)) {
      i = _skipWhitespaceAndComments(source, word.end, maxEnd);
      continue;
    }
    if (name == 'DisplayProof' || name == 'DP') {
      if (stack.length != 1 ||
          pendingLeft != null ||
          pendingRight != null ||
          stack.single.isEmpty) {
        return null;
      }
      sawDisplayProof = true;
      i = word.end;
      if (requireDisplayProof) {
        return (output: stack.single, end: i);
      }
      i = _skipWhitespaceAndComments(source, i, maxEnd);
      continue;
    }
    return null;
  }

  if (requireDisplayProof && !sawDisplayProof) return null;
  if (stack.length != 1 ||
      pendingLeft != null ||
      pendingRight != null ||
      stack.single.isEmpty) {
    return null;
  }
  return (output: stack.single, end: i);
}
