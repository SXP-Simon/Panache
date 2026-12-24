import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  test('left/right 与 evalat 求值竖线输出 eval / eval[double] 结构协议', () {
    expect(
      convertLatex(r'$\left.\frac{x^3}{3}\right|_0^1$'),
      '⟦ eval: (x³)/(3) ; lower=0 ; upper=1 ⟧',
    );
    expect(
      convertLatex(r'$\left.-x\cos x\right|_0^{\pi}$'),
      '⟦ eval: -xcos x ; lower=0 ; upper=π ⟧',
    );
    expect(
      convertLatex(r'$\left.\frac{\mathrm{d}f}{\mathrm{d}x}\right|_{x=0}$'),
      '⟦ eval: (df)/(dx) ; lower="x=0" ⟧',
    );
    expect(
      convertLatex(r'$\left.\frac{u^2+1}{u}\right\|_1^e$'),
      '⟦ eval[double]: (u²+1)/(u) ; lower=1 ; upper=e ⟧',
    );
    expect(
      convertLatex(r'$\left.F(x)\right|^b$'),
      '⟦ eval: F(x) ; upper=b ⟧',
    );
    expect(
      convertLatex(
        r'$\evalat{x^2}{0}{1}$',
        packages: builtInTexPackages(),
      ),
      '⟦ eval: x² ; lower=0 ; upper=1 ⟧',
    );
  });

  test('定号尺寸竖线识别为求值竖线并保留一元负号与分式边界', () {
    expect(
      convertLatex(r'$F(x)\Big|_a^b$'),
      '⟦ eval: F(x) ; lower=a ; upper=b ⟧',
    );
    expect(
      convertLatex(r'$a + \frac{x^2}{2}\Big|_0^1$'),
      'a+⟦ eval: (x²)/(2) ; lower=0 ; upper=1 ⟧',
    );
    expect(
      convertLatex(r'$= -x\cos x\Big|_0^\pi + 1$'),
      '=⟦ eval: -xcos x ; lower=0 ; upper=π ⟧+1',
    );
    expect(
      convertLatex(r'$(x^2+1)\bigg|_0^1$'),
      '⟦ eval: (x²+1) ; lower=0 ; upper=1 ⟧',
    );
    expect(
      convertLatex(r'$F(x)\Bigr|_a^b$'),
      '⟦ eval: F(x) ; lower=a ; upper=b ⟧',
    );
    expect(
      convertLatex(r'$F(x)\Big\|_1^e$'),
      '⟦ eval[double]: F(x) ; lower=1 ; upper=e ⟧',
    );
    expect(
      convertLatex(r'$F(x)\Big|_0^1 / 2$'),
      '(⟦ eval: F(x) ; lower=0 ; upper=1 ⟧)/2',
    );
    expect(
      convertLatex(r'$F(x)\Big|_0^1/2$'),
      '(⟦ eval: F(x) ; lower=0 ; upper=1 ⟧)/2',
    );
  });

  test('不误劫持成对绝对值、范数、条件竖线及异常边界安全回退', () {
    expect(convertLatex(r'$\Bigl|x\Bigr|_1$'), '|x|₁');
    expect(convertLatex(r'$\Biggl\|v\Biggr\|_p$'), '||v||ₚ');
    expect(convertLatex(r'$\Big|x\Big|_1$'), '|x|₁');
    expect(convertLatex(r'$|x|_1$'), '|x|₁');
    expect(convertLatex(r'$\|x\|_p$'), '||x||ₚ');
    expect(convertLatex(r'$P(A\Bigm|B)$'), 'P(A|B)');
    expect(convertLatex(r'$\Big|x\Bigr|_1$'), '|x|₁');
    expect(convertLatex(r'$(x\Big|_0^1)$'), '(⟦ eval: x ; lower=0 ; upper=1 ⟧)');
    expect(
      convertLatex(r'$\sin(F(x)\Big|_a^b)$'),
      'sin(⟦ eval: F(x) ; lower=a ; upper=b ⟧)',
    );
    expect(
      convertLatex(r'$a + (x\Big|_0^1)$'),
      'a+(⟦ eval: x ; lower=0 ; upper=1 ⟧)',
    );
    expect(
      convertLatex(r'$\Bigl(x\Big|_0^1\Bigr)$'),
      '(⟦ eval: x ; lower=0 ; upper=1 ⟧)',
    );
    expect(
      convertLatex(r'$f(-x\Big|_0^1)$'),
      'f(⟦ eval: -x ; lower=0 ; upper=1 ⟧)',
    );
    expect(
      convertLatex(r'$F(x)\Big|_a^b\Big|_c^d$'),
      '⟦ eval: ⟦ eval: F(x) ; lower=a ; upper=b ⟧ ; lower=c ; upper=d ⟧',
    );
    expect(convertLatex(r'$\left.\right|_0^1$'), r'$\left.\right|_0^1$');

    final nested = r'$\left.\left.x\right|_0^1\right|_2^3$';
    final convertedNested = convertLatex(nested);
    expect(convertedNested, '⟦ eval: ⟦ eval: x ; lower=0 ; upper=1 ⟧ ; lower=2 ; upper=3 ⟧');
    expect(convertedNested, isNot(contains(r'\"')));

    final huge = r'$\left.' + 'x' * 16001 + r'\right|_0^1$';
    expect(convertLatex(huge), huge);
  });
}
