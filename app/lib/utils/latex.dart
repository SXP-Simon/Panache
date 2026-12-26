import 'dart:convert' show jsonDecode;

import 'package:flutter_math_fork/tex.dart';

import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_engine.dart';
import '../tex_packages/tex_package_syntax.dart';
import 'algorithm_latex.dart';
import 'course_latex.dart';
import 'derivation_latex.dart';
import 'derivative_latex.dart';
import 'document_latex.dart';
import 'inference_latex.dart';
import 'latex_ast.dart';
import 'linear_systems_latex.dart';
import 'math_environment_latex.dart';
import 'math_segments.dart';
import 'physics_latex.dart';
import 'preamble_latex.dart';
import 'prose_latex.dart';
import 'tabular_latex.dart';
import 'tensor_latex.dart';
import 'tikz_diagram.dart';
import 'verb_literal.dart';

final _latexCommand = RegExp(r'\\([A-Za-z]+|.)');

int? _findMathCloseInText(String body, int start, {required String close}) {
  var i = start + (close == r'\)' || close == r'$$' ? 2 : 1);
  while (i < body.length) {
    final c = body[i];
    if (close == r'$' && (c == '\n' || c == '\r')) return null;
    if (c == r'\') {
      final verbEnd = skipProtectedVerbEnd(body, i);
      if (verbEnd != null) {
        i = verbEnd;
        continue;
      }
      if (close == r'\)' &&
          i + 1 < body.length &&
          body[i + 1] == ')' &&
          !isOddPrecedingBackslashes(body, i)) {
        return i;
      }
      i += 2;
      continue;
    }
    if (close == r'$$' &&
        c == r'$' &&
        i + 1 < body.length &&
        body[i + 1] == r'$' &&
        !isOddPrecedingBackslashes(body, i)) {
      return i;
    }
    if (close == r'$' &&
        c == r'$' &&
        !isOddPrecedingBackslashes(body, i) &&
        !(i + 1 < body.length && body[i + 1] == r'$')) {
      return i;
    }
    i++;
  }
  return null;
}

String _escapeAmpersandsInTextBody(String body) {
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < body.length) {
    final ch = body[cursor];
    if (ch == r'\') {
      final verbEnd = skipProtectedVerbEnd(body, cursor);
      if (verbEnd != null) {
        out.write(body.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      if (cursor + 1 < body.length && body[cursor + 1] == '(') {
        final close = _findMathCloseInText(body, cursor, close: r'\)');
        if (close != null) {
          out.write(r'\(');
          out.write(_escapeTextAmpersands(body.substring(cursor + 2, close)));
          out.write(r'\)');
          cursor = close + 2;
          continue;
        }
      }
      if (cursor + 1 < body.length) {
        out.write(body.substring(cursor, cursor + 2));
        cursor += 2;
        continue;
      }
    } else if (ch == r'$') {
      final delim = cursor + 1 < body.length && body[cursor + 1] == r'$'
          ? r'$$'
          : r'$';
      final close = _findMathCloseInText(body, cursor, close: delim);
      if (close != null) {
        out.write(delim);
        out.write(
          _escapeTextAmpersands(body.substring(cursor + delim.length, close)),
        );
        out.write(delim);
        cursor = close + delim.length;
        continue;
      }
    }
    out.write(ch == '&' ? r'\&' : ch);
    cursor++;
  }
  return out.toString();
}

String _escapeTextAmpersands(String source) {
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < source.length) {
    final ch = source[cursor];
    if (ch == r'\') {
      final verbEnd = skipProtectedVerbEnd(source, cursor);
      if (verbEnd != null) {
        out.write(source.substring(cursor, verbEnd));
        cursor = verbEnd;
        continue;
      }
      final cmd = _latexCommand.matchAsPrefix(source, cursor);
      if (cmd == null) {
        out.write(ch);
        cursor++;
        continue;
      }
      final name = cmd[1]!;
      final cmdEnd = cmd.end;
      if (latexTextBoxCommands.contains(name)) {
        var open = cmdEnd;
        while (open < source.length && source[open].trim().isEmpty) {
          open++;
        }
        if (open < source.length && source[open] == '{') {
          var depth = 1;
          var i = open + 1;
          while (i < source.length && depth > 0) {
            if (source[i] == r'\') {
              final nestedVerbEnd = skipProtectedVerbEnd(source, i);
              if (nestedVerbEnd != null) {
                i = nestedVerbEnd;
                continue;
              }
              i += 2;
              continue;
            }
            if (source[i] == '{') depth++;
            if (source[i] == '}' && --depth == 0) break;
            i++;
          }
          if (depth == 0) {
            out.write(source.substring(cursor, open + 1));
            out.write(
              _escapeAmpersandsInTextBody(source.substring(open + 1, i)),
            );
            out.write('}');
            cursor = i + 1;
            continue;
          }
        }
      }
      out.write(cmd[0]!);
      cursor = cmdEnd;
      continue;
    }
    out.write(ch);
    cursor++;
  }
  return out.toString();
}

