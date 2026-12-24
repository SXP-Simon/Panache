import 'dart:convert';

import '../utils/commutative_diagram_latex.dart';
import '../utils/course_latex.dart';
import '../utils/derivation_latex.dart';
import '../utils/tabular_latex.dart';
import '../utils/tensor_latex.dart';
import 'tex_package.dart';
import 'tex_package_operators.dart';
import 'tex_package_syntax.dart';
import 'tex_package_validator.dart';

class TexConversionReport {
  const TexConversionReport({required this.output, required this.diagnostics,
    required this.usedCommands, required this.formulasConverted, required this.formulasFallback});
  final String output;
  final List<TexPackageDiagnostic> diagnostics;
  final Set<String> usedCommands;
  final int formulasConverted;
  final int formulasFallback;
}

class CompiledTexPackages {
  CompiledTexPackages._(this.macros, this.drawings, this.transforms,
      this._capabilities, this.diagnostics)
      : _patterns = transforms.map((t) => RegExp(t.pattern)).toList();

  final Map<String, TexMacroRule> macros;
  final Map<String, TexDrawingRule> drawings;
  final List<TexTransformRule> transforms;
  final List<RegExp> _patterns;
  final Set<String> _capabilities;
  final List<TexPackageDiagnostic> diagnostics;

  factory CompiledTexPackages.compile(Iterable<TexPackage> packages) {
    final macros = <String, TexMacroRule>{};
    final drawings = <String, TexDrawingRule>{};
    final transforms = <TexTransformRule>[];
    final capabilities = <String>{};
    final issues = validatePackageSet(packages.toList(), onAccepted: (pkg) {
      capabilities.addAll(pkg.capabilities);
      for (final m in pkg.macros) {
        drawings.remove(m.command);
        macros[m.command] = m;
      }
      for (final d in pkg.drawings) {
        macros.remove(d.command);
        drawings[d.command] = d;
      }
      transforms.addAll(pkg.transforms);
    });
    return CompiledTexPackages._(Map.unmodifiable(macros), Map.unmodifiable(drawings),
        List.unmodifiable(transforms), Set.unmodifiable(capabilities), List.unmodifiable(issues));
  }

  bool get isEmpty => macros.isEmpty && drawings.isEmpty && transforms.isEmpty && _capabilities.isEmpty;
  bool get hasErrors => diagnostics.any((d) => d.severity == TexDiagnosticSeverity.error);
  bool hasCapability(String capability) => _capabilities.contains(capability);
  int? commandArity(String name) => macros[texCommand(name)]?.args ?? drawings[texCommand(name)]?.args;
  bool hasOptionalArg(String name) => (macros[texCommand(name)]?.optionalArgDefault ??
      drawings[texCommand(name)]?.optionalArgDefault) != null;
  int? unbracedOperatorCallEnd(String source, int offset, String name) {
    final macro = macros[texCommand(name)];
    if (macro == null) return null;
    return matchBuiltInOperatorCall(source, offset, macro)?.callEnd;
  }

  String prepareFormulaForPreview(String formula) {
    try {
      return _Expansion(this, null, {}).run(formula);
    } on TexPackageDiagnostic {
      return formula;
    }
  }

  String convertFormula(String formula, String? Function(String) render, Set<String> used) =>
      _Expansion(this, render, used).run(formula);
}

Never _fail(String code, String message, [String? command]) => throw TexPackageDiagnostic(
  code: code, severity: TexDiagnosticSeverity.error, message: message, command: command,
);

void _budget(int length) {
  if (length > 16384) _fail('expansion_limit', 'Expanded formula exceeds character budget');
}

String _encodeStructuredField(String value) =>
    value.trim() != value || RegExp(r'[;⟦⟧"\\=]').hasMatch(value) ? jsonEncode(value) : value;

bool _isAsciiLetter(int codeUnit) =>
    (codeUnit >= 65 && codeUnit <= 90) || (codeUnit >= 97 && codeUnit <= 122);

bool _endsWithControlWord(String value) {
  var i = value.length;
  while (i > 0 && _isAsciiLetter(value.codeUnitAt(i - 1))) {
    i--;
  }
  if (i == value.length) return false;
  var backslashes = 0;
  while (i > 0 && value.codeUnitAt(i - 1) == 92) {
    backslashes++;
    i--;
  }
  return backslashes.isOdd;
}

