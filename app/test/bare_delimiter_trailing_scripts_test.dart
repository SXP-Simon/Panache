import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/math_segments.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

void main() {
  test('同行多组裸成对定界符保留尾随上下标、空载组、导数撇与 middle 分隔', () {
    final cases = <String, String>{
      r"牛顿-莱布尼茨分部积分：\left. u(x)v(x) \right|_{x=a}^{x=b} - \left. U(x)v'(x) \right|_{x=a}^{x=b}":
          '牛顿-莱布尼茨分部积分：⟦ eval: u(x)v(x) ; lower="x=a" ; upper="x=b" ⟧ - ⟦ eval: U(x)v′(x) ; lower="x=a" ; upper="x=b" ⟧',
      r'带空组求值线：\left. \frac{1}{3}x^3 \right\vert{}_{-1}^{1} + \left. \frac{1}{2}x^2 \right\vert{}_{0}^{2}':
          '带空组求值线：⟦ eval: ⅓x³ ; lower=-1 ; upper=1 ⟧ + ⟦ eval: ½x² ; lower=0 ; upper=2 ⟧',
      r'索伯列夫范数：\left\| u \right\|_{H^1(\Omega)}^2 = \left\| u \right\|_{L^2(\Omega)}^2 + \left\| \nabla u \right\|_{L^2(\Omega)}^2':
          '索伯列夫范数：(||u||)_(H¹(Ω))² = (||u||)_(L²(Ω))² + (||∇u||)_(L²(Ω))²',
      r'伴随算子内积：\left\langle Tu, v \right\rangle_{\mathcal{H}_2} = \left\langle u, T^{\ast}v \right\rangle_{\mathcal{H}_1}':
          '伴随算子内积：⟨Tu,v⟩_(ℋ₂) = ⟨u,T^(*)v⟩_(ℋ₁)',
      r"求导法则：\left(\frac{u}{v}\right)' = \frac{u'v - uv'}{v^2}":
          '求导法则：((u)/(v))′ = (u′v-uv′)/(v²)',
      r"高阶求导：\left(f(x)\right)''_{x=0} + \left(g(x)\right)'_{x=1}":
          '高阶求导：(f(x))ₓ₌₀′′ + (g(x))ₓ₌₁′',
      r"下标后导数：\left(f(x)\right)_{0}' + \left(g(x)\right)_{1}'":
          '下标后导数：(f(x))₀′ + (g(x))₁′',
      r'条件概率：\left( A \,\middle|\, B \right)_{t=1} + \left( A \,\middle|\, C \right)_{t=2}':
          '条件概率：(A | B)ₜ₌₁ + (A | C)ₜ₌₂',
      r'单字符下标：\left.\arctan x\right|_0^1 + \left.\ln(1+x)\right|_0^1':
          '单字符下标：⟦ eval: arctan x ; lower=0 ; upper=1 ⟧ + ⟦ eval: ln(1+x) ; lower=0 ; upper=1 ⟧',
      r'宏上下标：\left(1+\frac{1}{n}\right)^\infty 与 \left(A+B\right)^\top + \left(C+D\right)^\dagger':
          '宏上下标：(1+(1)/(n))^(∞) 与 (A+B)^(⊤) + (C+D)^(†)',
      r'紧邻因子：\left(x+1\right)^2y': '紧邻因子：(x+1)²y',
    };
    for (final entry in cases.entries) {
      final prepared = prepareHandwritingText(entry.key);
      expect(prepared, entry.value, reason: 'prepare: ${entry.key}');
      expect(
        findUnconvertedTexSpans(prepared),
        isEmpty,
        reason: 'unconverted: ${entry.key}',
      );
      final cleaned = cleanMarkdown(entry.key);
      expect(convertLatex(cleaned), entry.value, reason: 'clean+convert: ${entry.key}');
      expect(cleanMarkdown(cleaned), cleaned, reason: 'clean idempotent: ${entry.key}');
    }
    const adjointStar = r'共轭星号：\left(A+B\right)^{\ast} + \left(C+D\right)^*';
    expect(prepareHandwritingText(adjointStar), '共轭星号：(A+B)^(*) + (C+D)^(*)');
    expect(convertLatex(cleanMarkdown(adjointStar)), '共轭星号：(A+B)^(*) + (C+D)^(*)');
  });

  test('隔离 \\left 前缀命令与转义边界并保持线性扫描', () {
    const stmt = r'命题：P \leftrightarrow Q 当且仅当 $x_1 + x_2 = 1$，此时 \left( y + 1 \right)^2 > 0。';
    expect(
      prepareHandwritingText(stmt),
      '命题：P ↔ Q 当且仅当 x₁+x₂=1，此时 (y+1)² > 0。',
    );
    expect(findUnconvertedTexSpans(prepareHandwritingText(stmt)), isEmpty);

    for (final cmd in [
      r'\leftarrow',
      r'\leftharpoonup',
      r'\leftrightharpoons',
    ]) {
      final line = '前置 $cmd \$x_1 + x_2\$ 后置 \\left(y+1\\right)^2';
      final segments = scanMathSegments(line);
      expect(
        segments.where((s) => s.math).single.body,
        'x_1 + x_2',
        reason: cmd,
      );
      expect(bareDelimiterEnd(line, line.indexOf(cmd)), line.indexOf(cmd));
    }

    const escaped = r'转义 \\left(x\right)';
    expect(bareDelimiterEnd(escaped, escaped.indexOf(r'\left')), escaped.indexOf(r'\left'));

    final longInput = '${r'\leftrightarrow ' * 5000}\$x^2\$';
    final watch = Stopwatch()..start();
    final segments = scanMathSegments(longInput);
    expect(segments.where((s) => s.math).single.body, 'x^2');
    expect(watch.elapsed, lessThan(const Duration(seconds: 2)));
  });

  test('保留 Markdown 斜体边界与未闭合裸 \\left 隔离行为', () {
    expect(
      prepareHandwritingText(r'_\left(x+1\right)_'),
      '(x+1)',
    );
    expect(
      prepareHandwritingText(r'\left(x\right) _italic_'),
      '(x) italic',
    );
    expect(
      prepareHandwritingText(r"_\left(x\right)_ is \left(y\right)'s"),
      "(x) is (y)'s",
    );
    expect(
      bareDelimiterEnd(r'\left(x\right) _italic_', 0),
      r'\left(x\right)'.length,
    );
    expect(
      bareDelimiterEnd(r"\left(y\right)'s", 0),
      r'\left(y\right)'.length,
    );
    expect(
      bareDelimiterEnd(r'\left(x\right)\limits_{0}^{1}', 0),
      r'\left(x\right)'.length,
    );

    const multiline = "\\left(x^2\n第二行 \$a_1 + a_2\$ 与 \\left(y+1\\right)^2";
    expect(bareDelimiterEnd(multiline, 0), 0);
    expect(
      prepareHandwritingText(multiline),
      '\\left(x^2\n第二行 a₁+a₂ 与 (y+1)²',
    );

    const sameLineFenceCode = r'\left(x^2 `\right)`';
    expect(bareDelimiterEnd(sameLineFenceCode, 0), 0);

    const sameLineFenceMath = r'\left(x^2 $\right)$';
    expect(bareDelimiterEnd(sameLineFenceMath, 0), 0);

    // Nested delimiters, spaced braced scripts, superscript-before-subscript,
    // and more delimiter / escape forms.
    expect(
      prepareHandwritingText(r'\left( \left( x \right)^2 \right)_0^1'),
      '((x)²)₀¹',
    );
    expect(
      prepareHandwritingText(r'\left. \frac{1}{2} \right| _{a}^{b}'),
      '⟦ eval: ½ ; lower=a ; upper=b ⟧',
    );
    expect(
      bareDelimiterEnd(r'\left(x\right) _a', 0),
      r'\left(x\right)'.length,
    );
    expect(
      prepareHandwritingText(r'公式 \left(x\right) _a 结尾'),
      '公式 (x) _a 结尾',
    );
    expect(
      prepareHandwritingText(r'\left(x\right)^2_0'),
      '(x)₀²',
    );
    expect(
      bareDelimiterEnd(r'\left(f(x)\right)' "'" r'^2', 0),
      r'\left(f(x)\right)' "'" r'^2'.length,
    );
    expect(
      prepareHandwritingText(
        r'求值 \left(f(x)\right)' "'" r'^{n_1} + \left(g(x)\right)' "'" r'^{n_2} 结束',
      ),
      '求值 (f(x))^(′n₁) + (g(x))^(′n₂) 结束',
    );
    expect(
      bareDelimiterEnd(r'\left(f(x)\right)_0' "'" r'^2', 0),
      r'\left(f(x)\right)_0' "'" r'^2'.length,
    );
    expect(
      prepareHandwritingText(
        r'求值 \left(f(x)\right)_0' "'" r'^2 + \left(f(x)\right)' "'" r'^2_0 结束',
      ),
      '求值 (f(x))₀^(′2) + (f(x))₀^(′2) 结束',
    );
    expect(
      bareDelimiterEnd(r'\left(f(x)\right)' "'" r' ^2', 0),
      r'\left(f(x)\right)' "'".length,
    );
    expect(
      prepareHandwritingText(r'求值 \left(f(x)\right)' "'" r' ^2 结束'),
      '求值 (f(x))′ ^2 结束',
    );
    expect(
      bareDelimiterEnd(r'\left(f(x)\right)' "'" r'_0^2', 0),
      r'\left(f(x)\right)' "'" r'_0'.length,
    );
    expect(
      bareDelimiterEnd(r'\left(x\right){} _italic_', 0),
      r'\left(x\right)'.length,
    );
    expect(
      bareDelimiterEnd(r'\left(x\right){}_italic_', 0),
      r'\left(x\right)'.length,
    );
    expect(
      prepareHandwritingText(r'\left(x\right){} _italic_'),
      '(x) italic',
    );
    expect(
      prepareHandwritingText(r'\left\{x\right\} + \left\lvert x \right\rvert + \left\lVert x \right\rVert + \left\Vert x \right\Vert_2'),
      '{x}+|x|+||x||+(||x||)₂',
    );
    expect(bareDelimiterEnd(r'\left( x \\right)', 0), 0);
    expect(
      bareDelimiterEnd(r'\left( x \\\right)', 0),
      r'\left( x \\\right)'.length,
    );
    expect(
      bareDelimiterEnd(r'\left( \$x \right)', 0),
      r'\left( \$x \right)'.length,
    );
    expect(bareDelimiterEnd(r'\left(x\right)_a_', 0), r'\left(x\right)'.length);
    expect(bareDelimiterEnd(r'\left(x\right)_ab', 0), r'\left(x\right)'.length);
    expect(bareDelimiterEnd("\\left(x^2\r\\right)", 0), 0);
    expect(
      bareDelimiterEnd(r'\left(x' '${r'\\' * 2000}' r'y\right)', 0),
      r'\left(x'.length + 4000 + r'y\right)'.length,
    );
  });
}
