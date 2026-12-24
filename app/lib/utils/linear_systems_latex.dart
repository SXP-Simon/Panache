import 'latex_ast.dart' show groupDivisionOperand;
import 'math_segments.dart' show withinMathBudget;

final _linearSystemsCommand = RegExp(
  r'\\(?:systeme|sysdelim|syssep|sysautonum|syssubstitute|'
  r'spalign(?:mat|augmatn|augmat|det|vec|sys|array|delims))(?![A-Za-z])',
);
final _commandPattern = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _whitespace = RegExp(r'\s');
final _delimToken = RegExp(r'\\[A-Za-z]+|\\.|[^\s]');
final _relOpPattern = RegExp(
  r'(?:\\(?:leq?|geq?|neq?|equiv|approx|sim)(?![A-Za-z])|[=<>])',
);
final _varTokenExact = RegExp(r'^([A-Za-z])(?:_(?:\{([^{}]+)\}|([A-Za-z0-9])))?$');
final _varTokenScan = RegExp(r'([A-Za-z])(?:_(?:\{([^{}]+)\}|([A-Za-z0-9])))?');
final _trailingVar = RegExp(r'([A-Za-z](?:_(?:\{[^{}]+\}|[A-Za-z0-9]))?)$');
final _autoNumStars = RegExp(r'\*{1,3}');
final _colSpecAllowed = RegExp(r'^[lcr|:]+$');
final _colSpecAdjacentRule = RegExp(r'[|:][|:]');
final _colSpecCols = RegExp(r'[lcr]');
final _colSpecRule = RegExp(r'[|:]');
final _precedingLeftDelim = RegExp(
  r'(\\*left)\s*(?:\\(?:Vert|lVert|lvert|lbrace|lbrack|lparen|\{|\||\[)|\(|\[|\|)\s*$',
);
final _validAlign = {'', 'l', 'c', 'r'};
final _validValign = {'', 't', 'c', 'b'};

const _maxGridSize = 32;
const _maxOutputLength = 16000;

const _literalCommands = {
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
  'ce',
  'url',
};

const _declarationCommands = {
  'spaligndelims',
  'sysdelim',
  'syssep',
  'sysautonum',
  'syssubstitute',
};

const _renderCommands = {
  'systeme',
  'spalignmat',
  'spalignaugmat',
  'spalignaugmatn',
  'spaligndet',
  'spalignvec',
  'spalignsys',
  'spalignarray',
};

const _functionWords = {
  'sin',
  'cos',
  'tan',
  'cot',
  'sec',
  'csc',
  'arcsin',
  'arccos',
  'arctan',
  'sinh',
  'cosh',
  'tanh',
  'coth',
  'exp',
  'ln',
  'log',
  'lg',
  'det',
  'dim',
  'ker',
  'arg',
  'deg',
  'gcd',
  'max',
  'min',
  'sup',
  'inf',
  'lim',
  'limsup',
  'liminf',
  'operatorname',
};

const _transparentSpaceCommands = {
  ',',
  ';',
  ':',
  ' ',
  '!',
  'quad',
  'qquad',
  'limits',
  'nolimits',
};

const _symmetricPairs = {
  ('(', ')'),
  ('[', ']'),
  (r'\{', r'\}'),
  ('|', '|'),
  (r'\Vert', r'\Vert'),
  ('.', '.'),
};

/// Tracks document-level state declarations for CTAN `systeme` and `spalign`.
class LinearSystemsState {
  String spalignLeft = '(';
  String spalignRight = ')';
  String sysLeft = r'\{';
  String sysRight = '.';
  String sysSep = ',';
  String sysAutoNum = '';
  List<(String, String)> sysSubstitutions = const [];

  LinearSystemsState clone() => LinearSystemsState()
    ..spalignLeft = spalignLeft
    ..spalignRight = spalignRight
    ..sysLeft = sysLeft
    ..sysRight = sysRight
    ..sysSep = sysSep
    ..sysAutoNum = sysAutoNum
    ..sysSubstitutions = List.of(sysSubstitutions);

  void restoreFrom(LinearSystemsState snapshot) {
    spalignLeft = snapshot.spalignLeft;
    spalignRight = snapshot.spalignRight;
    sysLeft = snapshot.sysLeft;
    sysRight = snapshot.sysRight;
    sysSep = snapshot.sysSep;
    sysAutoNum = snapshot.sysAutoNum;
    sysSubstitutions = List.of(snapshot.sysSubstitutions);
  }
}

bool hasLinearSystemsCommand(String source) =>
    _linearSystemsCommand.hasMatch(source);

bool _isAsciiLetter(String ch) => ch.length == 1 && _asciiLetter.hasMatch(ch);

int? _verbEnd(String source, int end) {
  var i = end;
  if (i < source.length && source[i] == '*') i++;
  if (i >= source.length) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (i == end && _asciiLetter.hasMatch(delim)) return null;
  final nextLf = source.indexOf('\n', i + 1);
  final nextCr = source.indexOf('\r', i + 1);
  final lineEnd = nextLf != -1 && nextCr != -1
      ? (nextLf < nextCr ? nextLf : nextCr)
      : (nextLf != -1 ? nextLf : nextCr);
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

int _skipWs(String source, int i) {
  while (i < source.length && _whitespace.hasMatch(source[i])) {
    i++;
  }
  return i;
}

int _skipHorizWs(String source, int i) {
  while (i < source.length && (source[i] == ' ' || source[i] == '\t')) {
    i++;
  }
  return i;
}

int _commentEnd(String source, int start) {
  var i = start;
  while (i < source.length && source[i] != '\n' && source[i] != '\r') {
    i++;
  }
  return i;
}

({String body, int end})? _readBraced(String source, int start) {
  final i = _skipWs(source, start);
  if (i >= source.length || source[i] != '{') return null;
  var depth = 1;
  var j = i + 1;
  while (j < source.length) {
    final c = source[j];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, j);
      if (cmd != null && cmd[1] == 'verb') {
        j = _verbEnd(source, cmd.end) ?? cmd.end;
        continue;
      }
      j = cmd?.end ?? (j + 2);
      continue;
    }
    if (c == '{') {
      depth++;
    } else if (c == '}') {
      if (--depth == 0) {
        return (body: source.substring(i + 1, j), end: j + 1);
      }
    }
    j++;
  }
  return null;
}

