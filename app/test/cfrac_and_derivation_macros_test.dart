import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/derivation_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/math_segments.dart';

void main() {
  final builtIns = builtInTexPackages();

  group('amsmath cfrac 对齐选项修复', () {
    test('嵌套 [l]、[c]、[r] 与裸连分数不再损坏为 ([)/(l)]', () {
      expect(
        convertLatex(r'$\cfrac[l]{1}{1+\cfrac[r]{x}{2}}$'),
        '(1)/(1+(x)/(2))',
      );
      expect(
        convertLatex(r'$\cfrac[c]{a_0}{b_1+\cfrac[l]{a_1}{b_2}}$'),
        '(a₀)/(b₁+(a₁)/(b₂))',
      );
      expect(convertLatex(r'$\cfrac[l] 1 x$'), '(1)/(x)');
      expect(convertLatex(r'\cfrac 1 x'), '(1)/(x)');
      expect(
        convertLatex(r'连分数 \cfrac[l]{1}{1+x} 与 \cfrac{1}{1+\cfrac[r]{1}{x}}。'),
        '连分数 (1)/(1+x) 与 (1)/(1+(1)/(x))。',
      );
      expect(
        convertLatex(r'$\cfrac[l]{1}{1+\cfrac[r]{x}{2}}$', packages: builtIns),
        '(1)/(1+(x)/(2))',
      );
    });

    test('非法 cfrac 选项与畸形调用整式保留原文', () {
      for (final raw in [
        r'\cfrac[t]{1}{2}',
        r'\cfrac[]{1}{2}',
        r'\cfrac[lr]{1}{2}',
        r'\cfrac*{1}{2}',
        r'\cfrac[l]{}{2}',
      ]) {
        expect(convertLatex('\$$raw\$'), '\$$raw\$');
        expect(convertLatex(raw), raw);
        expect(tryNormalizeDerivationLatex(raw), isNull);
      }
    });
  });

  group('intertext 与 shortintertext 推导插注', () {
    test('支持行内公式、有无换行、英文词间留白与转义字符', () {
      const sample = r'''\begin{align*}
  I &= \int_0^{\pi} x \sin x \, \mathrm{d}x \\
  \intertext{由分部积分法，令 $u = x$，\(v = -\cos x\)：}
  &= \bigl[-x \cos x\bigr]_0^{\pi} + \int_0^{\pi} \cos x \, \mathrm{d}x \\
  \shortintertext{整理 100\% \& \$5 \_ \textbf{答案}：}
  &= \pi
\end{align*}''';
      expect(
        convertLatex(sample),
        'I=∫₀^(π)xsin x dx\n'
        '由分部积分法，令 u=x，v=-cos x：\n'
        '=[-xcos x]₀^(π)+∫₀^(π)cos x dx\n'
        '整理 100% & \$5 _ 答案：\n'
        '=π',
      );

      const english = r'''\begin{align*}
  y &= (x+1)^2 \\
  \intertext{Let $u = x+1$ and $v = 2$, then:}
  &= u^2
\end{align*}''';
      expect(convertLatex(english), 'y=(x+1)²\nLet u=x+1 and v=2, then:\n=u²');

      const noBreaks = r'''\begin{align*}
  \intertext{先化简：}
  y &= x + 1
  \intertext{再移项：}
  y - 1 &= x
  \shortintertext{完成。}
\end{align*}''';
      expect(convertLatex(noBreaks), '先化简：\ny=x+1\n再移项：\ny-1=x\n完成。');

      const inGather = r'''\begin{gather*}
  a + b = c \\
  \intertext{因此}
  a = c - b
\end{gather*}''';
      expect(convertLatex(inGather), 'a+b=c\n因此\na=c-b');
    });

    test('环境外或畸形插注保持原文', () {
      for (final raw in [
        r'\intertext{独立说明}',
        r'\shortintertext{独立说明}',
        r'\begin{align*} x &= 1 \\ \intertext{未闭合 $x = 1} \end{align*}',
        r'\begin{align*} x &= 1 \\ \intertext{空公式 $ $} \end{align*}',
        r'\begin{align*} x &= 1 \\ \intertext{未知 \foo} \end{align*}',
        r'\begin{align*} x &= 1 \\ \intertext{裸下划线 a_b} \end{align*}',
      ]) {
        expect(convertLatex(raw), raw);
        expect(tryNormalizeDerivationLatex(raw), isNull);
      }
    });
  });

  group('MoveEqLeft、Aboxed、multlined 与 shoveleft/shoveright', () {
    test('MoveEqLeft 与可选偏移数值', () {
      const sample = r'''\begin{align*}
  \MoveEqLeft[3] (a + b)^2 \\
  &= a^2 + 2ab + b^2
\end{align*}''';
      expect(convertLatex(sample), '(a+b)²\n=a²+2ab+b²');
      expect(
        convertLatex(r'\begin{aligned} \MoveEqLeft[1.5] f(x) \\ &= x^2 \end{aligned}'),
        'f(x)\n=x²',
      );
      expect(
        convertLatex(r'\begin{split} \MoveEqLeft x \\ &= 1 \end{split}'),
        'x\n=1',
      );
      for (final bad in [
        r'\MoveEqLeft x',
        r'\begin{align*} \MoveEqLeft[abc] x \end{align*}',
      ]) {
        expect(tryNormalizeDerivationLatex(bad), isNull);
      }
    });

    test('Aboxed 与 panache.boxed 手写方框集成', () {
      const alignSingle = r'''\begin{align*}
  2x &= 2 \\
  \Aboxed{x &= 1}
\end{align*}''';
      expect(
        convertLatex(alignSingle, packages: builtIns),
        '2x=2\n⟦ box: "x=1" ⟧',
      );

      const alignMulti = r'''\begin{align*}
  2x &= 2 & 2y &= 4 \\
  \Aboxed{x &= 1} & y &= 2
\end{align*}''';
      expect(
        convertLatex(alignMulti, packages: builtIns),
        '2x=2  2y=4\n⟦ box: "x=1" ⟧  y=2',
      );

      const withMatrix = r'''\begin{align*}
  \Aboxed{A &= \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}}
\end{align*}''';
      expect(
        convertLatex(withMatrix, packages: builtIns),
        '⟦ box: "A=⟦ pmatrix: 1  2 ; 3  4 ⟧" ⟧',
      );

      expect(
        convertLatex(r'\Aboxed{x = 1}', packages: builtIns),
        '⟦ box: "x=1" ⟧',
      );
      expect(
        prepareFormulaForPreview(
          r'\begin{align*} \Aboxed{x &= 1} \end{align*}',
          packages: builtIns,
        ),
        r'\begin{align*} \boxed{x = 1}& \end{align*}',
      );
      expect(
        scanMathSegments(r'结论 \Aboxed{x = 1}。').any((s) => s.math),
        isTrue,
      );

      for (final bad in [
        r'\Aboxed{x &= 1}',
        r'\begin{align*} \Aboxed{a &= b &= c} \end{align*}',
      ]) {
        expect(tryNormalizeDerivationLatex(bad), isNull);
      }
    });

    test('multlined 与 shoveleft/shoveright', () {
      const m1 = r'''\begin{multlined}[t][0.8\linewidth]
  \shoveleft[1em]{a + b + c} \\
  + d + e \\
  \shoveright{+ f + g}
\end{multlined}''';
      expect(convertLatex(m1), 'a+b+c\n+d+e\n+f+g');
      expect(
        convertLatex(r'\begin{multlined}[b] x + y \\ + z \end{multlined}'),
        'x+y\n+z',
      );
      expect(
        convertLatex(
          r'\begin{multlined} x + \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix} \\ + y \end{multlined}',
        ),
        'x+⟦ pmatrix: 1  2 ; 3  4 ⟧\n+y',
      );
      for (final bad in [
        r'\begin{multlined}[z] x \end{multlined}',
        r'\begin{multlined} x &= y \end{multlined}',
        r'\begin{multlined} x + y',
        r'\shoveleft[bad]{x}',
      ]) {
        expect(tryNormalizeDerivationLatex(bad), isNull);
      }
    });
  });

  group('smash、uproot、leftroot 与安全边界', () {
    test('保留上下标分组并移除纯排版偏移修饰', () {
      expect(convertLatex(r'$\smash{\frac{a}{b}}$'), '(a)/(b)');
      expect(convertLatex(r'$\smash[b]{\frac{a}{b}} + \smash[t]{\sqrt{x}}$'), '(a)/(b)+√(x)');
      expect(convertLatex(r'$\smash[tb]{x+1}^2$'), '(x+1)²');
      expect(convertLatex(r'$x^\smash{2n}$'), 'x²ⁿ');
      expect(convertLatex(r'$\smash[b] x$'), 'x');
      expect(convertLatex(r'化简 \smash[b]{\frac{a}{b}}。'), '化简 (a)/(b)。');
      expect(convertLatex(r'$\uproot{2}\leftroot{-1}\sqrt[3]{x}$'), '³√(x)');
      expect(convertLatex(r'$\leftroot{-2}\sqrt[n]{x+1}$'), 'ⁿ√(x+1)');
      for (final bad in [
        r'\smash[l]{x}',
        r'\uproot{2} x',
        r'\leftroot{abc}\sqrt{x}',
      ]) {
        expect(convertLatex('\$$bad\$'), '\$$bad\$');
        expect(tryNormalizeDerivationLatex(bad), isNull);
      }
    });

    test('保护 verb/text、支持自定义 TexPackage 覆盖与线性性能', () {
      for (final raw in [
        r'\verb|\cfrac[l]{1}{2}|',
        r'\verb*|\smash{x}|',
        r'\text{\cfrac[l]{1}{2}}',
      ]) {
        expect(normalizeDerivationLatex(raw), raw);
      }
      expect(tryNormalizeDerivationLatex(r'\verb|\smash{x}'), isNull);
      expect(tryNormalizeDerivationLatex(r'\text{\smash{x}'), isNull);

      expect(
        convertLatex(r'计算 a/\cfrac{x}{y} 与 a/\cfrac[l]{x}{y} 与 \cfrac{x}{y}/a'),
        '计算 a/((x)/(y)) 与 a/((x)/(y)) 与 ((x)/(y))/a',
      );
      expect(
        prepareFormulaForPreview(
          r'\begin{align*} x &= 1 \\ \intertext{a} \intertext{b} \\ y &= 2 \end{align*}',
        ),
        r'\begin{align*} x &= 1 \\ \text{a} \\ \text{b} \\ y &= 2 \end{align*}',
      );
      expect(
        convertLatex(
          r'\begin{multlined} \shoveleft[-\linewidth]{a + b} \\ + c \end{multlined}',
        ),
        'a+b\n+c',
      );
      expect(convertLatex(r'$\sin\smash{x}^2$'), 'sin x²');
      expect(convertLatex(r'$\alpha\smash{x}^2$'), 'αx²');
      expect(convertLatex(r'$\ln\smash{x}_2$'), 'ln x₂');
      expect(convertLatex(r'\smash{x}'), 'x');
      expect(convertLatex(r'化简 \smash{x}。'), '化简 x。');
      expect(convertLatex(r'\smash[b]{a+b}'), 'a+b');
      expect(convertLatex(r'$\uproot{2}\leftroot{ -1 }\sqrt[3]{x}$'), '³√(x)');
      expect(convertLatex(r'$\smash\cfrac[t]{1}{2}$'), r'$\smash\cfrac[t]{1}{2}$');
      expect(convertLatex(r'\smash\cfrac[t]{1}{2}'), r'\smash\cfrac[t]{1}{2}');
      for (final bad in [
        r'\smash\cfrac*{1}{2}',
        r'\begin{align*} \begin{pmatrix} a & \intertext{oops} \end{pmatrix} \end{align*}',
        r'\begin{align*} A &= \begin{cases} 1 & \intertext{bad} \\ 2 & x > 0 \end{cases} \end{align*}',
        r'\begin{align*} \begin{pmatrix} \MoveEqLeft x \\ y \end{pmatrix} \end{align*}',
        r'\begin{align*} \begin{pmatrix} \Aboxed{a &= b} \end{pmatrix} \end{align*}',
        r'\shoveleft{x}',
        r'\begin{align*} \shoveright{x} \end{align*}',
      ]) {
        expect(tryNormalizeDerivationLatex(bad), isNull);
      }

      const custom = TexPackage(
        id: 'custom.smash',
        name: 'Custom Smash',
        macros: [TexMacroRule(command: r'\smash', args: 1, template: r'\mathbf{#1}')],
      );
      expect(convertLatex(r'$\smash{x}$', packages: [custom]), 'x');
      expect(convertLatex(r'\smash{x}', packages: [custom]), 'x');

      final oversized = '${List.filled(32769, ' ').join()}${r'\smash{x}'}';
      expect(tryNormalizeDerivationLatex(oversized), isNull);

      final longSeq = List.filled(2000, r'\smash{x}+').join();
      final expected = List.filled(2000, 'x+').join();
      expect(normalizeDerivationLatex(longSeq), expected);
    });
  });
}
