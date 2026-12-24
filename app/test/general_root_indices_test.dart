import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  test('任意根指数输出结构化 root 协议，不丢失或拆裂上标', () {
    expect(
      convertLatex(r'$\sqrt[k]{|a_k|}$'),
      '⟦ root: |aₖ| ; index=k ⟧',
    );
    expect(
      convertLatex(r'$\lim_{n\to\infty}\sqrt[n+1]{x_n} = \sqrt[2k]{a}$'),
      'lim_(n→∞) ⟦ root: xₙ ; index=n+1 ⟧=⟦ root: a ; index=2k ⟧',
    );
    expect(
      convertLatex(r'$\|x\|_p = \sqrt[p]{\sum_{i=1}^n |x_i|^p}$'),
      '||x||ₚ=⟦ root: ∑ᵢ₌₁ⁿ|xᵢ|^(p) ; index=p ⟧',
    );
    expect(
      convertLatex(r'$\sqrt[k]{\left(\frac{k}{2k+1}\right)^k}$'),
      '⟦ root: ((k)/(2k+1))ᵏ ; index=k ⟧',
    );
    expect(convertLatex(r'$\sqrt[k]{}$'), r'$\sqrt[k]{}$');
    expect(convertLatex(r'$\sqrt[]{x}$'), r'$\sqrt[]{x}$');
  });

  test('带简单整数或 n 根次的根式保持既有写法并在前驱基底后留白', () {
    expect(convertLatex(r'$\sqrt[5]{x}$'), '⁵√(x)');
    expect(convertLatex(r'$\sqrt[n]{x}$'), 'ⁿ√(x)');
    expect(convertLatex(r'$x\sqrt[3]{x}$'), 'x ³√(x)');
    expect(convertLatex(r'$a^2\sqrt[3]{b}$'), 'a² ³√(b)');
    expect(convertLatex(r'$x^3\sqrt{x}$'), 'x³√(x)');
    expect(convertLatex(r'$x_+\sqrt[3]{y}$'), 'x₊ ³√(y)');
    expect(convertLatex(r'$x_{(1)}\sqrt[3]{y}$'), 'x₍₁₎ ³√(y)');
    expect(convertLatex(r'$x\sqrt[3]{y}^2$'), 'x(³√(y))²');
    expect(convertLatex(r'$x{}\sqrt[3]{y}$'), 'x ³√(y)');
    expect(convertLatex(r'$x\sqrt[3]{y}/z$'), 'x(³√(y))/z');
  });

  test('裸文本与跨数学边界正确留白且边界输入安全回退', () {
    expect(convertLatex(r'求\sqrt[3]{8}'), '求 ³√(8)');
    expect(convertLatex(r'当a^2\sqrt[3]{b}时'), '当a² ³√(b)时');
    expect(convertLatex(r'值为$\sqrt[3]{27}$'), '值为 ³√(27)');
    expect(convertLatex(r'x$\sqrt[3]{x}$'), 'x ³√(x)');
    expect(convertLatex(r'$\sqrt[3]{}$'), r'$\sqrt[3]{}$');
    expect(convertLatex(r'$\sqrt[k]{(a}$'), '⟦ root: "(a" ; index=k ⟧');

    final nested = '${r'\sqrt[k]{' * 12}x${'}' * 12}';
    final convertedNested = convertLatex('\$$nested\$');
    expect(convertedNested, contains('⟦ root: '));
    expect(convertedNested, isNot(contains(r'\"')));

    final huge = r'$\sqrt[k]{' + 'a' * 16001 + r'}$';
    expect(convertLatex(huge), huge);
  });
}
