import 'dart:convert' show jsonEncode;
import 'dart:ui' show FontStyle;

import 'package:flutter_math_fork/ast.dart';

import 'course_latex.dart';

const staggeredScriptSeparator = '\u2060';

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
String _symbol(String s, {Mode mode = Mode.math}) {
  if (mode == Mode.math) {
    if (s == '⟦') return '〚';
    if (s == '⟧') return '〛';
  }
  return const {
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
        '⟼': '↦',
        '⪯': '≼',
        '⪰': '≽',
      }[s] ??
      s;
}
String _group(String s) {
  if (s.runes.length <= 1) return s;
  const pairs = {
    '(': ')',
    '[': ']',
    '{': '}',
    '⟨': '⟩',
    '〚': '〛',
    '⟪': '⟫',
    '⟦': '⟧',
    '⌜': '⌝',
    '⌞': '⌟',
  };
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
  if (s.length >= 5 &&
      s.startsWith('||') &&
      s.endsWith('||') &&
      !s.substring(2, s.length - 2).contains('||')) {
    return s;
  }
  if (s.length >= 3 &&
      s.startsWith('|') &&
      s.endsWith('|') &&
      !s.startsWith('||') &&
      !s.endsWith('||') &&
      !s.substring(1, s.length - 1).contains('|')) {
    return s;
  }
  return '($s)';
}

bool _uprightLabel(GreenNode? node, String text) {
  if (node is EquationRowNode && node.children.length == 1) {
    return _uprightLabel(node.children.single, text);
  }
  if (node is! StyleNode ||
      !RegExp(r'^-?[A-Za-z]+(?:[- ][A-Za-z]+)*$').hasMatch(text)) {
    return false;
  }
  final font = node.optionsDiff.mathFontOptions;
  // Upright labels and element symbols must not gain literal parentheses:
  // SO₄ is chemically different from (SO)₄, and arg maxₓ avoids (arg max)ₓ.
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
  if (n is SymbolNode) return _symbol(n.symbol, mode: n.mode);
  if (n is EquationRowNode) return _rowParts(n.children, child).join();
  if (n is StyleNode) return _styled(n, child);
  if (n is FracNode) return _fraction(n, mode, child);
  if (n is SqrtNode) return _root(n, child);
  if (n is MultiscriptsNode) return _multiscript(n, child);
  if (n is NaryOperatorNode) {
    return '${_symbol(n.operator)}${_scripts(n.lowerLimit, n.upperLimit, child)}${child(n.naryand)}';
  }
  if (n is FunctionNode) return _function(n, child);
  if (n is AccentNode) return _accent(n, child);
  if (n is AccentUnderNode) return _underAccent(n, child);
  if (n is OverNode) return _over(n, child);
  if (n is UnderNode) return _under(n, child);
  if (n is StretchyOpNode) {
    return '${_symbol(n.symbol)}${_scripts(n.below, n.above, child)}';
  }
  if (n is LeftRightNode) return _delimited(n, child);
  if (n is MatrixNode) return _matrix(n, mode, child);
  if (n is EquationArrayNode) return _equationArray(n, mode, child);
  if (n is EnclosureNode) return _enclosure(n, child);
  if (n is PhantomNode) {
    final rendered = child(n.phantomChild);
    if (n.zeroWidth || rendered.isEmpty || rendered.startsWith('panache:')) {
      return '';
    }
    return mode == 'cases' ? '  ' : ' ';
  }
  if (n is SpaceNode) return _space(n, mode);
  throw FormatException('Unsupported ${n.runtimeType}');
}

typedef _Child = String Function(GreenNode?, [String?]);

// Match the same unspaced operands as crates/handwriting-core/src/text/math.rs
// (slash_fraction). For a bare TeX command, neighboring structured operands
// may still be in source notation; _bigOperatorChars and _rustParsesAsSingle*
// keep AST prefix functions and big operators aligned with the Rust parser.
const _operandChars = r'\p{L}\p{N}.%⁺⁻⁼⁽⁾₊₋₌₍₎';
const _bigOperatorChars = '∑∏∐∫∬∭⨌∮∯∰∲∳⋀⋁⋂⋃⨀⨁⨂⨄⨆';
final _afterCompactSlash = RegExp('(?<=[$_operandChars)}⟧]/)', unicode: true);
final _beforeCompactSlash = RegExp(
  '/(?:[$_operandChars(√∛∜⟦$_bigOperatorChars]|'
  r'\\(?:[dt]?frac|nicefrac|sfrac|sqrt|[bx]?cancel)(?![A-Za-z]))',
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
  r'^[\^_′″‴⁗‵‶‷°\u0300-\u0332\u20d7⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱˣʸᵏᵐ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵧ]',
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
      operand.startsWith('(') ||
      _fractions.containsValue(value);
  return needsBoundary && _afterDenominator.matchAsPrefix(source, start) != null
      ? ' $operand'
      : operand;
}

GreenNode? _unwrapStyledSingle(GreenNode? node) {
  var current = node;
  while (current != null) {
    if (current is EquationRowNode && current.children.length == 1) {
      current = current.children.single;
    } else if (current is StyleNode &&
        current.children.length == 1 &&
        current.optionsDiff.mathFontOptions == null) {
      current = current.children.single;
    } else {
      break;
    }
  }
  return current;
}

final _controlChars = RegExp(r'[\x00-\x1f\x7f-\x9f]');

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

void _groupSegmentSlice(
  List<GreenNode?> items,
  List<String> parts,
  List<bool> coalesced,
  List<bool> staggered,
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
        (staggered[k] ||
            _isPrefixOperatorNode(items[k]) ||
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
    if (!isPrefixOp && !staggered[i] && !_structuredOperand(node, value)) {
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

void _groupCompactSlashes(
  List<GreenNode?> items,
  List<String> parts,
  List<bool> aligners,
  List<bool> staggered,
  _Child child,
) {
  final coalesced = List<bool>.filled(items.length, false);
  // Alignment markers are invisible here but split independent cells.
  var segStart = 0;
  for (var idx = 0; idx <= items.length; idx++) {
    final isSplit = idx == items.length || aligners[idx];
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
            _groupSegmentSlice(
              items,
              parts,
              coalesced,
              staggered,
              i + 1,
              closeIdx,
              child,
            );
          }
          parts[i] = parts.sublist(i, closeIdx + 1).join();
          for (var m = i + 1; m <= closeIdx; m++) {
            parts[m] = '';
          }
          coalesced[i] = true;
        }
      }
      _groupSegmentSlice(
        items,
        parts,
        coalesced,
        staggered,
        segStart,
        segEnd,
        child,
      );
    }
    segStart = idx + 1;
  }
}

bool _isEmptyAstNode(GreenNode? node) => switch (node) {
  null => true,
  EquationRowNode() => node.children.every(_isEmptyAstNode),
  StyleNode() => node.children.every(_isEmptyAstNode),
  _ => false,
};

