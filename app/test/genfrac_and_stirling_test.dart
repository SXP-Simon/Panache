import 'package:flutter/material.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  group('斯特林数、二项式兼容与无分数线堆叠', () {
    const cases = <String, String>{
      r'${n \brace k}$': '⟦ binom[brace]: n ; k ⟧',
      r'$\genfrac{\{}{\}}{0pt}{}{n}{k}$': '⟦ binom[brace]: n ; k ⟧',
      r'$\genfrac{\lbrace}{\rbrace}{0pt}{0}{n}{k}$': '⟦ binom[brace]: n ; k ⟧',
      r'\genfrac{\{}{\}}{0pt}{}{n}{k}': '⟦ binom[brace]: n ; k ⟧',
      r'${n \brack k}$': '⟦ binom[bracket]: n ; k ⟧',
      r'$\genfrac{[}{]}{0pt}{}{n}{k}$': '⟦ binom[bracket]: n ; k ⟧',
      r'$\genfrac{\lbrack}{\rbrack}{0pt}{1}{n}{k}$': '⟦ binom[bracket]: n ; k ⟧',
      r'$\genfrac\{ \} {0pt} {} n k$': '⟦ binom[brace]: n ; k ⟧',
      r'$\genfrac{(}{)}{0pt}{}{n}{k}$': '⟦ binom: n ; k ⟧',
      r'$\genfrac{(}{)}{0pt}{0}{n}{k}$': '⟦ binom: n ; k ⟧',
      r'${n \choose k}$': '⟦ binom: n ; k ⟧',
      r'$\binom{n}{k}$': '⟦ binom: n ; k ⟧',
      r'${n \atop k}$': '⟦ binom[none]: n ; k ⟧',
      r'$\genfrac{}{}{0pt}{}{n}{k}$': '⟦ binom[none]: n ; k ⟧',
      r'$\genfrac{.}{.}{0pt}{}{n}{k}$': '⟦ binom[none]: n ; k ⟧',
      r'$\sum_{0\le i\le m \atop 0<j<n} P(i,j)$': '∑_(0≤i≤m, 0<j<n)P(i,j)',
      r'$\sum_{\genfrac{}{}{0pt}{2}{1\le i\le n}{i\text{ odd}}} a_i$':
          '∑_(1≤i≤n, i odd)aᵢ',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      test(input, () {
        expect(convertLatex(input), expected);
      });
    }
  });

  group('广义分式、勒让德符号、定界符、转义与斜线边界', () {
    const cases = <String, String>{
      r'$\genfrac{(}{)}{}{}{a}{p}$': '((a)/(p))',
      r'$\genfrac{[}{]}{0.6pt}{0}{a}{b}$': '[(a)/(b)]',
      r'$\genfrac{}{}{}{}{a}{b}$': '(a)/(b)',
      r'$\genfrac{}{}{1pt}{1}{a}{b}$': '(a)/(b)',
      r'$\genfrac{|}{|}{0pt}{}{n}{k}$': '⟦ binom[bar]: n ; k ⟧',
      r'$\genfrac{\|}{\|}{0pt}{}{n}{k}$': '⟦ binom[dbar]: n ; k ⟧',
      r'$\genfrac{\langle}{\rangle}{0pt}{}{n}{k}$': '⟦ binom[angle]: n ; k ⟧',
      r'$\genfrac{\lfloor}{\rfloor}{0pt}{}{n}{k}$': '⟦ binom[floor]: n ; k ⟧',
      r'$\genfrac{\{ }{.}{0pt}{}{n}{k}$': '⟦ binom[brace,none]: n ; k ⟧',
      r'$\genfrac{\{}{\}}{0pt}{}{a;b}{c|d}$': '⟦ binom[brace]: "a;b" ; c|d ⟧',
      r'$1/{n \brace k}$': '1/⟦ binom[brace]: n ; k ⟧',
      r'${n \brace k}/\frac{a}{b}$': '⟦ binom[brace]: n ; k ⟧/((a)/(b))',
      r'1/\genfrac{\{}{\}}{0pt}{}{n}{k}': '1/⟦ binom[brace]: n ; k ⟧',
      r'1/\genfrac{}{}{}{}{a}{b}': '1/((a)/(b))',
      r'$\genfrac{\{}{\}}{0pt}{}{\genfrac{[}{]}{0pt}{}{n}{m}}{k}$':
          '⟦ binom[brace]: ⟦ binom[bracket]: n ; m ⟧ ; k ⟧',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      test(input, () {
        expect(convertLatex(input), expected);
      });
    }
  });

  test('保护字面量并安全回退非法参数与空上下项', () {
    // origin/main protects \verb inside normalizeCourseLatex (bare \verb lives in PR #225);
    // normalizeCourseLatex also strictly rejects style values outside 0..3 even though
    // flutter_math_fork's toMathStyle silently falls back on out-of-range digits.
    expect(
      normalizeCourseLatex(r'\verb|\genfrac{\{}{\}}{0pt}{}{n}{k}|'),
      r'\verb|\genfrac{\{}{\}}{0pt}{}{n}{k}|',
    );
    expect(
      normalizeCourseLatex(r'\genfrac{(}{)}{0pt}{9}{a}{b}'),
      r'\genfrac{(}{)}{0pt}{9}{a}{b}',
    );
    expect(
      normalizeCourseLatex(r'\genfrac{\{}{\}}{0pt}{}{\verb|\ce{H2O}|}{k}'),
      r'{{{\verb|\ce{H2O}|} \brace {k}}}',
    );
    expect(
      convertLatex(r'$\genfrac{\{}{\}}{0pt}{}{\verb|}|}{k}$'),
      '⟦ binom[brace]: "}" ; k ⟧',
    );
    // Regression: infix operators inside \genfrac numer/denom, \vert/\Vert, bare [ ].
    expect(
      convertLatex(r'$\genfrac{\{}{\}}{0pt}{}{a \over b}{c}$'),
      '⟦ binom[brace]: (a)/(b) ; c ⟧',
    );
    expect(
      convertLatex(r'$\genfrac{}{}{0pt}{}{a}{b \atop c}$'),
      '⟦ binom[none]: a ; ⟦ binom[none]: b ; c ⟧ ⟧',
    );
    expect(
      convertLatex(r'$\genfrac{\vert}{\vert}{0pt}{}{n}{k}$'),
      '⟦ binom[bar]: n ; k ⟧',
    );
    expect(
      convertLatex(r'$\genfrac{\Vert}{\Vert}{0pt}{}{n}{k}$'),
      '⟦ binom[dbar]: n ; k ⟧',
    );
    expect(
      convertLatex(r'$\genfrac [ ] {0pt} {} n k$'),
      '⟦ binom[bracket]: n ; k ⟧',
    );
    // Regression: outer cases/pmatrix/script modes must not leak into _styledBinomial operands.
    expect(
      convertLatex(
        r'$\begin{cases} \genfrac{\{}{\}}{0pt}{}{\begin{matrix}1\\2\end{matrix}}{k} & x>0 \\ 0 & x\le 0 \end{cases}$',
      ),
      isNot(contains('cases: 1 ; 2')),
    );
    expect(
      convertLatex(
        r'$\begin{pmatrix} \genfrac{\{}{\}}{0pt}{}{\begin{matrix}1\\2\end{matrix}}{k} & 0 \end{pmatrix}$',
      ),
      contains('⟦ matrix: 1 ; 2 ⟧'),
    );
    expect(
      convertLatex(
        r'$\sum_{\genfrac{\{}{\}}{0pt}{}{\genfrac{}{}{0pt}{}{a}{b}}{k}} x$',
      ),
      contains('binom[none]: a ; b'),
    );
    const unchanged = [
      r'\texttt{\genfrac{\{}{\}}{0pt}{}{n}{k}}',
      r'${ \brace k}$',
      r'${n \brack }$',
      r'${ \atop k}$',
      r'$\genfrac{\{}{\}}{0pt}{}{}{k}$',
      r'$\genfrac{(}{)}{-1pt}{}{a}{b}$',
      r'$\genfrac{(}{)}{abc}{}{a}{b}$',
      r'$\genfrac{(}{)}{0}{}{a}{b}$',
      r'$\genfrac{\foo}{\bar}{0pt}{}{a}{b}$',
      r'$\genfrac{\{}{\}}{0pt}{}{n}$',
    ];
    for (final input in unchanged) {
      expect(convertLatex(input), input, reason: input);
    }
    expect(
      normalizeCourseLatex('\\genfrac{(}{)}{${'9' * 400}pt}{}{a}{b}'),
      '\\genfrac{(}{)}{${'9' * 400}pt}{}{a}{b}',
    );

    // Full pipeline sanity: Chinese heading with 顿号 and Stirling recurrence.
    const doc = r'''
组合数学（斯特林数与勒让德符号）：
1. 递推：$S(n,k) = \genfrac{\{}{\}}{0pt}{}{n}{k} = k\genfrac{\{}{\}}{0pt}{}{n-1}{k} + \genfrac{\{}{\}}{0pt}{}{n-1}{k-1}$
2. 无符号：${n \brack k} = (n-1){n-1 \brack k} + {n-1 \brack k-1}$
3. 勒让德：$\genfrac{(}{)}{}{}{a}{p} \equiv a^{(p-1)/2} \pmod p$
''';
    final out = prepareHandwritingText(doc);
    expect(out, contains('⟦ binom[brace]: n ; k ⟧'));
    expect(out, contains('⟦ binom[bracket]: n ; k ⟧'));
    expect(out, contains('((a)/(p))'));
    expect(out, isNot(contains(r'\genfrac')));
    expect(out, isNot(contains(r'\brace')));
    expect(out, isNot(contains(r'\brack')));
  });

  testWidgets('Math.tex 预览兼容规范化后的 \\genfrac', (tester) async {
    const formulas = [
      r'\genfrac{(}{)}{}{}{a}{p}',
      r'\genfrac{\{}{\}}{0pt}{}{n}{k}',
      r'\genfrac{[}{]}{0pt}{0}{n}{k}',
      r'\genfrac{}{}{0pt}{}{a}{b}',
      r'\genfrac{\langle}{\rangle}{0pt}{}{n}{k}',
      r'\genfrac{\{}{\}}{0pt}{}{a \over b}{c}',
      r'\genfrac{}{}{0pt}{}{a}{b \atop c}',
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
