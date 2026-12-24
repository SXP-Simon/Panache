import 'package:flutter/widgets.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  test('rcases 与 drcases 转为两列右大括号结构并保留后续蕴含号', () {
    expect(
      convertLatex(
        r'\[\begin{rcases} x = r\cos\theta \\ y = r\sin\theta \end{rcases} \implies x^2+y^2=r^2\]',
      ),
      '⟦ rcases: x=rcos θ  "" ; y=rsin θ  "" ⟧ ⇒ x²+y²=r²',
    );
    expect(
      convertLatex(
        r'\[\begin{drcases} u_t = a^2 u_{xx}, & x \in [0, l) \\ u(x,0) = \frac{1}{2}\sin x, & x \in (0, l] \end{drcases} \implies u(x,t)\]',
      ),
      '⟦ rcases: uₜ=a²uₓₓ,  "x∈[0,l)" ; u(x,0)=½sin x,  "x∈(0,l]" ⟧ ⇒ u(x,t)',
    );
    expect(
      convertLatex(
        r'\[\begin{rcases} \text{rcases: a} & b \\ \text{──} & c \end{rcases}\]',
      ),
      '⟦ rcases: "rcases: a"  b ; "──"  c ⟧',
    );
  });

  test('左空定界右大括号 aligned/matrix/array 转为 rcases', () {
    expect(
      convertLatex(
        r'\[\left.\begin{aligned} x + 2y &= 5 \\ 3x - y &= 1 \end{aligned}\right\} \implies x=1, y=2\]',
      ),
      '⟦ rcases: x+2y=5  "" ; 3x-y=1  "" ⟧ ⇒ x=1,y=2',
    );
    expect(
      convertLatex(
        r'\[\left.\begin{aligned} u_t &= a^2 u_{xx}, & x &\in [0, l) \\ u(x,0) &= 0, & x &\in (0, l] \end{aligned}\right\}\]',
      ),
      '⟦ rcases: uₜ=a²uₓₓ,  "x∈[0,l)" ; u(x,0)=0,  "x∈(0,l]" ⟧',
    );
    expect(
      convertLatex(
        r'\[\left.\begin{matrix} a=0 \\ b=0 \end{matrix}\right\} \iff a^2+b^2=0\]',
      ),
      '⟦ rcases: a=0  "" ; b=0  "" ⟧ ⇔ a²+b²=0',
    );
    expect(
      convertLatex(
        r'\[\left.\begin{array}{ll} x=1 & t>0 \\ x=0 & t\le 0 \end{array}\right\}\]',
      ),
      '⟦ rcases: x=1  t>0 ; x=0  t≤0 ⟧',
    );
    expect(
      convertLatex(
        r'\[\left.\begin{aligned} \text{ } & \\ x &= 1 \end{aligned}\right\}\]',
      ),
      '⟦ rcases: x=1  "" ⟧',
    );
  });

  test('非法右大括号结构（三列、分隔线、嵌套多行控制字符）保留源码', () {
    for (final raw in [
      r'\[\begin{rcases} a & b & c \\ d & e & f \end{rcases}\]',
      r'\[\left.\begin{array}{l|l} x & 1 \\ y & 2 \end{array}\right\}\]',
      r'\[\left.\begin{aligned} a &= 1 & b &= 2 & c &= 3 \end{aligned}\right\}\]',
      r'\[\left.\begin{matrix} \begin{aligned} a &= 1 \\ b &= 2 \end{aligned} & c \end{matrix}\right\}\]',
    ]) {
      expect(convertLatex(raw), raw);
    }
  });

  test('prepareHandwritingText 完整作业链路保留右大括号方程组语义', () {
    const doc = '''
极坐标换元：
\$\\begin{rcases} x = r\\cos\\theta \\\\ y = r\\sin\\theta \\end{rcases} \\implies x^2+y^2=r^2\$
''';
    expect(
      prepareHandwritingText(doc),
      '极坐标换元：\n⟦ rcases: x=rcos θ  "" ; y=rsin θ  "" ⟧ ⇒ x²+y²=r²',
    );
  });

  testWidgets('Math.tex 预览兼容 rcases 与 drcases', (tester) async {
    for (final raw in [
      r'\begin{rcases} x = r\cos\theta \\ y = r\sin\theta \end{rcases} \implies r',
      r'\begin{drcases} \frac{dx}{dt} = 1 \\ \frac{dy}{dt} = 2 \end{drcases}',
    ]) {
      var fellBack = false;
      final prepared = prepareFormulaForPreview(raw);
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: Math.tex(
            prepared,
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
}
