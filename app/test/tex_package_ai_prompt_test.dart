import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_ai_prompt.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/tex_packages/tex_package_engine.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  final builtIns = builtInTexPackages();
  final template = minimalTexPackageTemplateJson();

  test('reference package imports, compiles and converts every example', () {
    expect(jsonDecode(template), isA<Map<String, dynamic>>());
    final bundle = parseTexPackageBundleJson(template);
    expect(bundle.diagnostics, isEmpty);
    final package = bundle.packages.single;
    expect(package.macros.single.optionalArgDefault, isNotNull);
    expect(package.drawings.map((d) => d.primitive), [
      TexDrawingPrimitive.arrow,
      TexDrawingPrimitive.box,
    ]);
    final packages = [...builtIns, package];
    expect(CompiledTexPackages.compile(packages).diagnostics, isEmpty);
    final used = <String>{};
    for (final e in package.examples) {
      final report = convertLatexDetailed(e.input, packages: packages);
      expect(report.formulasConverted, 1, reason: e.input);
      expect(report.formulasFallback, 0);
      expect(report.diagnostics, isEmpty);
      used.addAll(report.usedCommands);
    }
    expect(
      used,
      containsAll([
        package.macros.single.command,
        for (final d in package.drawings) d.command,
      ]),
    );
  });

  for (final zh in [true, false]) {
    test('prompt includes reference, reserved names and rule options (zh=$zh)', () {
      final prompt = buildTexPackageAiPrompt(zh: zh);
      expect(builtIns, hasLength(10));
      for (final value in [
        '```json\n$template\n```',
        for (final p in builtIns) ...[
          p.id,
          for (final m in p.macros) m.command,
          for (final d in p.drawings) d.command,
        ],
        ...[
          'arrow',
          'box',
          'stack',
          '->',
          '<-',
          '<->',
          '<=>',
          'rev<=>',
          '=>',
          '<=',
          '<==>',
          '|->',
          'hook->',
          '<-hook',
          '==',
          'solid',
          'dashed',
          'double',
        ].map((value) => '"$value"'),
        ...r'\dv \pdv \abs \norm \SI \qty \unit \si \num \ce \bra \ket \braket'
            .split(' '),
      ]) {
        expect(prompt, contains(value));
      }
      final custom = TexPackage(
        id: 'custom.local',
        name: 'Local',
        macros: [TexMacroRule(command: r'\localterm', args: 0, template: 'L')],
      );
      final localPrompt = buildTexPackageAiPrompt(
        zh: zh,
        installedPackages: [custom],
      );
      expect(localPrompt, contains(r'\localterm'));
      expect(localPrompt, contains(custom.id));
      for (final p in builtIns) {
        expect(localPrompt, contains(p.id));
      }
    });
  }
}
