import 'tex_package.dart';
import 'tex_package_syntax.dart';

const _maxScan = 4096;
const _maxDepth = 16;

typedef BuiltInOperatorMatch = ({
  String replacement,
  int resumeAt,
  int callEnd,
});

class _OperatorSpec {
  const _OperatorSpec({
    required this.args,
    required this.builtInTemplate,
    required this.head,
    this.allowBrackets = false,
    this.allowEscapedBraces = false,
    this.allowBareOperand = false,
    this.allowLimits = false,
    this.minTupleItems = 1,
    this.requireSubscriptForSingleArg = false,
    this.isDifferential = false,
  });

  final int args;
  final String builtInTemplate;
  final String head;
  final bool allowBrackets;
  final bool allowEscapedBraces;
  final bool allowBareOperand;
  final bool allowLimits;
  final int minTupleItems;
  final bool requireSubscriptForSingleArg;
  final bool isDifferential;
}

const _operatorSpecs = <String, _OperatorSpec>{
  r'\expect': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathbb{E}\left[#1\right]',
    head: r'\mathbb{E}',
    allowBrackets: true,
    allowBareOperand: true,
  ),
  r'\Var': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{Var}\left(#1\right)',
    head: r'\operatorname{Var}',
    allowBrackets: true,
    allowBareOperand: true,
  ),
  r'\Cov': _OperatorSpec(
    args: 2,
    builtInTemplate: r'\mathrm{Cov}\left(#1, #2\right)',
    head: r'\operatorname{Cov}',
    allowBrackets: true,
  ),
  r'\Prob': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathbb{P}\left(#1\right)',
    head: r'\mathbb{P}',
    allowBrackets: true,
    allowEscapedBraces: true,
  ),
  r'\Normal': _OperatorSpec(
    args: 2,
    builtInTemplate: r'\mathcal{N}\left(#1, #2\right)',
    head: r'\mathcal{N}',
    minTupleItems: 2,
  ),
  r'\Uniform': _OperatorSpec(
    args: 2,
    builtInTemplate: r'\mathrm{U}\left(#1, #2\right)',
    head: r'\mathrm{U}',
    allowBrackets: true,
    minTupleItems: 2,
  ),
  r'\Binom': _OperatorSpec(
    args: 2,
    builtInTemplate: r'\mathrm{B}\left(#1, #2\right)',
    head: r'\mathrm{B}',
    minTupleItems: 2,
  ),
  r'\Pois': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{Pois}\left(#1\right)',
    head: r'\operatorname{Pois}',
  ),
  r'\Exp': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{Exp}\left(#1\right)',
    head: r'\operatorname{Exp}',
  ),
  r'\Bern': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{Bern}\left(#1\right)',
    head: r'\operatorname{Bern}',
  ),
  r'\tr': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{tr}\left(#1\right)',
    head: r'\operatorname{tr}',
    allowBrackets: true,
    allowBareOperand: true,
  ),
  r'\rank': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{rank}\left(#1\right)',
    head: r'\operatorname{rank}',
    allowBareOperand: true,
  ),
  r'\diag': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{diag}\left(#1\right)',
    head: r'\operatorname{diag}',
    allowBrackets: true,
  ),
  r'\spanop': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{span}\left\{#1\right\}',
    head: r'\operatorname{span}',
    allowEscapedBraces: true,
  ),
  r'\kerop': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\ker\left(#1\right)',
    head: r'\ker',
    allowBareOperand: true,
    allowLimits: true,
  ),
  r'\imop': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{Im}\left(#1\right)',
    head: r'\operatorname{Im}',
    allowBareOperand: true,
  ),
  r'\proj': _OperatorSpec(
    args: 2,
    builtInTemplate: r'\mathrm{proj}_{#1}#2',
    head: r'\operatorname{proj}',
    allowBareOperand: true,
    requireSubscriptForSingleArg: true,
  ),
  r'\dd': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{d}#1',
    head: r'\mathrm{d}',
    allowBareOperand: true,
    isDifferential: true,
  ),
  r'\Res': _OperatorSpec(
    args: 2,
    builtInTemplate: r'\mathrm{Res}_{#1}\left(#2\right)',
    head: r'\operatorname{Res}',
    allowBrackets: true,
    allowBareOperand: true,
    requireSubscriptForSingleArg: true,
  ),
  r'\powerset': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathcal{P}\left(#1\right)',
    head: r'\mathcal{P}',
  ),
  r'\bigO': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathcal{O}\left(#1\right)',
    head: r'\mathcal{O}',
  ),
  r'\bigOmega': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\Omega\left(#1\right)',
    head: r'\Omega',
  ),
  r'\bigTheta': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\Theta\left(#1\right)',
    head: r'\Theta',
  ),
  r'\sinc': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{sinc}\left(#1\right)',
    head: r'\operatorname{sinc}',
    allowBareOperand: true,
  ),
  r'\rect': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\mathrm{rect}\left(#1\right)',
    head: r'\operatorname{rect}',
  ),
  r'\stepfn': _OperatorSpec(
    args: 1,
    builtInTemplate: r'u\left(#1\right)',
    head: r'u',
  ),
  r'\impfn': _OperatorSpec(
    args: 1,
    builtInTemplate: r'\delta\left(#1\right)',
    head: r'\delta',
  ),
};

