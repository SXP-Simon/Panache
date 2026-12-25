import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/siunitx_latex.dart';

void main() {
  test('uncertainty is an integer count of the last printed place', () {
    for (final e in const {
      '12(3)': r'12\pm3',
      '-.12(4)': r'-.12\pm0.04',
      '3.1(12)': r'3.1\pm1.2',
      '9.810(012)': r'9.810\pm0.012',
      '0.0000(0)': r'0.0000\pm0.0000',
      '-0.0230(15)': r'-0.0230\pm0.0015',
      '1.23(4)E-03': r'(1.23\pm0.04)\times10^{-3}',
      '1.000000000000000001(2)': r'1.000000000000000001\pm0.000000000000000002',
    }.entries) {
      expect(normalizeSiNumber(e.key), e.value, reason: e.key);
    }
    for (final invalid in [
      '1.2()',
      '1.2(-4)',
      '1.2(4)(2)',
      '1.2(4)e1000',
      '1(2.4)',
      '1(${'1' * 1024})',
    ]) {
      expect(normalizeSiNumber(invalid), isNull, reason: invalid);
    }
  });

  test('quantities, ranges, angles and lists preserve precision on repeat', () {
    for (final e in const {
      r'$\num{1.23(4)}$': '1.23±0.04',
      r'$\qty{1.23(4)e-3}{\kg}$': '(1.23±0.04)×10⁻³ kg',
      r'$\SI{9.810(12)}{m/s^2}$': '(9.810±0.012) m/s²',
      r'$\ang{1.23(4)}$': '(1.23±0.04)°',
      r'$\numrange{1.23(4)}{5}$': '(1.23±0.04)~5',
      r'$\qtylist{1.2(3);4.56(7)}{\m}$': '(1.2±0.3) m, (4.56±0.07) m',
    }.entries) {
      expect(prepareHandwritingText(e.key), e.value, reason: e.key);
      expect(
        prepareHandwritingText(e.key, packages: builtInTexPackages()),
        e.value,
      );
      expect(prepareHandwritingText(e.value), e.value);
    }
  });
}
