import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/latex_ast.dart';

void main() {
  const settings = TexParserSettings(displayMode: true, throwOnError: true);

  test('显式分式和相邻斜线保持各自的操作数', () {
    final cases = {
      r'$a/\frac{b}{c}$': 'a/((b)/(c))',
      r'$a/{\frac{b}{c}}$': 'a/((b)/(c))',
      r'$a/\frac{b}{c}^2$': 'a/(((b)/(c))²)',
      r'$a/b\frac{c}{d}$': 'a/b (c)/(d)',
      r'$a/b\frac{1}{2}$': 'a/b ½',
      r'令 a/\dfrac{b}{c} 为商': '令 a/((b)/(c)) 为商',
      r'$\begin{aligned}y&=a/\frac{b}{c}\end{aligned}$': 'y=a/((b)/(c))',
      r'$\frac{a}{b}/c$': '((a)/(b))/c',
      r'$\frac{a}{b}/\frac{c}{d}$': '((a)/(b))/((c)/(d))',
      r'$\sqrt{a}/\sqrt{b}$': '(√(a))/(√(b))',
      r'$\frac{a}{b}/c^{-\alpha}$': '((a)/(b))/(c^(-α))',
      r'$c^{-\alpha}/\frac{a}{b}$': '(c^(-α))/((a)/(b))',
      r'$a/bx^2$': 'a/bx²',
      'text x / y': 'text x / y',
      r'$\frac{a}{\frac{b}{c}}$': '(a)/((b)/(c))',
      r'$a/b+\frac{c}{d}$': 'a/b+(c)/(d)',
      r'$a\,/\,\frac{b}{c}$': 'a / (b)/(c)',
    };
    for (final entry in cases.entries) {
      expect(convertLatex(entry.key), entry.value, reason: entry.key);
    }
  });

  test('每层子节点消耗一级嵌套预算', () {
    final row = TexParser('x', settings).parse();
    expect(renderLatexNode(row, 63), 'x');
    expect(
      () => renderLatexNode(row, 64),
      throwsA(
        isA<FormatException>().having(
          (e) => e.message,
          'message',
          'Math nesting limit',
        ),
      ),
    );
  });

  test('根式内的空白沿用外层分段模式', () {
    final root = TexParser(r'\sqrt{a\quad b}', settings).parse();
    expect(renderLatexNode(root), '√(a b)');
    expect(renderLatexNode(root, 0, 'cases'), '√(a  b)');
  });

  test('无法写作上标的根指数保留原有错误', () {
    final root = TexParser(r'\sqrt[q]{x}', settings).parse();
    expect(
      () => renderLatexNode(root),
      throwsA(
        isA<FormatException>().having(
          (e) => e.message,
          'message',
          'Unsupported root index',
        ),
      ),
    );
  });
}
