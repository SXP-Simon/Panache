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

const _argCommands = {'ce', 'num', 'si', 'unit', 'SI', 'qty'};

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
        out.write(source.substring(cursor, first.end));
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
  final parsed = _chemicalSpeciesBody(value.substring(coefficient?.end ?? 0));
  if (parsed == null) return null;
  if ((charge.isNotEmpty || radical.isNotEmpty) && parsed.endsWithOxidation) {
    return null;
  }
  return '\\mathrm{$prefix${parsed.tex}$charge}$radical$suffix';
}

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