bool _startsWithAsciiLetter(String value) =>
    value.isNotEmpty && _isAsciiLetter(value.codeUnitAt(0));

bool _needsSpaceAfter(bool endsWithControlWord, String after, int index) =>
    endsWithControlWord &&
    index < after.length &&
    _isAsciiLetter(after.codeUnitAt(index));

class _Expansion {
  _Expansion(this.packages, this.render, this.used);
  final CompiledTexPackages packages;
  final String? Function(String)? render;
  final Set<String> used;
  final markers = <String, String>{};
  var count = 0;
  var markerIndex = 0;
  late String original;

  String run(String source) {
    original = source;
    _budget(source.length);
    // Normalize commutative diagrams before expansion so built-in arrow rules
    // turn emitted \xrightarrow/\xleftarrow commands into stretched arrows,
    // while letting explicit custom \xymatrix macros override the default.
    if (packages.commandArity('xymatrix') == null) {
      source = normalizeCommutativeDiagramLatex(
        source,
        forPreview: render == null,
      );
      _budget(source.length);
    }
    for (var i = 0; i < packages.transforms.length; i++) {
      final replacement = packages.transforms[i].replacement;
      final out = StringBuffer();
      var cursor = 0;
      for (final m in packages._patterns[i].allMatches(source)) {
        tick();
        out.write(source.substring(cursor, m.start));
        out.write(substitute(replacement, RegExp(r'\$(\d)'), (n) =>
            n <= m.groupCount ? m[n] ?? '' : ''));
        _budget(out.length);
        cursor = m.end;
      }
      out.write(source.substring(cursor));
      source = out.toString();
      _budget(source.length);
    }
    source = normalizeTabularLatex(source);
    _budget(source.length);
    if (hasDerivationLatexConstruct(source)) {
      final preNormalized = tryNormalizeDerivationLatex(
        source,
        isOverridden: (name) => packages.commandArity(name) != null,
      );
      if (preNormalized == null) {
        _fail('formula_fallback', 'Unsupported derivation or fraction modifier');
      }
      source = preNormalized;
      _budget(source.length);
    }
    final expanded = expand(source, 0);
    final output = render == null ? normalizeCourseLatex(expanded, forPreview: true) : renderSlot(expanded);
    _budget(output.length);
    return output;
  }

  void tick() {
    if (++count > 128) _fail('expansion_limit', 'Too many expansions in one formula');
  }

  String substitute(
    String template,
    RegExp pattern,
    String Function(int) value, {
    bool separateControlWords = false,
  }) {
    _budget(template.length);
    final out = StringBuffer();
    var cursor = 0;
    var endsWithControl = false;
    void writePiece(String piece, {bool separateLeft = false}) {
      if (piece.isEmpty) return;
      if (separateLeft && endsWithControl && _startsWithAsciiLetter(piece)) {
        out.write(' ');
        endsWithControl = false;
      }
      out.write(piece);
      if (separateControlWords) {
        endsWithControl = _endsWithControlWord(piece);
      }
    }

    for (final m in pattern.allMatches(template)) {
      writePiece(template.substring(cursor, m.start));
      writePiece(value(int.parse(m[1]!)), separateLeft: separateControlWords);
      _budget(out.length);
      cursor = m.end;
    }
    writePiece(template.substring(cursor), separateLeft: separateControlWords);
    _budget(out.length);
    return out.toString();
  }

  String renderSlot(String source) {
    final value = render!(source);
    if (value == null) _fail('formula_fallback', 'Unsupported formula or drawing field');
    final result = substituteMarkers(value);
    _budget(result.length);
    return result;
  }

  String substituteMarkers(String value) {
    if (markers.isEmpty) return value;
    final out = StringBuffer();
    var cursor = 0;
    for (final m in RegExp(r'PNCHDRW\d+END').allMatches(value)) {
      out.write(value.substring(cursor, m.start));
      out.write(markers[m[0]] ?? m[0]);
      _budget(out.length);
      cursor = m.end;
    }
    out.write(value.substring(cursor));
    return out.toString();
  }