({String body, int end})? _readOptionalBracket(String source, int start) {
  final i = _skipWs(source, start);
  if (i >= source.length || source[i] != '[') return null;
  var braceDepth = 0;
  var bracketDepth = 1;
  var j = i + 1;
  while (j < source.length) {
    final c = source[j];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, j);
      if (cmd != null && cmd[1] == 'verb') {
        j = _verbEnd(source, cmd.end) ?? cmd.end;
        continue;
      }
      j = cmd?.end ?? (j + 2);
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth > 0) braceDepth--;
    } else if (braceDepth == 0) {
      if (c == '[') {
        bracketDepth++;
      } else if (c == ']') {
        if (--bracketDepth == 0) {
          return (body: source.substring(i + 1, j), end: j + 1);
        }
      }
    }
    j++;
  }
  return null;
}

({String token, int end})? _readDelimiterArg(String source, int start) {
  final i = _skipWs(source, start);
  if (i >= source.length) return null;
  if (source[i] == '{') {
    final braced = _readBraced(source, i);
    if (braced == null) return null;
    final token = braced.body.trim();
    return token.isEmpty ? null : (token: token, end: braced.end);
  }
  final match = _delimToken.matchAsPrefix(source, i);
  if (match == null) return null;
  return (token: match[0]!, end: match.end);
}

String? _canonicalDelimiter(String raw) => switch (raw) {
  '(' || r'\lparen' => '(',
  ')' || r'\rparen' => ')',
  '[' || r'\lbrack' => '[',
  ']' || r'\rbrack' => ']',
  r'\{' || r'\lbrace' => r'\{',
  r'\}' || r'\rbrace' => r'\}',
  '|' || r'\vert' || r'\lvert' || r'\rvert' => '|',
  r'\|' || r'\Vert' || r'\lVert' || r'\rVert' => r'\Vert',
  '.' => '.',
  _ => null,
};

/// Strips unescaped TeX comments while keeping `\verb` spans intact.
/// When [dropNewline] is true, consumes the line ending after `%` per TeX rules.
String _stripTexComments(String source, {bool dropNewline = false}) {
  if (!source.contains('%')) return source;
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final c = source[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end) ?? cmd.end;
        out.write(source.substring(i, stop));
        i = stop;
        continue;
      }
      final stop = cmd?.end ?? (i + 2).clamp(0, source.length);
      out.write(source.substring(i, stop));
      i = stop;
      continue;
    }
    if (c == '%') {
      i = _commentEnd(source, i);
      if (dropNewline) {
        if (i < source.length && source[i] == '\r') i++;
        if (i < source.length && source[i] == '\n') i++;
      }
      continue;
    }
    out.write(c);
    i++;
  }
  return out.toString();
}

/// Strictly O(N) newline/whitespace collapser without backtracking regexes.
String _collapseNewlines(String s) {
  final out = StringBuffer();
  var i = 0;
  var pendingWsStart = -1;
  var pendingHasNewline = false;
  var wroteContent = false;

  while (i < s.length) {
    final c = s[i];
    if (_whitespace.hasMatch(c)) {
      if (pendingWsStart < 0) {
        pendingWsStart = i;
        pendingHasNewline = false;
      }
      if (c == '\n' || c == '\r') pendingHasNewline = true;
      i++;
      continue;
    }
    if (pendingWsStart >= 0) {
      if (wroteContent) {
        out.write(pendingHasNewline ? ' ' : s.substring(pendingWsStart, i));
      }
      pendingWsStart = -1;
      pendingHasNewline = false;
    }
    out.write(c);
    wroteContent = true;
    i++;
  }
  return out.toString();
}

bool _hasUnsafeCellBreak(String text) {
  var braceDepth = 0;
  var i = 0;
  while (i < text.length) {
    final c = text[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(text, i);
      if (cmd != null && cmd[1] == 'verb') {
        i = _verbEnd(text, cmd.end) ?? cmd.end;
        continue;
      }
      if (i + 1 < text.length && text[i + 1] == r'\') {
        if (braceDepth == 0) return true;
        i += 2;
        continue;
      }
      i = cmd?.end ?? (i + 2);
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth > 0) braceDepth--;
    } else if (braceDepth == 0 && c == '&') {
      return true;
    }
    i++;
  }
  return false;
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

bool _hasPrecedingLeftDelim(String recentTail) {
  final m = _precedingLeftDelim.firstMatch(recentTail);
  if (m == null) return false;
  final token = m[1]!;
  final bsCount = token.length - 4; // characters before 'left'
  return bsCount.isOdd;
}

String _appendTail(String recentTail, String text) {
  if (text.length >= 32) return text.substring(text.length - 32);
  final combined = '$recentTail$text';
  return combined.length > 32
      ? combined.substring(combined.length - 32)
      : combined;
}

int? _applyDeclaration(
  String source,
  String name,
  int end,
  LinearSystemsState state,
) {
  switch (name) {
    case 'spaligndelims':
    case 'sysdelim':
      final leftArg = _readDelimiterArg(source, end);
      if (leftArg == null) return null;
      final rightArg = _readDelimiterArg(source, leftArg.end);
      if (rightArg == null) return null;
      final left = _canonicalDelimiter(leftArg.token);
      final right = _canonicalDelimiter(rightArg.token);
      if (left == null || right == null) return null;
      final pair = (left, right);
      final valid =
          _symmetricPairs.contains(pair) ||
          (name == 'sysdelim' && pair == (r'\{', '.'));
      if (!valid) return null;
      if (name == 'spaligndelims') {
        state.spalignLeft = left;
        state.spalignRight = right;
      } else {
        state.sysLeft = left;
        state.sysRight = right;
      }
      return rightArg.end;
    case 'syssep':
      final i = _skipWs(source, end);
      if (i >= source.length) return null;
      final String sep;
      final int stop;
      if (source[i] == '{') {
        final braced = _readBraced(source, i);
        if (braced == null) return null;
        sep = _stripTexComments(braced.body, dropNewline: true).trim();
        stop = braced.end;
      } else if (source.startsWith(r'\\', i)) {
        sep = r'\\';
        stop = i + 2;
      } else {
        final match = _delimToken.matchAsPrefix(source, i);
        if (match == null) return null;
        sep = match[0]!;
        stop = match.end;
      }
      if (sep.isEmpty || sep.contains('\n') || sep.contains('\r')) return null;
      state.sysSep = sep;
      return stop;
    case 'sysautonum':
      final braced = _readBraced(source, end);
      if (braced == null) return null;
      final autoNum = _collapseNewlines(
        _stripTexComments(braced.body, dropNewline: true),
      );
      if (autoNum.length > 512) return null;
      state.sysAutoNum = autoNum;
      return braced.end;
    case 'syssubstitute':
      final braced = _readBraced(source, end);
      if (braced == null) return null;
      final cleaned = _stripTexComments(braced.body, dropNewline: true);
      final pairs = <(String, String)>[];
      var j = _skipWs(cleaned, 0);
      while (j < cleaned.length) {
        final from = _readBraced(cleaned, j);
        if (from == null || from.body.isEmpty) return null;
        final to = _readBraced(cleaned, from.end);
        if (to == null) return null;
        pairs.add((from.body, to.body));
        j = _skipWs(cleaned, to.end);
      }
      state.sysSubstitutions = pairs;
      return braced.end;
    default:
      return null;
  }
}

