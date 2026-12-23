import '../tex_packages/tex_package_syntax.dart';
import 'physics_latex.dart';
import 'siunitx_latex.dart';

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

final _whitespace = RegExp(r'\s');
final _texCommand = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _singleToken = RegExp(r'\\[A-Za-z]+|\\.|[^\s{}]', dotAll: true, unicode: true);

int? _verbEnd(String source, int end) {
  final verbStart = end < source.length && source[end] == '*' ? end + 1 : end;
  if (verbStart >= source.length) return null;
  final close = source.indexOf(source[verbStart], verbStart + 1);
  return close == -1 ? null : close + 1;
}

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
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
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
    final command = _texCommand.matchAsPrefix(source, cursor);
    if (command == null) {
      out.write(source[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = command.end;
    if (name == 'verb') {
      final verbEnd = _verbEnd(source, end);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      out.write(source.substring(cursor));
      break;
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
    final nextCmd = _texCommand.matchAsPrefix(source, next);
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

String normalizeCourseLatex(String source, {bool enableReactionArrows = false}) {
  source = normalizePhysicsLatex(source);
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < source.length) {
    if (source[cursor] != r'\') {
      out.write(source[cursor++]);
      continue;
    }
    final command = _texCommand.matchAsPrefix(source, cursor);
    if (command == null) {
      out.write(source[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = command.end;
    if (name == 'verb') {
      final verbEnd = _verbEnd(source, end);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      out.write(source.substring(cursor));
      break;
    }
    if (_extendedMathOperators.contains(name)) {
      out.write('\\operatorname{$name}');
      cursor = end;
      continue;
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
      case 'text' || 'textrm' || 'textbf' || 'textit' || 'texttt':
        replacement = null;
      case 'ce':
        replacement = _chemicalFormula(first.body, enableReactionArrows);
      case 'num':
        replacement = normalizeSiNumber(first.body);
      case 'si' || 'unit':
        replacement = normalizeSiUnit(first.body);
      case 'SI' || 'qty':
        final second = _argument(source, first.end);
        consumed = second?.end ?? first.end;
        replacement = second == null
            ? null
            : normalizeSiQuantity(first.body, second.body);
      default:
        out.write(command[0]);
        cursor = end;
        continue;
    }
    out.write(replacement ?? source.substring(cursor, consumed));
    cursor = consumed;
  }
  return _guardOperatorNameArguments(out.toString());
}

({String body, int end})? _argument(String source, int start) {
  while (start < source.length && RegExp(r'\s').hasMatch(source[start])) {
    start++;
  }
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var i = start + 1; i < source.length; i++) {
    if (source[i] == r'\') {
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
String? _chemicalSpecies(String source) {
  var value = source.trim(), suffix = '';
  final gas = RegExp(r'\s+([v^])$').firstMatch(value);
  if (gas != null) {
    suffix = gas[1] == 'v' ? r'\downarrow' : r'\uparrow';
    value = value.substring(0, gas.start).trim();
  }
  final state = RegExp(r'\((aq|s|l|g)\)$').firstMatch(value);
  if (state != null) {
    suffix = '\\mathrm{${state[0]}}$suffix';
    value = value.substring(0, state.start);
  }
  var charge = '';
  final ion = RegExp(r'(?:\^(?:\{(\d{0,3}[+-])\}|(\d{0,3}[+-]))|([+-]))$')
      .firstMatch(value);
  if (ion != null) {
    charge = '^{${ion[1] ?? ion[2] ?? ion[3]}}';
    value = value.substring(0, ion.start);
  }
  final coefficient = RegExp(r'^(\d+\/\d+|\d+(?:\.\d+)?)\s*').firstMatch(value);
  var prefix = coefficient?[1] ?? '';
  if (prefix.contains('/')) {
    final parts = prefix.split('/');
    if (!RegExp(r'[1-9]').hasMatch(parts[1])) return null;
    prefix = '\\frac{${parts[0]}}{${parts[1]}}\\,';
  }
  final body = _chemicalSpeciesBody(value.substring(coefficient?.end ?? 0));
  if (body == null) return null;
  return '\\mathrm{$prefix$body$charge}$suffix';
}

final _elementSymbol = RegExp(r'[A-Z][a-z]?|e');
final _atomCount = RegExp(r'\d+');

String? _chemicalSpeciesBody(String value) {
  final result = StringBuffer();
  final closingBrackets = <String>[];
  var canEndGroup = false;
  for (var cursor = 0; cursor < value.length;) {
    final element = _elementSymbol.matchAsPrefix(value, cursor);
    if (element != null) {
      result.write(element[0]);
      canEndGroup = true;
      cursor = element.end;
      continue;
    }
    final count = _atomCount.matchAsPrefix(value, cursor);
    if (count != null && canEndGroup) {
      if (count.end - cursor > 3) return null;
      result.write('_{${count[0]}}');
      cursor = count.end;
      continue;
    }
    final char = value[cursor];
    if (char == '(' || char == '[') {
      if (closingBrackets.length >= 8) return null;
      closingBrackets.add(char == '(' ? ')' : ']');
      canEndGroup = false;
    } else if (char == ')' || char == ']') {
      if (!canEndGroup ||
          closingBrackets.isEmpty ||
          closingBrackets.removeLast() != char) {
        return null;
      }
    } else {
      return null;
    }
    result.write(char);
    cursor++;
  }
  if (!canEndGroup || closingBrackets.isNotEmpty) return null;
  return result.toString();
}

String? _chemicalFormula(String source, bool enableReactionArrows) {
  if (source.length > 4096 || source.trim().isEmpty) return null;
  const arrows = {
    '->': r'\rightarrow',
    '<-': r'\leftarrow',
    '<->': r'\leftrightarrow',
    '<=>': r'\rightleftharpoons',
  };
  final delimiter = RegExp(r'\s*(<=>|<->|->|<-)\s*|\s+(\+)\s+');
  final parts = <String>[];
  var cursor = 0;
  final value = source.trim();
  final conditions = <int, String>{};
  for (final match in delimiter.allMatches(value)) {
    if (match.start < cursor) continue;
    parts.add(value.substring(cursor, match.start));
    parts.add(match[1] ?? match[2]!);
    cursor = match.end;
    if (enableReactionArrows && match[1] != null) {
      final labels = <String>[];
      while (labels.length < 2 && value.startsWith('[', cursor)) {
        final arg = readTexArgument(value, cursor, optional: true);
        if (arg == null || arg.body.length > 256 ||
            RegExp(r'\\SI(?![A-Za-z])|[\x00-\x1f\x7f]').hasMatch(arg.body)) {
          return null;
        }
        labels.add(_chemicalSpecies(arg.body) ?? arg.body);
        cursor = arg.end;
      }
      if (labels.isNotEmpty) {
        final above = labels.first, below = labels.elementAtOrNull(1) ?? '';
        conditions[parts.length - 1] = '\\cearrow{${match[1]}}{$above}{$below}';
      }
    }
  }
  parts.add(value.substring(cursor));
  if (parts.length > 127) return null;
  final result = <String>[];
  for (var index = 0; index < parts.length; index++) {
    final part = parts[index];
    if (index.isOdd) {
      final op = conditions[index] ?? (part == '+' ? '+' : arrows[part]);
      if (op == null) return null;
      result.add(op);
    } else {
      final pieces = RegExp(r'^\d+\.\d+\s*[A-Z]').hasMatch(part)
          ? [part]
          : part.split(RegExp(r'\s*[*.·]\s*'));
      final converted = <String>[];
      for (final piece in pieces) {
        final formula = _chemicalSpecies(piece);
        if (formula == null) return null;
        converted.add(formula);
      }
      result.add(converted.join(r'\cdot '));
    }
  }
  return result.join(' ');
}
