import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  final packages = builtInTexPackages();

  group('extensible arrows and long equals via built-in mhchem-arrows package', () {
    test('math mode converts all 5 new extensible arrows with optional below args', () {
      const cases = {
        r'$a \xlongequal{\text{def}} b$': 'a⟦ arrow: == ; above=def ⟧b',
        r'$a \xlongequal[1]{2} b$': 'a⟦ arrow: == ; above=2 ; below=1 ⟧b',
        r'$a \xlongequal[cond]{} b$': 'a⟦ arrow: == ; below=cond ⟧b',
        r'$x \xmapsto{\varphi} y$': 'x⟦ arrow: |-> ; above=φ ⟧y',
        r'$x \xmapsto[g]{f} y$': 'x⟦ arrow: |-> ; above=f ; below=g ⟧y',
        r'$A \xhookrightarrow{\iota} B$': 'A⟦ arrow: hook-> ; above=ι ⟧B',
        r'$B \xhookleftarrow[\text{sub}]{\pi} A$': 'B⟦ arrow: <-hook ; above=π ; below=sub ⟧A',
        r'$A \xleftrightharpoons[k_{-1}]{k_1} B$': 'A⟦ arrow: rev<=> ; above=k₁ ; below=k₋₁ ⟧B',
        r'$\lim_{x\to 0}\frac{\sin x - x}{x^3} \xlongequal{\text{洛必达}} -\frac{1}{6}$':
            'lim_(x→0) (sin x-x)/(x³)⟦ arrow: == ; above=洛必达 ⟧-⅙',
        r'$x \longmapsto y$': 'x↦y',
      };
      cases.forEach((input, expected) {
        expect(convertLatex(input, packages: packages), expected, reason: input);
      });
    });

    test('bare text consumes optional and required arguments', () {
      expect(
        convertLatex(r'映射 \xmapsto[x]{f} 完成', packages: packages),
        '映射 ⟦ arrow: |-> ; above=f ; below=x ⟧ 完成',
      );
      expect(
        convertLatex(r'嵌入 \xhookrightarrow{\iota} 与 \xhookleftarrow[r]{l}', packages: packages),
        '嵌入 ⟦ arrow: hook-> ; above=ι ⟧ 与 ⟦ arrow: <-hook ; above=l ; below=r ⟧',
      );
      expect(
        convertLatex(r'可逆 \xleftrightharpoons[k_{-1}]{k_1} 平衡', packages: packages),
        '可逆 ⟦ arrow: rev<=> ; above=k₁ ; below=k₋₁ ⟧ 平衡',
      );
      expect(
        convertLatex(r'恒等 \xlongequal{\frac{1}{2}} 成立', packages: packages),
        '恒等 ⟦ arrow: == ; above=½ ⟧ 成立',
      );
    });

    test('preview templates and dynamic cearrow parse cleanly with flutter_math_fork', () {
      const formulas = [
        r'\xlongequal{\text{def}}',
        r'\xlongequal[]{a}',
        r'\xlongequal[cond]{}',
        r'\xlongequal[1]{2}',
        r'\xmapsto[]{a}',
        r'\xmapsto[g]{f}',
        r'\xhookrightarrow[]{a}',
        r'\xhookrightarrow[\text{sub}]{\iota}',
        r'\xhookleftarrow[]{a}',
        r'\xhookleftarrow[r]{l}',
        r'\xleftrightharpoons[]{a}',
        r'\xleftrightharpoons[k_{-1}]{k_1}',
      ];
      for (final formula in formulas) {
        final preview = prepareFormulaForPreview(formula, packages: packages);
        expect(
          () => TexParser(
            preview,
            const TexParserSettings(displayMode: true, throwOnError: true),
          ).parse(),
          returnsNormally,
          reason: '$formula -> $preview',
        );
      }
      for (final kind in ['rev<=>', '|->', 'hook->', '<-hook', '==']) {
        final source = '\\cearrow{$kind}{T}{p}';
        expect(
          convertLatex('\$$source\$', packages: packages),
          '⟦ arrow: $kind ; above=T ; below=p ⟧',
        );
        final preview = prepareFormulaForPreview(source, packages: packages);
        expect(
          () => TexParser(
            preview,
            const TexParserSettings(displayMode: true, throwOnError: true),
          ).parse(),
          returnsNormally,
          reason: '$source -> $preview',
        );
      }
    });

    test('package-free mode retains legacy StretchyOpNode fallback', () {
      expect(convertLatex(r'$x[n]\xleftrightarrow{\mathcal{Z}}X(z)$'), 'x[n]↔^(𝒵)X(z)');
    });
  });
}
