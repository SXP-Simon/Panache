import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  String prepare(String source) =>
      prepareHandwritingText(source, packages: builtInTexPackages());

  test('定界 smallmatrix 系列在行内、块级与裸环境中转为对应矩阵结构', () {
    expect(
      convertLatex(r'$\begin{psmallmatrix} 1 & -1 \\ 0 & 2 \end{psmallmatrix}$'),
      '⟦ pmatrix: 1  -1 ; 0  2 ⟧',
    );
    expect(
      convertLatex(r'$\begin{bsmallmatrix} a & b \\ c & d \end{bsmallmatrix}$'),
      '⟦ bmatrix: a  b ; c  d ⟧',
    );
    expect(
      convertLatex(r'$\begin{Bsmallmatrix} a & b \\ c & d \end{Bsmallmatrix}$'),
      '⟦ Bmatrix: a  b ; c  d ⟧',
    );
    expect(
      convertLatex(r'$\begin{vsmallmatrix} a & b \\ c & d \end{vsmallmatrix}$'),
      '⟦ vmatrix: a  b ; c  d ⟧',
    );
    expect(
      convertLatex(r'$\begin{Vsmallmatrix} a & b \\ c & d \end{Vsmallmatrix}$'),
      '⟦ Vmatrix: a  b ; c  d ⟧',
    );
    expect(
      convertLatex(r'$\begin{smallmatrix} 1 & 2 \\ 3 & 4 \end{smallmatrix}$'),
      '⟦ matrix: 1  2 ; 3  4 ⟧',
    );
    expect(
      convertLatex(r'\begin{psmallmatrix}1&2\\3&4\end{psmallmatrix}'),
      '⟦ pmatrix: 1  2 ; 3  4 ⟧',
    );
    expect(
      convertLatex(r'\[\begin{bsmallmatrix}[a,b] & [c,d]\end{bsmallmatrix}\]'),
      '⟦ bmatrix: [a,b]  [c,d] ⟧',
    );
  });

  test('带可选列对齐参数的星号矩阵与 smallmatrix* 正确转换并拒绝非法对齐', () {
    for (final (env, kind) in [
      ('matrix*', 'matrix'),
      ('pmatrix*', 'pmatrix'),
      ('bmatrix*', 'bmatrix'),
      ('Bmatrix*', 'Bmatrix'),
      ('vmatrix*', 'vmatrix'),
      ('Vmatrix*', 'Vmatrix'),
      ('smallmatrix*', 'matrix'),
      ('psmallmatrix*', 'pmatrix'),
      ('bsmallmatrix*', 'bmatrix'),
      ('Bsmallmatrix*', 'Bmatrix'),
      ('vsmallmatrix*', 'vmatrix'),
      ('Vsmallmatrix*', 'Vmatrix'),
    ]) {
      for (final align in ['', '[l]', '[c]', '[r]']) {
        expect(
          convertLatex('\\begin{$env}$align 1 & -2 \\\\ -3 & 4 \\end{$env}'),
          '⟦ $kind: 1  -2 ; -3  4 ⟧',
          reason: '$env$align',
        );
      }
    }
    expect(
      prepare(r'\\[\begin{bmatrix*}[r]1&-2\\\\-3&4\end{bmatrix*}\\]'),
      '⟦ bmatrix: 1  -2 ; -3  4 ⟧',
    );
    for (final invalid in [
      r'\begin{bmatrix*}[cc] 1 & 2 \end{bmatrix*}',
      r'\begin{bmatrix*}[x] 1 & 2 \end{bmatrix*}',
      r'\begin{bmatrix*} 1 & 2 \end{bmatrix}',
    ]) {
      expect(convertLatex(invalid), invalid, reason: invalid);
    }
  });

  test('cases* 与 dcases* 保留文本条件列并支持内嵌公式与嵌套矩阵', () {
    expect(
      prepare(
        r'$\begin{dcases*} x^2 & if $x \ge 0$ \\ -x & otherwise \end{dcases*}$',
      ),
      '⟦ cases: x²  if x≥0 ; -x  otherwise ⟧',
    );
    expect(
      prepare(
        r'\[\begin{cases*} \frac{1}{x} & 当 $x \neq 0$ 时 \\ 0 & 当 \(x = 0\) 时 \end{cases*}\]',
      ),
      '⟦ cases: (1)/(x)  当 x≠0 时 ; 0  当 x=0 时 ⟧',
    );
    expect(
      convertLatex(r'\[\begin{cases*} x & 当 x \ge 0 时 \\ 0 & 其他 \end{cases*}\]'),
      '⟦ cases: x  当 x≥0 时 ; 0  其他 ⟧',
    );
    expect(
      convertLatex(
        r'\[\begin{cases*} \begin{pmatrix}1 & 0 \\ 0 & 1\end{pmatrix} & 单位阵 \\ 0 & 否则 \end{cases*}\]',
      ),
      '⟦ cases: "⟦ pmatrix: 1  0 ; 0  1 ⟧"  单位阵 ; 0  否则 ⟧',
    );
    expect(
      convertLatex(r'\[\begin{cases*} x & \text{A & B} \end{cases*}\]'),
      r'⟦ cases: x  A & B ⟧',
    );
    expect(
      convertLatex(r'\[\begin{cases*} x & \verb|a & b| \\ y & ok \end{cases*}\]'),
      '⟦ cases: x  a & b ; y  ok ⟧',
    );
    expect(
      prepare(r'\[\begin{cases*} x & \text{cost \$5} \\ y & ok \end{cases*}\]'),
      r'⟦ cases: x  cost $5 ; y  ok ⟧',
    );
    expect(
      prepare(r'\[\begin{cases*} x & \text{cost $5} \\ y & ok \end{cases*}\]'),
      r'\[\begin{cases*} x & \text{cost $5} \\ y & ok \end{cases*}\]',
    );
    expect(
      convertLatex(r'\[\begin{cases*} a & x>0 \\ [0, 1] & x\le 0 \end{cases*}\]'),
      '⟦ cases: a  x>0 ; [0,1]  x≤0 ⟧',
    );
    expect(
      convertLatex(r'\[\begin{cases*} a & x>0 \\[2pt] b & x\le 0 \end{cases*}\]'),
      '⟦ cases: a  x>0 ; b  x≤0 ⟧',
    );
    expect(
      convertLatex(r'\[\begin{cases*} x & 若 \(a\\) b\) \end{cases*}\]'),
      isNot(contains(r'\begin{cases*}')),
    );
    expect(
      convertLatex(r'$$\text{当 $x > 0$ 时} + 1$$'),
      '当 x>0 时+1',
    );
    const threeCols = r'\begin{cases*} a & b & c \end{cases*}';
    expect(convertLatex(threeCols), threeCols);
    // Malformed unclosed brace inside single dollar must still close at first $.
    expect(prepare(r'$a + {b$ 和 $c$'), r'$a + {b$ 和 c');
  });

  test('mathclap/mathllap/mathrlap 在转写与预览中均正常展开', () {
    expect(
      convertLatex(r'$\sum_{\mathclap{1 \le i < j \le n}} a_{ij}$'),
      '∑_(1≤i<j≤n)aᵢⱼ',
    );
    expect(
      convertLatex(r'\mathllap{A}+\mathrlap{B}'),
      'A+B',
    );
    expect(
      prepareFormulaForPreview(r'\verb|\mathclap{x}|'),
      r'\verb|\mathclap{x}|',
    );
    for (final sample in [
      r'\sum_{\mathclap{1 \le i < j \le n}} a_{ij} + \begin{Vmatrix*}[r]1&-2\end{Vmatrix*}',
      r'\begin{Vsmallmatrix}a&b\\c&d\end{Vsmallmatrix}',
      r'\begin{cases*} x & 当 $x>0$ 时 \\ 0 & 其他 \end{cases*}',
      r'\begin{dcases*} x^2 & if $x \ge 0$ \\ -x & otherwise \end{dcases*}',
    ]) {
      final preview = prepareFormulaForPreview(sample);
      expect(preview, isNot(contains('cases*')), reason: sample);
      expect(
        () => TexParser(preview, const TexParserSettings(throwOnError: true)).parse(),
        returnsNormally,
        reason: preview,
      );
    }
  });
}
