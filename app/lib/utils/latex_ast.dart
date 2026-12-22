import 'dart:convert' show jsonEncode;
import 'dart:ui' show FontStyle;

import 'package:flutter_math_fork/ast.dart';

import 'course_latex.dart';

const _superSource = '0123456789+-=()nixykm';
const _superTarget = '⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱˣʸᵏᵐ';
const _subSource = '0123456789+-=()aehijklmnoprstuvxy';
const _subTarget = '₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵧ';
String _script(String value, bool sup) {
  if (sup && value == '∘') return '°';
  if (sup && RegExp(r'^[′″‴⁗]+$').hasMatch(value)) return value;
  final source = sup ? _superSource : _subSource;
  final target = sup ? _superTarget : _subTarget;
  final chars = value.runes.map(String.fromCharCode).toList();
  return chars.isNotEmpty && chars.every(source.contains)
      ? chars.map((c) => target[source.indexOf(c)]).join()
      : '${sup ? '^' : '_'}($value)';
}

const _fractions = {
  '1/2': '½',
  '1/3': '⅓',
  '2/3': '⅔',
  '1/4': '¼',
  '3/4': '¾',
  '1/5': '⅕',
  '2/5': '⅖',
  '3/5': '⅗',
  '4/5': '⅘',
  '1/6': '⅙',
  '5/6': '⅚',
  '1/8': '⅛',
  '3/8': '⅜',
  '5/8': '⅝',
  '7/8': '⅞',
};
String _blackboard(String s) => s.runes.map((r) {
  final legacy = {
    'C': 'ℂ',
    'H': 'ℍ',
    'N': 'ℕ',
    'P': 'ℙ',
    'Q': 'ℚ',
    'R': 'ℝ',
    'Z': 'ℤ',
  };
  final c = String.fromCharCode(r);
  if (legacy.containsKey(c)) return legacy[c]!;
  if (r >= 65 && r <= 90) return String.fromCharCode(0x1d538 + r - 65);
  // The internal AMS fallback supplies capitals. Unsupported styled lowercase
  // and digits retain source rather than becoming unavailable Unicode glyphs.
  throw const FormatException('Unsupported blackboard symbol');
}).join();
String _symbol(String s) =>
    const {
      '−': '-',
      '∣': '|',
      '∥': '||',
      '…': '...',
      '⋯': '···',
      '∼': '~',
      '∗': '*',
      '⋅': '·',
      '⟹': '⇒',
      '⟸': '⇐',
      '⟺': '⇔',
      '⟶': '→',
      '⟵': '←',
      '⟷': '↔',
      '⪯': '≼',
      '⪰': '≽',
    }[s] ??
    s;
String _group(String s) {
  if (s.runes.length <= 1) return s;
  const pairs = {'(': ')', '[': ']', '{': '}', '⟨': '⟩'};
  if (pairs.containsKey(s[0])) {
    final stack = <String>[];
    for (var i = 0; i < s.length; i++) {
      if (pairs.containsKey(s[i])) {
        stack.add(pairs[s[i]]!);
      } else if (pairs.containsValue(s[i])) {
        if (stack.isEmpty || stack.removeLast() != s[i]) return '($s)';
        if (stack.isEmpty) return i == s.length - 1 ? s : '($s)';
      }
    }
  }
  return '($s)';
}

bool _uprightLabel(GreenNode? node, String text) {
  if (node is EquationRowNode && node.children.length == 1) {
    return _uprightLabel(node.children.single, text);
  }
  if (node is! StyleNode || !RegExp(r'^[A-Za-z]+$').hasMatch(text)) {
    return false;
  }
  final font = node.optionsDiff.mathFontOptions;
  // Upright labels and element symbols must not gain literal parentheses:
  // SO₄ is chemically different from (SO)₄. Expressions still need grouping.
  return font?.fontFamily == 'Main' && font?.fontShape == FontStyle.normal;
}

