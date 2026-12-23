import '../tex_packages/tex_package_syntax.dart';
import 'physics_latex.dart';
import 'siunitx_latex.dart';

const _maxCourseLatexDepth = 64;
final _commandPattern = RegExp(r'\\([A-Za-z]+|[^A-Za-z\r\n])');
final _extendedDelimHint = RegExp(
  r'\\(?:ll(?:bracket|angle|corner)|rr(?:bracket|angle)|u[lr]corner|lrcorner)|[⟦⟧〚〛⟪⟫⌜⌝⌞⌟]',
);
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

String normalizeCourseLatex(String source, {bool enableReactionArrows = false}) {
  source = normalizePhysicsLatex(source);
  return _normalizeCourseSegment(
    source,
    enableReactionArrows: enableReactionArrows,
    depth: 0,
  );
}

String _normalizeCourseSegment(
  String source, {
  required bool enableReactionArrows,
  required int depth,
}) {
  if (depth > _maxCourseLatexDepth) return source;
  final leftRights = _extendedDelimHint.hasMatch(source)
      ? _scanLeftRights(source)
      : const <int, _LeftRightMatch>{};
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
      final verbEnd = _verbEnd(source, end);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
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
            _normalizeCourseSegment(
              source.substring(seg.start, seg.end),
              enableReactionArrows: enableReactionArrows,
              depth: depth + 1,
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
    final first = _argument(source, end);
    if (first == null) {
      out.write(command[0]);
      cursor = end;
      continue;
    }
    if (_literalCommands.contains(name)) {
      out.write(source.substring(cursor, first.end));
      cursor = first.end;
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

int? _verbEnd(String source, int end) {
  var i = end;
  if (i < source.length && source[i] == '*') i++;
  if (i >= source.length) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (i == end && RegExp(r'[A-Za-z]').hasMatch(delim)) return null;
  final nextLf = source.indexOf('\n', i + 1);
  final nextCr = source.indexOf('\r', i + 1);
  var lineEnd = -1;
  if (nextLf != -1 && nextCr != -1) {
    lineEnd = nextLf < nextCr ? nextLf : nextCr;
  } else {
    lineEnd = nextLf != -1 ? nextLf : nextCr;
  }
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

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
      pos = _verbEnd(source, cmdEnd) ?? cmdEnd;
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
