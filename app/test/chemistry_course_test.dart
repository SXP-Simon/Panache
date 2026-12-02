import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/text_tools.dart';

import 'support/chemistry_course_cases.dart';

void main() {
  for (final entry in chemistryCourseCases.entries) {
    test('化学和常用宏：${entry.key}', () {
      expect(convertLatex(entry.key), entry.value);
      expect(
        convertLatex(cleanMarkdown('**题目**\n${entry.key}')),
        '题目\n${entry.value}',
      );
    });
  }
  for (final source in chemistryUnsupportedCases) {
    test('不丢失未知化学/宏语法：$source', () {
      expect(convertLatex(source), source);
      expect(convertLatex(cleanMarkdown(source)), source);
    });
  }
  test('分数系数保留各位数字，分母全零才退回原文', () {
    for (final denominator in ['0', '000', '0' * 128]) {
      final source = '\\ce{H2 + 1/$denominator O2}';
      expect(normalizeCourseLatex(source), source);
      expect(
        normalizeCourseLatex(
          '$source +'
          r'\num{2e3}',
        ),
        '$source +'
        r'2\times10^{3}',
      );
      expect(convertLatex('\$$source\$'), '\$$source\$');
    }
    for (final (numerator, denominator) in [
      ('0', '02'),
      ('123456789012345678901234567890', '2'),
      ('1', '9223372036854775807'),
      ('1', '9223372036854775808'),
      ('1', '9' * 128),
      ('1', '${'0' * 32}2'),
    ]) {
      expect(
        normalizeCourseLatex('\\ce{$numerator/$denominator O2}'),
        '\\mathrm{\\frac{$numerator}{$denominator}\\,O_{2}}',
      );
    }
  });
  test('化学长度预算和文字语境', () {
    final huge =
        r'\ce{'
        '${'H2O' * 1500}}';
    expect(normalizeCourseLatex(huge), huge);
    for (final source in [
      r'\text{Use \ce{NH4+} here}',
      r'\\ce{NH4+}',
      r'\ce{H2 ->[\SI{2}{\volt}] H2}',
    ]) {
      expect(normalizeCourseLatex(source), source);
    }
  });
}
