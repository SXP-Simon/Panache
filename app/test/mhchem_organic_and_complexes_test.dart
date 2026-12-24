import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  final builtins = builtInTexPackages();

  group('mhchem 配合物与反应条件边界', () {
    test('箭头后带空格的方括号配合物不被劫持为反应条件', () {
      expect(
        convertLatex(
          r'$\ce{Cu^2+(aq) + 4NH3(aq) <=> [Cu(NH3)4]^2+(aq)}$',
          packages: builtins,
        ),
        'Cu²⁺(aq)+4NH₃(aq)⇌[Cu(NH₃)₄]²⁺(aq)',
      );
      expect(
        convertLatex(
          r'$\ce{AgCl(s) + 2NH3(aq) <=> [Ag(NH3)2]+(aq) + Cl-(aq)}$',
          packages: builtins,
        ),
        'AgCl(s)+2NH₃(aq)⇌[Ag(NH₃)₂]⁺(aq)+Cl⁻(aq)',
      );
      expect(
        convertLatex(
          r'$\ce{[Fe(H2O)6]^3+(aq) + 6CN-(aq) <=> [Fe(CN)6]^3-(aq) + 6H2O(l)}$',
          packages: builtins,
        ),
        '[Fe(H₂O)₆]³⁺(aq)+6CN⁻(aq)⇌[Fe(CN)₆]³⁻(aq)+6H₂O(l)',
      );
      expect(
        convertLatex(
          r'$\ce{A ->[\Delta] [Cu(NH3)4]^2+}$',
          packages: builtins,
        ),
        'A⟦ arrow: -> ; above=Δ ⟧[Cu(NH₃)₄]²⁺',
      );
    });

    test('紧邻箭头的单/双反应条件照常解析，未闭合条件仍拒绝', () {
      expect(
        convertLatex(
          r'$\ce{HC#CH + 2H2 ->[Ni][\Delta] CH3-CH3}$',
          packages: builtins,
        ),
        'HC≡CH+2H₂⟦ arrow: -> ; above=Ni ; below=Δ ⟧CH₃-CH₃',
      );
      expect(
        convertLatex(
          r'$\ce{CH3-C#C-CH3 + H2 ->[Lindlar] cis-CH3-CH=CH-CH3}$',
          packages: builtins,
        ),
        'CH₃-C≡C-CH₃+H₂⟦ arrow: -> ; above=Lindlar ⟧cis-CH₃-CH=CH-CH₃',
      );
      const unclosed = r'$\ce{A ->[x B}$';
      expect(convertLatex(unclosed, packages: builtins), unclosed);
      const extraCond = r'$\ce{A ->[\Delta][T][Cu] B}$';
      expect(convertLatex(extraCond, packages: builtins), extraCond);
      const spacedCond = r'$\ce{A -> [\Delta]}$';
      expect(convertLatex(spacedCond, packages: builtins), spacedCond);
      const unclosedSecond = r'$\ce{A ->[x][y}$';
      expect(convertLatex(unclosedSecond, packages: builtins), unclosedSecond);
      expect(
        convertLatex(r'$\ce{A ->[a[b]c] B}$', packages: builtins),
        'A⟦ arrow: -> ; above=a[b]c ⟧B',
      );
    });
  });

  group('mhchem 有机键、立体前缀与自由基', () {
    const cases = {
      r'$\ce{CH2=CH2 + Br2 -> CH2Br-CH2Br}$': 'CH₂=CH₂+Br₂→CH₂Br-CH₂Br',
      r'$\ce{CH3-CH=CH2 + HBr -> CH3-CHBr-CH3}$': 'CH₃-CH=CH₂+HBr→CH₃-CHBr-CH₃',
      r'$\ce{(CH3)2C=CH2}$': '(CH₃)₂C=CH₂',
      r'$\ce{CH3-CH(OH)-COOH}$': 'CH₃-CH(OH)-COOH',
      r'$\ce{CH3-CH2-O-}$': 'CH₃-CH₂-O⁻',
      r'$\ce{cis-CH3-CH=CH-CH3}$': 'cis-CH₃-CH=CH-CH₃',
      r'$\ce{trans-CH3-CH=CH-CH3}$': 'trans-CH₃-CH=CH-CH₃',
      r'$\ce{sec-C4H9OH}$': 'sec-C₄H₉OH',
      r'$\ce{tert-C4H9Cl}$': 'tert-C₄H₉Cl',
      r'$\ce{HO^{.}}$': 'HO∙',
      r'$\ce{0.5 CuSO4.5H2O}$': '0.5CuSO₄·5H₂O',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key, packages: builtins), entry.value);
      });
    }

    test('自由基链引发与反应箭头共存且不把 ^. 误拆为水合物点，无扩展包同样生效', () {
      expect(
        convertLatex(r'$\ce{Cl2 ->[h\nu] 2Cl^.}$', packages: builtins),
        'Cl₂⟦ arrow: -> ; above=hν ⟧2Cl∙',
      );
      expect(
        convertLatex(r'$\ce{CH4 + Cl^. -> CH3^. + HCl}$', packages: builtins),
        'CH₄+Cl∙→CH₃∙+HCl',
      );
      expect(
        convertLatex(r'$\ce{cis-CH3-CH=CH-CH3 + Cl^. -> CH3^. + HCl}$'),
        'cis-CH₃-CH=CH-CH₃+Cl∙→CH₃∙+HCl',
      );
    });

    test('拒绝非法有机键、立体前缀、自由基离子与双点语法', () {
      for (final source in [
        r'\ce{A--B}',
        r'\ce{A=-B}',
        r'\ce{A==B}',
        r'\ce{A#}',
        r'\ce{-CH3}',
        r'\ce{(-CH3)}',
        r'\ce{(CH3-)}',
        r'\ce{cis-}',
        r'\ce{cis--CH3}',
        r'\ce{^.}',
        r'\ce{^{.}}',
        r'\ce{O2^.-}',
        r'\ce{O2^{.-}}',
        r'\ce{O2-^.}',
        r'\ce{Cl^..H2O}',
        r'\ce{CuSO4.}',
        r'\ce{H2 + cat -> H2}',
      ]) {
        expect(normalizeCourseLatex(source), source, reason: source);
      }
    });
  });
}