// Conversion uses the same public AST as the preview widget. Unknown semantic
// nodes fail the whole formula instead of silently deleting mathematical data.
String renderLatexNode(
  GreenNode? n, [
  int depth = 0,
  String mode = 'standalone',
]) {
  if (depth > 64) throw const FormatException('Math nesting limit');
  String child(GreenNode? v, [String? m]) =>
      renderLatexNode(v, depth + 1, m ?? mode);
  if (n == null) return '';
  if (n is SymbolNode) return _symbol(n.symbol);
  if (n is EquationRowNode) return _rowParts(n.children, child).join();
  if (n is StyleNode) return _styled(n, child);
  if (n is FracNode) return _fraction(n, child);
  if (n is SqrtNode) return _root(n, child);
  if (n is MultiscriptsNode) return _multiscript(n, child);
  if (n is NaryOperatorNode) {
    return '${_symbol(n.operator)}${_scripts(n.lowerLimit, n.upperLimit, child)}${child(n.naryand)}';
  }
  if (n is FunctionNode) return _function(n, child);
  if (n is AccentNode) return _accent(n, child);
  if (n is AccentUnderNode) return _underAccent(n, child);
  if (n is OverNode) {
    return '${_group(child(n.base))}${_script(child(n.above, 'script'), true)}';
  }
  if (n is UnderNode) return _under(n, child);
  if (n is StretchyOpNode) {
    return '${_symbol(n.symbol)}${_scripts(n.below, n.above, child)}';
  }
  if (n is LeftRightNode) return _delimited(n, child);
  if (n is MatrixNode) return _matrix(n, mode, child);
  if (n is EquationArrayNode) return _equationArray(n, mode, child);
  if (n is EnclosureNode) return _enclosure(n, child);
  if (n is SpaceNode) return _space(n, mode);
  throw FormatException('Unsupported ${n.runtimeType}');
}

typedef _Child = String Function(GreenNode?, [String?]);

// Match the same unspaced operands as the Rust slash parser. For a bare TeX
// command the neighboring structured operand may still be in source notation.
const _operandChars = r'\p{L}\p{N}.%⁺⁻⁼⁽⁾₊₋₌₍₎';
final _afterCompactSlash = RegExp('(?<=[$_operandChars)⟧}]/)', unicode: true);
final _beforeCompactSlash = RegExp(
  '/(?:[$_operandChars(√∛∜⟦]|'
  r'\\(?:[dt]?frac|sqrt)(?![A-Za-z]))',
  unicode: true,
);
final _afterDenominator = RegExp('(?<=/[$_operandChars]*)', unicode: true);

String groupDivisionOperand(String source, int start, int end, String value) {
  if (_afterCompactSlash.matchAsPrefix(source, start) != null) {
    return '($value)';
  }
  final numerator = _beforeCompactSlash.matchAsPrefix(source, end) != null;
  final operand = numerator ? '($value)' : value;
  // Separate a/b from the following factor, so b(c) cannot become the
  // denominator when a/b is immediately followed by (c)/(d).
  final needsBoundary =
      (start > 0 && source[start - 1] == '/') ||
      value.startsWith('(') ||
      _fractions.containsValue(value);
  return needsBoundary && _afterDenominator.matchAsPrefix(source, start) != null
      ? ' $operand'
      : operand;
}

bool _structuredOperand(GreenNode? node, String value) =>
    value.startsWith('⟦') ||
    switch (node) {
      FracNode() || SqrtNode() => true,
      MultiscriptsNode() =>
        value.contains('^(') ||
            value.contains('_(') ||
            _structuredOperand(node.base, value),
      EquationRowNode() when node.children.length == 1 => _structuredOperand(
        node.children.single,
        value,
      ),
      StyleNode() when node.children.length == 1 => _structuredOperand(
        node.children.single,
        value,
      ),
      _ => false,
    };

bool _balancedBrackets(String value) {
  final stack = <String>[];
  const pairs = {'(': ')', '[': ']', '{': '}'};
  for (var i = 0; i < value.length; i++) {
    final c = value[i];
    if (pairs.containsKey(c)) {
      stack.add(pairs[c]!);
    } else if (c == ')' || c == ']' || c == '}') {
      if (stack.isEmpty || stack.removeLast() != c) return false;
    }
  }
  return stack.isEmpty;
}

