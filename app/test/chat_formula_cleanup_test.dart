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
}
