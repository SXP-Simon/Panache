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

String normalizeCourseLatex(String source, {bool enableReactionArrows = false}) =>
    _normalizeCourseLatex(source, enableReactionArrows: enableReactionArrows, depth: 0);

const _maxCourseLatexDepth = 16;
final _genfracSizePattern = RegExp(
  r'^([+-]?(?:\d+(?:\.\d*)?|\.\d+))[ ]*(pt|pc|in|bp|cm|mm|dd|cc|sp|em|ex|px)$',
);

String _normalizeCourseLatex(
  String source, {
  required bool enableReactionArrows,
  required int depth,
}) {
  if (depth > _maxCourseLatexDepth) return source;
  if (depth == 0) source = normalizePhysicsLatex(source);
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
    if (name == 'genfrac') {
      final parsed = _normalizeGenfrac(
        source,
        end,
        enableReactionArrows: enableReactionArrows,
        depth: depth,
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

({String? replacement, int end})? _normalizeGenfrac(
  String source,
  int start, {
  required bool enableReactionArrows,
  required int depth,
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
    depth: depth + 1,
  );
  final denom = _normalizeCourseLatex(
    args[5].body,
    enableReactionArrows: enableReactionArrows,
    depth: depth + 1,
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

({String body, int end})? _argument(String source, int start) {
  while (start < source.length && _whitespace.hasMatch(source[start])) {
    start++;
  }
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var i = start + 1; i < source.length; i++) {
    if (source[i] == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          i = stop - 1;
          continue;
        }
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