  String expand(String source, int depth, {String? nativePreviewCommand}) {
    _budget(source.length);
    if (depth > 16) _fail('expansion_limit', 'Expansion nesting limit exceeded');
    final chemistry = packages.hasCapability('mhchem-reaction-arrows');
    final out = StringBuffer();
    var cursor = 0;
    var endsWithControl = false;
    void writeRaw(String piece) {
      if (piece.isEmpty) return;
      out.write(piece);
      endsWithControl = _endsWithControlWord(piece);
    }

    void writeExpanded(String chunk, int afterEnd) {
      if (chunk.isEmpty) return;
      if (endsWithControl && _startsWithAsciiLetter(chunk)) {
        out.write(' ');
      }
      out.write(chunk);
      endsWithControl = _endsWithControlWord(chunk);
      if (_needsSpaceAfter(endsWithControl, source, afterEnd)) {
        out.write(' ');
        endsWithControl = false;
      }
    }

    for (final token in expandableCommands(source, enterChemistry: chemistry)) {
      if (token.start < cursor) continue;
      final command = token[0]!;
      if (chemistry && command == r'\ce') {
        final arg = readTexArgument(source, token.end);
        if (arg == null) _fail('missing_argument', 'Expected a chemical formula', command);
        if (RegExp(r'\\SI(?![A-Za-z])|[\x00-\x1f\x7f]').hasMatch(arg.body)) {
          _fail('invalid_chemistry', 'Unsupported reaction condition', command);
        }
        final body = expand(arg.body, depth + 1);
        final reaction = '\\ce{$body}';
        final normalized = normalizeCourseLatex(
          reaction,
          enableReactionArrows: true,
          forPreview: render == null,
        );
        if (normalized == reaction) _fail('invalid_chemistry', 'Unsupported chemical formula', command);
        writeRaw(source.substring(cursor, token.start));
        writeRaw(expand(normalized, depth + 1));
        _budget(out.length);
        cursor = arg.end;
        continue;
      }
      if (command == nativePreviewCommand) continue;
      if (command == r'\tensor') {
        final macro = packages.macros[command];
        if (macro != null &&
            macro.args == 3 &&
            macro.optionalArgDefault == null &&
            packages.drawings[command] == null) {
          final ctan = tryExpandCtanTensorAt(source, token.end);
          if (ctan != null) {
            tick();
            writeRaw(source.substring(cursor, token.start));
            writeExpanded(expand(ctan.output, depth + 1), ctan.end);
            _budget(out.length);
            cursor = ctan.end;
            continue;
          }
        }
      }
      final arity = packages.commandArity(command);
      if (arity == null) continue;
      if (command == r'\expval' && arity == 1) {
        final first = readTexArgument(source, token.end);
        if (first != null &&
            RegExp(r'\s*\{').matchAsPrefix(source, first.end) != null) {
          final second = readTexArgument(source, first.end);
          if (second == null ||
              second.body.trim().isEmpty ||
              RegExp(r'\s*\{').matchAsPrefix(source, second.end) != null) {
            _fail('invalid_argument', r'Malformed multi-argument \expval', command);
          }
          tick();
          out.write(source.substring(cursor, token.start));
          out.write(
            '\\expval{${expand(first.body, depth + 1)}}{${expand(second.body, depth + 1)}}',
          );
          _budget(out.length);
          cursor = second.end;
          continue;
        }
      }
      tick();
      used.add(command);
      final macro = packages.macros[command], drawing = packages.drawings[command];
      final optional = macro?.optionalArgDefault ?? drawing?.optionalArgDefault;
      final args = <String>[];
      var end = token.end;
      if (optional != null) {
        final arg = readTexArgument(source, end, optional: true);
        if (arg == null && RegExp(r'\s*\[').matchAsPrefix(source, end) != null) {
          _fail('missing_argument', 'Unclosed optional argument', command);
        }
        args.add(arg?.body ?? optional);
        end = arg?.end ?? end;
      }
      while (args.length < arity) {
        final arg = readTexArgument(source, end);
        if (arg == null) {
          if (macro != null && optional == null && args.isEmpty) {
            final unbraced = matchBuiltInOperatorCall(source, end, macro);
            if (unbraced != null) {
              writeRaw(source.substring(cursor, token.start));
              writeExpanded(
                expand(unbraced.replacement, depth + 1),
                unbraced.resumeAt,
              );
              _budget(out.length);
              cursor = unbraced.resumeAt;
              end = -1;
              break;
            }
          }
          _fail('missing_argument', 'Expected a braced argument', command);
        }
        args.add(arg.body);
        end = arg.end;
      }
      if (end < 0) continue;
      String fill(String template) => substitute(
        template,
        parameter,
        (n) => args[n - 1],
        separateControlWords: true,
      );
      writeRaw(source.substring(cursor, token.start));
      if (macro != null) {
        writeExpanded(expand(fill(macro.template), depth + 1), end);
      } else {
        final d = drawing!;
        final kind = fill(d.arrowKind ?? '');
        if (d.primitive == TexDrawingPrimitive.arrow && !arrowSymbols.containsKey(kind)) {
          _fail('invalid_arrow', 'Unsupported expanded arrow kind', command);
        }
        if (render == null) {
          // Expand user arguments before introducing standard preview commands
          // such as \boxed that share their name with the drawing itself.
          final values = args.map((a) => expand(a, depth + 1)).toList();
          var preview = d.previewTemplate;
          if (preview == null || preview.trim().isEmpty) {
            preview = previewFallback(d, kind);
          } else if (d.primitive == TexDrawingPrimitive.arrow && parameter.hasMatch(d.arrowKind!)) {
            // In a dynamic arrow template the standard right arrow denotes the
            // shaft. Keep the labels and orient the shaft for this invocation.
            preview = preview.replaceAll(RegExp(r'\\rightarrow(?![A-Za-z])'), arrowSymbols[kind]!);
          }
          writeExpanded(
            expand(
              substitute(
                preview,
                parameter,
                (n) => values[n - 1],
                separateControlWords: true,
              ),
              depth + 1,
              nativePreviewCommand: command,
            ),
            end,
          );
        } else {
          String slot(String? template) {
            if (template == null) return '';
            final source = fill(template);
            return source.isEmpty ? '' : renderSlot(expand(source, depth + 1));
          }
          final body = slot(d.bodyTemplate), above = slot(d.aboveTemplate), below = slot(d.belowTemplate);
          if ([body, above, below].any((s) => RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(s)) ||
              (d.primitive != TexDrawingPrimitive.arrow && body.trim().isEmpty) ||
              (d.primitive == TexDrawingPrimitive.stack && above.trim().isEmpty && below.trim().isEmpty)) {
            _fail('invalid_field', 'Invalid structured drawing field', command);
          }
          final style = switch (d.boxStyle) {
            TexBoxStyle.solid => '', TexBoxStyle.dashed => '[dashed]', TexBoxStyle.doubleLine => '[double]',
          };
          final head = switch (d.primitive) {
            TexDrawingPrimitive.arrow => 'arrow: $kind',
            TexDrawingPrimitive.box => 'box$style: ${_encodeStructuredField(body)}',
            TexDrawingPrimitive.stack => 'stack: ${_encodeStructuredField(body)}',
          };
          final fields = [head, if (d.primitive != TexDrawingPrimitive.box) ...[
            if (above.isNotEmpty) 'above=${_encodeStructuredField(above)}',
            if (below.isNotEmpty) 'below=${_encodeStructuredField(below)}',
          ]].join(' ; ');
          if (fields.length > 16000) _fail('expansion_limit', 'Drawing exceeds protocol limit');
          String marker;
          do {
            marker = 'PNCHDRW${markerIndex++}END';
          } while (original.contains(marker) || source.contains(marker));
          markers[marker] = '⟦ $fields ⟧';
          writeRaw('\\text{$marker}');
        }
      }
      _budget(out.length);
      cursor = end;
    }
    out.write(source.substring(cursor));
    _budget(out.length);
    return out.toString();
  }

  String previewFallback(TexDrawingRule d, String kind) {
    var base = d.bodyTemplate ?? arrowSymbols[kind] ?? '';
    if (d.primitive == TexDrawingPrimitive.box) return '\\boxed{$base}';
    if ((d.belowTemplate ?? '').isNotEmpty) base = '\\underset{${d.belowTemplate}}{$base}';
    if ((d.aboveTemplate ?? '').isNotEmpty) base = '\\overset{${d.aboveTemplate}}{$base}';
    return base;
  }
}
