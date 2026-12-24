import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  group('重音基底上下标与多层重音去多余括号', () {
    const cases = {
      r'$\hat{\theta}_{\mathrm{MLE}}$': 'θ̂_(MLE)',
      r'$\bar{X}_n$': 'X̄ₙ',
      r'$\vec{v}_0$': 'v⃗₀',
      r'$\dot{\vec{r}}_0$': 'r⃗̇₀',
      r'$\overline{AB}_1$': '(AB)̄₁',
      r'$\underline{a+b}_1$': '(a+b)̲₁',
      r'$\underbrace{a+b}_{n}$': '⟦ brace[under]: a+b ; below=n ⟧',
      r'$\overbrace{a+b}^{n}$': '⟦ brace[over]: a+b ; above=n ⟧',
      r'$\hat{x+y}_1$': '(x+y)̂₁',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
      });
    }
  });

  group('limsup/liminf/argmin 与 operatorname 算子及下标归属修复', () {
    const cases = {
      r'$\limsup_{k\to\infty} a_k$': 'lim sup_(k→∞) aₖ',
      r'$$\limsup_{k\to\infty} a_k$$': 'lim sup_(k→∞) aₖ',
      r'\limsup_{k\to\infty} a_k': 'lim sup_(k→∞) aₖ',
      r'$\liminf_{n\to\infty} x_n$': 'lim inf_(n→∞) xₙ',
      r'$\limsup_{k\to\infty} |a_k|^{1/k}$': 'lim sup_(k→∞) |aₖ|^(1/k)',
      r'$\limsup_{k\to\infty} (a_k+b_k)^2$': 'lim sup_(k→∞)(aₖ+bₖ)²',
      r"$\hat{f}'(x)$": 'f̂′(x)',
      r'$\argmin_{\theta\in\Theta} L_\theta(x)$': 'arg min_(θ∈Θ) L_(θ)(x)',
      r'$\argmax_{k} p_k$': 'arg maxₖ pₖ',
      r'$\plim_{n\to\infty} X_n$': '⟦ stack: plim ; below=n→∞ ⟧ Xₙ',
      r'$$\max_{1\le i\le n} x_i$$': '⟦ stack: max ; below=1≤i≤n ⟧ xᵢ',
      r'$\max_{1\le i\le n}^{2} x_i$':
          '⟦ stack: max ; above=2 ; below=1≤i≤n ⟧ xᵢ',
      r'$\lim_{x\to 0}^{1} f(x)$': '⟦ stack: lim ; above=1 ; below=x→0 ⟧ f(x)',
      r'$\operatorname{rank} A_1$': 'rank A₁',
      r'$\operatorname{rank} {A_1}^2$': 'rank(A₁)²',
      r'$\left(\operatorname{rank} A\right)_1$': '(rank A)₁',
      r'$\operatorname{Var} X_i^2$': 'Var Xᵢ²',
      r'$\operatorname*{max}_{i=1}^{n} x_i$': 'maxᵢ₌₁ⁿ xᵢ',
      r'$\operatorname*{max}\limits_{i=1}^{n} x_i$':
          '⟦ stack: max ; above=n ; below="i=1" ⟧ xᵢ',
      r'${\sin x}^2$': '(sin x)²',
      r'${\sin x}_1$': '(sin x)₁',
      r'${\ln x}^2$': '(ln x)²',
      r'${\det A}^2$': '(det A)²',
      r'${\lim_{x\to 0} f}^2$': '(lim_(x→0) f)²',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
      });
    }
  });
}
