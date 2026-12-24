import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  final builtins = builtInTexPackages();

  group('mhchem 电化学电池图示与共相分隔符', () {
    test('丹尼尔电池、氢电极与参比电极完整转写且二次整理幂等', () {
      const cases = {
        r'$\ce{Zn(s) | Zn^2+(aq, 0.10 M) || Cu^2+(aq, 1.0 M) | Cu(s)}$':
            'Zn(s) | Zn²⁺(aq, 0.10 M) || Cu²⁺(aq, 1.0 M) | Cu(s)',
        r'$\ce{Pt(s) | H2(g, 100 kPa) | H+(aq, 1.0 mol*L^-1) || Fe^3+(aq), Fe^2+(aq) | Pt(s)}$':
            'Pt(s) | H₂(g, 100 kPa) | H⁺(aq, 1.0 mol·L⁻¹) || Fe³⁺(aq), Fe²⁺(aq) | Pt(s)',
        r'$\ce{Ag(s) | AgCl(s) | Cl-(aq, 0.10 mol/L) || KCl(sat.) | Hg2^{I}Cl2(s) | Hg(l)}$':
            'Ag(s) | AgCl(s) | Cl⁻(aq, 0.10 mol/L) || KCl(sat.) | Hg₂^(I)Cl₂(s) | Hg(l)',
        r'$\ce{Zn(s)|Cu(s)}$': 'Zn(s) | Cu(s)',
        r'$\ce{0.5 H2O(l)}$': '0.5H₂O(l)',
        r'$\ce{1/2 O2(g)}$': '½ O₂(g)',
        r'$\ce{NH4+(aq, 0.1 M)}$': 'NH₄⁺(aq, 0.1 M)',
        r'原电池图示：\ce{Zn(s) | Zn^2+(aq) || Cu^2+(aq) | Cu(s)}。':
            '原电池图示：Zn(s) | Zn²⁺(aq) || Cu²⁺(aq) | Cu(s)。',
        r'$\ce{A ->[a,b] B}$': 'A⟦ arrow: -> ; above=a,b ⟧B',
        r'$\ce{A ->[x|y] B}$': 'A⟦ arrow: -> ; above=x|y ⟧B',
        r'$\ce{H2 ->[a+b] H2}$': 'H₂⟦ arrow: -> ; above=a+b ⟧H₂',
        r'$\ce{A ->[\Delta] [Cu(NH3)4]^2+}$':
            'A⟦ arrow: -> ; above=Δ ⟧[Cu(NH₃)₄]²⁺',
      };
      for (final entry in cases.entries) {
        final output = convertLatex(entry.key, packages: builtins);
        expect(output, entry.value, reason: entry.key);
        expect(
          convertLatex(output, packages: builtins),
          entry.value,
          reason: 'idempotency: ${entry.key}',
        );
      }
      expect(
        prepareFormulaForPreview(
          r'\ce{Zn(s) | Zn^2+(aq, 0.10 M) || Fe^3+(aq), Fe^2+(aq) | Pt(s)}',
          packages: builtins,
        ),
        r'\mathrm{Zn}\mathrm{(s)} \,|\, \mathrm{Zn^{2+}}\mathrm{(aq,\ 0.10\ M)} \,\Vert\, \mathrm{Fe^{3+}}\mathrm{(aq)} ,\  \mathrm{Fe^{2+}}\mathrm{(aq)} \,|\, \mathrm{Pt}\mathrm{(s)}',
      );
      expect(
        normalizeCourseLatex(r'\\ce{Zn(s) | Cu(s)}'),
        r'\\ce{Zn(s) | Cu(s)}',
      );
      expect(
        normalizeCourseLatex(r'\text{\ce{Zn(s) | Cu(s)}}'),
        r'\text{\ce{Zn(s) | Cu(s)}}',
      );
    });
  });

  group('mhchem 罗马数字氧化态与混合价态', () {
    test('支持常见元素罗马数字与零价氧化态，并兼容络合物电荷与条件箭头', () {
      const cases = {
        r'$\ce{Fe^{II}Fe^{III}2O4}$': 'Fe^(II)Fe₂^(III)O₄',
        r'$\ce{Cu^{I}2O}$': 'Cu₂^(I)O',
        r'$\ce{O2^{-I}}$': 'O₂^(-I)',
        r'$\ce{Ni^{0}(CO)4}$': 'Ni⁰(CO)₄',
        r'$\ce{Fe^{II}(OH)2}$': 'Fe^(II)(OH)₂',
        r'$\ce{Cu^{II}SO4.5H2O}$': 'Cu^(II)SO₄·5H₂O',
        r'$\ce{[Fe^{II}(CN)6]^4-}$': '[Fe^(II)(CN)₆]⁴⁻',
        r'$\ce{Mn^{+VII}O4- + 5Fe^{+II} + 8H+ -> Mn^{+II} + 5Fe^{+III} + 4H2O}$':
            'Mn^(+VII)O₄⁻+5Fe^(+II)+8H⁺→Mn^(+II)+5Fe^(+III)+4H₂O',
        r'$\ce{4Fe^{II}SO4(aq) + O2(g) + 2H2SO4(dil.) ->[\Delta] 2Fe^{III}2(SO4)3(aq) + 2H2O(l)}$':
            '4Fe^(II)SO₄(aq)+O₂(g)+2H₂SO₄(dil.)⟦ arrow: -> ; above=Δ ⟧2Fe₂^(III)(SO₄)₃(aq)+2H₂O(l)',
      };
      for (final entry in cases.entries) {
        expect(
          convertLatex(entry.key, packages: builtins),
          entry.value,
          reason: entry.key,
        );
      }
      expect(
        prepareFormulaForPreview(r'\ce{Fe^{II}Fe^{III}2O4}', packages: builtins),
        r'\mathrm{Fe^{II}Fe^{III}_{2}O_{4}}',
      );
    });
  });

  group('mhchem 扩展相态与带参数相态', () {
    test('支持标准热力学相态、同素异形体与温度浓度参数', () {
      const tags = [
        'cr',
        'cd',
        'fl',
        'lc',
        'vit',
        'am',
        'sln',
        'ads',
        'mon',
        'pol',
        'sat',
        'sat.',
        'conc',
        'conc.',
        'dil',
        'dil.',
        'graphite',
        'diamond',
        'white',
        'red',
        'rhombic',
        'monoclinic',
      ];
      for (final tag in tags) {
        expect(
          convertLatex('\$\\ce{X($tag)}\$', packages: builtins),
          'X($tag)',
          reason: tag,
        );
      }
      const paramCases = {
        r'$\ce{H+(aq, pH = 2.0)}$': 'H⁺(aq, pH = 2.0)',
        r'$\ce{H2(g, 100 kPa, 298.15 K)}$': 'H₂(g, 100 kPa, 298.15 K)',
        r'$\ce{O2(g, 25^\circ C)}$': 'O₂(g, 25°C)',
        r'$\ce{O2(g, 25^{\circ} C)}$': 'O₂(g, 25°C)',
        r'$\ce{O2(g, 25 ^\circ C)}$': 'O₂(g, 25 °C)',
        r'$\ce{O2(g, 25 ^{\circ} C)}$': 'O₂(g, 25 °C)',
        r'$\ce{Cu^2+(aq, 1.0\times 10^{-3} mol\cdot L^{-1})}$':
            'Cu²⁺(aq, 1.0×10⁻³ mol·L⁻¹)',
        r'$\ce{C(graphite) + O2(g) -> CO2(g)}$': 'C(graphite)+O₂(g)→CO₂(g)',
      };
      for (final entry in paramCases.entries) {
        expect(
          convertLatex(entry.key, packages: builtins),
          entry.value,
          reason: entry.key,
        );
      }
      expect(
        prepareFormulaForPreview(
          r'\ce{Cu^2+(aq, 1.0\times 10^{-3} mol\cdot L^{-1})}',
          packages: builtins,
        ),
        r'\mathrm{Cu^{2+}}\mathrm{(aq,\ 1.0\times 10^{-3}\ mol\cdot L^{-1})}',
      );
      expect(
        prepareFormulaForPreview(r'\ce{O2(g, 25^{\circ} C)}', packages: builtins),
        r'\mathrm{O_{2}}\mathrm{(g,\ 25^{\circ}C)}',
      );
    });
  });

  group('mhchem 保守回退与边界拒绝', () {
    test('非法氧化态、边界竖线、液接冒号与不安全相态参数保持原文', () {
      const rejected = [
        r'\ce{Fe^II}',
        r'\ce{Fe^{IIII}}',
        r'\ce{Fe^{X}}',
        r'\ce{Fe^{+0}}',
        r'\ce{Fe^{-0}}',
        r'\ce{e^{II}}',
        r'\ce{(OH)^{II}}',
        r'\ce{Fe^{II}^{III}}',
        r'\ce{Fe2^{III}3}',
        r'\ce{Fe^{III}^3+}',
        r'\ce{Fe^{III}2^3+}',
        r'\ce{O2^{-I}^2-}',
        r'\ce{Fe^{II}^.}',
        r'\ce{| Zn}',
        r'\ce{Zn |}',
        r'\ce{Zn ||}',
        r'\ce{|| Cu}',
        r'\ce{Zn | | Cu}',
        r'\ce{Zn ||| Cu}',
        r'\ce{H2 + -> O2}',
        r'\ce{Fe^3+, }',
        r'\ce{, Fe^2+}',
        r'\ce{Ag(s) : KCl(sat) : Cu(s)}',
        r'\ce{(aq)}',
        r'\ce{Zn^2+(aq, )}',
        r'\ce{Zn^2+(aq, \SI{1}{M})}',
        r'\ce{Zn^2+(aq, 1.0 mol//L)}',
        r'\ce{X(aq, 10^-100)}',
        r'\ce{H+(aq, 1.0 mol*L^-123)}',
        r'\ce{X(aq, \times 2)}',
        r'\ce{X(aq, 2 \times)}',
        r'\ce{X(aq, 2 \cdot)}',
        r'\ce{X(aq, 1\times\times 2)}',
        r'\ce{X(aq, 1\times * 2)}',
        r'\ce{Zn(aq, 1.0 M}',
      ];
      for (final source in rejected) {
        expect(normalizeCourseLatex(source), source, reason: source);
        expect(
          convertLatex('\$$source\$', packages: builtins),
          '\$$source\$',
          reason: 'convertLatex: $source',
        );
      }
    });
  });
}