String _encodeStructuredValue(String value) {
  if (RegExp(r'[\x00-\x1f\x7f]').hasMatch(value)) {
    throw const FormatException('Control character in structured field');
  }
  final trimmed = value.trim();
  final needsQuote =
      trimmed.isEmpty ||
      trimmed != value ||
      RegExp(r'[;="\\⟦⟧]').hasMatch(value) ||
      !_balancedBrackets(value);
  return needsQuote ? jsonEncode(value) : value;
}

String formatStructuredPrescript({
  required String base,
  String? above,
  String? below,
}) {
  final fields = [
    'prescript: ${_encodeStructuredValue(base)}',
    if (above != null && above.trim().isNotEmpty)
      'above=${_encodeStructuredValue(above)}',
    if (below != null && below.trim().isNotEmpty)
      'below=${_encodeStructuredValue(below)}',
  ];
  return '⟦ ${fields.join(' ; ')} ⟧';
}

GreenNode? _unwrapSingle(GreenNode? node) {
  while (node is EquationRowNode && node.children.length == 1) {
    node = node.children.single;
  }
  return node;
}

bool _isDigitPrecedingPrescript(List<GreenNode?> items, int index) {
  if (index == 0) return false;
  final prev = _unwrapSingle(items[index - 1]);
  return prev is SymbolNode && RegExp(r'^[0-9]$').hasMatch(prev.symbol);
}

bool _allowsLeadingPrescript(List<GreenNode?> items, int index) {
  if (index == 0) return true;
  final prev = _unwrapSingle(items[index - 1]);
  if (prev == null || prev is SpaceNode) return true;
  if (prev is StretchyOpNode) return true;
  if (prev is SymbolNode) {
    final s = _symbol(prev.symbol);
    if (RegExp(r'^[0-9]$').hasMatch(s)) return true;
    return RegExp(r'^[+\-−*/=<>≤≥≠≈≡→←↔⇌⇒⇐⇔(,;\[{·⋅]$').hasMatch(s);
  }
  return false;
}

String? _mergeEmptyBasePrescript(
  List<GreenNode?> items,
  int index,
  _Child child,
) {
  if (index + 1 >= items.length || !_allowsLeadingPrescript(items, index)) {
    return null;
  }
  final cur = _unwrapSingle(items[index]);
  if (cur is! MultiscriptsNode ||
      cur.presub != null ||
      cur.presup != null ||
      (cur.sub == null && cur.sup == null) ||
      child(cur.base).trim().isNotEmpty) {
    return null;
  }
  final next = _unwrapSingle(items[index + 1]);
  final above = cur.sup == null ? null : child(cur.sup, 'script');
  final below = cur.sub == null ? null : child(cur.sub, 'script');
  if ((above == null || above.trim().isEmpty) &&
      (below == null || below.trim().isEmpty)) {
    return null;
  }
  final hasBoth =
      above != null &&
      above.trim().isNotEmpty &&
      below != null &&
      below.trim().isNotEmpty;
  final afterDigit = _isDigitPrecedingPrescript(items, index);
  bool isNuclideBase(GreenNode? node, String rendered) {
    final unwrapped = _unwrapSingle(node);
    final trimmed = rendered.trim();
    if (unwrapped is SymbolNode || unwrapped is StyleNode) {
      if (!RegExp(r'^[A-Za-z\u0391-\u03A1\u03A3-\u03C9]+$').hasMatch(trimmed)) {
        return false;
      }
      if (afterDigit && !hasBoth && !_uprightLabel(unwrapped, trimmed)) {
        return false;
      }
      return true;
    }
    return false;
  }

  if (next is MultiscriptsNode &&
      next.presub == null &&
      next.presup == null) {
    final baseText = child(next.base);
    if (!isNuclideBase(next.base, baseText)) return null;
    final post = _scripts(next.sub, next.sup, child);
    return '${formatStructuredPrescript(base: baseText.trim(), above: above, below: below)}$post';
  }
  final nextText = child(next);
  if (!isNuclideBase(next, nextText)) return null;
  return formatStructuredPrescript(
    base: nextText.trim(),
    above: above,
    below: below,
  );
}