String? _formula(
  String source, [
  LinearSystemsState? linearSystemsState,
  bool normalizeLinearSystems = true,
]) {
  final saved = normalizeLinearSystems ? linearSystemsState?.clone() : null;
  final result = convertTikzDiagrams(
    source,
    (tex) => _parsedFormula(tex, linearSystemsState, normalizeLinearSystems),
  );
  // A diagram that keeps its source must not leave settings from its labels.
  if (result == null && saved != null) linearSystemsState!.restoreFrom(saved);
  return result;
}

String? _parsedFormula(
  String source,
  LinearSystemsState? linearSystemsState,
  bool normalizeLinearSystems,
) {
  if (!withinMathBudget(source)) return null;
  source = normalizeTabularLatex(source);
  source = normalizeMathEnvironments(source);
  // The upstream AST retains only one separator per edge. Keep formulas with
  // repeated rules verbatim rather than silently losing an augmented group.
  if (RegExp(
        r'\\begin\{(?:d?array|subarray)\}\s*\{[^{}]*[|:][ \t]*[|:][^{}]*\}',
      ).hasMatch(source) ||
      RegExp(r'\\h(?:dash)?line\s*\\h(?:dash)?line').hasMatch(source)) {
    return null;
  }
  final savedLinearState = normalizeLinearSystems
      ? linearSystemsState?.clone()
      : null;
  try {
    var normalized = source;
    if (hasDerivationLatexConstruct(normalized)) {
      final derivation = tryNormalizeDerivationLatex(normalized);
      if (derivation == null) return null;
      normalized = derivation;
    }
    normalized = _escapeTextAmpersands(normalized);
    normalized = normalized.replaceAllMapped(
      RegExp(
        r'\\(begin|end)\{(equation\*?|align\*?|gather\*?|gathered|split|multline\*?|flalign\*?)\}',
      ),
      (m) => '\\${m[1]}{aligned}',
    );
    normalized = normalized.replaceAllMapped(
      RegExp(r'\\(begin|end)\{dcases\}'),
      (m) => '\\${m[1]}{cases}',
    );
    normalized = normalized.replaceAllMapped(
      RegExp(r'\\(?:bm|bold)(?![a-zA-Z])'),
      (_) => r'\boldsymbol',
    );
    // alignedat retains the declared column budget in the upstream AST parser.
    normalized = normalized.replaceAllMapped(
      RegExp(r'\\(begin|end)\{alignat\*?\}'),
      (m) => '\\${m[1]}{alignedat}',
    );
    // flutter_math_fork 0.7.4 incorrectly gives Vmatrix a single-bar delimiter.
    normalized = normalized
        .replaceAll(r'\begin{Vmatrix}', r'\left\Vert\begin{matrix}')
        .replaceAll(r'\end{Vmatrix}', r'\end{matrix}\right\Vert');
    final courseNormalized = normalizeCourseLatex(
      normalized,
      linearSystemsState: normalizeLinearSystems ? linearSystemsState : null,
      normalizeLinearSystems: normalizeLinearSystems,
    );
    if (normalizeLinearSystems &&
        hasLinearSystemsCommand(source) &&
        courseNormalized.trim().isEmpty) {
      return '';
    }
    if (hasDerivationLatexConstruct(courseNormalized) &&
        tryNormalizeDerivationLatex(courseNormalized) == null) {
      return null;
    }
    final tree = TexParser(
      courseNormalized,
      const TexParserSettings(
        displayMode: true,
        throwOnError: true,
        maxExpand: 500,
        strict: Strict.ignore,
      ),
    ).parse();
    return renderLatexNode(tree);
  } on Object {
    if (savedLinearState != null) {
      linearSystemsState!.restoreFrom(savedLinearState);
    }
    return null;
  }
}

final _parenthesizedScript = RegExp(r'[_^]\(');

bool _isBare(String text) {
  if (!RegExp(r'[\\^_]').hasMatch(text) ||
      _parenthesizedScript.hasMatch(text)) {
    return false;
  }
  final rest = text
      .replaceAll(
        RegExp(r'\\(?:text|mbox|hbox|operatorname\*?|mathrm)\s*\{[^{}]*\}'),
        ' ',
      )
      .replaceAll(RegExp(r'\\[a-zA-Z]+|\\.'), ' ')
      .replaceAll(RegExp(r'\b(?:sin|cos|tan|log|ln|lim|max|min|det)\b'), ' ');
  return !RegExp(r'[a-zA-Z]{2,}').hasMatch(rest) &&
      rest.runes.every((r) => r <= 127);
}

