import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/prose_latex.dart';

void main() {
  test('交叉引用支持 tag-label 关联、学术前缀、多键合并、防重复与非法回退', () {
    const doc = '''
\\[\\nabla\\cdot\\mathbf{E}=\\frac{\\rho}{\\varepsilon_0}\\tag{1}\\label{eq:gauss}\\]
由式~\\eqref{eq:gauss}、\\eqref{eq:gauss} 与 \\cref{thm:stokes} 可知：
\\begin{align}
a&=b\\tag{2.1}\\label{eq:a}\\\\
c&=d\\tag*{(*)}\\label{eq:b}
\\end{align}
见 \\cref{eq:a,eq:b}、定理~\\ref{thm:stokes}、图~\\autoref{fig:1}、\\autoref{sec:3.2}。
''';
    final out = prepareHandwritingText(doc);
    expect(out, contains('由式 (1)、(1) 与 定理 stokes 可知：'));
    expect(out, contains('见 式 (2.1)、(*)'));
    expect(out, contains('定理 stokes'));
    expect(out, contains('图 1'));
    expect(out, contains('第 3.2 节'));
    expect(prepareHandwritingText(out), out);

    // English context & \Cref / \cref / \pageref / \ref*
    expect(
      normalizeProseLatex(r'See \cref{eq:1,eq:2}, \Cref{thm:2.1}, and Fig.~\ref*{fig:3} on p.~\pageref{sec:4}.'),
      'See eqs. (1), (2), Theorem 2.1, and Fig. 3 on p. 4.',
    );
    expect(
      normalizeProseLatex(r'See Eq.~\eqref{eq:1} and Theorem~\autoref{thm:2}.'),
      'See Eq. (1) and Theorem 2.',
    );
    // Display math text box cross-reference does not leak raw \eqref.
    expect(
      prepareHandwritingText(
        r'\[\nabla\cdot E = 0 \text{ (by~\eqref{eq:gauss})}\]',
      ),
      isNot(contains(r'\eqref')),
    );
    // Unprefixed unknown key and invalid keys.
    expect(normalizeProseLatex(r'\ref{customKey}'), 'customKey');
    expect(normalizeProseLatex(r'\eqref{}'), r'\eqref{}');
    expect(normalizeProseLatex(r'\ref{eq:}'), r'\ref{eq:}');
    expect(normalizeProseLatex(r'\eqref{eq:1,eq:2}'), r'\eqref{eq:1,eq:2}');
    expect(normalizeProseLatex(r'\ref{a b}'), r'\ref{a b}');
    // Prose \label removal and indent cleanup.
    expect(normalizeProseLatex('   \\label{sec:intro}\n正文'), '\n正文');
    expect(normalizeProseLatex('前\\label{x}后'), '前后');
  });

  test('文献引用与 nocite 支持单/双可选参数及嵌套波浪符', () {
    const cases = <String, String>{
      r'\cite{rudin1976}': '[rudin1976]',
      r'\cite*{rudin1976,ahlfors1979}': '[rudin1976, ahlfors1979]',
      r'\cite[p.~42]{knuth1997}': '[knuth1997, p. 42]',
      r'\cite[定理~2.1]{rudin1976}': '[rudin1976, 定理 2.1]',
      r'\citep[see][ch.~2]{bishop2006}': '[see bishop2006, ch. 2]',
      r'\citet{evans2010}\nocite{*}': '[evans2010]',
      r'\parencite[p.~5]{lee2013}': '[lee2013, p. 5]',
      r'\cite{}': r'\cite{}',
      r'\cite{bad key}': r'\cite{bad key}',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      expect(normalizeProseLatex(input), expected, reason: input);
    }
    expect(normalizeProseLatex(r'a\nocite{foo,bar}b'), 'ab');
  });

  test('脚注支持中英文格式化、句号去重、公式/交叉引用递归与回退', () {
    expect(
      prepareHandwritingText(r'参见定理\footnote{假设边界光滑且 $f(x)\ge 0$。}'),
      '参见定理（注：假设边界光滑且 f(x)≥0）',
    );
    expect(
      prepareHandwritingText(
        '\\[x=1\\tag{1}\\label{eq:one}\\]\n说明\\footnote[2]{由式~\\eqref{eq:one} 得到。}',
      ),
      contains('说明（注：由式 (1) 得到）'),
    );
    expect(
      normalizeProseLatex(r'This holds\footnote{Assuming continuity.}.'),
      'This holds (Note: Assuming continuity).',
    );
    expect(
      normalizeProseLatex(r'This holds\footnote{Assuming continuity.}'),
      'This holds (Note: Assuming continuity.)',
    );
    expect(normalizeProseLatex(r'\footnote{}'), r'\footnote{}');
    expect(normalizeProseLatex(r'\footnote[abc]{x}'), r'\footnote[abc]{x}');
  });

  test('url、href 与散文徽标/符号正确转换', () {
    const cases = <String, String>{
      r'\url{https://example.com/~user/notes}': 'https://example.com/~user/notes',
      r'\href{https://example.com/~a}{讲义第~1~节}': '讲义第 1 节',
      r'\href{#sec:1}{}': '#sec:1',
      r'\href{javascript:alert(1)}{x}': r'\href{javascript:alert(1)}{x}',
      r'\LaTeX{} 与 \LaTeXe 与 \TeX{}': 'LaTeX 与 LaTeX2ε 与 TeX',
      r'\S{}3.2、\P{}1、\copyright{}2026、\textregistered、\texttrademark':
          '§3.2、¶1、©2026、®、™',
      r'\euro 10、\pounds 5、\yen 100、\dag、\ddag、\textellipsis':
          '€ 10、£ 5、¥ 100、†、‡、...',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      expect(normalizeProseLatex(input), expected, reason: input);
    }
  });

  test('波浪符转换防断行连接符并保留区间、路径、URL 与删除线', () {
    const cases = <String, String>{
      r'第~1~题，约~5~m，重~10.5~kg': '第 1 题，约 5 m，重 10.5 kg',
      r'Fig.~1, Eq.~(2), Sec.~3.1, p.~42, Dr.~Smith':
          'Fig. 1, Eq. (2), Sec. 3.1, p. 42, Dr. Smith',
      r'Theorem~2.1 and lemma~3': 'Theorem 2.1 and lemma 3',
      r'式~\eqref{eq:1}': '式 (1)',
      r'区间 0~1，室温 20~25 °C，范围 A~Z、x~y':
          '区间 0~1，室温 20~25 °C，范围 A~Z、x~y',
      r'路径 ~/notes/ch1.tex 与 ~alice/doc.md':
          '路径 ~/notes/ch1.tex 与 ~alice/doc.md',
      r'网址 https://mit.edu/~18.06/notes': '网址 https://mit.edu/~18.06/notes',
      r'~~删除线~~': '~~删除线~~',
      r'转义 \~a': r'转义 \~a',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      expect(normalizeProseLatex(input), expected, reason: input);
    }
  });

  test('保护代码块、行内反引号、verb、texttt、双反斜线并保持线性耗时', () {
    for (final literal in [
      r'```\n\eqref{eq:1} \cite{a} 第~1~题\n```',
      r'`\eqref{eq:1} \LaTeX`',
      r'\verb|\eqref{eq:1} \cite{a} 第~1~题|',
      r'\verb*|$\footnote{x}$|',
      r'\texttt{\eqref{eq:1} \LaTeX}',
      r'\\eqref{eq:1}',
      r'\begin{verbatim}\cite{a} \footnote{b}\end{verbatim}',
      r'\begin{lstlisting}\ref{fig:1}\end{lstlisting}',
      r'\verb|$| 与 \eqref{eq:2}',
    ]) {
      final out = normalizeProseLatex(literal);
      if (literal == r'\verb|$| 与 \eqref{eq:2}') {
        expect(out, r'\verb|$| 与 (2)');
      } else {
        expect(out, literal, reason: literal);
      }
    }

    final big = List.filled(4000, r'第~1~题见\cref{eq:1}\cite{a}。').join('\n');
    final sw = Stopwatch()..start();
    final bigOut = normalizeProseLatex(big);
    sw.stop();
    expect(bigOut, contains('第 1 题见式 (1)[a]。'));
    expect(sw.elapsedMilliseconds, lessThan(2000));
  });

  test('回归：跨片段 wrapper、紧邻数学波浪符、真实占位符与复杂方程标签', () {
    // Must-fix #1: unclosed $ inside footnote must not duplicate text; \href tail keeps math.
    expect(
      normalizeProseLatex(r'a\footnote{$1$ and $5} b $c$'),
      r'a\footnote{$1$ and $5} b $c$',
    );
    expect(
      prepareHandwritingText(r'\href{https://example.com/a}{x}$y$'),
      'xy',
    );
    expect(
      normalizeProseLatex(r'见 \url{https://example.com/~a} 与 \href{https://example.com/~b}{讲义}。'),
      '见 https://example.com/~a 与 讲义。',
    );

    // Must-fix #3 & Should-fix #5: tildes adjacent to math segments and zero-arg prose symbols.
    expect(normalizeProseLatex(r'Eq.~$1$'), r'Eq. $1$');
    expect(normalizeProseLatex(r'Fig.~\(x\)'), r'Fig. \(x\)');
    expect(normalizeProseLatex(r'Theorem~$2$'), r'Theorem $2$');
    expect(normalizeProseLatex(r'设~$x>0$'), r'设 $x>0$');
    expect(normalizeProseLatex(r'共~$n$~个'), r'共 $n$ 个');
    expect(normalizeProseLatex(r'$5$~kg'), r'$5$ kg');
    expect(normalizeProseLatex(r'$x$~y'), r'$x$~y');
    expect(normalizeProseLatex(r'\S~3.2、\P~1、\copyright~2026、\euro~10、\LaTeX~2'),
        '§ 3.2、¶ 1、© 2026、€ 10、LaTeX 2');
    expect(normalizeProseLatex(r'约~5~μm，重~10~°C'), '约 5 μm，重 10 °C');
    expect(normalizeProseLatex(r'\\~a'), r'\\~a');

    // Should-fix #1: nested matrix inside equation & \texttt fake tag/label.
    const eqDoc = r'''
\begin{equation}\label{eq:mat}
A=\begin{pmatrix}1&2\\3&4\end{pmatrix}\tag{1}
\end{equation}
\texttt{\tag{9}\label{eq:fake}}
由式~\eqref{eq:mat} 与 \eqref{eq:fake} 可知。
''';
    expect(
      normalizeProseLatex(eqDoc),
      contains('由式 (1) 与 (fake) 可知。'),
    );

    // Should-fix #3: bilingual doc English line starting after math, and footnote after math.
    expect(
      normalizeProseLatex('中文标题\nConsider \$x > 0\$, see \\cref{eq:1}.'),
      contains('see eq. (1).'),
    );
    expect(
      prepareHandwritingText(r'See $x$\footnote{Continuity.}'),
      'See x (Note: Continuity.)',
    );

    // Should-fix #4 & #6: multiline label/nocite indent cleanup & CJK multi-key sec/ch.
    expect(normalizeProseLatex('a\n   \\label{sec:intro}\n正文'), 'a\n\n正文');
    expect(normalizeProseLatex('a\n   \\nocite{foo}\n正文'), 'a\n\n正文');
    expect(normalizeProseLatex(r'见\cref{sec:1,sec:2}与\cref{ch:1,ch:2}'),
        '见第 1、2 节与第 1、2 章');
    expect(normalizeProseLatex(r'见第~\autoref{sec:3.2}'), '见第 3.2 节');

    // Should-fix #7 & #8: \verb inside footnote, invalid \footnote[abc], bare URLs & mailto/www.
    expect(
      normalizeProseLatex(r'说明\footnote{use \verb|}| and $x$。}'),
      r'说明（注：use \verb|}| and $x$）',
    );
    expect(
      normalizeProseLatex(r'\footnote[abc]{\LaTeX}'),
      r'\footnote[abc]{\LaTeX}',
    );
    expect(
      normalizeProseLatex(r'\url{mailto:a_b@example.com} 与 \url{www.example.com/~u}'),
      'mailto:a_b@example.com 与 www.example.com/~u',
    );
    expect(
      normalizeProseLatex(r'\cite[见 https://example.com/~u 和 `\eqref{eq:1}`]{k}'),
      r'[k, 见 https://example.com/~u 和 `\eqref{eq:1}`]',
    );

    // Must-fix #2: real internal placeholder tokens (\uFDD0 / \u2420 / doubled \u2063).
    const hwTok = '\uFDD0HW0\uE101';
    const hwStarTok = '\uFDD0HWSTAR1\uE101';
    const codeTok = '\uFDD0CODE2\uE111';
    const cellTok = '\uFDD0CELL3\uE131';
    const prepTok = '\u2420PREPARED4\u2421';
    const encoded = '\u2063\u2060\\eqref{eq:1}\u2063\u2063\u2064tail\u2063\u2064';
    for (final tok in [hwTok, hwStarTok, codeTok, cellTok, prepTok, encoded]) {
      expect(normalizeProseLatex(tok), tok);
    }

    // Should-fix #2: many unclosed \ref{ with a distant closing } remain linear;
    // only the final balanced \ref{a} resolves to a.
    final unclosed = '${List.filled(2000, r'\ref{a').join(' ')}}';
    final expectedUnclosed = '${List.filled(1999, r'\ref{a').join(' ')} a';
    final sw2 = Stopwatch()..start();
    final unclosedOut = normalizeProseLatex(unclosed);
    sw2.stop();
    expect(unclosedOut, expectedUnclosed);
    expect(sw2.elapsedMilliseconds, lessThan(1500));
  });
}
