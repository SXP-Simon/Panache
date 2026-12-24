import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  test('二项式系数输出上下堆叠 binom 结构协议而非 C(n, k)', () {
    expect(convertLatex(r'$\binom{n}{k}$'), '⟦ binom: n ; k ⟧');
    expect(convertLatex(r'$\dbinom{N-M}{n-k}$'), '⟦ binom: N-M ; n-k ⟧');
    expect(convertLatex(r'$\tbinom{n}{2}$'), '⟦ binom: n ; 2 ⟧');
    expect(convertLatex(r'${n \choose k}$'), '⟦ binom: n ; k ⟧');
    expect(
      convertLatex(r'$P(X=k)=\frac{\binom{M}{k}\binom{N-M}{n-k}}{\binom{N}{n}}$'),
      'P(X=k)=(⟦ binom: M ; k ⟧⟦ binom: N-M ; n-k ⟧)/(⟦ binom: N ; n ⟧)',
    );
    expect(convertLatex(r'$\binom{n}{k}^2$'), '(⟦ binom: n ; k ⟧)²');
    expect(
      convertLatex(r'$\binom{M}{k}/\binom{N}{n}$'),
      '(⟦ binom: M ; k ⟧)/(⟦ binom: N ; n ⟧)',
    );
  });

  test('嵌套二项式无引号膨胀且异常边界安全回退', () {
    final nested = convertLatex(r'$\binom{\binom{n}{r}}{k}$');
    expect(nested, '⟦ binom: ⟦ binom: n ; r ⟧ ; k ⟧');
    expect(nested, isNot(contains(r'\"')));

    expect(convertLatex(r'$\binom{}{k}$'), r'$\binom{}{k}$');
    expect(convertLatex(r'$\binom{n}{}$'), r'$\binom{n}{}$');

    final huge = r'$\binom{' + 'n' * 16001 + r'}{k}$';
    expect(convertLatex(huge), huge);
  });
}
