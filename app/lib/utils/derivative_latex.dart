import 'verb_literal.dart';

// Bounded CTAN derivative and commath macro aliases.
// Semantics follow derivative.pdf and commath.pdf; unsupported key-value
// options and malformed invocations stay intact verbatim.
const _maxSource = 32768;
const _maxGroup = 4096;
const _maxDepth = 16;
const _maxListItems = 16;

final _commandPattern = RegExp(r'\\([A-Za-z]+|[^A-Za-z])', dotAll: true);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _digitsOnly = RegExp(r'^\d+$');
final _validIntOrder = RegExp(r'^[1-9]\d?$');
final _invalidDecimal = RegExp(r'(?:^\.|\d\.|\.\d)');
final _beginOrEnd = RegExp(r'\\(?:begin|end)(?![A-Za-z])');
final _simpleVar = RegExp(
  r'^(?:[A-Za-z0-9Α-Ωα-ωϑϕϖϱϵϰ]|\\[A-Za-z]+)(?:_(?:[A-Za-z0-9]|\{[^{}]+\}))?$',
);
final _operandStart = RegExp(r'[(\\[A-Za-z0-9Α-Ωα-ωϑϕϖϱϵϰ]');
final _hasDerivativeCommand = RegExp(
  r'\\(?:odv|fdv|mdv|adv|gdv|jdv|odif|pdif|fdif|mdif|adif|gdif|'
  r'od|tod|dod|pd|tpd|dpd|md|tmd|dmd|dif|Dif|Del|'
  r'del|cbr|sbr|rbr|envert|enVert|eval|sVert|'
  r'intoo|intcc|intoc|intco)(?![A-Za-z])',
);

const _physicsCommands = {
  'dv',
  'pdv',
  'abs',
  'norm',
  'braket',
  'expval',
  'ketbra',
  'mel',
  'matrixel',
  'comm',
  'acomm',
  'va',
  'vb',
  'vu',
};

const _literalCommands = {
  ...latexTextBoxCommands,
  'fbox',
  'operatorname',
  'ce',
};

const _derivativeDiffs = {
  'odv': r'\mathrm{d}',
  'fdv': r'\delta',
  'mdv': r'\mathrm{D}',
  'adv': r'\Delta',
  'gdv': r'\nabla',
};

const _differentialMacros = {
  'odif': r'\mathrm{d}',
  'pdif': r'\partial',
  'fdif': r'\delta',
  'mdif': r'\mathrm{D}',
  'adif': r'\Delta',
  'gdif': r'\nabla',
};

const _commathDerivatives = {
  'od': (r'\frac', r'\mathrm{d}'),
  'tod': (r'\tfrac', r'\mathrm{d}'),
  'dod': (r'\dfrac', r'\mathrm{d}'),
  'pd': (r'\frac', r'\partial'),
  'tpd': (r'\tfrac', r'\partial'),
  'dpd': (r'\dfrac', r'\partial'),
};

const _commathMixed = {
  'md': r'\frac',
  'tmd': r'\tfrac',
  'dmd': r'\dfrac',
};

const _commathDiffs = {
  'dif': r'\mathrm{d}',
  'Dif': r'\mathrm{D}',
  'Del': r'\Delta',
};

const _pairedDelims = {
  'del': ('(', ')'),
  'rbr': ('(', ')'),
  'sbr': ('[', ']'),
  'cbr': (r'\{', r'\}'),
  'envert': ('|', '|'),
  'enVert': (r'\Vert', r'\Vert'),
  'intoo': ('(', ')'),
  'intcc': ('[', ']'),
  'intoc': ('(', ']'),
  'intco': ('[', ')'),
};

const _allCommands = {
  'odv',
  'fdv',
  'mdv',
  'adv',
  'gdv',
  'jdv',
  'odif',
  'pdif',
  'fdif',
  'mdif',
  'adif',
  'gdif',
  'od',
  'tod',
  'dod',
  'pd',
  'tpd',
  'dpd',
  'md',
  'tmd',
  'dmd',
  'dif',
  'Dif',
  'Del',
  'del',
  'cbr',
  'sbr',
  'rbr',
  'envert',
  'enVert',
  'eval',
  'sVert',
  'intoo',
  'intcc',
  'intoc',
  'intco',
};

const _noSpaceCommands = {
  'quad',
  'qquad',
  'thinspace',
  'medspace',
  'thickspace',
  'enspace',
  'cdot',
  'times',
  'wedge',
  'otimes',
  'oplus',
  'pm',
  'mp',
  'div',
  'circ',
  'left',
  'bigl',
  'Bigl',
  'biggl',
  'Biggl',
  'langle',
  'lvert',
  'lVert',
  'lfloor',
  'lceil',
  'int',
  'iint',
  'iiint',
  'iiiint',
  'idotsint',
  'oint',
  'oiint',
  'oiiint',
  'ointclockwise',
  'ointctrclockwise',
  'varointclockwise',
  'varointctrclockwise',
  'limits',
  'nolimits',
};

