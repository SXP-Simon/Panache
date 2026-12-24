import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  test('水平花括号保留花括号结构与标注语义，不转为幂或下标', () {
    expect(
      convertLatex(r'$\overbrace{x+y}^{2}$'),
      '⟦ brace[over]: x+y ; above=2 ⟧',
    );
    expect(
      convertLatex(r'$\overbrace{x^2+2xy+y^2}^{\text{完全平方}}$'),
      '⟦ brace[over]: x²+2xy+y² ; above=完全平方 ⟧',
    );
    expect(
      convertLatex(r'$\underbrace{a+a+\cdots+a}_{n\text{ 个}}$'),
      '⟦ brace[under]: a+a+···+a ; below=n 个 ⟧',
    );
    expect(
      convertLatex(r'$\overbrace{x+y}$'),
      '⟦ brace[over]: x+y ⟧',
    );
    expect(
      convertLatex(r'$\underbrace{x+y}$'),
      '⟦ brace[under]: x+y ⟧',
    );
  });

  test('overset 与 underset 输出居中堆叠结构并合并双侧标注', () {
    expect(
      convertLatex(r'$\overset{\text{L' "'" r'H}}{=}$'),
      '⟦ stack: "=" ; above=L\'H ⟧',
    );
    expect(
      convertLatex(r'$\underset{\theta\in\Theta}{\arg\min}\ L(\theta)$'),
      '⟦ stack: arg min ; below=θ∈Θ ⟧ L(θ)',
    );
    expect(
      convertLatex(r'$A \overset{\text{def}}{=} \{x \in \mathbb{R} \mid x > 0\}$'),
      'A⟦ stack: "=" ; above=def ⟧{x∈ℝ|x>0}',
    );
    expect(
      convertLatex(r'$f(x) \overset{(1)}{\underset{n\to\infty}{=}} g(x)$'),
      'f(x)⟦ stack: "=" ; above=(1) ; below=n→∞ ⟧g(x)',
    );
    expect(
      convertLatex(r'$f(x) \underset{n\to\infty}{\overset{(1)}{=}} g(x)$'),
      'f(x)⟦ stack: "=" ; above=(1) ; below=n→∞ ⟧g(x)',
    );
  });

  test('常见极限写法保持既有可读形式，复杂组合保留括号与转义', () {
    expect(
      convertLatex(r'$\lim_{n\to\infty}\frac{1}{n}=0$'),
      'lim_(n→∞) (1)/(n)=0',
    );
    expect(
      prepareHandwritingText(r'$\underbrace{a=b;c}_{k=1}$'),
      '⟦ brace[under]: "a=b;c" ; below="k=1" ⟧',
    );
    expect(
      convertLatex(r'$\underbrace{[0, 1)}_{I}$'),
      '⟦ brace[under]: "[0,1)" ; below=I ⟧',
    );
    expect(
      convertLatex(r'$\overset{x\in(0,1]}{=}$'),
      '⟦ stack: "=" ; above="x∈(0,1]" ⟧',
    );
    expect(convertLatex(r'$\overset{}{\underset{}{x}}$'), 'x');
    expect(convertLatex(r'$\overbrace{}^{2}$'), r'$\overbrace{}^{2}$');
    expect(convertLatex(r'$\overset{a}{}$'), r'$\overset{a}{}$');
    expect(
      convertLatex(r'由 \stackrel{\text{def}}{=} 知'),
      '由 ⟦ stack: "=" ; above=def ⟧ 知',
    );
  });
}
