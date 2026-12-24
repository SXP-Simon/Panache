import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  test('23 个常见 STEM 数学算子正常转为直立算子而不回退源码', () {
    const ops = [
      'arccot',
      'arcsec',
      'arccsc',
      'sech',
      'csch',
      'arcsinh',
      'arccosh',
      'arctanh',
      'arccoth',
      'arcsech',
      'arccsch',
      'arsinh',
      'arcosh',
      'artanh',
      'arcoth',
      'arsech',
      'arcsch',
      'sgn',
      'lcm',
      'rot',
      'erf',
      'erfc',
      'supp',
    ];
    for (final op in ops) {
      expect(convertLatex('\\$op x'), '$op x', reason: 'bare $op');
      expect(convertLatex('\$\\$op x\$'), '$op x', reason: 'cmd $op');
      expect(convertLatex('\$\\$op{x}\$'), '$op x', reason: 'braced $op');
      expect(convertLatex('\$\\$op(x)\$'), '$op(x)', reason: 'paren $op');
      expect(convertLatex('\$\\$op^2 x\$'), '$op² x', reason: 'power $op');
    }
  });

  test('dirty-04 俄式与工程算子题解完整转写', () {
    expect(
      convertLatex(
        r'$\int \frac{\mathrm{d}x}{\sqrt{x^2+1}} = \arcsinh x + C$',
      ),
      '∫(dx)/(√(x²+1))=arcsinh x+C',
    );
    expect(
      convertLatex(r'$\int \frac{\mathrm{d}x}{1+x^2} = -\arccot x + C$'),
      '∫(dx)/(1+x²)=-arccot x+C',
    );
    expect(convertLatex(r'$\sgn(x) = \frac{x}{|x|}$'), 'sgn(x)=(x)/(|x|)');
    expect(
      convertLatex(r'$\gcd(a,b)\cdot\lcm(a,b) = |ab|$'),
      'gcd(a,b)·lcm(a,b)=|ab|',
    );
    expect(convertLatex(r'$\rot \vec{F} = \nabla \times \vec{F}$'), 'rot F⃗=∇×F⃗');
    expect(convertLatex(r'$\operatorname{erf}(x)+\erfc(x)=1$'), 'erf(x)+erfc(x)=1');
    expect(convertLatex(r'$\supp(f)$'), 'supp(f)');
  });

  test('算子后接重音、根式、定界符、连写算子与换行不再因 greediness 失败', () {
    expect(convertLatex(r'$\rot \vec{F}$'), 'rot F⃗');
    expect(convertLatex(r'$\rot \vec F$'), 'rot F⃗');
    expect(convertLatex(r'$\arcsinh \sqrt{x^2+1}$'), 'arcsinh √(x²+1)');
    expect(convertLatex(r'$\arcsinh \sqrt[3]{x}$'), 'arcsinh ³√(x)');
    expect(convertLatex(r'$\sgn\left(\frac{x}{2}\right)$'), 'sgn((x)/(2))');
    expect(convertLatex(r'$\arccot \cos x$'), 'arccot cos x');
    expect(convertLatex(r'$\arccot \arcsinh x$'), 'arccot arcsinh x');
    expect(convertLatex(r'$\arccot^2 \cos x$'), 'arccot² cos x');
    expect(
      convertLatex(r'$\begin{aligned} y &= \sgn \\ z &= 1 \end{aligned}$'),
      'y=sgn\nz=1',
    );
    expect(convertLatex(r'$\operatorname{curl} \vec{F}$'), 'curl F⃗');
    expect(
      convertLatex(r'$\operatorname{curl}\left(\vec{F}\right)$'),
      'curl(F⃗)',
    );
    expect(convertLatex(r'$\operatorname{sgn}^{2^{n}}\vec{F}$'), 'sgn^(2ⁿ) F⃗');
    expect(convertLatex(r'$\operatorname{sgn}\sqrt{x}^2$'), 'sgn(√(x))²');
    expect(convertLatex(r'$\operatorname{sgn}\operatorname{rot}\vec{F}$'), 'sgn rot F⃗');
    expect(
      convertLatex(r'$\operatorname{sgn}\sqrt{\operatorname{rot}\vec{F}}$'),
      'sgn √(rot F⃗)',
    );
    expect(convertLatex(r'$\operatorname{rot}\mathbf{A}$'), 'rot A');
    expect(convertLatex(r'$\sgn\lvert x\rvert$'), 'sgn |x|');
    expect(convertLatex(r'$\operatorname{sgn}\left[x\right]$'), 'sgn[x]');
    expect(
      normalizeCourseLatex(r'\operatorname*{lim} x'),
      r'\operatorname*{lim} x',
    );
    expect(
      normalizeCourseLatex(r'\ce{unknown: \operatorname{rot} \vec{F}}'),
      r'\ce{unknown: \operatorname{rot} \vec{F}}',
    );
    expect(
      normalizeCourseLatex(r'\operatorname{sgn} \sqrt[3'),
      r'\operatorname{sgn} \sqrt[3',
    );
    expect(
      normalizeCourseLatex(r'\operatorname{sgn}^2_{'),
      r'\operatorname{sgn}^2_{',
    );
    expect(
      normalizeCourseLatex(r'\operatorname{sgn} \vec' '𝑥'),
      r'\operatorname{sgn}{\vec' '𝑥}',
    );
    expect(
      convertLatex(r'$\operatorname{sgn \vec{F}$'),
      r'$\operatorname{sgn \vec{F}$',
    );
  });

  test('俄式/中式三角与双曲算子幂次不加多余括号', () {
    expect(convertLatex(r'$\tg^2 x + 1 = \sec^2 x$'), 'tg² x+1=sec² x');
    expect(convertLatex(r'$\ctg^2 x + 1 = \cosec^2 x$'), 'ctg² x+1=cosec² x');
    expect(convertLatex(r'$\ch^2 x - \sh^2 x = 1$'), 'ch² x-sh² x=1');
    expect(convertLatex(r'$\th^2 x + \sech^2 x = 1$'), 'th² x+sech² x=1');
    expect(convertLatex(r'$\cth^2 x - \csch^2 x = 1$'), 'cth² x-csch² x=1');
    expect(convertLatex(r'$\cotg^2 x$'), 'cotg² x');
    expect(convertLatex(r'$\arctg^2 x + \arcctg^2 x$'), 'arctg² x+arcctg² x');
  });

  test('text 与 verb 内的算子命令保持原样不被改写', () {
    expect(
      normalizeCourseLatex(r'\text{keep \arccot and \sgn}'),
      r'\text{keep \arccot and \sgn}',
    );
    expect(
      normalizeCourseLatex(
        r'\textrm{\lcm} \textbf{\rot} \textit{\erf} \texttt{\supp}',
      ),
      r'\textrm{\lcm} \textbf{\rot} \textit{\erf} \texttt{\supp}',
    );
    expect(
      normalizeCourseLatex(r'\verb|\arccot \sgn| + \sgn(x)'),
      r'\verb|\arccot \sgn| + \operatorname{sgn}(x)',
    );
    expect(
      normalizeCourseLatex(r'\verb*|\lcm \rot| + \lcm(a,b)'),
      r'\verb*|\lcm \rot| + \operatorname{lcm}(a,b)',
    );
    expect(normalizeCourseLatex(r'\verb|\arccot'), r'\verb|\arccot');
    expect(
      normalizeCourseLatex(r'\verb|\operatorname{rot} \vec{F}|'),
      r'\verb|\operatorname{rot} \vec{F}|',
    );
    expect(
      normalizeCourseLatex(r'\text{\operatorname{rot} \vec{F}}'),
      r'\text{\operatorname{rot} \vec{F}}',
    );
    // 代码保护与未识别命令边界
    expect(
      convertLatex(r'已知 $\arccot 1 = \frac{\pi}{4}$，代码 `\sgn`'),
      '已知 arccot 1=(π)/(4)，代码 `\\sgn`',
    );
    // 不会截断以算子为前缀的未知命令
    expect(convertLatex(r'$\arccotfoo x$'), r'$\arccotfoo x$');
  });
}
