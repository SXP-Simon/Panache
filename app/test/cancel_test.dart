import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  group('手写约分与划消线协议', () {
    test('支持 \\cancel、\\bcancel、\\xcancel 的行内、独立与裸文本转换', () {
      expect(convertLatex(r'$\cancel{x}$'), '⟦ cancel: x ⟧');
      expect(convertLatex(r'\[\bcancel{x-1}\]'), '⟦ cancel[back]: x-1 ⟧');
      expect(convertLatex(r'$\xcancel{0 \cdot v_0 t}$'), '⟦ cancel[cross]: 0·v₀t ⟧');
      expect(convertLatex(r'约去 \cancel{a} 后得结果'), '约去 ⟦ cancel: a ⟧ 后得结果');
      expect(convertLatex(r'量纲 \bcancel{\mathrm{s}} 与 \xcancel{0}'), '量纲 ⟦ cancel[back]: s ⟧ 与 ⟦ cancel[cross]: 0 ⟧');
    });

    test('紧邻斜线和上下标保持正确分组', () {
      expect(convertLatex(r'$\cancel{x}/y$'), '(⟦ cancel: x ⟧)/y');
      expect(convertLatex(r'$x/\cancel{y}$'), 'x/(⟦ cancel: y ⟧)');
      expect(convertLatex(r'\cancel{x}/y'), '(⟦ cancel: x ⟧)/y');
      expect(convertLatex(r'x/\cancel{y}'), 'x/(⟦ cancel: y ⟧)');
      expect(convertLatex(r'$\cancel{x}^2$'), '⟦ cancel: x ⟧²');
      expect(convertLatex(r'$\cancel{x}^2/y$'), '(⟦ cancel: x ⟧²)/y');
      expect(convertLatex(r'$\cancel{x}/\cancel{y}$'), '(⟦ cancel: x ⟧)/(⟦ cancel: y ⟧)');
      expect(convertLatex(r'$a/b\cancel{c}/d$'), 'a/b (⟦ cancel: c ⟧)/d');
      expect(convertLatex(r'a/b\cancel{c}/d'), 'a/b (⟦ cancel: c ⟧)/d');
    });

    test('支持嵌套划消、分式约分、裂项相消、单位与离子表达式', () {
      expect(
        convertLatex(r'$\cancel{a + \bcancel{b}}$'),
        '⟦ cancel: a+⟦ cancel[back]: b ⟧ ⟧',
      );
      expect(
        convertLatex(r'$\begin{pmatrix}\cancel{x}&1\\0&1\end{pmatrix}$'),
        '⟦ pmatrix: "⟦ cancel: x ⟧"  1 ; 0  1 ⟧',
      );
      expect(
        convertLatex(r'$\frac{\cancel{(x-1)}(x+1)}{\cancel{x-1}}$'),
        '(⟦ cancel: (x-1) ⟧(x+1))/(⟦ cancel: x-1 ⟧)',
      );
      expect(
        convertLatex(r'$(a_1 - \cancel{a_2}) + (\cancel{a_2} - a_3)$'),
        '(a₁-⟦ cancel: a₂ ⟧)+(⟦ cancel: a₂ ⟧-a₃)',
      );
      expect(
        convertLatex(r'$\frac{\bcancel{\mathrm{s}}}{\mathrm{m}}$'),
        '(⟦ cancel[back]: s ⟧)/(m)',
      );
      expect(
        convertLatex(r'$\cancel{\mathrm{Na}^+} + \mathrm{Cl}^-$'),
        '⟦ cancel: Na⁺ ⟧+Cl⁻',
      );
    });

    test('含分号、引号、反斜线或未闭合括号的内容进行 JSON 引号转义', () {
      expect(
        convertLatex(r'$\cancel{a;b}$'),
        '⟦ cancel: "a;b" ⟧',
      );
      expect(
        convertLatex(r'$\cancel{a + \cancel{b;c}}$'),
        '⟦ cancel: "a+⟦ cancel: \\"b;c\\" ⟧" ⟧',
      );
      expect(
        convertLatex(r'$\cancel{\text{"a\textbackslash{}b"}}$'),
        '⟦ cancel: "\\"a\\\\b\\"" ⟧',
      );
      expect(
        convertLatex(r'$\cancel{\text{(a}}$'),
        '⟦ cancel: "(a" ⟧',
      );
    });

    test('水平删除线 \\sout、空参数与非法写法保持原文回退', () {
      for (final source in [
        r'$\sout{x}$',
        r'$\sout{x}+1$',
        r'$\cancel{}$',
        r'$\cancel{\ }$',
        r'$\cancel{x$',
      ]) {
        expect(convertLatex(source), source, reason: source);
      }
    });
  });
}
