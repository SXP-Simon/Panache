import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/commutative_diagram_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  final allPackages = builtInTexPackages();

  group('AMS amscd（\\begin{CD}...\\end{CD}）', () {
    test('支持第一同构定理交换方图、拉伸箭头、等号、双竖线与标签', () {
      const cd = r'''\begin{CD}
G @>\varphi>> \operatorname{Im}\varphi \\
@V\pi VV @AA\tilde{\varphi}A \\
G/\ker\varphi @= \operatorname{Im}\varphi
\end{CD}''';
      final out = convertLatex(cd, packages: allPackages);
      expect(out, startsWith('⟦ matrix: '));
      expect(out, contains('⟦ arrow: -> ; above=φ ⟧'));
      expect(out, contains('⟦ varrow: down ; left=π ⟧'));
      expect(out, contains('⟦ varrow: up ; right=φ̃ ⟧'));
      // `#247` groups compact slash operands containing operator calls.
      expect(out, contains('G/(ker φ)  =  Im φ'));

      final preview = prepareFormulaForPreview(cd, packages: allPackages);
      expect(preview, contains(r'\begin{matrix}'));
      expect(preview, contains(r'\xrightarrow[]{\varphi}'));
      expect(preview, contains('{=}'));
    });

    test('支持 @. 占位、@@、@(/@)、花括号内分隔符、% 注释、\\text{A & B} 与 \\label', () {
      const src = r'''\begin{CD}
\text{user@host} @>{x > 0}>{b}> \text{A & B} \label{eq:top} \\ % comment > V
@| @. @V{\pi_V}VV \\
@@x @<g<< @(y@) \\
\end{CD}''';
      final converted = convertLatex(src);
      expect(converted, contains('⟦ varrow: eq ⟧'));
      expect(converted, contains('⟦ varrow: down ; left=π_(V) ⟧'));

      final preview = prepareFormulaForPreview(src);
      expect(preview, contains(r'\text{user@host}'));
      expect(preview, contains(r'\xrightarrow[{b}]{{x > 0}}'));
      expect(preview, contains(r'\text{A \& B}'));
      expect(preview, isNot(contains(r'\label')));
      expect(preview, contains(r'{\Vert}'));
      expect(preview, contains(r'{{{\pi_V}}\,{\downarrow}}'));
      expect(preview, contains('@x'));
      expect(preview, contains(r'\xleftarrow{g}'));
      expect(preview, contains('y'));
    });
  });

  group('正交 xypic（\\xymatrix{...}）', () {
    test('支持短正合列链态射交换图、修饰符、中点标签与空连接行/列剪裁', () {
      const xy = r'''\xymatrix@R=2em@C=3em{
0 \ar[r] & A \ar[r]^-{f} \ar[d]_{\alpha} & B \ar[r]^-{g} \ar[d]^{\beta} & C \ar[r] \ar[d]^{\gamma} & 0 \\
0 \ar[r] & A' \ar[r]_-{f'} & B' \ar[r]_-{g'} & C' \ar[r] & 0
}''';
      final out = convertLatex(xy, packages: allPackages);
      expect(out, startsWith('⟦ matrix: '));
      expect(out, contains('⟦ arrow: -> ; above=f ⟧'));
      expect(out, contains('⟦ arrow: -> ; above=g ⟧'));
      expect(out, contains('⟦ arrow: -> ; below=f′ ⟧'));
      expect(out, contains('⟦ arrow: -> ; below=g′ ⟧'));
      expect(out, contains('⟦ varrow: down ; left=α ⟧'));
      expect(out, contains('⟦ varrow: down ; right=β ⟧'));
      expect(out, contains('⟦ varrow: down ; right=γ ⟧'));

      // Single-row exact sequence prunes all odd connector rows.
      const row = r'\xymatrix@1{0 \ar[r] & A \ar[r]^f & B \ar[r] & 0}';
      final rowOut = convertLatex(row, packages: allPackages);
      expect(
        rowOut,
        '⟦ matrix: 0  ⟦ arrow: -> ⟧  A  ⟦ arrow: -> ; above=f ⟧  B  ⟦ arrow: -> ⟧  0 ⟧',
      );
    });

    test('严格遵循 xyguide 四方向 ^/_ 标签朝向与箭头样式', () {
      final previewRight = prepareFormulaForPreview(r'\xymatrix{A \ar@{=>}[r]^f_g & B}');
      expect(previewRight, contains(r'\xRightarrow[g]{f}'));

      final previewLeft = prepareFormulaForPreview(r'\xymatrix{A & B \ar@{->}[l]^f_g}');
      expect(previewLeft, contains(r'\xleftarrow[f]{g}'));

      final previewDown = prepareFormulaForPreview(r'\xymatrix{A \ar@{<->}[d]^r_l \\ B}');
      expect(previewDown, contains(r'{{l}\,{\updownarrow}\,{r}}'));

      final previewUp = prepareFormulaForPreview(r'\xymatrix{A \\ B \ar@{=}[u]^r_l}');
      expect(previewUp, contains(r'{{r}\,{\Vert}\,{l}}'));
    });
  });

  group('字面量保护、回退与两遍幂等', () {
    test('保护 \\verb、\\text、代码块、preparedCode 与转义 \\\\xymatrix', () {
      const verb = r'$\verb|\xymatrix{A \ar[r] & B}|$';
      expect(convertLatex(verb), r'\xymatrix{A \ar[r] & B}');
      expect(normalizeCommutativeDiagramLatex(verb), verb);
      const textBox = r'$\text{\xymatrix{A \ar[r] & B}}$';
      expect(convertLatex(textBox), contains(r'\xymatrix'));
      const inline = r'`\xymatrix{A \ar[r] & B}` 与 `\begin{CD}A @>f>> B\end{CD}`';
      expect(
        prepareHandwritingText(inline),
        '${encodePreparedCode(r'\xymatrix{A \ar[r] & B}')} 与 ${encodePreparedCode(r'\begin{CD}A @>f>> B\end{CD}')}',
      );
      expect(
        prepareHandwritingText(r'正文 \\xymatrix{A \ar[r] & B}', packages: allPackages),
        isNot(contains('⟦ matrix:')),
      );
      expect(
        convertLatex(r'$\\xymatrix{A \ar[r] & B}$', packages: allPackages),
        isNot(contains('⟦ matrix:')),
      );
    });

    test('不支持的斜向/跨格/弯曲/虚线箭头、碰撞、越界与未知 CD 记号保留源码', () {
      for (final unsupported in [
        r'\xymatrix{A \ar[dr] & B \\ C & D}',
        r'\xymatrix{A \ar[rr] & B & C}',
        r'\xymatrix{A \ar@/^/[r] & B}',
        r'\xymatrix{A \ar@{-->}[r] & B}',
        r'\xymatrix{A \ar[r] & B \ar[l]}',
        r'\xymatrix{A \ar[u] & B}',
        r'\xymatrix{A \ar[r]^(.3){f} & B}',
        r'\xymatrix{A \ar[r]^<{f} & B}',
        r'\xymatrix{A \ar[r]^>{f} & B}',
        r'\xymatrix{A \ar[r]^+{f} & B}',
        r'\xymatrix{A \ar[r]^--{f} & B}',
        r'\xymatrix{A \ar[r]^\frac{a}{b} & B}',
        r'\xymatrix{A \ar[r]^\overset{a}{b} & B}',
        r'\xymatrix@x{A \ar[r] & B}',
        r'\xymatrix{}',
        r'\begin{CD}\end{CD}',
        r'\begin{CD}A @Z B\end{CD}',
        r'\begin{CD}A & B\end{CD}',
        r'\begin{CD}A @>f\end{CD}',
        r'\begin{CD}A @\end{CD}',
        r'\begin{CD}@V\pi VV \varphi\end{CD}',
        r'\begin{CD}@V\pi VV {x}\end{CD}',
        r'\begin{CD}@V\pi VV \text{foo}\end{CD}',
        r'\begin{CD}@V\pi VV @(\end{CD}',
      ]) {
        expect(convertLatex(unsupported, packages: allPackages), unsupported,
            reason: unsupported);
      }
      final overCd = '\\begin{CD}${List.filled(33, 'A').join(r' \\ ')}\\end{CD}';
      expect(convertLatex(overCd, packages: allPackages), overCd);
      final overXy = '\\xymatrix{${List.filled(17, 'A').join(r' \\ ')}}';
      expect(convertLatex(overXy, packages: allPackages), overXy);
    });

    test('xymatrix @1 inline 判定、\\r/\\r\\n 注释、连续 \\label 与两遍幂等', () {
      for (final inlineXy in [
        r'\xymatrix@1{A \ar[r] & B}',
        r'\xymatrix @1{A \ar[r] & B}',
        r'\xymatrix@R=2em@1{A \ar[r] & B}',
        "\\xymatrix%note\n@1{A \\ar[r] & B}",
      ]) {
        final span = xymatrixCommandSpan(inlineXy, 0);
        expect(span, isNotNull, reason: inlineXy);
        expect(span!.inline, isTrue, reason: inlineXy);
      }
      expect(
        xymatrixCommandSpan(r'\xymatrix{A \ar[r] & B}', 0)!.inline,
        isFalse,
      );
      expect(
        prepareFormulaForPreview(
          "\\begin{CD}\r\n\\alpha\\label{a}\\label{b}x @>f>> B % end\rC\r\n\\end{CD}",
        ),
        contains(r'\alpha x'),
      );
      const doc = r'''交换图：
\begin{CD}
G @>\varphi>> H \\
@V\pi VV @AA\psi A \\
G/N @= H
\end{CD}
以及 \xymatrix@1{A \ar[r]^f & B}。''';
      final once = prepareHandwritingText(doc, packages: allPackages);
      expect(once, contains('⟦ matrix: '));
      expect(once, contains('⟦ arrow: -> ; above=φ ⟧'));
      expect(once, contains('⟦ arrow: -> ; above=f ⟧'));
      expect(prepareHandwritingText(once, packages: allPackages), once);
    });
  });
}
