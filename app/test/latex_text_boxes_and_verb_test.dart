import 'package:flutter_math_fork/flutter_math.dart' show Math;
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/tex_packages/tex_package_validator.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/math_segments.dart';
import 'package:handwriting_app/utils/physics_latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';
import 'package:handwriting_app/utils/verb_literal.dart';

void main() {
  final builtIns = builtInTexPackages();

  group('verb literal matching and protection', () {
    test('matches complete same-line \\verb and \\verb* literals and rejects invalid ones', () {
      expect(matchVerbLiteral(r'\verb|\dv{f}{x}|', 0), (
        body: r'\dv{f}{x}',
        end: 16,
        starred: false,
      ));
      expect(matchVerbLiteral(r'\verb*|a b|', 0), (
        body: 'a b',
        end: 11,
        starred: true,
      ));
      expect(matchVerbLiteral(r'\verb+\expect{X}+', 0), (
        body: r'\expect{X}',
        end: 17,
        starred: false,
      ));
      expect(matchVerbLiteral(r'\verb|\|', 0), (
        body: r'\',
        end: 8,
        starred: false,
      ));
      expect(matchVerbLiteral(r'\verb||', 0), (
        body: '',
        end: 7,
        starred: false,
      ));
      // Braced, escaped, control-word, whitespace, and multiline cases stay unmatched.
      expect(matchVerbLiteral(r'\verb{a}', 0), isNull);
      expect(matchVerbLiteral(r'\verbatim|a|', 0), isNull);
      expect(matchVerbLiteral(r'\verb |a|', 0), isNull);
      expect(matchVerbLiteral(r'\verb a ', 0), isNull);
      expect(matchVerbLiteral('\\verb|a\nb|', 0), isNull);
      expect(matchVerbLiteral(r'\\verb|a|', 1), isNull);
      expect(skipProtectedVerbEnd('\\verb|a\\dv{x}\n\\dv{y}', 0), 13);
      expect(skipProtectedVerbEnd(r'\verb{a}', 0), isNull);
    });

    test('preserves \\verb bodies in prose, math, fallback formulas, tables, and repeated cleanup', () {
      const prose =
          r'语法说明：\verb|\dv{f}{x}|、\verb*|\SI{9.8}{m/s}|、\verb+\expect{X}+ 与 \verb|\ce{H2O}|';
      final prepared = prepareHandwritingText(prose, packages: builtIns);
      expect(
        prepared,
        '语法说明：${encodePreparedCode(r'\dv{f}{x}')}、'
        '${encodePreparedCode(r'\SI{9.8}{m/s}')}、'
        '${encodePreparedCode(r'\expect{X}')} 与 '
        '${encodePreparedCode(r'\ce{H2O}')}',
      );
      expect(prepareHandwritingText(prepared, packages: builtIns), prepared);

      // Direct convertLatex also unwraps non-math \verb spans without rewriting macros.
      expect(
        convertLatex(prose, packages: builtIns),
        r'语法说明：\dv{f}{x}、\SI{9.8}{m/s}、\expect{X} 与 \ce{H2O}',
      );

      // Dollar signs inside \verb stay literal instead of opening math mode.
      final segments = scanMathSegments(r'输出 \verb|$PATH| 和 $x^2$');
      expect(segments.map((s) => (s.body, s.math)).toList(), [
        (r'\verb|$PATH|', false),
        ('x^2', true),
      ]);

      // Math-mode \verb stays verbatim in both converted and fallback formulas.
      expect(
        convertLatex(r'$\verb|\dv{f}{x}|$ 与 $\verb*|\pdv{u}{t}|$', packages: builtIns),
        r'\dv{f}{x} 与 \pdv{u}{t}',
      );
      expect(
        convertLatex(r'$\verb|a_1| + \unknownmacro$', packages: builtIns),
        r'$\verb|a_1| + \unknownmacro$',
      );
      expect(
        convertLatex(r'$\text{调用 \verb|a & b|}$', packages: builtIns),
        '调用 a & b',
      );
      expect(
        convertLatex(r'$\verb|\|$', packages: builtIns),
        r'\',
      );

      // Repeated preparation keeps slashes and emphasis chars inside \verb intact.
      const literalSlash = r'路径 \verb|a_1 / b_2| 与 \verb|**ptr**|';
      final firstPass = prepareHandwritingText(literalSlash, packages: builtIns);
      expect(
        firstPass,
        '路径 ${encodePreparedCode('a_1 / b_2')} 与 ${encodePreparedCode('**ptr**')}',
      );
      expect(prepareHandwritingText(firstPass, packages: builtIns), firstPass);

      // Markdown tables keep \verb inside a single cell in both cleanMarkdown and prepareHandwritingText.
      const table = '| 宏 | 含义 |\n| --- | --- |\n| \\verb|\\pdv{u}{t}| | 偏导 |';
      expect(
        cleanMarkdown(table),
        contains(r'\text{\textbackslash{}pdv\{u\}\{t\}} & \text{偏导}'),
      );
      expect(
        prepareHandwritingText(table, packages: builtIns),
        '⟦ ── ; | 宏 | 含义 | ; ── ; | ${encodePreparedCode(r'\pdv{u}{t}')} | 偏导 | ; ── ⟧',
      );
      expect(
        cleanMarkdown(r'代码 \verb|*p = a_1| 结束'),
        '代码 *p = a_1 结束',
      );
      const pipeTable = '| 表达式 | 说明 |\n| --- | --- |\n| \\verb+a|b+ | 含竖线 |';
      expect(cleanMarkdown(pipeTable, tableMode: 'raw_pipe'), contains('a|b | 含竖线'));
    });

    test('protects all text-box commands and \\verb from physics, course, and package expansion', () {
      const custom = TexPackage(
        id: 'test.cycle',
        name: 'Cycle',
        macros: [
          TexMacroRule(
            command: r'\a',
            args: 0,
            template:
                r'\verb|\a|\verb*+\a+\text{\a}\textrm{\a}\textbf{\a}\textit{\a}\texttt{\a}'
                r'\textsf{\a}\textnormal{\a}\textup{\a}\textmd{\a}\textsl{\a}\textsc{\a}'
                r'\emph{\a}\mbox{\a}\hbox{\a}',
          ),
        ],
      );
      expect(validateTexPackage(custom), isEmpty);

      for (final command in latexTextBoxCommands) {
        final input = '\\$command{\\dv{f}{x}}';
        expect(normalizePhysicsLatex(input), input);
      }
      expect(normalizePhysicsLatex(r'\verb|\dv{f}{x}|'), r'\verb|\dv{f}{x}|');
      expect(normalizePhysicsLatex(r'\verb*|\pdv{u}{t}|'), r'\verb*|\pdv{u}{t}|');
      expect(normalizeCourseLatex(r'\verb|\SI{9.8}{m/s}|'), r'\verb|\SI{9.8}{m/s}|');
      expect(normalizeCourseLatex(r'\verb*+\ce{H2O}+'), r'\verb*+\ce{H2O}+');
      expect(normalizeCourseLatex(r'\mbox{\dv{f}{x}}'), r'\text{\dv{f}{x}}');
      expect(normalizeCourseLatex(r'\textnormal{\SI{10}{Hz}}'), r'\textnormal{\SI{10}{Hz}}');
      expect(normalizeCourseLatex(r'\textsf{\ce{CO2}}'), r'\textsf{\ce{CO2}}');
      expect(normalizeCourseLatex(r'\textup{\abs{x}}'), r'\textup{\abs{x}}');
      expect(normalizeCourseLatex(r'\textmd{\norm{v}}'), r'\textmd{\norm{v}}');
      expect(
        convertLatex(
          r'$\textnormal{\expect{X}} \textsf{\Var{X}} \textup{\dd{x}} \mbox{\Prob{A}}$',
          packages: builtIns,
        ),
        r'$\textnormal{\expect{X}} \textsf{\Var{X}} \textup{\dd{x}} \mbox{\Prob{A}}$',
      );
    });
  });

  group('text-box and font-style normalization', () {
    test('normalizes \\mbox, \\hbox, \\emph, \\textsl, and \\textsc across math, preview, and prose', () {
      expect(
        convertLatex(r'$f(x) = 0 \quad \mbox{if } x \le 0$', packages: builtIns),
        'f(x)=0 if x≤0',
      );
      expect(
        convertLatex(r'f(x) = 0 \quad \mbox{if } x \le 0', packages: builtIns),
        'f(x)=0 if x≤0',
      );
      expect(
        convertLatex(r'$\hbox{上界} = M$', packages: builtIns),
        '上界=M',
      );
      expect(
        convertLatex(r'$\textsl{Re} = \frac{\rho v L}{\mu}$', packages: builtIns),
        'Re=(ρvL)/(μ)',
      );
      expect(
        convertLatex(r'$\textsc{3-Sat} \le_p \textsc{Clique}$', packages: builtIns),
        '3-SAT≤ₚCLIQUE',
      );
      expect(
        convertLatex(r'$$\textsc{Case $k_1$ \& \verb|x_i|}$$', packages: builtIns),
        'CASE k₁ & x_i',
      );
      expect(
        convertLatex(r'$\textsc{Case \(k_1\)}$', packages: builtIns),
        'CASE k₁',
      );
      expect(
        convertLatex(
          r'$\text{当且仅当 \emph{连通} 且 \textsc{Sat} 可解}$',
          packages: builtIns,
        ),
        '当且仅当 连通 且 SAT 可解',
      );
      expect(
        normalizeCourseLatex(
          r'\textsc{a \emph{b} \textrm{c} \textnormal{d} \texttt{e} \textbf{f}}',
        ),
        r'\textrm{A \textit{B} \textrm{c} \textnormal{d} \texttt{e} \textbf{F}}',
      );
      expect(
        convertLatex(
          r'设 \emph{特征多项式} 为 $p(\lambda)$，记 \mbox{当且仅当} 成立',
          packages: builtIns,
        ),
        '设 特征多项式 为 p(λ)，记 当且仅当 成立',
      );
      expect(
        convertLatex(
          r'\textbf{Theorem 1.} \emph{Proof.}',
          packages: builtIns,
        ),
        'Theorem 1. Proof.',
      );

      // Preview helper produces valid flutter_math_fork LaTeX without parse errors.
      for (final sample in [
        r'f(x) = 0 \quad \mbox{if } x \le 0',
        r'\textsl{Re} = \frac{\rho v L}{\mu}',
        r'\textsc{3-Sat} \le_p \textsc{Clique}',
        r'\hbox{const}',
        r'\emph{note}',
      ]) {
        final preview = prepareFormulaForPreview(sample, packages: builtIns);
        expect(Math.tex(preview).parseError, isNull, reason: sample);
      }
    });

    test('escapes ampersands inside nested text boxes and parses bare text-style scripts', () {
      expect(
        convertLatex(
          r'$$\begin{aligned} a &= 1 && \mbox{for \emph{i} & j} \\ b &= 2 && \textnormal{if } p & q \end{aligned}$$',
          packages: builtIns,
        ),
        'a=1  for i & j\nb=2  if p  q',
      );
      expect(
        convertLatex(
          r'转置 A^\textup{T} 与 A^\mathrm{T}，有效值 \sigma_\textsf{eff}^2 与 x_\mbox{max}',
          packages: builtIns,
        ),
        '转置 A^(T) 与 A^(T)，有效值 σ_(eff)² 与 xₘₐₓ',
      );
    });

    test('handles review regressions for backticks, non-BMP delimiters, nested math, \\textsc args, and braces in \\verb', () {
      // Must-fix #1: \verb containing backticks must not double-encode preparedCode or swallow prose.
      final nestedTick = prepareHandwritingText(
        r'\verb|`*a_1*`|',
        packages: builtIns,
      );
      expect(nestedTick, encodePreparedCode('`*a_1*`'));
      expect(prepareHandwritingText(nestedTick, packages: builtIns), nestedTick);

      final strayTick = prepareHandwritingText(
        r'用 \verb|`| 表示反引号，例如 `code`',
        packages: builtIns,
      );
      expect(
        strayTick,
        '用 ${encodePreparedCode('`')} 表示反引号，例如 ${encodePreparedCode('code')}',
      );
      expect(prepareHandwritingText(strayTick, packages: builtIns), strayTick);

      final twoVerbs = prepareHandwritingText(
        r'\verb|a`b| 和 \verb|c`d|',
        packages: builtIns,
      );
      expect(
        twoVerbs,
        '${encodePreparedCode('a`b')} 和 ${encodePreparedCode('c`d')}',
      );
      expect(
        cleanMarkdown('| 宏 | 含义 |\n| --- | --- |\n| \\verb|`a_1`| | 代码 |'),
        contains(r'\text{`a\_1`}'),
      );
      const rawPipeTable = '| 表达式 | 说明 |\n| --- | --- |\n| \\verb+a|b+ | 含竖线 |';
      expect(
        cleanMarkdown(rawPipeTable, tableMode: 'raw_pipe'),
        cleanMarkdown(
          cleanMarkdown(rawPipeTable, tableMode: 'raw_pipe'),
          tableMode: 'raw_pipe',
        ),
      );
      expect(
        prepareHandwritingText(r'$\verb|a`b| + \unknownmacro$', packages: builtIns),
        r'$\verb|a`b| + \unknownmacro$',
      );

      // Should-fix #2: non-BMP delimiter rejected (matching Python validator).
      expect(matchVerbLiteral('\\verb\u{1F600}a\u{1F600}', 0), isNull);
      expect(skipProtectedVerbEnd('\\verb\u{1F600}\\a\u{1F600}', 0), isNull);

      // Should-fix #3: matrix & inside embedded math in \text stays a column separator.
      expect(
        convertLatex(
          r'$$\text{若 $\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}$ 或 $\text{a & b}$}$$',
          packages: builtIns,
        ),
        '若 ⟦ pmatrix: 1  2 ; 3  4 ⟧ 或 a & b',
      );

      // Should-fix #4: \textsc preserves $$...$$, \verb containing $ or \), and command arguments.
      expect(normalizeCourseLatex(r'\textsc{$$x_1$$}'), r'\textrm{$$x_1$$}');
      expect(
        normalizeCourseLatex(r'\textsc{a $x+\verb|$|+y$ b}'),
        r'\textrm{A $x+\verb|$|+y$ B}',
      );
      expect(
        normalizeCourseLatex(r'\textsc{\(\verb|\)| x\)}'),
        r'\textrm{\(\verb|\)| x\)}',
      );
      expect(
        normalizeCourseLatex(
          r'\textsc{\ce{NaCl} \SI{9.8}{m/s} \color{red} foo \label{fig:ab} \href{https://a.com}{link}}',
        ),
        r'\textrm{\ce{NaCl} \SI{9.8}{m/s} \color{red} FOO \label{fig:ab} \href{https://a.com}{LINK}}',
      );

      // Should-fix #5: unbalanced braces inside \verb do not prematurely terminate text boxes.
      expect(
        normalizePhysicsLatex(r'\text{\verb|}| \dv{f}{x}}'),
        r'\text{\verb|}| \dv{f}{x}}',
      );
      expect(
        normalizePhysicsLatex(r'\text{\verb|{| \dv{f}{x}}'),
        r'\text{\verb|{| \dv{f}{x}}',
      );
      expect(
        normalizeCourseLatex(r'\textsc{\verb|}| x}'),
        r'\textrm{\verb|}| X}',
      );

      // Nice-to-have: nesting depth limit rollback and whitespace before brace preserved.
      final deep = '${List.filled(18, r'\mbox{').join()}x${List.filled(18, '}').join()}';
      expect(normalizeCourseLatex(deep), deep);
      expect(normalizeCourseLatex(r'\text {foo}'), r'\text {foo}');
    });
  });
}
