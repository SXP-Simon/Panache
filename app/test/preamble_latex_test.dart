import 'package:flutter/widgets.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/preamble_latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  test('支持无参、多参、星号、无花括号目标与可选默认参数的导言区宏', () {
    const doc = r'''
\newcommand\eps{\varepsilon}
\newcommand*{\KL}[2]{D_{\mathrm{KL}}\left(#1 \parallel #2\right)}
\newcommand{\deriv}[2][x]{\frac{d #2}{d #1}}
\newcommand{\quadform}[3]{#1^{\mathrm{T}} #2 #3}
令 $\eps > 0$，则 $\KL{P}{Q} \ge 0$，$\deriv{y} = \deriv[t]{y}$，且 \quadform{x}{A}{x}。
''';
    final out = convertLatex(doc);
    expect(out, contains('ε>0'));
    expect(out, contains('D_(KL)(P||Q)≥0'));
    expect(out, contains('(dy)/(dx)=(dy)/(dt)'));
    expect(out, contains('x^(T)Ax'));
    expect(out, isNot(contains(r'\newcommand')));
  });

  test('支持链式宏、renewcommand 覆盖与 providecommand 保守语义', () {
    const chained = r'''
\newcommand{\R}{\mathbb{R}}
\newcommand{\Rn}[1]{\R^{#1}}
\providecommand{\R}{\mathbb{C}}
\providecommand{\Field}{\mathbb{F}}
\renewcommand{\Field}{\mathbb{Q}}
设 $x \in \Rn{n}$，$a \in \Field$。
''';
    expect(convertLatex(chained), '设 x∈ℝⁿ，a∈ℚ。\n');

    const overrideBuiltIn = r'''
\providecommand{\R}{\mathbb{C}}
\renewcommand{\C}{\mathbb{K}}
$x \in \R, y \in \C$
''';
    final out = convertLatex(overrideBuiltIn, packages: builtInTexPackages());
    expect(out, 'x∈ℝ,y∈𝕂\n');
  });

  test('支持 DeclareMathOperator 与 DeclareMathOperator* 及预览准备', () {
    const doc = r'''
\DeclareMathOperator{\Diag}{Diag}
\DeclareMathOperator*{\esssup}{ess\,sup}
矩阵 $\Diag(1, 2, 3)$，范数 $$\esssup_{x \in \Omega} |f(x)|$$，行内 \esssup_{t} g(t)。
''';
    final preamble = extractLatexPreamble(doc);
    final out = convertLatex(doc);
    expect(out, contains('Diag(1,2,3)'));
    expect(out, contains('ess sup_(x∈Ω) |f(x)|'));
    expect(out, contains('ess supₜ g(t)'));
    expect(out, isNot(contains(r'\DeclareMathOperator')));

    expect(
      prepareFormulaForPreview(
        r'\esssup_{x \in \Omega} |f(x)|',
        packages: preamble.packages,
      ),
      r'\operatorname*{ess\,sup}_{x \in \Omega} |f(x)|',
    );
  });

  testWidgets('Math.tex 预览兼容导言区提取的宏与算子', (tester) async {
    const doc = r'''
\newcommand{\deriv}[2][x]{\frac{d #2}{d #1}}
\DeclareMathOperator*{\esssup}{ess\,sup}
''';
    final preamble = extractLatexPreamble(doc);
    for (final raw in [r'\deriv{y}', r'\deriv[t]{y}', r'\esssup_{x} |f(x)|']) {
      var fellBack = false;
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: Math.tex(
            prepareFormulaForPreview(raw, packages: preamble.packages),
            textStyle: const TextStyle(
              inherit: false,
              fontSize: 16,
              color: Color(0xFF000000),
            ),
            onErrorFallback: (_) {
              fellBack = true;
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(fellBack, isFalse, reason: 'Math.tex fallback on $raw');
    }
  });

  test('完整 .tex 文档封装与元信息解包，保留百分比与幂等性', () {
    const doc = r'''
\documentclass[12pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage{amsmath,amssymb}
\newcommand{\KL}[2]{D_{\mathrm{KL}}\left(#1 \parallel #2\right)}
\title{泛函与信息论作业}
\author{张三 \and 李四}
\date{2026-12-23}
\begin{document}
\maketitle
1. 证明 $\KL{P}{Q} \ge 0$，准确率 95%。
\end{document}
''';
    final out = prepareHandwritingText(doc);
    expect(
      out,
      '泛函与信息论作业\n张三、李四 · 2026-12-23\n1. 证明 D_(KL)(P||Q)≥0，准确率 95%。',
    );
    expect(prepareHandwritingText(out), out);

    const todayDoc = r'''
\documentclass{article}
\title{Homework 1}
\author{Alice \and Bob \\ Carol}
\date{\today}
\begin{document}
\maketitle
Test.
\end{document}
''';
    expect(
      prepareHandwritingText(todayDoc),
      'Homework 1\nAlice, Bob, Carol\nTest.',
    );
  });

  test('保护公式内局部宏、代码、verb、字面文本与注释行', () {
    expect(convertLatex(r'$\newcommand{\loc}{x}\loc^2$ $\loc$'), r'x² $\loc$');

    const guarded = r'''
`\newcommand{\codea}{1}`
```latex
\newcommand{\codeb}{2}
```
\verb|\newcommand{\verbv}{3}|
\texttt{\DeclareMathOperator{\litop}{op}}
% \newcommand{\commented}{99}
$\codea$, $\codeb$, $\verbv$, $\litop$, $\commented$
''';
    final guardedPreamble = extractLatexPreamble(guarded);
    expect(guardedPreamble.packages, isEmpty);
    expect(guardedPreamble.body, guarded);
    final out = convertLatex(guarded);
    for (final kept in [
      r'`\newcommand{\codea}{1}`',
      r'\newcommand{\codeb}{2}',
      r'$\codea$',
      r'$\codeb$',
      r'$\verbv$',
      r'$\litop$',
      r'$\commented$',
    ]) {
      expect(out, contains(kept));
    }
  });

  test('循环定义、冲突重复、越界占位符、保留命令与未闭合 document 均保守回退', () {
    const invalid = r'''
\newcommand{\ok}{x^2}
\newcommand{\self}{\self}
\newcommand{\a}{\b}
\newcommand{\b}{\a}
\newcommand{\dup}{1}
\newcommand{\dup}{2}
\newcommand{\oob}[2]{#1 + #3}
\renewcommand{\begin}{oops}
$\ok$
''';
    final preamble = extractLatexPreamble(invalid);
    expect(preamble.body, contains(r'\newcommand{\self}{\self}'));
    expect(preamble.body, contains(r'\newcommand{\b}{\a}'));
    expect(preamble.body, contains(r'\newcommand{\dup}{2}'));
    expect(preamble.body, contains(r'\newcommand{\oob}[2]{#1 + #3}'));
    expect(preamble.body, contains(r'\renewcommand{\begin}{oops}'));
    expect(convertLatex(invalid), contains('x²'));

    const unclosed = '\\begin{document}\n正文 \$x^2\$';
    expect(extractLatexPreamble(unclosed).body, unclosed);
  });

  test('40KB 大文档提取性能保持线性', () {
    final filler = List.filled(800, r'普通推导正文与准确率 95%，设 $x_1 + x_2 = 1$。').join('\n');
    final doc = '\\newcommand{\\R}{\\mathbb{R}}\n$filler';
    expect(doc.length, greaterThan(20000));
    final sw = Stopwatch()..start();
    final res = extractLatexPreamble(doc);
    sw.stop();
    expect(res.packages, hasLength(1));
    expect(sw.elapsedMilliseconds, lessThan(500));
  });

  test('prepareHandwritingText 单次提取保持冲突重复保护与 64 宏上限', () {
    const conflict = '\\newcommand{\\dup}{1}\n\\newcommand{\\dup}{2}\n\$\\dup\$';
    final detailed = prepareHandwritingTextDetailed(conflict);
    expect(
      detailed.diagnostics.where((d) => d.code == 'command_conflict'),
      isEmpty,
    );
    expect(detailed.usedCommands, contains(r'\dup'));
    expect(detailed.output, '\\newcommand{\\dup}{2}\n1');

    final lines = [
      for (var i = 0; i < 65; i++)
        '\\newcommand{\\m${String.fromCharCode(65 + i ~/ 26)}${String.fromCharCode(65 + i % 26)}}{$i}',
    ];
    final capDoc = '${lines.join('\n')}\n\$\\mAA\$, \$\\mCM\$';
    final capPreamble = extractLatexPreamble(capDoc);
    expect(capPreamble.packages.single.macros, hasLength(64));
    expect(capPreamble.body, contains(r'\newcommand{\mCM}{64}'));
    final capOut = prepareHandwritingText(capDoc);
    expect(capOut, contains('0'));
    expect(capOut, contains(r'$\mCM$'));
  });

  test('尾随注释、数学环境、货币符号、准备码围栏与作者/占位符边界', () {
    const trailingCommentDoc = r'''
\documentclass{article} % \begin{document}
\begin{document}
$\R$
\end{document} % \end{document}
''';
    final tc = extractLatexPreamble(trailingCommentDoc);
    expect(tc.body, isNot(contains(r'\begin{document}')));
    expect(tc.body, isNot(contains(r'\end{document}')));

    const trailingMaketitleDoc = r'''
\newcommand{\R}{\mathbb{R}} % \maketitle
\title{KeepMe}
$\R$
''';
    final tm = extractLatexPreamble(trailingMaketitleDoc);
    expect(tm.body, contains(r'\title{KeepMe}'));

    const mathEnvDoc = r'''
\begin{equation}
\newcommand{\eqlocal}{9}
\eqlocal + 1
\end{equation}
\begin{align}
\newcommand{\allocal}{8}
\allocal + 2
\end{align}
$\eqlocal$, $\allocal$
''';
    final me = extractLatexPreamble(mathEnvDoc);
    expect(me.packages, isEmpty);
    expect(me.body, mathEnvDoc);

    const currencyDoc = 'Cost is \$5.\n\\newcommand{\\foo}{x^2}\nTax is \$1.\n\$\\foo\$';
    expect(convertLatex(currencyDoc), contains('x²'));

    const preparedFence = '\u2063\u2060```latex\nraw\u2063\u2064\n\\newcommand{\\after}{z}\n\$\\after\$';
    expect(extractLatexPreamble(preparedFence).packages.single.macros.single.command, r'\after');
    expect(prepareHandwritingText(preparedFence), contains('z'));

    const badPlaceholders = r'''
\newcommand{\escnum}[1]{\#1}
\newcommand{\ten}[1]{#10}
\newcommand{\optbad}[2][#1]{#1 + #2}
\newcommand{\escslash}[1]{\\#1}
''';
    final bp = extractLatexPreamble(badPlaceholders);
    expect(bp.packages.single.macros.map((m) => m.command), [r'\escslash']);

    const badDocs = [
      '\\begin{document}\n\\begin{document}\nx\n\\end{document}',
      '\\end{document}\n\\begin{document}',
    ];
    for (final raw in badDocs) {
      expect(extractLatexPreamble(raw).body, raw);
    }

    const authorEdge = r'''
\documentclass{article}
\title{Paper}
\author{Alice \andrew \\[4pt] Bob {\and} Carol}
\date{2026年12月23日}
\begin{document}
\maketitle
Body.
\end{document}
''';
    expect(
      prepareHandwritingText(authorEdge),
      'Paper\nAlice \\andrew、Bob {\\and} Carol · 2026年12月23日\nBody.',
    );

    const drawingOverride = r'''
\providecommand{\boxed}[1]{(#1)}
\renewcommand{\boxed}[1]{[#1]}
$\boxed{x}$
''';
    final dr = extractLatexPreamble(
      drawingOverride,
      basePackages: builtInTexPackages(),
    );
    expect(dr.packages.last.macros.single.command, r'\boxed');
    expect(dr.packages.last.macros.single.template, '[#1]');

    final adv = List.filled(400, r'\newcommand{\self}{\self}').join('\n');
    final sw = Stopwatch()..start();
    final advRes = extractLatexPreamble(adv);
    sw.stop();
    expect(advRes.packages, isEmpty);
    expect(sw.elapsedMilliseconds, lessThan(500));

    const miscGuards = r'''
\verb*|\newcommand{\vs}{1}|
\verb|\newcommand{\uv}{5}
~~~latex
\newcommand{\tildecode}{2}
~~~
```
\newcommand{\unclosed}{3}
\newcommand{\afterunclosed}{4}
''';
    final mg = extractLatexPreamble(miscGuards);
    expect(mg.packages, isEmpty);
    expect(mg.body, miscGuards);
  });
}