({List<String> parts, List<GreenNode?> items}) _rowPartsWithItems(
  List<GreenNode?> items,
  _Child child,
) {
  final parts = <String>[];
  final keptItems = <GreenNode?>[];
  for (var i = 0; i < items.length; i++) {
    final merged = _mergeEmptyBasePrescript(items, i, child);
    if (merged != null) {
      parts.add(merged);
      keptItems.add(items[i + 1]);
      i++;
      continue;
    }
    parts.add(child(items[i]));
    keptItems.add(items[i]);
  }
  if (!parts.any((part) => part.contains('/'))) {
    return (parts: parts, items: keptItems);
  }
  // Alignment markers are invisible here but split independent cells.
  final spans = [
    for (var i = 0; i < keptItems.length; i++)
      if (keptItems[i] case SpaceNode(alignerOrSpacer: true)) ' ' else parts[i],
  ];
  final source = spans.join();
  var offset = 0;
  for (var i = 0; i < parts.length; i++) {
    final value = parts[i];
    final end = offset + spans[i].length;
    if (_structuredOperand(keptItems[i], value)) {
      parts[i] = groupDivisionOperand(source, offset, end, value);
    }
    offset = end;
  }
  return (parts: parts, items: keptItems);
}

List<String> _rowParts(List<GreenNode?> items, _Child child) =>
    _rowPartsWithItems(items, child).parts;

String _styled(StyleNode n, _Child child) {
  final body = _rowParts(n.children, child).join();
  final family = n.optionsDiff.mathFontOptions?.fontFamily;
  if (family == 'AMS') return _blackboard(body);
  if (family == 'Caligraphic') return calligraphicCapitals(body);
  if (family != null &&
      !{'Main', 'Math', 'SansSerif', 'Typewriter'}.contains(family)) {
    throw const FormatException('Unsupported math font');
  }
  return body;
}

String _fraction(FracNode n, _Child child) {
  if (n.barSize?.value == 0) {
    throw const FormatException('Unwrapped binomial');
  }
  final numerator = child(n.numerator).trim();
  final denominator = child(n.denominator).trim();
  return _fractions['$numerator/$denominator'] ?? '($numerator)/($denominator)';
}

String _root(SqrtNode n, _Child child) {
  final index = n.index == null ? '' : _script(child(n.index), true);
  if (index.startsWith('^')) {
    throw const FormatException('Unsupported root index');
  }
  return '$index√(${child(n.base)})';
}

String _function(FunctionNode n, _Child child) {
  final name = child(n.functionName);
  final argument = child(n.argument);
  if (argument.isEmpty) return name;
  final first = n.argument.children.firstOrNull;
  if (first is! FracNode && RegExp(r'^[\s([{]').hasMatch(argument)) {
    return '$name$argument';
  }
  return '$name $argument';
}

String _scripts(GreenNode? sub, GreenNode? sup, _Child child) {
  final lower = sub == null ? '' : _script(child(sub, 'script'), false);
  final upper = sup == null ? '' : _script(child(sup, 'script'), true);
  return '$lower$upper';
}

String _multiscript(MultiscriptsNode n, _Child child) {
  final base = child(n.base);
  if (n.presub != null || n.presup != null) {
    final above = n.presup == null ? null : child(n.presup, 'script');
    final below = n.presub == null ? null : child(n.presub, 'script');
    if (base.trim().isEmpty ||
        ((above == null || above.trim().isEmpty) &&
            (below == null || below.trim().isEmpty))) {
      throw const FormatException('Invalid prescript');
    }
    final post = _scripts(n.sub, n.sup, child);
    return '${formatStructuredPrescript(base: base, above: above, below: below)}$post';
  }
  final ungrouped =
      _uprightLabel(n.base, base) ||
      RegExp(
        r'^(?:lim|liminf|limsup|max|min|sup|inf|det|sin|cos|tan|cot|sec|csc|'
        r'arcsin|arccos|arctan|sinh|cosh|tanh|coth|exp|log|ln|lg|arg|deg|dim|'
        r'gcd|hom|ker|Pr|[|]+)$',
      ).hasMatch(base);
  return '${ungrouped ? base : _group(base)}${_scripts(n.sub, n.sup, child)}';
}

