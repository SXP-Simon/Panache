import 'package:flutter_math_fork/flutter_math.dart' show Math;
import 'package:flutter_math_fork/tex.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  final builtins = builtInTexPackages();

  void expectValidPreview(String formula) {
    final preview = prepareFormulaForPreview(formula, packages: builtins);
    expect(Math.tex(preview).parseError, isNull, reason: 'preview: $preview');
    TexParser(
      preview,
      const TexParserSettings(throwOnError: true, strict: Strict.ignore),
    ).parse();
  }

  group('systeme', () {
    test('sorts linear LHS terms automatically and preserves inequalities', () {
      expect(
        convertLatex(r'$$\systeme{z + 2x - y = 1, y - x + 3z = 2, 2z + x = 3}$$'),
        '⟦ cases: 2x-y+z=1  "" ; -x+y+3z=2  "" ; x+2z=3  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{x_{10} + x_2 + x_1 = 4, 2x_2 - x_1 \le 1, x_{10} \ge 0}$$'),
        '⟦ cases: x₁+x₂+x₁₀=4  "" ; -x₁+2x₂≤1  "" ; x₁₀≥0  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme[zyx]{x + 2y + 3z = 6, 2x - z = 1}$$'),
        '⟦ cases: 3z+2y+x=6  "" ; -z+2x=1  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme[x_1x_2x_3]{x_3 - 2 + x_1 = 0, x_2 + x_3 = 5}$$'),
        '⟦ cases: x₁+x₃-2=0  "" ; x₂+x₃=5  "" ⟧',
      );
    });

    test('supports symbolic coefficients, fractions, radicals, and safe fallbacks', () {
      expect(
        convertLatex(r'$$\systeme{by + ax = c, \frac{1}{2}x - \sqrt{3}y = 0}$$'),
        '⟦ cases: ax+by=c  "" ; ½x-√(3)y=0  "" ⟧',
      );
      // Nonlinear products, powers, and trig functions stay verbatim in LHS order.
      expect(
        convertLatex(r'$$\systeme{y + xy = 1, x^2 + y = 2, \sin x + y = 3}$$'),
        '⟦ cases: y+xy=1  "" ; x²+y=2  "" ; sin x+y=3  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme*{y + x = 1, x^2 - y = 0}$$'),
        '⟦ cases: y+x=1  "" ; x²-y=0  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{\frac{1}{x} + y = 1, \frac{2}{x} - y = 0}$$'),
        '⟦ cases: (1)/(x)+y=1  "" ; (2)/(x)-y=0  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{f(x) + y = 1, y = 2}$$'),
        '⟦ cases: f(x)+y=1  "" ; y=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{2x - 5 + y = 0, y - x = 1}$$'),
        '⟦ cases: 2x+y-5=0  "" ; -x+y=1  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme[xy]{y + c + x = 0}$$'),
        '⟦ cases: x+y+c=0  "" ⟧',
      );
    });

    test('supports @ annotations, sysautonum, syssep, syssubstitute, and sysdelim', () {
      expect(
        convertLatex(r'$$\systeme{x + y = 1 @ (1), 2x - y = 2 @ (2)}$$'),
        '⟦ cases: x+y=1  (1) ; 2x-y=2  (2) ⟧',
      );
      expect(
        convertLatex(r'$$\sysautonum{(*)}\systeme{x + y = 1, x - y = 0, 2x = 1}$$'),
        '⟦ cases: x+y=1  (1) ; x-y=0  (2) ; 2x=1  (3) ⟧',
      );
      expect(
        convertLatex(r'$$\sysautonum{(**)}\systeme{x = 1, y = 2, z = 3}$$'),
        '⟦ cases: x=1  (i) ; y=2  (ii) ; z=3  (iii) ⟧',
      );
      expect(
        convertLatex(r'$$\sysautonum{(***)}\systeme{x = 1, y = 2, z = 3, w = 4}$$'),
        '⟦ cases: x=1  (I) ; y=2  (II) ; z=3  (III) ; w=4  (IV) ⟧',
      );
      expect(
        convertLatex(r'$$\sysautonum{(*)}\systeme{x=1, y=2}\sysautonum{}\systeme{z=3}$$'),
        '⟦ cases: x=1  (1) ; y=2  (2) ⟧⟦ cases: z=3  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssep{\\}\systeme{x + y = 1,2 \\ x - y = 0,4}$$'),
        '⟦ cases: x+y=1,2  "" ; x-y=0,4  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssep{;}\systeme{a + b = 1; a - b = 0}$$'),
        '⟦ cases: a+b=1  "" ; a-b=0  "" ⟧',
      );
      expect(
        convertLatex(
          r'$$\syssubstitute{{x_1}{\cos\theta}{x_2}{\sin\theta}}\systeme{x_2 + x_1 = 1, x_1 - x_2 = 0}$$',
        ),
        '⟦ cases: cos θ+sin θ=1  "" ; cos θ-sin θ=0  "" ⟧',
      );
      // Preserves escaped \, inside equations (cases mode renders \, as two spaces and quotes cell).
      expect(
        convertLatex(r'$$\systeme{x\,+\,y = 1, x - y = 0}$$'),
        '⟦ cases: "x  +  y=1"  "" ; x-y=0  "" ⟧',
      );
    });

    test('supports valid sysdelim pairs and rejects unsupported asymmetric pairs', () {
      expect(
        convertLatex(r'$$\sysdelim..\systeme{x = 1, y = 2}$$'),
        '⟦ matrix: x=1 ; y=2 ⟧',
      );
      expect(
        convertLatex(r'$$\sysdelim()\systeme{x = 1, y = 2}$$'),
        '⟦ pmatrix: x=1 ; y=2 ⟧',
      );
      expect(
        convertLatex(r'$$\sysdelim\lbrack\rbrack\systeme{x = 1, y = 2}$$'),
        '⟦ bmatrix: x=1 ; y=2 ⟧',
      );
      expect(
        convertLatex(r'$$\sysdelim\{\}\systeme{x = 1, y = 2}$$'),
        '⟦ Bmatrix: x=1 ; y=2 ⟧',
      );
      expect(
        convertLatex(r'$$\sysdelim||\systeme{x = 1, y = 2}$$'),
        '⟦ vmatrix: x=1 ; y=2 ⟧',
      );
      expect(
        convertLatex(r'$$\sysdelim\|\|\systeme{x = 1, y = 2}$$'),
        '⟦ Vmatrix: x=1 ; y=2 ⟧',
      );
      expect(
        convertLatex(r'$$\sysdelim\{.\systeme{x = 1, y = 2}$$'),
        '⟦ cases: x=1  "" ; y=2  "" ⟧',
      );
      const bad = r'$$\sysdelim{[}{.}\systeme{x = 1, y = 2}$$';
      expect(convertLatex(bad), bad);
    });
  });

  group('spalign', () {
    test('converts mat, det, augmat, augmatn, vec, sys, and array', () {
      expect(
        convertLatex(r'$$\spalignmat{1 -2 3; 0 4 -1}$$'),
        '⟦ pmatrix: 1  -2  3 ; 0  4  -1 ⟧',
      );
      expect(
        convertLatex(r'$$\spalignmat[r]{1 -2; 3 4}$$'),
        '⟦ pmatrix: 1  -2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spaligndet{1 2; 3 4}$$'),
        '⟦ vmatrix: 1  2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spalignaugmat{1 2 3; 0 1 -1}$$'),
        '⟦ pmatrix: 1  2 | 3 ; 0  1 | -1 ⟧',
      );
      expect(
        convertLatex(r'$$\spalignaugmatn{2}{1 2 1 0; 3 5 0 1}$$'),
        '⟦ pmatrix: 1  2 | 1  0 ; 3  5 | 0  1 ⟧',
      );
      expect(
        convertLatex(r'$$\spalignaugmatn{0}{1 2; 3 4}$$'),
        '⟦ pmatrix: 1  2 | ; 3  4 | ⟧',
      );
      expect(
        convertLatex(r'$$\spalignaugmatn{2}{1 2; 3 4}$$'),
        '⟦ pmatrix: | 1  2 ; | 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spalignvec{1 -2 3}^T$$'),
        '(⟦ pmatrix: 1 ; -2 ; 3 ⟧)^(T)',
      );
      expect(
        convertLatex(r'$$\spalignsys{2x + y = 1; x - y = 2}$$'),
        '⟦ cases: 2x+y=1  "" ; x-y=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\spalignarray[t]{cc|c}{1 2 3; 4 5 6}$$'),
        '⟦ 1  2 | 3 ; 4  5 | 6 ⟧',
      );
    });

    test('handles braced cells, empty cells, command brackets, escapes, comments, and ragged rows', () {
      expect(
        convertLatex(r'$$\spalignmat{{a + b} {}; \sqrt[n + 1]{x} c\;d}$$'),
        '⟦ pmatrix: a+b  "" ; ⁿ⁺¹√(x)  c d ⟧',
      );
      expect(
        convertLatex(r'$$\spalignmat{1 2 % first row' '\n' r'; 3}$$'),
        '⟦ pmatrix: 1  2 ; 3  "" ⟧',
      );
      expect(
        convertLatex(r'$$\spalignmat{a\ b c; d}$$'),
        '⟦ pmatrix: a b  c ; d  "" ⟧',
      );
    });

    test('respects spaligndelims and rejects invalid augmatn/colspec/1-row undelimited', () {
      expect(
        convertLatex(r'$$\spaligndelims{[}{]}\spalignaugmat{1 2 3; 4 5 6}$$'),
        '⟦ bmatrix: 1  2 | 3 ; 4  5 | 6 ⟧',
      );
      expect(
        convertLatex(r'$$\spaligndelims\lbrack\rbrack\spalignmat{1 2; 3 4}$$'),
        '⟦ bmatrix: 1  2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spaligndelims\{\}\spalignmat{1 2; 3 4}$$'),
        '⟦ Bmatrix: 1  2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spaligndelims||\spalignmat{1 2; 3 4}$$'),
        '⟦ vmatrix: 1  2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spaligndelims\Vert\Vert\spalignmat{1 2; 3 4}$$'),
        '⟦ Vmatrix: 1  2 ; 3  4 ⟧',
      );
      expect(
        convertLatex(r'$$\spaligndelims..\spalignaugmat{1 2; 3 4}$$'),
        '⟦ 1 | 2 ; 3 | 4 ⟧',
      );
      for (final invalid in [
        r'$$\spalignaugmatn{3}{1 2; 3 4}$$',
        r'$$\spalignaugmatn{-1}{1 2; 3 4}$$',
        r'$$\spalignaugmat{1; 2}$$',
        r'$$\spaligndelims..\spalignaugmat{1 2}$$',
        r'$$\spalignarray{cc||c}{1 2 3; 4 5 6}$$',
        r'$$\spalignarray{cc}{1 2 3; 4 5 6}$$',
        r'$$\spalignarray[x]{cc}{1 2; 3 4}$$',
        r'$$\spalignarray{c|c}{1 2}$$',
      ]) {
        expect(convertLatex(invalid), invalid, reason: invalid);
      }
      expect(
        convertLatex(r'$$\left(\spalignarray{c|c}{1 2}\right)$$'),
        '⟦ pmatrix: 1 | 2 ⟧',
      );
      expect(
        convertLatex(r'a \spaligndelims{[}{]} \sysdelim.. b \spalignmat{1 2; 3 4}'),
        'a b ⟦ bmatrix: 1  2 ; 3  4 ⟧',
      );
    });
  });

  group('state propagation, rollback, bare text, protection, and budgets', () {
    test('propagates declarations across formulas and consumes standalone declaration lines', () {
      const doc = '\\spaligndelims{[}{]}\n求增广矩阵 \\spalignaugmat{1 2 3; 0 1 -1} 和解向量 \$\\spalignvec{5 -1}\$。';
      expect(
        convertLatex(doc),
        '求增广矩阵 ⟦ bmatrix: 1  2 | 3 ; 0  1 | -1 ⟧ 和解向量 ⟦ bmatrix: 5 ; -1 ⟧。',
      );
      expect(convertLatex(r'$\spaligndelims{[}{]}$'), '');
      expect(
        convertLatex(
          '\\spaligndelims{[}{]}\n\$\\spaligndelims{|}{\\Vert}\\unknowncmd\$\n\$\\spalignmat{1 2; 3 4}\$',
        ),
        '\$\\spaligndelims{|}{\\Vert}\\unknowncmd\$\n⟦ bmatrix: 1  2 ; 3  4 ⟧',
      );
      // Roll back valid state mutation when later parsing in the same formula fails.
      expect(
        convertLatex(
          r'$$\spaligndelims{[}{]} \unknowncmd$$ $$\spalignmat{1 2; 3 4}$$',
        ),
        r'$$\spaligndelims{[}{]} \unknowncmd$$ ⟦ pmatrix: 1  2 ; 3  4 ⟧',
      );
    });

    test('supports bare multi-line systeme and spalignmat and protects literals', () {
      const bareMulti = '求解：\n\\systeme{\n  z + x = 2,\n  y - x = 1\n}\n以及\n\\spalignmat{\n  1 0;\n  0 1\n}';
      expect(
        convertLatex(bareMulti),
        '求解：\n⟦ cases: x+z=2  "" ; -x+y=1  "" ⟧\n以及\n⟦ pmatrix: 1  0 ; 0  1 ⟧',
      );
      expect(
        convertLatex(r'$\text{\systeme{x=1}}$'),
        r'$\text{\systeme{x=1}}$',
      );
      expect(
        convertLatex(r'说明 \text{\systeme{x=1}} 完成'),
        r'说明 \text{\systeme{x=1}} 完成',
      );
      expect(
        convertLatex(r'示例 `\spalignmat{1 2; 3 4}` 与 \verb|\systeme{x=1}| 以及 https://example.com/\systeme'),
        r'示例 `\spalignmat{1 2; 3 4}` 与 \verb|\systeme{x=1}| 以及 https://example.com/\systeme',
      );
    });

    test('enforces 32 row and column limits', () {
      final rows33 = List.generate(33, (i) => 'x_$i = $i').join(', ');
      final sys33 = '\$\$\\systeme{$rows33}\$\$';
      expect(convertLatex(sys33), sys33);

      final mat33Rows = List.generate(33, (i) => '$i').join('; ');
      final m33 = '\$\$\\spalignmat{$mat33Rows}\$\$';
      expect(convertLatex(m33), m33);

      final mat33Cols = List.generate(33, (i) => '$i').join(' ');
      final c33 = '\$\$\\spalignmat{$mat33Cols}\$\$';
      expect(convertLatex(c33), c33);
    });

    test('produces valid Math.tex previews and interoperates with built-in TexPackages', () {
      for (final f in [
        r'\systeme{z + 2x - y = 1, y - x = 0}',
        r'\sysautonum{(*)}\systeme{x + y = 1, x - y = 0}',
        r'\spaligndelims{[}{]}\spalignaugmat{1 2 3; 0 1 -1}',
        r'\spalignaugmatn{2}{1 2 1 0; 3 5 0 1}',
        r'\spaligndet{1 2; 3 4}',
        r'\spalignvec{1 -2 3}',
        r'\spalignsys{2x + y = 1; x - y = 2}',
        r'\spalignarray{cc|c}{1 2 3; 4 5 6}',
      ]) {
        expectValidPreview(f);
      }
      expect(
        prepareHandwritingText(r'$$\spalignmat{\R 0; 0 \C}$$', packages: builtins),
        '⟦ pmatrix: ℝ  0 ; 0  ℂ ⟧',
      );
    });
  });

  group('review regressions', () {
    test('splits backslash syssep tokens safely without splitting control-word prefixes', () {
      expect(
        convertLatex(r'$$\syssep{\;}\systeme{x = 1 \; y = 2}$$'),
        '⟦ cases: x=1  "" ; y=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssep{\,}\systeme{x = 1 \, y = 2}$$'),
        '⟦ cases: x=1  "" ; y=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssep{a}\systeme{x + \alpha = 1 a y = 2}$$'),
        '⟦ cases: x+α=1  "" ; y=2  "" ⟧',
      );
    });

    test('applies syssubstitute simultaneously, protects literals/control words, and blocks blowup', () {
      expect(
        convertLatex(r'$$\syssubstitute{{x}{y}{y}{x}}\systeme{x + y = 1}$$'),
        '⟦ cases: y+x=1  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssubstitute{{x}{a}{x_1}{b}}\systeme{x + x_1 = 1}$$'),
        '⟦ cases: a+b=1  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssubstitute{{x}{u}}\systeme{x + \exp(1) = 0}$$'),
        '⟦ cases: u+exp(1)=0  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssubstitute{{a}{b}}\systeme{a + \text{ab} = 1}$$'),
        '⟦ cases: b+ab=1  "" ⟧',
      );
      expect(
        convertLatex(r'$$\syssubstitute{{x_1}{\cos\theta}{x_2}{\sin\theta}}\systeme{2x_1y = 1}$$'),
        '⟦ cases: 2cos θy=1  "" ⟧',
      );
      final blowup = '\$\$\\syssubstitute{${'{x}{xx}' * 30}}\\systeme{x=1}\$\$';
      expect(convertLatex(blowup), '⟦ cases: xx=1  "" ⟧');
      // Avoid matching bare x inside x_1 when only x is substituted.
      expect(
        convertLatex(r'$$\syssubstitute{{x}{a}}\systeme{x + x_1 = 1}$$'),
        '⟦ cases: a+x₁=1  "" ⟧',
      );
    });

    test('keeps function calls with powers, subscripts, thin spaces, and operatorname verbatim', () {
      expect(
        convertLatex(r'$$\systeme{y + \sin^2 x = 1, x = 2}$$'),
        '⟦ cases: y+sin² x=1  "" ; x=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{y + \log_2 x = 1, x = 2}$$'),
        '⟦ cases: y+log₂ x=1  "" ; x=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{y + \operatorname{sgn} x = 1, x = 2}$$'),
        '⟦ cases: y+sgn x=1  "" ; x=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\systeme{y + \sin\, x = 1, x = 2}$$'),
        '⟦ cases: "y+sin  x=1"  "" ; x=2  "" ⟧',
      );
      // Symbolic squared coefficients still reorder linear terms.
      expect(
        convertLatex(r'$$\systeme{y + a^2 x = 1, y - x = 0}$$'),
        '⟦ cases: a²x+y=1  "" ; -x+y=0  "" ⟧',
      );
    });

    test('protects verb inside arguments, ignores commented declarations, and handles TeX comment newlines', () {
      expect(
        convertLatex(r'$$\systeme{x = 1 @ \verb|,|, y = 2}$$'),
        '⟦ cases: x=1  , ; y=2  "" ⟧',
      );
      expect(
        convertLatex(r'$$\spalignmat{a%comment' '\n' r'b c; d}$$'),
        '⟦ pmatrix: ab  c ; d  "" ⟧',
      );
      expect(
        convertLatex('%%\n' r'$$% \spaligndelims{[}{]}' '\n' r'\spalignmat{1 2; 3 4}$$'),
        '%%\n⟦ pmatrix: 1  2 ; 3  4 ⟧',
      );
    });

    test('isolates bare-text nested declarations, invalid sysdelim, outer left/right, and unclosed text', () {
      expect(
        convertLatex(
          r'\spalignmat{\spaligndelims{[}{]} 1; 2 3} \spalignmat{4 5; 6 7}',
        ),
        r'\spalignmat{\spaligndelims{[}{]} 1; 2 3} ⟦ pmatrix: 4  5 ; 6  7 ⟧',
      );
      expect(
        convertLatex(r'\sysdelim{[}{.}\systeme{x = 1, y = 2}'),
        r'\sysdelim{[}{.}\systeme{x = 1, y = 2}',
      );
      expect(
        convertLatex(r'\left(\spalignmat{1 2; 3 4}\right)'),
        r'\left(\spalignmat{1 2; 3 4}\right)',
      );
      expect(
        convertLatex(r'说明 \text{\systeme{x=1} 未闭合'),
        r'说明 \text{\systeme{x=1} 未闭合',
      );
      // CRLF and multi-declaration standalone line.
      expect(
        convertLatex(
          '\\spaligndelims{[}{]} \\sysdelim()\r\n\\spalignmat{1 2; 3 4}\n\\systeme{x = 1, y = 2}',
        ),
        '⟦ bmatrix: 1  2 ; 3  4 ⟧\n⟦ pmatrix: x=1 ; y=2 ⟧',
      );
      // 32x32 positive boundary succeeds.
      final row32 = List.generate(32, (i) => '$i').join(' ');
      final mat32 = List.filled(32, row32).join('; ');
      final out32 = convertLatex('\$\$\\spalignmat{$mat32}\$\$');
      expect(out32, startsWith('⟦ pmatrix: '));
      expect(out32, endsWith(' ⟧'));
    });

    test('handles empty declaration with non-empty packages and O(N) whitespace inputs', () {
      final report = convertLatexDetailed(
        r'$\spaligndelims{[}{]}$',
        packages: builtins,
      );
      expect(report.output, '');
      expect(report.formulasConverted, 1);
      expect(report.formulasFallback, 0);

      final longWs = '${'\\sysautonum{a} ' * 1000}x';
      expect(convertLatex(longWs), ' x');
    });
  });
}
