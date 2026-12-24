import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/physics_latex.dart';

void main() {
  final builtins = builtInTexPackages();

  group('混合偏导数 \\pdv', () {
    const cases = {
      r'$\pdv{u}{x}{y}$': '(∂²u)/(∂x∂y)',
      r'$\pdv{u}{\xi}{\eta}=0$': '(∂²u)/(∂ξ∂η)=0',
      r'$\pdv[2]{u}{x}{y}$': '(∂²u)/(∂x∂y)',
      r'$\pdv[3]{f}{x}{y^2}$': '(∂³f)/(∂x∂y²)',
      r'$\pdv[4]{f}{x_i^2}{y_j}{z}$': '(∂⁴f)/(∂xᵢ²∂yⱼ∂z)',
      r'$\pdv[2]{f}{x_i}$': '(∂²f)/(∂xᵢ²)',
      r'\pdv{u}{x}{y}': '(∂²u)/(∂x∂y)',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
      });
    }

    test('拒绝不匹配的阶数、多变量 \\dv、单变量 x^2 与超限阶数', () {
      for (final source in [
        r'\pdv[5]{f}{x}{y}',
        r'\pdv[n]{f}{x}{y}',
        r'\pdv[2,1]{f}{x}{y}',
        r'\pdv{f}{x^2}',
        r'\dv{f}{x}{y}',
        r'\dv{f}{x^2}',
        r'\pdv{f}{x}{y}{z}{w}{t}',
        r'\pdv[100]{f}{x^{50}}{y^{50}}',
      ]) {
        expect(normalizePhysicsLatex(source), source, reason: source);
      }
    });
  });

  group('狄拉克记号、对易子与矢量宏', () {
    const cases = {
      r'$\braket{\psi|\phi}$': '⟨ψ|ϕ⟩',
      r'$\braket{\phi_m}{\phi_n}=\delta_{mn}$': '⟨ϕₘ|ϕₙ⟩=δₘₙ',
      r'$\left|\braket{1}{+}\right|^2=\frac{1}{2}$': '(|⟨1|+⟩|)²=½',
      r'$\expval{\hat{H}}$': '⟨Ĥ⟩',
      r'$\expval{\hat{H}}{\psi_n}=E_n$': '⟨ψₙ|Ĥ|ψₙ⟩=Eₙ',
      r'$\ketbra{n}{n}$': '|n⟩⟨n|',
      r'$\mel{m}{\hat{V}}{n}$': '⟨m|V̂|n⟩',
      r'$\matrixel{m}{H}{n}$': '⟨m|H|n⟩',
      r'$\comm{x^2}{p_x}=2i\hbar x$': '[x²,pₓ]=2iℏx',
      r'$\acomm{\sigma_i}{\sigma_j}=2\delta_{ij}I$': '{σᵢ,σⱼ}=2δᵢⱼI',
      r'$\va{F}=q(\vb{E}+\va{v}\times\vb{B})$': 'F⃗=q(E+v⃗×B)',
      r'$\vu{r}$': 'r̂',
      r'对易子 \comm{x}{p_x}=i\hbar': '对易子 [x,pₓ]=iℏ',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
      });
    }

    test('启用内置 TeX 扩展包时同时保留 1 参和 2 参 \\expval', () {
      expect(
        convertLatex(r'$\expval{H}$', packages: builtins),
        '⟨H⟩',
      );
      expect(
        convertLatex(r'$\expval{\hat{H}}{\psi_n}=E_n$', packages: builtins),
        '⟨ψₙ|Ĥ|ψₙ⟩=Eₙ',
      );
      expect(
        convertLatex(r'$\expval{A\dagop}{\psi}$', packages: builtins),
        '⟨ψ|A^(†)|ψ⟩',
      );
      expect(
        prepareFormulaForPreview(r'\expval{\hat{H}}{\psi_n}', packages: builtins),
        r'\left\langle{\psi_n}\middle|{\hat{H}}\middle|{\psi_n}\right\rangle',
      );
      expect(
        prepareFormulaForPreview(r'\expval{A}{unclosed', packages: builtins),
        r'\expval{A}{unclosed',
      );
      expect(
        prepareFormulaForPreview(r'\expval{A\dagop}{B}{C}', packages: builtins),
        r'\expval{A\dagop}{B}{C}',
      );
      expect(
        prepareFormulaForPreview(r'\expval{A\dagop}{}', packages: builtins),
        r'\expval{A\dagop}{}',
      );
    });

    test('1 参 \\braket 递归嵌套与裸行防二次误改', () {
      expect(convertLatex(r'\braket{\psi|\phi}'), '⟨ψ|ϕ⟩');
      expect(convertLatex(r'\braket{\psi|\phi} + \dv{f}{x}'), '⟨ψ|ϕ⟩+(df)/(dx)');
      expect(
        convertLatex(r'$\braket{\psi|\va{p}}$'),
        '⟨ψ|p⃗⟩',
      );
      expect(
        normalizePhysicsLatex(r'\abs{x}+\braket{\psi|\dv{f}{x}{y}}'),
        r'\abs{x}+\braket{\psi|\dv{f}{x}{y}}',
      );
      expect(
        convertLatex(r'求值 \text{\va{a}} + \comm{x}{p}'),
        r'求值 \text{\va{a}} + [x,p]',
      );
      expect(convertLatex(r'内积 \braket{\psi|\phi}。'), '内积 ⟨ψ|ϕ⟩。');
      expect(convertLatex(r'保留 \braket{a}{b}{c}。'), r'保留 \braket{a}{b}{c}。');
    });

    test('拒绝星号变体、空参数、未闭合括号与多余参数', () {
      for (final source in [
        r'\pdv{f}{x^{50}}{y^{50}}',
        r'\braket*{\psi}{\phi}',
        r'\braket{a}{b}{c}',
        r'\braket{a}{',
        r'\expval*{H}',
        r'\expval[a]{H}',
        r'\expval{a}{b}{c}',
        r'\ketbra{a}',
        r'\mel{a}{b}',
        r'\comm*{A}{B}',
        r'\acomm[x]{A}{B}',
        r'\va*{v}',
        r'\vb{v}{w}',
        r'\vu{}',
      ]) {
        expect(normalizePhysicsLatex(source), source, reason: source);
      }
    });
  });
}