int _argumentEnd(String text, int start) {
  if (start >= text.length) return start;
  var cursor = start;
  if (text[cursor] == '{' || text[cursor] == '[' || text[cursor] == '(') {
    final open = text[cursor],
        close = open == '{'
            ? '}'
            : open == '('
            ? ')'
            : ']';
    var depth = 1;
    while (++cursor < text.length && depth > 0) {
      if (text[cursor] == r'\') {
        final verbEnd = skipProtectedVerbEnd(text, cursor);
        if (verbEnd != null) {
          cursor = verbEnd - 1;
          continue;
        }
        cursor++;
        continue;
      }
      if (text[cursor] == open) depth++;
      if (text[cursor] == close) depth--;
    }
    return depth > 0 ? start : cursor;
  }
  final token = RegExp(r'^(?:\\[a-zA-Z]+|\\.|[^\s])')
      .firstMatch(text.substring(cursor));
  if (token == null) return start;
  final raw = token[0]!;
  cursor += raw.length;
  if (raw.length > 1 && raw[0] == r'\') {
    final name = raw.substring(1);
    final arity = _commandArity(name);
    if (arity > 0) {
      if (name == 'sqrt') {
        final next = _spaces.matchAsPrefix(text, cursor)!.end;
        if (next < text.length && text[next] == '[') {
          final afterOpt = _argumentEnd(text, next);
          if (afterOpt == next) return start;
          cursor = afterOpt;
        }
      }
      for (var i = 0; i < arity; i++) {
        final next = _spaces.matchAsPrefix(text, cursor)!.end;
        if (next >= text.length || text[next] != '{') return start;
        final after = _argumentEnd(text, next);
        if (after == next) return start;
        cursor = after;
      }
    }
  }
  return cursor;
}

String _bareText(
  String text, [
  _Conversion? conversion,
  bool physicsNormalized = false,
]) {
  final lines = text.split('\n');
  return [
    for (var i = 0; i < lines.length; i++)
      _bareLine(
        lines[i],
        hasNextLine: i < lines.length - 1,
        conversion: conversion,
        physicsNormalized: physicsNormalized,
      ),
  ].join('\n');
}

final _lineBreak = RegExp(r'\\\\[ \t]*(?:\[[^\]]*\])?[ \t]*$');
final _bareItemPrefix = RegExp(r'^([ \t]*\([0-9]+\)[ \t]+)(.+)$');

