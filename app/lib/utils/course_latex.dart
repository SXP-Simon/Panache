import '../tex_packages/tex_package_syntax.dart';
import 'physics_latex.dart';
import 'siunitx_latex.dart';

String normalizeCourseLatex(
  String source, {
  bool enableReactionArrows = false,
  bool forPreview = false,
}) => _normalizeCourseLatex(
  source,
  enableReactionArrows: enableReactionArrows,
  forPreview: forPreview,
  depth: 0,
);

final _courseLatexCommand = RegExp(r'\\([A-Za-z]+|.)');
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

String _normalizeCourseLatex(
  String source, {
  required bool enableReactionArrows,
  required bool forPreview,
  required int depth,
}) {
  if (depth > 32) return source;
  if (depth == 0) {
    source = normalizePhysicsLatex(source);
  }
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < source.length) {
    if (source[cursor] != r'\') {
      out.write(source[cursor++]);
      continue;
    }
    final command = _courseLatexCommand.matchAsPrefix(source, cursor);
    if (command == null) {
      out.write(source[cursor++]);
      continue;
    }
    final name = command[1]!;
    final end = command.end;
    if (name == 'verb') {
      final verbEnd = _skipVerb(source, end);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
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
      final inner = _normalizeCourseLatex(
        arg.body,
        enableReactionArrows: enableReactionArrows,
        forPreview: forPreview,
        depth: depth + 1,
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
    final first = _argument(source, end);
    if (first == null) {
      out.write(command[0]);
      cursor = end;
      continue;
    }
    var consumed = first.end;
    final String? replacement;
    switch (name) {
      case final macro when _textMacroNames.contains(macro):
        final normalizedText = _normalizeTextAccents(first.body);
        replacement = normalizedText == first.body
            ? null
            : '\\$macro{$normalizedText}';
      case 'verb':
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
  return out.toString();
}

int? _skipVerb(String source, int afterCommand) {
  var pos = afterCommand;
  if (pos < source.length && source[pos] == '*') pos++;
  if (pos >= source.length) return null;
  final delimiter = source[pos];
  if (delimiter == '\n' || delimiter == '\r' || delimiter.trim().isEmpty) {
    return null;
  }
  final close = source.indexOf(delimiter, pos + 1);
  return close < 0 ? source.length : close + 1;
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
    final command = _courseLatexCommand.matchAsPrefix(text, cursor);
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
      final verbEnd = _skipVerb(text, command.end);
      if (verbEnd != null) {
        out.write(text.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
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
    final command = _courseLatexCommand.matchAsPrefix(source, pos);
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
