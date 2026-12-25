const _tabularEnvs = {
  'table',
  'table*',
  'tabular',
  'tabular*',
  'tabularx',
  'array',
  'darray',
};

const _nestedTabularEnvs = {'tabular', 'tabular*', 'tabularx'};

const _dualModeCourseCommands = {
  'ce',
  'num',
  'si',
  'unit',
  'ang',
  'numlist',
  'numproduct',
};

const _dualModeTwoArgCourseCommands = {
  'SI',
  'qty',
  'numrange',
  'SIlist',
  'qtylist',
  'SIproduct',
  'qtyproduct',
};

const _dualModeThreeArgCourseCommands = {
  'SIrange',
  'qtyrange',
};

const _textStyleCommands = {
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
  'textsf',
  'textnormal',
  'textup',
  'textmd',
  'emph',
  'mbox',
  'hbox',
};

const _harmlessTextSwitches = {
  'centering',
  'raggedright',
  'raggedleft',
  'arraybackslash',
  'noindent',
  'bfseries',
  'itshape',
  'rmfamily',
  'ttfamily',
  'sffamily',
  'upshape',
  'mdseries',
  'normalfont',
  'tiny',
  'scriptsize',
  'footnotesize',
  'small',
  'normalsize',
  'large',
  'Large',
  'LARGE',
  'huge',
  'Huge',
};

const _harmlessFloatSwitches = {
  'centering',
  'raggedright',
  'raggedleft',
  'noindent',
  'tiny',
  'scriptsize',
  'footnotesize',
  'small',
  'normalsize',
  'large',
  'Large',
  'smallskip',
  'medskip',
  'bigskip',
};

const _textSymbolCommands = {
  'textbackslash': r'\',
  'textasciitilde': '~',
  'textasciicircum': '^',
  'textdegree': '°',
  'textcelsius': '°C',
  'textOmega': 'Ω',
  'textohm': 'Ω',
  'textmu': 'μ',
  'textmicro': 'μ',
  'texttimes': '×',
  'textpm': '±',
  'textendash': '–',
  'textemdash': '—',
  'dots': '…',
  'ldots': '…',
  'textellipsis': '…',
};

const _escapedTextChars = {
  '%': '%',
  '&': '&',
  '#': '#',
  '_': '_',
  r'$': r'$',
  '{': '{',
  '}': '}',
  ' ': ' ',
  ',': ' ',
  ';': ' ',
  ':': ' ',
};

const _zeroLengthPattern = r'^0+(?:\.0+)?(?:pt|mm|cm|em|ex|sp|bp|pc|dd|cc|in)?$';

