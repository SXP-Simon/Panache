import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  test('左大括号 aligned/alignedat/gathered 方程组转为两列 cases', () {
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} x + 2y &= 5 \\ 3x - y &= 1 \end{aligned}\right.\]',
      ),
      '⟦ cases: x+2y=5  "" ; 3x-y=1  "" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} &= 1 \\ x &= 2 \end{aligned}\right.\]',
      ),
      '⟦ cases: =1  "" ; x=2  "" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} x + y = 5 \\ x - y = 1 \end{aligned}\right.\]',
      ),
      '⟦ cases: x+y=5  "" ; x-y=1  "" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} u_t &= a^2 u_{xx}, & x &\in (0, l) \\ u(x, 0) &= \varphi(x), & x &\in [0, l] \end{aligned}\right.\]',
      ),
      '⟦ cases: uₜ=a²uₓₓ,  x∈(0,l) ; u(x,0)=φ(x),  x∈[0,l] ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} u_t &= a^2 u_{xx}, & x \in [0, l) \\ u(x, 0) &= 0, & x \in (0, l] \end{aligned}\right.\]',
      ),
      '⟦ cases: uₜ=a²uₓₓ,  "x∈[0,l)" ; u(x,0)=0,  "x∈(0,l]" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} a &= b & c &= d & e &= f \end{aligned}\right.\]',
      ),
      '⟦ cases: a=b  c=d e=f ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{alignedat}{2} x + y &= 1, & z &= 2 \\ x - y &= 3, & z &= 4 \end{alignedat}\right.\]',
      ),
      '⟦ cases: x+y=1,  z=2 ; x-y=3,  z=4 ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{gathered} x + y = 5 \\ x - y = 1 \end{gathered}\right.\]',
      ),
      '⟦ cases: x+y=5  "" ; x-y=1  "" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} x + y &= 5 \\ \\ x - y &= 1 \\ \end{aligned}\right.\]',
      ),
      '⟦ cases: x+y=5  "" ; x-y=1  "" ⟧',
    );
  });

  test('左大括号无分隔线 array 支持单列、双列和多列对齐', () {
    expect(
      convertLatex(
        r'\[\left\{\begin{array}{l} x = r\cos\theta \\ y = r\sin\theta \end{array}\right.\]',
      ),
      '⟦ cases: x=rcos θ  "" ; y=rsin θ  "" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{array}{ll} x^2, & x \in [0, 1) \\ 1, & x \ge 1 \end{array}\right.\]',
      ),
      '⟦ cases: x²,  "x∈[0,1)" ; 1,  x≥1 ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{array}{rcl} x + 2y &=& 5 \\ 3x - y &=& 1 \end{array}\right.\]',
      ),
      '⟦ cases: x+2y = 5  "" ; 3x-y = 1  "" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{array}{rcl} x &\in& [0, 1) \\ y &\in& (0, 1] \end{array}\right.\]',
      ),
      '⟦ cases: "x ∈ [0,1)"  "" ; "y ∈ (0,1]"  "" ⟧',
    );
  });

  test('左大括号带分隔线的 array 和全空 aligned 保留源码', () {
    for (final source in [
      r'\[\left\{\begin{array}{c|c} 1 & 2 \\ 3 & 4 \end{array}\right.\]',
      r'\[\left\{\begin{array}{ll}\hline x & 1 \\ y & 2 \end{array}\right.\]',
      r'\[\left\{\begin{aligned} \\ \end{aligned}\right.\]',
    ]) {
      expect(convertLatex(source), source, reason: source);
      expect(convertLatex(cleanMarkdown(source)), source, reason: source);
    }
  });

  test('cases 中的半开区间与保留前缀自动加 JSON 引号', () {
    expect(
      convertLatex(
        r'\[F(x)=\begin{cases} 0, & x < 0 \\ x, & x \in [0, 1) \\ 1, & x \ge 1 \end{cases}\]',
      ),
      'F(x)=⟦ cases: 0,  x<0 ; x,  "x∈[0,1)" ; 1,  x≥1 ⟧',
    );
    expect(
      convertLatex(r'\[f(x)=\begin{cases} x^2 & x>0 \\ 0 & x\le 0 \end{cases}\]'),
      'f(x)=⟦ cases: x²  x>0 ; 0  x≤0 ⟧',
    );
    expect(
      convertLatex(
        r'\[g(x)=\begin{cases} \text{cases: a} & x>0 \\ 0 & x\le 0 \end{cases}\]',
      ),
      'g(x)=⟦ cases: "cases: a"  x>0 ; 0  x≤0 ⟧',
    );
    expect(
      convertLatex(
        r'\[\left\{\begin{aligned} \text{cases: a} &= 1 \\ b &= 2 \end{aligned}\right.\]',
      ),
      '⟦ cases: "cases: a=1"  "" ; b=2  "" ⟧',
    );
  });

  test('dirty-05 左大括号含积分与求和完整转写', () {
    const source = r'''\[
\left\{
\begin{aligned}
\int_0^1 x^2\,\mathrm{d}x &= \frac{1}{3}, \\
\sum_{n=1}^{\infty} \frac{1}{n^2} &= \frac{\pi^2}{6}.
\end{aligned}
\right.
\]''';
    final out = convertLatex(source);
    expect(out, '⟦ cases: ∫₀¹x² dx=⅓,  "" ; ∑ₙ₌₁^(∞)(1)/(n²)=(π²)/(6).  "" ⟧');
    expect(
      convertLatex(
        r'$\begin{cases}\int_0^1 x\,dx & x>0\\0 & x\le 0\end{cases}$',
      ),
      '⟦ cases: ∫₀¹x dx  x>0 ; 0  x≤0 ⟧',
    );
  });

  test('单元格含控制字符（如嵌套多行 aligned）时安全回退源码', () {
    for (final source in [
      r'\[\begin{cases} \begin{aligned} a &= b \\ c &= d \end{aligned} & x>0 \\ 0 & x\le 0 \end{cases}\]',
      r'\[\left\{\begin{aligned} \begin{aligned} a &= b \\ c &= d \end{aligned} &= 1 \\ y &= 2 \end{aligned}\right.\]',
      r'\[\left\{\begin{array}{l} \begin{aligned} a &= b \\ c &= d \end{aligned} \\ y = 2 \end{array}\right.\]',
    ]) {
      expect(convertLatex(source), source, reason: source);
    }
  });

  test('单行、行列上限、虚线分隔、多列 cases、边缘空白与改写环境边界', () {
    // 单行 aligned
    expect(
      convertLatex(r'\[\left\{\begin{aligned}x&=1\end{aligned}\right.\]'),
      '⟦ cases: x=1  "" ⟧',
    );
    // 32 非空行 + 尾空行通过；33 非空行回退
    final rows32 = List.generate(32, (i) => 'x_${i + 1}&=${i + 1}').join(r'\\');
    final out32 = convertLatex(
      '\\[\\left\\{\\begin{aligned}$rows32\\\\\\end{aligned}\\right.\\]',
    );
    expect(out32, startsWith('⟦ cases: '));
    expect(out32.split(' ; '), hasLength(32));
    final rows33 = List.generate(33, (i) => 'x_${i + 1}&=${i + 1}').join(r'\\');
    final src33 =
        '\\[\\left\\{\\begin{aligned}$rows33\\end{aligned}\\right.\\]';
    expect(convertLatex(src33), src33);
    // array 33 行/33 列、虚线分隔与 3 列 cases 回退
    final arrRows33 = List.generate(33, (i) => 'x_${i + 1}').join(r'\\');
    final arrSrc33 =
        '\\[\\left\\{\\begin{array}{l}$arrRows33\\end{array}\\right.\\]';
    expect(convertLatex(arrSrc33), arrSrc33);
    final cols33 = List.filled(33, 'c').join();
    final vals33 = List.filled(33, '1').join('&');
    final arrColSrc33 =
        '\\[\\left\\{\\begin{array}{$cols33}$vals33\\end{array}\\right.\\]';
    expect(convertLatex(arrColSrc33), arrColSrc33);
    for (final source in [
      r'\[\left\{\begin{array}{c:c} 1 & 2 \\ 3 & 4 \end{array}\right.\]',
      r'\[\left\{\begin{array}{cc}\hdashline 1 & 2 \\ 3 & 4 \end{array}\right.\]',
      r'\[\begin{cases} a & b & c \\ d & e & f \end{cases}\]',
    ]) {
      expect(convertLatex(source), source, reason: source);
    }
    // 首尾空白与未闭合 ⟦/⟧ 加引号
    expect(
      convertLatex(r'\[\begin{cases} \text{ a } & x>0 \\ \text{⟦b} & x\le 0 \end{cases}\]'),
      '⟦ cases: " a "  x>0 ; "⟦b"  x≤0 ⟧',
    );
    expect(
      convertLatex(r'\[\begin{cases} \text{b⟧} & x>0 \\ 0 & x\le 0 \end{cases}\]'),
      '⟦ cases: "b⟧"  x>0 ; 0  x≤0 ⟧',
    );
    // 改写环境在左大括号与 dcases 下正常转写
    for (final env in ['align*', 'gather*', 'split', 'multline*', 'flalign*']) {
      final src =
          '\\[\\left\\{\\begin{$env} x &= 1 \\\\ y &= 2 \\end{$env}\\right.\\]';
      expect(convertLatex(src), '⟦ cases: x=1  "" ; y=2  "" ⟧', reason: env);
    }
    expect(
      convertLatex(r'\[\begin{dcases} \frac{1}{2} & x \in [0, 1) \\ 0 & x \ge 1 \end{dcases}\]'),
      '⟦ cases: ½  "x∈[0,1)" ; 0  x≥1 ⟧',
    );
  });
}
