import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/math_segments.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

void main() {
  const cases = {
    r'$k\llbracket X\rrbracket$': 'k〚X〛',
    r'$\llbracket S_1 ; \text{──} ; S_2 \rrbracket$': '〚S₁;──;S₂〛',
    r'$\llbracket \text{box: } x \rrbracket$': '〚box: x〛',
    r'$\llangle u, v \rrangle$': '⟪u,v⟫',
    r'$\left\llbracket \frac{k+1}{2} \right\rrbracket_t^2$': '〚(k+1)/(2)〛ₜ²',
    r'$\left\llangle u, v \right\rrangle_H^2$': '⟪u,v⟫_(H)²',
    r'$\left\llbracket 0, \frac{n}{2} \right)$': '〚0,(n)/(2))',
    r'$\left( 0, \frac{n}{2} \right\rrbracket$': '(0,(n)/(2)〛',
    r'$\left\llbracket \frac{a}{b} \right.$': '〚(a)/(b)',
    r'$\left. \frac{a}{b} \right\rrbracket$': '(a)/(b)〛',
    r'$\left\llbracket \frac{a}{b} \middle| x > 0 \right\rrbracket$':
        '〚(a)/(b)|x>0〛',
    r'$\left\llangle u \middle\Vert v \right\rrangle_2^2$': '⟪u||v⟫₂²',
    r'$\left( \left\llbracket x \right\rrbracket + 1 \right)^2$': '(〚x〛+1)²',
    r'$\left\llbracket \left( x + 1 \right)^2 \right\rrbracket$': '〚(x+1)²〛',
    r'$\left\ulcorner \varphi \right\urcorner$': '⌜φ⌝',
    r'$\left\llcorner \psi \right\lrcorner$': '⌞ψ⌟',
    r'$\left\ulcorner \varphi \right\urcorner_0^2$': '⌜φ⌝₀²',
    r'$\left\llcorner \psi \right\lrcorner_1^2$': '⌞ψ⌟₁²',
    r'$\big\llbracket x \big\rrbracket$': '〚x〛',
    r'$\Big\llbracket x \Big\rrbracket$': '〚x〛',
    r'$\bigg\llbracket x \bigg\rrbracket$': '〚x〛',
    r'$\Bigg\llbracket x \Bigg\rrbracket$': '〚x〛',
    r'$\bigl\llangle u, v \bigr\rrangle$': '⟪u,v⟫',
    r'$\Bigl\llangle u, v \Bigr\rrangle$': '⟪u,v⟫',
    r'$\biggl\ulcorner \varphi \biggr\urcorner$': '⌜φ⌝',
    r'$\Biggl\llcorner \psi \Biggr\lrcorner$': '⌞ψ⌟',
    r'$\bigm\llbracket x \bigm\rrbracket$': '〚x〛',
    r'$\Bigm\llangle x \Bigm\rrangle$': '⟪x⟫',
    r'$\biggm\ulcorner x \biggm\urcorner$': '⌜x⌝',
    r'$\Biggm\llcorner x \Biggm\lrcorner$': '⌞x⌟',
    r'$\Bigl{\llbracket} x \Bigr{\rrbracket}_k^2$': '〚x〛ₖ²',
    r'$\Bigl( x + 1 \Bigr)$': '(x+1)',
    r'$\left\llbracket 1, n \right\llbracket$': '〚1,n〚',
    r'\llbracket 1, n \rrbracket': '〚1,n〛',
    r'\left\llbracket 1, n \right\rrbracket_t^2': '〚1,n〛ₜ²',
    '区间 \\Bigl\\llbracket 1, n \\Bigr\\rrbracket 与 \\Bigl{\\llbracket} x \\Bigr{\\rrbracket}_k^2':
        '区间 〚 1, n 〛 与 〚 x 〛ₖ²',
    '区间 \\Bigl\\llbracket1,n\\Bigr\\rrbracket': '区间 〚1,n〛',
    '内积 \\left\\llangle u, v \\right\\rrangle_H^2 与半开区间 \\left\\llbracket 1, n \\right\\llbracket。':
        '内积 ⟪u,v⟫_(H)² 与半开区间 〚1,n〚。',
  };

  for (final entry in cases.entries) {
    test('转写：${entry.key}', () {
      final out = prepareHandwritingText(entry.key);
      expect(out, entry.value);
      expect(prepareHandwritingText(out), out);
      expect(findUnconvertedTexSpans(out), isEmpty);
    });
  }

  test('Mode.text 保留字面双中括号字符', () {
    expect(prepareHandwritingText(r'$\text{⟦x⟧}$'), '⟦x⟧');
  });

  test('法式半开整数区间二次整理不吞后续公式', () {
    final first = prepareHandwritingText(
      r'区间 $\llbracket 1, n \llbracket$，后续公式 $a^2 + b^2$。',
    );
    expect(first, '区间 〚1,n〚，后续公式 a²+b²。');
    expect(prepareHandwritingText(first), first);
    final rawInterval = prepareHandwritingText(
      r'区间 $\llbracket 1, n \llbracket$ 与 $a^2$',
    );
    expect(rawInterval, '区间 〚1,n〚 与 a²');
    expect(prepareHandwritingText(rawInterval), rawInterval);
  });

  test('真实矩阵、分段、方框协议与扩展定界符共存不受影响', () {
    const proto = '⟦ pmatrix: 〚x〛  ⟪u,v⟫ ⟧';
    expect(prepareHandwritingText(proto), proto);
    expect(
      prepareHandwritingText(
        r'$\begin{pmatrix} \llbracket x \rrbracket & \llangle u, v \rrangle \end{pmatrix}$',
      ),
      proto,
    );
    expect(
      prepareHandwritingText(
        r'$\begin{cases} \llbracket x \rrbracket & x > 0 \\ 0 & x \le 0 \end{cases}$',
      ),
      '⟦ cases: 〚x〛  x>0 ; 0  x≤0 ⟧',
    );
    expect(
      prepareHandwritingText(r'$\boxed{\llangle u, v \rrangle}$'),
      '⟪u,v⟫',
    );
  });

  test('保护 \\verb/\\verb*、文本参数、转义双反斜杠与 \\left 前缀命令', () {
    const protectedLiterals = [
      r'\verb|\llbracket \llangle|',
      r'\verb*a\Bigl\llbracket x \Bigr\rranglea',
      r'\text{keep \llbracket \llangle \Bigl\ulcorner}',
      r'\textsf{\left\llbracket x \right\rrbracket}',
      r'\fbox{\llangle u, v \rrangle}',
      r'x\\llbracket',
      r'x\leftrightarrow y',
      r'x\leftarrow y',
      r'x\leftmoon y',
    ];
    for (final literal in protectedLiterals) {
      expect(normalizeCourseLatex(literal), literal, reason: literal);
    }
    expect(normalizeCourseLatex(r'x\leftsquigarrow y'), 'x{⇜} y');
    expect(
      prepareHandwritingText(r'x\\llbracket'),
      'x\nllbracket',
    );
    expect(
      prepareHandwritingText(r'$\textsf{\llangle u,v \rrangle}$'),
      r'$\textsf{\llangle u,v \rrangle}$',
    );
    expect(
      prepareHandwritingText(r'$\fbox{\llangle u,v \rrangle}$'),
      r'$\fbox{\llangle u,v \rrangle}$',
    );
  });

  test('无效定界符保持原样不被剥离', () {
    for (final bad in [
      r'\left\llbracket x \right\foo',
      r'\left\llbracket x \middle\foo y \right\rrbracket',
      r'\Bigl\unknown',
    ]) {
      expect(normalizeCourseLatex(bad), bad, reason: bad);
    }
  });

  test('标准定界符 \\Bigl/\\left 不被误剥离', () {
    expect(normalizeCourseLatex(r'\Bigl( x \Bigr)'), r'\Bigl( x \Bigr)');
    expect(
      normalizeCourseLatex(r'\left( x \middle| y \right)'),
      r'\left( x \middle| y \right)',
    );
  });

  test('Math.tex 预览无 parseError', () {
    const previewFormulas = [
      r'k\llbracket X\rrbracket',
      r'\llangle u, v \rrangle',
      r'\left\llbracket \frac{k+1}{2} \right\rrbracket_t^2',
      r'\left\llangle u \middle\Vert v \right\rrangle_2^2',
      r'\left\llbracket 0, \frac{n}{2} \right)',
      r'\left\llbracket \frac{a}{b} \right.',
      r'\left\ulcorner \varphi \right\urcorner',
      r'\left\llcorner \psi \right\lrcorner',
      r'\Bigl{\llbracket} x \Bigr{\rrbracket}_k^2',
      r'\llbracket S_1 ; \text{──} ; S_2 \rrbracket',
    ];
    for (final formula in previewFormulas) {
      final prepared = prepareFormulaForPreview(formula);
      expect(
        Math.tex(prepared).parseError,
        isNull,
        reason: '$formula -> $prepared',
      );
    }
  });

  test('病态未闭合 \\left( 保持线性时间', () {
    final watch = Stopwatch()..start();
    final input = '${r'\left(' * 2000}${r'\left\llbracket x \right)'}';
    final out = normalizeCourseLatex(input);
    watch.stop();
    expect(out, endsWith(r'{{\llbracket} x {)}}'));
    expect(watch.elapsedMilliseconds, lessThan(500));
  });

  test('空 \\middle. 不粘连控制词与后续字母', () {
    const formula = r'\left\llbracket\alpha\middle.x\right\rrbracket';
    expect(prepareHandwritingText('\$$formula\$'), '〚αx〛');
    final prepared = prepareFormulaForPreview(formula);
    expect(Math.tex(prepared).parseError, isNull, reason: prepared);
  });

  test('花括号内错层 \\middle 使外层 \\left 失效且不被剥离', () {
    for (final sample in [
      r'\left\llbracket {\middle|} \right\rrbracket',
      r'\left\llbracket {\middle\foo} \right\rrbracket',
    ]) {
      expect(normalizeCourseLatex(sample), sample, reason: sample);
      expect(prepareHandwritingText('\$$sample\$'), '\$$sample\$');
    }
  });

  test('bareDelimiterEnd 与裸行支持花括号闭合定界符并拒绝未闭合花括号', () {
    const bare = r'\left\llbracket x \right{\rrbracket}';
    expect(bareDelimiterEnd(bare, 0), bare.length);
    expect(prepareHandwritingText(bare), '〚x〛');
    const escaped = r'\left( x \right{\}}';
    expect(bareDelimiterEnd(escaped, 0), escaped.length);
    const unclosed = r'\left\llbracket x \right{\rrbracket';
    expect(bareDelimiterEnd(unclosed, 0), 0);
  });

  test('深层嵌套、反斜杠换行与 CRLF \\verb 边界安全', () {
    final deep =
        '${r'\left\llbracket ' * 70}x${r' \right\rrbracket' * 70}';
    expect(() => normalizeCourseLatex(deep), returnsNormally);
    expect(
      normalizeCourseLatex('\\left\\\n\\llbracket x \\right\\rrbracket'),
      '\\left\\\n\\llbracket x \\right\\rrbracket',
    );
    const crlfVerb = '\\verb|\\left\\llbracket x \\right\\rrbracket|\r\n'
        '\\left\\llbracket x \\right\\rrbracket';
    expect(
      normalizeCourseLatex(crlfVerb),
      '\\verb|\\left\\llbracket x \\right\\rrbracket|\r\n'
      '{{\\llbracket} x {\\rrbracket}}',
    );
    expect(
      prepareHandwritingText(
        '\\verb|\\llbracket|\r\n\$k\\llbracket X\\rrbracket\$',
      ),
      '${encodePreparedCode(r'\llbracket')}\nk〚X〛',
    );
    const crVerb =
        '\\verb*|\\llbracket\r\\left\\llbracket x \\right\\rrbracket';
    expect(
      normalizeCourseLatex(crVerb),
      '\\verb*|\\llbracket\r{{\\llbracket} x {\\rrbracket}}',
    );
  });
}
