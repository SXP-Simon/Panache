import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  test('支持否定语义与偏序关系宏及 \\not 组合', () {
    expect(convertLatex(r'$M \not\models \varphi$'), 'M⊭φ');
    expect(convertLatex(r'$M \nmodels \varphi$'), 'M⊭φ');
    expect(convertLatex(r'$M \not{\models} \varphi$'), 'M⊭φ');
    expect(convertLatex(r'$a \not\preceq b$'), 'a⋠b');
    expect(convertLatex(r'$a \not\succeq b$'), 'a⋡b');
    expect(convertLatex(r'M \not\models \varphi'), 'M⊭φ');
    expect(convertLatex(r'若 a \not\preceq b 则成立'), '若 a ⋠ b 则成立');
    expect(convertLatex(r'$\text{\nmodels}$'), r'$\text{\nmodels}$');
    expect(convertLatex(r'$\textrm{\nmodels}$'), r'$\textrm{\nmodels}$');
    expect(convertLatex(r'$\textbf{\not\models}$'), r'$\textbf{\not\models}$');
    expect(convertLatex(r'$\verb|\nmodels|$'), r'\nmodels');
    expect(convertLatex(r'$\verb*|\nmodels|$'), r'\nmodels');
    expect(convertLatex(r'$\verb|\nmodels$'), r'$\verb|\nmodels$');
    expect(convertLatex(r'若 a \not{\preceq} b 则成立'), '若 a ⋠ b 则成立');
    expect(convertLatex(r'$\not\modelsx$'), r'$\not\modelsx$');
    expect(convertLatex(r'$\not{a}$'), r'$\not{a}$');
    expect(convertLatex(r'$a \not\doteq b$'), r'$a \not\doteq b$');
  });

  test('消除 \\mod 双空格并保留 \\pmod 与 \\pod 行为', () {
    expect(convertLatex(r'$a \equiv b \mod m$'), 'a≡b mod m');
    expect(convertLatex(r'$a \equiv b \mod{m}$'), 'a≡b mod m');
    expect(convertLatex(r'a \equiv b \mod m'), 'a≡b mod m');
    expect(convertLatex(r'$a \equiv b \pmod n$'), 'a≡b (mod n)');
    expect(convertLatex(r'$a \equiv b \pod n$'), 'a≡b (n)');
    expect(convertLatex(r'$\text{\mod m}$'), r'$\text{\mod m}$');
    expect(convertLatex(r'$\mod$'), r'$\mod$');
  });

  test('多词正体算子与 \\operatorname* 不套多余圆括号且保持序列下标归属', () {
    expect(convertLatex(r'Use \operatorname* in prose.'), r'Use \operatorname* in prose.');
    expect(
      convertLatex(r'$\operatorname*{arg\,max}_{x \in C} f(x)$'),
      'arg max_(x∈C) f(x)',
    );
    expect(
      convertLatex(r'$\operatorname*{arg\,max}_{x}^{k} f(x)$'),
      'arg maxₓᵏ f(x)',
    );
    expect(
      convertLatex(r'$\operatorname*{arg\,max}\limits_x^k f(x)$'),
      '⟦ stack: arg max ; above=k ; below=x ⟧ f(x)',
    );
    expect(convertLatex(r'$(\operatorname{diag}(A))^2$'), '(diag(A))²');
    expect(
      convertLatex(r'$\operatorname*{arg\,max}_x f(x)^2$'),
      'arg maxₓ f(x)²',
    );
    expect(
      convertLatex(r'最优解 x^* = \operatorname*{arg\,max}_{x \in C} f(x)'),
      '最优解 x^* = arg max_(x∈C) f(x)',
    );
    expect(
      convertLatex(r'\operatorname*{arg max}_{x} f(x)'),
      'argmaxₓ f(x)',
    );
    expect(convertLatex(r'$\operatorname*{ess\,sup}_{x} |f(x)|$'), 'ess supₓ |f(x)|');
    expect(convertLatex(r'$\operatorname{arg\,max}_{x} f(x)$'), 'arg maxₓ f(x)');
    expect(convertLatex(r'$\liminf_{n\to\infty} a_n$'), 'lim inf_(n→∞) aₙ');
    expect(convertLatex(r'$\limsup_{n\to\infty} a_n$'), 'lim sup_(n→∞) aₙ');
    expect(convertLatex(r'$\liminf_{n\to\infty} x_n^2$'), 'lim inf_(n→∞) xₙ²');
    expect(convertLatex(r'$\operatorname*{arg\,max}_x p_i$'), 'arg maxₓ pᵢ');
    expect(convertLatex(r'$\mathrm{SO}_4$'), 'SO₄');
    expect(convertLatex(r'$(a+b)_x$'), '(a+b)ₓ');
  });
}
