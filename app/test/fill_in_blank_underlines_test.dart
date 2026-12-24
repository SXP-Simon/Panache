import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  String prepare(String source) =>
      prepareHandwritingText(source, packages: builtInTexPackages());

  test('填空题常见空白下划线按宽度比例输出可渲染括号空格结构', () {
    final cm2 = convertLatex(r'$\underline{\hspace{2cm}}$');
    final cm15 = convertLatex(r'$\underline{\hspace*{1.5cm}}$');
    final quads = convertLatex(r'$\underline{\quad\quad\quad}$');
    final thinRule = convertLatex(r'$\underline{\rule{2cm}{0.4pt}}$');
    final bareRule = convertLatex(r'\underline{\rule{2cm}{0.4pt}}');
    final shiftedRule = convertLatex(r'$\underline{\rule[-2pt]{2cm}{0.4pt}}$');
    final zeroHeight = convertLatex(r'$\underline{\rule{2cm}{0pt}}$');
    final standaloneRule = convertLatex(r'$\rule{2cm}{0.4pt}$');
    final bareStandalone = convertLatex(r'\rule{2cm}{0.4pt}');
    final bareShifted = convertLatex(r'\rule[-2pt]{2cm}{0.4pt}');

    final pattern = RegExp(r'^\( +\)\u0332$');
    for (final value in [
      cm2,
      cm15,
      quads,
      thinRule,
      bareRule,
      shiftedRule,
      zeroHeight,
      standaloneRule,
      bareStandalone,
      bareShifted,
    ]) {
      expect(value, matches(pattern), reason: value);
    }
    expect(cm2.length, greaterThan(cm15.length));
    expect(thinRule, cm2);
    expect(bareRule, cm2);
    expect(shiftedRule, cm2);
    expect(zeroHeight, cm2);
    expect(standaloneRule, cm2);
    expect(bareStandalone, cm2);
    expect(bareShifted, cm2);
    expect(quads.length - 3, 12);
    expect(prepareFormulaForPreview(r'\hspace*{2cm}'), r'\hspace{2cm}');
    expect(
      prepareFormulaForPreview(r'\verb|\hspace*{2cm}|'),
      r'\verb|\hspace*{2cm}|',
    );
    expect(
      prepareFormulaForPreview(r'\verb*|\hspace*{2cm}|'),
      r'\verb*|\hspace*{2cm}|',
    );
  });

  test('空格、全角空格、不换行空格与 phantom 填空及支撑行为', () {
    expect(convertLatex(r'$\underline{\ \ \ \ }$'), '(${' ' * 4})\u0332');
    expect(convertLatex(r'$\underline{~~~~}$'), '(${' ' * 4})\u0332');
    // TeX collapses consecutive ASCII spaces in \text{...}; clamp to 2 spaces.
    expect(convertLatex(r'$\underline{\text{   }}$'), '(${' ' * 2})\u0332');
    expect(convertLatex(r'$\underline{\text{\ \ \ }}$'), '(${' ' * 3})\u0332');
    expect(convertLatex(r'$\underline{\text{　　　}}$'), '(${' ' * 12})\u0332');
    final phantom = convertLatex(r'$\underline{\phantom{C_1\cos x + C_2\sin x}}$');
    expect(phantom, matches(RegExp(r'^\( {10,}\)\u0332$')));
    expect(convertLatex(r'$\underline{\hphantom{1234}}$'), '(${' ' * 8})\u0332');
    expect(convertLatex(r'$\left(\vphantom{\frac{1}{2}}x\right)$'), '(x)');
    expect(convertLatex(r'$\rule{2cm}{0pt}x$'), ' x');
    expect(convertLatex(r'$\rule{0pt}{3ex}x$'), 'x');
  });

  test('dirty-02 整段、行首与 Markdown 表格内填空下划线完整保留', () {
    const source =
        '3. 已知函数 \$f(x) = \\underline{\\hspace{2cm}}\$，则导数 \$f\'(0) = \\underline{\\hspace{1.5cm}}\$。\n'
        '4. 微分方程 \$y\'\' + y = 0\$ 的通解为 \$y = \\underline{\\quad\\quad\\quad}\$，'
        '若给定边界长度为 \\underline{\\rule{2cm}{0.4pt}}，则特解唯一。';
    final out = prepare(source);
    expect(out, isNot(contains(r'\underline')));
    expect(out, isNot(contains(r'\rule')));
    expect(RegExp(r'\( {2,}\)\u0332').allMatches(out).length, 4);

    final lineStart = prepare(r'$\underline{\hspace{2cm}}$ = 0');
    expect(lineStart, startsWith('('));
    expect(lineStart, contains(')\u0332 = 0'));

    final table = prepare('| 题目 | 答案 |\n| --- | --- |\n| f(0) | \$\\underline{\\hspace{2cm}}\$ |');
    expect(table, contains('"('));
    expect(table, contains(')\u0332"'));
  });

  test('粗实心矩形、大幅位移与含未知命令的 phantom 保留源码回退', () {
    for (final raw in [
      r'$\rule{1cm}{1cm}$',
      r'$\underline{\rule{1cm}{1cm}}$',
      r'$\rule[10pt]{2cm}{1pt}$',
      r'$\underline{\phantom{\unknowncmd}}$',
      r'$\underline{\vphantom{\unknowncmd}}$',
    ]) {
      expect(convertLatex(raw), raw, reason: raw);
    }
  });

  test('零宽基底、控制字边界、混合文字及矩阵单元格边界', () {
    for (final empty in [
      r'$\underline{\vphantom{x}}$',
      r'$\underline{\phantom{}}$',
      r'$\underline{\hspace{0pt}}$',
      r'$\underline{\rule{0pt}{3ex}}$',
    ]) {
      expect(convertLatex(empty), '', reason: empty);
    }
    expect(
      convertLatex(r'\rule{2cm}{0.4pt}，则特解唯一'),
      matches(RegExp(r'^\( {2,}\)\u0332，则特解唯一$')),
    );
    expect(
      convertLatex(r'\rule[-2pt{2cm}{0.4pt}，则'),
      r'\rule[-2pt{2cm}{0.4pt}，则',
    );
    expect(
      prepareFormulaForPreview(r'\hspacefoo*{2cm}'),
      r'\hspacefoo*{2cm}',
    );
    expect(
      prepareFormulaForPreview(r'\verb|\hspace*{2cm}|\hspace*{2cm}'),
      r'\verb|\hspace*{2cm}|\hspace{2cm}',
    );
    expect(convertLatex(r'$\underline{x\hspace{2cm}}$'), '(x )\u0332');
    expect(convertLatex(r'$\underline{\text{a   }}$'), '(a )\u0332');
    final matrix = convertLatex(
      r'$\begin{pmatrix}\underline{\hspace{2cm}} & 1\end{pmatrix}$',
    );
    expect(matrix, matches(RegExp(r'^⟦ pmatrix: "\( {2,}\)\u0332"  1 ⟧$')));
    final cases = convertLatex(
      r'$\begin{cases}\underline{\hspace{2cm}} & x>0\end{cases}$',
    );
    expect(cases, matches(RegExp(r'^⟦ cases: "\( {2,}\)\u0332"  x>0 ⟧$')));
  });
}