const _openerSizingCommands = {
  'left',
  'middle',
  'big',
  'Big',
  'bigg',
  'Bigg',
  'bigl',
  'Bigl',
  'biggl',
  'Biggl',
};

const _neutralSizingCommands = {'big', 'Big', 'bigg', 'Bigg'};

const _closingTokens = {
  'right',
  'end',
  'middle',
  'bigr',
  'Bigr',
  'biggr',
  'Biggr',
  'rangle',
  'rvert',
  'rVert',
  'rfloor',
  'rceil',
};

const _closingDelimChars = {')', ']', '}', '|'};
const _closingDelimCommands = {
  '|',
  'rvert',
  'rVert',
  'rangle',
  'rfloor',
  'rceil',
};

const _sizePrefixes = {
  '1': (r'\bigl', r'\bigr'),
  '2': (r'\Bigl', r'\Bigr'),
  '3': (r'\biggl', r'\biggr'),
  '4': (r'\Biggl', r'\Biggr'),
};

const _barSizes = {
  '0': r'\rvert',
  '1': r'\big|',
  '2': r'\Big|',
  '3': r'\bigg|',
  '4': r'\Bigg|',
};

bool hasDerivativeLatexCommand(String source) =>
    _hasDerivativeCommand.hasMatch(source);

/// Returns true iff a `physics_latex` macro appears outside `\verb`/`\verb*`
/// and literal text command arguments.
bool hasActivePhysicsLatexCommand(String source) {
  var scan = 0;
  while (scan < source.length) {
    final slash = source.indexOf(r'\', scan);
    if (slash == -1) break;
    final match = _commandPattern.matchAsPrefix(source, slash);
    if (match == null) break;
    scan = match.end;
    final name = match[1]!;
    if (name == 'verb') {
      final stop = _verbEnd(source, scan);
      if (stop == null) return false;
      scan = stop;
      continue;
    }
    if (_literalCommands.contains(name)) {
      final litStart = _skipSpace(source, scan);
      if (litStart < source.length && source[litStart] == '{') {
        final group = _groupAt(source, scan);
        if (group == null) return false;
        scan = group.end;
      }
      continue;
    }
    if (_physicsCommands.contains(name)) return true;
  }
  return false;
}

int _skipSpace(String source, int offset) {
  while (offset < source.length && source[offset].trim().isEmpty) {
    offset++;
  }
  return offset;
}

int _skipHorizontalSpace(String source, int offset) {
  while (offset < source.length &&
      (source[offset] == ' ' || source[offset] == '\t')) {
    offset++;
  }
  return offset;
}

bool _startsWithScriptAt(String source, int offset) {
  final next = _skipHorizontalSpace(source, offset);
  return next < source.length && (source[next] == '_' || source[next] == '^');
}

String _emptyGroupBeforeLetter(String source, int offset) =>
    offset < source.length && _asciiLetter.hasMatch(source[offset]) ? '{}' : '';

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

({String body, int end})? _groupAt(String source, int offset) {
  final start = _skipSpace(source, offset);
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var cursor = start + 1; cursor < source.length; cursor++) {
    if (cursor - start > _maxGroup) return null;
    final ch = source[cursor];
    if (ch == r'\') {
      if (cursor + 1 >= source.length) return null;
      cursor++;
    } else if (ch == '{') {
      if (++depth > _maxDepth) return null;
    } else if (ch == '}' && --depth == 0) {
      return (body: source.substring(start + 1, cursor), end: cursor + 1);
    }
  }
  return null;
}

({String body, int end})? _bracketAt(String source, int offset) {
  final start = _skipSpace(source, offset);
  if (start >= source.length || source[start] != '[') return null;
  var braceDepth = 0;
  var bracketDepth = 1;
  for (var cursor = start + 1; cursor < source.length; cursor++) {
    if (cursor - start > _maxGroup) return null;
    final ch = source[cursor];
    if (ch == r'\') {
      if (cursor + 1 >= source.length) return null;
      cursor++;
    } else if (ch == '{') {
      if (++braceDepth > _maxDepth) return null;
    } else if (ch == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
    } else if (ch == '[' && braceDepth == 0) {
      if (++bracketDepth > _maxDepth) return null;
    } else if (ch == ']' && braceDepth == 0 && --bracketDepth == 0) {
      return (body: source.substring(start + 1, cursor), end: cursor + 1);
    }
  }
  return null;
}

