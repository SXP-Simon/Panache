import 'package:flutter/material.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  group('amsmath 扩展极限算子', () {
    const cases = <String, String>{
      r'$\varliminf_{n\to\infty} x_n$': '(lim)\u0332_(n→∞)xₙ',
      r'$\varlimsup_{n\to\infty} x_n$': '(lim)\u0304_(n→∞)xₙ',
      r'$$\varliminf_{n\to\infty} x_n \le \varlimsup_{n\to\infty} x_n$$':
          '(lim)\u0332_(n→∞)xₙ≤(lim)\u0304_(n→∞)xₙ',
      r'$\varliminf x_n$': '(lim)\u0332xₙ',
      r'$\varlimsup\limits_{n\to\infty} x_n$':
          '⟦ stack: (lim)\u0304 ; below=n→∞ ⟧xₙ',
      r'$\varliminf\nolimits_{n\to\infty} x_n$': '(lim)\u0332_(n→∞)xₙ',
      r'$\varliminf\limits_{n}^{2}$':
          '⟦ stack: (lim)\u0332 ; above=2 ; below=n ⟧',
      r'$\varinjlim\limits_{i\in I} M_i$':
          '⟦ stack: ⟦ stack: lim ; below=→ ⟧ ; below=i∈I ⟧Mᵢ',
      r'$\varinjlim\limits_{i}^{2}$':
          '⟦ stack: ⟦ stack: lim ; below=→ ⟧ ; above=2 ; below=i ⟧',
      r'$\varinjlim_{i} M_i$': '⟦ stack: lim ; below=→ ⟧ᵢMᵢ',
      r'$\varprojlim_{n} G_n$': '⟦ stack: lim ; below=← ⟧ₙGₙ',
      r'$$\varinjlim_{i\in I} M_i$$': '⟦ stack: lim ; below=→ ⟧_(i∈I)Mᵢ',
      r'$\varprojlim \mathbb{Z}/p^n\mathbb{Z}$': '⟦ stack: lim ; below=← ⟧ℤ/pⁿℤ',
      r'$\injlim_{i} M_i$': 'inj limᵢMᵢ',
      r'$\projlim_{n} G_n$': 'proj limₙGₙ',
      r'\varliminf_{n\to\infty} x_n': '(lim)\u0332_(n→∞)xₙ',
      r'$\frac{1}{\varliminf_{n\to\infty} a_n}$': '(1)/((lim)\u0332_(n→∞)aₙ)',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      test(input, () {
        expect(convertLatex(input), expected);
      });
    }
  });

  group(r'\mathscr 花体大写字母与 Unicode 展开兼容', () {
    const cases = <String, String>{
      r'$\mathscr{L}\{f(t)\} = F(s)$': 'ℒ{f(t)}=F(s)',
      r'$\mathscr{F}\{g\}(\xi)$': 'ℱ{g}(ξ)',
      r'$\mathscr{H}_1$': 'ℋ₁',
      r'$\mathscr{B}(\mathbb{R})$': 'ℬ(ℝ)',
      r'$\mathscr{P}(X)$': '𝒫(X)',
      r'$\mathscr{S}(\mathbb{R}^n)$': '𝒮(ℝⁿ)',
      r'\mathscr{L}\{f(t)\}': 'ℒ{f(t)}',
      r'拉普拉斯变换 \mathscr{L}\{f(t)\} = F(s)': '拉普拉斯变换 ℒ{f(t)} = F(s)',
      r'空间 \mathscr{H}_1': '空间 ℋ₁',
      r'$ℬℰℱℋℐℒℳℛ$': 'ℬℰℱℋℐℒℳℛ',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      test(input, () {
        expect(convertLatex(input), expected);
      });
    }

    test('全部 26 个 \\mathscr 大写字母均可转换', () {
      for (var code = 65; code <= 90; code++) {
        final letter = String.fromCharCode(code);
        final out = convertLatex(r'$\mathscr{' + letter + r'}$');
        expect(out, isNot(contains(r'\mathscr')), reason: letter);
      }
      final all = String.fromCharCodes(List.generate(26, (i) => 65 + i));
      final rendered = convertLatex(r'$\mathscr{' + all + r'}$');
      expect(rendered, '𝒜ℬ𝒞𝒟ℰℱ𝒢ℋℐ𝒥𝒦ℒℳ𝒩𝒪𝒫𝒬ℛ𝒮𝒯𝒰𝒱𝒲𝒳𝒴𝒵');
    });
  });

  test('保护字面量、长前缀边界与小写 \\mathscr 回退', () {
    expect(
      normalizeCourseLatex(r'\verb|\varliminf \varinjlim \injlim|'),
      r'\verb|\varliminf \varinjlim \injlim|',
    );
    expect(
      normalizeCourseLatex(r'\verb*|\varliminf|'),
      r'\verb*|\varliminf|',
    );
    expect(
      normalizeCourseLatex(r'\text{\varliminf} \varliminf_n'),
      r'\text{\varliminf} \mathop{\underline{\mathrm{lim}}}_n',
    );
    expect(
      convertLatex(r'$\text{\varliminf \varlimsup}$'),
      r'$\text{\varliminf \varlimsup}$',
    );
    expect(convertLatex(r'$\varliminfo$'), r'$\varliminfo$');
    expect(convertLatex(r'$\mathscr{l}$'), r'$\mathscr{l}$');
    expect(convertLatex(r'$\mathscr{ab}$'), r'$\mathscr{ab}$');

    // Full pipeline check.
    const doc = r'''
实分析与同调代数：
$\varliminf_{n\to\infty} E_n \subset \varlimsup_{n\to\infty} E_n$，
$\varinjlim_{i} M_i$，$\varprojlim_{n} \mathbb{Z}/p^n\mathbb{Z}$，
$\mathscr{L}\{f(t)\} = F(s)$。
''';
    final out = prepareHandwritingText(doc);
    expect(
      out,
      '实分析与同调代数：\n'
      '(lim)\u0332_(n→∞)Eₙ⊂(lim)\u0304_(n→∞)Eₙ，\n'
      '⟦ stack: lim ; below=→ ⟧ᵢMᵢ，⟦ stack: lim ; below=← ⟧ₙℤ/pⁿℤ，\n'
      'ℒ{f(t)}=F(s)。',
    );

    // Regression: deep nested \overset stays polynomial (O(depth) per check, O(depth^2) total).
    var nested = 'x';
    for (var i = 0; i < 24; i++) {
      nested = '\\overset{1}{$nested}';
    }
    final sw = Stopwatch()..start();
    final nestedOut = convertLatex('\$$nested\$');
    sw.stop();
    expect(nestedOut, contains('x'));
    expect(nestedOut, isNot(contains(r'\overset')));
    expect(sw.elapsedMilliseconds, lessThan(500));
  });

  testWidgets('Math.tex 预览兼容扩展极限算子与 \\mathscr', (tester) async {
    const formulas = [
      r'\varliminf_{n\to\infty} x_n',
      r'\varlimsup_{n\to\infty} x_n',
      r'\injlim_i M_i',
      r'\projlim_n G_n',
      r'\varinjlim_i M_i',
      r'\varprojlim_n G_n',
      r'\mathscr{L}\{f(t)\}',
    ];
    for (final raw in formulas) {
      var fellBack = false;
      final prepared = prepareFormulaForPreview(raw);
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: Math.tex(
                prepared,
                onErrorFallback: (_) {
                  fellBack = true;
                  return Text('FALLBACK:$raw');
                },
              ),
            ),
          ),
        ),
      );
      expect(fellBack, isFalse, reason: '$raw -> $prepared');
    }
  });
}
