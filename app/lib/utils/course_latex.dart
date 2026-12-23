import '../tex_packages/tex_package_syntax.dart';
import 'physics_latex.dart';
import 'siunitx_latex.dart';

final _commandPattern = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _limitsAfterOp = RegExp(r'\s*\\(?:no)?limits(?![A-Za-z])');
final _scriptAfterOp = RegExp(r'\s*[_^]');
final _asciiLetter = RegExp(r'[A-Za-z]');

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

const _argCommands = {
  'ce',
  'num',
  'si',
  'unit',
  'unitfrac',
  'SI',
  'qty',
  'nicefrac',
  'sfrac',
};

const _textUnitMacroMap = <String, String>{
  'AA': 'Å',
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
      final stop = _verbEnd(body, end);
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

String? _zeroArgCourseMacro(String source, String name, int end) =>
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
      'iiiint' =>
        _limitsAfterOp.matchAsPrefix(source, end) != null ||
                _scriptAfterOp.matchAsPrefix(source, end) != null
            ? r'\iint\!\iint'
            : r'{\iint\!\iint}',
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
      'AA' || 'angstrom' => r'{\mathrm{Å}}',
      'celsius' || 'textcelsius' => r'{\degree\mathrm{C}}',
      'fahrenheit' || 'textfahrenheit' => r'{\degree\mathrm{F}}',
      'ohm' || 'textohm' => r'{\mathrm{\Omega}}',
      'micro' || 'textmu' || 'upmu' => r'{\mathrm{\mu}}',
      'textdegree' => r'{\degree}',
      'perthousand' || 'permil' || 'textperthousand' => r'{\text{‰}}',
      'plimsoll' || 'standardstate' => r'{\ominus}',
      _ => null,
    };

String normalizeCourseLatex(String source, {bool enableReactionArrows = false}) {
  source = normalizePhysicsLatex(source);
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
      final stop = _verbEnd(source, end);
      if (stop != null) {
        out.write(source.substring(cursor, stop));
        cursor = stop;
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
    final zeroArg = _zeroArgCourseMacro(source, name, end);
    if (zeroArg != null) {
      out.write(zeroArg);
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
      final n1 = normalizeCourseLatex(
        a1.body,
        enableReactionArrows: enableReactionArrows,
      );
      final n2 = normalizeCourseLatex(
        a2.body,
        enableReactionArrows: enableReactionArrows,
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
  return out.toString();
}

({String body, int end})? _argument(String source, int start) {
  while (start < source.length && _whitespace.hasMatch(source[start])) {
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
  final body = _chemicalSpeciesBody(value.substring(coefficient?.end ?? 0));
  if (body == null) return null;
  return '\\mathrm{$prefix$body$charge}$radical$suffix';
}

final _elementSymbol = RegExp(r'[A-Z][a-z]?|e');
final _atomCount = RegExp(r'\d+');
final _stereoPrefix = RegExp(r'^(cis|trans|sec|tert)-(?=[A-Z(\[])');

String? _chemicalSpeciesBody(String value) {
  final result = StringBuffer();
  final closingBrackets = <String>[];
  var canEndGroup = false;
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
    if (canEndGroup && (char == '-' || char == '=' || char == '#')) {
      result.write(char == '#' ? r'{\equiv}' : char);
      canEndGroup = false;
      cursor++;
      continue;
    }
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

final _whitespace = RegExp(r'\s');

List<String> _splitAdducts(String part) {
  final trimmed = part.trim();
  final decimalPrefix = RegExp(r'^\d+\.\d+\s*[A-Z]').matchAsPrefix(trimmed);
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
      final arrowEnd = value.indexOf(match[1]!, match.start) + match[1]!.length;
      final labels = <String>[];
      var condCursor = arrowEnd;
      while (labels.length < 2 && value.startsWith('[', condCursor)) {
        final arg = readTexArgument(value, condCursor, optional: true);
        if (arg == null || arg.body.length > 256 ||
            RegExp(r'\\SI(?![A-Za-z])|[\x00-\x1f\x7f]').hasMatch(arg.body)) {
          return null;
        }
        labels.add(_chemicalSpecies(arg.body) ?? arg.body);
        condCursor = arg.end;
      }
      if (labels.length == 2 && value.startsWith('[', condCursor)) return null;
      if (labels.isNotEmpty) {
        final above = labels.first, below = labels.elementAtOrNull(1) ?? '';
        conditions[parts.length - 1] = '\\cearrow{${match[1]}}{$above}{$below}';
        while (condCursor < value.length &&
            _whitespace.hasMatch(value[condCursor])) {
          condCursor++;
        }
        cursor = condCursor;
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
      final pieces = _splitAdducts(part);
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
