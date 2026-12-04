import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  test(
    'pasted derivations retain all six limits and both summation bounds',
    () {
      const input = '''（3）
∫ₑ^(e²)(1)/(xln x)dx=∫ₑ^(e²)(1)/(ln x)d(ln x)
 =ln |ln x||_e^(e²)
 =ln(ln e²)-ln(ln e)
 =ln 2
（5）
∫₀^((π)/(4))tan² xdx=∫₀^((π)/(4))((sec)² x-1)dx
 =(tan x-x)|_0^((π)/(4))
 =tan (π)/(4)-(π)/(4)
  -(tan 0-0)
 =1-(π)/(4)
（1）
lim _n→∞(1)/(n⁴)(1³+2³+···+n³)
 =lim _n→∞(1)/(n⁴)[(n(n+1))/(2)]²
 =lim _n→∞(n²(n+1)²)/(4n⁴)
 =¼
（3）
lim _n→∞n((1)/(n²+1)+(1)/(n²+2²)+···+(1)/(2n²))
 =lim _n→∞(1)/(n)[(1)/(1+((1)/(n))²)+(1)/(1+((2)/(n))²)+···+(1)/(1+((n)/(n))²)]
 =lim n→∞(1)/(n)∑(k=1)ⁿ(1)/(1+((k)/(n))²)
 =∫₀¹(1)/(1+x²)
,dx
 =arctan x|_0¹
 =(π)/(4)''';
      String prepare(String source) =>
          prepareHandwritingText(source, packages: builtInTexPackages());
      final expected = input
          .replaceAll(RegExp(r'lim _?n→∞'), 'lim_(n→∞)')
          .replaceAll('∑(k=1)ⁿ', '∑ₖ₌₁ⁿ');
      final result = prepare(input);
      expect(result, expected);
      expect(prepare(result), result);
    },
  );
}
