import '../tex_packages/tex_package_syntax.dart';
import 'commutative_diagram_latex.dart';
import 'derivation_latex.dart';
import 'derivative_latex.dart';
import 'inference_latex.dart';
import 'linear_systems_latex.dart';
import 'math_environment_latex.dart';
import 'physics_latex.dart';
import 'siunitx_latex.dart';
import 'tabular_latex.dart';
import 'tensor_latex.dart';
import 'verb_literal.dart';

const _maxTextBoxDepth = 16;
final _textBoxCommand = RegExp(r'\\([A-Za-z]+|.)');
final _needsTextBoxRewrite = RegExp(
  r'\\(?:mbox|hbox|emph|textsl|textsc)(?![A-Za-z])',
);
const _preserveFirstArgCommands = {
  'ce',
  'si',
  'unit',
  'num',
  'color',
  'textcolor',
  'colorbox',
  'label',
  'ref',
  'eqref',
  'cite',
  'url',
  'href',
  'mathrm',
  'mathit',
  'mathbf',
  'mathsf',
  'mathtt',
  'mathbb',
  'mathcal',
  'mathfrak',
  'operatorname',
  'begin',
  'end',
};
const _preserveTwoArgCommands = {'SI', 'qty'};

const _maxCourseLatexDepth = 64;
const _maxCourseDepth = 16;
final _commandPattern = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _extendedDelimHint = RegExp(
  r'\\(?:ll(?:bracket|angle|corner)|rr(?:bracket|angle)|u[lr]corner|lrcorner)|[⟦⟧〚〛⟪⟫⌜⌝⌞⌟]',
);
final _limitsAfterOp = RegExp(r'\s*\\(?:no)?limits(?![A-Za-z])');
final _scriptAfterOp = RegExp(r'\s*[_^]');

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
};
const _delimSizingCommands = {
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
};
const _extendedDelimiters = {
  r'\llbracket': r'{\llbracket}',
  '⟦': r'{\llbracket}',
  '〚': '{〚}',
  r'\rrbracket': r'{\rrbracket}',
  '⟧': r'{\rrbracket}',
  '〛': '{〛}',
  r'\llangle': '{⟪}',
  '⟪': '{⟪}',
  r'\rrangle': '{⟫}',
  '⟫': '{⟫}',
  r'\ulcorner': r'{\ulcorner}',
  '⌜': r'{\ulcorner}',
  r'\urcorner': r'{\urcorner}',
  '⌝': r'{\urcorner}',
  r'\llcorner': r'{\llcorner}',
  '⌞': r'{\llcorner}',
  r'\lrcorner': r'{\lrcorner}',
  '⌟': r'{\lrcorner}',
};
const _standardDelimiters = {
  '(',
  r'\lparen',
  ')',
  r'\rparen',
  '[',
  r'\lbrack',
  ']',
  r'\rbrack',
  r'\{',
  r'\lbrace',
  r'\}',
  r'\rbrace',
  r'\lfloor',
  r'\rfloor',
  '⌊',
  '⌋',
  r'\lceil',
  r'\rceil',
  '⌈',
  '⌉',
  r'\langle',
  '⟨',
  r'\rangle',
  '⟩',
  r'\lvert',
  r'\rvert',
  r'\lVert',
  r'\rVert',
  r'\lgroup',
  r'\rgroup',
  '⟮',
  '⟯',
  r'\lmoustache',
  r'\rmoustache',
  '⎰',
  '⎱',
  '/',
  r'\backslash',
  '|',
  r'\vert',
  r'\|',
  r'\Vert',
  r'\uparrow',
  r'\Uparrow',
  r'\downarrow',
  r'\Downarrow',
  r'\updownarrow',
  r'\Updownarrow',
};

const _textUnitMacroMap = <String, String>{
  'textcelsius': '°C',
  'textfahrenheit': '°F',
  'textohm': 'Ω',
  'textmu': 'μ',
  'textdegree': '°',
  'textperthousand': '‰',
};

final _interUnitDot = RegExp(
  r'(?<=[A-Za-z0-9}])\s*(?:\\cdot(?![A-Za-z])|·)\s*(?=[A-Za-z]|\\[A-Za-z])',
);

const _optionalArgCommands = {
  'unit',
  'unitfrac',
  'nicefrac',
  'sfrac',
  'SI',
  'qty',
  'si',
  'num',
};
const _twoArgCommands = {'SI', 'qty', 'unitfrac', 'nicefrac', 'sfrac'};

final _legacyUnitMacros = <RegExp, String>{
  RegExp(r'\\AA(?![A-Za-z])'): r'\angstrom',
  RegExp(r'\\textcelsius(?![A-Za-z])'): r'\celsius',
  RegExp(r'\\textdegree(?![A-Za-z])'): r'\degree',
  RegExp(r'\\textohm(?![A-Za-z])'): r'\ohm',
  RegExp(r'\\(?:textmu|upmu)(?![A-Za-z])'): r'\micro',
};

