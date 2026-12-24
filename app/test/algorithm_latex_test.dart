import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/algorithm_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  test('完整 algorithm 与 algpseudocode 伪代码转写（含行号、缩进、Call 与注释）', () {
    const source = r'''
\begin{algorithm}[htbp]
\caption{欧几里得算法（Euclid）}
\label{alg:euclid}
\begin{algorithmic}[1]
\Require 整数 $a, b \ge 0$
\Ensure $\gcd(a, b)$
\Function{Euclid}{$a, b$} \Comment{递归/迭代求最大公约数}
  \While{$b \neq 0$}
    \State $r \gets a \bmod b$
    \State $a \gets b$
    \State $b \gets r$
  \EndWhile
  \State \Return $a$
\EndFunction
\Statex
\Procedure{Demo}{$L, R$}
  \If{$L < R$}
    \State $m \gets \Call{Merge}{\Call{Sort}{L}, \Call{Sort}{R}}$
  \ElsIf{$L = R$}
    \State \Call{Touch}{$L$}
  \Else
    \State \Comment{空区间跳过}
  \EndIf
  \For{$i = 1$ to $n$}
    \State $s \gets s + i$
  \EndFor
  \ForAll{$v \in V$}
    \State $\textproc{Visit}(v)$
  \EndFor
  \Repeat
    \State $x \gets x - 1$
  \Until{$x = 0$}
  \Loop
    \State \Return $x$
  \EndLoop
\EndProcedure
\end{algorithmic}
\end{algorithm}
''';
    final out = prepareHandwritingText(source);
    expect(out, contains('算法：欧几里得算法（Euclid）'));
    expect(out, isNot(contains(r'\label')));
    expect(out, isNot(contains(r'\begin{algorithm')));
    expect(out, contains('前置条件：整数 a,b≥0'));
    expect(out, contains('后置条件：gcd(a,b)'));
    expect(out, contains('1: function Euclid(a,b)  // 递归/迭代求最大公约数'));
    expect(out, contains('2: \u3000while b≠0 do'));
    expect(out, contains('3: \u3000\u3000r←a mod b'));
    expect(out, contains('6: \u3000end while'));
    expect(out, contains('7: \u3000return a'));
    expect(out, contains('8: end function'));
    expect(out, contains('11: \u3000\u3000m←Merge(Sort(L),Sort(R))'));
    expect(out, contains('13: \u3000\u3000Touch(L)'));
    expect(out, contains('15: \u3000\u3000// 空区间跳过'));
    expect(out, contains('17: \u3000for i=1 to n do'));
    expect(out, contains('20: \u3000for all v∈V do'));
    expect(out, contains('21: \u3000\u3000Visit(v)'));
    expect(out, contains('23: \u3000repeat'));
    expect(out, contains('25: \u3000until x=0'));
    expect(out, contains('26: \u3000loop'));
    expect(out, contains('28: \u3000end loop'));
    // 两遍整理幂等
    expect(prepareHandwritingText(out), out);
    // 直接调用 convertLatex 也生效
    expect(convertLatex(source), contains('1: function Euclid(a,b)'));
  });

  test('旧式全大写 algorithmic 与关键词宏转换', () {
    const source = r'''
\begin{algorithmic}[1]
\REQUIRE $x \ge 0$
\ENSURE $y$
\STATE $f \gets \TRUE$
\IF{$x > 0$ \AND \NOT $f$}
  \STATE $y \gets \FALSE$
\ELSIF{$x = 0$ \OR $f$}
  \FOR{$i \gets 1$ \TO $n$}
    \STATE $s \gets s + i$
  \ENDFOR
\ELSE
  \FOR{$j \gets n$ \DOWNTO $1$}
    \STATE $s \gets s - j$
  \ENDFOR
\ENDIF
\RETURN $s$ \COMMENT{输出结果}
\end{algorithmic}
''';
    // 注意：\RETURN 在旧式语法里也常见于 \STATE 之后，此处测试独立 \STATE \RETURN
    final validSource = source.replaceFirst(
      r'\RETURN $s$ \COMMENT{输出结果}',
      r'\STATE \RETURN $s$ \COMMENT{输出结果}',
    );
    final out = prepareHandwritingText(validSource);
    expect(out, contains('前置条件：x≥0'));
    expect(out, contains('后置条件：y'));
    expect(out, contains('1: f←true'));
    expect(out, contains('2: if x>0 and not f then'));
    expect(out, contains('3: \u3000y←false'));
    expect(out, contains('4: else if x=0 or f then'));
    expect(out, contains('5: \u3000for i←1 to n do'));
    expect(out, contains('9: \u3000for j←n downto 1 do'));
    expect(out, contains('13: return s  // 输出结果'));
    // 独立 \RETURN（非 \STATE）按安全回退保留原文
    expect(convertLatex(source), source);
  });

  test('无行号、步长行号与中英文标题前缀去重', () {
    const unnumbered = r'''
\begin{algorithmic}
\State $a \gets 1$
\State $b \gets 2$
\end{algorithmic}
''';
    expect(prepareHandwritingText(unnumbered), 'a←1\nb←2');

    const zeroStep = r'''
\begin{algorithmic}[0]
\State $a \gets 1$
\end{algorithmic}
''';
    expect(prepareHandwritingText(zeroStep), 'a←1');

    const stepTwo = r'''
\begin{algorithmic}[2]
\State $a \gets 1$
\State $b \gets 2$
\State $c \gets 3$
\State $d \gets 4$
\end{algorithmic}
''';
    expect(
      prepareHandwritingText(stepTwo),
      '\u3000a←1\n2: b←2\n\u3000c←3\n4: d←4',
    );

    const prefixedZh = r'''
\begin{algorithm}
\caption{算法 1 二分查找}
\begin{algorithmic}
\State $m \gets 0$
\end{algorithmic}
\end{algorithm}
''';
    expect(prepareHandwritingText(prefixedZh), '算法 1 二分查找\nm←0');

    const englishAlg = r'''
\begin{algorithm*}
\caption{\textbf{Binary Search}}
\begin{algorithmic}
\State $m \gets 0$
\end{algorithmic}
\end{algorithm*}
''';
    expect(prepareHandwritingText(englishAlg), 'Algorithm: Binary Search\nm←0');

    const prefixedEn = r'''
\begin{algorithm}
\caption{Algorithm 2 DFS}
\begin{algorithmic}
\State $v \gets 0$
\end{algorithmic}
\end{algorithm}
''';
    expect(prepareHandwritingText(prefixedEn), 'Algorithm 2 DFS\nv←0');
  });

  test('代码块、反引号、verb、百分号与纯 Markdown 清洗保持字面边界', () {
    const fenced = '```latex\n\\begin{algorithmic}\n\\State \$x\\gets 1\$\n\\end{algorithmic}\n```';
    expect(prepareHandwritingText(fenced), contains(r'\begin{algorithmic}'));

    const inline = r'`\begin{algorithmic}\State x\end{algorithmic}`';
    expect(prepareHandwritingText(inline), contains(r'\begin{algorithmic}'));

    const verb = r'\verb|\begin{algorithmic}\State x\end{algorithmic}|';
    expect(normalizeAlgorithmLatex(verb), verb);

    const percent = '进度 50%，然后\n\\begin{algorithmic}\n\\State \$x=1\$\n\\end{algorithmic}';
    expect(prepareHandwritingText(percent), '进度 50%，然后\nx=1');

    const plainAlg = r'''
\begin{algorithmic}
\State $x \gets 1$
\end{algorithmic}
''';
    // cleanMarkdown 不传 transformMath 时绝不执行 LaTeX 转换
    expect(cleanMarkdown(plainAlg), contains(r'\begin{algorithmic}'));
  });

  test('列表后紧跟缩进伪代码保持两遍幂等且不丢失缩进', () {
    const source = '''
- 要点一
\\begin{algorithmic}[1]
\\If{\$x > 0\$}
  \\State \$y \\gets 1\$
\\EndIf
\\end{algorithmic}
''';
    final pass1 = prepareHandwritingText(source);
    expect(pass1, contains('2: \u3000y←1'));
    expect(prepareHandwritingText(pass1), pass1);
  });

  test('非法嵌套、错配、algorithm2e 与超限写法完整回退原文', () {
    const cases = [
      // 未闭合 If
      r'\begin{algorithmic}\If{$x>0$}\State $y=1$\end{algorithmic}',
      // 错配 While / EndIf
      r'\begin{algorithmic}\While{$x>0$}\State $y=1$\EndIf\end{algorithmic}',
      // 重复 Else
      r'\begin{algorithmic}\If{$x>0$}\Else\Else\EndIf\end{algorithmic}',
      // Else 后 ElsIf
      r'\begin{algorithmic}\If{$x>0$}\Else\ElsIf{$x<0$}\EndIf\end{algorithmic}',
      // algorithm2e
      r'\begin{algorithm}\KwIn{$x$}\SetAlgoLined\end{algorithm}',
      // 非法行号步长
      r'\begin{algorithmic}[abc]\State $x=1$\end{algorithmic}',
      // Else 后裸文本（缺 \State）
      r'\begin{algorithmic}\If{$x>0$}\Else $x=1$\EndIf\end{algorithmic}',
      // 非法过程名（未转义 %）
      r'\begin{algorithmic}\State $\Call{A%B}{x}$\end{algorithmic}',
      // 空白 \State
      r'\begin{algorithmic}\State \end{algorithmic}',
      // 非法浮动参数
      r'\begin{algorithm}[xyz]\begin{algorithmic}\State $x=1$\end{algorithmic}\end{algorithm}',
      // 纯空白、\\、\- 过程名
      r'\begin{algorithmic}\State $\Call{   }{x}$\end{algorithmic}',
      r'\begin{algorithmic}\State $\Call{A\\B}{x}$\end{algorithmic}',
      r'\begin{algorithmic}\State $\Call{A\-B}{x}$\end{algorithmic}',
      r'\begin{algorithmic}\State $\textproc{   }$\end{algorithmic}',
      r'\begin{algorithmic}\Function{   }{x}\EndFunction\end{algorithmic}',
      // 超出步长 100
      r'\begin{algorithmic}[101]\State $x=1$\end{algorithmic}',
    ];
    for (final sample in cases) {
      expect(normalizeAlgorithmLatex(sample), sample, reason: sample);
    }

    // 超出长度 16000
    final tooLong =
        '\\begin{algorithmic}\\State ${'x' * 16001}\\end{algorithmic}';
    expect(normalizeAlgorithmLatex(tooLong), tooLong);

    // 超出嵌套深度 16
    final tooDeep =
        '\\begin{algorithmic}${'\\If{\$x>0\$}' * 17}\\State \$x=1\$${'\\EndIf' * 17}\\end{algorithmic}';
    expect(normalizeAlgorithmLatex(tooDeep), tooDeep);

    // 超出输出行数 256
    final tooManyLines =
        '\\begin{algorithmic}${'\\State \$x=1\$\n' * 257}\\end{algorithmic}';
    expect(normalizeAlgorithmLatex(tooManyLines), tooManyLines);
  });

  test('行内末尾转义空格、step=2 文档首行幂等与关键词紧邻公式回归', () {
    // 末尾 \Return / \AND / \ 不再裁掉转义空格破坏 $ 闭合
    expect(
      normalizeAlgorithmLatex(r'\begin{algorithmic}\State $\Return$\end{algorithmic}'),
      r'$\text{return}$',
    );
    expect(
      normalizeAlgorithmLatex(r'\begin{algorithmic}\State $x \AND$\end{algorithmic}'),
      r'$x \ \text{and}$',
    );
    expect(
      normalizeAlgorithmLatex(r'\begin{algorithmic}\State $\text{a}\ $\end{algorithmic}'),
      r'$\text{a}\ $',
    );
    expect(
      normalizeAlgorithmLatex(r'\begin{algorithmic}\State \Return\ \end{algorithmic}'),
      r'return\ ',
    );
    expect(
      prepareHandwritingText(r'\begin{algorithmic}\State $\Return$\end{algorithmic}'),
      'return',
    );

    // 文档开头 step=2 的全角缩进经两遍 prepareHandwritingText 严格幂等
    const startStepTwo = r'''
\begin{algorithmic}[2]
\State $a \gets 1$
\State $b \gets 2$
\State $c \gets 3$
\State $d \gets 4$
\end{algorithmic}
''';
    final pass1 = prepareHandwritingText(startStepTwo);
    expect(pass1, '\u3000a←1\n2: b←2\n\u3000c←3\n4: d←4');
    expect(prepareHandwritingText(pass1), pass1);

    // 旧式关键词紧邻 $ 不粘连
    expect(
      prepareHandwritingText(
        r'\begin{algorithmic}\If{$x>0$\AND$y>0$}\For{$i=1$\TO$n$}\State $s \gets i$\EndFor\EndIf\end{algorithmic}',
      ),
      'if x>0 and y>0 then\n\u3000for i=1 to n do\n\u3000\u3000s←i\n\u3000end for\nend if',
    );
    expect(
      prepareHandwritingText(r'\begin{algorithmic}\State $x$ \XOR $y$\end{algorithmic}'),
      'x xor y',
    );

    // 独立 \Comment{   } 无尾空格，\Input/\Output 与内嵌 \label 剥离，多 algorithmic 块与纯 \r 注释
    const extras =
        '\\begin{algorithm}\n\\caption[短标题]{欧几里得\\label{alg:e}}\n'
        '\\begin{algorithmic}\n\\Input \$a\$\n\\Output \$b\$\n\\Comment{   }\n'
        '\\State \$c = 1\$ % 注释\r\\State \$d = 2\$\n\\State 50\\% 完成\n'
        '\\end{algorithmic}\n\\begin{algorithmic}\n\\State \$e = 3\$\n\\end{algorithmic}\n\\end{algorithm}';
    final extrasOut = normalizeAlgorithmLatex(extras);
    expect(extrasOut, contains('算法：欧几里得'));
    expect(extrasOut, isNot(contains(r'\label')));
    expect(extrasOut, contains('输入：\$a\$'));
    expect(extrasOut, contains('输出：\$b\$'));
    expect(
      normalizeAlgorithmLatex(
        '\\begin{algorithmic}\n\\Require \$x > 0\$\n\\Ensure \$y > 0\$\n\\end{algorithmic}',
      ),
      'Require: \$x > 0\$\nEnsure: \$y > 0\$',
    );
    expect(extrasOut, contains('\n//\n'));
    expect(extrasOut, contains('\$c = 1\$'));
    expect(extrasOut, contains('\$d = 2\$'));
    expect(extrasOut, contains('50\\% 完成'));
    expect(extrasOut, contains('\$e = 3\$'));

    // preparedCodeOpen...Close 帧内反引号不干扰帧外算法块，且 $a$$b$ 不错配
    final framed = encodePreparedCode('`literal');
    expect(
      normalizeAlgorithmLatex('$framed \\begin{algorithmic}\\State \$a\$\$b\$\\end{algorithmic} `tail`'),
      '$framed \$a\$\$b\$ `tail`',
    );
    expect(
      normalizeAlgorithmLatex(r'\(\begin{algorithmic}\State x\end{algorithmic}\)'),
      r'\(\begin{algorithmic}\State x\end{algorithmic}\)',
    );
    expect(
      normalizeAlgorithmLatex(r'\[\begin{algorithmic}\State x\end{algorithmic}\]'),
      r'\[\begin{algorithmic}\State x\end{algorithmic}\]',
    );
    expect(
      normalizeAlgorithmLatex(r'\verb*|\begin{algorithmic}\State x\end{algorithmic}|'),
      r'\verb*|\begin{algorithmic}\State x\end{algorithmic}|',
    );
    expect(
      prepareHandwritingText(
        '\\begin{algorithmic}\n\\If{\$x>0\$}\n  \\Comment{分支说明}\n  \\State \$y \\gets 1\$\n\\EndIf\n\\end{algorithmic}',
      ),
      'if x>0 then\n\u3000// 分支说明\n\u3000y←1\nend if',
    );
    expect(
      normalizeAlgorithmLatex(r'\begin{algorithmic}\State \textbf\end{algorithmic}'),
      r'\begin{algorithmic}\State \textbf\end{algorithmic}',
    );
  });
}
