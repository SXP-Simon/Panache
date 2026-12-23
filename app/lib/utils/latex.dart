import 'package:flutter_math_fork/tex.dart';

import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_engine.dart';
import '../tex_packages/tex_package_syntax.dart';
import 'course_latex.dart';
import 'latex_ast.dart';
import 'math_environment_latex.dart';
import 'math_segments.dart';
import 'physics_latex.dart';

String? _formula(String source) {
  if (!withinMathBudget(source)) return null;
  source = normalizeMathEnvironments(source);
  // The upstream AST retains only one separator per edge. Keep formulas with
  // repeated rules verbatim rather than silently losing an augmented group.
  if (RegExp(
        r'\\begin\{(?:d?array|subarray)\}\s*\{[^{}]*[|:][ \t]*[|:][^{}]*\}',
      ).hasMatch(source) ||
      RegExp(r'\\h(?:dash)?line\s*\\h(?:dash)?line').hasMatch(source)) {
    return null;
  }
  try {
    var normalized = source.replaceAllMapped(
      RegExp(r'\\(?:text|textrm|textbf|textit)\s*\{[^{}]*\}'),
      (m) => m[0]!.replaceAllMapped(RegExp(r'(\\.)|&'), (x) => x[1] ?? r'\&'),
    );
    normalized = normalized.replaceAllMapped(
      RegExp(
        r'\\(begin|end)\{(align\*?|gather\*?|gathered|split|multline\*?|flalign\*?)\}',
      ),
      (m) => '\\${m[1]}{aligned}',
    );
    normalized = normalized.replaceAllMapped(
      RegExp(r'\\(begin|end)\{dcases\*?\}'),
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
    final tree = TexParser(
      normalizeCourseLatex(normalized),
      const TexParserSettings(
        displayMode: true,
        throwOnError: true,
        maxExpand: 500,
        strict: Strict.ignore,
      ),
    ).parse();
    return renderLatexNode(tree);
  } on Object {
    return null;
  }
}

bool _isBare(String text) {
  if (!RegExp(r'[\\^_]').hasMatch(text)) return false;
  final rest = text
      .replaceAll(RegExp(r'\\(?:text|operatorname|mathrm)\s*\{[^{}]*\}'), ' ')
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
  return token == null ? start : cursor + token[0]!.length;
}

String _bareText(String text, [_Conversion? conversion]) {
  final lines = text.split('\n');
  return [
    for (var i = 0; i < lines.length; i++)
      _bareLine(lines[i], hasNextLine: i < lines.length - 1, conversion: conversion),
  ].join('\n');
}

final _lineBreak = RegExp(r'\\\\[ \t]*(?:\[[^\]]*\])?[ \t]*$');
final _bareItemPrefix = RegExp(r'^([ \t]*\([0-9]+\)[ \t]+)(.+)$');

String _bareLine(String line, {required bool hasNextLine, _Conversion? conversion}) {
  if (!withinMathBudget(line)) return line;
  // Keep all physics arguments in view before the generic token scanner.
  if (RegExp(r'\\(?:dv|pdv|abs|norm)(?![A-Za-z])').hasMatch(line)) {
    final normalized = normalizePhysicsLatex(line);
    return normalized == line ? line : _bareText(normalized, conversion);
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
  const two = {
    'frac',
    'dfrac',
    'tfrac',
    'binom',
    'dbinom',
    'tbinom',
    'overset',
    'underset',
    'SI',
    'qty',
  };
  const one = {
    'sqrt',
    'boxed',
    'fbox',
    'text',
    'textrm',
    'textbf',
    'textit',
    'texttt',
    'bm',
    'boldsymbol',
    'bold',
    'substack',
    'mathrm',
    'mathbb',
    'mathcal',
    'mathfrak',
    'mathbf',
    'mathit',
    'mathsf',
    'mathtt',
    'operatorname',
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
    'underbrace',
    'overbrace',
    'breve',
    'acute',
    'grave',
    'check',
    'ce',
    'si',
    'unit',
    'num',
  };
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
  while (end < line.length && (line[end] == '_' || line[end] == '^')) {
    final after = _argumentEnd(line, end + 1);
    if (after == end + 1) break;
    end = after;
  }
  return end;
}

final _spaces = RegExp(r'\s*');
int _commandEnd(String line, int end, String name, int arity, CompiledTexPackages? packages) {
  if (packages?.commandArity(name) != null) {
    if (packages!.hasOptionalArg(name)) {
      end = readTexArgument(line, end, optional: true)?.end ?? end;
      arity--;
    }
    for (var i = 0; i < arity; i++) {
      final arg = readTexArgument(line, end);
      if (arg == null) return end;
      end = arg.end;
    }
    return _scriptsEnd(line, end);
  }
  if (name == 'sqrt') {
    final next = _spaces.matchAsPrefix(line, end)!.end;
    if (next < line.length && line[next] == '[') end = _argumentEnd(line, next);
  }
  for (var i = 0; i < arity; i++) {
    final next = _spaces.matchAsPrefix(line, end)!.end;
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
  var lastOutChar = '';
  final out = StringBuffer();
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
        continue;
      }
    }
    if (match[8] != null) {
      final after = _argumentEnd(line, start);
      if (after > start &&
          after < line.length &&
          (line[after] == '^' || line[after] == '_')) {
        end = _scriptsEnd(line, after);
      } else {
        writeOut(line.substring(start, end));
        cursor = end;
        prevConvertedEnd = -1;
        prevEndedWithAlphaWord = false;
        continue;
      }
    }
    if (name == 'left') {
      final paired = bareDelimiterEnd(line, start);
      if (paired > start) end = paired;
    }
    if (name != null) {
      if (_delimSizingCommands.contains(name)) {
        final delim = _delimToken.firstMatch(line.substring(end));
        if (delim != null) {
          end = _scriptsEnd(line, end + delim[0]!.length);
        }
      } else {
        final arity =
            conversion?.packages.commandArity(name) ?? _commandArity(name);
        if (arity > 0 &&
            RegExp(r'\s+[a-zA-Z]{2,}').matchAsPrefix(line, end) != null) {
          writeOut(line.substring(start, end));
          cursor = end;
          prevConvertedEnd = -1;
          prevEndedWithAlphaWord = false;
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
    } else {
      final operand = const {'frac', 'dfrac', 'tfrac', 'sqrt'}.contains(name) ||
          (scriptPart != null && (value.contains('^(') || value.contains('_(')));
      final rendered =
          operand ? groupDivisionOperand(line, start, end, value) : value;
      if (prevConvertedEnd == start &&
          prevEndedWithAlphaWord &&
          name != null &&
          RegExp(r'^[a-zA-Z]+$').hasMatch(name) &&
          RegExp(r'^[a-zA-Z]').hasMatch(rendered)) {
        writeOut(' ');
      }
      writeOut(rendered);
      prevConvertedEnd = end;
      prevEndedWithAlphaWord =
          name != null &&
          RegExp(r'^[a-zA-Z]{2,}$').hasMatch(name) &&
          RegExp(r'[a-zA-Z]$').hasMatch(rendered);
    }
    cursor = end;
  }
  writeOut(line.substring(cursor));
  return out.toString();
}

String convertLatex(String text, {Iterable<TexPackage> packages = const []}) =>
    packages.isEmpty ? _convertText(text) : convertLatexDetailed(text, packages: packages).output;

String prepareFormulaForPreview(String formula, {Iterable<TexPackage> packages = const []}) =>
    CompiledTexPackages.compile(packages).prepareFormulaForPreview(formula);

TexConversionReport convertLatexDetailed(String text, {Iterable<TexPackage> packages = const []}) {
  final conversion = _Conversion(CompiledTexPackages.compile(packages));
  return TexConversionReport(output: _convertText(text, conversion),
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
    return arity == null ? start : _commandEnd(source, token.end, name, arity, this);
  }
}

class _Conversion {
  _Conversion(this.packages) : diagnostics = [...packages.diagnostics];
  final CompiledTexPackages packages;
  final List<TexPackageDiagnostic> diagnostics;
  final used = <String>{};
  int converted = 0, fallback = 0;

  String? formula(String source) {
    String? result;
    try {
      result = packages.isEmpty ? _formula(source) : packages.convertFormula(source, _formula, used);
    } on TexPackageDiagnostic catch (d) {
      diagnostics.add(d);
    }
    if (result == null) {
      fallback++;
    } else {
      converted++;
    }
    return result;
  }
}

final _emptyCompiledPackages = CompiledTexPackages.compile(const []);

String _convertText(
  String text, [
  _Conversion? conversion,
  bool insideSubequations = false,
]) {
  final out = StringBuffer();
  var cursor = 0;
  final scanCommand = conversion == null || conversion.packages.isEmpty
      ? null
      : conversion.packages.bareCommandEnd;
  final segments = scanMathSegments(text, packageCommandEnd: scanCommand);
  for (var i = 0; i < segments.length; i++) {
    final segment = segments[i];
    final gap = text.substring(cursor, segment.start);
    out.write(
      _bareText(
        insideSubequations
            ? stripEquationMetadata(gap, allowEmpty: true)
            : gap,
        conversion,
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
          out.write(rawBlock);
          cursor = matched.closeEnd;
          i = closeIdx;
          continue;
        }
        final tracker = conversion ?? _Conversion(_emptyCompiledPackages);
        final savedConverted = tracker.converted;
        final savedFallback = tracker.fallback;
        final savedDiagLen = tracker.diagnostics.length;
        final savedUsed = Set<String>.of(tracker.used);
        final convertedInner = _convertText(inner, tracker, true);
        if (convertedInner.trim().isEmpty ||
            tracker.converted == savedConverted) {
          if (conversion != null) {
            conversion.converted = savedConverted;
            conversion.fallback = savedFallback + 1;
            conversion.diagnostics.length = savedDiagLen;
            conversion.used
              ..clear()
              ..addAll(savedUsed);
          }
          out.write(rawBlock);
          cursor = matched.closeEnd;
          i = closeIdx;
          continue;
        }
        out.write(convertedInner);
        cursor = matched.closeEnd;
        i = closeIdx;
        continue;
      }
    }
    final raw = text.substring(segment.start, segment.end);
    if (segment.math) {
      final body = insideSubequations
          ? stripEquationMetadata(segment.body)
          : segment.body;
      out.write((conversion?.formula ?? _formula)(body) ?? raw);
    } else {
      out.write(raw);
    }
    cursor = segment.end;
  }
  final tail = text.substring(cursor);
  out.write(
    _bareText(
      insideSubequations
          ? stripEquationMetadata(tail, allowEmpty: true)
          : tail,
      conversion,
    ),
  );
  return out.toString();
}
