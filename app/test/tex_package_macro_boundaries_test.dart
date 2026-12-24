import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  final builtins = builtInTexPackages();

  group('TeX 扩展包宏控制字边界防粘连', () {
    test('Gram-Schmidt 中 \\inner 紧邻基向量字母不再拼出非法控制字', () {
      const projection = r'\inner{u_2}{e_1}e_1';
      expect(
        prepareFormulaForPreview(projection, packages: builtins),
        r'\left\langle u_2, e_1 \right\rangle e_1',
      );
      expect(
        () => TexParser(
          prepareFormulaForPreview(projection, packages: builtins),
          const TexParserSettings(throwOnError: true, strict: Strict.ignore),
        ).parse(),
        returnsNormally,
      );
      expect(
        convertLatex('\$$projection\$', packages: builtins),
        '⟨u₂,e₁⟩e₁',
      );
      expect(
        convertLatex(
          r'$v_3 = u_3 - \inner{u_3}{e_1}e_1 - \inner{u_3}{e_2}e_2$',
          packages: builtins,
        ),
        'v₃=u₃-⟨u₃,e₁⟩e₁-⟨u₃,e₂⟩e₂',
      );
    });

    test('紧邻上标/下标/标点不插入多余空格', () {
      expect(
        convertLatex(r'$\inner{u}{v}^2$', packages: builtins),
        '⟨u,v⟩²',
      );
      expect(
        convertLatex(r'$\inner{u}{v}_1$', packages: builtins),
        '⟨u,v⟩₁',
      );
      expect(
        prepareFormulaForPreview(r'\inner{u}{v}^2', packages: builtins),
        r'\left\langle u, v \right\rangle^2',
      );
    });

    test('参数代入以控制字结尾紧邻字母时自动分隔，转义反斜线 \\\\abc 不误加空格', () {
      const custom = TexPackage(
        id: 'user.boundary',
        name: 'Boundary',
        macros: [
          TexMacroRule(command: r'\mulx', args: 1, template: r'#1x'),
          TexMacroRule(command: r'\lit', args: 0, template: r'\\abc'),
          TexMacroRule(command: r'\wraplit', args: 1, template: r'\\abc'),
        ],
      );
      expect(
        prepareFormulaForPreview(r'\mulx{\alpha}', packages: [custom]),
        r'\alpha x',
      );
      expect(convertLatex(r'$\mulx{\alpha}$', packages: [custom]), 'αx');
      expect(
        prepareFormulaForPreview(r'\lit x', packages: [custom]),
        r'\\abc x',
      );
      expect(
        prepareFormulaForPreview(r'\mulx{\lit}', packages: [custom]),
        r'\\abc x',
      );
      expect(
        prepareFormulaForPreview(r'\mulx{\\abc}', packages: [custom]),
        r'\\abcx',
      );
      expect(
        prepareFormulaForPreview(r'\wraplit{1}x', packages: [custom]),
        r'\\abcx',
      );
      expect(
        prepareFormulaForPreview(r'\lit{}x', packages: [custom]),
        r'\\abc{}x',
      );
      const advanced = TexPackage(
        id: 'user.boundary2',
        name: 'Boundary2',
        macros: [
          TexMacroRule(command: r'\pair', args: 2, template: r'\alpha#1#2'),
          TexMacroRule(command: r'\odd', args: 1, template: r'\\\alpha'),
          TexMacroRule(command: r'\even', args: 1, template: r'\\\\alpha'),
          TexMacroRule(command: r'\myln', args: 0, template: r'\ln'),
        ],
      );
      expect(
        prepareFormulaForPreview(r'\pair{}{x}', packages: [advanced]),
        r'\alpha x',
      );
      expect(
        prepareFormulaForPreview(r'\odd{1}x', packages: [advanced]),
        r'\\\alpha x',
      );
      expect(
        prepareFormulaForPreview(r'\even{1}x', packages: [advanced]),
        r'\\\\alphax',
      );
      expect(
        prepareFormulaForPreview(r'\myln\Keq', packages: [...builtins, advanced]),
        r'\ln K_{\mathrm{eq}}',
      );
    });
  });

  group('panache.thermochem 标准态熵变与内能变化', () {
    test('支持 \\stdS 与 \\stdU 且与 \\stdG/\\stdH/\\Keq 协同工作', () {
      expect(
        convertLatex(r'$\stdG = \stdH - T\stdS$', packages: builtins),
        'ΔG°=ΔH°-TΔS°',
      );
      expect(
        convertLatex(r'$\stdU = \stdH - \Delta(pV)$', packages: builtins),
        'ΔU°=ΔH°-Δ(pV)',
      );
      expect(
        prepareFormulaForPreview(r'\stdG = -RT\ln\Keq', packages: builtins),
        r'\Delta G^{\circ} = -RT\ln K_{\mathrm{eq}}',
      );
      expect(
        convertLatex(r'$\stdG = -RT\ln\Keq$', packages: builtins),
        'ΔG°=-RTln K_(eq)',
      );
      expect(
        convertLatex(r'$\boxed{\inner{u_2}{e_1}e_1}$', packages: builtins),
        '⟦ box: ⟨u₂,e₁⟩e₁ ⟧',
      );
      for (final cmd in [r'\stdS', r'\stdU']) {
        final preview = prepareFormulaForPreview(cmd, packages: builtins);
        expect(
          () => TexParser(
            preview,
            const TexParserSettings(throwOnError: true, strict: Strict.ignore),
          ).parse(),
          returnsNormally,
          reason: cmd,
        );
      }
    });
  });
}