bool _endsWithMultiscript(GreenNode? node) => switch (node) {
  MultiscriptsNode(sub: final s, sup: final u) => s != null || u != null,
  EquationRowNode() =>
    node.children.isNotEmpty && _endsWithMultiscript(node.children.last),
  StyleNode() =>
    node.children.isNotEmpty && _endsWithMultiscript(node.children.last),
  _ => false,
};

bool _startsWithEmptyBaseMultiscript(GreenNode? node) => switch (node) {
  MultiscriptsNode(
    base: final b,
    sub: final s,
    sup: final u,
    presub: null,
    presup: null,
  ) =>
    (s != null || u != null) && _isEmptyAstNode(b),
  EquationRowNode() when node.children.length == 1 =>
    _startsWithEmptyBaseMultiscript(node.children.single),
  StyleNode() when node.children.length == 1 =>
    _startsWithEmptyBaseMultiscript(node.children.single),
  _ => false,
};

bool _canAttachTrailingEmptyScript(GreenNode? prevNode, String prevText) =>
    prevNode != null &&
    prevNode is! SpaceNode &&
    prevText.isNotEmpty &&
    !RegExp(r'[\s+\-=,;/<>≤≥(\[{|]$').hasMatch(prevText);

bool _structuredOperand(GreenNode? node, String value) =>
    value.startsWith('⟦ prescript:') ||
    switch (node) {
      FracNode(:final barSize) => barSize == null || barSize.value > 0,
      SqrtNode() => true,
      EnclosureNode() => value.startsWith('⟦ cancel'),
      MultiscriptsNode() =>
        value.startsWith('⟦ eval') ||
            value.contains('^(') ||
            value.contains('_(') ||
            value.contains(staggeredScriptSeparator) ||
            _structuredOperand(node.base, value),
      EquationRowNode() when node.children.length == 1 => _structuredOperand(
        node.children.single,
        value,
      ),
      StyleNode() when node.children.length == 1 => _structuredOperand(
        node.children.single,
        value,
      ),
      LeftRightNode() => value.startsWith('⟦ binom:'),
      _ => false,
    };

bool _needsStructuredQuotes(String value) {
  if (value.trim() != value ||
      RegExp(r'["\\]|[\x00-\x1f\x7f-\x9f]').hasMatch(value)) {
    return true;
  }
  final stack = <String>[];
  for (var i = 0; i < value.length; i++) {
    switch (value[i]) {
      case '(':
        stack.add(')');
      case '[':
        stack.add(']');
      case '{':
        stack.add('}');
      case '⟦':
        stack.add('⟧');
      case ')' || ']' || '}' || '⟧':
        if (stack.isEmpty || stack.removeLast() != value[i]) return true;
      case ';' || '=':
        if (stack.isEmpty) return true;
    }
  }
  return stack.isNotEmpty;
}

String _encodeStructuredField(String value) =>
    _needsStructuredQuotes(value) ? jsonEncode(value) : value;

