import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  String prepare(String source) =>
      prepareHandwritingText(source, packages: builtInTexPackages());

  for (final width in [2, 4]) {
    final slash = r'\' * width;
    String copied(String body) =>
        '$slash(${body.replaceAll(r'\', slash)}$slash)';

    test('整段转义 $width 倍的控制符号公式与标准 TeX 等价', () {
      for (final body in [
        r'a\_1 + b\_2 = c\_3',
        r'A = \{1, 2, 3\}',
        r'\|v\| = 1',
        r'50\%',
        r'x\;y',
        r'x\:y',
        r'x\!y',
        r'a\ b',
        r'A \& B',
        r'\#S = n',
      ]) {
        final expected = prepare('\\($body\\)');
        expect(expected, isNot(contains(r'\(')), reason: body);
        expect(prepare(copied(body)), expected, reason: body);
      }
      final display = '$slash[${r'A = \{1, 2, 3\}'.replaceAll(r'\', slash)}$slash]';
      expect(prepare(display), 'A={1,2,3}');
    });

    test('局部转义控制符号与矩阵换行安全边界，宽度 $width', () {
      expect(
        prepare('$slash(\\int_0^1 x$slash;dx + $slash{1$slash}$slash)'),
        prepare(r'\(\int_0^1 x\;dx + \{1\}\)'),
      );
      expect(
        prepare('$slash[\\begin{matrix}a&b\\\\|c|&d\\end{matrix}$slash]'),
        '⟦ matrix: a  b ; "|c|"  d ⟧',
      );
      expect(
        prepare('$slash[\\begin{aligned}a&=1\\\\&=2\\end{aligned}$slash]'),
        'a=1\n=2',
      );
      expect(
        prepare(
          '$slash[\\begin{alignat}{2}a&=1\\\\&=2\\end{alignat}$slash]',
        ),
        'a=1\n=2',
      );
      expect(
        prepare('$slash[\\begin{alignedat}{2}a&=1\\\\&=2\\end{alignedat}$slash]'),
        'a=1\n=2',
      );
      expect(
        prepare('`${copied(r'A = \{1\}')}`'),
        encodePreparedCode(copied(r'A = \{1\}')),
      );
    });
  }

  test('非法或歧义斜杠序列保持原文不误解码', () {
    for (final raw in [
      r'\\(a\\\\b\\)',
      r'\\(\unknown{x}\\)',
      r'\\(a\\1\\)',
      r'\\(a\\\\_1\\)',
    ]) {
      expect(prepare(raw), raw, reason: raw);
    }
    expect(prepare(r'\\\\(a\\\\_1\\\\)'), 'a_1');
  });

  test('无双重定界符时也清洗转义标题、成对粗体与下划线强调及硬换行', () {
    const source = r'''\# 解题过程
  \## 第二节\
\*\*第一步：化简被积函数\*\*
\_\_提示\_\_：注意积分限。
\*\*\*加粗斜体\*\*\* 与 \_\_\_三重下划线\_\_\_
\#&#x20;实体标题\
\### 三级
\#### 四级
\##### 五级
\###### 六级''';
    expect(
      prepare(source),
      '解题过程\n第二节\n第一步：化简被积函数\n提示：注意积分限。\n加粗斜体 与 三重下划线\n实体标题\n三级\n四级\n五级\n六级',
    );
  });

  test('转义字面星号与下划线保留符号、支持奇偶反斜杠且不误触发 bare 下标', () {
    expect(
      cleanMarkdown(r'\*字面星号\* 和 \_字面下划线\_'),
      '*字面星号* 和 _字面下划线_',
    );
    expect(
      cleanMarkdown(r'\*单侧字面星* 和 a *b\*c* d'),
      '*单侧字面星* 和 a b*c d',
    );
    expect(cleanMarkdown(r'*\*a* 和 _\_a_'), '*a 和 _a');
    expect(cleanMarkdown(r'\\**bold** 和 \\*em*'), r'\\bold 和 \\em');
    expect(
      cleanMarkdown(r'\\\*\*bold\*\*'),
      r'\\bold',
    );
    expect(cleanMarkdown(r'x\_{a{b}}'), r'x\_{a{b}}');
    expect(
      prepare(r'变量 x\_1、x\_{a{b}} 与 y_1，\*字面星号\*，\_字面下划线\_'),
      '变量 x_1、x_ab 与 y₁，*字面星号*，_字面下划线_',
    );
    expect(convertLatex(cleanMarkdown(r'变量 x\_1 与 y_1')), '变量 x_1 与 y₁');
    expect(
      prepare(r'`\*\*raw\*\*` 与 \\server\share'),
      '${encodePreparedCode(r'\*\*raw\*\*')} 与 ${r'\\server\share'}',
    );
  });
}
