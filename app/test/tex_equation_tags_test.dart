import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  test('dirty-06 罗尔/拉格朗日公式编号与正文 \\nonumber 保留', () {
    expect(
      convertLatex(
        r"$$\displaystyle \therefore \exists \xi \in (a,b), \quad f(b) - f(a) = f'(\xi)(b-a) \tag{1}$$",
      ),
      '∴∃ξ∈(a,b), f(b)-f(a)=f′(ξ)(b-a)\u3000\u3000(1)',
    );
    expect(
      convertLatex(r'非推理换行可用 $\nonumber$ 略去编号。'),
      r'非推理换行可用 $\nonumber$ 略去编号。',
    );
  });

  test('\\tag 与 \\tag* 各类编号与间距边界', () {
    expect(convertLatex(r'$$E = mc^2 \tag{1}$$'), 'E=mc²\u3000\u3000(1)');
    expect(convertLatex(r'$$E = mc^2 \tag{1.2a}$$'), 'E=mc²\u3000\u3000(1.2a)');
    expect(convertLatex(r'$$E = mc^2 \tag{式 1}$$'), 'E=mc²\u3000\u3000(式 1)');
    expect(convertLatex(r'$$E = mc^2 \tag{*}$$'), 'E=mc²\u3000\u3000(*)');
    expect(convertLatex(r'$$E = mc^2 \tag{$\ast$}$$'), 'E=mc²\u3000\u3000(*)');
    expect(convertLatex(r'$$E = mc^2 \tag*{[I]}$$'), 'E=mc²\u3000\u3000[I]');
    expect(
      convertLatex(r'\begin{align} a &= b \tag * {A & B} \\ c &= d \end{align}'),
      'a=b\u3000\u3000A & B\nc=d',
    );
    expect(convertLatex(r'$$\tag{1} E = mc^2$$'), '(1)\u3000\u3000E=mc²');
    expect(convertLatex(r'$$\tag{1}$$'), '(1)');
    expect(convertLatex(r'$$a = b \quad \tag{1}$$'), 'a=b (1)');
    expect(
      prepareFormulaForPreview(r'E = mc^2 \tag{1}'),
      r'E = mc^2 \quad \text{(1)}',
    );
  });

  test('equation 与 equation* 环境及嵌套 split/aligned/cases', () {
    expect(
      convertLatex(
        r'\begin{equation}\label{eq:einstein} E = mc^2 \tag{2}\end{equation}',
      ),
      'E=mc²\u3000\u3000(2)',
    );
    expect(
      convertLatex(r'\begin{equation*} a^2 + b^2 = c^2 \end{equation*}'),
      'a²+b²=c²',
    );
    expect(
      convertLatex(
        r'\begin{equation}\begin{split} a &= b + c \\ &= d \end{split}\end{equation}',
      ),
      'a=b+c\n=d',
    );
    expect(
      convertLatex(
        r'\begin{equation}\begin{aligned} x &= 1 \\ y &= 2 \end{aligned}\end{equation}',
      ),
      'x=1\ny=2',
    );
    expect(
      convertLatex(
        r'\begin{equation}\begin{cases} x & x>0 \\ 0 & x\le 0 \end{cases}\end{equation}',
      ),
      '⟦ cases: x  x>0 ; 0  x≤0 ⟧',
    );
  });

  test('align 多行编号、\\nonumber、\\notag 与 \\label 协同', () {
    expect(
      convertLatex(
        r'\begin{align} a &= b \label{eq:1} \tag{1} \\ c &= d \nonumber \\ e &= f \notag \\ g &= h \tag*{(*)} \end{align}',
      ),
      'a=b\u3000\u3000(1)\nc=d\ne=f\ng=h\u3000\u3000(*)',
    );
  });

  test('双反斜线复制公式与裸公式编号', () {
    expect(
      prepareHandwritingText(
        r'\\[\\begin{equation} E = mc^2 \\tag{1} \\end{equation}\\]',
      ),
      'E=mc²\u3000\u3000(1)',
    );
    expect(
      convertLatex(r'x^2 + y^2 = r^2 \tag{式1}'),
      'x² + y² = r² (式1)',
    );
    expect(convertLatex(r'f(x) = 0 \nonumber'), 'f(x)=0');
  });

  test('独立指令、空 equation、text/verb 与未闭合 \\tag 保留源码', () {
    for (final source in [
      r'$\nonumber$',
      r'$\notag$',
      r'$\label{eq:1}$',
      r'可用 \nonumber 略去编号',
      r'\begin{equation}\label{eq:1}\end{equation}',
      r'$\tag{1$',
    ]) {
      expect(convertLatex(source), source, reason: source);
    }
    expect(
      normalizeCourseLatex(r'\text{\tag{1} \nonumber \label{a}}'),
      r'\text{\tag{1} \nonumber \label{a}}',
    );
    expect(
      normalizeCourseLatex(r'\verb|\tag{1} \nonumber \label{a}|'),
      r'\verb|\tag{1} \nonumber \label{a}|',
    );
    expect(
      normalizeCourseLatex(r'\verb*|\tag*{1} \notag|'),
      r'\verb*|\tag*{1} \notag|',
    );
    expect(
      normalizeCourseLatex(r'\tag{\verb|1|}'),
      r'\tag{\verb|1|}',
    );
  });

  test('空剥离、tag+label 间距、间距去重、样式声明与混合转义 equation 回归', () {
    // Should-fix #1: 空 align / 空白命令 / \mathrm{\label{a}} / prepareFormulaForPreview
    for (final source in [
      r'\begin{align}\nonumber \\ \notag\end{align}',
      r'\begin{align} & \nonumber \\ & \label{a} \end{align}',
      r'$$\label{a} \quad$$',
      r'$$\nonumber \;$$',
      r'\begin{equation}\mathrm{\label{a}}\end{equation}',
    ]) {
      expect(convertLatex(source), source, reason: source);
    }
    expect(
      prepareFormulaForPreview(r'\begin{equation}\label{eq:1}\end{equation}'),
      r'\begin{equation}\label{eq:1}\end{equation}',
    );
    expect(
      convertLatex(r'$$\text{ } \nonumber$$'),
      ' ',
    );
    // Should-fix #2: \tag 后紧跟 \label 再接正文保留双全角空格
    expect(
      convertLatex(r'\begin{equation}\tag{1}\label{eq:1} E=mc^2\end{equation}'),
      '(1)\u3000\u3000E=mc²',
    );
    expect(
      convertLatex(r'\begin{align}\tag{1}\label{eq:1} a &= b\end{align}'),
      '(1)\u3000\u3000a=b',
    );
    // Should-fix #3: 前后缀间距去重与样式声明
    expect(convertLatex(r'$$\tag{1} \quad E = mc^2$$'), '(1) E=mc²');
    expect(convertLatex(r'$$\tag{1}\;E = mc^2$$'), '(1) E=mc²');
    expect(convertLatex(r'$$a = b \thinspace \tag{1}$$'), 'a=b (1)');
    expect(convertLatex(r'$$a = b~\tag{1}$$'), 'a=b\u00a0(1)');
    expect(convertLatex(r'$$\displaystyle \tag{1} E = mc^2$$'), '(1)\u3000\u3000E=mc²');
    expect(convertLatex(r'$$a = b \quad \displaystyle \tag{1}$$'), 'a=b (1)');
    expect(
      convertLatex(r'\begin{align} a &= b \tag{\text{a & b}} \\ c &= d \end{align}'),
      'a=b\u3000\u3000(a & b)\nc=d',
    );
    // 混合转义 equation 覆盖 _rowEnvironment
    expect(
      prepareHandwritingText(r'\\[ \begin{equation} a = b \\\\ c = d \end{equation} \\]'),
      'a=b\nc=d',
    );
  });
}
