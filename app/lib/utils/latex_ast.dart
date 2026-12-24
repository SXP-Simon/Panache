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

// Match the same unspaced operands as crates/handwriting-core/src/text/math.rs
// (slash_fraction). For a bare TeX command, neighboring structured operands
// may still be in source notation; _bigOperatorChars and _rustParsesAsSingle*
// keep AST prefix functions and big operators aligned with the Rust parser.
const _operandChars = r'\p{L}\p{N}.%⁺⁻⁼⁽⁾₊₋₌₍₎';
const _bigOperatorChars = '∑∏∐∫∬∭∮∯∰∲∳⋀⋁⋂⋃⨀⨁⨂⨄⨆';
final _afterCompactSlash = RegExp('(?<=[$_operandChars)}]/)', unicode: true);
final _beforeCompactSlash = RegExp(
  '/(?:[$_operandChars(√∛∜$_bigOperatorChars]|'
  r'\\(?:[dt]?frac|sqrt)(?![A-Za-z]))',
  unicode: true,
);
final _afterDenominator = RegExp('(?<=/[$_operandChars]*)', unicode: true);
final _singleOperandToken = RegExp('^[$_operandChars]+\$', unicode: true);
final _leadingOperandToken = RegExp('[$_operandChars]+', unicode: true);
final _trailingOperandChar = RegExp('[$_operandChars]\$', unicode: true);
final _leadingOperandChar = RegExp('^[$_operandChars]', unicode: true);
final _scriptCharToken = RegExp(
  '[⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱˣʸᵏᵐ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵧ]',
);
final _validCloseSuffixStart = RegExp(
  r'^[\^_′″‴⁗°\u0300-\u0332\u20d7⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱˣʸᵏᵐ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵧ]',
);

const _openToClose = {'(': ')', '[': ']', '{': '}', '⟨': '⟩'};
const _closeSet = {')', ']', '}', '⟩'};
const _scopeBinderNames = {
  'lim',
  'liminf',
  'limsup',
  'injlim',
  'projlim',
  'varliminf',
  'varlimsup',
  'varinjlim',
  'varprojlim',
  'max',
  'min',
  'sup',
  'inf',
  'argmax',
  'argmin',
  'esssup',
  'essinf',
};

int _skipStructuredBlock(String text, int start) {
  var depth = 1;
  var quoted = false;
  var escaped = false;
  for (var i = start + 1; i < text.length; i++) {
    final ch = text[i];
    if (quoted) {
      if (escaped) {
        escaped = false;
      } else if (ch == r'\') {
        escaped = true;
      } else if (ch == '"') {
        quoted = false;
      }
      continue;
    }
    if (ch == '"') {
      quoted = true;
      continue;
    }
    if (ch == '⟦') {
      depth++;
    } else if (ch == '⟧') {
      if (--depth == 0) return i + 1;
    }
  }
  return -1;
}

bool _advanceBrackets(String text, List<String> stack) {
  for (var i = 0; i < text.length; i++) {
    final ch = text[i];
    if (ch == '⟦') {
      final after = _skipStructuredBlock(text, i);
      if (after == -1) return false;
      i = after - 1;
      continue;
    }
    final expected = _openToClose[ch];
    if (expected != null) {
      stack.add(expected);
    } else if (_closeSet.contains(ch)) {
      if (stack.isEmpty || stack.removeLast() != ch) return false;
    }
  }
  return true;
}

bool _hasBalancedBrackets(String text) {
  final stack = <String>[];
  return _advanceBrackets(text, stack) && stack.isEmpty;
}

int _matchingCloseIndex(String text, int openIndex) {
  if (openIndex < 0 || openIndex >= text.length) return -1;
  final firstClose = _openToClose[text[openIndex]];
  if (firstClose == null) return -1;
  final stack = <String>[firstClose];
  for (var i = openIndex + 1; i < text.length; i++) {
    final ch = text[i];
    if (ch == '⟦') {
      final after = _skipStructuredBlock(text, i);
      if (after == -1) return -1;
      i = after - 1;
      continue;
    }
    final expected = _openToClose[ch];
    if (expected != null) {
      stack.add(expected);
    } else if (_closeSet.contains(ch)) {
      if (stack.isEmpty || stack.removeLast() != ch) return -1;
      if (stack.isEmpty) return i;
    }
  }
  return -1;
}