final _differentialOrder = RegExp(r'\[([1-9]\d?|[A-Za-z])\]');
final _limitsControl = RegExp(r'\\(?:no)?limits(?![A-Za-z])');
final _controlWord = RegExp(r'\\([A-Za-z]+)(?![A-Za-z])');
final _lbraceCmd = RegExp(r'\\lbrace(?![A-Za-z])');
final _rbraceCmd = RegExp(r'\\rbrace(?![A-Za-z])');
final _leftOpen = RegExp(r'\\left(?![A-Za-z])\s*(\(|\[|\\\{|\\lbrace(?![A-Za-z]))');
final _sizedOpen = RegExp(
  r'\\([bB]igg?)l?(?![A-Za-z])\s*(\(|\[|\\\{|\\lbrace(?![A-Za-z]))',
);
final _sizedClose = <String, RegExp>{
  'big': RegExp(r'\\bigr?(?![A-Za-z])\s*(\\\}|\\rbrace(?![A-Za-z])|\)|\])'),
  'Big': RegExp(r'\\Bigr?(?![A-Za-z])\s*(\\\}|\\rbrace(?![A-Za-z])|\)|\])'),
  'bigg': RegExp(r'\\biggr?(?![A-Za-z])\s*(\\\}|\\rbrace(?![A-Za-z])|\)|\])'),
  'Bigg': RegExp(r'\\Biggr?(?![A-Za-z])\s*(\\\}|\\rbrace(?![A-Za-z])|\)|\])'),
};
final _leftCmd = RegExp(r'\\left(?![A-Za-z])');
final _rightCmd = RegExp(r'\\right(?![A-Za-z])');
final _delimToken = RegExp(
  r'\s*(?:\\\{|\\\}|\\lbrace(?![A-Za-z])|\\rbrace(?![A-Za-z])|\\langle(?![A-Za-z])|\\rangle(?![A-Za-z])|\\lfloor(?![A-Za-z])|\\rfloor(?![A-Za-z])|\\lceil(?![A-Za-z])|\\rceil(?![A-Za-z])|\\lvert(?![A-Za-z])|\\rvert(?![A-Za-z])|\\lVert(?![A-Za-z])|\\rVert(?![A-Za-z])|\\Vert(?![A-Za-z])|\\vert(?![A-Za-z])|\\backslash(?![A-Za-z])|\\\||[()[\]|/.])',
);
final _asciiOperandStart = RegExp(r'[A-Za-z0-9]');
final _space = RegExp(r'\s*');

const _disallowedBareCommands = {
  'left',
  'right',
  'big',
  'Big',
  'bigg',
  'Bigg',
  'bigl',
  'Bigl',
  'biggl',
  'Biggl',
  'bigr',
  'Bigr',
  'biggr',
  'Biggr',
  'bigm',
  'Bigm',
  'biggm',
  'Biggm',
  'middle',
  'end',
  'begin',
  'quad',
  'qquad',
  'enspace',
  'thinspace',
  'medspace',
  'thickspace',
  'limits',
  'nolimits',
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
  'verb',
  'tag',
  'label',
  'hline',
  'hdashline',
};

const _twoArgBareCommands = {
  'frac',
  'dfrac',
  'tfrac',
  'binom',
  'dbinom',
  'tbinom',
  'overset',
  'underset',
};

const _oneArgBareCommands = {
  'sqrt',
  'vec',
  'hat',
  'widehat',
  'bar',
  'overline',
  'underline',
  'tilde',
  'widetilde',
  'dot',
  'ddot',
  'breve',
  'acute',
  'grave',
  'check',
  'mathbf',
  'mathrm',
  'mathit',
  'mathcal',
  'mathbb',
  'mathfrak',
  'mathsf',
  'mathtt',
  'boldsymbol',
  'bm',
  'bold',
  'operatorname',
  'boxed',
};

