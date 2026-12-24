import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/tabular_latex.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

void main() {
  test('converts booktabs three-line tabular with mixed Chinese and math', () {
    const source = r'''
\begin{tabular}{@{}lccc@{}}
\toprule[1.5pt]
组别 & 温度 $T/\mathrm{K}$ & 速率常数 $k/\mathrm{s^{-1}}$ & 备注 \\
\midrule
1 & 298.15 & $1.24 \times 10^{-3}$ & 基准 \\
\addlinespace[4pt]
2 & 308.15 & $3.68 \times 10^{-3}$ & 升温 \\
\cmidrule(lr){1-4}
3 & 318.15 & $9.10 \times 10^{-3}$ & 复测 \\
\bottomrule
\end{tabular}
''';
    final output = prepareHandwritingText(source);
    expect(
      output,
      '⟦ ── ; 组别  温度 T/K  速率常数 k/s⁻¹  备注 ; ── ; '
      '1  298.15  1.24×10⁻³  基准 ; '
      '2  308.15  3.68×10⁻³  升温 ; ── ; '
      '3  318.15  9.10×10⁻³  复测 ; ── ⟧',
    );
    expect(findUnconvertedTexSpans(output), isEmpty);
    expect(prepareHandwritingText(output), output);
  });

  test('converts table and table* float wrappers with caption above and below', () {
    const captionAbove = r'''
\begin{table}[htbp]
\centering
\small
\renewcommand{\arraystretch}{1.2}
\setlength{\tabcolsep}{6pt}
\caption[短标题]{表 1：动力学数据 ($T = 298\ \mathrm{K}$)}
\label{tab:kinetics}
\begin{tabular}{lcc}
\toprule
组别 & 温度 $T/\mathrm{K}$ & $k/\mathrm{s^{-1}}$ \\
\midrule
1 & 298.15 & $1.24 \times 10^{-3}$ \\
2 & 308.15 & $3.68 \times 10^{-3}$ \\
\bottomrule
\end{tabular}
\end{table}
''';
    final aboveOut = prepareHandwritingText(captionAbove);
    expect(
      aboveOut,
      '表 1：动力学数据 (T=298 K)\n'
      '⟦ ── ; 组别  温度 T/K  k/s⁻¹ ; ── ; '
      '1  298.15  1.24×10⁻³ ; 2  308.15  3.68×10⁻³ ; ── ⟧',
    );
    expect(findUnconvertedTexSpans(aboveOut), isEmpty);

    const captionBelow = r'''
\begin{table*}[t]
\raggedright
\begin{tabular}{cc}
\toprule
A & B \\
\midrule
1 & 2 \\
\bottomrule
\end{tabular}
\vspace*{4pt}
\caption*{附表：汇总结果}
\end{table*}
''';
    final belowOut = prepareHandwritingText(captionBelow);
    expect(
      belowOut,
      '⟦ ── ; A  B ; ── ; 1  2 ; ── ⟧\n附表：汇总结果',
    );
    expect(findUnconvertedTexSpans(belowOut), isEmpty);
  });

  test('supports dual-mode course commands, styled text, escapes, verb, and comments', () {
    const source = r'''
\begin{tabular}{|l|c|c|}
\hline
% comment with & and \\ should be ignored
\textbf{物质与温度 $T/\mathrm{K}$} & 化学式 & 说明 \\
\hline
\SI{25}{\celsius} & \ce{CuSO4.5H2O} & 误差 \% \& \# \_ \$ --- 显著 \\
\verb|a & b % c| & \num{1.2e-3} & 区间 1--3，\si{\meter\per\second} \\
\hline
\end{tabular}
''';
    final output = prepareHandwritingText(source);
    expect(
      output,
      '⟦ ── ; | 物质与温度 T/K | 化学式 | 说明 | ; ── ; '
      '| 25 °C | CuSO₄·5H₂O | 误差 % & # _ \$ — 显著 | ; '
      '| a & b % c | 1.2×10⁻³ | 区间 1–3，m/s | ; ── ⟧',
    );
    expect(findUnconvertedTexSpans(output), isEmpty);
  });

  test('handles line-break spacing vs cell starting with bracket and tabularnewline', () {
    const source = r'''
\begin{tabular}{cc}
\hline
区间 & 符号 \\[4pt]
[0, 1] & $a$ \tabularnewline
[1, 2] & $b$ \\
[2, 3] & $c$ \\
\hline
\end{tabular}
''';
    final output = prepareHandwritingText(source);
    expect(
      output,
      '⟦ ── ; 区间  符号 ; [0, 1]  a ; [1, 2]  b ; [2, 3]  c ; ── ⟧',
    );
  });

  test('supports nested matrix inside tabular cell and full-width cline/cdashline/specialrule', () {
    const source = r'''
\begin{tabular}{|c|c|}
\specialrule{0.8pt}{2pt}{2pt}
矩阵 $A$ & $\det(A)$ \\
\cline{1-2}
$\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}$ & $-2$ \\
\cdashline{1-2}
\specialrule{0pt}{1pt}{1pt}
$\begin{pmatrix} 2 & 0 \\ 0 & 3 \end{pmatrix}$ & $6$ \\
\hline
\end{tabular}
''';
    final output = prepareHandwritingText(source);
    expect(
      output,
      '⟦ ── ; | 矩阵 A | det(A) | ; ── ; '
      '| "⟦ pmatrix: 1  2 ; 3  4 ⟧" | -2 | ; ╌╌ ; '
      '| "⟦ pmatrix: 2  0 ; 0  3 ⟧" | 6 | ; ── ⟧',
    );
  });

  test('expands column repeaters, tabular*, tabularx, paragraph, S, math cols, and single multicolumn', () {
    const anova = r'''
\begin{tabular}{|*{4}{c|}}
\hline
变异来源 & $SS$ & $df$ & $F$ 值 \\
\hline
组间 & 124.8 & 3 & 8.32 \\
组内 & 180.0 & 36 & --- \\
\hline
\end{tabular}
''';
    expect(
      prepareHandwritingText(anova),
      '⟦ ── ; | 变异来源 | SS | df | F 值 | ; ── ; '
      '| 组间 | 124.8 | 3 | 8.32 | ; | 组内 | 180.0 | 36 | — | ; ── ⟧',
    );

    const extCols = r'''
\begin{tabular*}{\textwidth}{@{\extracolsep{\fill}}l>{\centering\arraybackslash}p{2cm}m{2cm}b{2cm}S[table-format=2.3]>{$}c<{$}}
\toprule
项 & A & B & C & 数值 & 符号 \\
\midrule
1 & x & y & z & 12.345 & \alpha_1 \\
2 & \multicolumn{1}{c}{合并} & y & z & 6.789 & \beta_2 \\
\bottomrule
\end{tabular*}
''';
    expect(
      prepareHandwritingText(extCols),
      '⟦ ── ; 项  A  B  C  数值  符号 ; ── ; '
      '1  x  y  z  12.345  α₁ ; 2  合并  y  z  6.789  β₂ ; ── ⟧',
    );

    const tabularx = r'''
\begin{tabularx}{\linewidth}{lXw{c}{2cm}}
\toprule
名称 & 说明 & 值 \\
\midrule
样本 & 标准差 & $0.5$ \\
\bottomrule
\end{tabularx}
''';
    expect(
      prepareHandwritingText(tabularx),
      '⟦ ── ; 名称  说明  值 ; ── ; 样本  标准差  0.5 ; ── ⟧',
    );

    expect(
      convertLatex(r'$\begin{array}{*{3}{c}|c} 1 & 2 & 3 & 4 \\ 5 & 6 & 7 & 8 \end{array}$'),
      '⟦ 1  2  3 | 4 ; 5  6  7 | 8 ⟧',
    );
    expect(
      convertLatex(
        r'$\begin{array}{ccc} \toprule a & b & c \\ \midrule 1 & 2 & 3 \\ \bottomrule \end{array}$',
      ),
      '⟦ ── ; a  b  c ; ── ; 1  2  3 ; ── ⟧',
    );
  });

  test('preserves unsupported, ambiguous, repeated-rule, and over-budget tables verbatim', () {
    final cases = <String>[
      // Multi-column span > 1
      r'\begin{tabular}{|l|c|c|}\hline 总计 & \multicolumn{2}{c|}{---} \\ \hline A & 1 & 2 \\ \hline\end{tabular}',
      // Partial cmidrule / cline
      r'\begin{tabular}{ccc}\toprule a & b & c \\ \cmidrule(lr){2-3} 1 & 2 & 3 \\ \bottomrule\end{tabular}',
      r'\begin{tabular}{ccc}\hline a & b & c \\ \cline{2-3} 1 & 2 & 3 \\ \hline\end{tabular}',
      // Repeated vertical rules (explicit and via repeater)
      r'\begin{tabular}{c||c} a & b \\ 1 & 2 \end{tabular}',
      r'\begin{tabular}{*{2}{|c|}} a & b \\ 1 & 2 \end{tabular}',
      // Repeated horizontal rules
      r'\begin{tabular}{cc}\toprule\midrule a & b \\ 1 & 2 \\ \bottomrule\end{tabular}',
      r'\begin{tabular}{cc}\hline\hline a & b \\ 1 & 2 \\ \hline\end{tabular}',
      // Single-row ruled table (engine requires >= 2 rows when ruled)
      r'\begin{tabular}{cc}\toprule a & b \\ \bottomrule\end{tabular}',
      // Visible @{} separator
      r'\begin{tabular}{r@{.}l} 1 & 2 \\ 3 & 4 \end{tabular}',
      // Unsupported \multirow
      r'\begin{tabular}{cc}\hline \multirow{2}{*}{A} & 1 \\ & 2 \\ \hline\end{tabular}',
      // Unknown content inside table float
      r'\begin{table}\centering\includegraphics{x.png}\begin{tabular}{cc}a&b\\1&2\end{tabular}\end{table}',
      // Unclosed $ in cell
      r'\begin{tabular}{cc} $a & b \\ 1 & 2 \end{tabular}',
      // Unmatched >{$} hook
      r'\begin{tabular}{>{$}c} a & b \\ 1 & 2 \end{tabular}',
      // >32 columns
      '\\begin{tabular}{${'c' * 33}} ${List.filled(33, 'a').join(' & ')} \\\\ ${List.filled(33, '1').join(' & ')} \\end{tabular}',
      // >32 rows
      '\\begin{tabular}{cc} ${List.filled(33, 'a & b').join(r' \\ ')} \\end{tabular}',
    ];
    for (final src in cases) {
      expect(normalizeTabularLatex(src), src, reason: src);
      expect(prepareHandwritingText(src), src, reason: src);
    }

    // Inline and fenced code protection
    const rawTable = r'\begin{tabular}{cc}\toprule a & b \\ 1 & 2 \\ \bottomrule\end{tabular}';
    const codeSample = '`$rawTable`';
    expect(convertLatex(codeSample), codeSample);
    expect(prepareHandwritingText(codeSample), contains(rawTable));
    expect(prepareHandwritingText(codeSample), isNot(contains('⟦')));
    const fencedSample = '```latex\n$rawTable\n```';
    expect(convertLatex(fencedSample), fencedSample);
    expect(prepareHandwritingText(fencedSample), contains(rawTable));
    expect(prepareHandwritingText(fencedSample), isNot(contains('⟦')));
  });

  test('normalizeTabularLatex output stays compatible with prepareFormulaForPreview', () {
    const src = r'\begin{table}\centering\caption{表 1 ($T=298$)}\begin{tabular}{cc}\toprule a & b \\ \midrule 1 & 2 \\ \bottomrule\end{tabular}\end{table}';
    final preview = prepareFormulaForPreview(src);
    expect(preview, contains(r'\begin{gathered}'));
    expect(preview, contains(r'\begin{array}{cc}'));
    expect(preview, contains(r'\hline'));
    expect(preview, isNot(contains(r'\toprule')));
  });

  test('works with builtinTexPackages for \\ce reactions, \\SI, and macros inside tabular', () {
    const src = r'''
\begin{table}[htbp]
\centering
\caption{表 1：合成反应热力学}
\begin{tabular}{@{}lcc@{}}
\toprule
反应 & 条件 & 关系 \\
\midrule
\ce{H2O} & \SI{308.15}{K} & $\dG = \dH - T\dS$ \\
\ce{N2 + 3H2 <=>[Fe] 2NH3} & 高温 & 平衡 \\
\bottomrule
\end{tabular}
\end{table}
''';
    final packages = builtInTexPackages();
    final output = prepareHandwritingText(src, packages: packages);
    expect(output, contains('表 1：合成反应热力学'));
    expect(output, contains('⟦ ── ; 反应  条件  关系 ; ── ; '));
    expect(output, contains('H₂O  308.15 K  ΔG=ΔH-TΔS'));
    expect(output, contains('⟦ arrow: <=> ; above=Fe ⟧'));
    expect(output, isNot(contains(r'\begin{tabular}')));
    expect(output, isNot(contains(r'\ce{')));
    expect(findUnconvertedTexSpans(output), isEmpty);

    final preview = prepareFormulaForPreview(src, packages: packages);
    expect(preview, contains(r'\begin{gathered}'));
    expect(preview, contains(r'\begin{array}{lcc}'));
    expect(preview, isNot(contains(r'\toprule')));
  });

  test('guards expanded output budget, literal commands, \\multicolumn math reset, and bare CR comments', () {
    // 1. Output expansion budget (~17x for '~' inside \verb) falls back cleanly without throwing.
    final expanded = '\\begin{tabular}{c}\\verb|${'~' * 1200}| \\\\ a\\end{tabular}';
    expect(normalizeTabularLatex(expanded), expanded);
    expect(
      prepareHandwritingText(expanded, packages: builtInTexPackages()),
      expanded,
    );
    expect(
      prepareFormulaForPreview(expanded, packages: builtInTexPackages()),
      expanded,
    );

    // 2. \multicolumn{1}{c}{...} resets >{$}c<{$} back to text mode.
    const mcReset = r'''
\begin{tabular}{>{$}c<{$}c}
\toprule
\multicolumn{1}{c}{\textbf{符号} --- 说明} & 值 \\
\midrule
\alpha_1 & 1 \\
\bottomrule
\end{tabular}
''';
    expect(
      prepareHandwritingText(mcReset),
      '⟦ ── ; 符号 — 说明  值 ; ── ; α₁  1 ; ── ⟧',
    );

    // 3. Literal text commands and \verb / \verb* protect embedded tabular source.
    const rawTable = r'\begin{tabular}{cc}\toprule a & b \\ 1 & 2 \\ \bottomrule\end{tabular}';
    for (final wrapped in [
      '\\verb|$rawTable|',
      '\\verb*|$rawTable|',
      '\\text{$rawTable}',
      '\\texttt{$rawTable}',
    ]) {
      expect(normalizeTabularLatex(wrapped), wrapped, reason: wrapped);
    }

    // 4. Bare \r comment ends at \r without swallowing subsequent row in normalizeTabularLatex.
    const bareCr = '\\begin{tabular}{cc}% header\ra & b \\\\ 1 & 2\\end{tabular}';
    expect(
      normalizeTabularLatex(bareCr),
      '\\begin{array}{cc}\n\\text{a} & \\text{b} \\\\\n\\text{1} & \\text{2}\n\\end{array}',
    );

    // 5. Escaped line break immediately followed by `verb|...|` does not suppress following tabular.
    const verbAfterBreak = '\\\\verb|\\begin{tabular}{cc}\\toprule a & b \\\\ 1 & 2 \\\\ \\bottomrule\\end{tabular}|';
    expect(normalizeTabularLatex(verbAfterBreak), contains(r'\begin{array}{cc}'));
  });
}
