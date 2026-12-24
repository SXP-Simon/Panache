import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/latex_ast.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/tensor_latex.dart';

void main() {
  const sep = staggeredScriptSeparator;

  group('原生交错张量指标', () {
    test('保留上下标水平槽位顺序且不影响同时上下标与同位素', () {
      expect(convertLatex(r'$R^{\mu}{}_{\nu\rho\sigma}$'), 'R^(μ)${sep}_(νρσ)');
      expect(
        convertLatex(r'$F_{\mu}{}^{\nu} = g^{\nu\alpha} F_{\mu\alpha} = -F^{\nu}{}_{\mu}$'),
        'F_(μ)$sep^(ν)=g^(να)F_(μα)=-F^(ν)${sep}_(μ)',
      );
      expect(convertLatex(r'$\Lambda^a{}_b$'), 'Λ^(a)${sep}_(b)');
      expect(convertLatex(r'$T^{i}{}_{j}{}^{k}{}_{l}$'), 'Tⁱ$sepⱼ$sepᵏ$sepₗ');
      expect(convertLatex(r'${R}{}_{\mu}{}^{\nu}$'), 'R_(μ)$sep^(ν)');
      expect(convertLatex(r'$\left(\Lambda\right)^{\mu}{}_{\nu}$'), '(Λ)^(μ)${sep}_(ν)');
      expect(convertLatex(r'$\hat{T}^{\mu}{}_{\nu}$'), '(T̂)^(μ)${sep}_(ν)');

      // Simultaneous scripts and isotopes keep existing format with no separator.
      expect(convertLatex(r'$R^{\mu}_{\nu}$'), 'R_(ν)^(μ)');
      expect(
        convertLatex(r'${}^{14}_{6}\mathrm{C}$'),
        '⟦ prescript: C ; above=14 ; below=6 ⟧',
      );
      expect(convertLatex(r'$\{\}^{14}_{6}\mathrm{C}$'), '{}₆¹⁴C');
    });

    test('带斜线分式将交错张量整体分组为操作数', () {
      expect(convertLatex(r'$R^{\mu}{}_{\nu}/2$'), '(R^(μ)${sep}_(ν))/2');
      expect(convertLatex(r'$1/R^{\mu}{}_{\nu}$'), '1/(R^(μ)${sep}_(ν))');
      expect(convertLatex(r'$T^{i}{}_{j}/2$'), '(Tⁱ$sepⱼ)/2');
    });
  });

  group('CTAN tensor 宏包（\\tensor 与 \\indices）', () {
    test('支持多槽位交错、连续同向指标合并、星号体与基底包装', () {
      expect(
        convertLatex(r'$\tensor{R}{^\mu_\nu_\rho_\sigma}$'),
        'R^(μ)${sep}_(νρσ)',
      );
      expect(
        convertLatex(r'$\tensor{T}{^\mu_\nu^\rho_\sigma}$'),
        'T^(μ)${sep}_(ν)$sep^(ρ)${sep}_(σ)',
      );
      expect(convertLatex(r'$\tensor*{\Lambda}{^\mu_\nu}$'), 'Λ^(μ)${sep}_(ν)');
      expect(convertLatex(r'$\tensor[]{T}{^a_b}$'), 'T^(a)${sep}_(b)');
      expect(convertLatex(r'$\tensor{\mathrm{Ric}}{^\mu_\nu}$'), 'Ric^(μ)${sep}_(ν)');
      expect(convertLatex(r"$\tensor{T'}{^\mu_\nu}$"), '(T′)^(μ)${sep}_(ν)');
      expect(convertLatex(r'$\tensor{A+B}{^\mu_\nu}$'), '(A+B)^(μ)${sep}_(ν)');
      expect(convertLatex(r'$\tensor{M}{^\mathrm{T}_\nu}$'), 'M^(T)${sep}_(ν)');
      expect(
        convertLatex(r'$T\indices{^\mu_\nu^\rho}$'),
        'T^(μ)${sep}_(ν)$sep^(ρ)',
      );
      expect(convertLatex(r'$\indices*{^a_b}$'), '^(a)${sep}_(b)');
      expect(
        convertLatex(r'黎曼张量 \tensor{R}{^\mu_\nu_\rho_\sigma} 与 T\indices{^\mu_\nu}'),
        '黎曼张量 R^(μ)${sep}_(νρσ) 与 T^(μ)${sep}_(ν)',
      );
      expect(
        convertLatex(r'裸混合 T^\alpha\indices{_\beta} 与 T^i\indices{_j}'),
        '裸混合 T^(α)${sep}_(β) 与 Tⁱ$sepⱼ',
      );
      expect(
        prepareFormulaForPreview(r'\tensor{R}{^\mu_\nu_\rho_\sigma}'),
        r'{R}^{\mu}{}_{{\nu}{\rho}{\sigma}}',
      );
      expect(
        convertLatex(
          r'裸斜线 T^\alpha\indices{_\beta}/2 与 1/T^\alpha\indices{_\beta}',
        ),
        '裸斜线 (T^(α)${sep}_(β))/2 与 1/(T^(α)${sep}_(β))',
      );
      expect(
        convertLatex(
          r'$$\begin{aligned} R^{\mu}{}_{\nu} &= 0 \\ \tensor{T}{^\alpha_\beta} &= F_{\beta}{}^{\alpha} \end{aligned}$$',
        ),
        'R^(μ)${sep}_(ν)=0\nT^(α)${sep}_(β)=F_(β)$sep^(α)',
      );
      expect(
        convertLatex(
          r'$$\begin{cases} R^{\mu}{}_{\nu} & \mu \ne \nu \\ 0 & \text{else} \end{cases}$$',
        ),
        '⟦ cases: R^(μ)${sep}_(ν)  μ≠ν ; 0  else ⟧',
      );
      final longDoc =
          '${'甲' * 16500}\n记作 \\tensor{R}{^\\mu_\\alpha_\\nu_\\beta} 与 \\tensor*{S}{^a_b^c_d}。';
      final longPrepared = prepareHandwritingText(
        longDoc,
        packages: builtInTexPackages(),
      );
      expect(longPrepared, contains('R^(μ)${sep}_(ανβ)'));
      expect(longPrepared, contains('S^(a)${sep}_(b)$sep^(c)${sep}_(d)'));
    });

    test('与 panache.quantum-dirac 的三参 \\tensor 宏兼容互不干扰', () {
      final all = builtInTexPackages();
      final quantum = all
          .where((p) => p.id == 'panache.quantum-dirac')
          .toList();
      expect(
        convertLatex(r'$\tensor{T}{\mu}{\nu}$', packages: quantum),
        'T_(ν)^(μ)',
      );
      expect(
        convertLatex(r'$\tensor{R}{^\mu_\alpha_\nu_\beta}$', packages: all),
        'R^(μ)${sep}_(ανβ)',
      );
      expect(
        convertLatex(
          r'$$\tensor*{\Lambda}{^\mu_\nu} \tensor*{\Lambda}{_\mu^\rho} = \delta^{\rho}{}_{\nu}$$',
          packages: all,
        ),
        'Λ^(μ)${sep}_(ν)Λ_(μ)$sep^(ρ)=δ^(ρ)${sep}_(ν)',
      );
      expect(
        convertLatex(r'$\tensor[]{T}{^a_b}$', packages: all),
        'T^(a)${sep}_(b)',
      );
      expect(
        convertLatex(r'$\tensor{\vect{T}}{^\mu_\nu}$', packages: all),
        '(T⃗)^(μ)${sep}_(ν)',
      );
      expect(
        prepareFormulaForPreview(
          r'\tensor{R}{^\mu_\alpha_\nu_\beta}',
          packages: all,
        ),
        r'{R}^{\mu}{}_{{\alpha}{\nu}{\beta}}',
      );
      expect(
        prepareFormulaForPreview(r'\tensor{T}{\mu}{\nu}', packages: all),
        r'T^{\mu}_{\nu}',
      );
      final mixedDoc =
          '记作 \\tensor{R}{^\\mu_\\alpha_\\nu_\\beta} 与 \\tensor*{S}{^{ab}_{cd}^{ef}_{gh}}，'
          '且 R^{\\mu}{}_{\\nu} + S^{\\alpha}{}_{\\beta}，以及 \$\\tensor{T}{\\mu}{\\nu}\$。';
      final prepared = prepareHandwritingText(mixedDoc, packages: all);
      expect(
        prepared,
        '记作 R^(μ)${sep}_(ανβ) 与 S^(ab)${sep}_(cd)$sep^(ef)${sep}_(gh)，'
        '且 R^(μ)${sep}_(ν) + S^(α)${sep}_(β)，以及 T_(ν)^(μ)。',
      );
      const staggeredDoc =
          '记作 \\tensor{R}{^\\mu_\\alpha_\\nu_\\beta} 与 \\tensor*{S}{^{ab}_{cd}^{ef}_{gh}}，'
          '且 R^{\\mu}{}_{\\nu} + S^{\\alpha}{}_{\\beta}。';
      final staggeredPrepared = prepareHandwritingText(
        staggeredDoc,
        packages: all,
      );
      expect(
        prepareHandwritingText(staggeredPrepared, packages: all),
        staggeredPrepared,
      );
    });
  });

  group('字面量保护、回退与两遍幂等', () {
    test('保护 verb、text、代码块与 preparedCode 帧', () {
      const verb = r'$\verb|\tensor{R}{^\mu_\nu}|$';
      expect(convertLatex(verb), r'\tensor{R}{^\mu_\nu}');
      expect(normalizeTensorLatex(verb), verb);
      const textBox = r'$\text{\tensor{R}{^\mu_\nu}}$';
      expect(convertLatex(textBox), contains(r'\tensor'));
      const inline = r'`\tensor{R}{^\mu_\nu}` 与 `\indices{^a_b}`';
      expect(
        prepareHandwritingText(inline),
        '${encodePreparedCode(r'\tensor{R}{^\mu_\nu}')} 与 ${encodePreparedCode(r'\indices{^a_b}')}',
      );
      final encoded = encodePreparedCode(r'\tensor{T}{^a_b}');
      expect(prepareHandwritingText(encoded), encoded);
    });

    test('不支持的前置指标、空参数、非法 token 与未闭合花括号保留源码', () {
      for (final source in [
        r'$\tensor[^a_b]{T}{^c_d}$',
        r'$\tensor{T}{}$',
        r'$\tensor{T}{^{}}$',
        r'$\tensor{T}{abc}$',
        r'$\tensor{T}{^\mu_\nu$',
        r'$\indices{}$',
        r'$\indices{^{\verb|a|}}$',
        r'$\tensor{T}{\mu}{\nu}$',
      ]) {
        expect(convertLatex(source), source, reason: source);
      }
    });

    test('含多组交错张量指标与斜体标记的两遍整理保持幂等', () {
      const doc = '设 *电磁场* 张量 \$F_{\\mu}{}^{\\nu} = g^{\\nu\\alpha} F_{\\mu\\alpha} = -F^{\\nu}{}_{\\mu}\$，'
          '黎曼曲率 \\tensor{R}{^\\mu_\\nu_\\rho_\\sigma} 与 T\\indices{^\\mu_\\nu^\\rho}。';
      final once = prepareHandwritingText(doc);
      expect(once, contains(sep));
      expect(once, contains('_(νρσ)'));
      expect(prepareHandwritingText(once), once);
    });
  });
}