String _accent(AccentNode n, _Child child) {
  final mark = const {
    '¯': '\u0304',
    '^': '\u0302',
    '→': '\u20d7',
    '˙': '\u0307',
    '¨': '\u0308',
    '~': '\u0303',
    '˘': '\u0306',
    '´': '\u0301',
    '`': '\u0300',
    'ˇ': '\u030c',
    '⏞': '',
    '⏟': '',
  }[n.label];
  if (mark == null) throw FormatException('Unsupported accent ${n.label}');
  final base = child(n.base);
  return mark.isEmpty ? base : '${_group(base)}$mark';
}

String _underAccent(AccentUnderNode n, _Child child) {
  if (n.label != '¯' && n.label != '⏟') {
    throw const FormatException('Unsupported under accent');
  }
  final base = child(n.base);
  return n.label == '⏟' ? base : '${_group(base)}\u0332';
}

String _under(UnderNode n, _Child child) {
  final base = child(n.base);
  return '${base == 'lim' ? base : _group(base)}${_script(child(n.below, 'script'), false)}';
}

String _enclosure(EnclosureNode n, _Child child) {
  if (n.notation.isNotEmpty) {
    throw const FormatException('Mathematical strike enclosure');
  }
  return child(n.base);
}

String _space(SpaceNode n, String mode) {
  if (n.alignerOrSpacer || n.width.value <= 0) return '';
  if (n.fill) throw const FormatException('Rule');
  return mode == 'cases' ? '  ' : ' ';
}

String _delimited(LeftRightNode n, _Child child) {
  final left = _symbol(n.leftDelim ?? ''), right = _symbol(n.rightDelim ?? '');
  final cases = left == '{' && right.isEmpty;
  final single = n.body.length == 1 && n.body.first.children.length == 1
      ? n.body.first.children.first
      : null;
  if (left == '(' &&
      right == ')' &&
      single is FracNode &&
      single.barSize?.value == 0) {
    return 'C(${child(single.numerator)}, ${child(single.denominator)})';
  }
  if (single is MatrixNode || single is EquationArrayNode) {
    final kind = const {
      '()': 'pmatrix',
      '[]': 'bmatrix',
      '{}': 'Bmatrix',
      '||': 'vmatrix',
      '||||': 'Vmatrix',
      '{': 'cases',
    }['$left$right'];
    if (kind != null) return child(single, kind);
  }
  final body = StringBuffer();
  for (var i = 0; i < n.body.length; i++) {
    if (i > 0) body.write(_symbol(n.middle[i - 1] ?? ''));
    body.write(child(n.body[i], cases ? 'cases' : 'matrix'));
  }
  return '$left$body${cases ? ' }' : right}';
}

bool _needsCellQuotes(String value) =>
    value.isEmpty ||
    RegExp(r'[;|┆⟦⟧"\\]').hasMatch(value) ||
    value.contains('  ');

String _matrixCell(String value, String mode) {
  if (!(mode == 'standalone' || mode.endsWith('matrix') || mode == 'cases')) {
    return value;
  }
  final reserved =
      RegExp(r'^\s*(?:matrix|pmatrix|bmatrix|Bmatrix|vmatrix|Vmatrix|cases):')
          .hasMatch(value) ||
      value.trim() == '──' ||
      value.trim() == '╌╌';
  return reserved || _needsCellQuotes(value) ? jsonEncode(value) : value;
}