bool _sepMatchesAt(String body, int i, String sep) {
  if (!body.startsWith(sep, i)) return false;
  if (_endsWithControlWord(sep)) {
    final after = i + sep.length;
    if (after < body.length && _isAsciiLetter(body[after])) return false;
  }
  return true;
}

List<String>? _splitAtTopLevelSep(String body, String sep) {
  if (sep.isEmpty) return null;
  final parts = <String>[];
  var braceDepth = 0;
  var start = 0;
  var i = 0;
  while (i < body.length) {
    final c = body[i];
    if (braceDepth == 0 && _sepMatchesAt(body, i, sep)) {
      parts.add(body.substring(start, i));
      i += sep.length;
      start = i;
      continue;
    }
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(body, i);
      if (cmd != null && cmd[1] == 'verb') {
        i = _verbEnd(body, cmd.end) ?? cmd.end;
        continue;
      }
      i = cmd?.end ?? (i + 2);
      continue;
    }
    if (c == '{') {
      braceDepth++;
      i++;
      continue;
    }
    if (c == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
      i++;
      continue;
    }
    i++;
  }
  if (braceDepth != 0) return null;
  parts.add(body.substring(start));
  return parts;
}

({String eq, String? annot}) _splitAnnotation(String raw) {
  var braceDepth = 0;
  var i = 0;
  while (i < raw.length) {
    final c = raw[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(raw, i);
      if (cmd != null && cmd[1] == 'verb') {
        i = _verbEnd(raw, cmd.end) ?? cmd.end;
        continue;
      }
      i = cmd?.end ?? (i + 2);
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth > 0) braceDepth--;
    } else if (braceDepth == 0 && c == '@') {
      return (
        eq: raw.substring(0, i).trim(),
        annot: raw.substring(i + 1).trim(),
      );
    }
    i++;
  }
  return (eq: raw.trim(), annot: null);
}

