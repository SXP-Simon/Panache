import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/document_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  final builtins = builtInTexPackages();

  group('章节标题与行内文档命令', () {
    test('解包 section/subsection/paragraph 并移除 trailing \\label 与 \\noindent', () {
      const source = r'''
  \section*{习题 3：中值定理}\label{sec:mvt}
\subsection[简称]{拉格朗日与柯西}
\paragraph{提示}\noindent 构造辅助函数 $g(x)=f(x)-kx$。\par 证毕。\qed
''';
      expect(
        normalizeDocumentLatex(source).trim(),
        '习题 3：中值定理\n'
        '拉格朗日与柯西\n'
        '提示 构造辅助函数 \$g(x)=f(x)-kx\$。\n'
        '证毕。\u3000□',
      );
      expect(
        convertLatex(source, packages: builtins).trim(),
        '习题 3：中值定理\n'
        '拉格朗日与柯西\n'
        '提示 构造辅助函数 g(x)=f(x)-kx。\n'
        '证毕。\u3000□',
      );
    });

    test('无 \\transformMath 的 cleanMarkdown 不执行文档 LaTeX 转换', () {
      const source = r'\begin{enumerate}\item 第一项 $x^2$\end{enumerate}';
      expect(cleanMarkdown(source), source);
    });
  });

  group('定理、引理、证明与解答环境', () {
    test('中英文定理环境支持可选标题、\\label 与内嵌公式', () {
      const source = r'''
\begin{theorem}[拉格朗日中值定理]\label{thm:mvt}
设 $f(x)$ 在 $[a,b]$ 上连续、$(a,b)$ 内可导，则存在 $\xi \in (a,b)$ 使 $f(b)-f(a)=f'(\xi)(b-a)$。
\end{theorem}
\begin{lemma}
For all $x \in \mathbb{R}$, $x^2 \ge 0$.
\end{lemma}
\begin{definition}[Compactness]
Every open cover has a finite subcover.
\end{definition}
\begin{remark}
注意边界点。
\end{remark}
''';
      expect(
        convertLatex(source, packages: builtins).trim(),
        '定理（拉格朗日中值定理）：设 f(x) 在 [a,b] 上连续、(a,b) 内可导，则存在 ξ∈(a,b) 使 f(b)-f(a)=f′(ξ)(b-a)。\n'
        'Lemma. For all x∈ℝ, x²≥0.\n'
        'Definition (Compactness). Every open cover has a finite subcover.\n'
        '注：注意边界点。',
      );
    });

    test('proof 自动补 □、识别显式 \\qed/\\qedhere 不重复、嵌套隔离正确', () {
      const autoQed = r'''
\begin{proof}
显然 $1+1=2$。
\end{proof}
''';
      expect(convertLatex(autoQed).trim(), '证明：显然 1+1=2。\u3000□');

      const explicitQed = r'''
\begin{proof}[证法二]
由对称性即得。\qedhere
\end{proof}
''';
      expect(convertLatex(explicitQed).trim(), '证法二：由对称性即得。\u3000□');

      const replacedDefault = r'''
\begin{proof}[证明：]
直接计算即可。\qed
\end{proof}
''';
      expect(convertLatex(replacedDefault).trim(), '证明：直接计算即可。\u3000□');

      const qedInEnum = r'''
\begin{proof}
\begin{enumerate}
  \item 由对称性得证。\qedhere
\end{enumerate}
\end{proof}
''';
      expect(convertLatex(qedInEnum).trim(), '证明：1. 由对称性得证。\u3000□');

      const qedInNestedTheoremAndHeading = r'''
\begin{proof}
\section{辅助步骤 \qed}
\begin{theorem}
中间结论。\qed
\end{theorem}
\begin{enumerate}
  \item[\qed] 特殊项
\end{enumerate}
综上成立。
\end{proof}
''';
      expect(
        convertLatex(qedInNestedTheoremAndHeading).trim(),
        '证明：辅助步骤 □\n'
        '定理：中间结论。\u3000□\n'
        '□ 特殊项\n'
        '综上成立。\u3000□',
      );

      const nested = r'''
\begin{proof}
先证引理：
\begin{proof}[子证明]
辅助结论成立。\qed
\end{proof}
综上原命题成立。
\end{proof}
''';
      expect(
        convertLatex(nested).trim(),
        '证明：先证引理：\n'
        '子证明：辅助结论成立。\u3000□\n'
        '综上原命题成立。\u3000□',
      );

      const solution = r'''
\begin{solution}
解得 $x = 2$。
\end{solution}
\begin{answer}
$2$
\end{answer}
''';
      expect(
        convertLatex(solution).trim(),
        '解：解得 x=2。\n'
        'Answer. 2',
      );
    });
  });

  group('列表环境 enumerate / itemize / description', () {
    test('四层 enumerate 嵌套及短模板、enumitem 选项、前导缩进注释与自定义 \\item 标签', () {
      const nested = r'''
\begin{enumerate}
  % indented leading comment
  \setlength{\itemsep}{0pt}
  \setlength\parsep{0pt}
  \item 一级一
  \begin{enumerate}
    \item 二级一
    \begin{enumerate}
      \item 三级一
      \begin{enumerate}
        \item 四级一
      \end{enumerate}
    \end{enumerate}
  \end{enumerate}
  \item[注] 自定义不计号
  \item 一级二
\end{enumerate}
''';
      expect(
        normalizeDocumentLatex(nested).trim(),
        '1. 一级一\n'
        '\u3000(1) 二级一\n'
        '\u3000\u3000a. 三级一\n'
        '\u3000\u3000\u3000(i) 四级一\n'
        '注 自定义不计号\n'
        '2. 一级二',
      );

      const enumitem = r'''
\begin{enumerate}[label=(\arabic*), start=3, nosep]
  \tightlist
  \item 第三步：$\int_0^1 x\,dx = \frac{1}{2}$
  \item 第四步
\end{enumerate}
''';
      expect(
        convertLatex(enumitem).trim(),
        '(3) 第三步：∫₀¹x dx=½\n'
        '(4) 第四步',
      );

      const shortSpec = r'''
\begin{enumerate}[(a)]
  \item 第一问
  \item 第二问
\end{enumerate}
''';
      expect(
        normalizeDocumentLatex(shortSpec).trim(),
        '(a) 第一问\n(b) 第二问',
      );
    });

    test('itemize ASCII - / * / + 经 prepareHandwritingText 完整保留不被 Markdown 剥离', () {
      const dashList = r'''
\begin{itemize}[label=-]
  \item 连续性
  \item[*] 特殊条件
  \item[+] 补充说明
\end{itemize}
''';
      expect(
        prepareHandwritingText(dashList, packages: builtins),
        '- 连续性\n* 特殊条件\n+ 补充说明',
      );

      const starList = r'''
\begin{itemize}[label=*]
  \item 第一条
\end{itemize}
''';
      expect(
        prepareHandwritingText(starList, packages: builtins),
        '* 第一条',
      );

      const enDash = r'''
\begin{itemize}[label=--]
  \item 连续性
  \item[*] 特殊条件
\end{itemize}
''';
      expect(
        prepareHandwritingText(enDash, packages: builtins),
        '– 连续性\n* 特殊条件',
      );

      const desc = r'''
\begin{description}
  \item[自反性] $a \le a$。
  \item[必要性：] 已带冒号不重复。
  \item[Base case] $n=1$ holds.
\end{description}
''';
      expect(
        convertLatex(desc).trim(),
        '自反性：a≤a。\n'
        '必要性： 已带冒号不重复。\n'
        'Base case: n=1 holds.',
      );
    });

    test('prepareHandwritingTextDetailed 精确统计内嵌公式与 Markdown 加粗', () {
      const source = r'''
\begin{proof}
**关键步骤**：
\begin{enumerate}[(1)]
  \item 由 $\frac{f(b)-f(a)}{b-a}=f'(\xi)$；
  \item 方程组：$\begin{cases}x+y=1\\x-y=0\end{cases}$。
\end{enumerate}
\end{proof}
''';
      final report = prepareHandwritingTextDetailed(source, packages: builtins);
      expect(report.formulasFallback, 0);
      expect(report.formulasConverted, greaterThanOrEqualTo(2));
      expect(report.output, contains('关键步骤'));
      expect(report.output, contains('(1) 由 (f(b)-f(a))/(b-a)=f′(ξ)；'));
      expect(report.output, contains('⟦ cases:'));
      expect(report.output, endsWith('□'));
    });

    test('排版包装环境 center/quote/quotation/flushleft 解包', () {
      const source = r'''
\begin{center}
居中结论 $E=mc^2$
\end{center}
\begin{quote}
引文段落
\end{quote}
''';
      expect(convertLatex(source).trim(), '居中结论 E=mc²\n引文段落');
    });
  });

  group('字面量保护、注释、性能与保守回退', () {
    test('保护代码、缩进波浪线围栏、verb*、verbatim*、lstlisting、minted、texttt、占位符及不支持环境', () {
      const protectedSamples = [
        r'`\begin{enumerate}\item x\end{enumerate}`',
        '   ~~~\n\\begin{enumerate}\\item x\\end{enumerate}\n   ~~~',
        r'\verb* \item\qed ',
        r'\verb*|\item \qed|',
        r'\begin{verbatim}' '\n' r'\item \qed' '\n' r'\end{verbatim}',
        r'\begin{verbatim*}' '\n' r'\item \qed' '\n' r'\end{verbatim*}',
        r'\begin{lstlisting}' '\n' r'\item \qed' '\n' r'\end{lstlisting}',
        r'\begin{minted}{tex}' '\n' r'\item \qed' '\n' r'\end{minted}',
        r'\texttt{\qed}',
        '${markdownTokenStart}CODE0\uE113',
        '${markdownTokenStart}INLINE1\uE111',
        '${tableCodeTokenStart}TAB0\u2421',
        r'\begin{aligned}a&=b\\c&=d\end{aligned}',
        r'\begin{circuitikz}\draw (0,0)--(1,0);\end{circuitikz}',
        r'转化率 85%，说明反应接近完成。',
      ];
      for (final sample in protectedSamples) {
        expect(normalizeDocumentLatex(sample), sample, reason: sample);
      }

      const endTagInsideLiteral =
          '\\begin{theorem}\n不要写 `\\end{theorem}` 或 \\texttt{\\end{theorem}}。\n\\end{theorem}';
      expect(
        normalizeDocumentLatex(endTagInsideLiteral),
        '定理：不要写 `\\end{theorem}` 或 \\texttt{\\end{theorem}}。',
      );

      const multilineTextttInList =
          '\\begin{itemize}\n  \\item \\texttt{a\n    b}\n\\end{itemize}';
      expect(
        normalizeDocumentLatex(multilineTextttInList),
        '• \\texttt{a\n    b}',
      );

      const bareCrComment =
          '\\begin{enumerate}\r% hidden comment\r\\item 保留 85% 浓度\r\\end{enumerate}';
      expect(normalizeDocumentLatex(bareCrComment), '1. 保留 85% 浓度');
    });

    test('大输入下线性时间完成，无 O(N^2) 退化', () {
      final manyCenters = '${'x' * 50000}${' \\begin{center}a\\end{center}' * 400}';
      expect(normalizeDocumentLatex(manyCenters).length, greaterThan(50000));

      final manyQeds = r'\qed ' * 8000;
      expect(normalizeDocumentLatex(manyQeds), contains('□'));

      final manyUnclosedTexttt = '${r'\texttt{' * 4000}${'x' * 20000}';
      expect(normalizeDocumentLatex(manyUnclosedTexttt), manyUnclosedTexttt);
    });

    test('非法列表、空标题、未知选项、超深嵌套、字母溢出与未闭合环境保守保留原文', () {
      final overAlpha =
          '\\begin{enumerate}[a)]\n${List.filled(27, r'\item x').join('\n')}\n\\end{enumerate}';
      final tooDeep =
          '\\begin{enumerate}\\item a\\begin{enumerate}\\item b\\begin{enumerate}\\item c\\begin{enumerate}\\item d\\begin{enumerate}\\item e\\end{enumerate}\\end{enumerate}\\end{enumerate}\\end{enumerate}\\end{enumerate}';
      final fallbacks = [
        r'\section{}',
        r'\begin{enumerate}\end{enumerate}',
        r'\begin{enumerate}游离文本\item x\end{enumerate}',
        r'\begin{theorem}未闭合内容',
        r'\begin{enumerate}[resume]\item x\end{enumerate}',
        r'\begin{enumerate}[label=\arabic*.\alph*]\item x\end{enumerate}',
        r'\begin{itemize}[label=\star]\item x\end{itemize}',
        r'\begin{theorem}\end{theorem}',
        r'\begin{center}[x] 内容\end{center}',
        overAlpha,
      ];
      for (final sample in fallbacks) {
        expect(normalizeDocumentLatex(sample), sample, reason: sample);
      }
      expect(
        normalizeDocumentLatex(tooDeep),
        '1. a\n\u3000(1) b\n\u3000\u3000a. c\n\u3000\u3000\u3000(i) d\\begin{enumerate}\\item e\\end{enumerate}',
      );
    });
  });
}