String _matrix(MatrixNode n, String mode, _Child child) {
  if (n.body.isEmpty ||
      n.body.length > 32 ||
      n.body.any((row) => row.isEmpty || row.length > 32)) {
    throw const FormatException('Matrix dimensions exceed renderer limits');
  }
  final ruled =
      n.vLines.any((v) => v != MatrixSeparatorStyle.none) ||
      n.hLines.any((v) => v != MatrixSeparatorStyle.none);
  String rule(MatrixSeparatorStyle style, bool horizontal) => switch (style) {
    MatrixSeparatorStyle.none => '',
    MatrixSeparatorStyle.solid => horizontal ? '──' : '|',
    MatrixSeparatorStyle.dashed => horizontal ? '╌╌' : '┆',
  };
  final lines = <String>[];
  for (var row = 0; row <= n.body.length; row++) {
    final horizontal = rule(n.hLines[row], true);
    if (horizontal.isNotEmpty) lines.add(horizontal);
    if (row == n.body.length) break;
    final cells = StringBuffer();
    for (var col = 0; col <= n.body[row].length; col++) {
      final vertical = rule(n.vLines[col], false);
      if (vertical.isNotEmpty) {
        if (col > 0) cells.write(' ');
        cells.write(vertical);
      }
      if (col == n.body[row].length) break;
      if (col > 0 || vertical.isNotEmpty) {
        cells.write(vertical.isEmpty ? '  ' : ' ');
      }
      final value = child(n.body[row][col]);
      cells.write(_matrixCell(value, mode));
    }
    lines.add(cells.toString());
  }
  if (mode == 'script' && !ruled && n.body.every((row) => row.length == 1)) {
    return lines.map((line) => line.trim()).where((line) => line.isNotEmpty).join(', ');
  }
  final rows = lines.join(' ; ');
  if (mode == 'standalone') return ruled ? '⟦ $rows ⟧' : '⟦ matrix: $rows ⟧';
  if (mode.endsWith('matrix') || mode == 'cases') return '⟦ $mode: $rows ⟧';
  return ' $rows ';
}

String _equationArray(EquationArrayNode n, String mode, _Child child) {
  if (mode == 'cases' && (n.body.isEmpty || n.body.length > 32)) {
    throw const FormatException('Cases dimensions exceed renderer limits');
  }
  if (n.hlines.any((v) => v != MatrixSeparatorStyle.none)) {
    throw const FormatException('Equation rules');
  }
  final rows = n.body
      .map(
        (row) => mode == 'cases'
            ? _casesRow(row.children, child)
            : _alignedRow(row.children, child),
      )
      .where((row) => mode == 'cases' || row.trim().isNotEmpty);
  return mode == 'cases' ? '⟦ cases: ${rows.join(' ; ')} ⟧' : rows.join('\n');
}

String _casesRow(List<GreenNode?> items, _Child child) {
  final unwrapped = items.length == 1 && items.single is StyleNode
      ? (items.single as StyleNode).children
      : items;
  final merged = _rowPartsWithItems(unwrapped, child);
  final cells = <String>[];
  var cell = StringBuffer();
  var inside = false;
  for (var i = 0; i < merged.items.length; i++) {
    final item = merged.items[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      if (inside) {
        cells.add(cell.toString());
        cell = StringBuffer();
      }
      inside = !inside;
    } else if (inside) {
      cell.write(merged.parts[i]);
    }
  }
  // A row without & has only its opening aligner. The engine still expects
  // a second, explicitly empty condition cell.
  if (inside && cells.isEmpty) cells.addAll([cell.toString(), '']);
  if (cells.length != 2) {
    throw const FormatException('Cases need two columns');
  }
  return cells
      .map((value) => _needsCellQuotes(value) ? jsonEncode(value) : value)
      .join('  ');
}

String _alignedRow(List<GreenNode?> items, _Child child) {
  final merged = _rowPartsWithItems(items, child);
  var columns = 0;
  final out = StringBuffer();
  for (var i = 0; i < merged.items.length; i++) {
    final item = merged.items[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      columns++;
      if (columns.isEven && i + 1 < merged.items.length) out.write('  ');
    } else {
      out.write(merged.parts[i]);
    }
  }
  return out.toString();
}