enum _GroupKind { plain, leftRight, sized }

int _skipSpaces(String source, int offset) =>
    _space.matchAsPrefix(source, offset)!.end;

bool _delimiterAllowed(String open, _OperatorSpec spec) => switch (open) {
  '(' => true,
  '[' => spec.allowBrackets,
  r'\{' || r'\lbrace' => spec.allowEscapedBraces,
  _ => false,
};

String _matchingClose(String open) => switch (open) {
  '{' => '}',
  '(' => ')',
  '[' => ']',
  r'\{' || r'\lbrace' => r'\}',
  _ => '',
};

bool _isCloseTokenMatch(String expectedClose, String actual) {
  if (expectedClose == r'\}') {
    return actual == r'\}' || actual == r'\rbrace';
  }
  return actual == expectedClose;
}

BuiltInOperatorMatch? matchBuiltInOperatorCall(
  String source,
  int offset,
  TexMacroRule macro,
) {
  final spec = _operatorSpecs[macro.command];
  if (spec == null ||
      macro.args != spec.args ||
      macro.optionalArgDefault != null ||
      macro.template != spec.builtInTemplate) {
    return null;
  }
  final start = _skipSpaces(source, offset);
  if (start >= source.length || source[start] == '{') return null;

  if (spec.isDifferential && source[start] == '[') {
    final option = _differentialOrder.matchAsPrefix(source, start);
    if (option == null) return null;
    final order = option[1]!;
    final afterOrder = option.end;
    final pos = _skipSpaces(source, afterOrder);
    if (pos >= source.length) return null;
    final operandEnd = _readDifferentialOperandEnd(source, pos, spec);
    if (operandEnd == null) return null;
    return (
      replacement: order == '1' ? r'\mathrm{d}' : '\\mathrm{d}^{$order}',
      resumeAt: afterOrder,
      callEnd: operandEnd,
    );
  }

  final scripts = _readOperatorScripts(source, start, allowLimits: spec.allowLimits);
  if (scripts == null) return null;
  final pos = _skipSpaces(source, scripts.end);
  if (pos >= source.length) return null;

  final minItems = (spec.requireSubscriptForSingleArg && !scripts.hasSubscript)
      ? 2
      : spec.minTupleItems;

  final groupEnd = _readBalancedCallGroup(source, pos, spec, minItems);
  if (groupEnd != null) {
    final delimitedHead = spec.head.startsWith(r'\operatorname{')
        ? spec.head.replaceFirst(r'\operatorname{', r'\mathrm{')
        : spec.head;
    return (replacement: delimitedHead, resumeAt: start, callEnd: groupEnd);
  }

  if (spec.allowBareOperand && minItems == 1) {
    if ((scripts.hasSubscript || scripts.hasSuperscript) && source[pos] == '{') {
      final arg = readTexArgument(source, pos);
      if (arg == null || arg.body.trim().isEmpty) return null;
      return (replacement: spec.head, resumeAt: start, callEnd: arg.end);
    }
    final operandEnd = _readBareOperandEnd(source, pos);
    if (operandEnd != null) {
      return (replacement: spec.head, resumeAt: start, callEnd: operandEnd);
    }
  }
  return null;
}

int? _readDifferentialOperandEnd(
  String source,
  int pos,
  _OperatorSpec spec,
) {
  if (source[pos] == '{') {
    final arg = readTexArgument(source, pos);
    return (arg == null || arg.body.trim().isEmpty) ? null : arg.end;
  }
  final groupEnd = _readBalancedCallGroup(source, pos, spec, 1);
  if (groupEnd != null) return groupEnd;
  return _readBareOperandEnd(source, pos);
}

({int end, bool hasSubscript, bool hasSuperscript})? _readOperatorScripts(
  String source,
  int start, {
  required bool allowLimits,
}) {
  var cursor = start;
  var hasSub = false;
  var hasSup = false;

  if (allowLimits) {
    final preLimits = _limitsControl.matchAsPrefix(source, cursor);
    if (preLimits != null) cursor = preLimits.end;
  }

  while (true) {
    final next = _skipSpaces(source, cursor);
    if (next >= source.length) break;
    final ch = source[next];
    if (ch != '_' && ch != '^') break;
    if (ch == '_' && hasSub) return null;
    if (ch == '^' && hasSup) return null;
    final argEnd = _readScriptArgEnd(source, next + 1);
    if (argEnd == null) return null;
    if (ch == '_') {
      hasSub = true;
    } else {
      hasSup = true;
    }
    cursor = argEnd;
    if (allowLimits) {
      final postLimits = _limitsControl.matchAsPrefix(source, _skipSpaces(source, cursor));
      if (postLimits != null) cursor = postLimits.end;
    }
  }

  return (end: cursor, hasSubscript: hasSub, hasSuperscript: hasSup);
}