bool _isSingleParenGroup(String value) =>
    value.startsWith('(') &&
    _matchingCloseIndex(value, 0) == value.length - 1 &&
    _hasBalancedBrackets(value);

bool _containsVulgarFraction(String value) =>
    _fractions.values.any(value.contains);

bool _rustParsesAsSingleNumerator(String value) =>
    (!_containsVulgarFraction(value) && _singleOperandToken.hasMatch(value)) ||
    _isSingleParenGroup(value);

bool _rustParsesAsSingleDenominator(String value) {
  if (value.isEmpty || _containsVulgarFraction(value)) return false;
  if (_isSingleParenGroup(value)) return true;
  final head = _leadingOperandToken.matchAsPrefix(value);
  if (head == null) return false;
  var end = head.end;
  if (end < value.length && value[end] == '(') {
    final close = _matchingCloseIndex(value, end);
    if (close == -1) return false;
    end = close + 1;
  }
  while (end < value.length) {
    if (_scriptCharToken.matchAsPrefix(value, end) != null) {
      end += 1;
    } else if ((value[end] == '^' || value[end] == '_') &&
        end + 1 < value.length &&
        (value[end + 1] == '(' || value[end + 1] == '{')) {
      final close = _matchingCloseIndex(value, end + 1);
      if (close == -1) return false;
      end = close + 1;
    } else {
      break;
    }
  }
  return end == value.length;
}

bool _closesItemSuffixValid(String suffix) =>
    suffix.isEmpty ||
    (_validCloseSuffixStart.hasMatch(suffix) && _hasBalancedBrackets(suffix));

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

GreenNode? _unwrapOperandNode(GreenNode? node) {
  var current = node;
  while (current != null) {
    if (current is EquationRowNode && current.children.length == 1) {
      current = current.children.single;
    } else if (current is StyleNode && current.children.length == 1) {
      current = current.children.single;
    } else {
      break;
    }
  }
  return current;
}

GreenNode? _lastMeaningfulNode(GreenNode? node) {
  final current = _unwrapOperandNode(node);
  if (current is EquationRowNode) {
    for (var i = current.children.length - 1; i >= 0; i--) {
      final item = current.children[i];
      if (item is SpaceNode && (item.alignerOrSpacer || item.width.value <= 0)) {
        continue;
      }
      return _lastMeaningfulNode(item);
    }
    return null;
  }
  if (current is StyleNode) {
    for (var i = current.children.length - 1; i >= 0; i--) {
      final item = current.children[i];
      if (item is SpaceNode && (item.alignerOrSpacer || item.width.value <= 0)) {
        continue;
      }
      return _lastMeaningfulNode(item);
    }
    return null;
  }
  return current;
}

bool _isFunctionNode(GreenNode? node) =>
    _unwrapOperandNode(node) is FunctionNode;

bool _isPrefixOperatorNode(GreenNode? node) {
  final unwrapped = _unwrapOperandNode(node);
  return unwrapped is FunctionNode || unwrapped is NaryOperatorNode;
}

String _functionBaseName(GreenNode? node, _Child child) {
  var current = _unwrapOperandNode(node);
  while (current != null) {
    if (current is MultiscriptsNode) {
      current = _unwrapOperandNode(current.base);
    } else if (current is UnderNode) {
      current = _unwrapOperandNode(current.base);
    } else if (current is OverNode) {
      current = _unwrapOperandNode(current.base);
    } else {
      break;
    }
  }
  return child(current).replaceAll(RegExp(r'\s+'), '');
}

