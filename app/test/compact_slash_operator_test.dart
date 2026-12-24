import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  final packages = builtInTexPackages();

  void expectCases(Map<String, String> cases, {bool checkIdempotent = true}) {
    for (final entry in cases.entries) {
      final converted = convertLatex(entry.key);
      expect(converted, entry.value, reason: 'convertLatex: ${entry.key}');
      final prepared = prepareHandwritingText(entry.key);
      expect(
        prepared,
        entry.value,
        reason: 'prepareHandwritingText: ${entry.key}',
      );
      final withPackages = convertLatex(entry.key, packages: packages);
      expect(
        withPackages,
        entry.value,
        reason: 'convertLatex(packages): ${entry.key}',
      );
      if (checkIdempotent) {
        expect(
          prepareHandwritingText(prepared),
          prepared,
          reason: 'idempotent second pass: ${entry.key} -> $prepared',
        );
      }
    }
  }

  test('分母为前缀函数或大型算子时保留完整操作数且不加多余括号', () {
    expectCases({
      r'$G/\ker\varphi$': 'G/(ker φ)',
      r'$G/{\ker\varphi}$': 'G/(ker φ)',
      r'$V/\operatorname{Im}T$': 'V/(Im T)',
      r'$1/\sin x$': '1/(sin x)',
      r'$1/\sin^2 x$': '1/(sin² x)',
      r'$1/\log_2 n$': '1/(log₂ n)',
      r'$1/\log_b(x)$': '1/(log_(b)(x))',
      r'$1/\log_b x$': '1/(log_(b) x)',
      r'$1/\sin(x)$': '1/sin(x)',
      r'$1/\sin^2(x)$': '1/sin²(x)',
      r'$1/\sin(x)^2$': '1/sin(x)²',
      r'$c/\gcd(a,b)$': 'c/gcd(a,b)',
      r'$1/\sin[x]$': '1/(sin[x])',
      r'$1/\det A$': '1/(det A)',
      r'$1/\dim V (v_1+v_2)$': '1/(dim V)(v₁+v₂)',
      r'$1/\lim_{n\to\infty} a_n$': '1/(lim_(n→∞) aₙ)',
      r'$1/\max_i x_i$': '1/(⟦ stack: max ; below=i ⟧ xᵢ)',
      r'$1/\lim_{x\to 0}(x+1)$': '1/(lim_(x→0)(x+1))',
      r'$1/\sum_{i=1}^n x_i$': '1/(∑ᵢ₌₁ⁿxᵢ)',
      r'$1/\sum_{k=1}^n (k+1)$': '1/(∑ₖ₌₁ⁿ(k+1))',
      r'$\frac{a}{b}/\sum_{i=1}^n x_i$': '((a)/(b))/(∑ᵢ₌₁ⁿxᵢ)',
    });
  });

  test('分子为前缀函数时分组保护且嵌套结构由内向外处理', () {
    expectCases({
      r'$\sin x/x$': '(sin x)/x',
      r'$\sin\theta/\theta$': '(sin θ)/θ',
      r'$\sin x/\cos x$': '(sin x)/(cos x)',
      r"$\sin x'/\cos x'$": '(sin x′)/(cos x′)',
      r'$\sin{30^\circ}/\cos{60^\circ}$': '(sin 30°)/(cos 60°)',
      r'$\sin(30^\circ)/\cos(60^\circ)$': '(sin(30°))/cos(60°)',
      // TexParser splits unbraced 30^\circ after the first digit; ensure no stray space after °/.
      r'$\sin 30^\circ/\cos 60^\circ$': 'sin 30°/cos 60°',
      r'$\dim V/\dim W$': '(dim V)/(dim W)',
      r'$\det A/\det B$': '(det A)/(det B)',
      r'$\ker\varphi/\ker\psi$': '(ker φ)/(ker ψ)',
      r'$\sin(x)/x$': '(sin(x))/x',
      r'$\sin(x)^2/x$': '(sin(x)²)/x',
      r'$\gcd(a,b)/c$': '(gcd(a,b))/c',
      r'$\sin(a/\ker\varphi)/x$': '(sin(a/(ker φ)))/x',
      r'$\sin(a/\frac{b}{c})/x$': '(sin(a/((b)/(c))))/x',
    });
  });

  test('作用域算子在斜线左侧作用于整个商并避免与上标字符粘连', () {
    expectCases({
      r'$\lim_{n\to\infty} a_n/b_n$': 'lim_(n→∞) aₙ/bₙ',
      r'$\lim_{x\to 0} \sin x/x$': 'lim_(x→0) (sin x)/x',
      r'$\lim_{x\to 0} \sin(x)/x$': 'lim_(x→0) (sin(x))/x',
      r'$\lim_{x\to 0} (x+1)/x$': 'lim_(x→0)(x+1)/x',
      r'$\lim_{x\to 0} (1/\sin x)/x$': 'lim_(x→0)(1/(sin x))/x',
      r'$\lim_{x\to 0} \frac{a}{b}/c$': 'lim_(x→0) ((a)/(b))/c',
      r'$\max_{i} a_i/b_i$': '⟦ stack: max ; below=i ⟧ aᵢ/bᵢ',
      r'$\sum_{n=1}^\infty 1/n^2$': '∑ₙ₌₁^(∞)1/n²',
      r'$\sum_{k=1}^n 1/k$': '∑ₖ₌₁ⁿ(1)/k',
      r'$\int_0^1 t/2\,dt$': '∫₀¹(t)/2 dt',
      r'$\sum_{k=1}^\infty \sin k/k$': '∑ₖ₌₁^(∞)(sin k)/k',
    });
    // Pre-existing bare-text bug on origin/main collapses `(lim sup)_(n→∞)` to
    // `(limsup)₍n→∞)` on a second pass regardless of slash fractions.
    expectCases({
      r'$\limsup_{n\to\infty} {\sin n}/n$': 'lim sup_(n→∞) (sin n)/n',
      r'$\limsup_{n\to\infty} (\sin n)/n$': 'lim sup_(n→∞)(sin n)/n',
    }, checkIdempotent: false);
  });

  test('分母后紧跟函数分离间距且空格斜线与无斜线表达保持不变', () {
    expectCases({
      r'$a/b\sin x$': 'a/b sin x',
      r'$a/b\sin(x)$': 'a/b sin(x)',
      r'$a/b\ker\varphi$': 'a/b ker φ',
      r'$a/b\sin x/c$': 'a/b (sin x)/c',
      r'$2\sin x$': '2sin x',
      r'$x\ln x$': 'xln x',
      r'$a\,/\,\sin x$': 'a / sin x',
      r'$\sin x\,/\,\cos x$': 'sin x / cos x',
      r'$G/\ker$': 'G/ker',
      // Non-compact slashes (before °, |, !, ′, or line start) must not gain a space.
      r'$\sin 30^\circ/\cos x/\tan x$': 'sin 30°/(cos x)/(tan x)',
      r'$|x|/\sin x/y$': '|x|/(sin x)/y',
      r'$x!/\sin x/y$': 'x!/(sin x)/y',
      r"$x'/\sin x/y$": 'x′/(sin x)/y',
      r'$/\sin x/y$': '/(sin x)/y',
    });
  });

  test('作用域算子多节点花括号参数末尾函数或结构化操作数正确分组', () {
    expectCases({
      r'$\lim_{x\to 0} {2\sin x}/x$': 'lim_(x→0) (2sin x)/x',
      r'$\sum_{k=1}^\infty {2\sin k}/k$': '∑ₖ₌₁^(∞)(2sin k)/k',
      r'$\lim_{x\to 0} {a\frac{b}{c}}/d$': 'lim_(x→0) (a(b)/(c))/d',
      r'$\lim_{x\to 0} {a+b}/c$': 'lim_(x→0) a+b/c',
    });
  });

  test('aligned 与 cases 单元格以及不配对括号与空参数安全处理', () {
    expect(
      convertLatex(
        r'$\begin{aligned}q&=G/\ker\varphi\\t&=\sin x/\cos x\end{aligned}$',
      ),
      'q=G/(ker φ)\nt=(sin x)/(cos x)',
    );
    expect(
      convertLatex(
        r'$f(x)=\begin{cases}G/\ker\varphi & x>0\\\sin x/\cos x & x\le 0\end{cases}$',
      ),
      'f(x)=⟦ cases: G/(ker φ)  x>0 ; (sin x)/(cos x)  x≤0 ⟧',
    );
    expect(convertLatex(r'$1/\Pr[0, 1)$'), '1/Pr[0,1)');
  });
}
