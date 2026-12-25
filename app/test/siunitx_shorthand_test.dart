import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/siunitx_latex.dart';

void main() {
  group('siunitx 常用简写宏', () {
    const cases = {
      r'$\SI{25}{\celsius}$': '25 °C',
      r'$\SI{1.000}{\m}$': '1.000 m',
      r'$\SI{2.006}{\s}$': '2.006 s',
      r'$\SI{9.81}{\m\per\s\squared}$': '9.81 m/s²',
      r'$\SI{2.4}{\GHz}$': '2.4 GHz',
      r'$\SI{4.7}{\kohm}$': '4.7 kΩ',
      r'$\SI{10}{\uF}$': '10 μF',
      r'$\SI{12}{\mA}$': '12 mA',
      r'$\SI{250}{\mL}$': '250 mL',
      r'$\SI{210}{\GPa}$': '210 GPa',
      r'$\SI{150}{\MPa}$': '150 MPa',
      r'$\SI{1.5}{\angstrom}$': '1.5 Å',
      r'$\si{\m\per\s^2}$': 'm/s²',
      r'$\si{\cm^{-3}}$': 'cm⁻³',
      r'$\si{\per\uF}$': '1/μF',
      r'$\SI{5}{\kohm\squared}$': '5 (kΩ)²',
      r'$\SI{10}{\milli\m}$': '10 mm',
      r'$\SI{5}{\femto\s}$': '5 fs',
      r'$\SI{1013}{\hecto\Pa}$': '1013 hPa',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
      });
    }
  });

  group('显式 +- 与 \\pm 不确定度', () {
    test('独立数值与科学计数法', () {
      expect(normalizeSiNumber('9.81 +- 0.02'), r'9.81\pm0.02');
      expect(normalizeSiNumber(r'9.81 \pm 0.02'), r'9.81\pm0.02');
      expect(normalizeSiNumber('9.81 +- 0.02e-3'), r'(9.81\pm0.02)\times10^{-3}');
      expect(
        normalizeSiNumber('(9.81 +- 0.02)e-3'),
        r'(9.81\pm0.02)\times10^{-3}',
      );
      expect(convertLatex(r'$\num{9.81 +- 0.02e-3}$'), '(9.81±0.02)×10⁻³');
    });

    test('带单位的不确定度自动包裹括号', () {
      expect(
        convertLatex(r'$\SI{9.81 +- 0.02}{\m\per\s\squared}$'),
        '(9.81±0.02) m/s²',
      );
      expect(convertLatex(r'$\SI{1.25 \pm 0.03}{\kPa}$'), '(1.25±0.03) kPa');
      expect(
        convertLatex(r'$\SI{9.81 +- 0.02e-3}{\m}$'),
        '(9.81±0.02)×10⁻³ m',
      );
    });
  });

  group('有界斜线字面 ASCII 单位', () {
    const cases = {
      r'$\qty{0.10}{mol/L}$': '0.10 mol/L',
      r'用 \qty{0.10}{mol/L} NaOH 滴定': '用 0.10 mol/L NaOH 滴定',
      r'$\SI{9.81}{m/s^2}$': '9.81 m/s²',
      r'$\unit{J/(mol K)}$': 'J/(mol K)',
      r'$\unit{1/s}$': '1/s',
      r'$\unit{kg m/s^2}$': 'kg m/s²',
      r'$\SI{10}{uF}$': '10 μF',
      r'$\unit{1/(mol K)}$': '1/(mol K)',
      r'$\SI{36}{km/h}$': '36 km/h',
      r'$\unit{A/V}$': 'A/V',
      r'$\SI{10}{mHz}$': '10 mHz',
      r'$\SI{-9.81 +- 0.02}{\m}$': '(-9.81±0.02) m',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
      });
    }
  });

  group('不支持与歧义写法继续保留原文', () {
    for (final source in [
      r'$\num{1.23(4.5)}$',
      r'$\num{9.81 +- -0.02}$',
      r'$\num{1e2 +- 3}$',
      r'$\num{9.81\pmx}$',
      r'$\num{(9.81 +- 0.02)}$',
      r'$\SI{9.81}{m.s^{-2}}$',
      r'$\SI{1}{\kilo\kohm}$',
      r'$\SI{1}{\milli\kg}$',
      r'$\SI{1}{\kilo\kilogram}$',
      r'$\SI{1}{\milli\kilogram}$',
      r'$\SI{1}{\kilo\celsius}$',
      r'$\SI{1}{\milli\degreeCelsius}$',
      r'$\SI{1}{\milli\angstrom}$',
      r'$\SI{1}{\kilo\dB}$',
      r'$\SI{1}{\milli\decibel}$',
      r'$\SI{1}{\kilo\percent}$',
      r'$\SI{1}{\milli\hour}$',
      r'$\SI{1}{\m\squared^2}$',
      r'$\SI{1}{\m\tothe{2}^3}$',
      r'$\SI{1}{\m^2^3}$',
      r'$\SI{1}{\m^2\squared}$',
      r'$\SI{1}{\m^1000}$',
      r'$\SI{1}{\m^{1000}}$',
      r'$\SI{1}{\m^12}$',
      r'$\SI{1}{foo/bar}$',
      r'$\SI{1}{m/s/s}$',
      r'$\SI{1}{m/1}$',
      r'$\SI{1}{J/((mol K))}$',
      r'$\SI{1}{J/(mol) (K)}$',
      r'$\SI{1}{m/}$',
      r'$\SI{1}{/s}$',
      r'$\SI{1}{m/(1 s)}$',
      r'$\SI{1}{1/1}$',
      r'$\SI{1}{a/b}$',
      r'$\qty{0.10}{mol/L} + \unknown$',
      r'$\SI[parse-numbers=false]{2}{\volt}$',
      r'$\qty(\frac{a}{b})$',
      r'\si{\m\squared\cubed}',
      r'\si{\m\tothe{1000}}',
    ]) {
      test(source, () {
        expect(convertLatex(source), source);
        if (!source.contains(r'\unknown')) {
          expect(normalizeCourseLatex(source), source);
        }
      });
    }
  });
}
