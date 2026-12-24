import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/math_environment_latex.dart';
import 'package:handwriting_app/utils/math_segments.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  group('displaymath 与 math 环境', () {
    test('独立 displaymath 与紧邻中文的行内 math 转写', () {
      expect(
        convertLatex(
          r'\begin{displaymath}'
          '\n'
          r'\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}'
          '\n'
          r'\end{displaymath}',
        ),
        '∫₀^(∞)e^(-x²) dx=(√(π))/(2)',
      );
      expect(
        convertLatex(r'满足\begin{math}\alpha^2 + \beta^2 = 1\end{math}且收敛。'),
        '满足α²+β²=1且收敛。',
      );
      expect(
        convertLatex(r'\begin{math}x^2\end{math}'),
        'x²',
      );
    });

    test('scanMathSegments 区分行内 math 与陈列 displaymath/eqnarray', () {
      final mathSeg = scanMathSegments(r'\begin{math}a+b\end{math}').single;
      expect(mathSeg.math, isTrue);
      expect(mathSeg.display, isFalse);

      final displaySeg =
          scanMathSegments(r'\begin{displaymath}a+b\end{displaymath}').single;
      expect(displaySeg.math, isTrue);
      expect(displaySeg.display, isTrue);

      final eqnSeg =
          scanMathSegments(r'\begin{eqnarray}a & = & b\end{eqnarray}').single;
      expect(eqnSeg.math, isTrue);
      expect(eqnSeg.display, isTrue);
    });

    test('displaymath 内嵌 dcases、Vmatrix、bm 与 physics 微分宏', () {
      expect(
        convertLatex(
          r'\begin{displaymath}\begin{dcases} x & x > 0 \\ -x & x \le 0 \end{dcases}\end{displaymath}',
        ),
        '⟦ cases: x  x>0 ; -x  x≤0 ⟧',
      );
      expect(
        convertLatex(
          r'\begin{displaymath}\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}\end{displaymath}',
        ),
        '⟦ Vmatrix: a  b ; c  d ⟧',
      );
      expect(
        convertLatex(r'\begin{displaymath}\bm{v} = \dv{x}{t}\end{displaymath}'),
        'v=(dx)/(dt)',
      );
      expect(
        convertLatex(r'\begin{displaymath}\pdv{u}{t} = \alpha \pdv[2]{u}{x}\end{displaymath}'),
        '(∂u)/(∂t)=α(∂²u)/(∂x²)',
      );
    });

    test('Markdown 表格单元格中的 math 与 displaymath 环境正常解包', () {
      const table = '| 项 | 条件 |\n|---|---|\n| 单位圆 | \\begin{math}\\alpha^2 + \\beta^2 = 1\\end{math} |';
      expect(
        prepareHandwritingText(table, tableMode: 'latex'),
        '⟦ ── ; | 项 | 条件 | ; ── ; | 单位圆 | α²+β²=1 | ; ── ⟧',
      );
      const displayTable = '| 项 | 公式 |\n|---|---|\n| 积分 | \\begin{displaymath}\\int_0^1 x\\,dx = \\frac{1}{2}\\end{displaymath} |';
      expect(
        prepareHandwritingText(displayTable, tableMode: 'latex'),
        '⟦ ── ; | 项 | 公式 | ; ── ; | 积分 | ∫₀¹x dx=½ | ; ── ⟧',
      );
    });
  });

  group('eqnarray 与 eqnarray* 环境', () {
    test('三列 rcl 控制论部分分式推导不产生双空格', () {
      expect(
        convertLatex(
          r'\begin{eqnarray}'
          '\n'
          r'G(s) & = & \frac{K}{s(s+1)} \\'
          '\n'
          r'& = & \frac{K}{s} - \frac{K}{s+1}'
          '\n'
          r'\end{eqnarray}',
        ),
        'G(s)=(K)/(s(s+1))\n=(K)/(s)-(K)/(s+1)',
      );
    });

    test('第二列控制词关系符与第三列不粘连，续行空前两列保留符号', () {
      expect(
        convertLatex(
          r'\begin{eqnarray*}'
          '\n'
          r'x & \le & y + 1 \\'
          '\n'
          r'& < & z'
          '\n'
          r'\end{eqnarray*}',
        ),
        'x≤y+1\n<z',
      );
      expect(
        convertLatex(
          r'\begin{eqnarray*}'
          '\n'
          r'f(x) & \approx & f(a) + f' "'" r'(a)(x-a) \\'
          '\n'
          r'& & + \frac{1}{2}f' "''" r'(a)(x-a)^2'
          '\n'
          r'\end{eqnarray*}',
        ),
        'f(x)≈f(a)+f′(a)(x-a)\n+½f′′(a)(x-a)²',
      );
    });

    test('lefteqn 长左端、1/2 列行、尾随 \\\\、间距参数与下一行对易子方括号', () {
      expect(
        convertLatex(
          r'\begin{eqnarray*}'
          '\n'
          r'\lefteqn{f(x+h) - f(x)} \\'
          '\n'
          r'& = & f' "'" r'(x)h + \frac{1}{2}f' "''" r'(x)h^2 + o(h^2)'
          '\n'
          r'\end{eqnarray*}',
        ),
        'f(x+h)-f(x)\n=f′(x)h+½f′′(x)h²+o(h²)',
      );
      expect(
        convertLatex(
          r'\begin{eqnarray} a + b \\ c & = d \\*[0.5em] e & = & f \\[4pt] \end{eqnarray}',
        ),
        'a+b\nc=d\ne=f',
      );
      expect(
        convertLatex(
          r'\begin{eqnarray} A & = & B \cr [X, P] & = & i\hbar \end{eqnarray}',
        ),
        'A=B\n[X,P]=iℏ',
      );
      expect(
        convertLatex(
          r'\begin{eqnarray} A & = & B \\ [X, P] & = & i\hbar \end{eqnarray}',
        ),
        'A=B\n[X,P]=iℏ',
      );
    });

    test('行级元数据、注释、text 中 &、转义 \\& 与内嵌矩阵/分段函数', () {
      expect(
        convertLatex(
          r'\begin{eqnarray}'
          '\n'
          r'a & = & b \label{eq:step1} % & extra \\ fake'
          '\n'
          r'\\ c & = & \text{A & B} \nonumber \\'
          '\n'
          r'd & = & \text{p \& q} \notag \\'
          '\n'
          r'M & = & \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}'
          '\n'
          r'\end{eqnarray}',
        ),
        'a=b\nc=A & B\nd=p & q\nM=⟦ pmatrix: 1  2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(
          r'\begin{eqnarray} f(x) & = & \begin{cases} x & x > 0 \\ 0 & x \le 0 \end{cases} \end{eqnarray}',
        ),
        'f(x)=⟦ cases: x  x>0 ; 0  x≤0 ⟧',
      );
    });

    test(r'双反斜线复制与 $$ 包裹的 eqnarray 正常转写', () {
      expect(
        prepareHandwritingText(
          r'\\[ \begin{eqnarray} a & = & 1 \\\\ b & = & 2 \end{eqnarray} \\]',
        ),
        'a=1\nb=2',
      );
      expect(
        prepareHandwritingText(
          r'$$ \begin{eqnarray} a & = & 1 \\ b & = & 2 \end{eqnarray} $$',
        ),
        'a=1\nb=2',
      );
    });
  });

  group('subequations 环境', () {
    test('电动力学麦克斯韦方程组（含同行/末行 label 与注释）', () {
      const source = r'\begin{subequations}\label{eq:maxwell} % 方程组'
          '\n'
          r'\begin{align}'
          '\n'
          r'\nabla \cdot \mathbf{E} &= \frac{\rho}{\varepsilon_0} \label{eq:gauss} \\'
          '\n'
          r'\nabla \times \mathbf{B} &= \mu_0 \mathbf{J} + \mu_0 \varepsilon_0 \frac{\partial \mathbf{E}}{\partial t} \label{eq:ampere}'
          '\n'
          r'\end{align}'
          '\n'
          r'\label{eq:footer}'
          '\n'
          r'\end{subequations}';
      expect(
        prepareHandwritingText(source),
        '∇·E=(ρ)/(ε₀)\n∇×B=μ₀J+μ₀ε₀(∂E)/(∂t)',
      );
    });

    test('混合正文、Markdown 加粗、align、行内公式、displaymath 与 eqnarray', () {
      const source = r'\begin{subequations}'
          '\n'
          r'\label{eq:kkt}'
          '\n'
          '**一阶驻点条件**：\n'
          r'\begin{align}'
          '\n'
          r'\nabla f(x^*) + \lambda^* \nabla g(x^*) &= 0 \nonumber'
          '\n'
          r'\end{align}'
          '\n'
          r'且满足 $g(x^*) \le 0$，以及互补松弛：'
          '\n'
          r'\begin{displaymath} \lambda^* g(x^*) = 0 \end{displaymath}'
          '\n'
          r'\begin{eqnarray*} \lambda^* & \ge & 0 \end{eqnarray*}'
          '\n'
          r'\end{subequations}';
      expect(
        prepareHandwritingText(source),
        '一阶驻点条件：\n∇f(x^(*))+λ^(*)∇g(x^(*))=0\n且满足 g(x^(*))≤0，以及互补松弛：\nλ^(*)g(x^(*))=0\nλ^(*)≥0',
      );
    });

    test('定界符包裹与双反斜线复制的 subequations', () {
      expect(
        convertLatex(
          r'$$\begin{subequations}\label{eq:1}\begin{align} a &= 1 \\ b &= 2 \end{align}\end{subequations}$$',
        ),
        'a=1\nb=2',
      );
      expect(
        convertLatex(
          r'$$\begin{subequations}\label{eq:2}\begin{eqnarray} a & = & 1 \\ b & = & 2 \end{eqnarray}\end{subequations}$$',
        ),
        'a=1\nb=2',
      );
      expect(
        prepareHandwritingText(
          r'\\[ \begin{subequations}\label{eq:3} \begin{align} a &= 1 \\\\ b &= 2 \end{align} \end{subequations} \\]',
        ),
        'a=1\nb=2',
      );
    });

    test('cleanMarkdown 不执行公式转写且保护 label 内下划线', () {
      const source = r'\begin{subequations}\label{eq:_a_}'
          '\n'
          '**一阶条件**：\n'
          r'\begin{align} x_1 &= 0 \end{align}'
          '\n'
          r'\end{subequations}';
      expect(
        cleanMarkdown(source),
        r'\begin{subequations}\label{eq:_a_}'
        '\n'
        '一阶条件：\n'
        r'\begin{align} x_1 &= 0 \end{align}'
        '\n'
        r'\end{subequations}',
      );
    });

    test('prepareFormulaForPreview 与 convertLatexDetailed 计数准确', () {
      expect(
        prepareFormulaForPreview(r'\begin{displaymath}x^2 + 1\end{displaymath}'),
        'x^2 + 1',
      );
      expect(
        prepareFormulaForPreview(r'\begin{math}a + b\end{math}'),
        'a + b',
      );
      expect(
        prepareFormulaForPreview(r'\begin{eqnarray} a & = & b \end{eqnarray}'),
        '\\begin{aligned}\na & = b\n\\end{aligned}',
      );
      expect(
        prepareFormulaForPreview(
          r'\begin{subequations}\label{eq:1}\begin{align} a &= 1 \end{align}\end{subequations}',
        ),
        r'\begin{align} a &= 1 \end{align}',
      );

      final okReport = convertLatexDetailed(
        r'\begin{subequations}\label{eq:ok}\begin{align} a &= 1 \end{align} $b^2$\end{subequations}',
      );
      expect(okReport.formulasConverted, 2);
      expect(okReport.formulasFallback, 0);

      final failReport = convertLatexDetailed(
        r'\begin{subequations}\label{eq:bad}\begin{align} \unknown{x} \end{align}\end{subequations}',
      );
      expect(failReport.formulasConverted, 0);
      expect(failReport.formulasFallback, 1);
      expect(
        failReport.output,
        r'\begin{subequations}\label{eq:bad}\begin{align} \unknown{x} \end{align}\end{subequations}',
      );
    });
  });

  group('字面量保护、回退、幂等与线性预算', () {
    test('Markdown 代码块、行内代码、verb 与 preparedCode 原样保留', () {
      final fenced = '```latex\n\\begin{subequations}\\label{a}\\begin{align}x&=1\\end{align}\\end{subequations}\n```';
      expect(prepareHandwritingText(fenced), contains(r'\begin{subequations}'));

      const inline = r'`\begin{eqnarray}a&=&b\end{eqnarray}` 与 `\begin{displaymath}x\end{displaymath}`';
      expect(
        prepareHandwritingText(inline),
        '${encodePreparedCode(r'\begin{eqnarray}a&=&b\end{eqnarray}')} 与 ${encodePreparedCode(r'\begin{displaymath}x\end{displaymath}')}',
      );

      const verbSample = r'\verb|\begin{subequations}| 和 \verb*|\begin{eqnarray}|';
      expect(
        prepareHandwritingText(verbSample),
        '${encodePreparedCode(r'\begin{subequations}')} 和 ${encodePreparedCode(r'\begin{eqnarray}')}',
      );

      final encoded = encodePreparedCode(r'\begin{math}x^2\end{math}');
      expect(prepareHandwritingText(encoded), encoded);

      expect(
        stripEquationMetadata(r'\text{\label{a} \nonumber} + \verb|\label{b}|'),
        r'\text{\label{a} \nonumber} + \verb|\label{b}|',
      );
      const verbEqn =
          r'\begin{eqnarray} x & = & \text{\label{a}} + \verb|\end{eqnarray}| \end{eqnarray}';
      expect(scanMathSegments(verbEqn).single.end, verbEqn.length);
      expect(convertLatex(verbEqn), r'x=+\end{eqnarray}');
      expect(
        prepareFormulaForPreview(verbEqn),
        '\\begin{aligned}\nx & = \\text{\\label{a}} + \\verb|\\end{eqnarray}|\n\\end{aligned}',
      );
    });

    test('超列数、空体、嵌套、外部尾随与未闭合结构完整回退源码', () {
      const fallbacks = [
        r'\begin{eqnarray} a & = & b & c \end{eqnarray}',
        r'\begin{eqnarray}   \end{eqnarray}',
        r'\begin{eqnarray*} \nonumber \\ & & \label{a} \end{eqnarray*}',
        r'\begin{displaymath}   \end{displaymath}',
        r'\begin{displaymath} % only comment' '\n' r'\end{displaymath}',
        r'\begin{math}   \end{math}',
        r'\begin{subequations}\label{eq:empty}\end{subequations}',
        r'\begin{subequations}\begin{subequations}a=1\end{subequations}\end{subequations}',
        r'\begin{displaymath}\begin{displaymath}x\end{displaymath}\end{displaymath}',
        r'$x + \begin{displaymath}y\end{displaymath}$',
        r'$$\begin{subequations}\begin{math}x\end{math}\end{subequations}$$',
        r'\begin{subequations}\label{eq:1}\begin{align}\unknown{x}\end{align}\end{subequations}',
        r'\begin{subequations}\begin{align}a&=1\end{align}',
        r'\begin{eqnarray} a & = & b',
        r'\begin{displaymath} x + 1',
        r'\begin{eqnarray} \lefteqn{x & = & 1 \end{eqnarray}',
        r'\begin{eqnarray} a & = & 1 \label{eq:1 \end{eqnarray}',
        r'$$\nonumber$$',
        r'$$\label{eq:1}$$',
      ];
      for (final source in fallbacks) {
        expect(convertLatex(source), source, reason: source);
      }
      expect(
        trimSubequationsInner(r'\text{\label{a}}'),
        r'\text{\label{a}}',
      );
    });

    test('两遍整理幂等', () {
      const doc = '解：\n'
          r'\begin{subequations}\label{eq:sys}'
          '\n'
          r'\begin{align}'
          '\n'
          r'\nabla \cdot \mathbf{E} &= \frac{\rho}{\varepsilon_0} \label{eq:1} \\'
          '\n'
          r'\nabla \times \mathbf{B} &= \mu_0 \mathbf{J}'
          '\n'
          r'\end{align}'
          '\n'
          r'\end{subequations}'
          '\n'
          r'当 \begin{math}\zeta \in (0,1)\end{math} 时：'
          '\n'
          r'\begin{eqnarray}'
          '\n'
          r'G(s) & = & \frac{K}{s(s+1)} \\'
          '\n'
          r'& = & \frac{K}{s} - \frac{K}{s+1} \nonumber'
          '\n'
          r'\end{eqnarray}'
          '\n'
          r'\begin{displaymath}\lim_{t \to \infty} y(t) = 1\end{displaymath}';
      final once = prepareHandwritingText(doc);
      final twice = prepareHandwritingText(once);
      expect(twice, once);
    });

    test('长文档与未闭合环境保持线性耗时', () {
      final prose = 'ordinary stem text ' * 5000;
      final inputs = [
        '$prose\\begin{subequations}\\begin{align} x &= 1 \\end{align}',
        '$prose\\begin{eqnarray} a & = & b',
      ];
      final watch = Stopwatch()..start();
      for (final input in inputs) {
        expect(convertLatex(input), input);
      }
      expect(watch.elapsed, lessThan(const Duration(seconds: 2)));
    });

    test('审查回归：label 控制词分隔、反引号内闭合标签、表格注释/嵌套、多行标签与空元数据', () {
      // Must-fix 1: removing \label{...} must not glue control word to next letter.
      expect(stripEquationMetadata(r'\sin\label{eq:1}h x'), r'\sin h x');
      expect(stripEquationMetadata(r'\in\label{eq:1}t'), r'\in t');
      expect(
        convertLatex(
          r'\begin{eqnarray} f(x) & = & \pi\label{eq:1}r^2 \end{eqnarray}',
        ),
        'f(x)=πr²',
      );
      expect(
        convertLatex(
          r'\begin{eqnarray} y & = & \sin\label{eq:s}x \end{eqnarray}',
        ),
        'y=sin x',
      );

      // Must-fix 2: backtick code span containing \end{subequations} must not close wrapper.
      const backtickSub =
          '\\begin{subequations} `\\end{subequations}` \\begin{align} a &= 1 \\end{align} \\end{subequations}';
      expect(
        convertLatex(backtickSub),
        r'`\end{subequations}` a=1',
      );
      expect(
        cleanMarkdown(backtickSub),
        r'\begin{subequations} \end{subequations} \begin{align} a &= 1 \end{align} \end{subequations}',
      );
      expect(
        prepareHandwritingText(backtickSub),
        '${encodePreparedCode(r'\end{subequations}')} a=1',
      );

      // Should-fix 1: comment-only or nested math/displaymath inside Markdown table cells stay escaped.
      const commentTable =
          '| 项 | 值 |\n|---|---|\n| 注释 | \\begin{displaymath} % comment\n\\end{displaymath} |';
      expect(
        prepareHandwritingText(commentTable, tableMode: 'latex'),
        contains(r'\begin{displaymath}'),
      );
      const nestedTable =
          '| 项 | 值 |\n|---|---|\n| 嵌套 | \\begin{math}\\begin{math}x\\end{math}\\end{math} |';
      expect(
        prepareHandwritingText(nestedTable, tableMode: 'latex'),
        contains(r'\begin{math}'),
      );

      // Should-fix 2: multi-line comments, mid-block label, multi-line trailing label, and O(n) trailing labels.
      const multiMetaSub = '\\begin{subequations}\n'
          '% header 1\n'
          '% header 2\n'
          '\\label{eq:top}\n'
          '% header 3\n'
          '\\begin{align} a &= 1 \\end{align}\n'
          '\\label{eq:mid}\n'
          '\\begin{align} b &= 2 \\end{align}\n'
          '\\label{eq:\nfooter}\n'
          '% trailing comment\n'
          '\\end{subequations}';
      expect(convertLatex(multiMetaSub), 'a=1\n\nb=2');
      final manyLabels = '\\begin{align} a &= 1 \\end{align} ${r'\label{x}' * 1000}';
      final watch = Stopwatch()..start();
      expect(trimSubequationsInner(manyLabels), r'\begin{align} a &= 1 \end{align}');
      expect(watch.elapsed, lessThan(const Duration(seconds: 1)));

      // Should-fix 3: metadata-only subequations stays verbatim in preview; escaped \% is not empty.
      expect(
        prepareFormulaForPreview(
          r'\begin{subequations}\label{eq:1}\nonumber\end{subequations}',
        ),
        r'\begin{subequations}\label{eq:1}\nonumber\end{subequations}',
      );
      expect(
        prepareFormulaForPreview(
          r'\begin{subequations}\begin{align}\label{eq:1}\end{align}\end{subequations}',
        ),
        r'\begin{subequations}\begin{align}\label{eq:1}\end{align}\end{subequations}',
      );
      expect(
        prepareFormulaForPreview(r'\begin{subequations}\% \end{subequations}'),
        r'\%',
      );

      // Should-fix 4: lone CR terminates % comment in scanMathSegments / convertLatex.
      expect(
        convertLatex('\\begin{eqnarray} a & = & b % cmt\r\\\\ c & = & d\r\\end{eqnarray}'),
        'a=b\nc=d',
      );

      // Nits: empty \lefteqn{}, pure prose subequations, and mid-label + failing inner formula fallback.
      for (final source in [
        r'\begin{eqnarray}\lefteqn{}\end{eqnarray}',
        r'\begin{subequations}hello world\end{subequations}',
        '\\begin{subequations}\n\\label{eq:mid}\n\\begin{align}\\unknown{x}\\end{align}\n\\end{subequations}',
      ]) {
        expect(convertLatex(source), source, reason: source);
      }
    });
  });
}
