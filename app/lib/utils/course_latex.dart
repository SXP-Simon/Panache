import '../tex_packages/tex_package_syntax.dart';
import 'physics_latex.dart';
import 'siunitx_latex.dart';

String normalizeCourseLatex(String source, {bool enableReactionArrows = false}) =>
    _normalizeCourseLatex(source, enableReactionArrows: enableReactionArrows);

String _normalizeCourseLatex(
  String source, {
  bool enableReactionArrows = false,
  int depth = 0,
}) {
  if (depth > 32) return source;
  source = _normalizeMathtoolsEnvironments(normalizePhysicsLatex(source), depth);
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < source.length) {
    if (source[cursor] != r'\') {
      out.write(source[cursor++]);
      continue;
    }
    final command = RegExp(r'^\\([A-Za-z]+|.)')
        .firstMatch(source.substring(cursor));
    if (command == null) {
      out.write(source[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = cursor + command[0]!.length;
    if (name == 'verb') {
      final verbEnd = _skipVerb(source, end);
      out.write(source.substring(cursor, verbEnd));
      cursor = verbEnd;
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
      case 'mathclap' || 'mathllap' || 'mathrlap':
        replacement =
            '{${_normalizeCourseLatex(first.body, enableReactionArrows: enableReactionArrows, depth: depth + 1)}}';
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

int _skipVerb(String source, int afterCommand) {
  var v = afterCommand;
  if (v < source.length && source[v] == '*') v++;
  if (v >= source.length || RegExp(r'\s').hasMatch(source[v])) {
    return afterCommand;
  }
  final close = source.indexOf(source[v], v + 1);
  return close < 0 ? source.length : close + 1;
}

final _mathtoolsEnvTag = RegExp(r'\\(begin|end)\{([A-Za-z][A-Za-z0-9*]*)\}');
final _mathtoolsTextCmd = RegExp(
  r'\\(?:text|textrm|textbf|textit|texttt)(?![A-Za-z])',
);
final _mathtoolsMatrixName = RegExp(r'^([pbBvV]?)(small)?matrix\*$');
final _mathtoolsAlignOpt = RegExp(r'[ \t]*\[([lcr])\]');
final _mathtoolsAlignStart = RegExp(r'[ \t]*\[');
final _mathtoolsRowBreakOpt = RegExp(
  r'[ \t]*\[[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\]',
);

bool _isEscapedSlash(String source, int index) {
  var count = 0;
  while (index > 0 && source[--index] == r'\') {
    count++;
  }
  return count.isOdd;
}

int? _skipVerbOrText(String source, int index) {
  if (source[index] != r'\') return null;
  if (source.startsWith(r'\verb', index) &&
      (index + 5 == source.length ||
          !RegExp(r'[A-Za-z]').hasMatch(source[index + 5]))) {
    return _skipVerb(source, index + 5);
  }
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
      if (source.startsWith(r'\verb', cursor) &&
          (cursor + 5 == source.length ||
              !RegExp(r'[A-Za-z]').hasMatch(source[cursor + 5]))) {
        cursor = _skipVerb(source, cursor + 5);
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
    if (c == r'\' && !_isEscapedSlash(rawInner, i)) {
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
    if (c == r'$' && !inParen && !_isEscapedSlash(rawInner, i)) {
      inDollar = !inDollar;
      continue;
    }
    if (!inDollar && !inParen && !_isEscapedSlash(rawInner, i)) {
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
      if (c == r'\' && !_isEscapedSlash(row, i)) {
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
      if (c == r'$' && !inParen && !_isEscapedSlash(row, i)) {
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
        !_isEscapedSlash(source, i) &&
        !(i + 1 < source.length && source[i + 1] == r'$')) {
      var end = i + 1;
      while (end < source.length) {
        final skipped = _skipVerbOrText(source, end);
        if (skipped != null) {
          end = skipped;
          continue;
        }
        if (source[end] == r'$' && !_isEscapedSlash(source, end)) break;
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
        !_isEscapedSlash(source, i) &&
        source.startsWith(r'\(', i)) {
      var close = i + 2;
      while (close < source.length) {
        final skipped = _skipVerbOrText(source, close);
        if (skipped != null) {
          close = skipped;
          continue;
        }
        if (source.startsWith(r'\)', close) &&
            !_isEscapedSlash(source, close)) {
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
