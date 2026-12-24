import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';

void main() {
  const first = 'S=∑_(n=1)^(∞)(2n-1)/(2ⁿ)';
  const second = '=2∑_(n=1)^(∞)(n)/(2ⁿ)-∑_(n=1)^(∞)(1)/(2ⁿ)';
  const tex =
      r'S=\sum_{n=1}^{\infty}\frac{2n-1}{2^n}'
      r'=2\sum_{n=1}^{\infty}\frac{n}{2^n}-\sum_{n=1}^{\infty}\frac{1}{2^n}';
  String prepare(String source) =>
      prepareHandwritingText(source, packages: builtInTexPackages());

  test('聊天粘贴的求和保留三个上下限和分式', () {
    const sum = '∑ₙ₌₁^(∞)';
    const expected = 'S=$sum(2n-1)/(2ⁿ)=2$sum(n)/(2ⁿ)-$sum(1)/(2ⁿ)';
    expect(prepare(r'\[' + tex + r'\]'), expected);
    for (final slash in [r'\', r'\\', r'\\\\']) {
      for (final separator in [' ', '\n', '\r\n']) {
        for (final underscore in ['_', r'\_']) {
          final body = '$first$separator$second'.replaceAll('_', underscore);
          final source = '第一步\n$slash[$separator$body$separator$slash]';
          expect(prepare(source), '第一步\n$expected', reason: source);
        }
      }
    }
    expect(prepare('$first\n$second').replaceAll('\n', ''), expected);
    expect(prepare(expected), expected);
  });

  test('同行粘贴保留公式，未知命令完整回退', () {
    expect(prepare(r'\\[ S=1 \\\\]'), r'\\[ S=1 \\\\]');
    expect(prepare(r'标题 \\[ S=1 \\]'), '标题 S=1');
    expect(prepare(r'\\[x^2\\] 和 \\[\frac12\\]'), 'x² 和 ½');
    expect(prepare(r'\\[\unknown{x}\\]'), r'\\[\unknown{x}\\]');
  });

  test('聊天粘贴的多行推导还原极限、求和与代入下标', () {
    const source = r'''**（1）**

\\[ \begin{aligned} &\lim\_{n\to\infty}\frac{n^2(n+1)^2}{4n^4}\\\ &=\frac14 \end{aligned} \\]

**（3）**

\\[ \begin{aligned} &\lim\_{n\to\infty}\frac1n \sum\_{k=1}^{n}\frac1{1+\left(\frac kn\right)^2}\\\ &=\int_0^1\frac1{1+x^2}\\,dx\\\ &=\left.\arctan x\right|\_0^1\\\ &=\frac{\pi}{4} \end{aligned} \\]''';
    const standard = r'''**（1）**

\[ \begin{aligned} &\lim_{n\to\infty}\frac{n^2(n+1)^2}{4n^4}\\ &=\frac14 \end{aligned} \]

**（3）**

\[ \begin{aligned} &\lim_{n\to\infty}\frac1n \sum_{k=1}^{n}\frac1{1+\left(\frac kn\right)^2}\\ &=\int_0^1\frac1{1+x^2}\,dx\\ &=\left.\arctan x\right|_0^1\\ &=\frac{\pi}{4} \end{aligned} \]''';
    final singleDelimiters = source
        .replaceAll(r'\\[', r'\[')
        .replaceAll(r'\\]', r'\]');
    final expected = prepare(standard);
    expect(expected, contains('lim_(n→∞)'));
    for (final pasted in [source, singleDelimiters]) {
      expect(prepare(pasted), expected, reason: pasted);
    }
  });

  test('聊天原文的两道极限题完整转换，与标准 TeX 逐行一致', () {
    final source = File('test/fixtures/pasted_limits.md').readAsStringSync();
    final standard = File('test/fixtures/pasted_limits_standard.md')
        .readAsStringSync();
    final report = prepareHandwritingTextDetailed(
      source,
      packages: builtInTexPackages(),
    );
    expect(report.formulasConverted, 2);
    expect(report.formulasFallback, 0);
    expect(report.output, prepare(standard));
    expect('lim_(n→∞)'.allMatches(report.output), hasLength(6));
    expect(report.output, contains('∑ₖ₌₁ⁿ'));
    expect(report.output, contains('∫₀¹'));
    expect(report.output, contains('⟦ eval: arctan x ; lower=0 ; upper=1 ⟧'));
  });

  test('聊天下标修复保留 TeX 字面下划线', () {
    expect(prepare(r'\\[\text{a\_b}+x\_y\\]'), 'a_b+x_y');
    expect(prepare(r'\[\lim\_{x}\]'), 'lim _x');
    expect(prepare(r'\\[\\lim\\_{x}\\]'), 'lim _x');
    expect(
      prepare(r'\[\begin{aligned}\text{a\_b}&=x\_y\end{aligned}\]'),
      'a_b=x_y',
    );
    expect(
      prepare(r'\[\begin{aligned}\lim\_{x}&=1\\ y&=2\end{aligned}\]'),
      'lim _x=1\n'
      'y=2',
    );
    expect(
      prepare(r'\[\begin{aligned}\lim\_{x}&=1\\,y&=2\end{aligned}\]'),
      'lim _x=1\n'
      ',y=2',
    );
  });

  test('旧输入继续支持代码、路径、Markdown、TeX 字面量和换行间距', () {
    expect(
      prepare(r'代码：`\\[ ∑_(n=1)^(∞) \\]`'),
      '代码：${encodePreparedCode(r'\\[ ∑_(n=1)^(∞) \\]')}',
    );
    expect(prepare(r'\\server\share 和 _强调_'), r'\\server\share 和 强调');
    expect(
      prepare(
        r'正文 \\[2pt]'
        '\n下一行',
      ),
      '正文 \n下一行',
    );
    expect(prepare(r'\[x\_y\]'), 'x_y');
    expect(
      prepare(r'\\[\begin{aligned}x&=1\\[2pt]y&=2\end{aligned}\\]'),
      prepare(r'\[\begin{aligned}x&=1\\y&=2\end{aligned}\]'),
    );
    expect(prepare(r'\\[x+[y]\\]'), 'x+[y]');
    expect(prepare(r'\\[x\in[0,1)\\]'), 'x∈[0,1)');
    expect(prepare(r'\text{∑_(a)^(b)}'), r'\text{∑_(a)^(b)}');
    expect(
      prepare(r'\[\begin{aligned}x&=1\\[2pt]y&=2\end{aligned}\]'),
      prepare(r'\[\begin{aligned}x&=1\\y&=2\end{aligned}\]'),
    );
  });

  test(
    'complete pasted derivation keeps its prose and converts every formula',
    () {
      final output = prepare(
        File('test/fixtures/pasted_integration.md').readAsStringSync(),
      );
      final standard = File('test/fixtures/pasted_integration_standard.md');
      expect(output, prepare(standard.readAsStringSync()));
      expect(output, contains('一、降低 m 的递推公式'));
      expect(output, contains('我们利用分部积分法'));
      expect(output, contains('一个降低 m，一个降低 n'));
      expect('⟦ cases:'.allMatches(output), hasLength(2));
      expect(output, contains('∫'));
      expect(output, isNot(contains(r'\')));
      expect(output, isNot(contains('**')));
    },
  );

  test('copied delimiters preserve literals and unsupported commands', () {
    expect(prepare(r'\\(\unknown{x}\\)'), r'\\(\unknown{x}\\)');
    expect(prepare(r'\\server\share 和 `\\(m\\)` 和 \\(n\\)'),
      '${r'\\server\share'} 和 ${encodePreparedCode(r'\\(m\\)')} 和 n');
  });

  for (final width in [2, 4]) {
    final slash = r'\' * width;
    String copied(String body) =>
        '$slash[${body.replaceAll(r'\', slash)}$slash]';

    test('整段转义 $width 倍的控制词与标准 TeX 等价', () {
      for (final body in [
        r'\int \cos x\,dx',
        r'\frac{1}{\sqrt{x}}',
        r'\begin{bmatrix}a&b\\\frac12&d\end{bmatrix}',
        r'\begin{array}{cc}1&2\\[2pt]3&4\end{array}',
      ]) {
        final normal = prepare(r'\[' + body + r'\]');
        expect(normal, isNot(contains(r'\')), reason: body);
        expect(prepare(copied(body)), normal, reason: body);
      }
      expect(prepare(copied(r'\frac12')), '½');
      expect(prepare('$slash(${slash}frac12$slash)'), '½');
    });

    test('矩阵中只转义行分隔符时仍保留行列，宽度 $width', () {
      final row = slash * 2;
      for (final env in [
        'matrix', 'pmatrix', 'bmatrix', 'Bmatrix', 'vmatrix', 'Vmatrix',
      ]) {
        final matrix = '\\begin{$env}1&2${row}3&4\\end{$env}';
        expect(prepare('$slash[$matrix$slash]'), '⟦ $env: 1  2 ; 3  4 ⟧');
      }
      final array = r'\begin{array}{cc}1&2' + row + r'[2pt]3&4\end{array}';
      expect(prepare('$slash[$array$slash]'), '⟦ matrix: 1  2 ; 3  4 ⟧');

      // A standard row break can be immediately followed by a letter.
      const unchanged = r'\begin{matrix}a&b\\c&d\end{matrix}';
      expect(prepare('$slash[$unchanged$slash]'), '⟦ matrix: a  b ; c  d ⟧');
    });

    test('不支持的命令保留整段原文，代码和相邻可识别公式互不干扰，宽度 $width', () {
      final unsupported = copied(r'\frac{1}{\unknown{x}}');
      final valid = copied(r'\frac12');
      expect(prepare('$unsupported 和 $valid'), '$unsupported 和 ½');
      expect(prepare('`$valid`'), encodePreparedCode(valid));
    });
  }

  test('copied integration by parts matches normalized TeX', () {
    const integral = r'I(m,n)=\int \cos^m x\sin^n x\,dx';
    const cases =
        r'\begin{cases} u=\cos^{m-1}x\\ dv=\sin^n x\cos x\,dx \end{cases}';
    const aligned = r'\begin{aligned}d(uv)-v\,du\\={}&u\,dv\end{aligned}';
    for (final slash in [r'\\', r'\\\\']) {
      final rows = slash * 2;
      for (final (open, close, canonical, copied) in [
        ('[', ']', integral, integral.replaceAll(r'\,', '$slash,')),
        (
          '[',
          ']',
          cases,
          cases.replaceAll(r'\\ ', '$rows ').replaceAll(r'\,', '$slash,'),
        ),
        (
          '(',
          ')',
          aligned,
          aligned.replaceAll(r'\\=', '$rows=').replaceAll(r'\,', '$slash,'),
        ),
        ('(', ')', 'm', 'm'),
      ]) {
        final normal = prepare('\\$open$canonical\\$close');
        expect(normal, isNot(contains(r'\begin')));
        expect(normal, isNot(contains(r'\int')));
        expect(
          prepare('$slash$open$copied$slash$close'),
          normal,
          reason: copied,
        );
      }
    }
  });
}
