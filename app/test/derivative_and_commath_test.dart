import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/utils/derivative_latex.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  group('CTAN derivative 导数、泛函导数、物质导数与雅可比', () {
    const cases = <String, String>{
      r'\odv{y}{x}': '(dy)/(dx)',
      r'\odv*{f(x)}{x}': '(d)/(dx)f(x)',
      r'\odv{}{x}': '(d)/(dx)',
      r'\odv[2]{y}{x}': '(d²y)/(dx²)',
      r'\odv[n]{y}{x}': '(dⁿy)/(dxⁿ)',
      r'\odv[order=2]{y}{x}': '(d²y)/(dx²)',
      r'\odv[order={2,1}]{f}{x,y}': '(d³f)/(dx² dy)',
      r'\odv[order={n,1}]{f}{x,y}': '(dⁿ⁺¹f)/(dxⁿ dy)',
      r'\odv{f}{x}(x_0)': '(df)/(dx)(x₀)',
      r'\fdv{S}{\phi(x)}': '(δS)/(δϕ(x))',
      r'\fdv{S}{\phi_1,\phi_2}': '(δ²S)/(δϕ₁ δϕ₂)',
      r'\fdv[2,1]{F}{\phi,\psi}': '(δ³F)/(δϕ² δψ)',
      r'\fdv[2]{F}{\phi(x)}': '(δ²F)/(δ(ϕ(x))²)',
      r'\mdv{\vec{u}}{t}': '(Du⃗)/(Dt)',
      r'\adv{y}{x}': '(Δy)/(Δx)',
      r'\gdv{f}{x}': '(∇f)/(∇x)',
      r'\jdv{u,v}{x,y}': '(∂(u,v))/(∂(x,y))',
      r'\jdv*{u,v}{x,y}': '(∂)/(∂(x,y))(u,v)',
      r'\jdv{}{x,y}': '(∂)/(∂(x,y))',
      r'\odif{x,y,z}': 'dx dy dz',
      r'\odif[2]{x}': 'd²x',
      r'\odif[order={2,1}]{x,y}': 'd²x dy',
      r'\pdif[2]{x_i}': '∂²xᵢ',
      r'\pdif{x,y}': '∂x ∂y',
      r'\fdif{\phi_1,\phi_2}': 'δϕ₁ δϕ₂',
      r'\mdif{t}': 'Dt',
      r'\adif{x}': 'Δx',
      r'\gdif{r}': '∇r',
      r'\odif*{x}': 'dx',
    };

    for (final entry in cases.entries) {
      test('转换 ${entry.key}', () {
        expect(convertLatex('\$${entry.key}\$'), entry.value);
        expect(convertLatex(entry.key), entry.value);
        expect(convertLatex('`${entry.key}`'), '`${entry.key}`');
      });
    }

    test('混合中文正文与积分微元留白', () {
      expect(
        convertLatex(r'求积分 \int_0^1 f(x)\odif{x} 与 \iint_D g(x,y)\odif{x,y}。'),
        '求积分 ∫₀¹ f(x) dx 与 ∬_(D) g(x,y) dx dy。',
      );
      expect(
        convertLatex(r'Euler-Lagrange：\fdv{S}{\phi_1,\phi_2}=0，雅可比 \jdv{u,v}{x,y}。'),
        'Euler-Lagrange：(δ²S)/(δϕ₁ δϕ₂)=0，雅可比 (∂(u,v))/(∂(x,y))。',
      );
      expect(normalizeDerivativeLatex(r'\\ \dif y'), r'\\ \mathrm{d}y');
      expect(normalizeDerivativeLatex(r'\left.\dif x\right|'), r'\left.\mathrm{d}x\right|');
      expect(normalizeDerivativeLatex(r'\langle \dif x\rangle'), r'\langle \mathrm{d}x\rangle');
      expect(normalizeDerivativeLatex(r'\big\|\dif x\big\|'), r'\big\|\mathrm{d}x\big\|');
      expect(normalizeDerivativeLatex(r'\lvert \dif x\rvert'), r'\lvert \mathrm{d}x\rvert');
      expect(normalizeDerivativeLatex(r'\lVert \dif x\rVert'), r'\lVert \mathrm{d}x\rVert');
    });
  });

  group('CTAN commath 导数、混合偏导、微元与定界区间', () {
    const cases = <String, String>{
      r'\od{y}{x}': '(dy)/(dx)',
      r'\tod[2]{y}{x}': '(d²y)/(dx²)',
      r'\dod[n]{y}{x}': '(dⁿy)/(dxⁿ)',
      r'\pd{u}{t}': '(∂u)/(∂t)',
      r'\tpd[2]{u}{x}': '(∂²u)/(∂x²)',
      r'\dpd[2]{u}{x_i}': '(∂²u)/(∂xᵢ²)',
      r'\md{f}{3}{x}{2}{y}{1}': '(∂³f)/(∂x² ∂y)',
      r'\tmd{f}{3}{x}{2}{y}{}': '(∂³f)/(∂x² ∂y)',
      r'\dmd{f}{4}{x_1}{2}{x_2}{2}': '(∂⁴f)/(∂x₁² ∂x₂²)',
      r'\dif x': 'dx',
      r'\dif{x}': 'dx',
      r'\dif{x+y}': 'dx+y',
      r'\dif^2 x': 'd²x',
      r'\dif ^2 x': 'd²x',
      r'\dif^2{x}': 'd²x',
      r'\dif^{n+1}{x+y}': 'dⁿ⁺¹x+y',
      r'\dif^{n+1}{(x+y)}': 'dⁿ⁺¹(x+y)',
      r'\dif(x y)': 'd(xy)',
      r'\Dif X': 'DX',
      r'\Del x': 'Δx',
      r'\Del^2 u': 'Δ²u',
      r'\int_0^1 f(x)\dif x': '∫₀¹f(x) dx',
      r'\int_C \vec{F}\cdot\dif\vec{r}': '∫_(C)F⃗·dr⃗',
      r'\dif x \dif y': 'dx dy',
      r'\del{x+1}': '(x+1)',
      r'\rbr[1]{x+1}': '(x+1)',
      r'\sbr[0]{a+b}': '[a+b]',
      r'\cbr[2]{x\in\mathbb{R}}': '{x∈ℝ}',
      r'\envert{x-1}': '|x-1|',
      r'\envert[1]{x-1}': '|x-1|',
      r'\enVert{v}': '||v||',
      r'\enVert[0]{v}': '||v||',
      r'\enVert[1]{v}': '||v||',
      r'\enVert[2]{v}': '||v||',
      r'\enVert[3]{v}': '||v||',
      r'\enVert[4]{v}': '||v||',
      r'\enVert[2]{v}_{2}': '||v||₂',
      r'\eval{\frac{x^2}{2}}_0^1': '⟦ eval: (x²)/(2) ; lower=0 ; upper=1 ⟧',
      r'\eval[0]{F(x)}_a^b': 'F(x)|ₐ^(b)',
      r'\eval[4]{F(x)}_a^b': '⟦ eval: F(x) ; lower=a ; upper=b ⟧',
      r'f(\epsilon)\sVert_{\epsilon=0}': 'f(ϵ)|_(ϵ=0)',
      r'f(\epsilon)\sVert[2]_{\epsilon=0}': '⟦ eval: f(ϵ) ; lower="ϵ=0" ⟧',
      r'\intoo{a,b}': '(a,b)',
      r'\intcc[0]{a,b}': '[a,b]',
      r'\intoc[1]{0,1}': '(0,1]',
      r'\intco[2]{0,\infty}': '[0,∞)',
    };

    for (final entry in cases.entries) {
      test('转换 ${entry.key}', () {
        expect(convertLatex('\$${entry.key}\$'), entry.value);
      });
    }

    test('无定界符混合正文中的 commath 宏零多余空格', () {
      expect(
        convertLatex(r'求 \md{f}{3}{x}{2}{y}{}，区间 x \in \intco{0,1}，定积分 \eval{\frac{x^2}{2}}_0^1。'),
        '求 (∂³f)/(∂x² ∂y)，区间 x ∈ [0,1)，定积分 (x²)/(2)|₀¹。',
      );
      expect(
        convertLatex(r'微元 \dif^2{x} 与 \Del x，以及 \envert[1]{x} 与 \enVert[0]{v}。'),
        '微元 d²x 与 Δx，以及 |x| 与 ||v||。',
      );
      expect(
        convertLatex(
          r'范数 \enVert[1]{v}、\enVert[2]{v}、\enVert[3]{v}、\enVert[4]{v}。',
        ),
        '范数 ||v||、||v||、||v||、||v||。',
      );
      expect(convertLatex(r'邻接 \enVert[0]{v}a 与 \enVert{v}x。'), '邻接 ||v||a 与 ||v||x。');
      expect(convertLatex(r'下标 \enVert[2]{v}_{2}。'), '下标 ||v||₂。');
      expect(convertLatex(r'求值 \sVert[0]a 与 \eval[0]{x}a。'), '求值 |a 与 x|a。');
    });
  });

  group('与 physics、字面保护、扩展包覆盖及边界回退', () {
    test('physics 与 derivative/commath 双向嵌套及混用保护', () {
      expect(convertLatex(r'$\odv{\abs{x}}{x}$'), '(d|x|)/(dx)');
      expect(convertLatex(r'$\abs{\odv{y}{x}}$'), '|(dy)/(dx)|');
      expect(convertLatex(r'\odv{\abs{x}}{x}'), '(d|x|)/(dx)');
      expect(convertLatex(r'\abs{\odv{y}{x}}'), '|(dy)/(dx)|');

      const badDerivWithPhysics = r'\abs{x} + \odv[style-inf=d]{y}{x}';
      expect(convertLatex(badDerivWithPhysics), badDerivWithPhysics);
      expect(convertLatex('\$$badDerivWithPhysics\$'), '\$$badDerivWithPhysics\$');
      expect(prepareFormulaForPreview(badDerivWithPhysics), badDerivWithPhysics);

      const badPhysicsWithDeriv = r'\odv{y}{x} + \dv{f}{x}{y}';
      expect(convertLatex(badPhysicsWithDeriv), badPhysicsWithDeriv);
      expect(convertLatex('\$$badPhysicsWithDeriv\$'), '\$$badPhysicsWithDeriv\$');

      expect(
        convertLatex(r'\text{\dv{y}{x}} + \odv{z}{t}'),
        r'\text{\dv{y}{x}} + \odv{z}{t}',
      );
      expect(
        convertLatex(r'说明 \text{\dv{y}{x}} + \odv{z}{t}'),
        r'说明 \text{\dv{y}{x}} + (dz)/(dt)',
      );
    });

    test('保护 verb、text、ce 等字面环境与未闭合边界', () {
      for (final raw in [
        r'\verb|\odv{y}{x}|',
        r'\verb*|\dif x|',
        r'\text{\odv{y}{x}}',
        r'\texttt{\del{x}}',
        r'\ce{H2O}',
      ]) {
        expect(normalizeDerivativeLatex(raw), raw);
      }
      expect(
        convertLatex(r'$\alpha + \text{\odv{y}{x}}$'),
        r'$\alpha + \text{\odv{y}{x}}$',
      );
      expect(
        convertLatex(r'\alpha + \text{\odv{y}{x}}'),
        r'\alpha + \text{\odv{y}{x}}',
      );
      expect(tryNormalizeDerivativeLatex(r'\verb|\odv{y}{x}'), isNull);
      expect(tryNormalizeDerivativeLatex(r'\text{\odv{y}{x}'), isNull);
      expect(normalizeDerivativeLatex(r'\del{x}\'), r'\left(x\right)\');
    });

    test('自定义 TexPackage 优先覆盖同名宏', () {
      const custom = TexPackage(
        id: 'custom.del',
        name: 'Custom Del',
        macros: [TexMacroRule(command: r'\del', args: 1, template: r'\nabla #1')],
      );
      expect(convertLatex(r'\del{f}', packages: [custom]), '∇f');
      expect(convertLatex(r'$\del{f}$', packages: [custom]), '∇f');
      expect(convertLatex(r'\odv{\del{x}}{x}', packages: [custom]), '(d∇x)/(dx)');
      expect(
        prepareFormulaForPreview(r'\odv[2]{y}{x}'),
        r'\frac{\mathrm{d}^{2}{y}}{\mathrm{d}x^{2}}',
      );
    });

    test('不支持或畸形调用整式保留原文且无部分改写', () {
      const unsupported = [
        r'\odv{y}{x}{z}',
        r'\odv[style-inf=d]{y}{x}',
        r'\odv[ord={n,1}]{f}{x,y}',
        r'\odv[order=2,1]{f}{x,y}',
        r'\odv[{2,3}]{f}{x}',
        r'\odv[-2]{y}{x}',
        r'\odv[2.5]{y}{x}',
        r'\odv[0]{y}{x}',
        r'\odv[100]{y}{x}',
        r'\odv[]{y}{x}',
        r'\fdv[1,2,3]{S}{\phi_1,\phi_2}',
        r'\jdv[2]{u,v}{x,y}',
        r'\del[5]{x}',
        r'\sVert[-1]',
        r'\dif[2]{x}',
        r'\dif',
        r'\dif)',
        r'\dif\big)',
        r'\dif\big\|',
        r'\dif\rvert',
        r'\dif{^x}',
        r'\odif[2]{_x}',
        r'\md{f}{2}{x}{1}{y}{1}{z}',
        r'\od*{y}{x}',
        r'\pd{f}{x,y}',
      ];
      for (final source in unsupported) {
        expect(convertLatex('\$$source\$'), '\$$source\$');
        expect(convertLatex(source), source);
      }
      const mixed = r'\del{x} + \odv[style-inf=d]{y}{x}';
      expect(normalizeDerivativeLatex(mixed), mixed);
      expect(tryNormalizeDerivativeLatex(mixed), isNull);
    });

    test('超深嵌套与超长输入保持原文且线性处理长序列', () {
      final deep = '${List.filled(18, r'\del{').join()}x${List.filled(18, '}').join()}';
      expect(normalizeDerivativeLatex(deep), deep);
      expect(tryNormalizeDerivativeLatex(deep), isNull);

      final oversized = '${List.filled(32769, ' ').join()}${r'\odv{y}{x}'}';
      expect(normalizeDerivativeLatex(oversized), oversized);
      expect(tryNormalizeDerivativeLatex(oversized), isNull);

      final longSeq = List.filled(2000, r'\odv{y}{x}+').join();
      final expected = List.filled(
        2000,
        r'\frac{\mathrm{d}{y}}{\mathrm{d}{x}}+',
      ).join();
      expect(normalizeDerivativeLatex(longSeq), expected);

      final longDif = List.filled(2000, r'\dif x+').join();
      final expectedDif = List.filled(2000, r'\mathrm{d}x+').join();
      expect(normalizeDerivativeLatex(longDif), expectedDif);
    });
  });
}
