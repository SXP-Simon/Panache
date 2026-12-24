import 'package:flutter_math_fork/flutter_math.dart' show Math;
import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/tex_packages/tex_package_engine.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  final packages = builtInTexPackages();

  void expectValidFormula(
    String body,
    String expectedHandwriting, {
    String? reason,
  }) {
    final raw = '\$$body\$';
    final report = convertLatexDetailed(raw, packages: packages);
    expect(
      report.diagnostics,
      isEmpty,
      reason: '${reason ?? body}: ${report.diagnostics.map((d) => '${d.code}:${d.command}:${d.message}').toList()}',
    );
    expect(report.formulasFallback, 0, reason: reason ?? body);
    expect(report.formulasConverted, 1, reason: reason ?? body);
    expect(report.output, expectedHandwriting, reason: reason ?? body);
    expect(
      prepareHandwritingText(raw, packages: packages),
      expectedHandwriting,
      reason: reason ?? body,
    );

    final preview = prepareFormulaForPreview(body, packages: packages);
    expect(
      Math.tex(preview).parseError,
      isNull,
      reason: 'Math.tex failed for preview: $preview (from $body)',
    );
    TexParser(
      preview,
      const TexParserSettings(throwOnError: true, strict: Strict.ignore),
    ).parse();
  }

  void expectFallback(String body, {String? reason}) {
    final raw = '\$$body\$';
    final report = convertLatexDetailed(raw, packages: packages);
    expect(report.formulasFallback, 1, reason: reason ?? body);
    expect(report.output, raw, reason: reason ?? body);
  }

  group('内置算子与分布宏的无花括号写法', () {
    test('覆盖全部 27 个内置算子、分布、微分与复杂度宏', () {
      final cases = <(String, String)>[
        // Probability & Statistics (10)
        (r'\expect[X \mid Y]', '𝔼[X|Y]'),
        (r'\expect_{P}[X]', '𝔼_(P)[X]'),
        (r'\expect(X)', '𝔼(X)'),
        (r'\expect X', '𝔼X'),
        (r'\Var(X + Y) = \Var(X) + \Var(Y) + 2\Cov(X, Y)', 'Var(X+Y)=Var(X)+Var(Y)+2Cov(X,Y)'),
        (r'\Var[X]', 'Var[X]'),
        (r'\Var_\theta(X)', 'Var_(θ)(X)'),
        (r'\Var X', 'Var X'),
        (r'\Cov[X, Y]', 'Cov[X,Y]'),
        (r'\Prob(A \mid B) = \frac{\Prob(A \cap B)}{\Prob(B)}', 'ℙ(A|B)=(ℙ(A∩B))/(ℙ(B))'),
        (r'\Prob[X \ge t]', 'ℙ[X≥t]'),
        (r'\Prob\{X = 0\}', 'ℙ{X=0}'),
        (r'\Normal(\mu, \sigma^2)', '𝒩(μ,σ²)'),
        (r'\Uniform[a, b]', 'U[a,b]'),
        (r'\Uniform(0, 1)', 'U(0,1)'),
        (r'\Binom(n, p)', 'B(n,p)'),
        (r'\Pois(\lambda)', 'Pois(λ)'),
        (r'\Exp(\lambda)', 'Exp(λ)'),
        (r'\Bern(p)', 'Bern(p)'),
        // Linear Algebra (7)
        (r'\tr(AB) = \tr(BA)', 'tr(AB)=tr(BA)'),
        (r'\tr^2(A)', 'tr²(A)'),
        (r'\tr A', 'tr A'),
        (r'\tr[A]', 'tr[A]'),
        (r'\rank(A) = r', 'rank(A)=r'),
        (r'\rank A', 'rank A'),
        (r'\diag(\lambda_1, \dots, \lambda_n)', 'diag(λ₁,...,λₙ)'),
        (r'\diag[a, b]', 'diag[a,b]'),
        (r'\spanop(v_1, v_2)', 'span(v₁,v₂)'),
        (r'\spanop\{v_1, v_2\}', 'span{v₁,v₂}'),
        (r'\kerop A', 'ker A'),
        (r'\kerop(A)', 'ker(A)'),
        (r'\imop(A)', 'Im(A)'),
        (r'\imop A', 'Im A'),
        (r'\proj_U(v)', 'proj_(U)(v)'),
        (r'\proj_U v', 'proj_(U) v'),
        (r'\proj_U{v}', 'proj_(U) v'),
        // Calculus & Complex Analysis (2)
        (r'\int_0^\infty e^{-x} \dd x', '∫₀^(∞)e⁻ˣdx'),
        (r'\int \dd^3 r\,\rho(r)', '∫d³r ρ(r)'),
        (r'\dd[3]{r}', 'd³r'),
        (r'\dd[1]{x}', 'dx'),
        (r'\dd\theta', 'dθ'),
        (r'\dd(x^2)', 'd(x²)'),
        (r'\Res_{z=0} \frac{\sin z}{z^2}', 'Res_(z=0) (sin z)/(z²)'),
        (r'\Res(f, z_0)', 'Res(f,z₀)'),
        (r'\Res_{z=0}{\frac{1}{z}}', 'Res_(z=0) (1)/(z)'),
        // Logic, Algorithms & Signals (8)
        (r'\powerset(A)', '𝒫(A)'),
        (r'\bigO(n \log n)', '𝒪(nlog n)'),
        (r'\bigOmega(n^2)', 'Ω(n²)'),
        (r'\bigTheta(V + E)', 'Θ(V+E)'),
        (r'\sinc(\pi f T)', 'sinc(πfT)'),
        (r'\sinc^2(\pi f T)', 'sinc²(πfT)'),
        (r'\sinc x', 'sinc x'),
        (r'\rect(t / T)', 'rect(t/T)'),
        (r'\stepfn(t - t_0)', 'u(t-t₀)'),
        (r'\impfn(t - \tau)', 'δ(t-τ)'),
      ];
      for (final (body, expected) in cases) {
        expectValidFormula(body, expected);
      }
    });

    test('支持嵌套宏、伸缩定界符与混合裸公式', () {
      expectValidFormula(
        r'\Var(\expect[X \mid Y] + \tr(A) Z)',
        'Var(𝔼[X|Y]+tr(A)Z)',
      );
      expectValidFormula(
        r'\bigO(n \floor{\log n})',
        '𝒪(n⌊log n⌋)',
      );
      expectValidFormula(
        r'\Prob(X \in \set{1, 2})',
        'ℙ(X∈{1,2})',
      );
      expectValidFormula(
        r'\Prob\left(A \leftrightarrow B\right)',
        'ℙ(A↔B)',
      );
      expectValidFormula(
        r'\Var(\left\|{X}\right\|)',
        'Var(||X||)',
      );
      expectValidFormula(
        r'\Var(\left\|(X)\right\|)',
        'Var(||(X)||)',
      );
      expectValidFormula(
        r'\expect[\left\|\right\|]',
        '𝔼[||||]',
      );
      expectValidFormula(
        r'\Prob\lbrace X = 0 \rbrace',
        'ℙ{X=0}',
      );
      expectValidFormula(
        r'\Prob\left\lbrace X = 0 \right\rbrace',
        'ℙ{X=0}',
      );
      expectValidFormula(
        r'\Var\left(X + Y\right)',
        'Var(X+Y)',
      );
      expectValidFormula(
        r'\Cov\left(X, Y\right)',
        'Cov(X,Y)',
      );
      expectValidFormula(
        r'\tr^2\left(A\right)',
        'tr²(A)',
      );
      for (final sized in [
        r'\Var\bigl(X + Y\bigr)',
        r'\Var\Bigl(X + Y\Bigr)',
        r'\Var\biggl(X + Y\biggr)',
        r'\Var\Biggl(X + Y\Biggr)',
      ]) {
        final preview = prepareFormulaForPreview(sized, packages: packages);
        expect(preview, startsWith(r'\mathrm{Var}'), reason: sized);
        expect(Math.tex(preview).parseError, isNull, reason: sized);
      }
      final nestedLbracePreview = prepareFormulaForPreview(
        r'\Prob\bigl\lbrace \lbrace x, y \rbrace \bigr\rbrace',
        packages: packages,
      );
      expect(
        nestedLbracePreview,
        r'\mathbb{P}\bigl\lbrace \lbrace x, y \rbrace \bigr\rbrace',
      );
      expect(Math.tex(nestedLbracePreview).parseError, isNull);
      expectValidFormula(r'\dd[3] r', 'd³r');
      expectValidFormula(r'\dd^3{r}', 'd³r');
      expectValidFormula(r'\dd[3]\frac{1}{x}', 'd³(1)/(x)');
      expectValidFormula(r'\dd\frac{1}{x}', 'd(1)/(x)');
      expectValidFormula(r'\dd\vec{r}', 'dr⃗');
      expectValidFormula(r'\kerop\limits_A(v)', '⟦ stack: ker ; below=A ⟧(v)');
      expect(
        prepareFormulaForPreview(r'\Var X', packages: packages),
        r'\operatorname{Var}X',
      );

      final bareCases = <(String, String)>[
        (r'计算 \Var(X + Y) 完成', '计算 Var(X+Y) 完成'),
        (r'协方差 \Cov(X, Y) 为零', '协方差 Cov(X,Y) 为零'),
        (r'复杂度 \bigO(n \log n)，', '复杂度 𝒪(nlog n)，'),
        (r'概率 \Prob_{\theta}(A \mid B)。', '概率 ℙ_(θ)(A|B)。'),
        (r'留数 \Res_{z=0} \frac{\sin z}{z^2} = 1', '留数 Res_(z=0) (sin z)/(z²) = 1'),
        (r'积分 \int_0^1 x \dd x', '积分 ∫₀¹ x dx'),
        (r'计算 \Var foo 结束', r'计算 \Var foo 结束'),
        (r'未闭合 \Var\left(X 结束', r'未闭合 \Var\left(X 结束'),
      ];
      for (final (input, expected) in bareCases) {
        expect(
          prepareHandwritingText(input, packages: packages),
          expected,
          reason: input,
        );
      }
      // Verify scanMathSegments / bareCommandEnd parity on \Var foo and unclosed \Var\left(X.
      final compiled = CompiledTexPackages.compile(packages);
      expect(compiled.bareCommandEnd(r'\Var foo', 0), 0);
      expect(compiled.bareCommandEnd(r'\Var\left(X', 0), 4);
    });

    test('非法、未闭合或用户覆写规则继续严格回退', () {
      final invalidCases = <String>[
        r'\Var{X',
        r'\Var(X',
        r'\expect[X',
        r'\Prob\{A',
        r'\Prob\lbrace A',
        r'\Var\left(X',
        r'\expect\left[X',
        r'\tr\bigl(A',
        r'\dd[3]\left(x',
        r'\Cov{X}(Y)',
        r'\Var()',
        r'\expect[]',
        r'\Normal(0)',
        r'\Normal(0, )',
        r'\Normal(, 1)',
        r'\Normal(,)',
        r'\Normal(\lbrace 0, 1 \rbrace)',
        r'\Uniform(0)',
        r'\Binom(n)',
        r'\Res(f)',
        r'\proj(v)',
        r'\dd[]{x}',
        r'\dd[0]{x}',
        r'\dd[3',
        r'\dd^3{r',
        r'\Var',
        r'\Var\limits_\theta(X)',
        r'\Cov + 1',
        r'\left(\tr \right)',
        r'\Var_{a}_{b}(X)',
        r'\Var^{}(X)',
        r'\dd\frac{1}',
        '\\Var(${'x+' * 2100}y)',
      ];
      for (final body in invalidCases) {
        expectFallback(body);
        expect(
          prepareFormulaForPreview(body, packages: packages),
          body,
          reason: 'preview should stay untouched for invalid $body',
        );
      }

      // User-overridden macro template, args count, or optional arg keeps strict braced requirement.
      final custom = TexPackage(
        id: 'user.override-expect',
        name: 'Override Expect',
        macros: const [
          TexMacroRule(command: r'\expect', args: 1, template: r'E(#1)'),
          TexMacroRule(command: r'\Var', args: 2, template: r'\mathrm{Var}\left(#1\right)'),
          TexMacroRule(command: r'\tr', args: 2, optionalArgDefault: '', template: r'\mathrm{tr}\left(#2\right)'),
        ],
      );
      expect(convertLatex(r'$\expect{X}$', packages: [...packages, custom]), 'E(X)');
      expect(
        convertLatexDetailed(r'$\expect[X]$', packages: [...packages, custom]).formulasFallback,
        1,
      );
      expect(
        convertLatexDetailed(r'$\Var(X)$', packages: [...packages, custom]).formulasFallback,
        1,
      );
      expect(
        convertLatexDetailed(r'$\tr(A)$', packages: [...packages, custom]).formulasFallback,
        1,
      );
    });
  });
}
