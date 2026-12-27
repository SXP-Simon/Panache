import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  String prepare(String source) =>
      prepareHandwritingText(source, packages: builtInTexPackages());

  const expected =
      '⟦ ── ; | 物理量 | 1.00 | ; ── ; '
      '| 改装表读数 I₀ (mA) | 1.00 | ; ── ; '
      '| 平均值 Ī=(I₁+I₂)/(2) (mA) | 1.038 | ; ── ; '
      '| ΔI=Ī-I₀ (mA) | 0.038 | ; ── ⟧';

  test('聊天粘贴的表格与紧跟的绝对值、百分号和方框公式一起转写', () {
    const source = r'''| 物理量 | 1.00 |
| --- | --- |
| 改装表读数 \\(I_0\\) (mA) | 1.00 |
| 平均值 \\(\bar I=\frac{I_1+I_2}{2}\\) (mA) | 1.038 |
| \\(\Delta I=\bar I-I_0\\) (mA) | 0.038 |
\\[ A=\frac{|\Delta I_m|}{\text{量程}}\times100\\% \\]\
代入数据： \\[ A=\frac{|0.293|}{10}\times100\\% \\]\
\\[ \boxed{A=2.93\\%} \\]\
3\. 等级''';
    final report = prepareHandwritingTextDetailed(
      source,
      packages: builtInTexPackages(),
    );
    expect(
      report.output,
      '$expected\n'
      'A=(|ΔIₘ|)/(量程)×100%\n'
      '代入数据： A=(|0.293|)/(10)×100%\n'
      '⟦ box: "A=2.93%" ⟧\n3. 等级',
    );
    expect(report.formulasFallback, 0);
    expect(prepare(report.output), report.output);
  });

  test('单元格内复制的绝对值、范数与分式不拆列', () {
    const header = 'A | B\n--- | ---\n';
    expect(
      prepare(header + r'\\(|I_0|\\) | \\\\[\\\\frac12\\\\]'),
      '⟦ ── ; | A | B | ; ── ; | "|I₀|" | ½ | ; ── ⟧',
    );
    expect(
      prepare(header + r'\\(\|v\|\\) | \\(x_1\\)'),
      prepare(header + r'\(\|v\|\) | \(x_1\)'),
    );
  });

  test('表内代码保留复制的定界符，重复整理仍与相邻公式分开', () {
    const literal = r'\\(x_1\\)';
    final result = prepare('A | B\n--- | ---\n`$literal` | $literal');
    expect(
      result,
      '⟦ ── ; | A | B | ; ── ; | ${encodePreparedCode(literal)} | x₁ | ; ── ⟧',
    );
    expect(prepare(result), result);
  });

  test('不支持的公式逐格保留，不能插入新行或新列', () {
    for (final raw in [r'\\(\unknown{x}\\)', r'\\(a\\\\b\\)', r'\\(a&b\\)']) {
      final input =
          'A | B\n--- | ---\n$raw | '
          r'\\(x_1\\)';
      final escaped = raw.replaceAll(r'\', r'\\');
      final result = prepare(input);
      expect(result, '⟦ ── ; | A | B | ; ── ; | "$escaped" | x₁ | ; ── ⟧');
      expect(prepare(result), result);
    }
  });

  test('重新整理旧版表格中的 JSON 引用单元格及聊天再次转义的副本', () {
    const grid =
        r'⟦ ── ; | 物理量 | 1.00 | ; ── ; '
        r'| "改装表读数 \\\\(I_0\\\\) (mA)" | 1.00 | ; ── ; '
        r'| "平均值 \\\\(\\bar I=\\frac{I_1+I_2}{2}\\\\) (mA)" | 1.038 | ; ── ; '
        r'| "\\\\(\\Delta I=\\bar I-I_0\\\\) (mA)" | 0.038 | ; ── ⟧';
    final pasted = grid.replaceAllMapped(
      RegExp(r'\\+'),
      (m) => m[0]!.length == 4 ? r'\\\\\\\\' : r'\\\',
    );
    for (final input in [grid, pasted]) {
      expect(prepare(input), expected);
      expect(prepare(prepare(input)), expected);
    }
  });

  test('旧稿只修复可识别的公式，保留 JSON 转义、路径、未知命令和其他结构', () {
    const grid =
        r'⟦ ── ; | "a|b ; \"值\" \\\\(I_1\\\\)" | "\\\\server\\share" | ; ── ⟧';
    expect(prepare(grid), grid.replaceFirst(r'\\\\(I_1\\\\)', 'I₁'));
    for (final input in [
      r'⟦ ── ; | "\\\\(\\unknown{x}\\\\)" | "\\\\(x\\\\\\\\)" | ; ── ⟧',
      r'⟦ ── ; | "\\\\(x_1\\\\)" | ; ──',
      r'⟦ ── ; | "a\q \\\\(x_1\\\\)" | ; ── ⟧',
      r'⟦ ── ; | "示例 \\(x_1\\)" | ; ── ⟧',
      r'⟦ box: "\\\\(x_1\\\\)" ⟧',
      r'⟦ matrix: "\\\\(x_1\\\\)"  y ⟧',
    ]) {
      expect(prepare(input), input);
    }
  });
}