bool _isWrappedBalancedBraces(String text) {
  if (text.length < 2 || text[0] != '{' || text[text.length - 1] != '}') {
    return false;
  }
  var depth = 0;
  for (var i = 0; i < text.length; i++) {
    final ch = text[i];
    if (ch == r'\') {
      if (i + 1 >= text.length) return false;
      i++;
    } else if (ch == '{') {
      depth++;
    } else if (ch == '}') {
      depth--;
      if (depth == 0 && i < text.length - 1) return false;
    }
  }
  return depth == 0;
}

bool _hasBalancedBraces(String text) {
  var depth = 0;
  for (var i = 0; i < text.length; i++) {
    final ch = text[i];
    if (ch == r'\') {
      if (i + 1 >= text.length) return false;
      i++;
    } else if (ch == '{') {
      if (++depth > _maxDepth) return false;
    } else if (ch == '}') {
      if (--depth < 0) return false;
    }
  }
  return depth == 0;
}

List<String>? _splitTopLevelComma(String source) {
  final parts = <String>[];
  var start = 0;
  var brace = 0;
  var bracket = 0;
  var paren = 0;
  for (var i = 0; i < source.length; i++) {
    final ch = source[i];
    if (ch == r'\') {
      if (i + 1 >= source.length) return null;
      i++;
    } else if (ch == '{') {
      if (++brace > _maxDepth) return null;
    } else if (ch == '}') {
      if (--brace < 0) return null;
    } else if (ch == '[') {
      bracket++;
    } else if (ch == ']' && bracket > 0) {
      bracket--;
    } else if (ch == '(') {
      paren++;
    } else if (ch == ')' && paren > 0) {
      paren--;
    } else if (ch == ',' && brace == 0 && bracket == 0 && paren == 0) {
      final piece = source.substring(start, i).trim();
      if (piece.isEmpty) return null;
      parts.add(piece);
      if (parts.length > _maxListItems) return null;
      start = i + 1;
    }
  }
  if (brace != 0) return null;
  final tail = source.substring(start).trim();
  if (tail.isEmpty) return null;
  parts.add(tail);
  return parts.length <= _maxListItems ? parts : null;
}

String? _normalizeOrderItem(
  String raw,
  int depth,
  bool Function(String name)? isOverridden,
) {
  var item = raw.trim();
  if (item.isEmpty || item.length > 32) return null;
  while (_isWrappedBalancedBraces(item)) {
    item = item.substring(1, item.length - 1).trim();
  }
  if (item.isEmpty ||
      item.length > 32 ||
      item.startsWith('-') ||
      item.startsWith('+') ||
      _invalidDecimal.hasMatch(item) ||
      item.contains('=') ||
      item.contains(';') ||
      _beginOrEnd.hasMatch(item) ||
      !_hasBalancedBraces(item) ||
      _splitTopLevelComma(item)?.length != 1) {
    return null;
  }
  if (_digitsOnly.hasMatch(item)) {
    return _validIntOrder.hasMatch(item) ? item : null;
  }
  return _normalizeFragment(item, depth + 1, isOverridden: isOverridden);
}

List<String>? _parseOrderList(
  String rawBracket,
  int depth,
  bool Function(String name)? isOverridden,
) {
  var content = rawBracket.trim();
  if (content.isEmpty) return null;
  final eqIndex = content.indexOf('=');
  if (eqIndex != -1) {
    final key = content.substring(0, eqIndex).trim();
    if (key != 'order') return null;
    content = content.substring(eqIndex + 1).trim();
    if (content.isEmpty) return null;
    if (_isWrappedBalancedBraces(content)) {
      content = content.substring(1, content.length - 1).trim();
    } else if (_splitTopLevelComma(content)?.length != 1) {
      return null;
    }
  }
  final pieces = _splitTopLevelComma(content);
  if (pieces == null) return null;
  final orders = <String>[];
  for (final piece in pieces) {
    final normalized = _normalizeOrderItem(piece, depth, isOverridden);
    if (normalized == null) return null;
    orders.add(normalized);
  }
  return orders;
}

String _sumOrders(List<String> orders) {
  var intSum = 0;
  final symbolic = <String>[];
  for (final order in orders) {
    final parsed = int.tryParse(order);
    if (parsed != null) {
      intSum += parsed;
    } else {
      symbolic.add(order);
    }
  }
  if (symbolic.isEmpty) return '$intSum';
  if (intSum == 0) return symbolic.join('+');
  return '${symbolic.join('+')}+$intSum';
}

