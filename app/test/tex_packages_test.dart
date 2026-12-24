import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_math_fork/flutter_math.dart' show Math;

import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/screens/dialogs/tex_packages/package_display.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/tex_packages/tex_package_engine.dart';
import 'package:handwriting_app/tex_packages/tex_package_validator.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';

const custom = TexPackage(id: 'user', name: 'User');
TexMacroRule macro(String name, String template, [int args = 0, String? optional]) =>
    TexMacroRule(command: name, template: template, args: args, optionalArgDefault: optional);
String math(String body) => '\$$body\$';

void main() {
  final packages = builtInTexPackages();
  test('ordered bundle, individual definitions, pretty JSON and snapshot round trip', () {
    final bundle = jsonEncode({'packages': packages.map((p) => p.toJson()).toList()});
    final parsed = parseTexPackageBundleJson(bundle);
    expect(parsed.diagnostics, isEmpty);
    expect(parsed.packages.map((p) => p.id), packages.map((p) => p.id));
    expect(parseTexPackageJson(bundle).package!.id, packages.first.id);
    for (final p in packages) {
      expect(p.toPrettyJson(), contains('\n  "'));
      expect(parseTexPackageJson(p.toPrettyJson()).package!.toJson(), p.toJson());
    }
    final mutableRules = [macro('saved', 'x')];
    final captured = TexPackageSnapshot.capture([custom.copyWith(macros: mutableRules)]);
    mutableRules.clear();
    expect(captured.packages.single.macros.single.template, 'x');
    final snapshot = TexPackageSnapshot(enabledIds: [packages.last.id, packages.first.id],
        packages: [packages.last, packages.first]);
    expect(TexPackageSnapshot.fromJson(snapshot.toJson()).toJson(), snapshot.toJson());
    for (final invalid in ['{', '[]', '{"packages":{}}', '{"id":7}']) {
      expect(parseTexPackageJson(invalid).diagnostics.single.code, 'invalid_json');
    }
  });

  test('validation identifies faulty rules and cycles', () {
    final bad = custom.copyWith(schemaVersion: 7, id: 'BAD', name: '', macros: [
      macro('bad!', '#3', 2), macro('many', '', 10), macro('few', '', 0, ''),
      macro('a', r'\b'), macro('b', r'\a'), macro('self', r'\self'),
    ], drawings: const [
      TexDrawingRule(command: 'many', args: 0, primitive: TexDrawingPrimitive.arrow, arrowKind: '-->'),
      TexDrawingRule(command: 'box', args: 0, primitive: TexDrawingPrimitive.box),
      TexDrawingRule(command: 'stack', args: 0, primitive: TexDrawingPrimitive.stack, bodyTemplate: 'B'),
    ], transforms: const [TexTransformRule(name: 'bad', pattern: '[', replacement: '')]);
    final issues = validateTexPackage(bad);
    expect(issues.map((d) => d.code), containsAll(['schema_version', 'invalid_id', 'empty_name',
      'invalid_command', 'invalid_args', 'invalid_placeholder', 'duplicate_command',
      'invalid_arrow', 'empty_body', 'empty_stack', 'invalid_regex']));
    expect(issues.where((d) => d.code == 'macro_cycle'), hasLength(2));
    expect(CompiledTexPackages.compile([bad, packages[1]]).drawings, contains(r'\doublebox'));
  });

  test('override order and cross-package cycles', () {
    final a = custom.copyWith(macros: [macro('custom', '1'), macro('alphaAlias', r'\betaAlias')]);
    final b = custom.copyWith(id: 'later', macros: [macro('custom', '2')]);
    final cycle = b.copyWith(macros: [macro('betaAlias', r'\alphaAlias')]);
    expect(validatePackageSet([a, b]).single.severity, TexDiagnosticSeverity.warning);
    expect(convertLatex(r'$\custom$', packages: [a, b]), '2');
    expect(validatePackageSet([a, cycle]).single.code, 'macro_cycle');
    final raw = math(r'\betaAlias');
    expect(convertLatex(raw, packages: [a, cycle]), raw);
  });

  test('macros, balanced arguments, protected text, escapes and transform groups', () {
    final p = custom.copyWith(macros: [
      macro('zz', 'Z'), macro('one', '#1', 1), macro('two', '#2+#1', 2, 'x'),
      macro('three', '#3+#2+#1', 3),
    ], transforms: const [TexTransformRule(name: 'pair', pattern: r'(X)(Y)', replacement: r'$0+$2$1')]);
    String preview(String s) => prepareFormulaForPreview(s, packages: [p]);
    expect(preview(r'\three{\one{\zz}}{B}{C}'), 'C+B+Z');
    expect(preview(r'\two{a}'), 'a+x');
    expect(preview(r'\two[{a[b]}]{y}'), 'y+{a[b]}');
    expect(preview(r'\two[#2]{q}'), 'q+#2');
    expect(preview(r'\\zz XY'), r'\\zz XY+YX');
    for (final c in ['text','textrm','textit','textbf','texttt','verb','begin','end','ce']) {
      final source = '\\$c{a{\\zz}}';
      expect(preview(source), source);
    }
    expect(convertLatex(r'计算 \two[z]{w} 完成', packages: [p]), '计算 w+z 完成');
  });

  test('expansion budgets abort just the affected formula', () {
    final p = custom.copyWith(macros: [macro('dup', '#1#1', 1), macro('ok', 'K')]);
    final bad = math('${r'\dup{' * 17}q${'}' * 17}');
    final report = convertLatexDetailed('$bad ${math(r'\ok')}', packages: [p]);
    expect(report.output, '$bad K');
    expect(report.formulasFallback, 1);
    expect(report.formulasConverted, 1);
    expect(report.diagnostics.single.code, 'expansion_limit');
    final repeated = math(r'\ok ' * 129);
    expect(convertLatex(repeated, packages: [p]), repeated);
  });

  String convert(String s) => convertLatex(math(s), packages: packages);
  test('drawings encode exact Rust protocol including nested fields', () {
    for (final kind in [
      '->', '<-', '<->', '<=>', 'rev<=>', '=>', '<=', '<==>',
      '|->', 'hook->', '<-hook', '==',
    ]) {
      expect(convert('\\cearrow{$kind}{}{}'), '⟦ arrow: $kind ⟧');
    }
    expect(convert(r'\cearrow{?}{}{}'), math(r'\cearrow{?}{}{}'));
    expect(convert(r'\xrightarrow{T}'), '⟦ arrow: -> ; above=T ⟧');
    expect(convert(r'\xleftarrow[b]{}'), '⟦ arrow: <- ; below=b ⟧');
    expect(convert(r'\xrightarrow[\text{H}_2\text{O}]{\Delta}'), '⟦ arrow: -> ; above=Δ ; below=H₂O ⟧');
    final frac = convertLatex(math(r'\frac{a}{b_2}'));
    expect(convert(r'\boxed{\frac{a}{b_2}}'), '⟦ box: $frac ⟧');
    expect(convert(r'\dashedbox{x}'), '⟦ box[dashed]: x ⟧');
    expect(convert(r'\doublebox{\boxed{x}}'), '⟦ box[double]: "⟦ box: x ⟧" ⟧');
    expect(convertLatex(r'输出 \doublebox{\boxed{x}}。', packages: packages),
        '输出 ⟦ box[double]: "⟦ box: x ⟧" ⟧。');
    final expectation = convert(r'\expect{X}');
    expect(convert(r'\doublebox{\expect{X}}'), '⟦ box[double]: $expectation ⟧');
    expect(convert(r'\labeltop{A}{B}'), '⟦ stack: B ; above=A ⟧');
    expect(convert(r'\labelbot{A}{B}'), '⟦ stack: B ; below=A ⟧');
    expect(convert(r'\stackop{B}{A}{C}'), '⟦ stack: B ; above=A ; below=C ⟧');
    expect(convert(r'\boxed{\text{a;"b}}'), r'⟦ box: "a;\"b" ⟧');
    final bare = prepareHandwritingTextDetailed(r'计算 \xrightarrow[B]{A} 完成', packages: packages);
    expect(bare.output, '计算 ⟦ arrow: -> ; above=A ; below=B ⟧ 完成');
    expect(bare.usedCommands, {r'\xrightarrow'});
  });

  test('reaction conditions and legacy behavior', () {
    expect(convert(r'\ce{2H2 + O2 ->[\Delta] 2H2O}'), '2H₂+O₂⟦ arrow: -> ; above=Δ ⟧2H₂O');
    expect(convert(r'\ce{A <=>[H2O][OH-] B}'), 'A⟦ arrow: <=> ; above=H₂O ; below=OH⁻ ⟧B');
    for (final body in [r'\ce{A ->[\SI{2}{m}] B}', r'\ce{A ->[x B}']) {
      expect(convert(body), math(body));
    }
    final water = custom.copyWith(macros: [macro('water', 'H2O')]);
    expect(convertLatex(r'$\ce{\water ->[\water] B}$', packages: [...packages, water]),
        'H₂O⟦ arrow: -> ; above=H₂O ⟧B');
    final equilibrium = prepareFormulaForPreview(r'\ce{A <=>[H2O][OH-] B}', packages: packages);
    expect(equilibrium, contains(r'\rightleftharpoons'));
    expect(equilibrium, contains(r'H_{2}O'));
    final raw = math(r'\ce{H2 ->[\Delta] H}');
    expect(convertLatex(raw), raw);
    expect(convertLatex(raw, packages: []), raw);
    expect(convertLatex(math(r'\boxed{x^2+\alpha}')), 'x²+α');
    const block = r'⟦ stack: "⟦ box: **a** ⟧" ; above="__; ⟧" ⟧';
    expect(cleanMarkdown(block), block);
    expect(prepareHandwritingText(block, packages: packages), block);
  });

  test('derived previews and cross-kind override use the winning definition', () {
    final p = custom.copyWith(drawings: const [
      TexDrawingRule(command: 'frame', args: 1, primitive: TexDrawingPrimitive.box, bodyTemplate: '#1'),
      TexDrawingRule(command: 'mark', args: 2, primitive: TexDrawingPrimitive.stack,
          bodyTemplate: '#1', aboveTemplate: '#2'),
      TexDrawingRule(command: 'arr', args: 1, primitive: TexDrawingPrimitive.arrow,
          arrowKind: '<-', belowTemplate: '#1'),
    ]);
    final preview = prepareFormulaForPreview(r'\frame{\mark{A}{\arr{x}}}', packages: [p]);
    expect(preview, r'\boxed{\overset{\underset{x}{\leftarrow}}{A}}');
    final m = custom.copyWith(id: 'override', macros: [macro('frame', 'y', 1)]);
    expect(convertLatex(r'$\frame{x}$', packages: [p, m]), 'y');
    expect(convertLatex(r'$\frame{x}$', packages: [m, p]), '⟦ box: x ⟧');
  });

  test('nested drawings preserve structured fields and hide markers', () {
    for (final source in [r'\boxed{A \xrightarrow{\Delta} B}',
        r'\boxed{\ce{2H2 + O2 ->[\Delta] 2H2O}}']) {
      final result = convertLatexDetailed(math(source), packages: packages);
      expect(result.formulasConverted, 1);
      expect(result.formulasFallback, 0);
      expect(result.output, contains('\u27e6 box: "'));
      expect(result.output, contains('\u27e6 arrow: -> ; above=\u0394 \u27e7'));
      expect(result.output, isNot(contains('PNCHDRW')));
    }
    for (final value in ['a;b', 'a=b', 'a"b', '\u27e6x\u27e7', ' a ']) {
      final p = custom.copyWith(drawings: [TexDrawingRule(command: 'literal', args: 0,
          primitive: TexDrawingPrimitive.box, bodyTemplate: '\\text{$value}')]);
      final output = convertLatex(math(r'\literal'), packages: [p]);
      expect(output, contains(jsonEncode(value)), reason: value);
      expect(output, isNot(contains('PNCHDRW')));
    }
  });

  test('rejected cross-package cycle does not report conflicts or replace rules', () {
    final a = custom.copyWith(macros: [macro('a', r'\b'), macro('winner', 'A')]);
    final b = custom.copyWith(id: 'second', macros: [macro('b', r'\c')]);
    final c = custom.copyWith(id: 'third', macros: [macro('c', r'\a'), macro('winner', 'C')]);
    final compiled = CompiledTexPackages.compile([a, b, c]);
    expect(compiled.diagnostics.where((d) => d.code == 'macro_cycle'), hasLength(1));
    expect(compiled.diagnostics.where((d) => d.code == 'command_conflict'), isEmpty);
    expect(convertLatex(math(r'\winner'), packages: [a, b, c]), 'A');
    final empty = prepareHandwritingTextDetailed('', packages: [a, b, c]);
    expect(empty.output, '');
    expect(empty.diagnostics.map((d) => d.code), contains('macro_cycle'));
    expect(empty.formulasConverted, 0);
    expect(empty.formulasFallback, 0);
    expect(empty.usedCommands, isEmpty);
  });

  test('bare package commands respect literal regions and explicit math', () {
    final p = custom.copyWith(macros: [macro('zz', 'Z')]);
    final input = r'Before \zz, `\zz`, https://example.com/\zz, [link](path/\zz) and $\zz$.';
    final result = convertLatexDetailed(input, packages: [p]);
    expect(result.output, r'Before Z, `\zz`, https://example.com/\zz, [link](path/\zz) and Z.');
    expect(result.usedCommands, {r'\zz'});
    expect(result.formulasFallback, 0);
  });

  test('explicit preview template expands nested arguments into valid LaTeX', () {
    final p = custom.copyWith(drawings: const [TexDrawingRule(command: 'frame', args: 1,
      primitive: TexDrawingPrimitive.box, bodyTemplate: '#1', previewTemplate: r'\boxed{#1}')],
      macros: [macro('myalpha', r'\alpha')]);
    final preview = prepareFormulaForPreview(r'\frame{\myalpha}', packages: [p]);
    expect(preview, r'\boxed{\alpha}');
    TexParser(preview, const TexParserSettings(throwOnError: true, strict: Strict.ignore)).parse();
  });

  test('legacy public entry points retain behavior without packages', () {
    for (final input in [math(r'\boxed{x^2+\alpha}'), math(r'\ce{H2 ->[\Delta] H}')]) {
      expect(prepareHandwritingText(input), convertLatex(input));
      expect(prepareHandwritingText(input, packages: []), convertLatex(input, packages: []));
    }
  });

  test('all ten defaults compile together and with the community packages', () {
    expect(packages, hasLength(10));
    for (final package in packages) {
      expect(package.defaultEnabled, isTrue, reason: package.id);
      final names = package.name.split(' / ');
      expect(names, hasLength(2));
      expect(displayPackageName(package, const Locale('zh')), names.first);
      expect(displayPackageName(package, const Locale('en')), names.last);
    }
    expect(CompiledTexPackages.compile(packages).diagnostics, isEmpty);
    final community = <TexPackage>[];
    for (final file in Directory('../examples/tex-packages').listSync().whereType<File>()) {
      if (!file.path.endsWith('.panache-tex.json')) continue;
      final bundle = parseTexPackageBundleJson(file.readAsStringSync());
      expect(bundle.diagnostics, isEmpty, reason: file.path);
      community.addAll(bundle.packages);
    }
    expect(community.map((p) => p.id), containsAll([
      'community.quantum-mechanics', 'community.control-theory', 'community.organic-chemistry',
    ]));
    expect(CompiledTexPackages.compile([...packages, ...community]).diagnostics, isEmpty);
  });

  test('default packages preserve native commands', () {
    for (final formula in [
      r'\dv{f}{x}', r'\pdv[2]{u}{x}', r'\abs{x}', r'\norm{v}',
      r'\SI{9.81}{\metre\per\second\squared}', r'\qty{4.7}{\kilo\ohm}',
      r'\si{\metre}', r'\unit{\second}', r'\num{12}',
      r'\ang{30;15;45}', r'\SIrange{400}{700}{\nano\meter}',
      r'\SIlist{10;20;50}{\hertz}', r'\SIproduct{22.86 x 10.16}{\mm}',
      r'\ce{2H2 + O2 -> 2H2O}', r'\bra{\psi}', r'\ket{\phi}', r'\braket{\psi|\phi}',
    ]) {
      final raw = math(formula);
      final result = convertLatexDetailed(raw, packages: packages);
      expect(result.formulasConverted, 1, reason: formula);
      expect(result.output, convertLatex(raw), reason: formula);
    }
  });

  for (final package in packages) {
    final examples = {
      ...package.examples.map((e) => e.input),
      ...package.macros.map((m) => m.example),
      ...package.drawings.map((d) => d.example),
    };
    for (final example in examples) {
      test('${package.id} $example', () {
        final raw = math(example);
        for (final active in [[package], packages]) {
          final report = convertLatexDetailed(raw, packages: active);
          expect(report.diagnostics, isEmpty);
          expect(report.output.trim(), isNotEmpty);
          expect(report.formulasConverted, 1);
          expect(report.formulasFallback, 0);
          expect(report.output, isNot(raw));
          expect(report.output, isNot(contains('PNCHDRW')));
          final preview = prepareFormulaForPreview(example, packages: active);
          expect(Math.tex(preview).parseError, isNull);
          TexParser(preview, const TexParserSettings(throwOnError: true, strict: Strict.ignore)).parse();
        }
      });
    }
  }
}

