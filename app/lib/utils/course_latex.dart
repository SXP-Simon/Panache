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

const _maxCourseDepth = 16;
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

String normalizeCourseLatex(String source, {bool enableReactionArrows = false}) =>
    _normalizeCourseLatex(
      source,
      enableReactionArrows: enableReactionArrows,
      depth: 0,
    );

String _normalizeCourseLatex(
  String source, {
  required bool enableReactionArrows,
  required int depth,
}) {
  if (depth > _maxCourseDepth) return source;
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
    if (name == 'phase') {
      final first = _argument(source, end);
      final raw = first?.body.trim() ?? '';
      if (first != null && raw.isNotEmpty) {
        final inner = _normalizeCourseLatex(
          raw,
          enableReactionArrows: enableReactionArrows,
          depth: depth + 1,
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
        if (body != null && body.body.trim().isNotEmpty) {
          final inner = _normalizeCourseLatex(
            body.body,
            enableReactionArrows: enableReactionArrows,
            depth: depth + 1,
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
      final expanded = _expandSideset(
        source,
        end,
        enableReactionArrows: enableReactionArrows,
        depth: depth,
      );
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
      if (first != null && _isValidProcName(first.body)) {
        final second = _argument(source, first.end);
        if (second != null) {
          final procName = first.body.trim();
          final argsRaw = second.body.trim();
          final argsNorm = argsRaw.isEmpty
              ? ''
              : _normalizeCourseLatex(
                  argsRaw,
                  enableReactionArrows: enableReactionArrows,
                  depth: depth + 1,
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
  required int depth,
}) {
  final pre = _argument(source, end);
  if (pre == null) return null;
  final post = _argument(source, pre.end);
  if (post == null) return null;
  final preNorm = _normalizeSidesetScripts(
    pre.body,
    enableReactionArrows: enableReactionArrows,
    depth: depth + 1,
  );
  final postNorm = _normalizeSidesetScripts(
    post.body,
    enableReactionArrows: enableReactionArrows,
    depth: depth + 1,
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
    'iiiint' => r'\iint\!\iint',
    'idotsint' => r'\int\!\cdots\!\int',
    _ => '\\$opName',
  };
  final hasTrailing =
      _limitsAfterOp.matchAsPrefix(source, opEnd) != null ||
      _scriptAfterOp.matchAsPrefix(source, opEnd) != null;

  final String text;
  if (preNorm.isEmpty && postNorm.isEmpty) {
    text =
        _zeroArgCourseMacro(source, opName, opEnd) ??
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
  required int depth,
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
        depth: depth,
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

({String body, int end})? _argument(String source, int start) {
  while (start < source.length && _whitespace.hasMatch(source[start])) {
    start++;
  }
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var i = start + 1; i < source.length; i++) {
    if (source[i] == r'\') {
      if (source.startsWith(r'\verb', i) &&
          (i + 5 == source.length || !_asciiLetter.hasMatch(source[i + 5]))) {
        final stop = _verbEnd(source, i + 5);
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
