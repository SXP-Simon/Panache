import 'package:flutter/widgets.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  const upperExpected = '𝔄𝔅ℭ𝔇𝔈𝔉𝔊ℌℑ𝔍𝔎𝔏𝔐𝔑𝔒𝔓𝔔ℜ𝔖𝔗𝔘𝔙𝔚𝔛𝔜ℨ';
  const lowerExpected = '𝔞𝔟𝔠𝔡𝔢𝔣𝔤𝔥𝔦𝔧𝔨𝔩𝔪𝔫𝔬𝔭𝔮𝔯𝔰𝔱𝔲𝔳𝔴𝔵𝔶𝔷';

  test('全部 52 个大小写哥特体字母精确映射且不混入空洞码位', () {
    expect(
      convertLatex(r'$\mathfrak{ABCDEFGHIJKLMNOPQRSTUVWXYZ}$'),
      upperExpected,
    );
    expect(
      convertLatex(r'$\mathfrak{abcdefghijklmnopqrstuvwxyz}$'),
      lowerExpected,
    );
    expect(frakturLetters('ABCDEFGHIJKLMNOPQRSTUVWXYZ'), upperExpected);
    expect(frakturLetters('abcdefghijklmnopqrstuvwxyz'), lowerExpected);
    expect(frakturLetters(upperExpected + lowerExpected), upperExpected + lowerExpected);
    for (final hole in [0x1d506, 0x1d50b, 0x1d50c, 0x1d515]) {
      expect(isFrakturRune(hole), isFalse);
    }
    for (final bmp in [0x212d, 0x210c, 0x2111, 0x211c, 0x2128]) {
      expect(isFrakturRune(bmp), isTrue);
    }
  });

  test('李代数、理想分解、集合基数与多字母哥特体下标', () {
    final cases = {
      r'$\mathfrak{sl}_2(\mathbb{C})$': '𝔰𝔩₂(ℂ)',
      r'$\mathfrak{gl}_n(\mathbb{R})$': '𝔤𝔩ₙ(ℝ)',
      r'$\mathfrak{su}(2)\cong\mathfrak{so}(3)$': '𝔰𝔲(2)≅𝔰𝔬(3)',
      r'$\mathfrak{Aut}_k(A)$': '𝔄𝔲𝔱ₖ(A)',
      r'$(\mathfrak{g}\oplus\mathfrak{h})^*$': '(𝔤⊕𝔥)^(*)',
      r'$R/\mathfrak{m},\ A_{\mathfrak{p}},\ \mathfrak{p}_1^{e_1}$':
          'R/𝔪, A_(𝔭), 𝔭₁^(e₁)',
      r'$\mathfrak{c}=2^{\aleph_0},\ \mathfrak{S}_n$': '𝔠=2^(ℵ₀), 𝔖ₙ',
      r'$\frak{F}\subseteq\frak g$': '𝔉⊆𝔤',
      r'$\textfrak{g},\ \textfrak g,\ \textfrak{Aut}_k(A)$':
          '𝔤, 𝔤, 𝔄𝔲𝔱ₖ(A)',
      r'$\textfrak{\textfrak{g}}$': '𝔤',
      r'裸公式：\frak{p}、\textfrak{m}、\textfrak g': '裸公式：𝔭、𝔪、𝔤',
      r'$\begin{pmatrix}\mathfrak{p}&\mathfrak{q}\\\mathfrak{m}&\mathfrak{a}\end{pmatrix}$':
          '⟦ pmatrix: 𝔭  𝔮 ; 𝔪  𝔞 ⟧',
      r'$\begin{cases}\mathfrak{g}&x>0\\\mathfrak{h}&x\le 0\end{cases}$':
          '⟦ cases: 𝔤  x>0 ; 𝔥  x≤0 ⟧',
      r'$\mathfrak{a b}$': '𝔞𝔟',
    };
    cases.forEach((input, expected) {
      expect(convertLatex(input), expected, reason: input);
    });
  });

  test('行内 Unicode 哥特体字母可保留并通过两遍整理幂等', () {
    const sample = r'设 $ℭ, ℌ, ℨ, 𝔤 \in \mathfrak{g}$，且 $A_{\mathfrak{p}}$ 与 $\textfrak{sl}_2(\mathbb{C})$。';
    final pass1 = prepareHandwritingText(sample);
    expect(pass1, '设 ℭ,ℌ,ℨ,𝔤∈𝔤，且 A_(𝔭) 与 𝔰𝔩₂(ℂ)。');
    final pass2 = prepareHandwritingText(pass1);
    expect(pass2, pass1);
  });

  test('不支持内容、未转义百分号与 verb 字面量安全回退', () {
    var deep = 'g';
    for (var i = 0; i < 18; i++) {
      deep = '\\textfrak{$deep}';
    }
    for (final bad in [
      r'$\mathfrak{123}$',
      r'$\mathfrak{a+b}$',
      r'$\mathfrak{a\;b}$',
      r'$\mathfrak{a\ b}$',
      r'$\mathfrak{}$',
      r'$\textfrak{a%b}$',
      '\$\\textfrak{a\nb}\$',
      r'$\textfrak{123}$',
      '\$$deep\$',
    ]) {
      expect(convertLatex(bad), bad, reason: bad);
    }
    expect(normalizeCourseLatex(r'\verb|\textfrak{g}|'), r'\verb|\textfrak{g}|');
    expect(normalizeCourseLatex(r'\verb*|\textfrak{g}|'), r'\verb*|\textfrak{g}|');
    expect(normalizeCourseLatex(r'\text{\textfrak{g}}'), r'\text{\textfrak{g}}');
    expect(
      normalizeCourseLatex(r'\text{a \verb|}| \textfrak{g}}'),
      r'\text{a \verb|}| \textfrak{g}}',
    );
    expect(normalizeCourseLatex(r'\textfrak{a%b}'), r'\textfrak{a%b}');
  });

  testWidgets('公式预览可解析哥特体与归一化后的 textfrak', (tester) async {
    const style = TextStyle(
      inherit: false,
      fontSize: 16,
      color: Color(0xFF000000),
    );
    for (final formula in [
      r'\mathfrak{sl}_2(\mathbb{C})',
      r'\frak{g}\oplus\mathfrak{h}',
      r'\textfrak{p}_1^{e_1}',
    ]) {
      Object? failure;
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: Math.tex(
            prepareFormulaForPreview(formula),
            textStyle: style,
            onErrorFallback: (error) {
              failure = error;
              return Text(error.message, textDirection: TextDirection.ltr);
            },
          ),
        ),
      );
      expect(failure, isNull, reason: formula);
      expect(tester.takeException(), isNull, reason: formula);
    }
  });
}