int? _readScriptArgEnd(String source, int offset) {
  final pos = _skipSpaces(source, offset);
  if (pos >= source.length) return null;
  final ch = source[pos];
  if (ch == '{') {
    final arg = readTexArgument(source, pos);
    if (arg == null || arg.body.trim().isEmpty) return null;
    return arg.end;
  }
  if (ch == r'\') {
    final cmd = _controlWord.matchAsPrefix(source, pos);
    return cmd?.end;
  }
  if (ch == '}' || ch == '_' || ch == '^' || ch == r'$') {
    return null;
  }
  return pos + 1;
}

int? _readBalancedCallGroup(
  String source,
  int pos,
  _OperatorSpec spec,
  int minItems,
) {
  final leftMatch = _leftOpen.matchAsPrefix(source, pos);
  if (leftMatch != null) {
    final open = leftMatch[1]!;
    if (!_delimiterAllowed(open, spec)) return null;
    return _scanGroup(
      source,
      leftMatch.end,
      kind: _GroupKind.leftRight,
      initialStack: const ['left'],
      minItems: minItems,
    );
  }

  final sizedMatch = _sizedOpen.matchAsPrefix(source, pos);
  if (sizedMatch != null) {
    final size = sizedMatch[1]!;
    final open = sizedMatch[2]!;
    if (!_delimiterAllowed(open, spec)) return null;
    return _scanGroup(
      source,
      sizedMatch.end,
      kind: _GroupKind.sized,
      initialStack: const [],
      sizedClose: _sizedClose[size],
      outerClose: _matchingClose(open),
      minItems: minItems,
    );
  }

  String? open;
  var bodyStart = pos;
  if (source[pos] == '(') {
    open = '(';
    bodyStart = pos + 1;
  } else if (source[pos] == '[') {
    open = '[';
    bodyStart = pos + 1;
  } else if (source.startsWith(r'\{', pos)) {
    open = r'\{';
    bodyStart = pos + 2;
  } else {
    final lbrace = _lbraceCmd.matchAsPrefix(source, pos);
    if (lbrace != null) {
      open = r'\lbrace';
      bodyStart = lbrace.end;
    }
  }
  if (open == null || !_delimiterAllowed(open, spec)) return null;
  return _scanGroup(
    source,
    bodyStart,
    kind: _GroupKind.plain,
    initialStack: [open],
    minItems: minItems,
  );
}