final _tabularTrigger = RegExp(
  r'\\begin\{(?:table\*?|tabular\*?|tabularx|d?array)\}',
);
final _envTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _controlToken = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _whitespace = RegExp(r'[ \t\r\n]');
final _sameLineSpacing = RegExp(
  r'[ \t]*\[[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);
final _arrayExtendedRule = RegExp(
  r'\\(?:toprule|midrule|bottomrule|cmidrule|cline|cdashline|addlinespace|specialrule|tabularnewline)(?![A-Za-z])',
);
final _arrayExtendedSpec = RegExp(r'[*@><XS]|[pmbWw]\{');
final _mathOpenHook = RegExp(r'^\$\s*(?:\\(?:displaystyle|textstyle)\b\s*)?$');
final _mathCloseHook = RegExp(r'^\$\s*$');
final _rangePattern = RegExp(r'^\s*(\d+)\s*-\s*(\d+)\s*$');
final _trimPattern = RegExp(r'^[lr]+$');
final _zeroLength = RegExp(_zeroLengthPattern);

const _maxTabularChars = 16000;

// Keep literal text commands protected like course_latex.dart; \fbox is
// intentionally excluded here so boxed tables such as \fbox{\begin{tabular}...}
// can still normalize.
const _literalTextCommands = {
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
};

/// Converts LaTeX `tabular` / `tabular*` / `tabularx` / `table` environments
/// (including `booktabs` three-line rules and `*{N}{cols}` repeaters) and
/// extended `array` / `darray` blocks into the `array` subset supported by
/// `flutter_math_fork`. Unsupported or ambiguous constructs stay verbatim.
String normalizeTabularLatex(String source) =>
    _normalizeTabularLatex(source, depth: 0) ?? source;

String? _normalizeTabularLatex(String source, {required int depth}) {
  if (depth > 16 || source.length > _maxTabularChars) {
    return depth == 0 ? source : null;
  }
  if (!_tabularTrigger.hasMatch(source)) {
    return source;
  }
  final out = StringBuffer();
  var cursor = 0;
  var changed = false;
  while (cursor < source.length) {
    if (source[cursor] == '%' && !_isEscaped(source, cursor)) {
      final nl = _nextLineEnd(source, cursor);
      final end = nl < 0 ? source.length : nl + 1;
      out.write(source.substring(cursor, end));
      if (out.length > _maxTabularChars) return null;
      cursor = end;
      continue;
    }
    if (source[cursor] == r'\') {
      if (source.startsWith(r'\\', cursor)) {
        out.write(r'\\');
        if (out.length > _maxTabularChars) return null;
        cursor += 2;
        continue;
      }
      if (source.startsWith(r'\verb', cursor) &&
          (cursor + 5 >= source.length ||
              !_asciiLetter.hasMatch(source[cursor + 5]))) {
        final stop = _verbEnd(source, cursor + 5);
        if (stop != null) {
          out.write(source.substring(cursor, stop));
          if (out.length > _maxTabularChars) return null;
          cursor = stop;
          continue;
        }
      }
      final cmdToken = _controlToken.matchAsPrefix(source, cursor);
      if (cmdToken != null && _literalTextCommands.contains(cmdToken[1]!)) {
        final arg = _readBraced(source, cmdToken.end);
        final end = arg?.end ?? cmdToken.end;
        out.write(source.substring(cursor, end));
        if (out.length > _maxTabularChars) return null;
        cursor = end;
        continue;
      }
      final tag = _envTag.matchAsPrefix(source, cursor);
      if (tag != null &&
          tag[1] == 'begin' &&
          _tabularEnvs.contains(tag[2]!)) {
        final name = tag[2]!;
        final matched = _matchEnvironment(source, cursor, name);
        if (matched != null) {
          final raw = source.substring(cursor, matched.end);
          final converted = _convertTopLevelEnv(
            name,
            matched.body,
            depth: depth + 1,
          );
          if (converted != null && converted != raw) {
            out.write(converted);
            changed = true;
          } else {
            out.write(raw);
          }
          if (out.length > _maxTabularChars) return null;
          cursor = matched.end;
          continue;
        }
      }
    }
    out.write(source[cursor++]);
    if (out.length > _maxTabularChars) return null;
  }
  return changed ? out.toString() : source;
}

bool _isEscaped(String s, int index) {
  var backslashes = 0;
  for (var i = index - 1; i >= 0 && s[i] == r'\'; i--) {
    backslashes++;
  }
  return backslashes.isOdd;
}

int _nextLineEnd(String s, int from) {
  final nextLf = s.indexOf('\n', from);
  final nextCr = s.indexOf('\r', from);
  if (nextLf != -1 && nextCr != -1) {
    return nextLf < nextCr ? nextLf : nextCr;
  }
  return nextLf != -1 ? nextLf : nextCr;
}

int? _verbEnd(String source, int end) {
  var i = end;
  if (i < source.length && source[i] == '*') i++;
  if (i >= source.length) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (i == end && _asciiLetter.hasMatch(delim)) return null;
  final lineEnd = _nextLineEnd(source, i + 1);
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

({String body, int end})? _matchEnvironment(
  String source,
  int start,
  String name,
) {
  final open = _envTag.matchAsPrefix(source, start);
  if (open == null || open[1] != 'begin' || open[2] != name) return null;
  final bodyStart = open.end;
  final stack = <String>[name];
  var cursor = bodyStart;
  while (cursor < source.length) {
    if (source[cursor] == '%' && !_isEscaped(source, cursor)) {
      final nl = _nextLineEnd(source, cursor);
      cursor = nl < 0 ? source.length : nl + 1;
      continue;
    }
    if (source[cursor] == r'\') {
      if (source.startsWith(r'\\', cursor)) {
        cursor += 2;
        continue;
      }
      if (source.startsWith(r'\verb', cursor) &&
          (cursor + 5 >= source.length ||
              !_asciiLetter.hasMatch(source[cursor + 5]))) {
        final stop = _verbEnd(source, cursor + 5);
        if (stop != null) {
          cursor = stop;
          continue;
        }
      }
      final tag = _envTag.matchAsPrefix(source, cursor);
      if (tag != null) {
        if (tag[1] == 'begin') {
          stack.add(tag[2]!);
          if (stack.length > 16) return null;
        } else {
          if (stack.removeLast() != tag[2]) return null;
          if (stack.isEmpty) {
            return (body: source.substring(bodyStart, cursor), end: tag.end);
          }
        }
        cursor = tag.end;
        continue;
      }
    }
    cursor++;
  }
  return null;
}

String _stripComments(String input) {
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < input.length) {
    if (input[cursor] == r'\') {
      if (input.startsWith(r'\verb', cursor) &&
          (cursor + 5 >= input.length ||
              !_asciiLetter.hasMatch(input[cursor + 5]))) {
        final stop = _verbEnd(input, cursor + 5);
        if (stop != null) {
          out.write(input.substring(cursor, stop));
          cursor = stop;
          continue;
        }
      }
      if (cursor + 1 < input.length) {
        out.write(input.substring(cursor, cursor + 2));
        cursor += 2;
        continue;
      }
      out.write(input[cursor++]);
      continue;
    }
    if (input[cursor] == '%') {
      final nl = _nextLineEnd(input, cursor);
      if (nl < 0) break;
      out.write(input[nl]);
      cursor = nl + 1;
      continue;
    }
    out.write(input[cursor++]);
  }
  return out.toString();
}

int _skipWs(String s, int i) {
  while (i < s.length && _whitespace.hasMatch(s[i])) {
    i++;
  }
  return i;
}

({String body, int end})? _readDelimited(
  String s,
  int start,
  String open,
  String close,
) {
  final i = _skipWs(s, start);
  if (i >= s.length || s[i] != open) return null;
  var depth = 1;
  for (var p = i + 1; p < s.length; p++) {
    if (s[p] == r'\') {
      p++;
      continue;
    }
    if (s[p] == open) {
      depth++;
    } else if (s[p] == close && --depth == 0) {
      return (body: s.substring(i + 1, p), end: p + 1);
    }
  }
  return null;
}

({String body, int end})? _readBraced(String s, int start) =>
    _readDelimited(s, start, '{', '}');

({String body, int end})? _readOptionalBracket(String s, int start) =>
    _readDelimited(s, start, '[', ']');

({String body, int end})? _readOptionalParen(String s, int start) =>
    _readDelimited(s, start, '(', ')');

String? _convertTopLevelEnv(String name, String rawBody, {required int depth}) {
  if (depth > 16) return null;
  final body = _stripComments(rawBody);
  if (name == 'table' || name == 'table*') {
    return _convertTableFloat(body, depth: depth + 1)?.tex;
  }
  final isArray = name == 'array' || name == 'darray';
  if (isArray && !_arrayNeedsRewrite(body)) {
    return null;
  }
  return _convertTabularBlock(name, body, depth: depth + 1);
}

bool _arrayNeedsRewrite(String body) {
  if (_arrayExtendedRule.hasMatch(body)) return true;
  var cursor = _skipWs(body, 0);
  final pos = _readOptionalBracket(body, cursor);
  if (pos != null) cursor = pos.end;
  final spec = _readBraced(body, cursor);
  return spec != null && _arrayExtendedSpec.hasMatch(spec.body);
}

final _captionNumber = RegExp(
  r'^\s*(?:表|Table[\s~]+)[\s~]*(\d+(?:[.-]\d+)*)(?=$|[\s~:：、]|\.(?:\s|$))',
  caseSensitive: false,
);

typedef _TableRef = ({String key, String number});

/// Only associate a printed number with a single top-level label. Never
/// infer a counter from the order of floats in a pasted excerpt.
({String key, String number})? explicitTableReference(String source) {
  if (source.length > _maxTabularChars) return null;
  final name = _envTag.matchAsPrefix(source, 0)?[2];
  if (name != 'table' && name != 'table*') return null;
  final env = _matchEnvironment(source, 0, name!);
  if (env == null || env.end != source.length) return null;
  return _convertTableFloat(_stripComments(env.body), depth: 1)?.reference;
}

({String tex, _TableRef? reference})? _convertTableFloat(
  String body, {
  required int depth,
}) {
  String? number, label;
  var captions = 0, labels = 0;
  var cursor = _skipWs(body, 0);
  final placement = _readOptionalBracket(body, cursor);
  if (placement != null) cursor = placement.end;
  final parts = <String>[];
  var hasTabular = false;
  while (cursor < body.length) {
    cursor = _skipWs(body, cursor);
    if (cursor >= body.length) break;
    if (body[cursor] != r'\') return null;
    final tag = _envTag.matchAsPrefix(body, cursor);
    if (tag != null && tag[1] == 'begin') {
      final envName = tag[2]!;
      if (!_nestedTabularEnvs.contains(envName)) return null;
      final matched = _matchEnvironment(body, cursor, envName);
      if (matched == null) return null;
      final converted = _convertTabularBlock(
        envName,
        _stripComments(matched.body),
        depth: depth + 1,
      );
      if (converted == null) return null;
      parts.add(converted);
      hasTabular = true;
      cursor = matched.end;
      continue;
    }
    final token = _controlToken.matchAsPrefix(body, cursor);
    if (token == null) return null;
    final cmd = token[1]!;
    var next = token.end;
    if (_harmlessFloatSwitches.contains(cmd)) {
      cursor = next;
      continue;
    }
    if (cmd == 'label') {
      final arg = _readBraced(body, next);
      if (arg == null) return null;
      labels++;
      label = arg.body.trim();
      cursor = arg.end;
      continue;
    }
    if (cmd == 'vspace') {
      if (next < body.length && body[next] == '*') next++;
      final arg = _readBraced(body, next);
      if (arg == null) return null;
      cursor = arg.end;
      continue;
    }
    if (cmd == 'renewcommand') {
      if (next < body.length && body[next] == '*') next++;
      final target = _readBraced(body, next);
      if (target == null) return null;
      final targetName = target.body.trim();
      final val = _readBraced(body, target.end);
      if (val == null || targetName != r'\arraystretch') return null;
      cursor = val.end;
      continue;
    }
    if (cmd == 'setlength') {
      final target = _readBraced(body, next);
      if (target == null) return null;
      final val = _readBraced(body, target.end);
      if (val == null) return null;
      cursor = val.end;
      continue;
    }
    if (cmd == 'caption') {
      if (next < body.length && body[next] == '*') {
        next++;
      } else {
        final shortArg = _readOptionalBracket(body, next);
        if (shortArg != null) next = shortArg.end;
      }
      final longArg = _readBraced(body, next);
      if (longArg == null) return null;
      captions++;
      number = _captionNumber.firstMatch(longArg.body)?[1];
      final caption = _convertTabularTextAndMath(longArg.body, depth: depth + 1);
      if (caption == null) return null;
      if (caption.isNotEmpty) parts.add(caption);
      cursor = longArg.end;
      continue;
    }
    return null;
  }
  if (!hasTabular) return null;
  final result = parts.length == 1
      ? parts.single
      : '\\begin{gathered}\n${parts.join(' \\\\\n')}\n\\end{gathered}';
  if (result.length > _maxTabularChars) return null;
  return (
    tex: result,
    reference: captions == 1 && labels == 1 && number != null && label != null
        ? (key: label, number: number)
        : null,
  );
}

class _ColumnSpec {
  _ColumnSpec({
    required this.aligns,
    required this.vRules,
    required this.mathCols,
  });

  final List<String> aligns;
  final List<String> vRules;
  final List<bool> mathCols;

  int get length => aligns.length;

  String get arraySpec {
    final out = StringBuffer();
    for (var i = 0; i < aligns.length; i++) {
      out.write(vRules[i]);
      out.write(aligns[i]);
    }
    out.write(vRules[aligns.length]);
    return out.toString();
  }
}

String? _expandColumnRepeaters(String raw, {required int depth}) {
  if (depth > 8 || raw.length > 512) return null;
  final out = StringBuffer();
  var i = 0;
  while (i < raw.length) {
    if (raw[i] == '*') {
      final countArg = _readBraced(raw, i + 1);
      if (countArg == null) return null;
      final count = int.tryParse(countArg.body.trim());
      if (count == null || count < 0 || count > 32) return null;
      final subArg = _readBraced(raw, countArg.end);
      if (subArg == null) return null;
      final expanded = _expandColumnRepeaters(subArg.body, depth: depth + 1);
      if (expanded == null) return null;
      if (out.length + expanded.length * count > 512) return null;
      for (var k = 0; k < count; k++) {
        out.write(expanded);
      }
      i = subArg.end;
      continue;
    }
    if (raw[i] == '{') {
      final group = _readBraced(raw, i);
      if (group == null) return null;
      out.write('{${group.body}}');
      i = group.end;
      continue;
    }
    out.write(raw[i++]);
  }
  return out.length > 512 ? null : out.toString();
}

bool _isHarmlessSpacingBody(String body) {
  var i = 0;
  while (i < body.length) {
    i = _skipWs(body, i);
    if (i >= body.length) return true;
    if (body[i] == '~') {
      i++;
      continue;
    }
    if (body[i] != r'\') return false;
    final token = _controlToken.matchAsPrefix(body, i);
    if (token == null) return false;
    final cmd = token[1]!;
    var next = token.end;
    if (cmd == 'extracolsep' || cmd == 'hspace') {
      if (cmd == 'hspace' && next < body.length && body[next] == '*') next++;
      final arg = _readBraced(body, next);
      if (arg == null) return false;
      i = arg.end;
      continue;
    }
    if (const {
      'quad',
      'qquad',
      'enspace',
      'thinspace',
      'medspace',
      'thickspace',
      ',',
      ':',
      ';',
      '!',
      ' ',
    }.contains(cmd)) {
      i = next;
      continue;
    }
    return false;
  }
  return true;
}

bool _isHarmlessHookBody(String body) {
  var i = 0;
  while (i < body.length) {
    i = _skipWs(body, i);
    if (i >= body.length) return true;
    if (body[i] != r'\') return false;
    final token = _controlToken.matchAsPrefix(body, i);
    if (token == null) return false;
    if (!_harmlessTextSwitches.contains(token[1]!)) return false;
    i = token.end;
  }
  return true;
}

_ColumnSpec? _parseColumnSpec(String rawSpec) {
  final spec = _expandColumnRepeaters(rawSpec, depth: 0);
  if (spec == null) return null;
  final aligns = <String>[];
  final vRules = <String>[''];
  final mathCols = <bool>[];
  var pendingMathOpen = false;
  var pendingMathClose = false;
  var i = 0;
  while (i < spec.length) {
    final c = spec[i];
    if (_whitespace.hasMatch(c)) {
      i++;
      continue;
    }
    if (c == '<') {
      final arg = _readBraced(spec, i + 1);
      if (arg == null) return null;
      if (_mathCloseHook.hasMatch(arg.body.trim())) {
        if (!pendingMathClose || mathCols.isEmpty) return null;
        mathCols[mathCols.length - 1] = true;
        pendingMathClose = false;
      } else if (!_isHarmlessHookBody(arg.body)) {
        return null;
      }
      i = arg.end;
      continue;
    }
    if (pendingMathClose) return null;
    if (c == '>') {
      final arg = _readBraced(spec, i + 1);
      if (arg == null) return null;
      if (_mathOpenHook.hasMatch(arg.body.trim())) {
        if (pendingMathOpen) return null;
        pendingMathOpen = true;
      } else if (!_isHarmlessHookBody(arg.body)) {
        return null;
      }
      i = arg.end;
      continue;
    }
    if (c == '|') {
      if (pendingMathOpen || vRules.last.isNotEmpty) return null;
      vRules[vRules.length - 1] = '|';
      i++;
      continue;
    }
    if (c == ':') {
      if (pendingMathOpen || vRules.last.isNotEmpty) return null;
      vRules[vRules.length - 1] = ':';
      i++;
      continue;
    }
    if (c == '@') {
      if (pendingMathOpen) return null;
      final arg = _readBraced(spec, i + 1);
      if (arg == null || !_isHarmlessSpacingBody(arg.body)) return null;
      i = arg.end;
      continue;
    }
    String? align;
    var next = i + 1;
    switch (c) {
      case 'l' || 'c' || 'r':
        align = c;
      case 'X':
        align = 'l';
      case 'S':
        final opt = _readOptionalBracket(spec, next);
        if (opt != null) next = opt.end;
        align = 'c';
      case 'p' || 'm' || 'b':
        final width = _readBraced(spec, next);
        if (width == null) return null;
        next = width.end;
        align = 'l';
      case 'w' || 'W':
        final a = _readBraced(spec, next);
        if (a == null) return null;
        final trimmed = a.body.trim();
        if (trimmed != 'l' && trimmed != 'c' && trimmed != 'r') return null;
        final width = _readBraced(spec, a.end);
        if (width == null) return null;
        next = width.end;
        align = trimmed;
      default:
        return null;
    }
    aligns.add(align);
    mathCols.add(false);
    vRules.add('');
    if (pendingMathOpen) {
      pendingMathOpen = false;
      pendingMathClose = true;
    }
    i = next;
    if (aligns.length > 32) return null;
  }
  if (pendingMathOpen || pendingMathClose || aligns.isEmpty) return null;
  return _ColumnSpec(aligns: aligns, vRules: vRules, mathCols: mathCols);
}

List<String>? _splitRows(String body) {
  final rows = <String>[];
  var start = 0;
  var braceDepth = 0;
  var envDepth = 0;
  String? mathEnd;
  var i = 0;
  while (i < body.length) {
    final c = body[i];
    if (c == r'\') {
      if ((braceDepth > 0 || envDepth > 0 || mathEnd != null) &&
          body.startsWith(r'\\', i)) {
        i += 2;
        continue;
      }
      if (body.startsWith(r'\verb', i) &&
          (i + 5 >= body.length || !_asciiLetter.hasMatch(body[i + 5]))) {
        final stop = _verbEnd(body, i + 5);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      if (mathEnd == r'\)' && body.startsWith(r'\)', i)) {
        mathEnd = null;
        i += 2;
        continue;
      }
      if (mathEnd == r'\]' && body.startsWith(r'\]', i)) {
        mathEnd = null;
        i += 2;
        continue;
      }
      if (braceDepth == 0 && envDepth == 0 && mathEnd == null) {
        if (body.startsWith(r'\\', i)) {
          rows.add(body.substring(start, i));
          i += 2;
          if (i < body.length && body[i] == '*') i++;
          final spacing = _sameLineSpacing.matchAsPrefix(body, i);
          if (spacing != null) i = spacing.end;
          start = i;
          continue;
        }
        if (body.startsWith(r'\tabularnewline', i) &&
            (i + 15 >= body.length || !_asciiLetter.hasMatch(body[i + 15]))) {
          rows.add(body.substring(start, i));
          i += 15;
          if (i < body.length && body[i] == '*') i++;
          final spacing = _sameLineSpacing.matchAsPrefix(body, i);
          if (spacing != null) i = spacing.end;
          start = i;
          continue;
        }
      }
      final tag = _envTag.matchAsPrefix(body, i);
      if (tag != null) {
        if (tag[1] == 'begin') {
          envDepth++;
          if (envDepth > 16) return null;
        } else {
          envDepth--;
          if (envDepth < 0) return null;
        }
        i = tag.end;
        continue;
      }
      if (mathEnd == null && braceDepth == 0 && envDepth == 0) {
        if (body.startsWith(r'\(', i)) {
          mathEnd = r'\)';
          i += 2;
          continue;
        }
        if (body.startsWith(r'\[', i)) {
          mathEnd = r'\]';
          i += 2;
          continue;
        }
      }
      i += i + 1 < body.length ? 2 : 1;
      continue;
    }
    if (c == r'$') {
      final isDouble = body.startsWith(r'$$', i);
      if (mathEnd == null) {
        mathEnd = isDouble ? r'$$' : r'$';
        i += isDouble ? 2 : 1;
        continue;
      }
      if (mathEnd == (isDouble ? r'$$' : r'$')) {
        mathEnd = null;
        i += isDouble ? 2 : 1;
        continue;
      }
      i += isDouble ? 2 : 1;
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      braceDepth--;
      if (braceDepth < 0) return null;
    }
    i++;
  }
  if (braceDepth != 0 || envDepth != 0 || mathEnd != null) return null;
  rows.add(body.substring(start));
  return rows;
}

List<String>? _splitCells(String row) {
  final cells = <String>[];
  var start = 0;
  var braceDepth = 0;
  var envDepth = 0;
  String? mathEnd;
  var i = 0;
  while (i < row.length) {
    final c = row[i];
    if (c == r'\') {
      if (row.startsWith(r'\\', i)) {
        i += 2;
        continue;
      }
      if (row.startsWith(r'\verb', i) &&
          (i + 5 >= row.length || !_asciiLetter.hasMatch(row[i + 5]))) {
        final stop = _verbEnd(row, i + 5);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      if (mathEnd == r'\)' && row.startsWith(r'\)', i)) {
        mathEnd = null;
        i += 2;
        continue;
      }
      if (mathEnd == r'\]' && row.startsWith(r'\]', i)) {
        mathEnd = null;
        i += 2;
        continue;
      }
      final tag = _envTag.matchAsPrefix(row, i);
      if (tag != null) {
        if (tag[1] == 'begin') {
          envDepth++;
          if (envDepth > 16) return null;
        } else {
          envDepth--;
          if (envDepth < 0) return null;
        }
        i = tag.end;
        continue;
      }
      if (mathEnd == null && braceDepth == 0 && envDepth == 0) {
        if (row.startsWith(r'\(', i)) {
          mathEnd = r'\)';
          i += 2;
          continue;
        }
        if (row.startsWith(r'\[', i)) {
          mathEnd = r'\]';
          i += 2;
          continue;
        }
      }
      i += i + 1 < row.length ? 2 : 1;
      continue;
    }
    if (c == r'$') {
      final isDouble = row.startsWith(r'$$', i);
      if (mathEnd == null) {
        mathEnd = isDouble ? r'$$' : r'$';
        i += isDouble ? 2 : 1;
        continue;
      }
      if (mathEnd == (isDouble ? r'$$' : r'$')) {
        mathEnd = null;
        i += isDouble ? 2 : 1;
        continue;
      }
      i += isDouble ? 2 : 1;
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      braceDepth--;
      if (braceDepth < 0) return null;
    } else if (c == '&' && braceDepth == 0 && envDepth == 0 && mathEnd == null) {
      cells.add(row.substring(start, i));
      start = i + 1;
    }
    i++;
  }
  if (braceDepth != 0 || envDepth != 0 || mathEnd != null) return null;
  cells.add(row.substring(start));
  return cells;
}

({String rule, String rest})? _consumeLeadingRules(
  String chunk,
  int colCount,
) {
  var cursor = 0;
  var rule = '';
  while (cursor < chunk.length) {
    cursor = _skipWs(chunk, cursor);
    if (cursor >= chunk.length || chunk[cursor] != r'\') break;
    final token = _controlToken.matchAsPrefix(chunk, cursor);
    if (token == null) break;
    final cmd = token[1]!;
    var next = token.end;
    String? found;
    switch (cmd) {
      case 'hline':
        found = r'\hline';
      case 'toprule' || 'midrule' || 'bottomrule':
        final w = _readOptionalBracket(chunk, next);
        if (w != null) next = w.end;
        found = r'\hline';
      case 'hdashline':
        found = r'\hdashline';
      case 'cline' || 'cdashline':
        final range = _readBraced(chunk, next);
        if (range == null || !_isFullRange(range.body, colCount)) return null;
        next = range.end;
        found = cmd == 'cdashline' ? r'\hdashline' : r'\hline';
      case 'cmidrule':
        while (true) {
          final w = _readOptionalBracket(chunk, next);
          if (w != null) {
            next = w.end;
            continue;
          }
          final trim = _readOptionalParen(chunk, next);
          if (trim != null && _trimPattern.hasMatch(trim.body.trim())) {
            next = trim.end;
            continue;
          }
          break;
        }
        final range = _readBraced(chunk, next);
        if (range == null || !_isFullRange(range.body, colCount)) return null;
        next = range.end;
        found = r'\hline';
      case 'addlinespace':
        final h = _readOptionalBracket(chunk, next);
        if (h != null) next = h.end;
        found = '';
      case 'specialrule':
        final w = _readBraced(chunk, next);
        if (w == null) return null;
        final above = _readBraced(chunk, w.end);
        if (above == null) return null;
        final below = _readBraced(chunk, above.end);
        if (below == null) return null;
        next = below.end;
        found = _zeroLength.hasMatch(w.body.trim()) ? '' : r'\hline';
      case 'noalign':
        final arg = _readBraced(chunk, next);
        if (arg == null) return null;
        final inner = arg.body.trim();
        if (inner.isNotEmpty &&
            inner != r'\smallskip' &&
            inner != r'\medskip' &&
            inner != r'\bigskip') {
          return null;
        }
        next = arg.end;
        found = '';
      default:
        return (rule: rule, rest: chunk.substring(cursor));
    }
    if (found.isNotEmpty) {
      if (rule.isNotEmpty) return null;
      rule = found;
    }
    cursor = next;
  }
  return (rule: rule, rest: chunk.substring(cursor));
}

bool _isFullRange(String body, int colCount) {
  final m = _rangePattern.firstMatch(body);
  if (m == null) return false;
  return int.tryParse(m[1]!) == 1 && int.tryParse(m[2]!) == colCount;
}

String? _convertTabularBlock(String name, String body, {required int depth}) {
  if (depth > 16) return null;
  var cursor = _skipWs(body, 0);
  if (name == 'tabular*' || name == 'tabularx') {
    var gotWidth = false;
    var gotPos = false;
    while (!gotWidth) {
      final pos = !gotPos ? _readOptionalBracket(body, cursor) : null;
      if (pos != null) {
        gotPos = true;
        cursor = _skipWs(body, pos.end);
        continue;
      }
      final width = _readBraced(body, cursor);
      if (width == null) return null;
      gotWidth = true;
      cursor = _skipWs(body, width.end);
    }
    if (!gotPos) {
      final pos = _readOptionalBracket(body, cursor);
      if (pos != null) cursor = _skipWs(body, pos.end);
    }
  } else {
    final pos = _readOptionalBracket(body, cursor);
    if (pos != null) cursor = _skipWs(body, pos.end);
  }
  final specArg = _readBraced(body, cursor);
  if (specArg == null) return null;
  final spec = _parseColumnSpec(specArg.body);
  if (spec == null) return null;
  final content = body.substring(specArg.end);
  final chunks = _splitRows(content);
  if (chunks == null) return null;

  final isArray = name == 'array' || name == 'darray';
  final dataRows = <String>[];
  final hRules = <String>[''];
  for (var idx = 0; idx < chunks.length; idx++) {
    final parsed = _consumeLeadingRules(chunks[idx], spec.length);
    if (parsed == null) return null;
    if (parsed.rule.isNotEmpty) {
      if (hRules.last.isNotEmpty) return null;
      hRules[hRules.length - 1] = parsed.rule;
    }
    final rest = parsed.rest;
    if (rest.trim().isEmpty && idx == chunks.length - 1 && chunks.length > 1) {
      break;
    }
    if (rest.trim().isEmpty && chunks.length == 1) {
      return null;
    }
    final rawCells = _splitCells(rest);
    if (rawCells == null || rawCells.length > spec.length) return null;
    if (dataRows.length >= 32) return null;

    final outCells = <String>[];
    for (var col = 0; col < spec.length; col++) {
      final rawCell = col < rawCells.length ? rawCells[col] : '';
      final converted = _convertCell(
        rawCell,
        spec: spec,
        col: col,
        isArray: isArray,
        depth: depth + 1,
      );
      if (converted == null) return null;
      outCells.add(converted);
    }
    dataRows.add(outCells.join(' & '));
    hRules.add('');
  }
  if (dataRows.isEmpty || dataRows.length > 32) return null;
  final hasRule =
      spec.vRules.any((r) => r.isNotEmpty) || hRules.any((r) => r.isNotEmpty);
  if (hasRule && dataRows.length < 2) return null;

  final outEnv = name == 'darray' ? 'darray' : 'array';
  final bodyOut = StringBuffer();
  for (var r = 0; r < dataRows.length; r++) {
    if (r > 0) bodyOut.write(' \\\\\n');
    if (hRules[r].isNotEmpty) {
      bodyOut.write('${hRules[r]} ');
    }
    bodyOut.write(dataRows[r]);
    if (bodyOut.length > _maxTabularChars) return null;
  }
  if (hRules[dataRows.length].isNotEmpty) {
    bodyOut.write(' \\\\ ${hRules[dataRows.length]}');
  }
  final result = '\\begin{$outEnv}{${spec.arraySpec}}\n$bodyOut\n\\end{$outEnv}';
  return result.length > _maxTabularChars ? null : result;
}

String? _convertCell(
  String rawCell, {
  required _ColumnSpec spec,
  required int col,
  required bool isArray,
  required int depth,
}) {
  var cell = rawCell.trim();
  var isMathCol = spec.mathCols[col];
  if (cell.startsWith(r'\multicolumn') &&
      (cell.length == 12 || !_asciiLetter.hasMatch(cell[12]))) {
    final countArg = _readBraced(cell, 12);
    if (countArg == null) return null;
    if (int.tryParse(countArg.body.trim()) != 1) return null;
    final mcSpecArg = _readBraced(cell, countArg.end);
    if (mcSpecArg == null) return null;
    final mcSpec = _parseColumnSpec(mcSpecArg.body);
    if (mcSpec == null || mcSpec.length != 1) return null;
    final leftOk = col == 0
        ? mcSpec.vRules[0] == spec.vRules[0]
        : (mcSpec.vRules[0].isEmpty || mcSpec.vRules[0] == spec.vRules[col]);
    final rightOk = mcSpec.vRules[1] == spec.vRules[col + 1];
    if (!leftOk || !rightOk) return null;
    final bodyArg = _readBraced(cell, mcSpecArg.end);
    if (bodyArg == null || cell.substring(bodyArg.end).trim().isNotEmpty) {
      return null;
    }
    cell = bodyArg.body.trim();
    if (!isArray) isMathCol = mcSpec.mathCols[0];
  }
  if (cell.isEmpty) return '';
  if (isArray || isMathCol) {
    final normalized = _normalizeTabularLatex(cell, depth: depth + 1);
    if (normalized == null) return null;
    final result = isMathCol ? '{$normalized}' : normalized;
    return result.length > _maxTabularChars ? null : result;
  }
  return _convertTabularTextAndMath(cell, depth: depth + 1);
}

String? _escapeTexText(String s, {int maxLen = _maxTabularChars}) {
  final out = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    final ch = s[i];
    switch (ch) {
      case r'\':
        out.write(r'\textbackslash{}');
      case '{':
        out.write(r'\{');
      case '}':
        out.write(r'\}');
      case '%':
        out.write(r'\%');
      case '&':
        out.write(r'\&');
      case '#':
        out.write(r'\#');
      case '_':
        out.write(r'\_');
      case r'$':
        out.write(r'\$');
      case '^':
        out.write(r'\textasciicircum{}');
      case '~':
        out.write(r'\textasciitilde{}');
      default:
        out.write(ch);
    }
    if (out.length > maxLen) return null;
  }
  return out.toString();
}

String? _convertTabularTextAndMath(String input, {required int depth}) {
  if (depth > 16 || input.length > _maxTabularChars) return null;
  final out = StringBuffer();
  final textBuf = StringBuffer();

  bool flushText() {
    if (textBuf.isEmpty) return true;
    final remaining = _maxTabularChars - out.length - 7;
    if (remaining < 0) return false;
    final escaped = _escapeTexText(textBuf.toString(), maxLen: remaining);
    if (escaped == null) return false;
    out.write('\\text{$escaped}');
    textBuf.clear();
    return out.length <= _maxTabularChars;
  }

  var i = 0;
  while (i < input.length) {
    final ch = input[i];
    if (ch == r'$') {
      final isDouble = input.startsWith(r'$$', i);
      final delim = isDouble ? r'$$' : r'$';
      final close = _findMathClose(input, i + delim.length, delim);
      if (close == null || !flushText()) return null;
      final normalized = _normalizeTabularLatex(
        input.substring(i + delim.length, close),
        depth: depth + 1,
      );
      if (normalized == null) return null;
      final math = normalized.trim();
      if (math.isNotEmpty) {
        out.write('{$math}');
        if (out.length > _maxTabularChars) return null;
      }
      i = close + delim.length;
      continue;
    }
    if (ch == r'\') {
      if (input.startsWith(r'\(', i)) {
        final close = _findMathClose(input, i + 2, r'\)');
        if (close == null || !flushText()) return null;
        final normalized = _normalizeTabularLatex(
          input.substring(i + 2, close),
          depth: depth + 1,
        );
        if (normalized == null) return null;
        final math = normalized.trim();
        if (math.isNotEmpty) {
          out.write('{$math}');
          if (out.length > _maxTabularChars) return null;
        }
        i = close + 2;
        continue;
      }
      if (input.startsWith(r'\[', i)) {
        final close = _findMathClose(input, i + 2, r'\]');
        if (close == null || !flushText()) return null;
        final normalized = _normalizeTabularLatex(
          input.substring(i + 2, close),
          depth: depth + 1,
        );
        if (normalized == null) return null;
        final math = normalized.trim();
        if (math.isNotEmpty) {
          out.write('{$math}');
          if (out.length > _maxTabularChars) return null;
        }
        i = close + 2;
        continue;
      }
      if (input.startsWith(r'\verb', i) &&
          (i + 5 >= input.length || !_asciiLetter.hasMatch(input[i + 5]))) {
        final stop = _verbEnd(input, i + 5);
        if (stop == null) return null;
        final hasStar = i + 5 < input.length && input[i + 5] == '*';
        final contentStart = i + 5 + (hasStar ? 2 : 1);
        textBuf.write(input.substring(contentStart, stop - 1));
        if (textBuf.length > _maxTabularChars) return null;
        i = stop;
        continue;
      }
      final token = _controlToken.matchAsPrefix(input, i);
      if (token == null) return null;
      final cmd = token[1]!;
      var next = token.end;
      if (_escapedTextChars.containsKey(cmd)) {
        textBuf.write(_escapedTextChars[cmd]!);
        if (textBuf.length > _maxTabularChars) return null;
        i = next;
        continue;
      }
      if (_textSymbolCommands.containsKey(cmd)) {
        textBuf.write(_textSymbolCommands[cmd]!);
        if (textBuf.length > _maxTabularChars) return null;
        if (next < input.length && input.startsWith('{}', next)) {
          next += 2;
        }
        i = next;
        continue;
      }
      if (_harmlessTextSwitches.contains(cmd)) {
        i = next;
        continue;
      }
      if (_textStyleCommands.contains(cmd)) {
        final arg = _readBraced(input, next);
        if (arg == null) return null;
        final inner = _convertTabularTextAndMath(arg.body, depth: depth + 1);
        if (inner == null || !flushText()) return null;
        out.write(inner);
        if (out.length > _maxTabularChars) return null;
        i = arg.end;
        continue;
      }
      final arity = _dualModeCourseCommands.contains(cmd)
          ? 1
          : _dualModeTwoArgCourseCommands.contains(cmd)
          ? 2
          : _dualModeThreeArgCourseCommands.contains(cmd)
          ? 3
          : 0;
      if (arity > 0) {
        var end = next;
        final opt = _readOptionalBracket(input, end);
        if (opt != null) end = opt.end;
        for (var a = 0; a < arity; a++) {
          final arg = _readBraced(input, end);
          if (arg == null) return null;
          end = arg.end;
        }
        if (!flushText()) return null;
        out.write('{${input.substring(i, end)}}');
        if (out.length > _maxTabularChars) return null;
        i = end;
        continue;
      }
      return null;
    }
    if (ch == '{') {
      final arg = _readBraced(input, i);
      if (arg == null) return null;
      final inner = _convertTabularTextAndMath(arg.body, depth: depth + 1);
      if (inner == null || !flushText()) return null;
      out.write(inner);
      if (out.length > _maxTabularChars) return null;
      i = arg.end;
      continue;
    }
    if (ch == '}' || ch == '_' || ch == '^') return null;
    if (ch == '-' && input.startsWith('---', i)) {
      textBuf.write('—');
      if (textBuf.length > _maxTabularChars) return null;
      i += 3;
      continue;
    }
    if (ch == '-' && input.startsWith('--', i)) {
      textBuf.write('–');
      if (textBuf.length > _maxTabularChars) return null;
      i += 2;
      continue;
    }
    if (ch == '~') {
      textBuf.write(' ');
      if (textBuf.length > _maxTabularChars) return null;
      i++;
      continue;
    }
    textBuf.write(ch);
    if (textBuf.length > _maxTabularChars) return null;
    i++;
  }
  if (!flushText()) return null;
  return out.toString();
}

int? _findMathClose(String input, int start, String delim) {
  var i = start;
  while (i < input.length) {
    if (input[i] == r'\') {
      if (delim.startsWith(r'\') && input.startsWith(delim, i)) return i;
      i += i + 1 < input.length ? 2 : 1;
      continue;
    }
    if (!delim.startsWith(r'\') && input.startsWith(delim, i)) {
      if (delim == r'$' &&
          (i + 1 < input.length && input[i + 1] == r'$')) {
        i += 2;
        continue;
      }
      return i;
    }
    i++;
  }
  return null;
}
