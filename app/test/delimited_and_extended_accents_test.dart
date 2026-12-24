import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';

void main() {
  group('delimited bases keep outer brackets inside accents', () {
    test('overline and underline preserve outer parentheses and span brackets', () {
      const cases = {
        r'$\overline{(a,b)}$': '((a,b))\u0304',
        r'$\overline{[a,b]}$': '([a,b])\u0304',
        r'$\overline{\{x : f(x) \neq 0\}}$': '({x:f(x)≠0})\u0304',
        r'$\overline{\langle u, v \rangle}$': '(⟨u,v⟩)\u0304',
        r'$\underline{(x+1)}$': '((x+1))\u0332',
        r'$\underline{[a,b]}$': '([a,b])\u0332',
        r'$\overline{x}$': 'x\u0304',
      };
      cases.forEach((input, expected) {
        expect(convertLatex(input), expected, reason: input);
      });
    });
  });

  group('extended accents, multidot derivatives, and Angstrom symbols', () {
    test('mathring, text ring, widecheck, and directional arrow accents', () {
      const cases = {
        r'$\mathring{E}$': 'E\u030a',
        r'$\mathring{AB}$': '(AB)\u030a',
        r'$\r{A}$': 'A\u030a',
        r'$\r a$': 'a\u030a',
        r'$\widecheck{f}$': 'f\u030c',
        r'$\overleftarrow{AB}$': '(AB)\u20d6',
        r'$\overleftrightarrow{CD}$': '(CD)\u20e1',
      };
      cases.forEach((input, expected) {
        expect(convertLatex(input), expected, reason: input);
      });
    });

    test('dddot and ddddot support braced, bare-token, and chained arguments', () {
      const cases = {
        r'$\dddot{x}$': 'x\u20db',
        r'$\dddot x$': 'x\u20db',
        r'$\dddot\theta$': 'θ\u20db',
        r'$\dddot{\hat{x}}$': '(x\u0302)\u20db',
        r'$\dddot\vec{r}$': '(r\u20d7)\u20db',
        r'$\ddddot{w}$': 'w\u20dc',
        r'$\ddddot w$': 'w\u20dc',
        r'$\dddot{}$': '',
      };
      cases.forEach((input, expected) {
        expect(convertLatex(input), expected, reason: input);
      });
    });

    test('Angstrom works in math and text mode without corrupting escapes or verb', () {
      expect(convertLatex(r'$5890\,\text{\AA}$'), '5890 A\u030a');
      expect(convertLatex(r'$10\,\AA$'), '10 A\u030a');
      expect(convertLatex(r'$\aa$'), 'a\u030a');
      expect(convertLatex(r'$\text{\aa}$'), 'a\u030a');
      expect(convertLatex(r'$x^\AA$'), 'x^(A\u030a)');
      expect(normalizeCourseLatex(r'\text{\\AA}'), r'\text{\\AA}');
      expect(normalizeCourseLatex(r'\verb|\dddot{x} \AA|'), r'\verb|\dddot{x} \AA|');
      expect(normalizeCourseLatex(r'\text{\verb|\AA| \AA}'), r'\text{\verb|\AA| {\r{A}}}');
      expect(normalizeCourseLatex(r'\text{\textbf{\AA}}'), r'\text{\textbf{{\r{A}}}}');
      expect(normalizeCourseLatex(r'\textsf{\AA}'), r'\textsf{{\r{A}}}');
      expect(normalizeCourseLatex(r'\verb*|\AA|'), r'\verb*|\AA|');
      expect(normalizeCourseLatex(r'\verb|\AA \dddot{x}'), r'\verb|\AA \dddot{x}');
      expect(normalizeCourseLatex(r'\dddot{'), r'\dddot{');
      expect(normalizeCourseLatex(r'\dddot 𝔸'), r'\dot{\ddot{𝔸}}');
    });

    test('bare text commands outside dollar delimiters are converted', () {
      expect(convertLatex(r'内部 \mathring{E}'), '内部 E\u030a');
      expect(convertLatex(r'三阶 \dddot{x} + \ddddot{w}'), '三阶 x\u20db + w\u20dc');
      expect(convertLatex(r'线段 \overleftarrow{AB} 与 \overleftrightarrow{CD}'), '线段 (AB)\u20d6 与 (CD)\u20e1');
      expect(convertLatex(r'记 \r{A} 与 \widecheck{f}'), '记 A\u030a 与 f\u030c');
    });

    test('preview normalization parses cleanly with flutter_math_fork', () {
      const formulas = [
        r'\dddot{x}',
        r'\dddot{\hat{x}}',
        r'EI\ddddot{w}(x)',
        r'5890\,\text{\AA}',
        r'10\,\AA',
        r'\r{A}',
        r'\ce{A ->[\dddot{x}] B}',
      ];
      for (final formula in formulas) {
        final preview = prepareFormulaForPreview(
          formula,
          packages: builtInTexPackages(),
        );
        expect(
          () => TexParser(
            preview,
            const TexParserSettings(displayMode: true, throwOnError: true),
          ).parse(),
          returnsNormally,
          reason: '$formula -> $preview',
        );
      }
    });
  });
}
