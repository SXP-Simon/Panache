import 'package:flutter/material.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

void main() {
  test('无参物理化学单位与标准态符号在公式、裸文本、上标和预览中一致转换', () {
    const cases = <String, String>{
      r'$\lambda = 589\,\AA$': 'λ=589 A\u030a',
      r'$\lambda = 589\,\angstrom$': 'λ=589 Å',
      r'$T = 25\,\celsius$': 'T=25 °C',
      r'$T = 25\,\textcelsius$': 'T=25 °C',
      r'$T = 98.6\,\fahrenheit$': 'T=98.6 °F',
      r'$T = 98.6\,\textfahrenheit$': 'T=98.6 °F',
      r'$R = 10\,\ohm$': 'R=10 Ω',
      r'$R = 10\,\textohm$': 'R=10 Ω',
      r'$d = 5\,\micro\mathrm{m}$': 'd=5 μm',
      r'$d = 5\,\textmu\mathrm{m}$': 'd=5 μm',
      r'$d = 5\,\upmu\mathrm{m}$': 'd=5 μm',
      r'$\theta = 45\textdegree$': 'θ=45°',
      r'$S = 35\,\perthousand$': 'S=35 ‰',
      r'$S = 35\,\permil$': 'S=35 ‰',
      r'$S = 35\,\textperthousand$': 'S=35 ‰',
      r'$\Delta_{\mathrm{r}} H_{\mathrm{m}}^\plimsoll$': 'ΔᵣHₘ^(⊖)',
      r'$\Delta_{\mathrm{r}} G_{\mathrm{m}}^\standardstate$': 'ΔᵣGₘ^(⊖)',
      r'波长 589 \AA，室温 25 \textcelsius，电阻 10 \textohm': '波长 589 A\u030a，室温 25 °C，电阻 10 Ω',
      r'盐度 35 \perthousand，夹角 45\textdegree，标准态 H^\plimsoll、E^\standardstate':
          '盐度 35 ‰，夹角 45°，标准态 H^(⊖)、E^(⊖)',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      final out = prepareHandwritingText(input);
      expect(out, expected, reason: input);
      expect(prepareHandwritingText(out), out, reason: 'idempotent: $input');
      expect(findUnconvertedTexSpans(out), isEmpty, reason: 'leftover: $out');
    }

    expect(prepareFormulaForPreview(r'T = 25\,\celsius'), r'T = 25\,{\degree\mathrm{C}}');
    expect(prepareFormulaForPreview(r'T = 98.6\,\fahrenheit'), r'T = 98.6\,{\degree\mathrm{F}}');
    expect(prepareFormulaForPreview(r'\theta = 45\textdegree'), r'\theta = 45{\degree}');
    expect(prepareFormulaForPreview(r'H^\plimsoll'), r'H^{\ominus}');
    expect(prepareFormulaForPreview(r'G^\standardstate'), r'G^{\ominus}');
    expect(prepareFormulaForPreview(r'589\,\AA'), r'589\,{\mathring{\mathrm{A}}}');
  });

  test('非 texttt 文本盒转写单位宏，并严格保护 texttt、verb、双反斜线与含可选参数课程宏', () {
    const converted = <String, String>{
      r'$\text{589 \AA}$': '589 A\u030a',
      r'$\text{25 \textcelsius{}}$': '25 °C',
      r'$\textrm{10 \textohm}$': '10 Ω',
      r'$\textbf{35 \textperthousand}$': '35 ‰',
      r'$\textnormal{45\textdegree}$': '45°',
      r'$\text{5 \textmu{}m}$': '5 μm',
      r'$\text{5 \textmu m}$': '5 μ m',
      r'$\text{98.6 \textfahrenheit}$': '98.6 °F',
    };
    for (final MapEntry(key: input, value: expected) in converted.entries) {
      final out = prepareHandwritingText(input);
      expect(out, expected, reason: input);
    }
    expect(normalizeCourseLatex(r'\mbox{45\textdegree}'), r'\text{45°}');
    expect(
      normalizeCourseLatex(r'\text{a \texttt{\AA} \AA}'),
      r'\text{a \texttt{\AA} {\r{A}}}',
    );

    for (final literal in [
      r'\texttt{\AA \textcelsius \textohm}',
      r'\verb|\AA \textcelsius|',
      r'\verb*|a \textdegree b|',
      r'\text{\verb|\AA|}',
      r'\text{\verb*|\textdegree|}',
      r'\\AA',
      r'\text{\SI{1}{\AA}}',
      r'\text{\SI[round-mode=places]{1}{\AA}}',
      r'\text{\qty[per-mode=symbol]{1}{\textcelsius}}',
      r'\text{\si[per-mode=symbol]{\textohm}}',
      r'\text{\unit[10]{\textohm}}',
      r'\text{Use \ce{NH4+} here}',
      r'\text{\unitfrac[1]{\AA}{\textdegree}}',
      r'\SI[parse-numbers=false]{2}{\celsius}',
      r'\SI[parse-numbers=false]{2}{\AA}',
      r'\qty[round-mode=places]{1}{\ohm}',
      r'\si[per-mode=symbol]{\micro\metre}',
    ]) {
      expect(normalizeCourseLatex(literal), literal, reason: literal);
    }
    for (final bareProtected in [
      r'\SI[parse-numbers=false]{2}{\celsius}',
      r'\SI[parse-numbers=false]{2}{\AA}',
      r'\qty[round-mode=places]{1}{\ohm}',
      r'\si[per-mode=symbol]{\micro\metre}',
      r'保留 \SI[parse-numbers=false]{2}{\celsius} 原文',
      r'保留 \qty[round-mode=places]{1}{\ohm} 原文',
      r'保留 \sfrac[opt]{\celsius}{2} 原文',
      r'保留 \unit[bad]{\AA} 原文',
    ]) {
      expect(convertLatex(bareProtected), bareProtected, reason: bareProtected);
    }
    expect(
      prepareHandwritingText(r'$\text{\SI{1}{\AA}}$'),
      isNot(contains('Å')),
    );
    expect(
      prepareHandwritingText(r'$\text{\SI[round-mode=places]{1}{\AA}}$'),
      isNot(contains('Å')),
    );
    expect(
      prepareHandwritingText(r'$\text{\unit[10]{\textohm}}$'),
      isNot(contains('Ω')),
    );
  });

  test('nicefrac 与 sfrac 支持斜分数、嵌套、上标、裸混合行除法分组与回退', () {
    const cases = <String, String>{
      r'$\nicefrac{1}{2}$': '½',
      r'$\sfrac{3}{4}$': '¾',
      r'$S_z = \nicefrac{\hbar}{2}$': 'S_(z)=(ℏ)/(2)',
      r'$x^\nicefrac{1}{2}$': 'x^(½)',
      r'$\nicefrac{\SI{1}{J}}{2}$': '(1 J)/(2)',
      r'$\nicefrac{\textcelsius}{2}$': '(°C)/(2)',
      r'$\nicefrac{\nicefrac{a}{b}}{c}$': '((a)/(b))/(c)',
      r'1/\nicefrac{a}{b}': '1/((a)/(b))',
      r'\nicefrac{a}{b}/\nicefrac{c}{d}': '((a)/(b))/((c)/(d))',
      r'比例 1/\nicefrac{a}{b}': '比例 1/((a)/(b))',
      r'比例 \nicefrac{a}{b}/\nicefrac{c}{d}': '比例 ((a)/(b))/((c)/(d))',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      final out = prepareHandwritingText(input);
      expect(out, expected, reason: input);
      expect(findUnconvertedTexSpans(out), isEmpty, reason: 'leftover: $out');
    }

    for (final fallback in [
      r'\sfrac[instance]{1}{2}',
      r'\sfrac[instance]{\celsius}{2}',
      r'\nicefrac{}{2}',
      r'\nicefrac{1}{}',
      r'\sfrac{1}{ }',
    ]) {
      expect(normalizeCourseLatex(fallback), fallback, reason: fallback);
      expect(prepareHandwritingText('\$$fallback\$'), '\$$fallback\$');
    }
  });

  test('units.sty 支持 unit 与 unitfrac 的数值、点乘、传统宏单位及安全回退', () {
    const cases = <String, String>{
      r'$\unit[50]{Hz}$': '50 Hz',
      r'$\unit[9.81 +- 0.02]{m/s^2}$': '(9.81±0.02) m/s²',
      r'$\unit[9.81 \pm 0.02]{m/s^2}$': '(9.81±0.02) m/s²',
      r'$\unit[1.6e-19]{C}$': '1.6×10⁻¹⁹ C',
      r'$\unit[10]{N\cdot m}$': '10 N m',
      r'$\unit[1]{N·m}$': '1 N m',
      r'$\unit[1]{m^{2}\cdot s^{-1}}$': '1 m² s⁻¹',
      r'$\unit[1]{kg\cdot m/s^2}$': '1 kg m/s²',
      r'$\unit[1]{J/(mol\cdot K)}$': '1 J/(mol K)',
      r'$\unit[1]{\textohm\squared}$': '1 Ω²',
      r'$\unit[589]{\AA}$': '589 Å',
      r'$\unit[25]{\textcelsius}$': '25 °C',
      r'$\unit[10]{\textohm}$': '10 Ω',
      r'$\unit[5]{\textmu\metre}$': '5 μm',
      r'$\unitfrac{J}{mol\cdot K}$': 'J/(mol K)',
      r'$\unitfrac[8.314]{J}{mol\cdot K}$': '8.314 J/(mol K)',
      r'$\unitfrac{\joule}{\mole\kelvin}$': 'J/(mol K)',
      r'$\unitfrac{\joule}{\mole\cdot\kelvin}$': 'J/(mol K)',
      r'$\unitfrac{eV}{\AA}$': 'eV/Å',
      r'$\unitfrac{1}{s}$': '1/s',
      r'频率 \unit[50]{Hz}，热容 \unitfrac[8.314]{J}{mol\cdot K}':
          '频率 50 Hz，热容 8.314 J/(mol K)',
      r'电阻 \unit[10] {\textohm}，波长 \unit [589]{\AA}': '电阻 10 Ω，波长 589 Å',
    };
    for (final MapEntry(key: input, value: expected) in cases.entries) {
      final out = prepareHandwritingText(input);
      expect(out, expected, reason: input);
      expect(prepareHandwritingText(out), out, reason: 'idempotent: $input');
      expect(findUnconvertedTexSpans(out), isEmpty, reason: 'leftover: $out');
    }

    for (final fallback in [
      r'\unit[round-mode=places]{\volt}',
      r'\unit[round-mode=places]{\celsius}',
      r'\unit[]{Hz}',
      r'\unit[1]{\kilo\AA}',
      r'\unit[1]{m.s^{-2}}',
      r'\unit[5]{\textmu}',
      r'\unitfrac{m}{\per\second}',
      r'\unitfrac{m/s}{K}',
      r'\unitfrac{m}{1}',
      r'\unitfrac[bad]{m}{s}',
    ]) {
      expect(normalizeCourseLatex(fallback), fallback, reason: fallback);
      expect(prepareHandwritingText('\$$fallback\$'), '\$$fallback\$');
    }
  });

  testWidgets('Math.tex 预览无错误渲染新增宏输出', (tester) async {
    const formulas = [
      r'589\,\AA',
      r'T = 25\,\celsius',
      r'T = 98.6\,\fahrenheit',
      r'R = 10\,\ohm',
      r'd = 5\,\micro\mathrm{m}',
      r'\theta = 45\textdegree',
      r'S = 35\,\perthousand',
      r'\Delta_{\mathrm{r}} H_{\mathrm{m}}^\plimsoll',
      r'\nicefrac{\hbar}{2}',
      r'\unitfrac[8.314]{J}{mol\cdot K}',
    ];
    final errors = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              for (final formula in formulas)
                Math.tex(
                  prepareFormulaForPreview(formula),
                  onErrorFallback: (error) {
                    errors.add('$formula: ${error.message}');
                    return const SizedBox.shrink();
                  },
                ),
            ],
          ),
        ),
      ),
    );
    expect(errors, isEmpty);
  });
}
