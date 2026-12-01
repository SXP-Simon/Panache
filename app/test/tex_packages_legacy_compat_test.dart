import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';

import 'support/chemistry_course_cases.dart';
import 'support/latex_curriculum_cases.dart';

void main() {
  final packages = builtInTexPackages();
  String enabled(String source) => convertLatex(source, packages: packages);
  void same(String source) =>
      expect(enabled(source), convertLatex(source), reason: source);
  List<dynamic> fixture(String name) =>
      jsonDecode(File('test/fixtures/$name.json').readAsStringSync())
          as List<dynamic>;

  test('all ten built-ins are enabled by default', () {
    expect(packages, hasLength(10));
    expect(packages.every((p) => p.defaultEnabled), isTrue);
  });
  for (final course in latexCurriculumCases.entries) {
    for (final (name, source, _) in course.value) {
      test('curriculum ${course.key}: $name', () => same(source));
    }
  }
  for (final entry in fixture('latex')) {
    final source = entry[1] as String;
    test('legacy latex: ${entry[0]}', () {
      const upgrades = <String, String>{
        'boxed formula': '\u27e6 box: x\u00b2+\u03b1 \u27e7',
        'nested braces': '\u27e6 box: (a)/(b) \u27e7',
        'nested boxes': '\u27e6 box: "\u27e6 box: x\u2081 \u27e7" \u27e7',
        'escaped braces': '\u27e6 box: {a,b} \u27e7',
        'sized parentheses in boxed prose': '\u6545\u6240\u6c42\u516c\u5f0f\u4e3a \u27e6 box: \u00ac(p\u2227(q\u2227\u00acr)) \u27e7\uff0c\u5176\u4e2d\u4ec5\u542b\u8054\u7ed3\u8bcd \u00ac \u548c \u2227\u3002',
      };
      expect(
        enabled(source),
        upgrades[entry[0]] ?? convertLatex(source),
        reason: source.length < 300 ? source : 'oversized legacy input',
      );
    });
  }
  for (final entry in fixture('physics_latex')) {
    final source = '\$${entry['source']}\$';
    test('physics: ${entry['name']}', () => same(source));
  }
  for (final entry in fixture('automata-latex')) {
    for (final delimiters in [
      (r'$', r'$'),
      (r'$$', r'$$'),
      (r'\(', r'\)'),
      (r'\[', r'\]'),
    ]) {
      final source = '${delimiters.$1}${entry[1]}${delimiters.$2}';
      test('automata ${entry[0]} ${delimiters.$1}', () => same(source));
    }
  }
  for (final source in chemistryCourseCases.keys) {
    test('chemistry supported: $source', () => same(source));
  }
  const arrows = [r'$\ce{H2 ->[\Delta] H}$', r'$\ce{A <=>[H2O][OH-] B}$'];
  for (final source in chemistryUnsupportedCases) {
    test('chemistry unsupported: $source', () {
      expect(convertLatex(source), source);
      if (arrows.contains(source)) {
        expect(enabled(source), contains('⟦ arrow:'));
      } else {
        expect(enabled(source), source);
      }
    });
  }
  test('boxed upgrades and bounded fallback', () {
    expect(enabled(r'$\boxed{x+1}$'), '⟦ box: x+1 ⟧');
    for (final source in [
      r'$\boxed{x+1$',
      '\$${r'\boxed{' * 1000}x${'}' * 1000}\$',
    ]) {
      expect(enabled(source), source);
    }
  });
}