String _bareLine(
  String line, {
  required bool hasNextLine,
  _Conversion? conversion,
  bool physicsNormalized = false,
}) {
  if (!withinMathBudget(line)) return line;
  if (hasDerivationLatexConstruct(line)) {
    final normalized = tryNormalizeDerivationLatex(
      line,
      isOverridden: (name) => conversion?.packages.commandArity(name) != null,
    );
    if (normalized == null) return line;
    if (normalized != line) {
      final result = _bareLine(
        normalized,
        hasNextLine: hasNextLine,
        conversion: conversion,
      );
      if (result == normalized &&
          (hasDerivationLatexConstruct(normalized) ||
              normalized.contains(r'\'))) {
        return line;
      }
      return result;
    }
  }
  // Keep all physics arguments in view before the generic token scanner.
  if (!physicsNormalized) {
    final hasActivePhysics = hasActivePhysicsLatexCommand(line);
    final hasDerivative = hasDerivativeLatexCommand(line);
    if (hasActivePhysics || hasDerivative) {
      bool isOverridden(String name) =>
          conversion?.packages.commandArity(name) != null;
      if (hasDerivative &&
          tryNormalizeDerivativeLatex(line, isOverridden: isOverridden) ==
              null) {
        return line;
      }
      var current = line;
      if (hasActivePhysics) {
        final afterPhysics = tryNormalizePhysicsLatex(line);
        if (afterPhysics == null) return line;
        current = afterPhysics;
      }
      final afterBoth = hasDerivative
          ? tryNormalizeDerivativeLatex(current, isOverridden: isOverridden)
          : current;
      if (afterBoth == null) return line;
      if (afterBoth != line) {
        final result = _bareLine(
          afterBoth,
          hasNextLine: hasNextLine,
          conversion: conversion,
          physicsNormalized: true,
        );
        return result == afterBoth ? line : result;
      }
    }
  }
  if (_lineBreak.hasMatch(line)) {
    final prefix = line.replaceFirst(_lineBreak, '');
    return '${_bareText(prefix, conversion)}${hasNextLine ? '' : '\n'}';
  }
  final item = _bareItemPrefix.firstMatch(line);
  if (item != null && _isBare(item[2]!.trim())) {
    var converted = (conversion?.formula ?? _formula)(item[2]!.trim());
    if (converted != null) {
      if (hasNextLine && converted.endsWith('\n')) {
        converted = converted.substring(0, converted.length - 1);
      }
      return '${item[1]}$converted${RegExp(r'\s*$').firstMatch(line)![0]}';
    }
  }
  if (_isBare(line.trim())) {
    var converted = (conversion?.formula ?? _formula)(line.trim());
    if (converted == null) return line;
    if (hasNextLine && converted.endsWith('\n')) {
      converted = converted.substring(0, converted.length - 1);
    }
    return '${RegExp(r'^\s*').firstMatch(line)![0]}$converted${RegExp(r'\s*$').firstMatch(line)![0]}';
  }
  return _convertBareTokens(line, conversion);
}

final _bareCommand = RegExp(
  r'\\([a-zA-Z]+|[^a-zA-Z\n])|'
  r'(?:(?<![\w])(\d*[a-zA-Z]|[0-9])((?:[_^](?:\{[^{}]*\}|\\[a-zA-Z]+|[a-zA-Z0-9]|[+-](?![a-zA-Z0-9])))+|[_^](?=\{)))|'
  r'(?:(?<![\w])([a-zA-Z]{2,})(\^(?:\{[^{}]*\}|\\[a-zA-Z]+|[a-zA-Z0-9]|[+-](?![a-zA-Z0-9]))))|'
  r'([a-zA-Z0-9])([_^](?=\{))|'
  r'(\(|\[)',
);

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

final _delimToken = RegExp(r'^[ \t]*(?:\\[a-zA-Z]+|\\.|[^\s])');

const _thinSpaceCommands = {
  ',',
  ';',
  ':',
  ' ',
  'thinspace',
  'medspace',
  'thickspace',
};
const _wideSpaceCommands = {'quad', 'qquad', 'enspace'};

int _commandArity(String name) {
  if (name == 'genfrac') return 6;
  const three = {'SIrange', 'qtyrange'};
  const two = {
    'frac',
    'dfrac',
    'tfrac',
    'cfrac',
    'nicefrac',
    'sfrac',
    'binom',
    'dbinom',
    'tbinom',
    'overset',
    'underset',
    'rule',
    'stackrel',
    'SI',
    'qty',
    'Call',
    'unitfrac',
    'numrange',
    'SIlist',
    'qtylist',
    'SIproduct',
    'qtyproduct',
    'tensor',
    'inferrule',
    'infer',
  };
  const one = {
    'sqrt',
    'mathclap',
    'mathllap',
    'mathrlap',
    'hspace',
    'phantom',
    'hphantom',
    'vphantom',
    'boxed',
    'fbox',
    ...latexTextBoxCommands,
    'cancel',
    'bcancel',
    'xcancel',
    'bm',
    'boldsymbol',
    'bold',
    'substack',
    'mathrm',
    'mathbb',
    'mathcal',
    'mathscr',
    'mathfrak',
    'frak',
    'textfrak',
    'mathbf',
    'mathit',
    'mathsf',
    'mathtt',
    'operatorname',
    'not',
    'tag',
    'bar',
    'overline',
    'underline',
    'hat',
    'widehat',
    'vec',
    'tilde',
    'widetilde',
    'dot',
    'ddot',
    'dddot',
    'ddddot',
    'mathring',
    'r',
    'underbrace',
    'overbrace',
    'breve',
    'acute',
    'grave',
    'check',
    'widecheck',
    'overrightarrow',
    'overleftarrow',
    'overleftrightarrow',
    'ce',
    'si',
    'unit',
    'num',
    'phase',
    'smashoperator',
    'textproc',
    'ang',
    'numlist',
    'numproduct',
    'indices',
  };
  if (three.contains(name)) return 3;
  if (two.contains(name)) return 2;
  return one.contains(name) ? 1 : 0;
}

final _limitsModifier = RegExp(r'[ \t]*\\(?:no)?limits(?![a-zA-Z])');

int _scriptsEnd(String line, int end) {
  final limits = _limitsModifier.matchAsPrefix(line, end);
  if (limits != null) {
    final afterLimits = _scriptsEnd(line, limits.end);
    return afterLimits > limits.end ? afterLimits : limits.end;
  }
  while (end < line.length) {
    if (line[end] == '_' || line[end] == '^') {
      if (end + 1 < line.length &&
          (line[end + 1] == '(' || line[end + 1] == '[')) {
        break;
      }
      final after = _argumentEnd(line, end + 1);
      if (after == end + 1) break;
      end = after;
    } else if (end + 2 < line.length &&
        line[end] == '{' &&
        line[end + 1] == '}' &&
        (line[end + 2] == '_' || line[end + 2] == '^')) {
      final after = _argumentEnd(line, end + 3);
      if (after == end + 3) break;
      end = after;
    } else if (line.startsWith(r'\indices', end)) {
      final after = ctanTensorOrIndicesEnd(line, end);
      if (after == null || after <= end) break;
      end = after;
    } else {
      break;
    }
  }
  return end;
}

const _bracedSiCommands = {
  'SI',
  'qty',
  'si',
  'unit',
  'num',
  'ang',
  'numrange',
  'SIrange',
  'qtyrange',
  'numlist',
  'SIlist',
  'qtylist',
  'numproduct',
  'SIproduct',
  'qtyproduct',
};

final _spaces = RegExp(r'\s*');
final _bareAlphaCommand = RegExp(r'\\[a-zA-Z]+');
int _commandEnd(String line, int end, String name, int arity, CompiledTexPackages? packages) {
  if (name == 'tensor') {
    final ctanEnd = ctanTensorCommandEnd(line, end);
    if (ctanEnd != null) return _scriptsEnd(line, ctanEnd);
  }
  if (packages?.commandArity(name) != null) {
    if (packages!.hasOptionalArg(name)) {
      end = readTexArgument(line, end, optional: true)?.end ?? end;
      arity--;
    }
    for (var i = 0; i < arity; i++) {
      final arg = readTexArgument(line, end);
      if (arg == null) {
        if (i == 0 && !packages.hasOptionalArg(name)) {
          final callEnd = packages.unbracedOperatorCallEnd(line, end, name);
          if (callEnd != null) return _scriptsEnd(line, callEnd);
        }
        return end;
      }
      end = arg.end;
    }
    return _scriptsEnd(line, end);
  }
  if (name == 'inferrule' || name == 'infer') {
    final infEnd = inferenceCommandEnd(line, end, name);
    return infEnd == null ? end : _scriptsEnd(line, infEnd);
  }
  if (name == 'sideset') {
    for (var i = 0; i < 2; i++) {
      final next = _spaces.matchAsPrefix(line, end)!.end;
      if (next >= line.length || line[next] != '{') return line.length;
      final after = _argumentEnd(line, next);
      if (after == next) return line.length;
      end = after;
    }
    final next = _spaces.matchAsPrefix(line, end)!.end;
    if (next < line.length && line[next] == '{') {
      final after = _argumentEnd(line, next);
      if (after > next) end = after;
    } else {
      final op = _bareAlphaCommand.matchAsPrefix(line, next);
      if (op != null) end = op.end;
    }
    return _scriptsEnd(line, end);
  }
  if (name == 'hspace') {
    final next = _spaces.matchAsPrefix(line, end)!.end;
    if (next < line.length && line[next] == '*') end = next + 1;
  }
  if (const {
    'sqrt',
    'rule',
    'smashoperator',
    'unit',
    'unitfrac',
    'nicefrac',
    'sfrac',
    'SI',
    'qty',
    'si',
    'num',
  }.contains(name)) {
    final next = _spaces.matchAsPrefix(line, end)!.end;
    if (next < line.length && line[next] == '[') {
      final optEnd = _argumentEnd(line, next);
      if (optEnd == next) return end;
      end = optEnd;
    }
  }
  if (name == 'tensor' || name == 'indices') {
    var next = _spaces.matchAsPrefix(line, end)!.end;
    if (next < line.length && line[next] == '*') {
      end = next + 1;
      next = _spaces.matchAsPrefix(line, end)!.end;
    }
    if (name == 'tensor' && next < line.length && line[next] == '[') {
      end = _argumentEnd(line, next);
    }
  }
  if (name == 'tag') {
    final next = _spaces.matchAsPrefix(line, end)!.end;
    if (next < line.length && line[next] == '*') end = next + 1;
  }
  if (name == 'operatorname' && end < line.length && line[end] == '*') {
    end++;
  }
  for (var i = 0; i < arity; i++) {
    final next = _spaces.matchAsPrefix(line, end)!.end;
    if (_bracedSiCommands.contains(name) &&
        (next >= line.length || line[next] != '{')) {
      return end;
    }
    final after = _argumentEnd(line, next);
    if (after == next) return line.length;
    end = after;
  }
  while (end < line.length && line[end] == '{') {
    final after = _argumentEnd(line, end);
    if (after == end) break;
    end = after;
  }
  return _scriptsEnd(line, end);
}

String _convertBareTokens(String line, _Conversion? conversion) {
  var cursor = 0;
  var prevConvertedEnd = -1;
  var prevEndedWithAlphaWord = false;
  var prevEndedWithScript = false;
  var lastOutChar = '';
  final out = StringBuffer();
  const scriptRunes = '⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱˣʸᵏᵐ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵧ';
  bool startsWithScript(String text) =>
      text.isNotEmpty &&
      (text[0] == '^' || text[0] == '_' || scriptRunes.contains(text[0]));
  bool endsWithScript(String text) =>
      text.isNotEmpty &&
      (scriptRunes.contains(text[text.length - 1]) ||
          (text[text.length - 1] == ')' &&
              (text.contains('^(') ||
                  text.contains('_(') ||
                  text.contains(staggeredScriptSeparator))));
  void writeOut(String text) {
    if (text.isEmpty) return;
    out.write(text);
    lastOutChar = text[text.length - 1];
  }

  while (cursor < line.length) {
    final match = _bareCommand.firstMatch(line.substring(cursor));
    if (match == null) break;
    final start = cursor + match.start;
    var end = cursor + match.end;
    writeOut(line.substring(cursor, start));
    final name = match[1];
    if (name == r'\') {
      writeOut('\n');
      cursor = end;
      prevConvertedEnd = -1;
      prevEndedWithAlphaWord = false;
      prevEndedWithScript = false;
      continue;
    }
    final scriptBase = match[2] ?? match[4] ?? match[6];
    final scriptPart = match[3] ?? match[5] ?? match[7];
    if (scriptPart != null) {
      final afterScripts = _scriptsEnd(line, start + scriptBase!.length);
      if (afterScripts > end) {
        end = afterScripts;
      } else if (line[end - 1] == '_' || line[end - 1] == '^') {
        writeOut(line.substring(start, end));
        cursor = end;
        prevConvertedEnd = -1;
        prevEndedWithAlphaWord = false;
        prevEndedWithScript = false;
        continue;
      }
    }
    if (match[8] != null) {
      final after = _argumentEnd(line, start);
      final afterScripts =
          after > start &&
              after < line.length &&
              (line[after] == '^' || line[after] == '_')
          ? _scriptsEnd(line, after)
          : after;
      if (afterScripts > after) {
        end = afterScripts;
      } else {
        writeOut(line.substring(start, end));
        cursor = end;
        prevConvertedEnd = -1;
        prevEndedWithAlphaWord = false;
        prevEndedWithScript = false;
        continue;
      }
    }
    if (name == 'left') {
      final paired = bareDelimiterEnd(line, start);
      if (paired > start) end = paired;
    }
    if (name != null) {
      if (name == 'verb') {
        final verb = matchVerbLiteral(line, start);
        if (verb != null) {
          writeOut(verb.body);
          cursor = verb.end;
          prevConvertedEnd = -1;
          prevEndedWithAlphaWord = false;
          continue;
        }
      }
      if (_delimSizingCommands.contains(name)) {
        var next = end;
        while (next < line.length &&
            (line[next] == ' ' || line[next] == '\t')) {
          next++;
        }
        if (next < line.length && line[next] == '{') {
          final after = _argumentEnd(line, next);
          if (after > next) end = _scriptsEnd(line, after);
        } else {
          final delim = _delimToken.firstMatch(line.substring(end));
          if (delim != null) {
            end = _scriptsEnd(line, end + delim[0]!.length);
          }
        }
      } else {
        final arity =
            conversion?.packages.commandArity(name) ?? _commandArity(name);
        final paramStart =
            name == 'operatorname' && end < line.length && line[end] == '*'
            ? end + 1
            : end;
        if (arity > 0 &&
            RegExp(r'\s+[a-zA-Z]{2,}').matchAsPrefix(line, paramStart) !=
                null) {
          writeOut(line.substring(start, paramStart));
          cursor = paramStart;
          prevConvertedEnd = -1;
          prevEndedWithAlphaWord = false;
          prevEndedWithScript = false;
          continue;
        }
        end = _commandEnd(line, end, name, arity, conversion?.packages);
      }
    }
    final raw = line.substring(start, end);
    final value = (conversion?.formula ?? _formula)(raw);
    if (value == null) {
      writeOut(raw);
      prevConvertedEnd = -1;
      prevEndedWithAlphaWord = false;
      prevEndedWithScript = false;
    } else if (name != null &&
        value == ' ' &&
        (_thinSpaceCommands.contains(name) ||
            _wideSpaceCommands.contains(name))) {
      final prevSpace = lastOutChar == ' ' || lastOutChar == '\t';
      final nextSpace = end < line.length && (line[end] == ' ' || line[end] == '\t');
      if (_thinSpaceCommands.contains(name)) {
        if (prevSpace && nextSpace) {
          end++;
        } else if (!prevSpace && !nextSpace) {
          writeOut(' ');
        }
      } else {
        if (!prevSpace || !nextSpace) {
          writeOut(' ');
        }
      }
      prevConvertedEnd = -1;
      prevEndedWithAlphaWord = false;
      prevEndedWithScript = false;
    } else {
      final operand =
          const {
            'frac',
            'dfrac',
            'tfrac',
            'cfrac',
            'nicefrac',
            'sfrac',
            'sqrt',
            'cancel',
            'bcancel',
            'xcancel',
            'inferrule',
            'infer',
          }.contains(name) ||
          (name == 'genfrac' && !value.startsWith('⟦')) ||
          ((scriptPart != null || name == 'tensor' || name == 'indices') &&
              (value.contains('^(') ||
                  value.contains('_(') ||
                  value.contains(staggeredScriptSeparator)));
      final rendered =
          operand ? groupDivisionOperand(line, start, end, value) : value;
      if (needsSpaceBeforeUnicodeRadical(lastOutChar, rendered) ||
          (prevConvertedEnd == start &&
              prevEndedWithAlphaWord &&
              name != null &&
              RegExp(r'^[a-zA-Z]+$').hasMatch(name) &&
              RegExp(r'^[a-zA-Z]').hasMatch(rendered))) {
        writeOut(' ');
      } else if (prevConvertedEnd == start &&
          prevEndedWithScript &&
          name == 'indices' &&
          startsWithScript(rendered)) {
        writeOut(staggeredScriptSeparator);
      }
      writeOut(rendered);
      prevConvertedEnd = end;
      prevEndedWithAlphaWord =
          name != null &&
          RegExp(r'^[a-zA-Z]{2,}$').hasMatch(name) &&
          RegExp(r'[a-zA-Z]$').hasMatch(rendered);
      prevEndedWithScript = endsWithScript(rendered);
    }
    cursor = end;
  }
  writeOut(line.substring(cursor));
  return out.toString();
}

String convertLatex(
  String text, {
  Iterable<TexPackage> packages = const [],
  bool normalizeAlgorithms = true,
}) {
  final preamble = extractLatexPreamble(text, basePackages: packages);
  return convertLatexWithoutPreamble(
    preamble.body,
    packages: preamble.packages,
    normalizeAlgorithms: normalizeAlgorithms,
  );
}

/// Converts LaTeX formulas without running document preamble extraction again.
String convertLatexWithoutPreamble(
  String text, {
  Iterable<TexPackage> packages = const [],
  bool normalizeAlgorithms = true,
}) => packages.isEmpty
    ? _convertText(text, null, normalizeAlgorithms)
    : _convertLatexDetailed(
        text,
        packages,
        normalizeAlgorithms: normalizeAlgorithms,
      ).output;

String prepareFormulaForPreview(String formula, {Iterable<TexPackage> packages = const []}) =>
    CompiledTexPackages.compile(packages).prepareFormulaForPreview(formula);

TexConversionReport convertLatexDetailed(
  String text, {
  Iterable<TexPackage> packages = const [],
  bool normalizeAlgorithms = true,
}) {
  final preamble = extractLatexPreamble(text, basePackages: packages);
  return _convertLatexDetailed(
    preamble.body,
    preamble.packages,
    normalizeAlgorithms: normalizeAlgorithms,
  );
}

/// Detailed counterpart of [convertLatexWithoutPreamble].
TexConversionReport convertLatexDetailedWithoutPreamble(
  String text, {
  Iterable<TexPackage> packages = const [],
  bool normalizeAlgorithms = true,
}) => _convertLatexDetailed(
  text,
  packages,
  normalizeAlgorithms: normalizeAlgorithms,
);

TexConversionReport _convertLatexDetailed(
  String text,
  Iterable<TexPackage> packages, {
  bool normalizeAlgorithms = true,
}) {
  final conversion = _Conversion(CompiledTexPackages.compile(packages));
  return TexConversionReport(
      output: _convertText(text, conversion, normalizeAlgorithms),
      diagnostics: conversion.diagnostics, usedCommands: conversion.used,
      formulasConverted: conversion.converted, formulasFallback: conversion.fallback);
}

extension TexPackageScanning on CompiledTexPackages {
  int bareCommandEnd(String source, int start) {
    final token = texToken.matchAsPrefix(source, start);
    if (token == null) return start;
    final name = token[0]!.substring(1);
    if (name == 'ce' && hasCapability('mhchem-reaction-arrows')) {
      return readTexArgument(source, token.end)?.end ?? start;
    }
    final arity = commandArity(name);
    if (arity == null) return start;
    if (arity > 0 &&
        RegExp(r'\s+[a-zA-Z]{2,}').matchAsPrefix(source, token.end) != null) {
      return start;
    }
    return _commandEnd(source, token.end, name, arity, this);
  }
}

class _Conversion {
  _Conversion(this.packages) : diagnostics = [...packages.diagnostics];
  final CompiledTexPackages packages;
  final List<TexPackageDiagnostic> diagnostics;
  final used = <String>{};
  final linearSystemsState = LinearSystemsState();
  int converted = 0, fallback = 0;

  String? formula(String source, {bool normalizeLinearSystems = true}) {
    final savedLinearState = normalizeLinearSystems
        ? linearSystemsState.clone()
        : null;
    String? result;
    try {
      result = packages.isEmpty
          ? _formula(source, linearSystemsState, normalizeLinearSystems)
          : convertTikzDiagrams(
              source,
              (tex) => packages.convertFormula(
                tex,
                (s) => _parsedFormula(
                  s,
                  linearSystemsState,
                  normalizeLinearSystems,
                ),
                used,
              ),
            );
    } on TexPackageDiagnostic catch (d) {
      diagnostics.add(d);
    }
    if (result == null) {
      if (savedLinearState != null) {
        linearSystemsState.restoreFrom(savedLinearState);
      }
      fallback++;
    } else {
      converted++;
    }
    return result;
  }
}

final _emptyCompiledPackages = CompiledTexPackages.compile(const []);

// Markdown grids store copied formulas in JSON-quoted cells. Convert them
// after splitting the grid so a row break or & cannot change its dimensions.
// This also repairs grids produced by earlier versions.
final _quotedGridCell = RegExp(r'(?<=\| )"(?:[^"\\]|\\.)*"(?= \|)');
final _copiedCellOpen = RegExp(r'\\{4}[(\[]');

String _restoreGridMath(String grid, String? Function(String) render) {
  if (!grid.startsWith('⟦ ── ; | ') ||
      !grid.endsWith(' | ; ── ⟧') ||
      grid.length > 16000 ||
      !_copiedCellOpen.hasMatch(grid)) {
    return grid;
  }
  final result = grid.replaceAllMapped(_quotedGridCell, (match) {
    final raw = match[0]!;
    if (!_copiedCellOpen.hasMatch(raw)) return raw;
    // A second chat export can double the four delimiter slashes but add
    // only one to JSON-escaped command names (e.g. \\\bar becomes a backspace).
    final encoded = raw.contains(r'\\\\\\\\(') && raw.contains(r'\\\\\\\\)')
        ? raw.replaceAll(RegExp(r'(?<!\\)\\{3}(?=[a-zA-Z])'), r'\\')
        : raw;
    try {
      final cell = jsonDecode(encoded) as String;
      final out = StringBuffer();
      var cursor = 0;
      for (final segment in scanMathSegments(cell)) {
        if (!segment.math || !cell.startsWith(r'\\', segment.start)) continue;
        final value = render(segment.body);
        if (value == null) continue;
        out.write(cell.substring(cursor, segment.start));
        out.write(value);
        cursor = segment.end;
      }
      if (cursor == 0) return raw;
      out.write(cell.substring(cursor));
      return encodeTableCell(out.toString());
    } on FormatException {
      return raw;
    }
  });
  return result.length <= 16000 ? result : grid;
}

String _convertText(
  String text, [
  _Conversion? conversion,
  bool normalizeAlgorithms = true,
  bool insideSubequations = false,
]) {
  if (!insideSubequations) {
    if (normalizeAlgorithms) {
      text = normalizeAlgorithmLatex(text);
    }
    text = normalizeDocumentLatex(text);
    text = normalizeProseLatex(text);
  }
  final out = StringBuffer();
  var lastOutChar = '';
  void writeOut(String chunk) {
    if (chunk.isEmpty) return;
    out.write(chunk);
    lastOutChar = chunk[chunk.length - 1];
  }

  var cursor = 0;
  final state = conversion?.linearSystemsState ?? LinearSystemsState();
  String? renderFormula(String expr, {bool normalizeLinearSystems = true}) =>
      conversion != null
          ? conversion.formula(
              expr,
              normalizeLinearSystems: normalizeLinearSystems,
            )
          : _formula(expr, state, normalizeLinearSystems);
  String renderBareGap(String gap) => hasLinearSystemsCommand(gap)
      ? convertLinearSystemsBareGap(
          gap,
          state: state,
          scriptsEnd: _scriptsEnd,
          renderFormula: (expr) =>
              renderFormula(expr, normalizeLinearSystems: false),
          convertPlainBare: (slice) => _bareText(slice, conversion),
        )
      : _bareText(gap, conversion);
  final scanCommand = conversion == null || conversion.packages.isEmpty
      ? null
      : conversion.packages.bareCommandEnd;
  final segments = scanMathSegments(text, packageCommandEnd: scanCommand);
  for (var i = 0; i < segments.length; i++) {
    final segment = segments[i];
    final gap = text.substring(cursor, segment.start);
    writeOut(
      renderBareGap(
        insideSubequations
            ? stripEquationMetadata(gap, allowEmpty: true)
            : gap,
      ),
    );
    if (!insideSubequations &&
        !segment.math &&
        segment.body.startsWith(r'\begin{subequations}')) {
      final matched = matchValidSubequationsAt(text, segment.start);
      var closeIdx = -1;
      if (matched != null) {
        for (var j = i + 1; j < segments.length; j++) {
          if (segments[j].start > matched.closeStart) break;
          if (segments[j].start == matched.closeStart &&
              segments[j].end == matched.closeEnd) {
            closeIdx = j;
            break;
          }
        }
      }
      if (matched != null && closeIdx != -1) {
        final rawBlock = text.substring(segment.start, matched.closeEnd);
        final inner = trimSubequationsInner(
          text.substring(segment.end, matched.closeStart),
        );
        if (inner.trim().isEmpty) {
          conversion?.fallback++;
          writeOut(rawBlock);
          cursor = matched.closeEnd;
          i = closeIdx;
          continue;
        }
        final tracker = conversion ?? _Conversion(_emptyCompiledPackages);
        final savedConverted = tracker.converted;
        final savedFallback = tracker.fallback;
        final savedDiagLen = tracker.diagnostics.length;
        final savedUsed = Set<String>.of(tracker.used);
        final savedLinearState = tracker.linearSystemsState.clone();
        final convertedInner = _convertText(inner, tracker, false, true);
        if (convertedInner.trim().isEmpty ||
            tracker.converted == savedConverted) {
          if (conversion != null) {
            conversion.converted = savedConverted;
            conversion.fallback = savedFallback + 1;
            conversion.diagnostics.length = savedDiagLen;
            conversion.used
              ..clear()
              ..addAll(savedUsed);
            conversion.linearSystemsState.restoreFrom(savedLinearState);
          }
          writeOut(rawBlock);
          cursor = matched.closeEnd;
          i = closeIdx;
          continue;
        }
        writeOut(convertedInner);
        cursor = matched.closeEnd;
        i = closeIdx;
        continue;
      }
    }
    final raw = text.substring(segment.start, segment.end);
    final String chunk;
    if (segment.math) {
      final body = insideSubequations
          ? stripEquationMetadata(segment.body)
          : segment.body;
      chunk = renderFormula(body) ?? raw;
    } else {
      final verb = matchVerbLiteral(raw, 0);
      chunk = verb != null && verb.end == raw.length ? verb.body : raw;
    }
    if (segment.math && needsSpaceBeforeUnicodeRadical(lastOutChar, chunk)) {
      writeOut(' ');
    }
    writeOut(
      (segment.math || segment.safeMathLiteral) && chunk.startsWith('⟦')
          ? _restoreGridMath(chunk, renderFormula)
          : chunk,
    );
    cursor = segment.end;
  }
  final tail = text.substring(cursor);
  writeOut(
    renderBareGap(
      insideSubequations
          ? stripEquationMetadata(tail, allowEmpty: true)
          : tail,
    ),
  );
  return out.toString();
}
