import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/latex_ast.dart';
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
  test('核素前置上下标与张量错位下标边界', () {
    expect(
      convertLatex(
        r'$${}^{235}_{92}\mathrm{U} + {}^{1}_{0}\mathrm{n} \to {}^{141}_{56}\mathrm{Ba} + {}^{92}_{36}\mathrm{Kr} + 3{}^{1}_{0}\mathrm{n}$$',
      ),
      '⟦ prescript: U ; above=235 ; below=92 ⟧+⟦ prescript: n ; above=1 ; below=0 ⟧→⟦ prescript: Ba ; above=141 ; below=56 ⟧+⟦ prescript: Kr ; above=92 ; below=36 ⟧+3⟦ prescript: n ; above=1 ; below=0 ⟧',
    );
    expect(
      convertLatex(r'${}^{4}_{2}\mathrm{He}^{2+}$'),
      '⟦ prescript: He ; above=4 ; below=2 ⟧²⁺',
    );
    expect(convertLatex(r'$T{}^i{}_j$'), 'Tⁱ\u2060ⱼ');
    expect(convertLatex(r'$\ce{^{14}_{6}C -> ^{14}_{7}N + ^{0}_{-1}e}$'),
        '⟦ prescript: C ; above=14 ; below=6 ⟧→⟦ prescript: N ; above=14 ; below=7 ⟧+⟦ prescript: e ; above=0 ; below=-1 ⟧');
    expect(
      convertLatex(r'$\ce{^{11}_{6}C -> ^{11}_{5}B + ^{0}_{+1}e}$'),
      '⟦ prescript: C ; above=11 ; below=6 ⟧→⟦ prescript: B ; above=11 ; below=5 ⟧+⟦ prescript: e ; above=0 ; below=+1 ⟧',
    );
    expect(
      convertLatex(r'$^{14}\mathrm{C}$'),
      '⟦ prescript: C ; above=14 ⟧',
    );
    expect(
      convertLatex(r'${}^{14}\mathrm{C}/{}^{12}\mathrm{C}$'),
      '(⟦ prescript: C ; above=14 ⟧)/(⟦ prescript: C ; above=12 ⟧)',
    );
    expect(convertLatex(r'$2{}^3 x$'), '2³x');
    expect(convertLatex(r'$3{}^{14}\mathrm{C}$'), '3⟦ prescript: C ; above=14 ⟧');
    expect(
      convertLatex(r'$\ce{^14C}$'),
      '⟦ prescript: C ; above=14 ⟧',
    );
    expect(convertLatex(r'$\ce{^14CuSO4}$'), '¹⁴CuSO₄');
    expect(
      convertLatex(r'${}^{235}_{92}\mathrm{U} \longrightarrow {}^{141}_{56}\mathrm{Ba}$'),
      '⟦ prescript: U ; above=235 ; below=92 ⟧→⟦ prescript: Ba ; above=141 ; below=56 ⟧',
    );
    expect(
      convertLatex(
        r'$\begin{aligned}{}^{235}_{92}\mathrm{U} + {}^{1}_{0}\mathrm{n} &= {}^{141}_{56}\mathrm{Ba}\end{aligned}$',
      ),
      '⟦ prescript: U ; above=235 ; below=92 ⟧+⟦ prescript: n ; above=1 ; below=0 ⟧=⟦ prescript: Ba ; above=141 ; below=56 ⟧',
    );
    expect(
      convertLatex(
        r'$\begin{cases}{}^{14}_{6}\mathrm{C} & t=0\\ {}^{14}_{7}\mathrm{N} & t>0\end{cases}$',
      ),
      '⟦ cases: "⟦ prescript: C ; above=14 ; below=6 ⟧"  t=0 ; "⟦ prescript: N ; above=14 ; below=7 ⟧"  t>0 ⟧',
    );
  });
  test('formatStructuredPrescript 转义内部引号、反斜杠、未配对括号并拦截控制字符', () {
    expect(
      formatStructuredPrescript(base: 'a"b', above: r'x\y', below: '(z'),
      r'⟦ prescript: "a\"b" ; above="x\\y" ; below="(z" ⟧',
    );
    expect(
      formatStructuredPrescript(base: 'C', above: ' ', below: '6'),
      '⟦ prescript: C ; below=6 ⟧',
    );
    expect(
      () => formatStructuredPrescript(base: 'C\n', above: '14'),
      throwsFormatException,
    );
  });
}