String _formatVarWithPower(String diff, String variable, String order) {
  if (order.isEmpty || order == '1') {
    return '$diff{$variable}';
  }
  if (_simpleVar.hasMatch(variable)) {
    final sep = (diff.endsWith('}') || variable.startsWith(r'\')) ? '' : '{}';
    return '$diff$sep$variable^{$order}';
  }
  return '$diff{$variable}^{$order}';
}

String? _formatDifferentialWithPower(
  String diff,
  String variable,
  String order,
) {
  if (variable.startsWith('^') || variable.startsWith('_')) return null;
  if (order.isEmpty || order == '1') {
    return '$diff{$variable}';
  }
  return '$diff^{$order}$variable';
}

bool _isEscapedAt(String source, int index) {
  var slashes = 0;
  for (var i = index - 1; i >= 0 && source[i] == r'\'; i--) {
    slashes++;
  }
  return slashes.isOdd;
}

String? _controlWordEndingAt(String source, int endInclusive) {
  var start = endInclusive;
  while (start > 0 && _asciiLetter.hasMatch(source[start - 1])) {
    start--;
  }
  if (start == 0 || source[start - 1] != r'\') return null;
  if (!_isEscapedAt(source, start)) return null;
  return source.substring(start, endInclusive + 1);
}

bool _precededByOpenerCommand(String source, int delimStart) {
  final i = _skipHorizontalSpaceBack(source, delimStart - 1);
  if (i < 0 || !_asciiLetter.hasMatch(source[i])) return false;
  final word = _controlWordEndingAt(source, i);
  return word != null && _openerSizingCommands.contains(word);
}

int _skipHorizontalSpaceBack(String source, int index) {
  while (index >= 0 && (source[index] == ' ' || source[index] == '\t')) {
    index--;
  }
  return index;
}

bool _needsLeadingThinSpace(String source, int start) {
  final i = _skipHorizontalSpaceBack(source, start - 1);
  if (i < 0) return false;
  final ch = source[i];
  if (ch == '\n' || ch == '\r') return false;
  if (ch == r'\' && _isEscapedAt(source, i)) return false;
  if (ch == '.' && _precededByOpenerCommand(source, i)) return false;
  if ('([{|,;:=+-*/<>&~^_'.contains(ch)) return false;
  if (source.codeUnitAt(i) > 0x2E7F) return false;
  if (i > 0 && _isEscapedAt(source, i) && ',;:! '.contains(ch)) return false;
  if (_asciiLetter.hasMatch(ch)) {
    final word = _controlWordEndingAt(source, i);
    if (word != null) {
      if (_noSpaceCommands.contains(word)) return false;
      final wordStart = i - word.length;
      if (_precededByOpenerCommand(source, wordStart)) return false;
    }
  } else if (i > 0 && _isEscapedAt(source, i)) {
    if (_precededByOpenerCommand(source, i - 1)) return false;
  }
  return true;
}

bool _hasTrailingBrace(String source, int offset) {
  final tail = _skipSpace(source, offset);
  return tail < source.length && source[tail] == '{';
}

({String text, int end})? _expandDerivative(
  String source,
  int scan,
  String diff,
  int depth,
  bool Function(String name)? isOverridden,
) {
  var cursor = scan;
  final starred = cursor < source.length && source[cursor] == '*';
  if (starred) cursor++;

  var explicitOrders = const <String>[];
  final afterStar = _skipSpace(source, cursor);
  if (afterStar < source.length && source[afterStar] == '[') {
    final bracket = _bracketAt(source, afterStar);
    if (bracket == null) return null;
    final parsed = _parseOrderList(bracket.body, depth, isOverridden);
    if (parsed == null) return null;
    explicitOrders = parsed;
    cursor = bracket.end;
  }

  final funcGroup = _groupAt(source, cursor);
  if (funcGroup == null) return null;
  final varsGroup = _groupAt(source, funcGroup.end);
  if (varsGroup == null || _hasTrailingBrace(source, varsGroup.end)) {
    return null;
  }

  final rawVars = _splitTopLevelComma(varsGroup.body);
  if (rawVars == null || explicitOrders.length > rawVars.length) return null;
  final vars = <String>[];
  for (final rawVar in rawVars) {
    final normalized = _normalizeFragment(
      rawVar,
      depth + 1,
      isOverridden: isOverridden,
    );
    if (normalized == null || normalized.trim().isEmpty) return null;
    vars.add(normalized.trim());
  }

  final orders = <String>[
    ...explicitOrders,
    for (var i = explicitOrders.length; i < vars.length; i++) '1',
  ];
  final totalOrder = _sumOrders(orders);
  final totalPow = totalOrder == '1' ? '' : '^{$totalOrder}';

  final funcNorm = _normalizeFragment(
    funcGroup.body,
    depth + 1,
    isOverridden: isOverridden,
  );
  if (funcNorm == null) return null;
  final func = funcNorm.trim();

  final denom = [
    for (var i = 0; i < vars.length; i++)
      _formatVarWithPower(diff, vars[i], orders[i]),
  ].join(r'\,');

  if (func.isEmpty) {
    return (text: '\\frac{$diff$totalPow}{$denom}', end: varsGroup.end);
  }
  if (starred) {
    return (text: '\\frac{$diff$totalPow}{$denom}{$func}', end: varsGroup.end);
  }
  return (text: '\\frac{$diff$totalPow{$func}}{$denom}', end: varsGroup.end);
}

({String text, int end})? _expandJacobian(
  String source,
  int scan,
  int depth,
  bool Function(String name)? isOverridden,
) {
  var cursor = scan;
  final starred = cursor < source.length && source[cursor] == '*';
  if (starred) cursor++;
  final afterStar = _skipSpace(source, cursor);
  if (afterStar < source.length && source[afterStar] == '[') return null;

  final funcsGroup = _groupAt(source, cursor);
  if (funcsGroup == null) return null;
  final varsGroup = _groupAt(source, funcsGroup.end);
  if (varsGroup == null || _hasTrailingBrace(source, varsGroup.end)) {
    return null;
  }

  final rawVars = _splitTopLevelComma(varsGroup.body);
  if (rawVars == null) return null;
  final vars = <String>[];
  for (final rawVar in rawVars) {
    final normalized = _normalizeFragment(
      rawVar,
      depth + 1,
      isOverridden: isOverridden,
    );
    if (normalized == null || normalized.trim().isEmpty) return null;
    vars.add(normalized.trim());
  }
  final varsText = vars.join(', ');

  if (funcsGroup.body.trim().isEmpty) {
    return (
      text: '\\frac{\\partial}{\\partial\\left($varsText\\right)}',
      end: varsGroup.end,
    );
  }

  final rawFuncs = _splitTopLevelComma(funcsGroup.body);
  if (rawFuncs == null) return null;
  final funcs = <String>[];
  for (final rawFunc in rawFuncs) {
    final normalized = _normalizeFragment(
      rawFunc,
      depth + 1,
      isOverridden: isOverridden,
    );
    if (normalized == null || normalized.trim().isEmpty) return null;
    funcs.add(normalized.trim());
  }
  final funcsText = funcs.join(', ');

  if (starred) {
    return (
      text:
          '\\frac{\\partial}{\\partial\\left($varsText\\right)}'
          '\\left($funcsText\\right)',
      end: varsGroup.end,
    );
  }
  return (
    text:
        '\\frac{\\partial\\left($funcsText\\right)}'
        '{\\partial\\left($varsText\\right)}',
    end: varsGroup.end,
  );
}

({String text, int end})? _expandDifferential(
  String source,
  int start,
  int scan,
  String diff,
  int depth,
  bool Function(String name)? isOverridden,
) {
  var cursor = scan;
  if (cursor < source.length && source[cursor] == '*') cursor++;

  var explicitOrders = const <String>[];
  final afterStar = _skipSpace(source, cursor);
  if (afterStar < source.length && source[afterStar] == '[') {
    final bracket = _bracketAt(source, afterStar);
    if (bracket == null) return null;
    final parsed = _parseOrderList(bracket.body, depth, isOverridden);
    if (parsed == null) return null;
    explicitOrders = parsed;
    cursor = bracket.end;
  }

  final varsGroup = _groupAt(source, cursor);
  if (varsGroup == null) return null;
  final rawVars = _splitTopLevelComma(varsGroup.body);
  if (rawVars == null || explicitOrders.length > rawVars.length) return null;
  final vars = <String>[];
  for (final rawVar in rawVars) {
    final normalized = _normalizeFragment(
      rawVar,
      depth + 1,
      isOverridden: isOverridden,
    );
    if (normalized == null || normalized.trim().isEmpty) return null;
    vars.add(normalized.trim());
  }

  final orders = <String>[
    ...explicitOrders,
    for (var i = explicitOrders.length; i < vars.length; i++) '1',
  ];
  final lead = _needsLeadingThinSpace(source, start) ? r'\,' : '';
  final pieces = <String>[];
  for (var i = 0; i < vars.length; i++) {
    final formatted = _formatDifferentialWithPower(diff, vars[i], orders[i]);
    if (formatted == null) return null;
    pieces.add(formatted);
  }
  return (text: '$lead${pieces.join(r'\,')}', end: varsGroup.end);
}

({String text, int end})? _expandCommathDerivative(
  String source,
  int scan,
  String fracCmd,
  String diff,
  int depth,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && source[scan] == '*') return null;
  var cursor = scan;
  var order = '';
  final next = _skipSpace(source, cursor);
  if (next < source.length && source[next] == '[') {
    final bracket = _bracketAt(source, next);
    if (bracket == null || bracket.body.contains('=')) return null;
    final parts = _splitTopLevelComma(bracket.body);
    if (parts == null || parts.length != 1) return null;
    final normalized = _normalizeOrderItem(parts.single, depth, isOverridden);
    if (normalized == null) return null;
    order = normalized;
    cursor = bracket.end;
  }

  final funcGroup = _groupAt(source, cursor);
  if (funcGroup == null) return null;
  final varGroup = _groupAt(source, funcGroup.end);
  if (varGroup == null || _hasTrailingBrace(source, varGroup.end)) {
    return null;
  }
  final varParts = _splitTopLevelComma(varGroup.body);
  if (varParts == null || varParts.length != 1) return null;

  final funcNorm = _normalizeFragment(
    funcGroup.body,
    depth + 1,
    isOverridden: isOverridden,
  );
  final varNorm = _normalizeFragment(
    varParts.single,
    depth + 1,
    isOverridden: isOverridden,
  );
  if (funcNorm == null || varNorm == null || varNorm.trim().isEmpty) {
    return null;
  }
  final func = funcNorm.trim();
  final variable = varNorm.trim();
  final totalPow = order.isEmpty || order == '1' ? '' : '^{$order}';
  final numFunc = func.isEmpty ? '' : '{$func}';
  final denom = _formatVarWithPower(diff, variable, order);
  return (text: '$fracCmd{$diff$totalPow$numFunc}{$denom}', end: varGroup.end);
}

({String text, int end})? _expandCommathMixed(
  String source,
  int scan,
  String fracCmd,
  int depth,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && source[scan] == '*') return null;
  final afterCmd = _skipSpace(source, scan);
  if (afterCmd < source.length && source[afterCmd] == '[') return null;

  final groups = <({String body, int end})>[];
  var cursor = scan;
  for (var i = 0; i < 6; i++) {
    final g = _groupAt(source, cursor);
    if (g == null) return null;
    groups.add(g);
    cursor = g.end;
  }
  if (_hasTrailingBrace(source, cursor)) return null;

  final funcNorm = _normalizeFragment(
    groups[0].body,
    depth + 1,
    isOverridden: isOverridden,
  );
  if (funcNorm == null) return null;
  final totalOrder = _normalizeOrderItem(groups[1].body, depth, isOverridden);
  if (totalOrder == null) return null;

  final x1Parts = _splitTopLevelComma(groups[2].body);
  final x2Parts = _splitTopLevelComma(groups[4].body);
  if (x1Parts == null ||
      x1Parts.length != 1 ||
      x2Parts == null ||
      x2Parts.length != 1) {
    return null;
  }
  final x1 = _normalizeFragment(
    x1Parts.single,
    depth + 1,
    isOverridden: isOverridden,
  )?.trim();
  final x2 = _normalizeFragment(
    x2Parts.single,
    depth + 1,
    isOverridden: isOverridden,
  )?.trim();
  if (x1 == null || x1.isEmpty || x2 == null || x2.isEmpty) return null;

  String? normalizeSubOrder(String raw) {
    final trimmed = raw.trim();
    if (trimmed.isEmpty) return '1';
    return _normalizeOrderItem(trimmed, depth, isOverridden);
  }

  final n1 = normalizeSubOrder(groups[3].body);
  final n2 = normalizeSubOrder(groups[5].body);
  if (n1 == null || n2 == null) return null;

  final totalPow = totalOrder == '1' ? '' : '^{$totalOrder}';
  final func = funcNorm.trim();
  final numFunc = func.isEmpty ? '' : '{$func}';
  final d1 = _formatVarWithPower(r'\partial', x1, n1);
  final d2 = _formatVarWithPower(r'\partial', x2, n2);
  return (
    text: '$fracCmd{\\partial$totalPow$numFunc}{$d1\\,$d2}',
    end: cursor,
  );
}

({String text, int end})? _expandCommathDiff(
  String source,
  int start,
  int scan,
  String diff,
  int depth,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && (source[scan] == '*' || source[scan] == '[')) {
    return null;
  }
  var cursor = scan;
  var power = '';
  final beforeCaret = _skipHorizontalSpace(source, cursor);
  if (beforeCaret < source.length && source[beforeCaret] == '^') {
    cursor = beforeCaret + 1;
    String? rawPower;
    if (cursor < source.length && source[cursor] == '{') {
      final powerGroup = _groupAt(source, cursor);
      if (powerGroup == null) return null;
      rawPower = powerGroup.body;
      cursor = powerGroup.end;
    } else {
      final token = _commandPattern.matchAsPrefix(source, cursor);
      if (token != null) {
        rawPower = token[0];
        cursor = token.end;
      } else if (cursor < source.length &&
          RegExp(r'[A-Za-z0-9]').matchAsPrefix(source, cursor) != null) {
        rawPower = source[cursor];
        cursor++;
      } else {
        return null;
      }
    }
    final normalizedPower = _normalizeOrderItem(rawPower!, depth, isOverridden);
    if (normalizedPower == null) return null;
    power = normalizedPower;
  }

  final lead = _needsLeadingThinSpace(source, start) ? r'\,' : '';
  final next = _skipHorizontalSpace(source, cursor);
  if (next >= source.length) return null;

  if (source[next] == '{') {
    final group = _groupAt(source, next);
    if (group == null || group.body.trim().isEmpty) return null;
    final bodyNorm = _normalizeFragment(
      group.body,
      depth + 1,
      isOverridden: isOverridden,
    );
    if (bodyNorm == null || bodyNorm.trim().isEmpty) return null;
    final formatted = _formatDifferentialWithPower(
      diff,
      bodyNorm.trim(),
      power,
    );
    if (formatted == null) return null;
    return (text: '$lead$formatted', end: group.end);
  }

  if (_operandStart.matchAsPrefix(source, next) == null) return null;
  if (source[next] == r'\') {
    final cmd = _commandPattern.matchAsPrefix(source, next);
    if (cmd == null) return null;
    final cmdName = cmd[1]!;
    if (_closingTokens.contains(cmdName)) return null;
    if (_neutralSizingCommands.contains(cmdName)) {
      final afterSizing = _skipHorizontalSpace(source, cmd.end);
      if (afterSizing < source.length) {
        if (_closingDelimChars.contains(source[afterSizing])) return null;
        if (source[afterSizing] == r'\') {
          final delimCmd = _commandPattern.matchAsPrefix(source, afterSizing);
          if (delimCmd != null &&
              _closingDelimCommands.contains(delimCmd[1]!)) {
            return null;
          }
        }
      }
    }
  }
  final diffText = power.isEmpty
      ? (diff == r'\Delta' ? r'\Delta{}' : diff)
      : '$diff^{$power}';
  return (text: '$lead$diffText', end: next);
}

({String size, int end})? _readSizeOption(
  String source,
  int scan, {
  required bool allowAuto,
}) {
  if (scan < source.length && source[scan] == '*') return null;
  final next = _skipSpace(source, scan);
  if (next >= source.length || source[next] != '[') {
    return (size: allowAuto ? '-1' : '0', end: scan);
  }
  final bracket = _bracketAt(source, next);
  if (bracket == null) return null;
  final value = bracket.body.trim();
  const validWithAuto = {'-1', '0', '1', '2', '3', '4'};
  const validWithoutAuto = {'0', '1', '2', '3', '4'};
  final allowed = allowAuto ? validWithAuto : validWithoutAuto;
  if (!allowed.contains(value)) return null;
  return (size: value, end: bracket.end);
}

({String text, int end})? _expandPairedDelim(
  String source,
  int scan,
  String open,
  String close,
  int depth,
  bool Function(String name)? isOverridden,
) {
  final option = _readSizeOption(source, scan, allowAuto: true);
  if (option == null) return null;
  final group = _groupAt(source, option.end);
  if (group == null || group.body.trim().isEmpty) return null;
  final bodyNorm = _normalizeFragment(
    group.body,
    depth + 1,
    isOverridden: isOverridden,
  );
  if (bodyNorm == null || bodyNorm.trim().isEmpty) return null;
  final body = bodyNorm.trim();
  if (open == r'\Vert') {
    final trail = _emptyGroupBeforeLetter(source, group.end);
    return switch (option.size) {
      '-1' => (
        text: '\\left\\Vert{$body}\\right\\Vert$trail',
        end: group.end,
      ),
      '0' => (text: '\\Vert{}$body\\Vert$trail', end: group.end),
      _ => (
        text:
            '${_sizePrefixes[option.size]!.$1}\\|$body'
            '${_sizePrefixes[option.size]!.$2}'
            '${_startsWithScriptAt(source, group.end) ? r'\Vert' : r'\|'}',
        end: group.end,
      ),
    };
  }
  return switch (option.size) {
    '-1' => (text: '\\left$open$body\\right$close', end: group.end),
    '0' => (text: '$open$body$close', end: group.end),
    _ => (
      text:
          '${_sizePrefixes[option.size]!.$1}$open$body'
          '${_sizePrefixes[option.size]!.$2}$close',
      end: group.end,
    ),
  };
}

({String text, int end})? _expandEval(
  String source,
  int scan,
  int depth,
  bool Function(String name)? isOverridden,
) {
  final option = _readSizeOption(source, scan, allowAuto: true);
  if (option == null) return null;
  final group = _groupAt(source, option.end);
  if (group == null || group.body.trim().isEmpty) return null;
  final bodyNorm = _normalizeFragment(
    group.body,
    depth + 1,
    isOverridden: isOverridden,
  );
  if (bodyNorm == null || bodyNorm.trim().isEmpty) return null;
  final body = bodyNorm.trim();
  final bar = option.size == '-1' ? r'\Big|' : _barSizes[option.size]!;
  final trail = bar == r'\rvert' ? _emptyGroupBeforeLetter(source, group.end) : '';
  return (text: '$body$bar$trail', end: group.end);
}

({String text, int end})? _expandSVert(String source, int scan) {
  final option = _readSizeOption(source, scan, allowAuto: false);
  if (option == null) return null;
  final bar = _barSizes[option.size]!;
  final trail = bar == r'\rvert' ? _emptyGroupBeforeLetter(source, option.end) : '';
  return (text: '$bar$trail', end: option.end);
}

String? _normalizeFragment(
  String source,
  int depth, {
  bool Function(String name)? isOverridden,
}) {
  if (depth > _maxDepth) return null;
  final result = StringBuffer();
  var cursor = 0;
  var scan = 0;
  while (scan < source.length) {
    final slash = source.indexOf(r'\', scan);
    if (slash == -1) break;
    final match = _commandPattern.matchAsPrefix(source, slash);
    if (match == null) break;
    scan = match.end;
    final name = match[1]!;
    if (name == 'verb') {
      final stop = _verbEnd(source, scan);
      if (stop == null) return null;
      scan = stop;
      continue;
    }
    if (_literalCommands.contains(name)) {
      final litStart = _skipSpace(source, scan);
      if (litStart < source.length && source[litStart] == '{') {
        final group = _groupAt(source, scan);
        if (group == null) return null;
        scan = group.end;
      }
      continue;
    }
    if (!_allCommands.contains(name)) continue;
    if (isOverridden?.call(name) == true) continue;

    final ({String text, int end})? expanded;
    if (_derivativeDiffs.containsKey(name)) {
      expanded = _expandDerivative(
        source,
        scan,
        _derivativeDiffs[name]!,
        depth,
        isOverridden,
      );
    } else if (name == 'jdv') {
      expanded = _expandJacobian(source, scan, depth, isOverridden);
    } else if (_differentialMacros.containsKey(name)) {
      expanded = _expandDifferential(
        source,
        match.start,
        scan,
        _differentialMacros[name]!,
        depth,
        isOverridden,
      );
    } else if (_commathDerivatives.containsKey(name)) {
      final pair = _commathDerivatives[name]!;
      expanded = _expandCommathDerivative(
        source,
        scan,
        pair.$1,
        pair.$2,
        depth,
        isOverridden,
      );
    } else if (_commathMixed.containsKey(name)) {
      expanded = _expandCommathMixed(
        source,
        scan,
        _commathMixed[name]!,
        depth,
        isOverridden,
      );
    } else if (_commathDiffs.containsKey(name)) {
      expanded = _expandCommathDiff(
        source,
        match.start,
        scan,
        _commathDiffs[name]!,
        depth,
        isOverridden,
      );
    } else if (_pairedDelims.containsKey(name)) {
      final pair = _pairedDelims[name]!;
      expanded = _expandPairedDelim(
        source,
        scan,
        pair.$1,
        pair.$2,
        depth,
        isOverridden,
      );
    } else if (name == 'eval') {
      expanded = _expandEval(source, scan, depth, isOverridden);
    } else if (name == 'sVert') {
      expanded = _expandSVert(source, scan);
    } else {
      continue;
    }

    if (expanded == null) return null;
    result.write(source.substring(cursor, match.start));
    result.write(expanded.text);
    cursor = expanded.end;
    scan = expanded.end;
  }
  if (cursor == 0) return source;
  result.write(source.substring(cursor));
  return result.toString();
}

String? tryNormalizeDerivativeLatex(
  String source, {
  bool Function(String name)? isOverridden,
}) {
  if (source.length > _maxSource) return null;
  if (!hasDerivativeLatexCommand(source)) return source;
  return _normalizeFragment(source, 0, isOverridden: isOverridden);
}

String normalizeDerivativeLatex(String source) =>
    tryNormalizeDerivativeLatex(source) ?? source;