({String prefix, GreenNode? tailNode, String tailValue}) _splitScopeBinder(
  GreenNode? node,
  String fullValue,
  _Child child,
) {
  final unwrapped = _unwrapOperandNode(node);
  if (unwrapped is NaryOperatorNode) {
    final head =
        '${_symbol(unwrapped.operator)}${_scripts(unwrapped.lowerLimit, unwrapped.upperLimit, child)}';
    if (fullValue.startsWith(head) && fullValue.length > head.length) {
      final inner = _splitScopeBinder(
        unwrapped.naryand,
        fullValue.substring(head.length),
        child,
      );
      return (
        prefix: '$head${inner.prefix}',
        tailNode: inner.tailNode,
        tailValue: inner.tailValue,
      );
    }
  }
  if (unwrapped is FunctionNode &&
      _scopeBinderNames.contains(
        _functionBaseName(unwrapped.functionName, child),
      )) {
    final name = child(unwrapped.functionName);
    final rawArg = child(unwrapped.argument);
    if (rawArg.isNotEmpty) {
      final first = unwrapped.argument.children.firstOrNull;
      final noSpace = first is! FracNode && RegExp(r'^[\s([{]').hasMatch(rawArg);
      final head = noSpace ? name : '$name ';
      if (fullValue.startsWith(head) && fullValue.length > head.length) {
        final inner = _splitScopeBinder(
          unwrapped.argument,
          fullValue.substring(head.length),
          child,
        );
        return (
          prefix: '$head${inner.prefix}',
          tailNode: inner.tailNode,
          tailValue: inner.tailValue,
        );
      }
    }
  }
  return (prefix: '', tailNode: unwrapped, tailValue: fullValue);
}

