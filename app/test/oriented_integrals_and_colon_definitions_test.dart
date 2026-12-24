import 'package:flutter/material.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

void main() {
  const macroCases = <String, String>{
    // Oriented contour & higher-fold multiple integrals (6)
    r'$\ointclockwise_C f(z)\,dz$': '∲_(C)f(z) dz',
    r'$\varointclockwise_C f(z)\,dz$': '∲_(C)f(z) dz',
    r'$\varointclockwise\limits_C f(z)\,dz$': '⟦ stack: ∲ ; below=C ⟧f(z) dz',
    r'$\varointclockwise f(z)\,dz$': '∲f(z) dz',
    r'$\ointctrclockwise_{\partial D}^2 f(z)\,dz$': '∳_(∂D)²f(z) dz',
    r'$\varointctrclockwise_C g(z)\,dz$': '∳_(C)g(z) dz',
    r'$\iiiint_\Omega \mathcal{L}\,d^4x$': '⨌_(Ω)ℒ d⁴x',
    r'$\iiiint\limits_\Omega f\,d^4x$': '⟦ stack: ⨌ ; below=Ω ⟧f d⁴x',
    r'$\iiiint f\,d^4x$': '⨌f d⁴x',
    r'$\idotsint_D f\,dx$': '∫···∫_(D)f dx',
    r'$\idotsint\limits_D f\,dx$': '∫···∫_(D)f dx',
    r'$\idotsint f\,dx$': '∫···∫f dx',
    // Colon definitions & approximations (10)
    r'$u \coloneq v$': 'u≔v',
    r'$u \eqcolon v$': 'u≕v',
    r'$u \Coloneqq v$': 'u∷=v',
    r'$u \Coloneq v$': 'u∷=v',
    r'$u \Eqqcolon v$': 'u=∷v',
    r'$u \Eqcolon v$': 'u=∷v',
    r'$u \colonapprox v$': 'u:≈v',
    r'$u \Colonapprox v$': 'u∷≈v',
    r'$u \colonsim v$': 'u:~v',
    r'$u \Colonsim v$': 'u∷~v',
    // Correspondences, crowned equalities, morphism pair & rising dots (9)
    r'$a \corresponds b$': 'a≙b',
    r'$a \wedgeq b$': 'a≙b',
    r'$a \veeeq b$': 'a≚b',
    r'$u \stareq v$': 'u≛v',
    r'$g \eqdef f \circ h$': 'g≜f∘h',
    r'$X \origof Y$': 'X⊶Y',
    r'$Y \imageof X$': 'Y⊷X',
    r'$\iddots$': '⋰',
    r'$\adots$': '⋰',
  };

  test('25 个扩展宏在多种定界符、环境、overset 与裸行下正确转写且幂等', () {
    for (final entry in macroCases.entries) {
      final inner = entry.key.substring(1, entry.key.length - 1);
      for (final (open, close) in [
        (r'$', r'$'),
        (r'$$', r'$$'),
        (r'\(', r'\)'),
        (r'\[', r'\]'),
      ]) {
        final out = prepareHandwritingText('$open$inner$close');
        expect(out, entry.value, reason: '$open$inner$close');
        expect(prepareHandwritingText(out), out, reason: 'idempotent $out');
        expect(findUnconvertedTexSpans(out), isEmpty, reason: 'leftover $out');
      }
    }

    // Matrix, cases, aligned
    final matrix = prepareHandwritingText(
      r'$\begin{pmatrix} 1 & 0 & \iddots \\ 0 & 1 & 0 \\ \adots & 0 & 1 \end{pmatrix}$',
    );
    expect(matrix, '⟦ pmatrix: 1  0  ⋰ ; 0  1  0 ; ⋰  0  1 ⟧');
    expect(prepareHandwritingText(matrix), matrix);

    final cases = prepareHandwritingText(
      r'$\begin{cases} u \coloneq 1, & x > 0 \\ u \eqdef 0, & x \le 0 \end{cases}$',
    );
    expect(cases, '⟦ cases: u≔1,  x>0 ; u≜0,  x≤0 ⟧');
    expect(prepareHandwritingText(cases), cases);

    final aligned = prepareHandwritingText(
      r'\begin{aligned} L &\Coloneqq K - V \\ \hat{H}\psi &\corresponds E\psi \end{aligned}',
    );
    expect(aligned, 'L∷=K-V\nĤψ≙Eψ');
    expect(prepareHandwritingText(aligned), aligned);

    // Unbraced \overset (skip second-pass re-parse for parenthesized bases on origin/main; fixed separately in PR #218)
    for (final (input, expected, checkSecondPass) in [
      (r'$\overset{?}\varointclockwise$', '⟦ stack: ∲ ; above=? ⟧', true),
      (r'$\overset{?}\coloneq$', '⟦ stack: ≔ ; above=? ⟧', true),
      (r'$\overset{?}\Coloneqq$', '⟦ stack: "∷=" ; above=? ⟧', true),
      (r'$\overset{?}\corresponds$', '⟦ stack: ≙ ; above=? ⟧', true),
      (r'$\overset{?}\iiiint$', '⟦ stack: ⨌ ; above=? ⟧', true),
    ]) {
      final out = prepareHandwritingText(input);
      expect(out, expected, reason: input);
      if (checkSecondPass) {
        expect(prepareHandwritingText(out), out);
      }
      expect(findUnconvertedTexSpans(out), isEmpty);
    }

    // \stst 标准态符号（纸张使用 ⦵，预览回退 \ominus）
    expect(prepareHandwritingText(r'$H^\stst$'), 'H^(⦵)');
    expect(prepareFormulaForPreview(r'H^\stst'), r'H^{\ominus}');

    // Bare mixed prose lines (preserve prose space after bare converted operator tokens)
    for (final (input, expected) in [
      (r'环路 \varointclockwise_C f(z)\,dz', '环路 ∲_(C) f(z) dz'),
      (
        r'边界 \varointclockwise\limits_C f(z)\,dz',
        '边界 ⟦ stack: ∲ ; below=C ⟧ f(z) dz',
      ),
      (
        r'柯西 \ointctrclockwise_{\partial D}^2 f(z)\,dz',
        '柯西 ∳_(∂D)² f(z) dz',
      ),
      (r'四重 \iiiint_\Omega f\,d^4x', '四重 ⨌_(Ω) f d⁴x'),
      (r'多重 \idotsint\limits_D f\,dx', '多重 ∫···∫_(D) f dx'),
      (r'定义 u \coloneq v，且 a \Coloneqq b', '定义 u ≔ v，且 a ∷= b'),
      (r'对应 \hat{H} \corresponds E', '对应 Ĥ ≙ E'),
    ]) {
      final out = prepareHandwritingText(input);
      expect(out, expected, reason: input);
      expect(prepareHandwritingText(out), out);
      expect(findUnconvertedTexSpans(out), isEmpty, reason: 'leftover $out');
    }
  });

  test('保护文本命令、verb、CRLF 换行、邻接字母与长词前缀', () {
    for (final entry in {
      r'\text{keep {\coloneq} and \varointclockwise}':
          r'\text{keep {\coloneq} and \varointclockwise}',
      r'\textrm{\iddots \origof}': r'\textrm{\iddots \origof}',
      r'\texttt{\Coloneqq \corresponds}': r'\texttt{\Coloneqq \corresponds}',
      r'\mbox{\eqdef \stareq}': r'\text{\eqdef \stareq}',
      r'\fbox{\iiiint \idotsint}': r'\fbox{\iiiint \idotsint}',
      r'\textnormal{\coloneq}': r'\textnormal{\coloneq}',
      r'\textsf{\corresponds}': r'\textsf{\corresponds}',
      r'\textup{\Coloneqq}': r'\textup{\Coloneqq}',
      r'\textmd{\eqcolon}': r'\textmd{\eqcolon}',
      r'\hbox{\iddots}': r'\text{\iddots}',
    }.entries) {
      expect(normalizeCourseLatex(entry.key), entry.value, reason: entry.key);
      expect(prepareHandwritingText('\$${entry.key}\$'), isNot(contains('≔')));
      expect(prepareHandwritingText('\$${entry.key}\$'), isNot(contains('∲')));
    }

    for (final verb in [
      r'\verb|\varointclockwise \coloneq|',
      r'\verb*|a \iddots b|',
      r'\verb*a\coloneq a',
    ]) {
      expect(normalizeCourseLatex(verb), verb, reason: verb);
    }
    expect(prepareHandwritingText(r'$a \minuscolon b$'), 'a∹b');
    expect(
      normalizeCourseLatex('\\verb|\\coloneq|\r\n\\coloneq'),
      '\\verb|\\coloneq|\r\n{\\coloneqq}',
    );
    expect(
      normalizeCourseLatex('\\verb|\\coloneq|\r\\coloneq'),
      '\\verb|\\coloneq|\r{\\coloneqq}',
    );
    expect(
      normalizeCourseLatex('\\verb|\\coloneq|\n\\coloneq'),
      '\\verb|\\coloneq|\n{\\coloneqq}',
    );
    expect(
      normalizeCourseLatex('\\verb|\\coloneq\r\n\\coloneq'),
      '\\verb|\\coloneq\r\n{\\coloneqq}',
    );
    expect(
      normalizeCourseLatex('\\verb|\\coloneq\r\\coloneq'),
      '\\verb|\\coloneq\r{\\coloneqq}',
    );
    expect(
      normalizeCourseLatex('\\verb|\\coloneq\n\\coloneq'),
      '\\verb|\\coloneq\n{\\coloneqq}',
    );

    // Adjacent ASCII letters stay separate and longer control words stay untouched
    expect(prepareHandwritingText(r'$\coloneq x$'), '≔x');
    expect(prepareHandwritingText(r'$\corresponds y$'), '≙y');
    expect(prepareHandwritingText(r'$\iddots z$'), '⋰z');
    expect(prepareHandwritingText(r'$\varointclockwise f(z)$'), '∲f(z)');
    expect(normalizeCourseLatex(r'\coloneqq \colonequals'), r'\coloneqq \colonequals');
    expect(normalizeCourseLatex(r'\ointclockwisefoo'), r'\ointclockwisefoo');
  });

  testWidgets('Math.tex 预览组件可正常渲染三类扩展宏', (tester) async {
    final errors = <String>[];
    final formulas = [
      r'\varointclockwise_C f(z)\,dz + \ointctrclockwise\limits_{\partial D} g(z)\,dz',
      r'\iiiint_\Omega \mathcal{L}\,d^4x + \idotsint_D f\,dx',
      r'u \coloneq v,\; a \Coloneqq b,\; c \Eqqcolon d,\; \tilde{f} \colonapprox f_0,\; a_n \colonsim b_n',
      r'\hat{H}\psi \corresponds E\psi,\; u \stareq v,\; g \eqdef f,\; X \origof Y \imageof X',
      r'\begin{pmatrix} 1 & 0 & \iddots \\ 0 & 1 & 0 \\ \adots & 0 & 1 \end{pmatrix}',
    ];
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              for (final f in formulas)
                Math.tex(
                  prepareFormulaForPreview(f),
                  onErrorFallback: (err) {
                    errors.add('$f: $err');
                    return Text('ERR: $err');
                  },
                ),
            ],
          ),
        ),
      ),
    );
    expect(errors, isEmpty);
  });
}