int? _scanGroup(
  String source,
  int bodyStart, {
  required _GroupKind kind,
  required List<String> initialStack,
  RegExp? sizedClose,
  String? outerClose,
  required int minItems,
}) {
  final stack = List<String>.of(initialStack);
  final baseDepth = kind == _GroupKind.sized ? 0 : 1;
  var commas = 0;
  var itemStart = bodyStart;
  var cursor = bodyStart;
  while (cursor < source.length) {
    if (cursor - bodyStart > _maxScan) return null;
    if (source[cursor] == ',') {
      if (stack.length == baseDepth) {
        if (minItems > 1 && source.substring(itemStart, cursor).trim().isEmpty) {
          return null;
        }
        commas++;
        itemStart = cursor + 1;
      }
      cursor++;
      continue;
    }
    if (source[cursor] == r'\') {
      if (kind == _GroupKind.sized && stack.isEmpty) {
        final closeMatch = sizedClose!.matchAsPrefix(source, cursor);
        if (closeMatch != null && _isCloseTokenMatch(outerClose!, closeMatch[1]!)) {
          return _finishGroup(
            source,
            bodyStart,
            itemStart,
            cursor,
            closeMatch.end,
            commas,
            minItems,
          );
        }
      }
      final left = _leftCmd.matchAsPrefix(source, cursor);
      if (left != null) {
        final delim = _delimToken.matchAsPrefix(source, left.end);
        if (delim == null || stack.length >= _maxDepth) return null;
        stack.add('left');
        cursor = delim.end;
        continue;
      }
      final right = _rightCmd.matchAsPrefix(source, cursor);
      if (right != null) {
        final delim = _delimToken.matchAsPrefix(source, right.end);
        if (delim == null || stack.isEmpty || stack.last != 'left') return null;
        stack.removeLast();
        if (kind == _GroupKind.leftRight && stack.isEmpty) {
          return _finishGroup(
            source,
            bodyStart,
            itemStart,
            cursor,
            delim.end,
            commas,
            minItems,
          );
        }
        cursor = delim.end;
        continue;
      }
      final lbrace = source.startsWith(r'\{', cursor)
          ? cursor + 2
          : _lbraceCmd.matchAsPrefix(source, cursor)?.end;
      if (lbrace != null) {
        if (stack.length >= _maxDepth) return null;
        stack.add(r'\{');
        cursor = lbrace;
        continue;
      }
      final rbrace = source.startsWith(r'\}', cursor)
          ? cursor + 2
          : _rbraceCmd.matchAsPrefix(source, cursor)?.end;
      if (rbrace != null) {
        if (stack.isEmpty || _matchingClose(stack.last) != r'\}') return null;
        stack.removeLast();
        if (kind == _GroupKind.plain && stack.isEmpty) {
          return _finishGroup(
            source,
            bodyStart,
            itemStart,
            cursor,
            rbrace,
            commas,
            minItems,
          );
        }
        cursor = rbrace;
        continue;
      }
      if (cursor + 1 >= source.length) return null;
      final cmd = _controlWord.matchAsPrefix(source, cursor);
      cursor = cmd?.end ?? cursor + 2;
      continue;
    }
    final ch = source[cursor];
    if (ch == '{' || ch == '(' || ch == '[') {
      if (stack.length >= _maxDepth) return null;
      stack.add(ch);
      cursor++;
      continue;
    }
    if (ch == '}' || ch == ')' || ch == ']') {
      if (stack.isEmpty || _matchingClose(stack.last) != ch) return null;
      stack.removeLast();
      if (kind == _GroupKind.plain && stack.isEmpty) {
        return _finishGroup(
          source,
          bodyStart,
          itemStart,
          cursor,
          cursor + 1,
          commas,
          minItems,
        );
      }
      cursor++;
      continue;
    }
    cursor++;
  }
  return null;
}

int? _finishGroup(
  String source,
  int bodyStart,
  int itemStart,
  int bodyEnd,
  int groupEnd,
  int topLevelCommas,
  int minItems,
) {
  if (source.substring(bodyStart, bodyEnd).trim().isEmpty) return null;
  if (topLevelCommas + 1 < minItems) return null;
  if (minItems > 1 && source.substring(itemStart, bodyEnd).trim().isEmpty) {
    return null;
  }
  return groupEnd;
}

int? _readBareOperandEnd(String source, int pos) {
  if (pos >= source.length) return null;
  int? end;
  if (_asciiOperandStart.matchAsPrefix(source, pos) != null) {
    end = pos + 1;
  } else {
    final cmd = _controlWord.matchAsPrefix(source, pos);
    if (cmd == null) return null;
    final name = cmd[1]!;
    if (_disallowedBareCommands.contains(name)) return null;
    var cursor = cmd.end;
    if (name == 'sqrt') {
      final opt = readTexArgument(source, cursor, optional: true);
      if (opt != null) {
        cursor = opt.end;
      } else if (_skipSpaces(source, cursor) < source.length &&
          source[_skipSpaces(source, cursor)] == '[') {
        return null;
      }
    }
    final requiredArgs = _twoArgBareCommands.contains(name)
        ? 2
        : (_oneArgBareCommands.contains(name) ? 1 : 0);
    for (var i = 0; i < requiredArgs; i++) {
      final arg = readTexArgument(source, cursor);
      if (arg == null) return null;
      cursor = arg.end;
    }
    end = cursor;
  }

  return _consumeTrailingPrimesAndScripts(source, end);
}

int _consumeTrailingPrimesAndScripts(String source, int start) {
  var cursor = start;
  var hasSub = false;
  var hasSup = false;
  while (cursor < source.length && source[cursor] == "'") {
    hasSup = true;
    cursor++;
  }
  while (cursor < source.length) {
    final ch = source[cursor];
    if (ch == '_' && !hasSub) {
      final argEnd = _readScriptArgEnd(source, cursor + 1);
      if (argEnd == null) break;
      hasSub = true;
      cursor = argEnd;
    } else if (ch == '^' && !hasSup) {
      final argEnd = _readScriptArgEnd(source, cursor + 1);
      if (argEnd == null) break;
      hasSup = true;
      cursor = argEnd;
    } else if (ch == "'") {
      hasSup = true;
      cursor++;
    } else {
      break;
    }
  }
  return cursor;
}