String _toRoman(int n, {required bool upper}) {
  const table = [
    (1000, 'M'),
    (900, 'CM'),
    (500, 'D'),
    (400, 'CD'),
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
  var rem = n;
  final out = StringBuffer();
  for (final (value, symbol) in table) {
    while (rem >= value) {
      out.write(symbol);
      rem -= value;
    }
  }
  final result = out.toString();
  return upper ? result : result.toLowerCase();
}

String _formatAutoNum(String template, int index) => template.replaceAllMapped(
  _autoNumStars,
  (m) => switch (m[0]!.length) {
    3 => _toRoman(index, upper: true),
    2 => _toRoman(index, upper: false),
    _ => '$index',
  },
);

/// Single-pass simultaneous substitution protecting `\verb`, literal text,
/// and TeX control words while guarding against exponential blowup.
String? _applySubstitutions(String eq, List<(String, String)> subs) {
  if (subs.isEmpty) return eq;
  final table = <String, String>{};
  for (final (from, to) in subs) {
    table[from] = to;
  }
  final keys = table.keys.toList()..sort((a, b) => b.length.compareTo(a.length));
  final commandKeys = keys.where((k) => k.startsWith(r'\')).toList();
  final plainKeys = keys.where((k) => !k.startsWith(r'\')).toList();
  final out = StringBuffer();
  var i = 0;

  void writeReplacement(String to, int nextIndex) {
    out.write(to);
    if (_endsWithControlWord(to) &&
        nextIndex < eq.length &&
        _isAsciiLetter(eq[nextIndex])) {
      out.write(' ');
    }
  }

  while (i < eq.length) {
    if (out.length > _maxOutputLength) return null;
    final c = eq[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(eq, i);
      if (cmd == null) {
        out.write(c);
        i++;
        continue;
      }
      final name = cmd[1]!;
      if (name == 'verb') {
        final stop = _verbEnd(eq, cmd.end) ?? cmd.end;
        out.write(eq.substring(i, stop));
        i = stop;
        continue;
      }
      if (_literalCommands.contains(name)) {
        final arg = _readBraced(eq, cmd.end);
        final stop = arg?.end ?? cmd.end;
        out.write(eq.substring(i, stop));
        i = stop;
        continue;
      }
      var matched = false;
      for (final key in commandKeys) {
        if (_sepMatchesAt(eq, i, key)) {
          writeReplacement(table[key]!, i + key.length);
          i += key.length;
          matched = true;
          break;
        }
      }
      if (!matched) {
        out.write(cmd[0]!);
        i = cmd.end;
      }
      continue;
    }
    var matched = false;
    for (final key in plainKeys) {
      if (!eq.startsWith(key, i)) continue;
      final after = i + key.length;
      if (key.length == 1 &&
          _isAsciiLetter(key) &&
          after < eq.length &&
          eq[after] == '_') {
        continue;
      }
      writeReplacement(table[key]!, after);
      i = after;
      matched = true;
      break;
    }
    if (!matched) {
      out.write(c);
      i++;
    }
  }
  return out.length > _maxOutputLength ? null : out.toString();
}

typedef _VarKey = (String base, String? sub);

_VarKey? _parseVarKey(String token) {
  final m = _varTokenExact.matchAsPrefix(token);
  if (m == null) return null;
  final base = m[1]!;
  final sub = m[2] ?? m[3];
  return (base, sub);
}

int _compareVarKey(_VarKey a, _VarKey b) {
  final baseCmp = a.$1.compareTo(b.$1);
  if (baseCmp != 0) return baseCmp;
  final sa = a.$2;
  final sb = b.$2;
  if (sa == null && sb == null) return 0;
  if (sa == null) return -1;
  if (sb == null) return 1;
  final na = int.tryParse(sa);
  final nb = int.tryParse(sb);
  if (na != null && nb != null) return na.compareTo(nb);
  if (na != null) return -1;
  if (nb != null) return 1;
  return sa.compareTo(sb);
}

List<_VarKey>? _parseExplicitSort(String spec) {
  final keys = <_VarKey>[];
  final seen = <_VarKey>{};
  var i = 0;
  while (i < spec.length) {
    final c = spec[i];
    if (_whitespace.hasMatch(c) || c == ',') {
      i++;
      continue;
    }
    final m = _varTokenScan.matchAsPrefix(spec, i);
    if (m == null) return null;
    final key = (m[1]!, m[2] ?? m[3]);
    if (!seen.add(key)) return null;
    keys.add(key);
    i = m.end;
  }
  return keys.isEmpty ? null : keys;
}

({String lhs, String rel, String rhs})? _splitFirstRel(String eq) {
  var braceDepth = 0;
  var parenDepth = 0;
  var bracketDepth = 0;
  var i = 0;
  while (i < eq.length) {
    final c = eq[i];
    if (c == r'\') {
      final rel = _relOpPattern.matchAsPrefix(eq, i);
      if (braceDepth == 0 && parenDepth == 0 && bracketDepth == 0 && rel != null) {
        return (
          lhs: eq.substring(0, i).trim(),
          rel: rel[0]!,
          rhs: eq.substring(rel.end).trim(),
        );
      }
      final cmd = _commandPattern.matchAsPrefix(eq, i);
      if (cmd != null && cmd[1] == 'verb') {
        i = _verbEnd(eq, cmd.end) ?? cmd.end;
        continue;
      }
      i = cmd?.end ?? (i + 2);
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth > 0) braceDepth--;
    } else if (braceDepth == 0) {
      if (c == '(') {
        parenDepth++;
      } else if (c == ')') {
        if (parenDepth > 0) parenDepth--;
      } else if (c == '[') {
        bracketDepth++;
      } else if (c == ']') {
        if (bracketDepth > 0) bracketDepth--;
      } else if (parenDepth == 0 && bracketDepth == 0) {
        final rel = _relOpPattern.matchAsPrefix(eq, i);
        if (rel != null) {
          return (
            lhs: eq.substring(0, i).trim(),
            rel: rel[0]!,
            rhs: eq.substring(rel.end).trim(),
          );
        }
      }
    }
    i++;
  }
  return null;
}

List<({String sign, String body})>? _splitAdditiveTerms(String lhs) {
  if (lhs.isEmpty) return null;
  final terms = <({String sign, String body})>[];
  var braceDepth = 0;
  var parenDepth = 0;
  var bracketDepth = 0;
  var sign = '+';
  var start = 0;
  var i = _skipWs(lhs, 0);
  if (i < lhs.length && (lhs[i] == '+' || lhs[i] == '-')) {
    sign = lhs[i];
    start = i + 1;
    i = _skipWs(lhs, start);
  }
  var prevNonSpace = '';
  while (i < lhs.length) {
    final c = lhs[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(lhs, i);
      if (cmd != null && cmd[1] == 'verb') {
        i = _verbEnd(lhs, cmd.end) ?? cmd.end;
      } else {
        i = cmd?.end ?? (i + 2);
      }
      prevNonSpace = r'\';
      continue;
    }
    if (c == '{') {
      braceDepth++;
      prevNonSpace = c;
      i++;
      continue;
    }
    if (c == '}') {
      if (braceDepth > 0) braceDepth--;
      prevNonSpace = c;
      i++;
      continue;
    }
    if (braceDepth == 0) {
      if (c == '(') {
        parenDepth++;
      } else if (c == ')') {
        if (parenDepth > 0) parenDepth--;
      } else if (c == '[') {
        bracketDepth++;
      } else if (c == ']') {
        if (bracketDepth > 0) bracketDepth--;
      } else if (parenDepth == 0 &&
          bracketDepth == 0 &&
          (c == '+' || c == '-') &&
          prevNonSpace != '^' &&
          prevNonSpace != '_') {
        final body = lhs.substring(start, i).trim();
        if (body.isEmpty) return null;
        terms.add((sign: sign, body: body));
        sign = c;
        start = i + 1;
        prevNonSpace = c;
        i++;
        continue;
      }
    }
    if (!_whitespace.hasMatch(c)) prevNonSpace = c;
    i++;
  }
  final tail = lhs.substring(start).trim();
  if (tail.isEmpty) return null;
  terms.add((sign: sign, body: tail));
  return terms;
}

int _skipScriptAtom(String s, int start) {
  final i = _skipWs(s, start);
  if (i >= s.length) return i;
  if (s[i] == '{') {
    return _readBraced(s, i)?.end ?? (i + 1);
  }
  final cmd = _commandPattern.matchAsPrefix(s, i);
  return cmd?.end ?? (i + 1);
}

/// Strictly O(N) check whether [prefix] ends in a function call such as
/// `\sin`, `\sin^2`, `\log_2`, `\sin\,`, or `\operatorname*{sgn}`.
bool _prefixEndsInFunctionOrScript(String prefix) {
  final trimmed = prefix.trimRight();
  if (trimmed.isEmpty) return false;
  final last = trimmed[trimmed.length - 1];
  if (last == '^' || last == '_' || last == r'\') return true;
  var lastWasFunc = false;
  var i = 0;
  while (i < trimmed.length) {
    final c = trimmed[i];
    if (_whitespace.hasMatch(c)) {
      i++;
      continue;
    }
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(trimmed, i);
      if (cmd == null) {
        lastWasFunc = false;
        i++;
        continue;
      }
      final name = cmd[1]!;
      if (_transparentSpaceCommands.contains(name)) {
        i = cmd.end;
        continue;
      }
      if (name == 'verb') {
        lastWasFunc = false;
        i = _verbEnd(trimmed, cmd.end) ?? cmd.end;
        continue;
      }
      if (name == 'operatorname') {
        var next = _skipWs(trimmed, cmd.end);
        if (next < trimmed.length && trimmed[next] == '*') next++;
        final arg = _readBraced(trimmed, next);
        lastWasFunc = arg != null;
        i = arg?.end ?? cmd.end;
        continue;
      }
      lastWasFunc = _functionWords.contains(name);
      i = cmd.end;
      continue;
    }
    if (c == '^' || c == '_') {
      i = _skipScriptAtom(trimmed, i + 1);
      continue;
    }
    if (c == '{') {
      final arg = _readBraced(trimmed, i);
      lastWasFunc = false;
      i = arg?.end ?? (i + 1);
      continue;
    }
    lastWasFunc = false;
    i++;
  }
  return lastWasFunc;
}

_VarKey? _trailingTermVar(String termBody) {
  final m = _trailingVar.firstMatch(termBody);
  if (m == null) return null;
  final prefix = termBody.substring(0, m.start);
  if (_prefixEndsInFunctionOrScript(prefix)) return null;
  // Avoid treating trailing letter inside a TeX control word as a variable.
  var bs = 0;
  for (var j = m.start - 1; j >= 0 && _asciiLetter.hasMatch(termBody[j]); j--) {
    var k = j;
    while (k > 0 && termBody[k - 1] == r'\') {
      bs++;
      k--;
    }
    if (bs.isOdd) return null;
    bs = 0;
    if (k == 0 || !_asciiLetter.hasMatch(termBody[k - 1])) break;
  }
  return _parseVarKey(m[1]!);
}

bool _containsTargetVar(String prefix, Set<_VarKey> targetKeys) {
  var i = 0;
  while (i < prefix.length) {
    final c = prefix[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(prefix, i);
      if (cmd == null) {
        i++;
        continue;
      }
      final name = cmd[1]!;
      if (_literalCommands.contains(name)) {
        final arg = _readBraced(prefix, cmd.end);
        i = arg?.end ?? cmd.end;
        continue;
      }
      if (name == 'verb') {
        i = _verbEnd(prefix, cmd.end) ?? cmd.end;
        continue;
      }
      i = cmd.end;
      continue;
    }
    final m = _varTokenScan.matchAsPrefix(prefix, i);
    if (m != null) {
      final key = (m[1]!, m[2] ?? m[3]);
      if (targetKeys.contains(key)) return true;
      i = m.end;
      continue;
    }
    i++;
  }
  return false;
}

bool _hasUnescapedLatinLetter(String text) {
  var i = 0;
  while (i < text.length) {
    final c = text[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(text, i);
      if (cmd == null) {
        i++;
        continue;
      }
      final name = cmd[1]!;
      if (_literalCommands.contains(name)) {
        final arg = _readBraced(text, cmd.end);
        i = arg?.end ?? cmd.end;
        continue;
      }
      if (name == 'verb') {
        i = _verbEnd(text, cmd.end) ?? cmd.end;
        continue;
      }
      i = cmd.end;
      continue;
    }
    if (_asciiLetter.hasMatch(c)) return true;
    i++;
  }
  return false;
}

String _reorderLinearEquation(
  String eq,
  List<_VarKey> order,
  Set<_VarKey> targetSet, {
  required bool hasExplicitSort,
}) {
  final split = _splitFirstRel(eq);
  if (split == null || split.lhs.isEmpty || split.rhs.isEmpty) return eq;
  final terms = _splitAdditiveTerms(split.lhs);
  if (terms == null || terms.isEmpty) return eq;

  final byVar = <_VarKey, ({String sign, String body})>{};
  final constants = <({String sign, String body})>[];

  for (final term in terms) {
    final v = _trailingTermVar(term.body);
    if (v != null && targetSet.contains(v)) {
      final varMatch = _trailingVar.firstMatch(term.body)!;
      final prefix = term.body.substring(0, varMatch.start);
      if (_containsTargetVar(prefix, targetSet) || byVar.containsKey(v)) {
        return eq;
      }
      byVar[v] = term;
    } else if (_containsTargetVar(term.body, targetSet) ||
        term.body.contains('^') ||
        _commandPattern
            .allMatches(term.body)
            .any((m) => _functionWords.contains(m[1])) ||
        (!hasExplicitSort && _hasUnescapedLatinLetter(term.body))) {
      return eq;
    } else {
      constants.add(term);
    }
  }

  final ordered = <({String sign, String body})>[
    for (final v in order) ?byVar[v],
    ...constants,
  ];
  if (ordered.isEmpty) return eq;

  final buf = StringBuffer();
  for (var i = 0; i < ordered.length; i++) {
    final term = ordered[i];
    if (i == 0) {
      if (term.sign == '-') buf.write('-');
      buf.write(term.body);
    } else {
      buf.write(' ${term.sign} ${term.body}');
    }
  }
  buf.write(' ${split.rel} ${split.rhs}');
  return buf.toString();
}

String _wrapMatrix(String left, String right, String rowsTex) =>
    switch ((left, right)) {
      ('(', ')') => '\\begin{pmatrix}$rowsTex\\end{pmatrix}',
      ('[', ']') => '\\begin{bmatrix}$rowsTex\\end{bmatrix}',
      (r'\{', r'\}') => '\\begin{Bmatrix}$rowsTex\\end{Bmatrix}',
      ('|', '|') => '\\begin{vmatrix}$rowsTex\\end{vmatrix}',
      (r'\Vert', r'\Vert') =>
        '\\left\\Vert\\begin{matrix}$rowsTex\\end{matrix}\\right\\Vert',
      ('.', '.') => '\\begin{matrix}$rowsTex\\end{matrix}',
      (r'\{', '.') => '\\begin{cases}$rowsTex\\end{cases}',
      _ => throw ArgumentError('Unsupported delimiter pair: ($left, $right)'),
    };

({String tex, int end})? _expandSysteme(
  String source,
  int end,
  LinearSystemsState state,
) {
  final args = _parseSystemeArgs(source, end);
  if (args == null) return null;
  final stripped = _stripTexComments(args.body, dropNewline: true);
  final rawParts = _splitAtTopLevelSep(stripped, state.sysSep);
  if (rawParts == null) return null;
  final trimmed = rawParts.map((p) => p.trim()).toList();
  if (trimmed.length > 1 && trimmed.last.isEmpty) {
    trimmed.removeLast();
  }
  if (trimmed.isEmpty ||
      trimmed.length > _maxGridSize ||
      trimmed.any((p) => p.isEmpty)) {
    return null;
  }

  final entries = <({String eq, String? annot})>[];
  for (var i = 0; i < trimmed.length; i++) {
    final split = _splitAnnotation(trimmed[i]);
    final eq = _collapseNewlines(split.eq);
    final rawAnnot = split.annot == null ? null : _collapseNewlines(split.annot!);
    if (eq.isEmpty || _hasUnsafeCellBreak(eq)) return null;
    if (rawAnnot != null && _hasUnsafeCellBreak(rawAnnot)) return null;
    final annot = rawAnnot != null
        ? _formatAutoNum(rawAnnot, i + 1)
        : (state.sysAutoNum.isNotEmpty
              ? _formatAutoNum(state.sysAutoNum, i + 1)
              : null);
    entries.add((eq: eq, annot: annot));
  }

  List<_VarKey>? order;
  if (!args.starred) {
    if (args.sortSpec != null) {
      order = _parseExplicitSort(args.sortSpec!);
      if (order == null) return null;
    } else {
      final discovered = <_VarKey>{};
      for (final entry in entries) {
        final relSplit = _splitFirstRel(entry.eq);
        if (relSplit == null) continue;
        final terms = _splitAdditiveTerms(relSplit.lhs);
        if (terms == null) continue;
        for (final term in terms) {
          final v = _trailingTermVar(term.body);
          if (v != null) discovered.add(v);
        }
      }
      if (discovered.isNotEmpty) {
        order = discovered.toList()..sort(_compareVarKey);
      }
    }
  }

  final targetSet = order?.toSet();
  final hasAnnot = entries.any((e) => e.annot != null && e.annot!.isNotEmpty);
  final rows = <String>[];
  var totalLen = 0;
  for (final entry in entries) {
    String? eq = (!args.starred && order != null && targetSet != null)
        ? _reorderLinearEquation(
            entry.eq,
            order,
            targetSet,
            hasExplicitSort: args.sortSpec != null,
          )
        : entry.eq;
    eq = _applySubstitutions(eq, state.sysSubstitutions);
    if (eq == null || _hasUnsafeCellBreak(eq)) return null;
    final row = hasAnnot ? '$eq & ${entry.annot ?? ''}' : eq;
    totalLen += row.length + 4;
    if (totalLen > _maxOutputLength) return null;
    rows.add(row);
  }

  return (
    tex: _wrapMatrix(state.sysLeft, state.sysRight, rows.join(r' \\ ')),
    end: args.consumed,
  );
}

({String body, bool starred, String? sortSpec, int consumed})?
_parseSystemeArgs(String source, int end) {
  var i = _skipWs(source, end);
  var starred = false;
  String? sortSpec;
  if (i < source.length && source[i] == '*') {
    starred = true;
    i = _skipWs(source, i + 1);
  }
  final opt = _readOptionalBracket(source, i);
  if (opt != null) {
    sortSpec = opt.body;
    i = _skipWs(source, opt.end);
    if (!starred && i < source.length && source[i] == '*') {
      starred = true;
      i = _skipWs(source, i + 1);
    }
  }
  final braced = _readBraced(source, i);
  if (braced == null) return null;
  return (
    body: braced.body,
    starred: starred,
    sortSpec: sortSpec,
    consumed: braced.end,
  );
}

List<List<String>>? _splitSpalignRows(String rawBody) {
  final body = _stripTexComments(rawBody, dropNewline: true);
  final rows = <List<String>>[];
  var currentRow = <String>[];
  final cell = StringBuffer();
  var braceDepth = 0;
  var cmdBracketDepth = 0;
  var expectingCmdBracket = false;
  var cellStarted = false;

  void finishCell() {
    if (!cellStarted) return;
    var value = cell.toString().trim();
    if (value.startsWith('{') && value.endsWith('}')) {
      final inner = _readBraced(value, 0);
      if (inner != null && inner.end == value.length) {
        value = inner.body.trim();
      }
    }
    currentRow.add(value);
    cell.clear();
    cellStarted = false;
  }

  void finishRow() {
    finishCell();
    rows.add(currentRow);
    currentRow = <String>[];
  }

  var i = 0;
  while (i < body.length) {
    final c = body[i];
    if (c == r'\') {
      final cmd = _commandPattern.matchAsPrefix(body, i);
      if (cmd == null) return null;
      if (cmd[1] == 'verb') {
        final stop = _verbEnd(body, cmd.end) ?? cmd.end;
        cell.write(body.substring(i, stop));
        cellStarted = true;
        expectingCmdBracket = false;
        i = stop;
        continue;
      }
      cell.write(cmd[0]);
      cellStarted = true;
      expectingCmdBracket = _asciiLetter.hasMatch(cmd[1]![0]);
      i = cmd.end;
      continue;
    }
    if (c == '{') {
      braceDepth++;
      cell.write(c);
      cellStarted = true;
      expectingCmdBracket = false;
      i++;
      continue;
    }
    if (c == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
      cell.write(c);
      cellStarted = true;
      expectingCmdBracket = false;
      i++;
      continue;
    }
    if (braceDepth == 0) {
      if (c == '[' && (expectingCmdBracket || cmdBracketDepth > 0)) {
        cmdBracketDepth++;
        cell.write(c);
        cellStarted = true;
        expectingCmdBracket = false;
        i++;
        continue;
      }
      if (c == ']' && cmdBracketDepth > 0) {
        cmdBracketDepth--;
        cell.write(c);
        cellStarted = true;
        expectingCmdBracket = false;
        i++;
        continue;
      }
      if (cmdBracketDepth == 0) {
        if (c == ';') {
          finishRow();
          expectingCmdBracket = false;
          i++;
          continue;
        }
        if (_whitespace.hasMatch(c)) {
          finishCell();
          expectingCmdBracket = false;
          i++;
          continue;
        }
      }
    }
    cell.write(c);
    cellStarted = true;
    expectingCmdBracket = false;
    i++;
  }
  if (braceDepth != 0 || cmdBracketDepth != 0) return null;
  finishRow();
  if (rows.length > 1 && rows.last.isEmpty) {
    rows.removeLast();
  }
  if (rows.isEmpty ||
      rows.length > _maxGridSize ||
      rows.any((row) => row.isEmpty)) {
    return null;
  }
  var maxCols = 0;
  for (final row in rows) {
    if (row.length > maxCols) maxCols = row.length;
    for (final value in row) {
      if (_hasUnsafeCellBreak(value)) return null;
    }
  }
  if (maxCols == 0 || maxCols > _maxGridSize) return null;
  return [
    for (final row in rows)
      [...row, for (var k = row.length; k < maxCols; k++) ''],
  ];
}

String _rowsToTex(List<List<String>> rows) =>
    rows.map((row) => row.join(' & ')).join(r' \\ ');

({String tex, int end})? _expandRenderCommand(
  String source,
  String name,
  int end,
  LinearSystemsState state, {
  bool delimitedLeft = false,
}) {
  if (name == 'systeme') {
    return _expandSysteme(source, end, state);
  }
  switch (name) {
    case 'spalignmat':
    case 'spaligndet':
      var i = end;
      final opt = _readOptionalBracket(source, i);
      if (opt != null) {
        if (!_validAlign.contains(opt.body.trim())) return null;
        i = opt.end;
      }
      final body = _readBraced(source, i);
      if (body == null) return null;
      final rows = _splitSpalignRows(body.body);
      if (rows == null) return null;
      final tex = name == 'spaligndet'
          ? _wrapMatrix('|', '|', _rowsToTex(rows))
          : _wrapMatrix(state.spalignLeft, state.spalignRight, _rowsToTex(rows));
      return (tex: tex, end: body.end);
    case 'spalignaugmat':
    case 'spalignaugmatn':
      var i = end;
      var align = 'c';
      final opt = _readOptionalBracket(source, i);
      if (opt != null) {
        final spec = opt.body.trim();
        if (!_validAlign.contains(spec)) return null;
        if (spec.isNotEmpty) align = spec;
        i = opt.end;
      }
      final int rightCols;
      if (name == 'spalignaugmatn') {
        final nArg = _readBraced(source, i);
        if (nArg == null) return null;
        final parsed = int.tryParse(nArg.body.trim());
        if (parsed == null || parsed < 0) return null;
        rightCols = parsed;
        i = nArg.end;
      } else {
        rightCols = 1;
      }
      final body = _readBraced(source, i);
      if (body == null) return null;
      final rows = _splitSpalignRows(body.body);
      if (rows == null) return null;
      final maxCols = rows.first.length;
      if (name == 'spalignaugmat') {
        if (rightCols < 1 || rightCols >= maxCols) return null;
      } else if (rightCols > maxCols) {
        return null;
      }
      if (state.spalignLeft == '.' &&
          state.spalignRight == '.' &&
          rows.length < 2) {
        return null;
      }
      final colSpec = '${align * (maxCols - rightCols)}|${align * rightCols}';
      final arrayTex = '\\begin{array}{$colSpec}${_rowsToTex(rows)}\\end{array}';
      final tex = (state.spalignLeft == '.' && state.spalignRight == '.')
          ? arrayTex
          : '\\left${state.spalignLeft}$arrayTex\\right${state.spalignRight}';
      return (tex: tex, end: body.end);
    case 'spalignvec':
      var i = end;
      final opt = _readOptionalBracket(source, i);
      if (opt != null) {
        if (!_validAlign.contains(opt.body.trim())) return null;
        i = opt.end;
      }
      final body = _readBraced(source, i);
      if (body == null) return null;
      final rows = _splitSpalignRows(body.body);
      if (rows == null || rows.length != 1) return null;
      final vecRows = [for (final item in rows.first) [item]];
      final tex = _wrapMatrix(
        state.spalignLeft,
        state.spalignRight,
        _rowsToTex(vecRows),
      );
      return (tex: tex, end: body.end);
    case 'spalignarray':
      var i = end;
      final opt = _readOptionalBracket(source, i);
      if (opt != null) {
        if (!_validValign.contains(opt.body.trim())) return null;
        i = opt.end;
      }
      final colSpecArg = _readBraced(source, i);
      if (colSpecArg == null) return null;
      final cleanSpec = colSpecArg.body.replaceAll(_whitespace, '');
      if (!_colSpecAllowed.hasMatch(cleanSpec) ||
          _colSpecAdjacentRule.hasMatch(cleanSpec)) {
        return null;
      }
      final declaredCols = _colSpecCols.allMatches(cleanSpec).length;
      final body = _readBraced(source, colSpecArg.end);
      if (body == null) return null;
      final rows = _splitSpalignRows(body.body);
      if (rows == null || rows.first.length != declaredCols) return null;
      if (!delimitedLeft &&
          rows.length < 2 &&
          _colSpecRule.hasMatch(cleanSpec)) {
        return null;
      }
      return (
        tex: '\\begin{array}{$cleanSpec}${_rowsToTex(rows)}\\end{array}',
        end: body.end,
      );
    case 'spalignsys':
      final body = _readBraced(source, end);
      if (body == null) return null;
      final stripped = _stripTexComments(body.body, dropNewline: true);
      final rawEqs = _splitAtTopLevelSep(stripped, ';');
      if (rawEqs == null) return null;
      final eqs = rawEqs.map((e) => _collapseNewlines(e)).toList();
      if (eqs.length > 1 && eqs.last.isEmpty) eqs.removeLast();
      if (eqs.isEmpty ||
          eqs.length > _maxGridSize ||
          eqs.any((e) => e.isEmpty || _hasUnsafeCellBreak(e))) {
        return null;
      }
      return (tex: '\\begin{cases}${eqs.join(r' \\ ')}\\end{cases}', end: body.end);
    default:
      return null;
  }
}

/// Normalizes CTAN `systeme` and `spalign` macros inside a single formula.
String normalizeLinearSystemsLatex(
  String source, {
  LinearSystemsState? state,
}) {
  if (!hasLinearSystemsCommand(source) || !withinMathBudget(source)) {
    return source;
  }
  final active = state ?? LinearSystemsState();
  final out = StringBuffer();
  var cursor = 0;
  var endsWithControl = false;
  var recentTail = '';

  void writeRaw(String text) {
    if (text.isEmpty) return;
    out.write(text);
    endsWithControl = _endsWithControlWord(text);
    recentTail = _appendTail(recentTail, text);
  }

  while (cursor < source.length) {
    final c = source[cursor];
    if (c == '%') {
      final end = _commentEnd(source, cursor);
      writeRaw(source.substring(cursor, end));
      cursor = end;
      continue;
    }
    if (c != r'\') {
      writeRaw(c);
      cursor++;
      continue;
    }
    final cmd = _commandPattern.matchAsPrefix(source, cursor);
    if (cmd == null) {
      writeRaw(c);
      cursor++;
      continue;
    }
    final name = cmd[1]!;
    final end = cmd.end;
    if (name == 'verb') {
      final stop = _verbEnd(source, end);
      writeRaw(source.substring(cursor, stop ?? end));
      cursor = stop ?? end;
      continue;
    }
    if (_literalCommands.contains(name)) {
      final arg = _readBraced(source, end);
      writeRaw(source.substring(cursor, arg?.end ?? end));
      cursor = arg?.end ?? end;
      continue;
    }
    if (_declarationCommands.contains(name)) {
      final next = _applyDeclaration(source, name, end, active);
      if (next != null) {
        if (endsWithControl &&
            next < source.length &&
            _isAsciiLetter(source[next])) {
          out.write(' ');
          endsWithControl = false;
          recentTail = _appendTail(recentTail, ' ');
        }
        cursor = next;
        continue;
      }
      writeRaw(cmd[0]!);
      cursor = end;
      continue;
    }
    if (_renderCommands.contains(name)) {
      final expanded = _expandRenderCommand(
        source,
        name,
        end,
        active,
        delimitedLeft: _hasPrecedingLeftDelim(recentTail),
      );
      if (expanded != null) {
        if (endsWithControl &&
            expanded.tex.isNotEmpty &&
            _isAsciiLetter(expanded.tex[0])) {
          out.write(' ');
        }
        writeRaw(expanded.tex);
        cursor = expanded.end;
        continue;
      }
      writeRaw(cmd[0]!);
      cursor = end;
      continue;
    }
    writeRaw(cmd[0]!);
    cursor = end;
  }
  return out.toString();
}

/// Processes a bare-text segment containing `systeme` or `spalign` commands.
/// Standalone valid declaration lines are consumed without leaving blank lines.
String convertLinearSystemsBareGap(
  String gap, {
  required LinearSystemsState state,
  required int Function(String line, int end) scriptsEnd,
  required String? Function(String formula) renderFormula,
  required String Function(String plain) convertPlainBare,
}) {
  if (!hasLinearSystemsCommand(gap) || !withinMathBudget(gap)) {
    return convertPlainBare(gap);
  }
  final out = StringBuffer();
  var lastOutChar = '';
  var cursor = 0;
  var plainStart = 0;
  var lineHasNonWs = false;
  var braceDepth = 0;
  var leftDepth = 0;
  var failedDeclOnLine = false;

  void writeOut(String text) {
    if (text.isEmpty) return;
    out.write(text);
    lastOutChar = text[text.length - 1];
  }

  void flushPlain(int end) {
    if (end > plainStart) {
      writeOut(convertPlainBare(gap.substring(plainStart, end)));
    }
  }

  void noteLineChar(String ch) {
    if (ch == '\n' || ch == '\r') {
      lineHasNonWs = false;
      failedDeclOnLine = false;
    } else if (ch != ' ' && ch != '\t') {
      lineHasNonWs = true;
    }
  }

  bool isStandaloneDeclarationTail(int declEnd) {
    if (lineHasNonWs) return false;
    final probe = state.clone();
    var pos = _skipHorizWs(gap, declEnd);
    while (pos < gap.length && gap[pos] == r'\') {
      final nextCmd = _commandPattern.matchAsPrefix(gap, pos);
      if (nextCmd == null || !_declarationCommands.contains(nextCmd[1])) {
        return false;
      }
      final nextEnd = _applyDeclaration(gap, nextCmd[1]!, nextCmd.end, probe);
      if (nextEnd == null) return false;
      pos = _skipHorizWs(gap, nextEnd);
    }
    return pos == gap.length || gap[pos] == '\n' || gap[pos] == '\r';
  }

  while (cursor < gap.length) {
    final c = gap[cursor];
    if (c != r'\') {
      if (c == '{') {
        braceDepth++;
      } else if (c == '}' && braceDepth > 0) {
        braceDepth--;
      }
      noteLineChar(c);
      cursor++;
      continue;
    }
    final cmd = _commandPattern.matchAsPrefix(gap, cursor);
    if (cmd == null) {
      noteLineChar(c);
      cursor++;
      continue;
    }
    final name = cmd[1]!;
    final end = cmd.end;
    if (name == 'left') {
      leftDepth++;
      lineHasNonWs = true;
      cursor = end;
      continue;
    }
    if (name == 'right' && leftDepth > 0) {
      leftDepth--;
      lineHasNonWs = true;
      cursor = end;
      continue;
    }
    if (name == 'verb') {
      final stop = _verbEnd(gap, end);
      if (stop != null) {
        flushPlain(cursor);
        writeOut(gap.substring(cursor, stop));
        cursor = stop;
        plainStart = stop;
        lineHasNonWs = true;
      } else {
        lineHasNonWs = true;
        cursor = end;
      }
      continue;
    }
    if (_literalCommands.contains(name)) {
      final arg = _readBraced(gap, end);
      if (arg == null) {
        if (hasLinearSystemsCommand(gap.substring(end))) {
          flushPlain(cursor);
          writeOut(gap.substring(cursor));
          plainStart = gap.length;
          cursor = gap.length;
          break;
        }
        lineHasNonWs = true;
        cursor = end;
        continue;
      }
      final stop = arg.end;
      if (hasLinearSystemsCommand(gap.substring(cursor, stop))) {
        flushPlain(cursor);
        writeOut(gap.substring(cursor, stop));
        plainStart = stop;
      }
      for (var k = cursor; k < stop; k++) {
        noteLineChar(gap[k]);
      }
      cursor = stop;
      continue;
    }
    if (_declarationCommands.contains(name)) {
      if (braceDepth > 0 || leftDepth > 0) {
        lineHasNonWs = true;
        cursor = end;
        continue;
      }
      final next = _applyDeclaration(gap, name, end, state);
      if (next != null) {
        if (isStandaloneDeclarationTail(next)) {
          var lineStart = cursor;
          while (lineStart > plainStart &&
              (gap[lineStart - 1] == ' ' || gap[lineStart - 1] == '\t')) {
            lineStart--;
          }
          flushPlain(lineStart);
          var pos = _skipHorizWs(gap, next);
          while (pos < gap.length && gap[pos] == r'\') {
            final moreCmd = _commandPattern.matchAsPrefix(gap, pos);
            if (moreCmd == null || !_declarationCommands.contains(moreCmd[1])) {
              break;
            }
            final moreEnd = _applyDeclaration(gap, moreCmd[1]!, moreCmd.end, state);
            if (moreEnd == null) break;
            pos = _skipHorizWs(gap, moreEnd);
          }
          if (pos < gap.length && gap[pos] == '\r') pos++;
          if (pos < gap.length && gap[pos] == '\n') pos++;
          cursor = pos;
          plainStart = pos;
          lineHasNonWs = false;
          failedDeclOnLine = false;
          continue;
        }
        flushPlain(cursor);
        var nextPos = next;
        if ((lastOutChar == ' ' || lastOutChar == '\t') &&
            nextPos < gap.length &&
            (gap[nextPos] == ' ' || gap[nextPos] == '\t')) {
          nextPos++;
        }
        cursor = nextPos;
        plainStart = nextPos;
        lineHasNonWs = true;
        continue;
      }
      failedDeclOnLine = true;
      lineHasNonWs = true;
      cursor = end;
      continue;
    }
    if (_renderCommands.contains(name)) {
      if (braceDepth > 0 || leftDepth > 0 || failedDeclOnLine) {
        final rawEnd = _expandRenderCommand(gap, name, end, state)?.end ?? end;
        flushPlain(cursor);
        writeOut(gap.substring(cursor, rawEnd));
        for (var k = cursor; k < rawEnd; k++) {
          noteLineChar(gap[k]);
        }
        cursor = rawEnd;
        plainStart = rawEnd;
        continue;
      }
      final expanded = _expandRenderCommand(gap, name, end, state);
      if (expanded != null) {
        final fullEnd = scriptsEnd(gap, expanded.end);
        final fullTex = expanded.tex + gap.substring(expanded.end, fullEnd);
        final rendered = renderFormula(fullTex);
        if (rendered != null) {
          flushPlain(cursor);
          final value = fullEnd > expanded.end
              ? groupDivisionOperand(gap, cursor, fullEnd, rendered)
              : rendered;
          writeOut(value);
          for (var k = cursor; k < fullEnd; k++) {
            noteLineChar(gap[k]);
          }
          cursor = fullEnd;
          plainStart = fullEnd;
          continue;
        }
        flushPlain(cursor);
        writeOut(gap.substring(cursor, fullEnd));
        for (var k = cursor; k < fullEnd; k++) {
          noteLineChar(gap[k]);
        }
        cursor = fullEnd;
        plainStart = fullEnd;
        continue;
      }
      flushPlain(cursor);
      writeOut(cmd[0]!);
      lineHasNonWs = true;
      cursor = end;
      plainStart = end;
      continue;
    }
    lineHasNonWs = true;
    cursor = end;
  }
  flushPlain(gap.length);
  return out.toString();
}