String _rewriteTextUnitMacros(String body) {
  if (!body.contains(r'\')) return body;
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < body.length) {
    if (body[cursor] != r'\') {
      out.write(body[cursor++]);
      continue;
    }
    final command = _commandPattern.matchAsPrefix(body, cursor);
    if (command == null) {
      out.write(body[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = command.end;
    if (name == 'verb') {
      final stop = skipProtectedVerbEnd(body, cursor);
      if (stop != null) {
        out.write(body.substring(cursor, stop));
        cursor = stop;
        continue;
      }
    }
    if (name == 'texttt') {
      final arg = _argument(body, end);
      if (arg != null) {
        out.write(body.substring(cursor, arg.end));
        cursor = arg.end;
        continue;
      }
    }
    if (_argCommands.contains(name)) {
      var pos = end;
      if (_optionalArgCommands.contains(name)) {
        final opt = readTexArgument(body, pos, optional: true);
        if (opt != null) pos = opt.end;
      }
      final first = _argument(body, pos);
      if (first != null) {
        pos = first.end;
        if (_twoArgCommands.contains(name)) {
          final second = _argument(body, pos);
          if (second != null) pos = second.end;
        }
      }
      out.write(body.substring(cursor, pos));
      cursor = pos;
      continue;
    }
    final mapped = _textUnitMacroMap[name];
    if (mapped != null) {
      out.write(mapped);
      cursor = end;
      if (cursor + 1 < body.length &&
          body[cursor] == '{' &&
          body[cursor + 1] == '}') {
        cursor += 2;
      }
      continue;
    }
    out.write(command[0]);
    cursor = end;
  }
  return out.toString();
}

String? _normalizeUnitsStyLiteral(String rawUnit) {
  final t = rawUnit.trim();
  if (t.isEmpty) return null;
  var candidate = t.replaceAll(_interUnitDot, ' ');
  if (candidate.contains(r'\')) {
    for (final entry in _legacyUnitMacros.entries) {
      candidate = candidate.replaceAll(entry.key, entry.value);
    }
  }
  return normalizeSiUnit(candidate);
}

String? _normalizeUnitsStyUnit(String rawValue, String rawUnit) {
  final number = normalizeSiNumber(rawValue);
  final unit = _normalizeUnitsStyLiteral(rawUnit);
  if (number == null || unit == null) return null;
  final wrapped = number.contains(r'\pm') && !number.startsWith('(')
      ? '($number)'
      : number;
  return '$wrapped\\,$unit';
}

({String tex, bool multiFactor})? _normalizeSingleUnitSide(
  String raw, {
  required bool allowOne,
}) {
  final t = raw.trim();
  if (t.isEmpty || t.contains('/')) return null;
  if (allowOne && t == '1') return (tex: '1', multiFactor: false);
  final tex = _normalizeUnitsStyLiteral(t);
  if (tex == null || tex.contains('/')) return null;
  return (tex: tex, multiFactor: tex.contains(r'\,'));
}

String? _normalizeUnitFrac(String? rawValue, String rawNum, String rawDen) {
  final numSide = _normalizeSingleUnitSide(rawNum, allowOne: true);
  final denSide = _normalizeSingleUnitSide(rawDen, allowOne: false);
  if (numSide == null || denSide == null) return null;
  final unitTex =
      '${numSide.tex}/${denSide.multiFactor ? '(${denSide.tex})' : denSide.tex}';
  if (rawValue == null) return unitTex;
  final number = normalizeSiNumber(rawValue);
  if (number == null) return null;
  final wrapped = number.contains(r'\pm') && !number.startsWith('(')
      ? '($number)'
      : number;
  return '$wrapped\\,$unitTex';
}

final _leadingSpace = RegExp(r'\s*');
const _textMacroNames = {
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
  'textsf',
  'textup',
  'textnormal',
  'mbox',
  'hbox',
};
const _accentArgDisallowedCommands = {
  'end',
  'right',
  'middle',
  'left',
  'begin',
  'hline',
  'hdashline',
  'limits',
  'nolimits',
  'tag',
};
const _accentPrefixModifiers = {
  'hat',
  'widehat',
  'bar',
  'overline',
  'underline',
  'vec',
  'overrightarrow',
  'overleftarrow',
  'overleftrightarrow',
  'tilde',
  'widetilde',
  'dot',
  'ddot',
  'dddot',
  'ddddot',
  'mathring',
  'r',
  'breve',
  'acute',
  'grave',
  'check',
  'widecheck',
  'mathrm',
  'mathbf',
  'mathit',
  'mathcal',
  'mathbb',
  'mathfrak',
  'mathsf',
  'mathtt',
  'boldsymbol',
  'bm',
};

const _argCommands = {
  'ce',
  'num',
  'ang',
  'numlist',
  'numproduct',
  'numrange',
  'si',
  'unit',
  'unitfrac',
  'SI',
  'qty',
  'SIlist',
  'qtylist',
  'SIproduct',
  'qtyproduct',
  'SIrange',
  'qtyrange',
  'nicefrac',
  'sfrac',
  'label',
  'mathclap',
  'mathllap',
  'mathrlap',
};

final _spacingSuffix = RegExp(
  r'(?:\\(?:q?quad|enspace|thinspace|medspace|thickspace|[,;: ])|~)\s*$',
);
final _spacingPrefix = RegExp(
  r'^(?:\\(?:q?quad|enspace|thinspace|medspace|thickspace|[,;: ])|~)',
);
final _styleDeclaration = RegExp(
  r'\\(?:displaystyle|textstyle|scriptstyle|scriptscriptstyle)(?![A-Za-z])',
);
final _verbCommand = RegExp(r'(?<!\\)\\verb(?![A-Za-z])');
final _tagCommandName = RegExp(r'\\([A-Za-z]+)');
final _emptyResidue = RegExp(
  r'\\(?:begin|end)\{(?:subequations|equation\*?|eqnarray\*?|aligned|align\*?|gather\*?|gathered|split|multline\*?|flalign\*?)\}'
  r'|\\(?:mathrm|mathbf|mathit|mathsf|mathtt)\{\s*\}'
  r'|\\(?:displaystyle|textstyle|scriptstyle|scriptscriptstyle)(?![A-Za-z])'
  r'|\\(?:q?quad|enspace|thinspace|medspace|thickspace)(?![A-Za-z])'
  r'|\\[,;:! ]|\\\\|(?<!\\)\\cr(?![A-Za-z])|[&~]',
);

int _skipTagMetadata(String source, int start) {
  var pos = _skipWhitespace(source, start);
  while (pos < source.length && source[pos] == r'\') {
    final m = _tagCommandName.matchAsPrefix(source, pos);
    if (m == null) break;
    final name = m[1]!;
    final end = m.end;
    if (name == 'nonumber' || name == 'notag') {
      pos = _skipWhitespace(source, end);
      continue;
    }
    if (name == 'label') {
      final arg = _argument(source, end);
      if (arg != null && !_verbCommand.hasMatch(arg.body)) {
        pos = _skipWhitespace(source, arg.end);
        continue;
      }
    }
    break;
  }
  return pos;
}

const _extendedMathOperators = {
  'arccot',
  'arcsec',
  'arccsc',
  'sech',
  'csch',
  'arcsinh',
  'arccosh',
  'arctanh',
  'arccoth',
  'arcsech',
  'arccsch',
  'arsinh',
  'arcosh',
  'artanh',
  'arcoth',
  'arsech',
  'arcsch',
  'sgn',
  'lcm',
  'rot',
  'erf',
  'erfc',
  'supp',
};

final _singleToken = RegExp(
  r'\\[A-Za-z]+|\\.|[^\s{}]',
  dotAll: true,
  unicode: true,
);

int _skipWhitespace(String source, int offset) {
  while (offset < source.length && _whitespace.matchAsPrefix(source, offset) != null) {
    offset++;
  }
  return offset;
}

int _consumeScripts(String source, int start) {
  var cursor = start;
  while (cursor < source.length) {
    final op = _skipWhitespace(source, cursor);
    if (op >= source.length || (source[op] != '^' && source[op] != '_')) {
      break;
    }
    final argStart = _skipWhitespace(source, op + 1);
    if (argStart >= source.length) break;
    if (source[argStart] == '{') {
      final group = _argument(source, argStart);
      if (group == null) return start;
      cursor = group.end;
      continue;
    }
    final token = _singleToken.matchAsPrefix(source, argStart);
    if (token == null) break;
    cursor = token.end;
  }
  return cursor;
}

const _unitGreedinessAtomCommands = {
  'vec',
  'hat',
  'bar',
  'tilde',
  'acute',
  'grave',
  'dot',
  'ddot',
  'breve',
  'check',
  'mathring',
  'widehat',
  'widetilde',
  'widecheck',
  'overrightarrow',
  'overleftarrow',
  'Overrightarrow',
  'overleftrightarrow',
  'overleftharpoon',
  'overrightharpoon',
  'overline',
  'underline',
  'overbrace',
  'underbrace',
  'sqrt',
};

const _unitGreedinessBoundaryCommands = {
  'left',
  'right',
  'middle',
  ..._delimSizingCommands,
  ']',
  ')',
  ',',
  ';',
  ':',
  '!',
  ' ',
  'quad',
  'qquad',
  'enspace',
  'thinspace',
  'medspace',
  'thickspace',
  'kern',
  'mkern',
  'hskip',
  'mskip',
  'hspace',
  'end',
  r'\',
  'cr',
  'newline',
  'displaystyle',
  'textstyle',
  'scriptstyle',
  'scriptscriptstyle',
};

const _unitGreedinessChainedCommands = {
  'operatorname',
  'begin',
  'sin',
  'cos',
  'tan',
  'cot',
  'sec',
  'csc',
  'cosec',
  'tg',
  'ctg',
  'cotg',
  'sh',
  'ch',
  'th',
  'cth',
  'arcsin',
  'arccos',
  'arctan',
  'arctg',
  'arcctg',
  'sinh',
  'cosh',
  'tanh',
  'coth',
  'exp',
  'log',
  'ln',
  'lg',
  'arg',
  'deg',
  'dim',
  'det',
  'gcd',
  'hom',
  'ker',
  'Pr',
  'lim',
  'limsup',
  'liminf',
  'sup',
  'inf',
  'max',
  'min',
  'argmin',
  'argmax',
  'sum',
  'prod',
  'coprod',
  'int',
  'iint',
  'iiint',
  'oint',
  'oiint',
  'oiiint',
};

const _retainedLiteralOneArg = {
  ...latexTextBoxCommands,
  'ce',
  'num',
  'si',
  'unit',
};

// flutter_math_fork parses \operatorname's trailing argument with greediness 1,
// rejecting accents, \sqrt, \left, spacing, row breaks, and chained operators.
String _guardOperatorNameArguments(String source, [int depth = 0]) {
  if (depth > 16 || !source.contains(r'\operatorname')) return source;
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < source.length) {
    if (source[cursor] != r'\') {
      out.write(source[cursor++]);
      continue;
    }
    final command = _commandPattern.matchAsPrefix(source, cursor);
    if (command == null) {
      out.write(source[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = command.end;
    if (name == 'verb') {
      final verbEnd = skipProtectedVerbEnd(source, cursor);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      final first = _argument(source, end);
      if (first != null) {
        out.write(source.substring(cursor, first.end));
        cursor = first.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (_retainedLiteralOneArg.contains(name) || name == 'SI' || name == 'qty') {
      final first = _argument(source, end);
      if (first != null) {
        final consumed = name == 'SI' || name == 'qty'
            ? _argument(source, first.end)?.end ?? first.end
            : first.end;
        out.write(source.substring(cursor, consumed));
        cursor = consumed;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name != 'operatorname' || (end < source.length && source[end] == '*')) {
      out.write(command[0]);
      cursor = end;
      continue;
    }
    final opArg = _argument(source, end);
    if (opArg == null) {
      out.write(command[0]);
      cursor = end;
      continue;
    }
    final afterScripts = _consumeScripts(source, opArg.end);
    out.write(source.substring(cursor, afterScripts));
    final next = _skipWhitespace(source, afterScripts);
    if (next >= source.length || source[next] != r'\') {
      cursor = afterScripts;
      continue;
    }
    final nextCmd = _commandPattern.matchAsPrefix(source, next);
    if (nextCmd == null) {
      cursor = afterScripts;
      continue;
    }
    final nextName = nextCmd[1]!;
    final nextCmdEnd = nextCmd.end;
    if (_unitGreedinessAtomCommands.contains(nextName)) {
      var atomArgStart = nextCmdEnd;
      var unclosedOption = false;
      if (nextName == 'sqrt') {
        final opt = readTexArgument(source, atomArgStart, optional: true);
        if (opt != null) {
          atomArgStart = opt.end;
        } else if (_skipWhitespace(source, atomArgStart) < source.length &&
            source[_skipWhitespace(source, atomArgStart)] == '[') {
          unclosedOption = true;
        }
      }
      atomArgStart = _skipWhitespace(source, atomArgStart);
      int? atomArgEnd;
      if (!unclosedOption &&
          atomArgStart < source.length &&
          source[atomArgStart] == '{') {
        atomArgEnd = _argument(source, atomArgStart)?.end;
      } else if (!unclosedOption && atomArgStart < source.length) {
        final token = _singleToken.matchAsPrefix(source, atomArgStart);
        if (token != null) atomArgEnd = token.end;
      }
      if (atomArgEnd != null) {
        final finalEnd = _consumeScripts(source, atomArgEnd);
        final atomSlice = source.substring(next, finalEnd);
        out.write('{${_guardOperatorNameArguments(atomSlice, depth + 1)}}');
        cursor = finalEnd;
        continue;
      }
    } else if (_unitGreedinessBoundaryCommands.contains(nextName)) {
      out.write('{}');
      cursor = next;
      continue;
    } else if (_unitGreedinessChainedCommands.contains(nextName)) {
      out.write(r'{}\,');
      cursor = next;
      continue;
    }
    cursor = afterScripts;
  }
  return out.toString();
}

String? _zeroArgCourseMacro(
  String source,
  String name,
  int end, {
  bool forPreview = false,
}) =>
    switch (name) {
      'ointclockwise' || 'varointclockwise' =>
        _limitsAfterOp.matchAsPrefix(source, end) != null
            ? r'\mathop{∲}'
            : _scriptAfterOp.matchAsPrefix(source, end) != null
            ? r'\mathop{∲}\nolimits'
            : r'{\mathop{∲}\nolimits}',
      'ointctrclockwise' || 'varointctrclockwise' =>
        _limitsAfterOp.matchAsPrefix(source, end) != null
            ? r'\mathop{∳}'
            : _scriptAfterOp.matchAsPrefix(source, end) != null
            ? r'\mathop{∳}\nolimits'
            : r'{\mathop{∳}\nolimits}',
      'iiiint' => forPreview
          ? (_limitsAfterOp.matchAsPrefix(source, end) != null ||
                  _scriptAfterOp.matchAsPrefix(source, end) != null
              ? r'\iint\!\iint'
              : r'{\iint\!\iint}')
          : (_limitsAfterOp.matchAsPrefix(source, end) != null
              ? r'\mathop{⨌}'
              : _scriptAfterOp.matchAsPrefix(source, end) != null
              ? r'\mathop{⨌}\nolimits'
              : r'{\mathop{⨌}\nolimits}'),
      'idotsint' =>
        _limitsAfterOp.matchAsPrefix(source, end) != null ||
                _scriptAfterOp.matchAsPrefix(source, end) != null
            ? r'\int\!\cdots\!\int'
            : r'{\int\!\cdots\!\int}',
      'coloneq' => r'{\coloneqq}',
      'eqcolon' => r'{\eqqcolon}',
      'Coloneqq' || 'Coloneq' => r'{\dblcolon=}',
      'Eqqcolon' || 'Eqcolon' => r'{=\dblcolon}',
      'colonapprox' => r'{:\approx}',
      'Colonapprox' => r'{\dblcolon\approx}',
      'colonsim' => r'{:\sim}',
      'Colonsim' => r'{\dblcolon\sim}',
      'corresponds' || 'wedgeq' => '{≙}',
      'veeeq' => '{≚}',
      'stareq' => '{≛}',
      'eqdef' => r'{\triangleq}',
      'origof' => '{⊶}',
      'imageof' => '{⊷}',
      'iddots' || 'adots' => '{⋰}',
      'varliminf' => _wrapLimitOp(source, end, r'\mathop{\underline{\mathrm{lim}}}'),
      'varlimsup' => _wrapLimitOp(source, end, r'\mathop{\overline{\mathrm{lim}}}'),
      'injlim' => _wrapLimitOp(source, end, r'\mathop{\mathrm{inj\,lim}}'),
      'projlim' => _wrapLimitOp(source, end, r'\mathop{\mathrm{proj\,lim}}'),
      'varinjlim' => _wrapLimitOp(source, end, r'\mathop{\underset{\rightarrow}{\mathrm{lim}}}'),
      'varprojlim' => _wrapLimitOp(source, end, r'\mathop{\underset{\leftarrow}{\mathrm{lim}}}'),
      'angstrom' => r'{\mathrm{Å}}',
      'celsius' || 'textcelsius' => r'{\degree\mathrm{C}}',
      'fahrenheit' || 'textfahrenheit' => r'{\degree\mathrm{F}}',
      'ohm' || 'textohm' => r'{\mathrm{\Omega}}',
      'micro' || 'textmu' || 'upmu' => r'{\mathrm{\mu}}',
      'textdegree' => r'{\degree}',
      'perthousand' || 'permil' || 'textperthousand' => r'{\text{‰}}',
      'plimsoll' || 'standardstate' => r'{\ominus}',
      'stst' => forPreview ? r'{\ominus}' : '{⦵}',
      'mapsfrom' || 'longmapsfrom' => '{↤}',
      'leftsquigarrow' => '{⇜}',
      'ncong' => r'{\not\cong}',
      'napprox' => r'{\not\approx}',
      'nsimeq' => r'{\not\simeq}',
      'nequiv' => r'{\not\equiv}',
      'Colon' => r'{\dblcolon}',
      _ => null,
    };

const _validSmashOpts = {'', 'l', 'r', 'lr', 'rl'};
const _sidesetBigOps = {
  'sum',
  'prod',
  'coprod',
  'bigoplus',
  'bigotimes',
  'bigodot',
  'biguplus',
  'bigsqcup',
  'bigcup',
  'bigcap',
  'bigvee',
  'bigwedge',
  'int',
  'iint',
  'iiint',
  'iiiint',
  'idotsint',
  'oint',
  'oiint',
  'oiiint',
  'ointclockwise',
  'varointclockwise',
  'ointctrclockwise',
  'varointctrclockwise',
};
final _hSpace = RegExp(r'[ \t]*');
final _alphaCmd = RegExp(r'\\[A-Za-z]+');

String _wrapLimitOp(String source, int end, String op) =>
    _limitsAfterOp.matchAsPrefix(source, end) != null ||
            _scriptAfterOp.matchAsPrefix(source, end) != null
        ? op
        : '{$op}';

final _genfracSizePattern = RegExp(
  r'^([+-]?(?:\d+(?:\.\d*)?|\.\d+))[ ]*(pt|pc|in|bp|cm|mm|dd|cc|sp|em|ex|px)$',
);

final _unbracedAsciiLetter = RegExp(r'[ \t]*([A-Za-z])');

const _frakturCapitals = [
  '𝔄',
  '𝔅',
  'ℭ',
  '𝔇',
  '𝔈',
  '𝔉',
  '𝔊',
  'ℌ',
  'ℑ',
  '𝔍',
  '𝔎',
  '𝔏',
  '𝔐',
  '𝔑',
  '𝔒',
  '𝔓',
  '𝔔',
  'ℜ',
  '𝔖',
  '𝔗',
  '𝔘',
  '𝔙',
  '𝔚',
  '𝔛',
  '𝔜',
  'ℨ',
];

bool isFrakturRune(int rune) =>
    (rune >= 0x1d504 &&
        rune <= 0x1d51c &&
        rune != 0x1d506 &&
        rune != 0x1d50b &&
        rune != 0x1d50c &&
        rune != 0x1d515) ||
    (rune >= 0x1d51e && rune <= 0x1d537) ||
    rune == 0x212d ||
    rune == 0x210c ||
    rune == 0x2111 ||
    rune == 0x211c ||
    rune == 0x2128;

String frakturLetters(String value) {
  if (value.isEmpty) {
    throw const FormatException('Unsupported fraktur symbol');
  }
  final out = StringBuffer();
  for (final rune in value.runes) {
    if (rune >= 65 && rune <= 90) {
      out.write(_frakturCapitals[rune - 65]);
    } else if (rune >= 97 && rune <= 122) {
      out.writeCharCode(0x1d51e + rune - 97);
    } else if (isFrakturRune(rune)) {
      out.writeCharCode(rune);
    } else {
      throw const FormatException('Unsupported fraktur symbol');
    }
  }
  return out.toString();
}

bool _hasUnescapedPercentOrNewline(String value) {
  for (var i = 0; i < value.length; i++) {
    final ch = value[i];
    if (ch == r'\') {
      i++;
      continue;
    }
    if (ch == '%' || ch == '\n' || ch == '\r') return true;
  }
  return false;
}

String normalizeCourseLatex(
  String source, {
  bool enableReactionArrows = false,
  bool forPreview = false,
  LinearSystemsState? linearSystemsState,
  bool normalizeLinearSystems = true,
}) => _normalizeCourseLatex(
  source,
  enableReactionArrows: enableReactionArrows,
  forPreview: forPreview,
  linearSystemsState: linearSystemsState,
  normalizeLinearSystems: normalizeLinearSystems,
);

String _normalizeCourseLatex(
  String source, {
  bool enableReactionArrows = false,
  bool forPreview = false,
  LinearSystemsState? linearSystemsState,
  bool normalizeLinearSystems = true,
  int depth = 0,
  int macroDepth = 0,
}) {
  if (depth > _maxCourseLatexDepth) return source;
  if (depth == 0) {
    source = normalizeTabularLatex(source);
    source = normalizeMathEnvironments(source);
    if (normalizeLinearSystems) {
      source = normalizeLinearSystemsLatex(source, state: linearSystemsState);
    }
    if (hasDerivationLatexConstruct(source)) {
      final derivation = tryNormalizeDerivationLatex(source);
      if (derivation == null) return source;
      source = derivation;
    }
    source = normalizeTensorLatex(source);
    source = normalizeInferenceLatex(source, forPreview: forPreview);
    source = normalizeCommutativeDiagramLatex(source, forPreview: forPreview);
    final hasDerivative = hasDerivativeLatexCommand(source);
    if (!(hasDerivative && tryNormalizeDerivativeLatex(source) == null)) {
      if (hasActivePhysicsLatexCommand(source)) {
        final afterPhysics = normalizePhysicsLatex(source);
        if (afterPhysics != source) {
          source = hasDerivative
              ? normalizeDerivativeLatex(afterPhysics)
              : afterPhysics;
        }
      } else if (hasDerivative) {
        source = normalizeDerivativeLatex(source);
      }
    }
  }
  source = _normalizeMathtoolsEnvironments(source, depth);
  final leftRights = _extendedDelimHint.hasMatch(source)
      ? _scanLeftRights(source)
      : const <int, _LeftRightMatch>{};
  final out = StringBuffer();
  var cursor = 0;
  var strippedDirective = false;
  while (cursor < source.length) {
    if (source[cursor] != r'\') {
      out.write(source[cursor++]);
      continue;
    }
    final command = _commandPattern.matchAsPrefix(source, cursor);
    if (command == null) {
      out.write(source[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = command.end;
    if (name == 'verb') {
      final verbEnd = skipProtectedVerbEnd(source, cursor);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      final first = _argument(source, end);
      if (first != null) {
        out.write(source.substring(cursor, first.end));
        cursor = first.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'nmodels') {
      out.write(r'\nvDash');
      cursor = end;
      continue;
    }
    if (name == 'mod') {
      if (RegExp(
        r'[ \t]*(?:\{|\\[A-Za-z]+|[^\s}])',
      ).matchAsPrefix(source, end) != null) {
        // flutter_math_fork's \mod macro emits two thin spaces (\,\,), producing "mod  m".
        out.write(r'\allowbreak\mkern18mu{\rm mod}\,');
        cursor = end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'not') {
      final target = RegExp(
        r'[ \t]*(?:\{[ \t]*\\(models|preceq|succeq)(?![A-Za-z])[ \t]*\}|\\(models|preceq|succeq)(?![A-Za-z]))',
      ).matchAsPrefix(source, end);
      if (target != null) {
        final rel = target[1] ?? target[2]!;
        out.write(
          const {
            'models': r'\nvDash',
            'preceq': r'\npreceq',
            'succeq': r'\nsucceq',
          }[rel]!,
        );
        cursor = target.end;
        continue;
      }
    }
    if (name == 'nonumber' || name == 'notag') {
      strippedDirective = true;
      cursor = end;
      continue;
    }
    if (name == 'tag') {
      var argPos = _skipWhitespace(source, end);
      var star = false;
      if (argPos < source.length && source[argPos] == '*') {
        star = true;
        argPos++;
      }
      final tagArg = _argument(source, argPos);
      if (tagArg == null || _verbCommand.hasMatch(tagArg.body)) {
        out.write(command[0]);
        cursor = end;
        continue;
      }
      final safeTag = tagArg.body.replaceAllMapped(
        RegExp(r'(\\.)|&', dotAll: true),
        (x) => x[1] ?? r'\&',
      );
      final renderedTag = star ? '\\text{$safeTag}' : '\\text{($safeTag)}';
      final prefix = out.toString();
      final prefixNoStyles = prefix.replaceAll(_styleDeclaration, '');
      final hasBefore =
          prefixNoStyles.trim().isNotEmpty &&
          !RegExp(
            r'(?:\\begin\{[A-Za-z0-9*]+\}|\\\\|(?<!\\)\\cr|\{)\s*$',
          ).hasMatch(prefixNoStyles);
      final alreadySpaced = _spacingSuffix.hasMatch(prefixNoStyles);
      final afterPos = _skipTagMetadata(source, tagArg.end);
      final afterTail = source.substring(afterPos);
      final hasAfter =
          afterPos < source.length &&
          !_spacingPrefix.hasMatch(afterTail) &&
          !RegExp(
            r'^(?:\\\\|(?<!\\)\\cr(?![A-Za-z])|\\end\{|\}|&)',
          ).hasMatch(afterTail);
      final tagGap = forPreview ? r'\quad ' : '\\text{\u3000\u3000}';
      out.write(
        '${hasBefore && !alreadySpaced ? tagGap : ''}$renderedTag${hasAfter ? tagGap : ''}',
      );
      cursor = tagArg.end;
      continue;
    }
    if (latexTextBoxCommands.contains(name)) {
      final first = _argument(source, end);
      if (first != null) {
        final unitBody = name == 'texttt'
            ? first.body
            : _rewriteTextUnitMacros(first.body);
        final body = name != 'texttt' && _textMacroNames.contains(name)
            ? _normalizeTextAccents(unitBody)
            : unitBody;
        final rewritten = _normalizeTextBox(name, body);
        if (rewritten != null) {
          out.write(rewritten);
        } else if (body != first.body) {
          out.write('\\$name{$body}');
        } else {
          out.write(source.substring(cursor, first.end));
        }
        cursor = first.end;
      } else {
        out.write(command[0]);
        cursor = end;
      }
      continue;
    }
    if (_literalCommands.contains(name)) {
      final first = _argument(source, end);
      if (first != null) {
        if (name == 'texttt') {
          out.write(source.substring(cursor, first.end));
        } else {
          final rewritten = _rewriteTextUnitMacros(first.body);
          if (rewritten == first.body) {
            out.write(source.substring(cursor, first.end));
          } else {
            final braceStart = source.indexOf('{', end);
            out.write(source.substring(cursor, braceStart + 1));
            out.write(rewritten);
            out.write('}');
          }
        }
        cursor = first.end;
      } else {
        out.write(command[0]);
        cursor = end;
      }
      continue;
    }
    if (name == 'phase') {
      final first = _argument(source, end);
      final raw = first?.body.trim() ?? '';
      if (first != null && raw.isNotEmpty && macroDepth < _maxCourseDepth) {
        final inner = _normalizeCourseLatex(
          raw,
          enableReactionArrows: enableReactionArrows,
          forPreview: forPreview,
          depth: depth + 1,
          macroDepth: macroDepth + 1,
        );
        final needsParens = _hasTopLevelAdditiveOp(inner);
        out.write(
          needsParens ? '{\\angle\\left($inner\\right)}' : '{\\angle{$inner}}',
        );
        cursor = first.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'smashoperator') {
      final opt = _optionalBracketArg(source, end);
      if (!opt.present ||
          (opt.valid && _validSmashOpts.contains(opt.body.trim()))) {
        final body = _argument(source, opt.end);
        if (body != null &&
            body.body.trim().isNotEmpty &&
            macroDepth < _maxCourseDepth) {
          final inner = _normalizeCourseLatex(
            body.body,
            enableReactionArrows: enableReactionArrows,
            forPreview: forPreview,
            depth: depth + 1,
            macroDepth: macroDepth + 1,
          );
          out.write('{$inner}');
          cursor = body.end;
          continue;
        }
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'sideset') {
      final expanded = macroDepth < _maxCourseDepth
          ? _expandSideset(
              source,
              end,
              enableReactionArrows: enableReactionArrows,
              forPreview: forPreview,
              depth: depth,
              macroDepth: macroDepth + 1,
            )
          : null;
      if (expanded != null) {
        out.write(expanded.text);
        cursor = expanded.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'textproc') {
      final first = _argument(source, end);
      if (first != null && _isValidProcName(first.body)) {
        out.write('{\\text{${first.body.trim()}}}');
        cursor = first.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'Call') {
      final first = _argument(source, end);
      if (first != null &&
          _isValidProcName(first.body) &&
          macroDepth < _maxCourseDepth) {
        final second = _argument(source, first.end);
        if (second != null) {
          final procName = first.body.trim();
          final argsRaw = second.body.trim();
          final argsNorm = argsRaw.isEmpty
              ? ''
              : _normalizeCourseLatex(
                  argsRaw,
                  enableReactionArrows: enableReactionArrows,
                  forPreview: forPreview,
                  depth: depth + 1,
                  macroDepth: macroDepth + 1,
                );
          out.write(
            argsNorm.isEmpty
                ? '{\\text{$procName}()}'
                : '{\\text{$procName}\\left($argsNorm\\right)}',
          );
          cursor = second.end;
          continue;
        }
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'genfrac') {
      final parsed = _normalizeGenfrac(
        source,
        end,
        enableReactionArrows: enableReactionArrows,
        forPreview: forPreview,
        depth: depth,
        macroDepth: macroDepth,
      );
      if (parsed != null) {
        out.write(parsed.replacement ?? source.substring(cursor, parsed.end));
        cursor = parsed.end;
      } else {
        out.write(command[0]);
        cursor = end;
      }
      continue;
    }
    if (name == 'textfrak') {
      final first = _argument(source, end);
      if (first != null) {
        if (macroDepth >= _maxCourseDepth ||
            _hasUnescapedPercentOrNewline(first.body)) {
          out.write(source.substring(cursor, first.end));
        } else {
          final inner = _normalizeCourseLatex(
            first.body,
            enableReactionArrows: enableReactionArrows,
            forPreview: forPreview,
            depth: depth + 1,
            macroDepth: macroDepth + 1,
          );
          out.write('\\mathfrak{$inner}');
        }
        cursor = first.end;
        continue;
      }
      final bare = _unbracedAsciiLetter.matchAsPrefix(source, end);
      if (bare != null && macroDepth < _maxCourseDepth) {
        out.write('\\mathfrak{${bare[1]!}}');
        cursor = bare.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'llangle' || name == 'rrangle') {
      out.write(name == 'llangle' ? '{⟪}' : '{⟫}');
      cursor = end;
      continue;
    }
    if (_delimSizingCommands.contains(name)) {
      final delim = _readDelimiterToken(source, end);
      if (delim != null && delim.isExtended) {
        out.write(delim.tex!);
        cursor = delim.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'left') {
      final match = leftRights[cursor];
      if (match != null) {
        final hasExtended = match.left.isExtended ||
            match.right.isExtended ||
            match.middles.any((m) => m.delim.isExtended);
        final parts = <String>[
          for (final seg in match.segments)
            _normalizeCourseLatex(
              source.substring(seg.start, seg.end),
              enableReactionArrows: enableReactionArrows,
              forPreview: forPreview,
              depth: depth + 1,
              macroDepth: macroDepth,
            ),
        ];
        if (hasExtended) {
          out.write('{');
          out.write(match.left.tex!);
          out.write(parts[0]);
          for (var i = 0; i < match.middles.length; i++) {
            final midTex = match.middles[i].delim.tex!;
            out.write(midTex.isEmpty ? '{}' : midTex);
            out.write(parts[i + 1]);
          }
          out.write(match.right.tex!);
          out.write('}');
        } else {
          out.write(source.substring(match.leftStart, match.left.end));
          out.write(parts[0]);
          for (var i = 0; i < match.middles.length; i++) {
            final mid = match.middles[i];
            out.write(source.substring(mid.cmdStart, mid.delim.end));
            out.write(parts[i + 1]);
          }
          out.write(source.substring(match.rightStart, match.right.end));
        }
        cursor = match.right.end;
        continue;
      }
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'hspace') {
      final star = RegExp(r'^\s*\*').firstMatch(source.substring(end));
      if (star != null && _argument(source, end + star.end) != null) {
        out.write(r'\hspace');
        cursor = end + star.end;
        continue;
      }
    }
    if (name == 'AA') {
      out.write(r'{\mathring{\mathrm{A}}}');
      cursor = end;
      continue;
    }
    if (name == 'aa') {
      out.write(r'{\mathring{\mathrm{a}}}');
      cursor = end;
      continue;
    }
    if (name == 'r' || name == 'dddot' || name == 'ddddot') {
      final arg = _singleOrBracedArgument(source, end);
      if (arg == null) {
        out.write(command[0]);
        cursor = end;
        continue;
      }
      if (macroDepth >= _maxCourseDepth) {
        out.write(source.substring(cursor, arg.end));
        cursor = arg.end;
        continue;
      }
      final inner = _normalizeCourseLatex(
        arg.body,
        enableReactionArrows: enableReactionArrows,
        forPreview: forPreview,
        depth: depth + 1,
        macroDepth: macroDepth + 1,
      );
      final replacement = switch (name) {
        'r' => '\\mathring{\\mathrm{$inner}}',
        'dddot' => forPreview
            ? '\\overset{\\scriptscriptstyle\\cdots}{$inner}'
            : '\\dot{\\ddot{$inner}}',
        _ => forPreview
            ? '\\overset{\\scriptscriptstyle\\cdots\\!\\cdot}{$inner}'
            : '\\ddot{\\ddot{$inner}}',
      };
      out.write(replacement);
      cursor = arg.end;
      continue;
    }
    final zeroArg = _zeroArgCourseMacro(
      source,
      name,
      end,
      forPreview: forPreview,
    );
    if (zeroArg != null) {
      out.write(zeroArg);
      cursor = end;
      continue;
    }
    if (_extendedMathOperators.contains(name)) {
      out.write('\\operatorname{$name}');
      cursor = end;
      continue;
    }
    if (!_argCommands.contains(name)) {
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (name == 'nicefrac' || name == 'sfrac') {
      final opt = readTexArgument(source, end, optional: true);
      final a1 = _argument(source, opt?.end ?? end);
      final a2 = a1 == null ? null : _argument(source, a1.end);
      if (opt != null ||
          a1 == null ||
          a2 == null ||
          a1.body.trim().isEmpty ||
          a2.body.trim().isEmpty) {
        final consumed = a2?.end ?? a1?.end ?? opt?.end ?? end;
        out.write(source.substring(cursor, consumed));
        cursor = consumed;
        continue;
      }
      final n1 = _normalizeCourseLatex(
        a1.body,
        enableReactionArrows: enableReactionArrows,
        forPreview: forPreview,
        depth: depth + 1,
        macroDepth: macroDepth,
      );
      final n2 = _normalizeCourseLatex(
        a2.body,
        enableReactionArrows: enableReactionArrows,
        forPreview: forPreview,
        depth: depth + 1,
        macroDepth: macroDepth,
      );
      out.write('{\\frac{$n1}{$n2}}');
      cursor = a2.end;
      continue;
    }
    if (name == 'unit') {
      final opt = readTexArgument(source, end, optional: true);
      if (opt != null) {
        final uArg = _argument(source, opt.end);
        final rep = uArg == null
            ? null
            : _normalizeUnitsStyUnit(opt.body, uArg.body);
        final consumed = uArg?.end ?? opt.end;
        out.write(rep ?? source.substring(cursor, consumed));
        cursor = consumed;
        continue;
      }
    }
    if (name == 'unitfrac') {
      final opt = readTexArgument(source, end, optional: true);
      final a1 = _argument(source, opt?.end ?? end);
      final a2 = a1 == null ? null : _argument(source, a1.end);
      final rep = (a1 == null || a2 == null)
          ? null
          : _normalizeUnitFrac(opt?.body, a1.body, a2.body);
      final consumed = a2?.end ?? a1?.end ?? opt?.end ?? end;
      out.write(rep ?? source.substring(cursor, consumed));
      cursor = consumed;
      continue;
    }
    if (name == 'num' || name == 'si' || name == 'SI' || name == 'qty') {
      final opt = readTexArgument(source, end, optional: true);
      if (opt != null) {
        final a1 = _argument(source, opt.end);
        final a2 = (a1 != null && (name == 'SI' || name == 'qty'))
            ? _argument(source, a1.end)
            : null;
        final consumed = a2?.end ?? a1?.end ?? opt.end;
        out.write(source.substring(cursor, consumed));
        cursor = consumed;
        continue;
      }
    }
    final first = _argument(source, end);
    if (first == null) {
      out.write(command[0]);
      cursor = end;
      continue;
    }
    var consumed = first.end;
    final String? replacement;
    switch (name) {
      case 'label':
        if (!_verbCommand.hasMatch(first.body)) {
          strippedDirective = true;
          cursor = first.end;
          continue;
        }
        replacement = null;
      case 'mathclap' || 'mathllap' || 'mathrlap':
        replacement =
            '{${_normalizeCourseLatex(first.body, enableReactionArrows: enableReactionArrows, forPreview: forPreview, depth: depth + 1, macroDepth: macroDepth + 1)}}';
      case 'ce':
        replacement = _chemicalFormula(first.body, enableReactionArrows);
      case 'num':
        replacement = normalizeSiNumber(first.body);
      case 'ang':
        replacement = normalizeSiAngle(first.body);
      case 'numlist':
        replacement = normalizeSiNumberList(first.body);
      case 'numproduct':
        replacement = normalizeSiNumberProduct(first.body);
      case 'si' || 'unit':
        replacement = normalizeSiUnit(first.body);
      case 'SI' || 'qty':
        final second = _argument(source, first.end);
        consumed = second?.end ?? first.end;
        replacement = second == null
            ? null
            : normalizeSiQuantity(first.body, second.body);
      case 'numrange':
        final second = _argument(source, first.end);
        consumed = second?.end ?? first.end;
        replacement = second == null
            ? null
            : normalizeSiNumberRange(first.body, second.body);
      case 'SIlist' || 'qtylist':
        final second = _argument(source, first.end);
        consumed = second?.end ?? first.end;
        replacement = second == null
            ? null
            : normalizeSiQuantityList(first.body, second.body);
      case 'SIproduct' || 'qtyproduct':
        final second = _argument(source, first.end);
        consumed = second?.end ?? first.end;
        replacement = second == null
            ? null
            : normalizeSiQuantityProduct(first.body, second.body);
      case 'SIrange' || 'qtyrange':
        final second = _argument(source, first.end);
        final third = second == null ? null : _argument(source, second.end);
        consumed = third?.end ?? second?.end ?? first.end;
        replacement = third == null
            ? null
            : normalizeSiQuantityRange(first.body, second!.body, third.body);
      default:
        out.write(command[0]);
        cursor = end;
        continue;
    }
    out.write(replacement ?? source.substring(cursor, consumed));
    cursor = consumed;
  }
  final normalized = out.toString();
  if (strippedDirective) {
    var residual = normalized;
    String next;
    do {
      next = residual.replaceAll(_emptyResidue, '');
      if (next == residual) break;
      residual = next;
    } while (true);
    if (residual.trim().isEmpty) return source;
  }
  return depth == 0 ? _guardOperatorNameArguments(normalized) : normalized;
}

String? _normalizeTextBox(
  String name,
  String body, {
  int depth = 0,
  bool uppercase = false,
  String? original,
}) {
  if (depth > _maxTextBoxDepth) return null;
  final mapped = switch (name) {
    'mbox' || 'hbox' => 'text',
    'emph' || 'textsl' => 'textit',
    'textsc' => 'textrm',
    _ => name,
  };
  final applyUppercase =
      name == 'textsc' ||
      (uppercase && name != 'textnormal' && name != 'textrm' && name != 'texttt');
  final inner = !applyUppercase && !_needsTextBoxRewrite.hasMatch(body)
      ? body
      : _normalizeTextBody(body, depth: depth, uppercase: applyUppercase);
  if (inner == null) return null;
  if (mapped == name && inner == body) return original;
  return '\\$mapped{$inner}';
}

int? _findClosingInlineMath(String body, int start, {required bool display}) {
  for (var i = start + (display ? 2 : 1); i < body.length; i++) {
    final c = body[i];
    if (!display && (c == '\n' || c == '\r')) return null;
    if (c == r'\') {
      final verbEnd = skipProtectedVerbEnd(body, i);
      if (verbEnd != null) {
        i = verbEnd - 1;
        continue;
      }
      i++;
      continue;
    }
    if (display) {
      if (c == r'$' &&
          i + 1 < body.length &&
          body[i + 1] == r'$' &&
          !isOddPrecedingBackslashes(body, i)) {
        return i + 2;
      }
    } else if (c == r'$' &&
        !isOddPrecedingBackslashes(body, i) &&
        !(i + 1 < body.length && body[i + 1] == r'$')) {
      return i + 1;
    }
  }
  return null;
}

int _skipOptionalBracketArg(String source, int start) {
  while (start < source.length && _whitespace.hasMatch(source[start])) {
    start++;
  }
  if (start >= source.length || source[start] != '[') return start;
  var depth = 1;
  for (var i = start + 1; i < source.length; i++) {
    if (source[i] == r'\') {
      final verbEnd = skipProtectedVerbEnd(source, i);
      if (verbEnd != null) {
        i = verbEnd - 1;
        continue;
      }
      i++;
      continue;
    }
    if (source[i] == '[') depth++;
    if (source[i] == ']' && --depth == 0) return i + 1;
  }
  return start;
}

String? _normalizeTextBody(
  String body, {
  required int depth,
  required bool uppercase,
}) {
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < body.length) {
    final ch = body[cursor];
    if (ch == r'\') {
      final verbEnd = skipProtectedVerbEnd(body, cursor);
      if (verbEnd != null) {
        out.write(body.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      if (cursor + 1 < body.length && body[cursor + 1] == '(') {
        var end = cursor + 2;
        var found = false;
        while (end + 1 < body.length) {
          if (body[end] == r'\') {
            final nestedVerb = skipProtectedVerbEnd(body, end);
            if (nestedVerb != null) {
              end = nestedVerb;
              continue;
            }
            if (body[end + 1] == ')' &&
                !isOddPrecedingBackslashes(body, end)) {
              end += 2;
              found = true;
              break;
            }
            end += 2;
            continue;
          }
          end++;
        }
        if (found) {
          out.write(body.substring(cursor, end));
          cursor = end;
          continue;
        }
      }
      final command = _textBoxCommand.matchAsPrefix(body, cursor);
      if (command != null) {
        final cmdName = command[1]!;
        final cmdEnd = command.end;
        if (latexTextBoxCommands.contains(cmdName)) {
          final arg = _argument(body, cmdEnd);
          if (arg != null) {
            final child = _normalizeTextBox(
              cmdName,
              arg.body,
              depth: depth + 1,
              uppercase: uppercase,
              original: body.substring(cursor, arg.end),
            );
            if (child == null) return null;
            out.write(child);
            cursor = arg.end;
            continue;
          }
        }
        if (uppercase &&
            (_preserveFirstArgCommands.contains(cmdName) ||
                _preserveTwoArgCommands.contains(cmdName))) {
          var preserveEnd = _skipOptionalBracketArg(body, cmdEnd);
          final argCount = _preserveTwoArgCommands.contains(cmdName) ? 2 : 1;
          for (var i = 0; i < argCount; i++) {
            final arg = _argument(body, preserveEnd);
            if (arg == null) break;
            preserveEnd = arg.end;
          }
          if (preserveEnd > cmdEnd) {
            out.write(body.substring(cursor, preserveEnd));
            cursor = preserveEnd;
            continue;
          }
        }
        out.write(command[0]!);
        cursor = cmdEnd;
        continue;
      }
    } else if (ch == r'$') {
      final isDisplay = cursor + 1 < body.length && body[cursor + 1] == r'$';
      final close = _findClosingInlineMath(body, cursor, display: isDisplay);
      if (close != null) {
        out.write(body.substring(cursor, close));
        cursor = close;
        continue;
      }
    }
    final codeUnit = ch.codeUnitAt(0);
    if (uppercase && codeUnit >= 97 && codeUnit <= 122) {
      out.writeCharCode(codeUnit - 32);
    } else {
      out.write(ch);
    }
    cursor++;
  }
  return out.toString();
}

({bool present, bool valid, String body, int end}) _optionalBracketArg(
  String source,
  int offset,
) {
  final start = _hSpace.matchAsPrefix(source, offset)!.end;
  if (start >= source.length || source[start] != '[') {
    return (present: false, valid: true, body: '', end: start);
  }
  var braceDepth = 0;
  var bracketDepth = 1;
  for (var i = start + 1; i < source.length; i++) {
    final c = source[i];
    if (c == '\n' || c == '\r') {
      return (present: true, valid: false, body: '', end: start);
    }
    if (c == r'\') {
      i++;
      continue;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth == 0) {
        return (present: true, valid: false, body: '', end: start);
      }
      braceDepth--;
    } else if (c == '[' && braceDepth == 0) {
      bracketDepth++;
    } else if (c == ']' && braceDepth == 0) {
      bracketDepth--;
      if (bracketDepth == 0) {
        return (
          present: true,
          valid: true,
          body: source.substring(start + 1, i),
          end: i + 1,
        );
      }
    }
  }
  return (present: true, valid: false, body: '', end: start);
}

bool _hasTopLevelAdditiveOp(String inner) {
  var braceDepth = 0;
  var parenDepth = 0;
  var bracketDepth = 0;
  var hasOperand = false;
  var afterScript = false;
  var i = 0;
  while (i < inner.length) {
    final c = inner[i];
    if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
      i++;
      continue;
    }
    if (c == r'\') {
      final m = _commandPattern.matchAsPrefix(inner, i);
      if (m == null) {
        i++;
        continue;
      }
      final name = m[1]!;
      if (name == 'pm' || name == 'mp') {
        if (braceDepth == 0 &&
            parenDepth == 0 &&
            bracketDepth == 0 &&
            hasOperand &&
            !afterScript) {
          return true;
        }
        afterScript = false;
      } else if (const {
        ',',
        ';',
        ':',
        ' ',
        '!',
        'quad',
        'qquad',
        'thinspace',
        'medspace',
        'thickspace',
        'left',
        'right',
      }.contains(name)) {
        // Ignore spacing and delimiter sizing tokens when tracking operands.
      } else {
        hasOperand = true;
        afterScript = false;
      }
      i = m.end;
      continue;
    }
    if (c == '{') {
      braceDepth++;
      afterScript = false;
    } else if (c == '}') {
      if (braceDepth > 0) braceDepth--;
      hasOperand = true;
      afterScript = false;
    } else if (c == '(') {
      parenDepth++;
      afterScript = false;
    } else if (c == ')') {
      if (parenDepth > 0) parenDepth--;
      hasOperand = true;
      afterScript = false;
    } else if (c == '[') {
      bracketDepth++;
      afterScript = false;
    } else if (c == ']') {
      if (bracketDepth > 0) bracketDepth--;
      hasOperand = true;
      afterScript = false;
    } else if (c == '^' || c == '_') {
      afterScript = true;
    } else if (c == '+' || c == '-' || c == '−') {
      if (braceDepth == 0 &&
          parenDepth == 0 &&
          bracketDepth == 0 &&
          hasOperand &&
          !afterScript) {
        return true;
      }
      afterScript = false;
    } else {
      hasOperand = true;
      afterScript = false;
    }
    i++;
  }
  return false;
}

({String text, int end})? _expandSideset(
  String source,
  int end, {
  required bool enableReactionArrows,
  required bool forPreview,
  required int depth,
  required int macroDepth,
}) {
  final pre = _argument(source, end);
  if (pre == null) return null;
  final post = _argument(source, pre.end);
  if (post == null) return null;
  final preNorm = _normalizeSidesetScripts(
    pre.body,
    enableReactionArrows: enableReactionArrows,
    forPreview: forPreview,
    depth: depth + 1,
    macroDepth: macroDepth,
  );
  final postNorm = _normalizeSidesetScripts(
    post.body,
    enableReactionArrows: enableReactionArrows,
    forPreview: forPreview,
    depth: depth + 1,
    macroDepth: macroDepth,
  );
  if (preNorm == null || postNorm == null) return null;

  var opPos = post.end;
  while (opPos < source.length && _whitespace.hasMatch(source[opPos])) {
    opPos++;
  }
  if (opPos >= source.length) return null;

  String opName;
  int opEnd;
  if (source[opPos] == '{') {
    final opArg = _argument(source, opPos);
    if (opArg == null) return null;
    final trimmed = opArg.body.trim();
    final m = _alphaCmd.matchAsPrefix(trimmed);
    if (m == null || m.end != trimmed.length) return null;
    opName = trimmed.substring(1);
    opEnd = opArg.end;
  } else {
    final m = _alphaCmd.matchAsPrefix(source, opPos);
    if (m == null) return null;
    opName = m[0]!.substring(1);
    opEnd = m.end;
  }
  if (!_sidesetBigOps.contains(opName)) return null;

  final opTex = switch (opName) {
    'ointclockwise' || 'varointclockwise' => r'\mathop{∲}',
    'ointctrclockwise' || 'varointctrclockwise' => r'\mathop{∳}',
    'iiiint' => forPreview ? r'\iint\!\iint' : r'\mathop{⨌}',
    'idotsint' => r'\int\!\cdots\!\int',
    _ => '\\$opName',
  };
  final hasTrailing =
      _limitsAfterOp.matchAsPrefix(source, opEnd) != null ||
      _scriptAfterOp.matchAsPrefix(source, opEnd) != null;

  final String text;
  if (preNorm.isEmpty && postNorm.isEmpty) {
    text =
        _zeroArgCourseMacro(source, opName, opEnd, forPreview: forPreview) ??
        (hasTrailing ? opTex : '{$opTex}');
  } else if (preNorm.isEmpty) {
    final core = '\\mathop{{{$opTex}$postNorm}}';
    text = hasTrailing ? core : '{$core}';
  } else {
    final core = postNorm.isEmpty
        ? '\\mathop{$opTex}'
        : '\\mathop{{{$opTex}$postNorm}}';
    text = hasTrailing ? '{}$preNorm$core' : '{{}$preNorm{$core}}';
  }
  return (text: text, end: opEnd);
}

String? _normalizeSidesetScripts(
  String raw, {
  required bool enableReactionArrows,
  required bool forPreview,
  required int depth,
  required int macroDepth,
}) {
  String? sub;
  String? sup;
  var i = 0;
  while (i < raw.length) {
    while (i < raw.length && _whitespace.hasMatch(raw[i])) {
      i++;
    }
    if (i >= raw.length) break;
    final c = raw[i];
    if (c == "'") {
      if (sup != null) return null;
      var count = 0;
      while (i < raw.length && raw[i] == "'") {
        count++;
        i++;
      }
      if (count > 4) return null;
      sup = switch (count) {
        1 => r'\prime',
        2 => '″',
        3 => '‴',
        _ => '⁗',
      };
      continue;
    }
    if (c == '_' || c == '^') {
      final isSub = c == '_';
      if (isSub ? sub != null : sup != null) return null;
      i++;
      while (i < raw.length && _whitespace.hasMatch(raw[i])) {
        i++;
      }
      if (i >= raw.length) return null;
      String token;
      if (raw[i] == '{') {
        final arg = _argument(raw, i);
        if (arg == null) return null;
        token = arg.body;
        i = arg.end;
      } else if (raw[i] == r'\') {
        final m = _commandPattern.matchAsPrefix(raw, i);
        if (m == null) return null;
        token = m[0]!;
        i = m.end;
      } else {
        final ch = raw[i];
        if (ch == '}' || ch == '_' || ch == '^' || ch == '%') return null;
        token = ch;
        i++;
      }
      final norm = _normalizeCourseLatex(
        token.trim(),
        enableReactionArrows: enableReactionArrows,
        forPreview: forPreview,
        depth: depth,
        macroDepth: macroDepth,
      );
      if (norm.trim().isEmpty) return null;
      if (isSub) {
        sub = norm;
      } else {
        sup = norm;
      }
      continue;
    }
    return null;
  }
  return [
    if (sub != null) '_{$sub}',
    if (sup != null) '^{$sup}',
  ].join();
}

bool _isValidProcName(String raw) {
  final name = raw.trim();
  if (name.isEmpty || name.length > 128) return false;
  var braceDepth = 0;
  for (var i = 0; i < name.length; i++) {
    final code = name.codeUnitAt(i);
    if (code < 32 || code == 127) return false;
    final c = name[i];
    if (c == r'\') {
      if (i + 1 >= name.length) return false;
      final next = name[i + 1];
      if (next != '_' && next != '&' && next != ' ') {
        return false;
      }
      i++;
      continue;
    }
    if (c == r'$' ||
        c == '%' ||
        c == '#' ||
        c == '&' ||
        c == '_' ||
        c == '^' ||
        c == '~') {
      return false;
    }
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth == 0) return false;
      braceDepth--;
    }
  }
  return braceDepth == 0;
}

({String? replacement, int end})? _normalizeGenfrac(
  String source,
  int start, {
  required bool enableReactionArrows,
  required bool forPreview,
  required int depth,
  required int macroDepth,
}) {
  final args = <({String body, int end})>[];
  var pos = start;
  for (var i = 0; i < 6; i++) {
    final arg = _genfracArg(source, pos);
    if (arg == null) return null;
    args.add(arg);
    pos = arg.end;
  }
  final left = _normalizeGenfracDelim(args[0].body);
  final right = _normalizeGenfracDelim(args[1].body);
  final barKind = _classifyGenfracBar(args[2].body);
  final styleCmd = _genfracStyleCommand(args[3].body);
  if (left == null || right == null || barKind == null || styleCmd == null) {
    return (replacement: null, end: pos);
  }
  final numer = _normalizeCourseLatex(
    args[4].body,
    enableReactionArrows: enableReactionArrows,
    forPreview: forPreview,
    depth: depth + 1,
    macroDepth: macroDepth,
  );
  final denom = _normalizeCourseLatex(
    args[5].body,
    enableReactionArrows: enableReactionArrows,
    forPreview: forPreview,
    depth: depth + 1,
    macroDepth: macroDepth,
  );
  final String core;
  if (barKind == 'bar') {
    final frac = styleCmd == r'\displaystyle '
        ? '\\dfrac{$numer}{$denom}'
        : styleCmd == r'\textstyle '
            ? '\\tfrac{$numer}{$denom}'
            : styleCmd.isEmpty
                ? '\\frac{$numer}{$denom}'
                : '{$styleCmd\\frac{$numer}{$denom}}';
    core = left == '.' && right == '.'
        ? '{$frac}'
        : '{\\left$left $frac \\right$right}';
  } else if (left == '(' && right == ')') {
    core = styleCmd == r'\displaystyle '
        ? '{\\dbinom{$numer}{$denom}}'
        : styleCmd == r'\textstyle '
            ? '{\\tbinom{$numer}{$denom}}'
            : '{$styleCmd\\binom{$numer}{$denom}}';
  } else if (left == r'\{' && right == r'\}') {
    core = '{$styleCmd{{$numer} \\brace {$denom}}}';
  } else if (left == '[' && right == ']') {
    core = '{$styleCmd{{$numer} \\brack {$denom}}}';
  } else if (left == '.' && right == '.') {
    core = '{$styleCmd{{$numer} \\atop {$denom}}}';
  } else {
    core = '{$styleCmd\\left$left {{$numer} \\atop {$denom}} \\right$right}';
  }
  return (replacement: core, end: pos);
}

({String body, int end})? _genfracArg(String source, int start) {
  while (start < source.length && _whitespace.hasMatch(source[start])) {
    start++;
  }
  if (start >= source.length) return null;
  final ch = source[start];
  if (ch == '{') return _argument(source, start);
  if (ch == '}') return null;
  if (ch == r'\') {
    final cmd = _commandPattern.matchAsPrefix(source, start);
    if (cmd == null) return null;
    return (body: cmd[0]!, end: cmd.end);
  }
  final unit = ch.codeUnitAt(0);
  if (unit >= 0xD800 && unit <= 0xDBFF && start + 1 < source.length) {
    final next = source.codeUnitAt(start + 1);
    if (next >= 0xDC00 && next <= 0xDFFF) {
      return (body: source.substring(start, start + 2), end: start + 2);
    }
  }
  return (body: ch, end: start + 1);
}

String? _normalizeGenfracDelim(String raw) {
  final d = raw.trim();
  if (d.isEmpty || d == '.') return '.';
  return const {
    '(': '(',
    ')': ')',
    '[': '[',
    ']': ']',
    '|': '|',
    '/': '/',
    r'\backslash': r'\backslash',
    r'\{': r'\{',
    r'\}': r'\}',
    r'\lbrace': r'\{',
    r'\rbrace': r'\}',
    r'\lbrack': '[',
    r'\rbrack': ']',
    r'\vert': '|',
    r'\Vert': r'\|',
    r'\lvert': '|',
    r'\rvert': '|',
    r'\|': r'\|',
    r'\lVert': r'\|',
    r'\rVert': r'\|',
    '‖': r'\|',
    r'\langle': r'\langle',
    '⟨': r'\langle',
    r'\rangle': r'\rangle',
    '⟩': r'\rangle',
    r'\lfloor': r'\lfloor',
    '⌊': r'\lfloor',
    r'\rfloor': r'\rfloor',
    '⌋': r'\rfloor',
    r'\lceil': r'\lceil',
    '⌈': r'\lceil',
    r'\rceil': r'\rceil',
    '⌉': r'\rceil',
  }[d];
}

String? _classifyGenfracBar(String raw) {
  final b = raw.trim();
  if (b.isEmpty) return 'bar';
  final match = _genfracSizePattern.firstMatch(b);
  if (match == null) return null;
  final value = double.tryParse(match[1]!);
  if (value == null || !value.isFinite || value < 0) return null;
  return value == 0 ? 'zero' : 'bar';
}

String? _genfracStyleCommand(String raw) => switch (raw.trim()) {
  '' => '',
  '0' => r'\displaystyle ',
  '1' => r'\textstyle ',
  '2' => r'\scriptstyle ',
  '3' => r'\scriptscriptstyle ',
  _ => null,
};

typedef _DelimiterToken = ({String? tex, bool isExtended, int end});
typedef _MiddleToken = ({int cmdStart, _DelimiterToken delim});
typedef _Span = ({int start, int end});
typedef _LeftRightMatch = ({
  int leftStart,
  _DelimiterToken left,
  List<_MiddleToken> middles,
  List<_Span> segments,
  int rightStart,
  _DelimiterToken right,
});

_DelimiterToken? _classifyDelimiter(String token, int end) {
  final extended = _extendedDelimiters[token];
  if (extended != null) return (tex: extended, isExtended: true, end: end);
  if (token == '.') return (tex: '', isExtended: false, end: end);
  if (token == '<' || token == r'\lt') {
    return (tex: r'{\langle}', isExtended: false, end: end);
  }
  if (token == '>' || token == r'\gt') {
    return (tex: r'{\rangle}', isExtended: false, end: end);
  }
  if (_standardDelimiters.contains(token)) {
    return (tex: '{$token}', isExtended: false, end: end);
  }
  return (tex: null, isExtended: false, end: end);
}

_DelimiterToken? _readDelimiterToken(String source, int start) {
  var pos = start;
  while (pos < source.length && _whitespace.hasMatch(source[pos])) {
    pos++;
  }
  if (pos >= source.length) return null;
  if (source[pos] == '{') {
    final arg = _argument(source, pos);
    if (arg == null) return null;
    final trimmed = arg.body.trim();
    if (trimmed.isEmpty) return (tex: null, isExtended: false, end: arg.end);
    final cmd = _commandPattern.matchAsPrefix(trimmed, 0);
    if (cmd != null) {
      return cmd.end == trimmed.length
          ? _classifyDelimiter(cmd[0]!, arg.end)
          : (tex: null, isExtended: false, end: arg.end);
    }
    final runes = trimmed.runes;
    if (runes.length != 1) return (tex: null, isExtended: false, end: arg.end);
    return _classifyDelimiter(String.fromCharCode(runes.first), arg.end);
  }
  if (source[pos] == r'\') {
    final cmd = _commandPattern.matchAsPrefix(source, pos);
    if (cmd == null) return null;
    return _classifyDelimiter(cmd[0]!, cmd.end);
  }
  final rune = source.substring(pos).runes.first;
  final ch = String.fromCharCode(rune);
  return _classifyDelimiter(ch, pos + ch.length);
}

class _OpenLeft {
  _OpenLeft(this.leftStart, this.left, this.braceDepth, this.segStart);
  final int leftStart;
  final _DelimiterToken? left;
  final int braceDepth;
  int segStart;
  bool invalid = false;
  final middles = <_MiddleToken>[];
  final segments = <_Span>[];
}

// Single O(N) pass matching \left...\middle...\right pairs outside \verb and text arguments.
Map<int, _LeftRightMatch> _scanLeftRights(String source) {
  final matches = <int, _LeftRightMatch>{};
  final stack = <_OpenLeft>[];
  var braceDepth = 0;
  var pos = 0;
  while (pos < source.length) {
    final ch = source[pos];
    if (ch == '{') {
      braceDepth++;
      pos++;
      continue;
    }
    if (ch == '}') {
      while (stack.isNotEmpty && stack.last.braceDepth >= braceDepth) {
        stack.removeLast();
      }
      if (braceDepth > 0) braceDepth--;
      pos++;
      continue;
    }
    if (ch != r'\') {
      pos++;
      continue;
    }
    final cmd = _commandPattern.matchAsPrefix(source, pos);
    if (cmd == null) {
      pos++;
      continue;
    }
    final name = cmd[1]!;
    final cmdEnd = cmd.end;
    if (name == 'verb') {
      pos = skipProtectedVerbEnd(source, pos) ?? cmdEnd;
      continue;
    }
    if (_literalCommands.contains(name)) {
      pos = _argument(source, cmdEnd)?.end ?? cmdEnd;
      continue;
    }
    if (name == 'left') {
      final delim = _readDelimiterToken(source, cmdEnd);
      if (delim == null) {
        stack.add(_OpenLeft(pos, null, braceDepth, cmdEnd)..invalid = true);
        pos = cmdEnd;
      } else {
        final open = _OpenLeft(pos, delim, braceDepth, delim.end);
        if (delim.tex == null) open.invalid = true;
        stack.add(open);
        pos = delim.end;
      }
      continue;
    }
    if (name == 'middle') {
      final delim = _readDelimiterToken(source, cmdEnd);
      if (stack.isNotEmpty) {
        final top = stack.last;
        if (top.braceDepth != braceDepth || delim == null || delim.tex == null) {
          top.invalid = true;
        } else if (!top.invalid) {
          top.segments.add((start: top.segStart, end: pos));
          top.middles.add((cmdStart: pos, delim: delim));
          top.segStart = delim.end;
        }
      }
      pos = delim?.end ?? cmdEnd;
      continue;
    }
    if (name == 'right') {
      final delim = _readDelimiterToken(source, cmdEnd);
      if (stack.isNotEmpty && stack.last.braceDepth == braceDepth) {
        final open = stack.removeLast();
        if (!open.invalid &&
            open.left != null &&
            open.left!.tex != null &&
            delim != null &&
            delim.tex != null) {
          open.segments.add((start: open.segStart, end: pos));
          matches[open.leftStart] = (
            leftStart: open.leftStart,
            left: open.left!,
            middles: open.middles,
            segments: open.segments,
            rightStart: pos,
            right: delim,
          );
        }
      }
      pos = delim?.end ?? cmdEnd;
      continue;
    }
    pos = cmdEnd;
  }
  return matches;
}

String _normalizeTextAccents(String text, [int depth = 0]) {
  if (depth > 32 || !text.contains(r'\')) return text;
  final out = StringBuffer();
  var cursor = 0;
  var changed = false;
  while (cursor < text.length) {
    if (text[cursor] != r'\') {
      out.write(text[cursor++]);
      continue;
    }
    final command = _commandPattern.matchAsPrefix(text, cursor);
    if (command == null) {
      out.write(text[cursor++]);
      continue;
    }
    final name = command[1]!;
    if (name == r'\') {
      out.write(command[0]);
      cursor = command.end;
      continue;
    }
    if (name == 'verb') {
      final verbEnd = skipProtectedVerbEnd(text, cursor);
      if (verbEnd != null) {
        out.write(text.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
    }
    if (name == 'texttt') {
      final arg = _argument(text, command.end);
      if (arg != null) {
        out.write(text.substring(cursor, arg.end));
        cursor = arg.end;
        continue;
      }
    }
    if (_argCommands.contains(name)) {
      var pos = command.end;
      if (_optionalArgCommands.contains(name)) {
        final opt = readTexArgument(text, pos, optional: true);
        if (opt != null) pos = opt.end;
      }
      final first = _argument(text, pos);
      if (first != null) {
        pos = first.end;
        if (_twoArgCommands.contains(name)) {
          final second = _argument(text, pos);
          if (second != null) pos = second.end;
        }
      }
      out.write(text.substring(cursor, pos));
      cursor = pos;
      continue;
    }
    if (name == 'AA') {
      out.write(r'{\r{A}}');
      changed = true;
      cursor = command.end;
      continue;
    }
    if (name == 'aa') {
      out.write(r'{\r{a}}');
      changed = true;
      cursor = command.end;
      continue;
    }
    if (_textMacroNames.contains(name)) {
      final nested = _argument(text, command.end);
      if (nested != null) {
        final inner = _normalizeTextAccents(nested.body, depth + 1);
        if (inner != nested.body) changed = true;
        out.write('\\$name{$inner}');
        cursor = nested.end;
        continue;
      }
    }
    out.write(command[0]);
    cursor = command.end;
  }
  return changed ? out.toString() : text;
}

({String body, int end})? _singleOrBracedArgument(
  String source,
  int start, [
  int chainDepth = 0,
]) {
  final pos = _leadingSpace.matchAsPrefix(source, start)!.end;
  if (pos >= source.length) return null;
  final char = source[pos];
  if (char == '{') return _argument(source, pos);
  if (char == r'\') {
    final command = _commandPattern.matchAsPrefix(source, pos);
    if (command == null) return null;
    final name = command[1]!;
    if (name.length == 1 && !RegExp(r'[A-Za-z]').hasMatch(name)) {
      return null;
    }
    if (_accentArgDisallowedCommands.contains(name)) return null;
    if (_accentPrefixModifiers.contains(name) && chainDepth < 8) {
      final nested = _singleOrBracedArgument(
        source,
        command.end,
        chainDepth + 1,
      );
      if (nested == null) return null;
      return (body: source.substring(pos, nested.end), end: nested.end);
    }
    return (body: command[0]!, end: command.end);
  }
  if ('}&#%^_'.contains(char)) return null;
  final codeUnit = source.codeUnitAt(pos);
  final step = (codeUnit >= 0xd800 &&
          codeUnit <= 0xdbff &&
          pos + 1 < source.length &&
          source.codeUnitAt(pos + 1) >= 0xdc00 &&
          source.codeUnitAt(pos + 1) <= 0xdfff)
      ? 2
      : 1;
  return (body: source.substring(pos, pos + step), end: pos + step);
}

({String body, int end})? _argument(String source, int start) {
  while (start < source.length && _whitespace.hasMatch(source[start])) {
    start++;
  }
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var i = start + 1; i < source.length; i++) {
    if (source[i] == r'\') {
      final verbEnd = skipProtectedVerbEnd(source, i);
      if (verbEnd != null) {
        i = verbEnd - 1;
        continue;
      }
      i++;
      continue;
    }
    if (source[i] == '{') depth++;
    if (source[i] == '}' && --depth == 0) {
      return (body: source.substring(start + 1, i), end: i + 1);
    }
  }
  return null;
}

String calligraphicCapitals(String value) {
  if (!RegExp(r'^[A-Z]+$').hasMatch(value)) {
    throw const FormatException('Unsupported calligraphic symbol');
  }
  const legacy = {
    'B': 'ℬ',
    'E': 'ℰ',
    'F': 'ℱ',
    'H': 'ℋ',
    'I': 'ℐ',
    'L': 'ℒ',
    'M': 'ℳ',
    'R': 'ℛ',
  };
  return value
      .split('')
      .map(
        (letter) =>
            legacy[letter] ??
            String.fromCharCode(0x1d49c + letter.codeUnitAt(0) - 65),
      )
      .join();
}

// A bounded mhchem subset. Bare counts remain subscripts; charge magnitude uses ^.
const _phaseTagPattern =
    r'(?:aq|cr|cd|fl|lc|vit|am|sln|ads|mon|pol|'
    r'sat\.?|conc\.?|dil\.?|'
    r'graphite|diamond|white|red|rhombic|monoclinic|'
    r's|l|g)';
final _simplePhaseState = RegExp('^$_phaseTagPattern\$');
final _paramPhaseState = RegExp('^($_phaseTagPattern),\\s*(.+)\$');
final _phasePrefixAttempt = RegExp('^$_phaseTagPattern\\s*,');
final _phaseDegree = RegExp(
  r'\^(?:\{\\circ\}|\\circ)(?:[ \t]*(?=[CFK]\b))?|°',
);
final _phaseWhitespace = RegExp(r'\s+');
final _phaseTimes = RegExp(r'\\times(?![A-Za-z])[ \t]*');
final _phaseCdot = RegExp(r'\\cdot(?![A-Za-z])[ \t]*');
final _phaseExponent = RegExp(
  r'\^(?:\{([+-]?\d{1,2})\}|([+-]?\d{1,2})(?!\d))',
);
final _phaseSubscript = RegExp(r'_(?:\{([A-Za-z0-9]{1,4})\}|([A-Za-z0-9]))');
final _phaseLiteral = RegExp(r'[A-Za-z0-9.,=/+-]+');
final _phaseAsciiAlnum = RegExp(r'[A-Za-z0-9]');
final _phaseAsciiLetter = RegExp(r'[A-Za-z]');
final _phaseBadEdge = RegExp(r'^[/,*·=]|[/,*·=]$');

String? _convertPhaseParam(String raw) {
  final trimmed = raw.trim();
  if (trimmed.isEmpty ||
      trimmed.length > 48 ||
      trimmed.contains('//') ||
      _phaseBadEdge.hasMatch(trimmed)) {
    return null;
  }
  final out = StringBuffer();
  var cursor = 0;
  var prevBinaryOp = false;
  var hasOperand = false;
  while (cursor < trimmed.length) {
    final degree = _phaseDegree.matchAsPrefix(trimmed, cursor);
    if (degree != null) {
      out.write(r'^{\circ}');
      cursor = degree.end;
      prevBinaryOp = false;
      hasOperand = true;
      continue;
    }
    final ws = _phaseWhitespace.matchAsPrefix(trimmed, cursor);
    if (ws != null) {
      out.write(r'\ ');
      cursor = ws.end;
      continue;
    }
    final times = _phaseTimes.matchAsPrefix(trimmed, cursor);
    if (times != null) {
      if (!hasOperand || prevBinaryOp || times.end >= trimmed.length) {
        return null;
      }
      out.write(r'\times ');
      cursor = times.end;
      prevBinaryOp = true;
      continue;
    }
    final cdot = _phaseCdot.matchAsPrefix(trimmed, cursor);
    if (cdot != null) {
      if (!hasOperand || prevBinaryOp || cdot.end >= trimmed.length) {
        return null;
      }
      out.write(r'\cdot ');
      cursor = cdot.end;
      prevBinaryOp = true;
      continue;
    }
    final ch = trimmed[cursor];
    if (ch == r'\') return null;
    if (ch == '*' || ch == '·') {
      if (!hasOperand || prevBinaryOp || cursor + 1 >= trimmed.length) {
        return null;
      }
      out.write(r'\cdot ');
      cursor++;
      prevBinaryOp = true;
      continue;
    }
    final exp = _phaseExponent.matchAsPrefix(trimmed, cursor);
    if (exp != null) {
      if (cursor == 0 ||
          !_phaseAsciiAlnum.hasMatch(trimmed[cursor - 1]) ||
          (exp.end < trimmed.length && trimmed[exp.end] == '^')) {
        return null;
      }
      out.write('^{${exp[1] ?? exp[2]}}');
      cursor = exp.end;
      prevBinaryOp = false;
      hasOperand = true;
      continue;
    }
    final sub = _phaseSubscript.matchAsPrefix(trimmed, cursor);
    if (sub != null) {
      if (cursor == 0 ||
          !_phaseAsciiLetter.hasMatch(trimmed[cursor - 1]) ||
          (sub.end < trimmed.length && trimmed[sub.end] == '_')) {
        return null;
      }
      out.write('_{${sub[1] ?? sub[2]}}');
      cursor = sub.end;
      prevBinaryOp = false;
      hasOperand = true;
      continue;
    }
    final lit = _phaseLiteral.matchAsPrefix(trimmed, cursor);
    if (lit != null) {
      out.write(lit[0]);
      cursor = lit.end;
      prevBinaryOp = false;
      hasOperand = true;
      continue;
    }
    return null;
  }
  if (prevBinaryOp) return null;
  return out.toString();
}

String? _chemicalSpecies(String source) {
  var value = source.trim(), suffix = '';
  final gas = RegExp(r'\s+([v^])$').firstMatch(value);
  if (gas != null) {
    suffix = gas[1] == 'v' ? r'\downarrow' : r'\uparrow';
    value = value.substring(0, gas.start).trim();
  }
  if (value.endsWith(')')) {
    final open = value.lastIndexOf('(');
    if (open >= 0) {
      final inner = value.substring(open + 1, value.length - 1);
      if (_simplePhaseState.hasMatch(inner)) {
        if (open == 0) return null;
        suffix = '\\mathrm{($inner)}$suffix';
        value = value.substring(0, open);
      } else if (_paramPhaseState.firstMatch(inner) case final pm?) {
        if (open == 0) return null;
        final convertedParam = _convertPhaseParam(pm[2]!);
        if (convertedParam == null) return null;
        suffix = '\\mathrm{(${pm[1]},\\ $convertedParam)}$suffix';
        value = value.substring(0, open);
      } else if (_phasePrefixAttempt.hasMatch(inner)) {
        return null;
      }
    }
  }
  var radical = '';
  final dot = RegExp(r'\^(?:\{\.\}|\.)$').firstMatch(value);
  if (dot != null) {
    radical = r'{\bullet}';
    value = value.substring(0, dot.start);
  }
  var charge = '';
  if (radical.isEmpty) {
    final ion = RegExp(r'(?:\^(?:\{(\d{0,3}[+-])\}|(\d{0,3}[+-]))|([+-]))$')
        .firstMatch(value);
    if (ion != null) {
      charge = '^{${ion[1] ?? ion[2] ?? ion[3]}}';
      value = value.substring(0, ion.start);
    }
  }
  final coefficient = RegExp(r'^(\d+\/\d+|\d+(?:\.\d+)?)\s*').firstMatch(value);
  var prefix = coefficient?[1] ?? '';
  if (prefix.contains('/')) {
    final parts = prefix.split('/');
    if (!RegExp(r'[1-9]').hasMatch(parts[1])) return null;
    prefix = '\\frac{${parts[0]}}{${parts[1]}}\\,';
  }
  var rest = value.substring(coefficient?.end ?? 0);
  var preSup = '';
  var preSub = '';
  for (var i = 0; i < 2; i++) {
    final match = _isotopePrescript.matchAsPrefix(rest);
    if (match == null) break;
    if (match[1] != null) {
      if (preSup.isNotEmpty) return null;
      preSup = match[2] ?? match[3]!;
    } else {
      if (preSub.isNotEmpty) return null;
      preSub = match[5] ?? match[6]!;
    }
    rest = rest.substring(match.end);
  }
  final hasPrescript = preSup.isNotEmpty || preSub.isNotEmpty;
  final prescript = hasPrescript
      ? '{}${preSup.isNotEmpty ? '^{$preSup}' : ''}${preSub.isNotEmpty ? '_{$preSub}' : ''}'
      : '';
  final ({String tex, bool endsWithOxidation})? parsed =
      hasPrescript && rest == 'n'
      ? (tex: 'n', endsWithOxidation: false)
      : _chemicalSpeciesBody(rest);
  if (parsed == null) return null;
  if ((charge.isNotEmpty || radical.isNotEmpty) && parsed.endsWithOxidation) {
    return null;
  }
  return hasPrescript
      ? '$prefix$prescript\\mathrm{${parsed.tex}}$charge$radical$suffix'
      : '\\mathrm{$prefix${parsed.tex}$charge}$radical$suffix';
}

final _isotopePrescript = RegExp(
  r'^(?:(\^)(?:\{([A-Za-z0-9+\-]{1,6})\}|([0-9]{1,4}))|(_)(?:\{([+-]?[0-9]{1,3})\}|([+-]?[0-9]{1,3})))',
);
final _elementSymbol = RegExp(r'[A-Z][a-z]?|e');
final _atomCount = RegExp(r'\d+');
final _oxidationState = RegExp(
  r'\^\{([+-]?(?:VIII|VII|VI|IV|IX|III|II|I|V)|0)\}',
);
final _stereoPrefix = RegExp(r'^(cis|trans|sec|tert)-(?=[A-Z(\[])');

({String tex, bool endsWithOxidation})? _chemicalSpeciesBody(String value) {
  final result = StringBuffer();
  final closingBrackets = <String>[];
  var canEndGroup = false;
  var canAttachOxidation = false;
  var hasAtomCount = false;
  var lastAtomHasOxidation = false;
  var cursor = 0;
  final stereo = _stereoPrefix.firstMatch(value);
  if (stereo != null) {
    result.write('\\mathit{${stereo[1]}}-');
    cursor = stereo.end;
  }
  while (cursor < value.length) {
    final element = _elementSymbol.matchAsPrefix(value, cursor);
    if (element != null) {
      result.write(element[0]);
      canEndGroup = true;
      canAttachOxidation = element[0] != 'e';
      hasAtomCount = false;
      lastAtomHasOxidation = false;
      cursor = element.end;
      continue;
    }
    if (canAttachOxidation) {
      final ox = _oxidationState.matchAsPrefix(value, cursor);
      if (ox != null) {
        result.write('^{${ox[1]}}');
        canAttachOxidation = false;
        canEndGroup = true;
        lastAtomHasOxidation = true;
        cursor = ox.end;
        continue;
      }
    }
    final count = _atomCount.matchAsPrefix(value, cursor);
    if (count != null && canEndGroup && !hasAtomCount) {
      if (count.end - cursor > 3) return null;
      result.write('_{${count[0]}}');
      hasAtomCount = true;
      cursor = count.end;
      continue;
    }
    final char = value[cursor];
    if (canEndGroup && (char == '-' || char == '=' || char == '#')) {
      result.write(char == '#' ? r'{\equiv}' : char);
      canEndGroup = false;
      canAttachOxidation = false;
      hasAtomCount = false;
      lastAtomHasOxidation = false;
      cursor++;
      continue;
    }
    if (char == '(' || char == '[') {
      if (closingBrackets.length >= 8) return null;
      closingBrackets.add(char == '(' ? ')' : ']');
      canEndGroup = false;
      canAttachOxidation = false;
      hasAtomCount = false;
      lastAtomHasOxidation = false;
    } else if (char == ')' || char == ']') {
      if (!canEndGroup ||
          closingBrackets.isEmpty ||
          closingBrackets.removeLast() != char) {
        return null;
      }
      canAttachOxidation = false;
      hasAtomCount = false;
      lastAtomHasOxidation = false;
    } else {
      return null;
    }
    result.write(char);
    cursor++;
  }
  if (!canEndGroup || closingBrackets.isNotEmpty) return null;
  return (tex: result.toString(), endsWithOxidation: lastAtomHasOxidation);
}

final _whitespace = RegExp(r'\s');

List<String> _splitAdducts(String part) {
  final trimmed = part.trim();
  final decimalPrefix = RegExp(r'^\d+\.\d+\s*[A-Z^_]').matchAsPrefix(trimmed);
  final decimalDot = decimalPrefix == null ? -1 : trimmed.indexOf('.');
  final pieces = <String>[];
  var start = 0;
  var depth = 0;
  for (var i = 0; i < trimmed.length; i++) {
    final ch = trimmed[i];
    if (ch == '{' || ch == '(' || ch == '[') {
      depth++;
    } else if ((ch == '}' || ch == ')' || ch == ']') && depth > 0) {
      depth--;
    } else if (depth == 0) {
      final isAdductSep =
          ch == '*' ||
          ch == '·' ||
          (ch == '.' &&
              i != decimalDot &&
              (i == 0 || (trimmed[i - 1] != '^' && trimmed[i - 1] != '.')));
      if (isAdductSep) {
        pieces.add(trimmed.substring(start, i));
        start = i + 1;
      }
    }
  }
  pieces.add(trimmed.substring(start));
  return pieces;
}

bool _isArrowBoundaryChar(String ch) => ch == '<' || ch == '-' || ch == '=';
bool _isArrowTrailingChar(String ch) => ch == '>' || ch == '-' || ch == '=';

String? _chemicalFormula(String source, bool enableReactionArrows) {
  if (source.length > 4096 || source.trim().isEmpty) return null;
  const arrows = {
    '->': r'\rightarrow',
    '<-': r'\leftarrow',
    '<->': r'\leftrightarrow',
    '<=>': r'\rightleftharpoons',
  };
  const arrowOrder = ['<=>', '<->', '->', '<-'];
  final value = source.trim();
  final parts = <String>[];
  final operators = <int, String>{};
  final stack = <String>[];
  var cursor = 0;
  var i = 0;

  void pushDelimiter(int start, int end, String token, String op) {
    var leftEnd = start;
    while (leftEnd > cursor && _whitespace.hasMatch(value[leftEnd - 1])) {
      leftEnd--;
    }
    parts.add(value.substring(cursor, leftEnd));
    operators[parts.length] = op;
    parts.add(token);
    var next = end;
    while (next < value.length && _whitespace.hasMatch(value[next])) {
      next++;
    }
    cursor = next;
    i = next;
  }

  while (i < value.length) {
    if (parts.length >= 127) return null;
    final ch = value[i];
    if (ch == r'\') {
      i += i + 1 < value.length ? 2 : 1;
      continue;
    }
    if (ch == '{' || ch == '[' || ch == '(') {
      stack.add(
        ch == '{'
            ? '}'
            : ch == '['
            ? ']'
            : ')',
      );
      i++;
      continue;
    }
    if (ch == '}' || ch == ']' || ch == ')') {
      if (stack.isEmpty || stack.removeLast() != ch) return null;
      i++;
      continue;
    }
    if (stack.isNotEmpty) {
      i++;
      continue;
    }

    String? matchedArrow;
    for (final arrow in arrowOrder) {
      if (value.startsWith(arrow, i)) {
        final prevOk = i == 0 || !_isArrowBoundaryChar(value[i - 1]);
        final end = i + arrow.length;
        final nextOk =
            end == value.length || !_isArrowTrailingChar(value[end]);
        if (prevOk && nextOk) {
          matchedArrow = arrow;
          break;
        }
      }
    }
    if (matchedArrow != null) {
      final arrowEnd = i + matchedArrow.length;
      if (enableReactionArrows &&
          arrowEnd < value.length &&
          value[arrowEnd] == '[') {
        final labels = <String>[];
        var condCursor = arrowEnd;
        while (labels.length < 2 && value.startsWith('[', condCursor)) {
          final arg = readTexArgument(value, condCursor, optional: true);
          if (arg == null ||
              arg.body.length > 256 ||
              RegExp(r'\\SI(?![A-Za-z])|[\x00-\x1f\x7f]').hasMatch(arg.body)) {
            return null;
          }
          labels.add(_chemicalSpecies(arg.body) ?? arg.body);
          condCursor = arg.end;
        }
        if (labels.length == 2 && value.startsWith('[', condCursor)) {
          return null;
        }
        if (labels.isNotEmpty) {
          final above = labels.first, below = labels.elementAtOrNull(1) ?? '';
          pushDelimiter(
            i,
            condCursor,
            matchedArrow,
            '\\cearrow{$matchedArrow}{$above}{$below}',
          );
          continue;
        }
      }
      pushDelimiter(i, arrowEnd, matchedArrow, arrows[matchedArrow]!);
      continue;
    }

    if (ch == '+' &&
        i > 0 &&
        _whitespace.hasMatch(value[i - 1]) &&
        i + 1 < value.length &&
        _whitespace.hasMatch(value[i + 1])) {
      pushDelimiter(i, i + 1, '+', '+');
      continue;
    }

    if (ch == '|') {
      if (i > 0 && value[i - 1] == '|') return null;
      if (i + 1 < value.length && value[i + 1] == '|') {
        if (i + 2 < value.length && value[i + 2] == '|') return null;
        pushDelimiter(i, i + 2, '||', r'\,\Vert\,');
      } else {
        pushDelimiter(i, i + 1, '|', r'\,|\,');
      }
      continue;
    }

    if (ch == ',') {
      pushDelimiter(i, i + 1, ',', r',\ ');
      continue;
    }

    i++;
  }
  if (stack.isNotEmpty) return null;
  parts.add(value.substring(cursor));
  if (parts.length > 127) return null;
  final result = <String>[];
  for (var index = 0; index < parts.length; index++) {
    final part = parts[index];
    if (index.isOdd) {
      final op = operators[index];
      if (op == null) return null;
      result.add(op);
    } else {
      if (part.trim().isEmpty) return null;
      final pieces = _splitAdducts(part);
      final converted = <String>[];
      for (final piece in pieces) {
        if (piece.trim().isEmpty) return null;
        final formula = _chemicalSpecies(piece);
        if (formula == null) return null;
        converted.add(formula);
      }
      result.add(converted.join(r'\cdot '));
    }
  }
  return result.join(' ');
}

final _mathtoolsEnvTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _mathtoolsTextCmd = RegExp(
  r'\\(?:text|textrm|textbf|textit|texttt|textsf|textnormal|textup|textmd|textsl|textsc|emph|mbox|hbox)(?![A-Za-z])',
);
final _mathtoolsMatrixName = RegExp(r'^([pbBvV]?)(small)?matrix\*$');
final _mathtoolsAlignOpt = RegExp(r'[ \t]*\[([lcr])\]');
final _mathtoolsAlignStart = RegExp(r'[ \t]*\[');
final _mathtoolsRowBreakOpt = RegExp(
  r'[ \t]*\[[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);

int? _skipVerbOrText(String source, int index) {
  if (source[index] != r'\') return null;
  final verbEnd = skipProtectedVerbEnd(source, index);
  if (verbEnd != null) return verbEnd;
  final textCmd = _mathtoolsTextCmd.matchAsPrefix(source, index);
  if (textCmd != null) {
    final arg = _argument(source, textCmd.end);
    if (arg != null) return arg.end;
  }
  return null;
}

({int bodyEnd, int fullEnd})? _findMatchingEnvEnd(
  String source,
  int contentStart,
  String name,
) {
  final stack = <String>[name];
  var cursor = contentStart;
  while (cursor < source.length) {
    if (source[cursor] == r'\') {
      final verbEnd = skipProtectedVerbEnd(source, cursor);
      if (verbEnd != null) {
        cursor = verbEnd;
        continue;
      }
      final tag = _mathtoolsEnvTag.matchAsPrefix(source, cursor);
      if (tag != null) {
        final fullEnd = tag.end;
        if (tag[1] == 'begin') {
          stack.add(tag[2]!);
          if (stack.length > 64) return null;
        } else {
          if (stack.removeLast() != tag[2]) return null;
          if (stack.isEmpty) return (bodyEnd: cursor, fullEnd: fullEnd);
        }
        cursor = fullEnd;
        continue;
      }
      cursor += 2;
      continue;
    }
    cursor++;
  }
  return null;
}

const _smallMatrixDelims = {
  'p': ('(', ')'),
  'b': ('[', ']'),
  'B': (r'\{', r'\}'),
  'v': (r'\lvert', r'\rvert'),
  'V': (r'\lVert', r'\rVert'),
};

String _normalizeMathtoolsEnvironments(String source, [int depth = 0]) {
  if (depth > 32 || !source.contains(r'\begin{')) return source;
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < source.length) {
    if (source[cursor] != r'\') {
      out.write(source[cursor++]);
      continue;
    }
    final skipped = _skipVerbOrText(source, cursor);
    if (skipped != null) {
      out.write(source.substring(cursor, skipped));
      cursor = skipped;
      continue;
    }
    final open = _mathtoolsEnvTag.matchAsPrefix(source, cursor);
    if (open == null || open[1] != 'begin') {
      out.write(source[cursor++]);
      if (cursor < source.length && source[cursor - 1] == r'\') {
        out.write(source[cursor++]);
      }
      continue;
    }
    final name = open[2]!;
    final openEnd = open.end;
    final match = _findMatchingEnvEnd(source, openEnd, name);
    if (match == null) {
      out.write(source.substring(cursor, openEnd));
      cursor = openEnd;
      continue;
    }
    final rawInner = source.substring(openEnd, match.bodyEnd);
    final isDelimSmall = const {
      'psmallmatrix',
      'bsmallmatrix',
      'Bsmallmatrix',
      'vsmallmatrix',
      'Vsmallmatrix',
    }.contains(name);
    final starredMatrix = _mathtoolsMatrixName.firstMatch(name);
    if (isDelimSmall) {
      final (left, right) = _smallMatrixDelims[name[0]]!;
      final inner = _normalizeMathtoolsEnvironments(rawInner, depth + 1);
      out.write(
        '\\left$left\\begin{smallmatrix}$inner\\end{smallmatrix}\\right$right',
      );
    } else if (starredMatrix != null) {
      var innerStart = openEnd;
      if (_mathtoolsAlignStart.matchAsPrefix(source, innerStart) != null) {
        final opt = _mathtoolsAlignOpt.matchAsPrefix(source, innerStart);
        if (opt == null) {
          out.write(source.substring(cursor, match.fullEnd));
          cursor = match.fullEnd;
          continue;
        }
        innerStart = opt.end;
      }
      final inner = _normalizeMathtoolsEnvironments(
        source.substring(innerStart, match.bodyEnd),
        depth + 1,
      );
      final prefix = starredMatrix[1]!;
      final isSmall = starredMatrix[2] != null;
      if (isSmall) {
        if (prefix.isEmpty) {
          out.write('\\begin{smallmatrix}$inner\\end{smallmatrix}');
        } else {
          final (left, right) = _smallMatrixDelims[prefix]!;
          out.write(
            '\\left$left\\begin{smallmatrix}$inner\\end{smallmatrix}\\right$right',
          );
        }
      } else if (prefix == 'V') {
        out.write(
          r'\left\Vert\begin{matrix}'
          '$inner'
          r'\end{matrix}\right\Vert',
        );
      } else {
        out.write('\\begin{${prefix}matrix}$inner\\end{${prefix}matrix}');
      }
    } else if (name == 'cases*' || name == 'dcases*') {
      final target = name == 'dcases*' ? 'dcases' : 'cases';
      final rewritten = _rewriteCasesStar(rawInner, target, depth + 1);
      out.write(rewritten ?? source.substring(cursor, match.fullEnd));
    } else {
      final inner = _normalizeMathtoolsEnvironments(rawInner, depth + 1);
      out.write('\\begin{$name}$inner\\end{$name}');
    }
    cursor = match.fullEnd;
  }
  return out.toString();
}

String? _rewriteCasesStar(String rawInner, String target, int depth) {
  final rows = <(String body, String sep)>[];
  var rowStart = 0;
  var braceDepth = 0;
  var envDepth = 0;
  var inDollar = false;
  var inParen = false;
  for (var i = 0; i < rawInner.length; i++) {
    final c = rawInner[i];
    if (c == r'\' && !isOddPrecedingBackslashes(rawInner, i)) {
      final skipped = _skipVerbOrText(rawInner, i);
      if (skipped != null) {
        i = skipped - 1;
        continue;
      }
      if (!inDollar && rawInner.startsWith(r'\(', i)) {
        inParen = true;
        i++;
        continue;
      }
      if (inParen && rawInner.startsWith(r'\)', i)) {
        inParen = false;
        i++;
        continue;
      }
      if (rawInner.startsWith(r'\\', i) &&
          braceDepth == 0 &&
          envDepth == 0 &&
          !inDollar &&
          !inParen) {
        var sepEnd = i + 2;
        final opt = _mathtoolsRowBreakOpt.matchAsPrefix(rawInner, sepEnd);
        if (opt != null) sepEnd = opt.end;
        rows.add((
          rawInner.substring(rowStart, i),
          rawInner.substring(i, sepEnd),
        ));
        rowStart = sepEnd;
        i = sepEnd - 1;
        continue;
      }
      final tag = _mathtoolsEnvTag.matchAsPrefix(rawInner, i);
      if (tag != null) {
        if (tag[1] == 'begin') {
          envDepth++;
        } else if (envDepth > 0) {
          envDepth--;
        }
        i = tag.end - 1;
        continue;
      }
      i++;
      continue;
    }
    if (c == r'$' && !inParen && !isOddPrecedingBackslashes(rawInner, i)) {
      inDollar = !inDollar;
      continue;
    }
    if (!inDollar && !inParen && !isOddPrecedingBackslashes(rawInner, i)) {
      if (c == '{') braceDepth++;
      if (c == '}' && braceDepth > 0) braceDepth--;
    }
  }
  rows.add((rawInner.substring(rowStart), ''));

  final out = StringBuffer('\\begin{$target}');
  for (final (row, sep) in rows) {
    if (row.trim().isEmpty) {
      out.write(row);
      out.write(sep);
      continue;
    }
    final ampPositions = <int>[];
    braceDepth = 0;
    envDepth = 0;
    inDollar = false;
    inParen = false;
    for (var i = 0; i < row.length; i++) {
      final c = row[i];
      if (c == r'\' && !isOddPrecedingBackslashes(row, i)) {
        final skipped = _skipVerbOrText(row, i);
        if (skipped != null) {
          i = skipped - 1;
          continue;
        }
        if (!inDollar && row.startsWith(r'\(', i)) {
          inParen = true;
          i++;
          continue;
        }
        if (inParen && row.startsWith(r'\)', i)) {
          inParen = false;
          i++;
          continue;
        }
        final tag = _mathtoolsEnvTag.matchAsPrefix(row, i);
        if (tag != null) {
          if (tag[1] == 'begin') {
            envDepth++;
          } else if (envDepth > 0) {
            envDepth--;
          }
          i = tag.end - 1;
          continue;
        }
        i++;
        continue;
      }
      if (c == r'$' && !inParen && !isOddPrecedingBackslashes(row, i)) {
        inDollar = !inDollar;
        continue;
      }
      if (c == '{' && !inDollar && !inParen) braceDepth++;
      if (c == '}' && !inDollar && !inParen && braceDepth > 0) braceDepth--;
      if (c == '&' &&
          braceDepth == 0 &&
          envDepth == 0 &&
          !inDollar &&
          !inParen) {
        ampPositions.add(i);
      }
    }
    if (ampPositions.length >= 2) return null;
    if (ampPositions.isEmpty) {
      out.write(_normalizeMathtoolsEnvironments(row, depth));
      out.write(sep);
      continue;
    }
    final split = ampPositions.single;
    final col1 = _normalizeMathtoolsEnvironments(row.substring(0, split), depth);
    final col2 = _casesStarCondition(row.substring(split + 1).trim(), depth);
    out.write('$col1&$col2$sep');
  }
  out.write('\\end{$target}');
  return out.toString();
}

String _escapeUnescapedAmpersand(String text) =>
    text.replaceAllMapped(RegExp(r'(\\.)|&'), (m) => m[1] ?? r'\&');

String _casesStarCondition(String source, int depth) {
  if (source.isEmpty) return '';
  final out = StringBuffer();
  void emitPlain(String segment) {
    if (segment.isEmpty) return;
    if (!RegExp(r'[\\^_{}]').hasMatch(segment)) {
      out.write('\\text{${_escapeUnescapedAmpersand(segment)}}');
      return;
    }
    var pos = 0;
    for (final m in RegExp(r'[ \t]*[^\x00-\x7f]+[ \t]*').allMatches(segment)) {
      if (m.start > pos) out.write(segment.substring(pos, m.start));
      out.write('\\text{${_escapeUnescapedAmpersand(m[0]!)}}');
      pos = m.end;
    }
    if (pos < segment.length) out.write(segment.substring(pos));
  }

  var plainStart = 0;
  for (var i = 0; i < source.length;) {
    if (source[i] == r'$' &&
        !isOddPrecedingBackslashes(source, i) &&
        !(i + 1 < source.length && source[i + 1] == r'$')) {
      var end = i + 1;
      while (end < source.length) {
        final skipped = _skipVerbOrText(source, end);
        if (skipped != null) {
          end = skipped;
          continue;
        }
        if (source[end] == r'$' && !isOddPrecedingBackslashes(source, end)) {
          break;
        }
        end++;
      }
      if (end < source.length) {
        emitPlain(source.substring(plainStart, i));
        out.write(
          _normalizeMathtoolsEnvironments(source.substring(i + 1, end), depth),
        );
        i = end + 1;
        plainStart = i;
        continue;
      }
    }
    if (source[i] == r'\' &&
        !isOddPrecedingBackslashes(source, i) &&
        source.startsWith(r'\(', i)) {
      var close = i + 2;
      while (close < source.length) {
        final skipped = _skipVerbOrText(source, close);
        if (skipped != null) {
          close = skipped;
          continue;
        }
        if (source.startsWith(r'\)', close) &&
            !isOddPrecedingBackslashes(source, close)) {
          break;
        }
        close++;
      }
      if (close < source.length) {
        emitPlain(source.substring(plainStart, i));
        out.write(
          _normalizeMathtoolsEnvironments(
            source.substring(i + 2, close),
            depth,
          ),
        );
        i = close + 2;
        plainStart = i;
        continue;
      }
    }
    final skipped = _skipVerbOrText(source, i);
    if (skipped != null) {
      emitPlain(source.substring(plainStart, i));
      final textCmd = _mathtoolsTextCmd.matchAsPrefix(source, i);
      if (textCmd != null) {
        final arg = _argument(source, textCmd.end);
        if (arg != null) {
          out.write('${textCmd[0]}{${_escapeUnescapedAmpersand(arg.body)}}');
        } else {
          out.write(source.substring(i, skipped));
        }
      } else {
        out.write(source.substring(i, skipped));
      }
      i = skipped;
      plainStart = i;
      continue;
    }
    i += source[i] == r'\' && i + 1 < source.length ? 2 : 1;
  }
  emitPlain(source.substring(plainStart));
  return out.toString();
}