String _buildCancelProtocol(String rawBody, String header) {
  final body = rawBody.trim();
  if (body.isEmpty) {
    throw const FormatException('Empty cancel argument');
  }
  if (RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(body)) {
    throw const FormatException('Control character in cancel');
  }
  final fields = '$header: ${_encodeStructuredField(body)}';
  if (fields.length > 16000) {
    throw const FormatException('Cancel exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
}

String _binomial(FracNode n, _Child child) {
  final upper = child(n.numerator).trim();
  final lower = child(n.denominator).trim();
  if (upper.isEmpty || lower.isEmpty) {
    throw const FormatException('Empty binomial argument');
  }
  if (RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(upper) ||
      RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(lower)) {
    throw const FormatException('Control character in binomial');
  }
  final fields =
      'binom: ${_encodeStructuredField(upper)} ; ${_encodeStructuredField(lower)}';
  if (fields.length > 16000) {
    throw const FormatException('Binomial exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
}

const _binomDelimNames = {
  '(': 'paren',
  ')': 'paren',
  '[': 'bracket',
  ']': 'bracket',
  '{': 'brace',
  '}': 'brace',
  '|': 'bar',
  '||': 'dbar',
  '⟨': 'angle',
  '⟩': 'angle',
  '⌊': 'floor',
  '⌋': 'floor',
  '⌈': 'ceil',
  '⌉': 'ceil',
  '': 'none',
};

String _styledBinomial(
  FracNode n,
  String leftSpec,
  String rightSpec,
  String mode,
  _Child child,
) {
  final childMode = mode == 'script' ? 'script' : 'standalone';
  final upper = child(n.numerator, childMode).trim();
  final lower = child(n.denominator, childMode).trim();
  if (upper.isEmpty || lower.isEmpty) {
    throw const FormatException('Empty binomial argument');
  }
  if (_controlChars.hasMatch(upper) || _controlChars.hasMatch(lower)) {
    throw const FormatException('Control character in binomial');
  }
  if (mode == 'script' && leftSpec == 'none' && rightSpec == 'none') {
    return '$upper, $lower';
  }
  final spec = leftSpec == rightSpec ? leftSpec : '$leftSpec,$rightSpec';
  final fields =
      'binom[$spec]: ${_encodeStructuredField(upper)} ; ${_encodeStructuredField(lower)}';
  if (fields.length > 16000) {
    throw const FormatException('Binomial exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
}

String? _extractPanacheMarker(GreenNode? node, _Child child) {
  final raw = _unwrapSingle(node);
  if (raw is! PhantomNode) return null;
  final text = child(raw.phantomChild).trim();
  return text.startsWith('panache:') ? text : null;
}

String? _extractSideLabel(GreenNode? node, String expected, _Child child) {
  final raw = _unwrapSingle(node);
  final List<GreenNode?>? children = switch (raw) {
    EquationRowNode(:final children) => children,
    StyleNode(:final children) => children,
    _ => null,
  };
  if (children == null || children.isEmpty) return null;
  if (_extractPanacheMarker(children.first, child) != expected) return null;
  return _rowParts(children.sublist(1), child).join().trim();
}

String _buildInferenceProtocol(
  String bar,
  List<String> premises,
  String conclusion, {
  String left = '',
  String right = '',
}) {
  final header = switch (bar) {
    'double' => 'infer[double]',
    'none' => 'infer[none]',
    _ => 'infer',
  };
  final buf = StringBuffer('$header: ${_encodeStructuredField(conclusion)}');
  for (final p in premises) {
    final trimmed = p.trim();
    if (trimmed.isNotEmpty) {
      buf.write(' ; p=${_encodeStructuredField(trimmed)}');
    }
  }
  if (left.trim().isNotEmpty) {
    buf.write(' ; left=${_encodeStructuredField(left.trim())}');
  }
  if (right.trim().isNotEmpty) {
    buf.write(' ; right=${_encodeStructuredField(right.trim())}');
  }
  final fields = buf.toString();
  if (fields.length > 16000) {
    throw const FormatException('Inference rule exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
}

String _buildVerticalArrowProtocol(
  String kind, {
  String left = '',
  String right = '',
}) {
  final buf = StringBuffer('varrow: $kind');
  if (left.trim().isNotEmpty) {
    buf.write(' ; left=${_encodeStructuredField(left.trim())}');
  }
  if (right.trim().isNotEmpty) {
    buf.write(' ; right=${_encodeStructuredField(right.trim())}');
  }
  final fields = buf.toString();
  if (fields.length > 16000) {
    throw const FormatException('Vertical arrow exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
}

bool _isInferenceProtocol(String text) =>
    text.startsWith('⟦ infer:') ||
    text.startsWith('⟦ infer[double]:') ||
    text.startsWith('⟦ infer[none]:');

String _appendInferenceLabel(String proto, String key, String value) {
  if (value.trim().isEmpty || !proto.endsWith(' ⟧')) return proto;
  final inner = proto.substring(0, proto.length - 2);
  final next = '$inner ; $key=${_encodeStructuredField(value.trim())} ⟧';
  if (next.length > 16002) {
    throw const FormatException('Inference rule exceeds protocol limit');
  }
  return next;
}
final _baseBeforeRadical = RegExp(
  r'[\p{L}\p{N})\]}|⁰¹²³⁴⁵⁶⁷⁸⁹ⁿ⁺⁻⁼⁽⁾ⁱˣʸᵏᵐ₊₋₌₍₎]$',
  unicode: true,
);
final _unicodeIndexedRadicalStart = RegExp(r'^[⁰¹²³⁴⁵⁶⁷⁸⁹ⁿⁱˣʸᵏᵐ]+√');

bool needsSpaceBeforeUnicodeRadical(String previous, String next) =>
    previous.isNotEmpty &&
    _baseBeforeRadical.hasMatch(previous) &&
    _unicodeIndexedRadicalStart.hasMatch(next);

bool _isIndexedUnicodeRadical(GreenNode? node, String value) {
  while (true) {
    if (node is EquationRowNode && node.children.length == 1) {
      node = node.children.single;
    } else if (node is StyleNode && node.children.length == 1) {
      node = node.children.single;
    } else if (node is MultiscriptsNode) {
      node = node.base;
    } else {
      break;
    }
  }
  return node is SqrtNode &&
      node.index != null &&
      _unicodeIndexedRadicalStart.hasMatch(value);
}

String _buildEvalProtocol(
  String body, {
  String lower = '',
  String upper = '',
  bool doubleBar = false,
}) {
  final trimmedBody = body.trim();
  final trimmedLower = lower.trim();
  final trimmedUpper = upper.trim();
  if (trimmedBody.isEmpty || (trimmedLower.isEmpty && trimmedUpper.isEmpty)) {
    throw const FormatException('Invalid evaluation bar');
  }
  if (RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(trimmedBody) ||
      RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(trimmedLower) ||
      RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(trimmedUpper)) {
    throw const FormatException('Control character in evaluation bar');
  }
  final head = doubleBar ? 'eval[double]' : 'eval';
  final buf = StringBuffer('$head: ${_encodeStructuredField(trimmedBody)}');
  if (trimmedLower.isNotEmpty) {
    buf.write(' ; lower=${_encodeStructuredField(trimmedLower)}');
  }
  if (trimmedUpper.isNotEmpty) {
    buf.write(' ; upper=${_encodeStructuredField(trimmedUpper)}');
  }
  final fields = buf.toString();
  if (fields.length > 16000) {
    throw const FormatException('Evaluation bar exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
}

GreenNode? _unwrapSingleRow(GreenNode? node) {
  while (node is EquationRowNode && node.children.length == 1) {
    node = node.children.single;
  }
  return node;
}

SymbolNode? _sizedBarSymbol(GreenNode? node) {
  final unwrapped = _unwrapSingleRow(node);
  if (unwrapped is! SymbolNode) return null;
  final sym = _symbol(unwrapped.symbol);
  if (sym != '|' && sym != '||') return null;
  final family = unwrapped.overrideFont?.fontFamily;
  return (family != null && family.startsWith('Size')) ? unwrapped : null;
}

(MultiscriptsNode, SymbolNode)? _sizedEvalBarScript(GreenNode? node) {
  final unwrapped = _unwrapSingleRow(node);
  if (unwrapped is! MultiscriptsNode) return null;
  if (unwrapped.presub != null || unwrapped.presup != null) return null;
  if (unwrapped.sub == null && unwrapped.sup == null) return null;
  final sym = _sizedBarSymbol(unwrapped.base);
  if (sym == null) return null;
  if (sym.overrideAtomType == AtomType.open ||
      sym.overrideAtomType == AtomType.rel) {
    return null;
  }
  return (unwrapped, sym);
}

const _evalBoundaryTokens = {
  '=',
  '≠',
  '<',
  '>',
  '≤',
  '≥',
  '≈',
  '≡',
  '~',
  '⊂',
  '⊆',
  '⊃',
  '⊇',
  '∈',
  '∉',
  '→',
  '←',
  '↔',
  '⇒',
  '⇐',
  '⇔',
  ',',
  ';',
  ':',
};

String formatStructuredPrescript({
  required String base,
  String? above,
  String? below,
}) {
  final control = RegExp(r'[\x00-\x1f\x7f-\x9f]');
  if (control.hasMatch(base) ||
      (above != null && control.hasMatch(above)) ||
      (below != null && control.hasMatch(below))) {
    throw const FormatException('Control character in prescript');
  }
  final fields = [
    'prescript: ${_encodeStructuredField(base)}',
    if (above != null && above.trim().isNotEmpty)
      'above=${_encodeStructuredField(above)}',
    if (below != null && below.trim().isNotEmpty)
      'below=${_encodeStructuredField(below)}',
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
    if (unwrapped is NaryOperatorNode ||
        (trimmed.runes.length == 1 && _bigOperatorChars.contains(trimmed))) {
      return true;
    }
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

(String, GreenNode)? _mergeEmptyBaseEvalBar(
  GreenNode? current,
  GreenNode? nextNode,
  _Child child,
) {
  final leftRight = _unwrapSingleRow(current);
  if (leftRight is! LeftRightNode ||
      _symbol(leftRight.leftDelim ?? '').isNotEmpty ||
      leftRight.middle.isNotEmpty ||
      leftRight.body.length != 1) {
    return null;
  }
  final right = _symbol(leftRight.rightDelim ?? '');
  if (right != '|' && right != '||') return null;
  final next = _unwrapSingleRow(nextNode);
  if (next is! MultiscriptsNode ||
      next.presub != null ||
      next.presup != null ||
      (next.sub == null && next.sup == null) ||
      child(next.base).trim().isNotEmpty) {
    return null;
  }
  final lower = next.sub == null ? '' : child(next.sub).trim();
  final upper = next.sup == null ? '' : child(next.sup).trim();
  if (lower.isEmpty && upper.isEmpty) return null;
  final body = child(leftRight.body.single);
  final protocol = _buildEvalProtocol(
    body,
    lower: lower,
    upper: upper,
    doubleBar: right == '||',
  );
  return (
    protocol,
    MultiscriptsNode(
      base: EquationRowNode(children: [leftRight]),
      sub: next.sub,
      sup: next.sup,
    ),
  );
}

({List<String> parts, List<GreenNode?> items}) _rowPartsWithItems(
  List<GreenNode?> items,
  _Child child,
) {
  if (items.isNotEmpty) {
    final firstMarker = _extractPanacheMarker(items.first, child);
    if (firstMarker != null && firstMarker.startsWith('panache:varrow:')) {
      final kind = firstMarker.substring('panache:varrow:'.length);
      var left = '';
      var right = '';
      for (final node in items.skip(1)) {
        final l = _extractSideLabel(node, 'panache:left', child);
        if (l != null) {
          left = l;
          continue;
        }
        final r = _extractSideLabel(node, 'panache:right', child);
        if (r != null) {
          right = r;
          continue;
        }
      }
      return (
        parts: [_buildVerticalArrowProtocol(kind, left: left, right: right)],
        items: [items.first],
      );
    }
  }
  final parts = <String>[];
  final keptItems = <GreenNode?>[];
  for (var i = 0; i < items.length; i++) {
    final leftLabel = _extractSideLabel(items[i], 'panache:left', child);
    if (leftLabel != null && i + 1 < items.length) {
      var rule = child(items[i + 1]);
      if (_isInferenceProtocol(rule)) {
        rule = _appendInferenceLabel(rule, 'left', leftLabel);
        var consumed = 1;
        if (i + 2 < items.length) {
          final rightLabel = _extractSideLabel(
            items[i + 2],
            'panache:right',
            child,
          );
          if (rightLabel != null) {
            rule = _appendInferenceLabel(rule, 'right', rightLabel);
            consumed = 2;
          }
        }
        parts.add(rule);
        keptItems.add(items[i + 1]);
        i += consumed;
        continue;
      }
    }
    if (i + 1 < items.length) {
      final evalNode = _mergeEmptyBaseEvalBar(items[i], items[i + 1], child);
      if (evalNode != null) {
        parts.add(evalNode.$1);
        keptItems.add(evalNode.$2);
        i++;
        continue;
      }
    }
    final merged = _mergeEmptyBasePrescript(items, i, child);
    if (merged != null) {
      parts.add(merged);
      keptItems.add(items[i + 1]);
      i++;
      continue;
    }
    var rendered = child(items[i]);
    if (_isInferenceProtocol(rendered) && i + 1 < items.length) {
      final rightLabel = _extractSideLabel(
        items[i + 1],
        'panache:right',
        child,
      );
      if (rightLabel != null) {
        rendered = _appendInferenceLabel(rendered, 'right', rightLabel);
        parts.add(rendered);
        keptItems.add(items[i]);
        i++;
        continue;
      }
    }
    parts.add(rendered);
    keptItems.add(items[i]);
  }
  for (var i = 1; i < keptItems.length; i++) {
    final matched = _sizedEvalBarScript(keptItems[i]);
    if (matched == null) continue;
    final (ms, barSym) = matched;
    var start = i;
    var depth = 0;
    var hitOuterOpen = false;
    for (var j = i - 1; j >= 0; j--) {
      if (keptItems[j] case SpaceNode(alignerOrSpacer: true)) break;
      final p = parts[j].trim();
      if (depth == 0 && _evalBoundaryTokens.contains(p)) break;
      if (depth == 0 && (p == '+' || p == '-')) {
        var unary = true;
        for (var k = j - 1; k >= 0; k--) {
          if (keptItems[k] case SpaceNode(alignerOrSpacer: true)) break;
          final prev = parts[k].trim();
          if (prev.isEmpty) continue;
          if (_evalBoundaryTokens.contains(prev) ||
              RegExp(r'[(\[{⟦]$').hasMatch(prev)) {
            break;
          }
          unary = false;
          break;
        }
        if (unary) start = j;
        break;
      }
      for (var c = p.length - 1; c >= 0; c--) {
        switch (p[c]) {
          case ')' || ']' || '}' || '⟧':
            depth++;
          case '(' || '[' || '{' || '⟦':
            if (depth > 0) {
              depth--;
            } else {
              hitOuterOpen = true;
            }
        }
      }
      if (hitOuterOpen) break;
      if (p.isNotEmpty) start = j;
    }
    if (start >= i) continue;
    final kind = _symbol(barSym.symbol);
    var openMinusClose = 0;
    var ordCount = 0;
    for (var m = start; m < i; m++) {
      if (parts[m].startsWith('⟦ eval')) continue;
      final candidate = _unwrapSingleRow(keptItems[m]);
      final inner = candidate is MultiscriptsNode ? candidate.base : candidate;
      final s = _sizedBarSymbol(inner);
      if (s == null || _symbol(s.symbol) != kind) continue;
      if (s.overrideAtomType == AtomType.open) {
        openMinusClose++;
      } else if (s.overrideAtomType == AtomType.close) {
        openMinusClose--;
      } else if (s.overrideAtomType == AtomType.ord ||
          s.overrideAtomType == null) {
        ordCount++;
      }
    }
    if (openMinusClose > 0 || (openMinusClose == 0 && ordCount.isOdd)) {
      continue;
    }
    final body = parts.sublist(start, i).join().trim();
    final lower = ms.sub == null ? '' : child(ms.sub).trim();
    final upper = ms.sup == null ? '' : child(ms.sup).trim();
    if (body.isEmpty || (lower.isEmpty && upper.isEmpty)) continue;
    for (var k = start; k < i; k++) {
      parts[k] = '';
    }
    parts[i] = _buildEvalProtocol(
      body,
      lower: lower,
      upper: upper,
      doubleBar: kind == '||',
    );
  }
  final staggered = List<bool>.filled(keptItems.length, false);
  final aligners = [
    for (final item in keptItems) item is SpaceNode && item.alignerOrSpacer,
  ];
  var lastActive = -1;
  for (var i = 0; i < keptItems.length; i++) {
    if (aligners[i]) {
      lastActive = i;
      continue;
    }
    if (parts[i].isEmpty) continue;
    if (_startsWithEmptyBaseMultiscript(keptItems[i]) &&
        lastActive >= 0 &&
        !aligners[lastActive]) {
      final needSep =
          _endsWithMultiscript(keptItems[lastActive]) || staggered[lastActive];
      if (needSep ||
          _canAttachTrailingEmptyScript(keptItems[lastActive], parts[lastActive])) {
        keptItems[lastActive] = keptItems[i];
        parts[lastActive] =
            '${parts[lastActive]}${needSep ? staggeredScriptSeparator : ''}${parts[i]}';
        staggered[lastActive] = staggered[lastActive] || needSep;
        parts[i] = '';
        continue;
      }
    }
    lastActive = i;
  }
  if (parts.any((part) => part.contains('/'))) {
    _groupCompactSlashes(keptItems, parts, aligners, staggered, child);
  }
  for (var i = 1; i < parts.length; i++) {
    if (!_isIndexedUnicodeRadical(keptItems[i], parts[i])) continue;
    for (var j = i - 1; j >= 0; j--) {
      if (keptItems[j] case SpaceNode(alignerOrSpacer: true)) break;
      if (parts[j].isEmpty) continue;
      if (_baseBeforeRadical.hasMatch(parts[j])) {
        parts[i] = ' ${parts[i]}';
      }
      break;
    }
  }
  return (parts: parts, items: keptItems);
}

List<String> _rowParts(List<GreenNode?> items, _Child child) =>
    _rowPartsWithItems(items, child).parts;

bool _frakturLabel(GreenNode? node, String text) {
  if (node is EquationRowNode && node.children.length == 1) {
    return _frakturLabel(node.children.single, text);
  }
  if (node is! StyleNode || text.isEmpty || !text.runes.every(isFrakturRune)) {
    return false;
  }
  return node.optionsDiff.mathFontOptions?.fontFamily == 'Fraktur';
}

String _styled(StyleNode n, _Child child) {
  final body = _rowParts(n.children, child).join();
  final family = n.optionsDiff.mathFontOptions?.fontFamily;
  if (family == 'AMS') return _blackboard(body);
  if (family == 'Caligraphic' || family == 'Script') {
    return calligraphicCapitals(body);
  }
  if (family == 'Fraktur') return frakturLetters(body);
  if (family != null &&
      !{'Main', 'Math', 'SansSerif', 'Typewriter'}.contains(family)) {
    throw const FormatException('Unsupported math font');
  }
  return body;
}

String _fraction(FracNode n, String mode, _Child child) {
  if (n.barSize != null && n.barSize!.value < 0) {
    throw const FormatException('Negative fraction bar size');
  }
  final numChildren = n.numerator.children;
  if (numChildren.isNotEmpty) {
    final firstMarker = _extractPanacheMarker(numChildren.first, child);
    if (firstMarker != null && firstMarker.startsWith('panache:infer:')) {
      final bar = firstMarker.substring('panache:infer:'.length);
      final slices = <List<GreenNode?>>[[]];
      for (final node in numChildren.skip(1)) {
        if (_extractPanacheMarker(node, child) == 'panache:sep') {
          slices.add([]);
        } else {
          slices.last.add(node);
        }
      }
      final premises = [
        for (final slice in slices) _rowParts(slice, child).join().trim(),
      ];
      final conclusion = child(n.denominator).trim();
      return _buildInferenceProtocol(bar, premises, conclusion);
    }
  }
  if (n.barSize?.value == 0) {
    return _styledBinomial(n, 'none', 'none', mode, child);
  }
  final numerator = child(n.numerator).trim();
  final denominator = child(n.denominator).trim();
  return _fractions['$numerator/$denominator'] ?? '($numerator)/($denominator)';
}

String _root(SqrtNode n, _Child child) {
  final body = child(n.base);
  if (n.index == null) return '√($body)';
  final rawIndex = child(n.index).trim();
  if (rawIndex.isEmpty) {
    throw const FormatException('Empty root index');
  }
  if (body.trim().isEmpty) {
    throw const FormatException('Empty radical body');
  }
  if (RegExp(r'^[0-9n]+$').hasMatch(rawIndex)) {
    return '${_script(rawIndex, true)}√($body)';
  }
  if (RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(body) ||
      RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(rawIndex)) {
    throw const FormatException('Control character in root');
  }
  final fields =
      'root: ${_encodeStructuredField(body)} ; index=${_encodeStructuredField(rawIndex)}';
  if (fields.length > 16000) {
    throw const FormatException('Root exceeds protocol limit');
  }
  return '⟦ $fields ⟧';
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

GreenNode? _unwrapSingleNode(GreenNode? node) {
  var current = node;
  while (current is EquationRowNode && current.children.length == 1) {
    current = current.children.single;
  }
  return current;
}

bool _isPureLimNode(GreenNode? node) {
  final raw = _unwrapSingleNode(node);
  final List<GreenNode?>? children = switch (raw) {
    StyleNode(:final children) => children,
    EquationRowNode(:final children) => children,
    _ => null,
  };
  if (children == null) return false;
  final letters = StringBuffer();
  for (final item in children) {
    if (item is! SymbolNode) return false;
    letters.write(item.symbol);
  }
  return letters.toString() == 'lim';
}

bool _isLimArrowBelow(GreenNode? node) {
  final raw = _unwrapSingleNode(node);
  return raw is SymbolNode &&
      (_symbol(raw.symbol) == '→' || _symbol(raw.symbol) == '←');
}

bool _isExtendedLimScriptBase(GreenNode? node) {
  final raw = _unwrapSingleNode(node);
  if (raw == null) return false;
  if (raw is AccentNode && raw.label == '¯') return _isPureLimNode(raw.base);
  if (raw is AccentUnderNode && raw.label == '¯') {
    return _isPureLimNode(raw.base);
  }
  if (raw is UnderNode) {
    if (_isPureLimNode(raw.base) && _isLimArrowBelow(raw.below)) return true;
    return _isExtendedLimScriptBase(raw.base);
  }
  if (raw is OverNode) {
    return _isExtendedLimScriptBase(raw.base);
  }
  return false;
}

final _operatorBase = RegExp(
  r'^(?:lim(?:\s+(?:inf|sup))?|liminf|limsup|arg(?:\s+(?:min|max))?|argmin|'
  r'argmax|plim|max|min|sup|inf|det|sin|cos|tan|cot|sec|csc|cosec|tg|ctg|'
  r'cotg|th|cth|sh|ch|arcsin|arccos|arctan|arctg|arcctg|sinh|cosh|tanh|coth|'
  r'exp|log|ln|lg|deg|dim|gcd|hom|ker|Pr|[|]+)$',
);

bool _isAccentedNode(GreenNode? node) => switch (node) {
  AccentNode(:final label) => label != '⏞' && label != '⏟',
  AccentUnderNode(:final label) => label == '¯',
  EquationRowNode() when node.children.length == 1 => _isAccentedNode(
    node.children.single,
  ),
  StyleNode() when node.children.length == 1 => _isAccentedNode(
    node.children.single,
  ),
  _ => false,
};

bool _isCancelNode(GreenNode? node, String value) => switch (node) {
  EnclosureNode() => value.startsWith('⟦ cancel'),
  EquationRowNode() when node.children.length == 1 => _isCancelNode(
    node.children.single,
    value,
  ),
  StyleNode() when node.children.length == 1 => _isCancelNode(
    node.children.single,
    value,
  ),
  _ => false,
};

bool _isBigOperatorScriptBase(GreenNode? node) {
  final raw = _unwrapSingleNode(node);
  return switch (raw) {
    SymbolNode(:final symbol) => _bigOperatorChars.contains(_symbol(symbol)),
    StyleNode(:final children) when children.length == 1 =>
      _isBigOperatorScriptBase(children.single),
    NaryOperatorNode(:final naryand) => naryand.children.isEmpty,
    MultiscriptsNode(:final base, :final presub, :final presup) =>
      presub == null && presup == null && _isBigOperatorScriptBase(base),
    _ => false,
  };
}

bool _isUngroupedScriptBase(GreenNode? node, String base) =>
    _uprightLabel(node, base) ||
    _isExtendedLimScriptBase(node) ||
    _isCancelNode(node, base) ||
    _frakturLabel(node, base) ||
    _isAccentedNode(node) ||
    _operatorBase.hasMatch(base) ||
    _isBigOperatorScriptBase(node);

bool _isOperatorNameNode(GreenNode? node) => switch (_unwrapSingle(node)) {
  StyleNode(:final optionsDiff) =>
    optionsDiff.mathFontOptions?.fontFamily == 'Main' &&
        optionsDiff.mathFontOptions?.fontShape == FontStyle.normal,
  OverNode(:final base) => _isOperatorNameNode(base),
  UnderNode(:final base) => _isOperatorNameNode(base),
  MultiscriptsNode(:final base) => _isOperatorNameNode(base),
  _ => false,
};

String _multiscript(MultiscriptsNode n, _Child child) {
  if (n.presub != null || n.presup != null) {
    final base = child(n.base);
    final above = n.presup == null ? null : child(n.presup, 'script');
    final below = n.presub == null ? null : child(n.presub, 'script');
    if (base.trim().isEmpty ||
        ((above == null || above.trim().isEmpty) &&
            (below == null || below.trim().isEmpty))) {
      throw const FormatException('Invalid prescript');
    }
    final pre = formatStructuredPrescript(base: base, above: above, below: below);
    return '$pre${_scripts(n.sub, n.sup, child)}';
  }
  if (n.sub != null || n.sup != null) {
    final unwrapped = _unwrapSingleRow(n.base);
    if (unwrapped is LeftRightNode &&
        _symbol(unwrapped.leftDelim ?? '').isEmpty &&
        unwrapped.middle.isEmpty &&
        unwrapped.body.length == 1) {
      final right = _symbol(unwrapped.rightDelim ?? '');
      if (right == '|' || right == '||') {
        final lower = n.sub == null ? '' : child(n.sub).trim();
        final upper = n.sup == null ? '' : child(n.sup).trim();
        if (lower.isNotEmpty || upper.isNotEmpty) {
          return _buildEvalProtocol(
            child(unwrapped.body.single),
            lower: lower,
            upper: upper,
            doubleBar: right == '||',
          );
        }
      }
    }
  }
  // flutter_math_fork parses \operatorname(*) (including \limsup/\liminf/
  // \argmin/\argmax/\plim) via parseGroup rather than parseAtom, attaching the
  // operand's scripts outside FunctionNode. Only reparent those operators so
  // explicitly braced standard functions like {\sin x}^2 keep their grouping.
  // Note: {\operatorname{tr} A}^2 is indistinguishable from \operatorname{tr} A^2
  // in the parsed GreenNode tree.
  final rawBase = _unwrapSingle(n.base);
  if (rawBase is FunctionNode &&
      rawBase.argument.children.isNotEmpty &&
      _isOperatorNameNode(rawBase.functionName)) {
    final argWithScripts = EquationRowNode(
      children: [
        MultiscriptsNode(
          base: rawBase.argument,
          sub: n.sub,
          sup: n.sup,
        ),
      ],
    );
    return _function(
      FunctionNode(
        functionName: rawBase.functionName,
        argument: argWithScripts,
      ),
      child,
    );
  }
  final base = child(n.base);
  final ungrouped = _isUngroupedScriptBase(n.base, base);
  return '${ungrouped ? base : _group(base)}${_scripts(n.sub, n.sup, child)}';
}

String _accentGroup(String s) => s.runes.length <= 1 ? s : '($s)';

String _formatBrace({required bool over, required String body, String? label}) {
  if (body.trim().isEmpty) {
    throw const FormatException('Empty horizontal brace body');
  }
  final kind = over ? 'over' : 'under';
  final slot = over ? 'above' : 'below';
  final bodyField = _encodeStructuredField(body);
  if (label == null || label.trim().isEmpty) {
    return '⟦ brace[$kind]: $bodyField ⟧';
  }
  return '⟦ brace[$kind]: $bodyField ; $slot=${_encodeStructuredField(label)} ⟧';
}

String _formatStack(String base, {String? above, String? below}) {
  if (base.trim().isEmpty) {
    throw const FormatException('Empty stack base');
  }
  final hasAbove = above != null && above.trim().isNotEmpty;
  final hasBelow = below != null && below.trim().isNotEmpty;
  if (!hasAbove && !hasBelow) return base;
  final fields = <String>['stack: ${_encodeStructuredField(base)}'];
  if (hasAbove) fields.add('above=${_encodeStructuredField(above)}');
  if (hasBelow) fields.add('below=${_encodeStructuredField(below)}');
  return '⟦ ${fields.join(' ; ')} ⟧';
}

String _accent(AccentNode n, _Child child) {
  if (n.label == '⏞') {
    return _formatBrace(over: true, body: child(n.base));
  }
  final inner = _unwrapSingleRow(n.base);
  if (inner is AccentNode && inner.label == '¨') {
    if (n.label == '˙' || n.label == '¨') {
      final base = child(inner.base);
      final mark = n.label == '˙' ? '\u20db' : '\u20dc';
      return base.isEmpty ? '' : '${_accentGroup(base)}$mark';
    }
  }
  final mark = const {
    '¯': '\u0304',
    '^': '\u0302',
    '→': '\u20d7',
    '←': '\u20d6',
    '↔': '\u20e1',
    '˙': '\u0307',
    '¨': '\u0308',
    '˚': '\u030a',
    '~': '\u0303',
    '˘': '\u0306',
    '´': '\u0301',
    '`': '\u0300',
    'ˇ': '\u030c',
  }[n.label];
  if (mark == null) throw FormatException('Unsupported accent ${n.label}');
  final base = child(n.base);
  if (mark.isEmpty) return base;
  return base.isEmpty
      ? ''
      : '${_isAccentedNode(n.base) ? base : _accentGroup(base)}$mark';
}

double _measurementToPt(Measurement m) {
  final pt = m.unit.toPt;
  if (pt != null) return m.value * pt;
  return switch (m.unit) {
    Unit.em || Unit.cssEm => m.value * 10.0,
    Unit.ex => m.value * 4.3,
    Unit.mu => m.value * (10.0 / 18.0),
    _ => double.nan,
  };
}

double _measurementToEm(Measurement m) => _measurementToPt(m) / 10.0;

bool _isHorizontalBlankRule(SpaceNode n, {required bool allowZeroHeight}) {
  final widthEm = _measurementToEm(n.width);
  final heightPt = _measurementToPt(n.height);
  final shiftPt = _measurementToPt(n.shift);
  if (!widthEm.isFinite || widthEm <= 0) return false;
  if (!heightPt.isFinite || !shiftPt.isFinite) return false;
  final validHeight = allowZeroHeight
      ? (heightPt >= 0 && heightPt <= 2.5)
      : (heightPt > 0 && heightPt <= 2.5);
  return validHeight && shiftPt >= -6.0 && shiftPt <= 3.0;
}

int? _blankUnderlineSpaces(GreenNode? node, _Child child) {
  if (node == null) return 0;
  if (node is EquationRowNode || node is StyleNode) {
    var total = 0;
    for (final item in node.children) {
      final count = _blankUnderlineSpaces(item, child);
      if (count == null) return null;
      total += count;
    }
    return total;
  }
  if (node is SymbolNode) {
    if (node.symbol.isEmpty) return 0;
    if (node.symbol.runes.every(
      (r) => r == 0x20 || r == 0x00a0 || r == 0x3000,
    )) {
      return node.symbol.runes.fold<int>(
        0,
        (sum, r) => sum + (r == 0x3000 ? 4 : 1),
      );
    }
    return null;
  }
  if (node is PhantomNode) {
    final rendered = child(node.phantomChild);
    if (node.zeroWidth) return 0;
    return rendered.runes.fold<int>(
      0,
      (sum, r) => sum + (r > 0x2eff ? 4 : 2),
    );
  }
  if (node is SpaceNode) {
    if (node.alignerOrSpacer) return 0;
    if (node.fill) {
      if (node.width.value <= 0) {
        return _measurementToPt(node.height) >= 0 ? 0 : null;
      }
      if (!_isHorizontalBlankRule(node, allowZeroHeight: true)) return null;
      return (_measurementToEm(node.width) * 4).clamp(1.0, 80.0).round();
    }
    final em = _measurementToEm(node.width);
    if (!em.isFinite || em <= 0) return 0;
    return (em * 4).clamp(1.0, 80.0).round();
  }
  return null;
}

String _underAccent(AccentUnderNode n, _Child child) {
  if (n.label == '⏟') {
    return _formatBrace(over: false, body: child(n.base));
  }
  if (n.label != '¯') {
    throw const FormatException('Unsupported under accent');
  }
  final blankSpaces = _blankUnderlineSpaces(n.base, child);
  if (blankSpaces != null) {
    return blankSpaces == 0 ? '' : '(${' ' * blankSpaces.clamp(2, 80)})\u0332';
  }
  final base = child(n.base);
  return base.isEmpty
      ? ''
      : '${_isAccentedNode(n.base) ? base : _accentGroup(base)}\u0332';
}

String _over(OverNode n, _Child child) {
  final base = _unwrapSingle(n.base);
  final above = child(n.above, 'script');
  if (base is AccentNode && base.label == '⏞') {
    return _formatBrace(over: true, body: child(base.base), label: above);
  }
  if (above.trim().isEmpty) return child(n.base);
  if (base is UnderNode) {
    final inner = _unwrapSingle(base.base);
    if (inner is AccentUnderNode && inner.label == '⏟') {
      return _formatStack(
        _formatBrace(
          over: false,
          body: child(inner.base),
          label: child(base.below, 'script'),
        ),
        above: above,
      );
    }
    return _formatStack(
      child(base.base),
      above: above,
      below: child(base.below, 'script'),
    );
  }
  return _formatStack(child(n.base), above: above);
}

String _under(UnderNode n, _Child child) {
  final base = _unwrapSingle(n.base);
  final below = child(n.below, 'script');
  if (base is AccentUnderNode && base.label == '⏟') {
    return _formatBrace(over: false, body: child(base.base), label: below);
  }
  if (below.trim().isEmpty) return child(n.base);
  if (base is OverNode) {
    final inner = _unwrapSingle(base.base);
    if (inner is AccentNode && inner.label == '⏞') {
      return _formatStack(
        _formatBrace(
          over: true,
          body: child(inner.base),
          label: child(base.above, 'script'),
        ),
        below: below,
      );
    }
    return _formatStack(
      child(base.base),
      above: child(base.above, 'script'),
      below: below,
    );
  }
  final baseText = child(n.base);
  if (baseText == 'lim' && !_isLimArrowBelow(n.below)) {
    return '$baseText${_script(below, false)}';
  }
  return _formatStack(baseText, below: below);
}

String _enclosure(EnclosureNode n, _Child child) {
  final tokens = {
    for (final entry in n.notation)
      for (final token in entry.split(','))
        if (token.trim().isNotEmpty) token.trim(),
  };
  if (tokens.isEmpty) {
    return child(n.base);
  }
  if (tokens.length == 1 && tokens.contains('updiagonalstrike')) {
    return _buildCancelProtocol(child(n.base), 'cancel');
  }
  if (tokens.length == 1 && tokens.contains('downdiagonalstrike')) {
    return _buildCancelProtocol(child(n.base), 'cancel[back]');
  }
  if (tokens.length == 2 &&
      tokens.contains('updiagonalstrike') &&
      tokens.contains('downdiagonalstrike')) {
    return _buildCancelProtocol(child(n.base), 'cancel[cross]');
  }
  throw const FormatException('Mathematical strike enclosure');
}

String _space(SpaceNode n, String mode) {
  if (n.alignerOrSpacer || n.width.value <= 0) return '';
  if (n.fill) {
    final hPt = _measurementToPt(n.height);
    final sPt = _measurementToPt(n.shift);
    final wEm = _measurementToEm(n.width);
    if (wEm.isFinite &&
        wEm > 0 &&
        hPt == 0 &&
        sPt.isFinite &&
        sPt >= -6.0 &&
        sPt <= 3.0) {
      return mode == 'cases' ? '  ' : ' ';
    }
    if (_isHorizontalBlankRule(n, allowZeroHeight: false)) {
      return '(${' ' * (wEm * 4).clamp(2.0, 80.0).round()})\u0332';
    }
    throw const FormatException('Rule');
  }
  return mode == 'cases' ? '  ' : ' ';
}

String _delimited(LeftRightNode n, _Child child) {
  final left = _symbol(n.leftDelim ?? ''), right = _symbol(n.rightDelim ?? '');
  final cases = left == '{' && right.isEmpty;
  final single = n.body.length == 1 ? _unwrapStyledSingle(n.body.first) : null;
  if (single is FracNode && single.barSize?.value == 0) {
    if (left == '(' && right == ')') {
      return _binomial(single, child);
    }
    final leftSpec = _binomDelimNames[left];
    final rightSpec = _binomDelimNames[right];
    if (leftSpec != null && rightSpec != null) {
      return _styledBinomial(single, leftSpec, rightSpec, 'standalone', child);
    }
    return '$left${_styledBinomial(single, 'none', 'none', 'standalone', child)}$right';
  }
  if (single is MatrixNode || single is EquationArrayNode) {
    final kind = const {
      '()': 'pmatrix',
      '[]': 'bmatrix',
      '{}': 'Bmatrix',
      '||': 'vmatrix',
      '||||': 'Vmatrix',
      '{': 'cases',
      '}': 'rcases',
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

bool _balancedCellBrackets(String value) {
  final stack = <String>[];
  for (var i = 0; i < value.length; i++) {
    switch (value[i]) {
      case '(':
        stack.add(')');
      case '[':
        stack.add(']');
      case '{':
        stack.add('}');
      case '⟦':
        stack.add('⟧');
      case ')' || ']' || '}' || '⟧':
        if (stack.isEmpty || stack.removeLast() != value[i]) return false;
    }
  }
  return stack.isEmpty;
}

bool _needsCellQuotes(String value) =>
    value.isEmpty ||
    value.trim() != value ||
    !_balancedCellBrackets(value) ||
    RegExp(r'[;|┆⟦⟧"\\]').hasMatch(value) ||
    value.contains('  ');

String _matrixCell(String value, String mode) {
  if (!(mode == 'standalone' ||
      mode.endsWith('matrix') ||
      mode == 'cases' ||
      mode == 'rcases')) {
    return value;
  }
  return encodeTableCell(value);
}

String encodeTableCell(String value) {
  if (RegExp(r'[\x00-\x1f\x7f]').hasMatch(value)) {
    throw const FormatException('Table cell control character');
  }
  final reserved =
      RegExp(
        r'^\s*(?:matrix|pmatrix|bmatrix|Bmatrix|vmatrix|Vmatrix|cases|rcases):',
      ).hasMatch(value) ||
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
  if (mode == 'cases' || mode == 'rcases') {
    if (ruled) throw const FormatException('Cases rules');
    String cellChild(GreenNode? v, [String? m]) => child(v, m ?? 'standalone');
    final caseRows = <String>[];
    for (final row in n.body) {
      final values = [for (final cell in row) cellChild(cell)];
      final (first, second) = switch (values.length) {
        1 => (values[0], ''),
        2 => (values[0], values[1]),
        _ when mode == 'cases' => (
          values
              .map((value) => value.trim())
              .where((value) => value.isNotEmpty)
              .join(' '),
          '',
        ),
        _ => throw const FormatException('Cases need two columns'),
      };
      caseRows.add(
        '${_matrixCell(first, mode)}  ${_matrixCell(second, mode)}',
      );
    }
    return '⟦ $mode: ${caseRows.join(' ; ')} ⟧';
  }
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
    return lines
        .map((line) => line.trim())
        .where((line) => line.isNotEmpty)
        .join(', ');
  }
  final rows = lines.join(' ; ');
  if (mode == 'standalone') return ruled ? '⟦ $rows ⟧' : '⟦ matrix: $rows ⟧';
  if (mode.endsWith('matrix')) return '⟦ $mode: $rows ⟧';
  return ' $rows ';
}

String _equationArray(EquationArrayNode n, String mode, _Child child) {
  if (n.hlines.any((v) => v != MatrixSeparatorStyle.none)) {
    throw const FormatException('Equation rules');
  }
  final isCases = mode == 'cases' || mode == 'rcases';
  if (isCases && n.addJot) {
    final rows = n.body
        .map(
          (row) => mode == 'cases'
              ? _alignedCasesRow(row.children, child)
              : _alignedRcasesRow(row.children, child),
        )
        .whereType<String>()
        .toList();
    if (rows.isEmpty || rows.length > 32) {
      throw const FormatException('Cases dimensions exceed renderer limits');
    }
    return '⟦ $mode: ${rows.join(' ; ')} ⟧';
  }
  if (isCases && (n.body.isEmpty || n.body.length > 32)) {
    throw const FormatException('Cases dimensions exceed renderer limits');
  }
  final rows = n.body
      .map(
        (row) => isCases
            ? _casesRow(row.children, child, mode)
            : _alignedRow(row.children, child),
      )
      .where((row) => isCases || row.trim().isNotEmpty);
  return isCases ? '⟦ $mode: ${rows.join(' ; ')} ⟧' : rows.join('\n');
}

String? _alignedCasesRow(List<GreenNode?> items, _Child child) {
  String cellChild(GreenNode? v, [String? m]) => child(v, m ?? 'standalone');
  final parts = _rowParts(items, cellChild);
  final pairs = <String>[];
  var buffer = StringBuffer();
  var columns = 0;
  for (var i = 0; i < items.length; i++) {
    final item = items[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      columns++;
      if (columns.isEven) {
        pairs.add(buffer.toString());
        buffer = StringBuffer();
      }
    } else {
      buffer.write(parts[i]);
    }
  }
  if (buffer.isNotEmpty || pairs.isEmpty) {
    pairs.add(buffer.toString());
  }
  while (pairs.length > 1 && pairs.last.trim().isEmpty) {
    pairs.removeLast();
  }
  if (pairs.every((pair) => pair.trim().isEmpty)) return null;
  final first = pairs.first.trim();
  final second = pairs
      .skip(1)
      .map((pair) => pair.trim())
      .where((pair) => pair.isNotEmpty)
      .join(' ');
  return '${_matrixCell(first, 'cases')}  ${_matrixCell(second, 'cases')}';
}

String? _alignedRcasesRow(List<GreenNode?> items, _Child child) {
  String cellChild(GreenNode? v, [String? m]) => child(v, m ?? 'standalone');
  final parts = _rowParts(items, cellChild);
  final pairs = <String>[];
  var buffer = StringBuffer();
  var columns = 0;
  for (var i = 0; i < items.length; i++) {
    final item = items[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      columns++;
      if (columns.isEven) {
        pairs.add(buffer.toString());
        buffer = StringBuffer();
      }
    } else {
      buffer.write(parts[i]);
    }
  }
  if (buffer.isNotEmpty || pairs.isEmpty) {
    pairs.add(buffer.toString());
  }
  while (pairs.length > 1 && pairs.last.trim().isEmpty) {
    pairs.removeLast();
  }
  if (pairs.every((pair) => pair.trim().isEmpty)) return null;
  if (pairs.length > 2) {
    throw const FormatException('Cases need two columns');
  }
  final first = pairs[0].trim();
  final second = pairs.length == 2 ? pairs[1].trim() : '';
  return '${_matrixCell(first, 'rcases')}  ${_matrixCell(second, 'rcases')}';
}

String _casesRow(
  List<GreenNode?> items,
  _Child child, [
  String mode = 'cases',
]) {
  final unwrapped = items.length == 1 && items.single is StyleNode
      ? (items.single as StyleNode).children
      : items;
  String cellChild(GreenNode? v, [String? m]) => child(v, m ?? 'standalone');
  final merged = _rowPartsWithItems(unwrapped, cellChild);
  final parts = merged.parts;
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
      cell.write(parts[i]);
    }
  }
  // A row without & has only its opening aligner. The engine still expects
  // a second, explicitly empty condition cell.
  if (inside && cells.isEmpty) cells.addAll([cell.toString(), '']);
  if (cells.length != 2) {
    throw const FormatException('Cases need two columns');
  }
  return cells.map((value) => _matrixCell(value, mode)).join('  ');
}

String _alignedRow(List<GreenNode?> items, _Child child) {
  final merged = _rowPartsWithItems(items, child);
  final parts = merged.parts;
  var columns = 0;
  final out = StringBuffer();
  for (var i = 0; i < merged.items.length; i++) {
    final item = merged.items[i];
    if (item is SpaceNode && item.alignerOrSpacer) {
      columns++;
      if (columns.isEven && i + 1 < merged.items.length) out.write('  ');
    } else {
      out.write(parts[i]);
    }
  }
  return out.toString();
}