bool _structuredOperand(GreenNode? node, String value) => switch (node) {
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

void _groupSegmentSlice(
  List<GreenNode?> items,
  List<String> parts,
  List<bool> coalesced,
  int from,
  int to,
  _Child child,
) {
  var hasSlash = false;
  var hasActive = false;
  for (var k = from; k < to; k++) {
    final part = parts[k];
    if (part.isEmpty) continue;
    if (part.contains('/')) hasSlash = true;
    if (!hasActive &&
        (_isPrefixOperatorNode(items[k]) ||
            _structuredOperand(items[k], part))) {
      hasActive = true;
    }
    if (hasSlash && hasActive) break;
  }
  if (!hasSlash || !hasActive) return;

  final sourceBuf = StringBuffer();
  for (var k = from; k < to; k++) {
    sourceBuf.write(parts[k]);
  }
  var localSource = sourceBuf.toString();
  var offset = 0;

  for (var i = from; i < to; i++) {
    final value = parts[i];
    if (value.isEmpty) continue;
    final start = offset;
    final end = start + value.length;
    final node = items[i];
    final isPrefixOp = _isPrefixOperatorNode(node);
    if (!isPrefixOp && !_structuredOperand(node, value)) {
      offset = end;
      continue;
    }

    var updated = value;
    if (!isPrefixOp) {
      updated = groupDivisionOperand(localSource, start, end, value);
    } else if (_hasBalancedBrackets(value)) {
      if (_afterCompactSlash.matchAsPrefix(localSource, start) != null) {
        updated = _rustParsesAsSingleDenominator(value) ? value : '($value)';
      } else {
        var operand = value;
        if (_beforeCompactSlash.matchAsPrefix(localSource, end) != null) {
          final split = _splitScopeBinder(node, value, child);
          if (split.prefix.isNotEmpty && split.tailValue.isNotEmpty) {
            final lastTail = _lastMeaningfulNode(split.tailNode);
            final tailIsStructured =
                _structuredOperand(split.tailNode, split.tailValue) ||
                lastTail is FracNode ||
                lastTail is SqrtNode;
            final tailIsPrefixOp =
                _isPrefixOperatorNode(split.tailNode) ||
                _isPrefixOperatorNode(lastTail) ||
                coalesced[i];
            final scriptTokenCollision =
                _trailingOperandChar.hasMatch(split.prefix) &&
                _leadingOperandChar.hasMatch(split.tailValue);
            final wrapTail =
                scriptTokenCollision ||
                (tailIsStructured && !_isSingleParenGroup(split.tailValue)) ||
                (tailIsPrefixOp &&
                    !_rustParsesAsSingleNumerator(split.tailValue));
            operand = wrapTail ? '${split.prefix}(${split.tailValue})' : value;
          } else {
            operand = _rustParsesAsSingleNumerator(value) ? value : '($value)';
          }
        }
        final afterNonEmptyDenominator =
            start > 0 &&
            localSource[start - 1] != '/' &&
            _afterDenominator.matchAsPrefix(localSource, start) != null;
        final needsSpace =
            afterNonEmptyDenominator &&
            (_isFunctionNode(node) || operand.startsWith('('));
        updated = needsSpace ? ' $operand' : operand;
      }
    }

    if (updated != value) {
      parts[i] = updated;
      localSource =
          '${localSource.substring(0, start)}$updated${localSource.substring(end)}';
      offset = start + updated.length;
    } else {
      offset = end;
    }
  }
}

List<String> _rowParts(List<GreenNode?> items, _Child child) {
  final parts = items.map(child).toList();
  if (!parts.any((part) => part.contains('/'))) return parts;
  final coalesced = List<bool>.filled(items.length, false);
  // Alignment markers are invisible here but split independent cells.
  var segStart = 0;
  for (var idx = 0; idx <= items.length; idx++) {
    final isSplit =
        idx == items.length ||
        (items[idx] is SpaceNode && (items[idx] as SpaceNode).alignerOrSpacer);
    if (!isSplit) continue;
    final segEnd = idx;
    if (segStart < segEnd) {
      for (var i = segEnd - 1; i >= segStart; i--) {
        if (!_isPrefixOperatorNode(items[i]) || parts[i].isEmpty) continue;
        final stack = <String>[];
        if (!_advanceBrackets(parts[i], stack) || stack.isEmpty) continue;
        var closeIdx = -1;
        for (var j = i + 1; j < segEnd && closeIdx == -1; j++) {
          final part = parts[j];
          if (part.isEmpty) continue;
          for (var k = 0; k < part.length; k++) {
            final ch = part[k];
            if (ch == '⟦') {
              final after = _skipStructuredBlock(part, k);
              if (after == -1) {
                j = segEnd;
                break;
              }
              k = after - 1;
              continue;
            }
            final expected = _openToClose[ch];
            if (expected != null) {
              stack.add(expected);
            } else if (_closeSet.contains(ch)) {
              if (stack.isEmpty || stack.removeLast() != ch) {
                j = segEnd;
                break;
              }
              if (stack.isEmpty) {
                if (_closesItemSuffixValid(part.substring(k + 1))) {
                  closeIdx = j;
                }
                j = segEnd;
                break;
              }
            }
          }
        }
        if (closeIdx != -1) {
          if (i + 1 < closeIdx) {
            _groupSegmentSlice(items, parts, coalesced, i + 1, closeIdx, child);
          }
          parts[i] = parts.sublist(i, closeIdx + 1).join();
          for (var m = i + 1; m <= closeIdx; m++) {
            parts[m] = '';
          }
          coalesced[i] = true;
        }
      }
      _groupSegmentSlice(items, parts, coalesced, segStart, segEnd, child);
    }
    segStart = idx + 1;
  }
  return parts;
}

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
  if (n.presub != null || n.presup != null) {
    throw const FormatException('Prescripts');
  }
  final base = child(n.base);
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
  final parts = _rowParts(unwrapped, child);
  final cells = <String>[];
  var cell = StringBuffer();
  var inside = false;
  for (var i = 0; i < unwrapped.length; i++) {
    final item = unwrapped[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      if (inside) {
        cells.add(cell.toString());
        cell = StringBuffer();
      }
      inside = !inside;
    } else if (inside) {
      cell.write(parts[i]);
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
  final parts = _rowParts(items, child);
  var columns = 0;
  final out = StringBuffer();
  for (var i = 0; i < items.length; i++) {
    final item = items[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      columns++;
      if (columns.isEven && i + 1 < items.length) out.write('  ');
    } else {
      out.write(parts[i]);
    }
  }
  return out.toString();
}
