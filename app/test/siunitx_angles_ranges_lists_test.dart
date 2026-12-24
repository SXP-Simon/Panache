import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/siunitx_latex.dart';

void main() {
  final builtins = builtInTexPackages();

  group('siunitx 角度 \\ang', () {
    const cases = {
      r'$\ang{45}$': '45°',
      r'$\ang{-12.5}$': '-12.5°',
      r'$\ang{.5}$': '.5°',
      r'$\ang{1.5e-3}$': '1.5×10⁻³°',
      r'$\ang{45 +- 0.5}$': '(45±0.5)°',
      r'$\ang{45 +- 0.5e-2}$': '(45±0.5)×10⁻²°',
      r'$\ang{30;15;45}$': '30°15′45′′',
      r'$\ang{30;15}$': '30°15′',
      r'$\ang{30;15;}$': '30°15′',
      r'$\ang{;15;45}$': '15′45′′',
      r'$\ang{;;45.25}$': '45.25′′',
      r'$\ang{30;;45}$': '30°45′′',
      r'$\ang{-0;15;30}$': '-0°15′30′′',
      r'$\ang{; -15 ; 30}$': '-15′30′′',
      r'$\ang{30;15.5}$': '30°15.5′',
      r'$\ang{30;15.5;}$': '30°15.5′',
      r'$\ang{30.5;;}$': '30.5°',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
        expect(convertLatex(entry.key, packages: builtins), entry.value);
      });
    }

    test('拒绝非法或带选项的 \\ang', () {
      for (final source in [
        r'$\ang{}$',
        r'$\ang{;}$',
        r'$\ang{;;}$',
        r'$\ang{30;-15;0}$',
        r'$\ang{30.5;15;0}$',
        r'$\ang{30;15.5;10}$',
        r'$\ang{1;2;3;4}$',
        r'$\ang{1.23(4)}$',
        r'$\ang[option]{45}$',
        r'$\ang{foo}$',
      ]) {
        expect(convertLatex(source), source, reason: source);
        expect(convertLatex(source, packages: builtins), source, reason: source);
        expect(normalizeCourseLatex(source), source, reason: source);
      }
      expect(normalizeSiAngle('1' * 1025), isNull);
    });
  });

  group('siunitx 区间 \\numrange / \\SIrange / \\qtyrange', () {
    const cases = {
      r'$\numrange{1}{10}$': '1–10',
      r'$\numrange{1.0e2}{2.5e3}$': '1.0×10²–2.5×10³',
      r'$\numrange{-20}{-5}$': '-20–(-5)',
      r'$\numrange{1.0 +- 0.1}{2.0 +- 0.2}$': '(1.0±0.1)–(2.0±0.2)',
      r'$\SIrange{-40}{85}{\celsius}$': '-40–85 °C',
      r'$\qtyrange{400}{700}{\nano\meter}$': '400–700 nm',
      r'$\SIrange{1.0}{2.5}{\m\per\s\squared}$': '1.0–2.5 m/s²',
      r'$\qtyrange{10}{22}{uF}$': '10–22 μF',
      r'$\qtyrange{0.10}{0.50}{mol/L}$': '0.10–0.50 mol/L',
      r'$\SIrange{-20}{-5}{\celsius}$': '-20–(-5) °C',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
        expect(convertLatex(entry.key, packages: builtins), entry.value);
      });
    }

    test('拒绝非法单位、选项与缺参区间', () {
      for (final source in [
        r'$\SIrange{10}{20}{foo/bar}$',
        r'$\qtyrange[range-phrase=to]{1}{2}{\m}$',
        r'$\numrange{1.23(4)}{5}$',
        r'$\SIrange{10}{20}$',
        r'$\numrange{10}$',
      ]) {
        expect(convertLatex(source), source, reason: source);
        expect(convertLatex(source, packages: builtins), source, reason: source);
      }
      expect(normalizeSiQuantityRange('1', '2', 'm' * 1025), isNull);
    });
  });

  group('siunitx 列表 \\numlist / \\SIlist / \\qtylist', () {
    const cases = {
      r'$\numlist{1;2;3}$': '1, 2, 3',
      r'$\numlist{42}$': '42',
      r'$\numlist{1.0e2; 2.5e3}$': '1.0×10², 2.5×10³',
      r'$\numlist{1.0 +- 0.1; 2.0 +- 0.2}$': '1.0±0.1, 2.0±0.2',
      r'$\SIlist{1.0; 2.2; 4.7}{\kohm}$': '1.0 kΩ, 2.2 kΩ, 4.7 kΩ',
      r'$\qtylist{10; 20; 47}{uF}$': '10 μF, 20 μF, 47 μF',
      r'$\boxed{\SIlist{10;20;50}{\hertz}}$': '⟦ box: 10 Hz, 20 Hz, 50 Hz ⟧',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        if (entry.key.contains(r'\boxed')) {
          expect(convertLatex(entry.key, packages: builtins), entry.value);
        } else {
          expect(convertLatex(entry.key), entry.value);
          expect(convertLatex(entry.key, packages: builtins), entry.value);
        }
      });
    }

    test('拒绝空项、尾分号与超长列表', () {
      for (final source in [
        r'$\numlist{}$',
        r'$\numlist{1;2;}$',
        r'$\numlist{1;;2}$',
        r'$\SIlist{1;2}{foo/bar}$',
        r'$\qtylist[list-final-separator=and]{1;2}{m}$',
      ]) {
        expect(convertLatex(source), source, reason: source);
        expect(convertLatex(source, packages: builtins), source, reason: source);
      }
      final overLimit = List.generate(33, (i) => '$i').join(';');
      expect(normalizeSiNumberList(overLimit), isNull);
    });
  });

  group('siunitx 乘积量 \\numproduct / \\SIproduct / \\qtyproduct', () {
    const cases = {
      r'$\numproduct{3 x 4 x 5}$': '3×4×5',
      r'$\numproduct{1.5e2 x 2.0e3}$': '1.5×10²×2.0×10³',
      r'$\numproduct{3 \times 4}$': '3×4',
      r'$\numproduct{2.0 +- 0.1 x 3.0 +- 0.1}$': '(2.0±0.1)×(3.0±0.1)',
      r'$\numproduct{2 x -3}$': '2×(-3)',
      r'$\SIproduct{22.86 x 10.16}{\mm}$': '22.86 mm×10.16 mm',
      r'$\qtyproduct{3 \times 4 \times 5}{\cm}$': '3 cm×4 cm×5 cm',
      r'$\qtyproduct{2 x -3}{m}$': '2 m×(-3 m)',
    };
    for (final entry in cases.entries) {
      test(entry.key, () {
        expect(convertLatex(entry.key), entry.value);
        expect(convertLatex(entry.key, packages: builtins), entry.value);
      });
    }

    test('拒绝残缺乘积与非法因子', () {
      for (final source in [
        r'$\numproduct{}$',
        r'$\numproduct{2 x}$',
        r'$\numproduct{x 3}$',
        r'$\numproduct{2 x x 3}$',
        r'$\SIproduct{2 x 3}{foo/bar}$',
      ]) {
        expect(convertLatex(source), source, reason: source);
        expect(convertLatex(source, packages: builtins), source, reason: source);
      }
      final overLimit = List.generate(33, (i) => '$i').join(' x ');
      expect(normalizeSiNumberProduct(overLimit), isNull);
    });
  });

  group('qtyerr 升级与自定义包覆盖、裸行与保护区', () {
    test('qtyerr 支持 siunitx 宏单位与简写单位', () {
      expect(
        convertLatex(
          r'$\qtyerr{9.81}{0.02}{\meter\per\second\squared}$',
          packages: builtins,
        ),
        '(9.81±0.02) m/s²',
      );
      expect(
        convertLatex(r'$\qtyerr{10}{0.5}{uF}$', packages: builtins),
        '(10±0.5) μF',
      );
    });

    test('自定义扩展包仍可覆盖原生 siunitx 命令', () {
      const custom = TexPackage(
        id: 'user.custom-ang',
        name: 'Custom',
        macros: [TexMacroRule(command: r'\ang', args: 1, template: r'(#1)^\circ')],
      );
      expect(
        convertLatex(r'$\ang{30}$', packages: [...builtins, custom]),
        '(30)°',
      );
    });

    test('裸行文本与字面量保护', () {
      const bare =
          r'夹角 \ang{30;15;45}，波段 \qtyrange{400}{700}{\nano\meter}，'
          r'电阻 \SIlist{1.0;2.2;4.7}{\kohm}，波导 \SIproduct{22.86 x 10.16}{\mm}。';
      const expected =
          '夹角 30°15′45′′，波段 400–700 nm，'
          '电阻 1.0 kΩ, 2.2 kΩ, 4.7 kΩ，波导 22.86 mm×10.16 mm。';
      expect(convertLatex(bare), expected);
      expect(convertLatex(bare, packages: builtins), expected);
      expect(prepareHandwritingText(bare, packages: builtins), expected);

      for (final protected in [
        r'\text{\ang{30;15;45}}',
        r'`\SIrange{1}{2}{m}`',
      ]) {
        expect(convertLatex(protected), protected, reason: protected);
        expect(convertLatex(protected, packages: builtins), protected, reason: protected);
      }
      expect(normalizeCourseLatex(r'\\ang{45}'), r'\\ang{45}');
      expect(convertLatex(r'\\ang{45}'), '\nang{45}');
      expect(convertLatex(r'\\ang{45}', packages: builtins), '\nang{45}');
    });

    test('审查补充边界：0x 乘积、前导空项、qtyerr 预览与缺参不吞后续命令', () {
      for (final source in [
        r'$\numproduct{0x10}$',
        r'$\SIproduct{0x10}{m}$',
        r'$\numproduct{2 \timesa 3}$',
        r'$\numlist{;1;2}$',
        r'$\qtyerr{10}{1}{rpm}$',
      ]) {
        expect(convertLatex(source, packages: builtins), source, reason: source);
      }
      expect(convertLatex(r'$\numproduct{5}$'), '5');
      expect(convertLatex(r'$\numproduct{0 x 10}$'), '0×10');
      expect(convertLatex(r'$\qtyproduct{2 x -3 +- 0.1}{m}$'), '2 m×(-3±0.1) m');
      expect(
        convertLatex(r'$\qtyrange{1.0 +- 0.1}{2.0 +- 0.2}{\volt}$'),
        '(1.0±0.1)–(2.0±0.2) V',
      );
      expect(
        prepareFormulaForPreview(r'\qtyerr{10}{0.5}{uF}', packages: builtins),
        r'\left(10 \pm 0.5\right)\,\mathrm{μF}',
      );
      expect(
        convertLatex(r'区间 \SIrange{10}{20} \ang{30}'),
        r'区间 \SIrange{10}{20} 30°',
      );
      expect(
        convertLatex(r'区间 \SIrange{10}{20} \ang{30}', packages: builtins),
        r'区间 \SIrange{10}{20} 30°',
      );
      expect(
        normalizeCourseLatex(r'\SIrange{10} + \num{2e3}'),
        r'\SIrange{10} + 2\times10^{3}',
      );
      expect(
        normalizeCourseLatex(r'\SIrange{10}{20} + \num{2e3}'),
        r'\SIrange{10}{20} + 2\times10^{3}',
      );
    });
  });
}
