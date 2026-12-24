import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  test('混合正文中的成对定界、括号幂和求值上下限整体转写', () {
    final cases = <String, String>{
      r'精确值：\left. \frac{1}{3}x^3 \right\vert{}_{-1}^{1} = \frac{2}{3}':
          '精确值：⟦ eval: ⅓x³ ; lower=-1 ; upper=1 ⟧ = ⅔',
      r'右边：\frac{1}{2}\left[ (\frac{1}{2}-\frac{1}{2\sqrt{3}})^3 + (\frac{1}{2}+\frac{1}{2\sqrt{3}})^3 \right]':
          '右边：½[(½-(1)/(2√(3)))³+(½+(1)/(2√(3)))³]',
      r'展开：2 \times \left( (\frac{1}{2})^3 + 3 \times \frac{1}{2} \times (\frac{1}{2\sqrt{3}})^2 \right)':
          '展开：2 × ((½)³+3×½×((1)/(2√(3)))²)',
      r"导数 f'(x) = 3x^2，abc3x^2 原样": "导数 f'(x) = 3x²，abc3x^2 原样",
      r'代入：(-1)^2 + 8(0)^2 + 3(1)^2': '代入：(-1)² + 8(0)² + 3(1)²',
      r'嵌套：\left[\left(x^2+1\right)^3\right]': '嵌套：[(x²+1)³]',
    };
    for (final entry in cases.entries) {
      expect(convertLatex(entry.key), entry.value, reason: entry.key);
      expect(convertLatex(cleanMarkdown(entry.key)), entry.value);
    }
  });
  test('裸公式与定界公式一致，清洗和转换均保持幂与嵌套语义', () {
    final formulas = [
      r'\left.\frac{x^3}{3}\right|_{-1}^{1}',
      r'\left\langle x_1,x_2\right\rangle',
      r'\left\|\left(x_1^2+x_2^2\right)\right\|',
      r'\left\{x^2\right\}',
      r'\left[a_b+c_d\right]',
      r'\left(x+1\right)^3+\left[x-1\right]^2',
      r'(\frac{a}{b}+\sqrt{x})^{n+1}',
      r'(-1)^{2}+8(0)^2+3(1)^2',
      r'\left. F(x) \right\vert{}_{a}^{b}',
    ];
    for (final formula in formulas) {
      final expected = convertLatex('\$$formula\$');
      expect(expected, isNot(contains(r'\left')), reason: formula);
      expect(expected, isNot(contains(r'\right')), reason: formula);
      expect(convertLatex('公式：$formula，完成'), '公式：$expected，完成');
      final markdown = '标题\n  * 公式：$formula\n    续行';
      final cleaned = cleanMarkdown(markdown);
      expect(cleanMarkdown(cleaned), cleaned);
      expect(convertLatex(cleaned), '标题\n公式：$expected\n续行');
      expect(cleanMarkdown(convertLatex(markdown)), '标题\n公式：$expected\n续行');
    }
    expect(convertLatex(r'代码：`\left(x^2\right)`'), r'代码：`\left(x^2\right)`');
    expect(convertLatex(r'未知：\unknown{x_1}'), r'未知：\unknown{x_1}');
  });
  test('清洗条目和引用缩进而保留独立正文及代码', () {
    expect(
      cleanMarkdown('标题\n * 条目\n   继续说明\n\n  普通缩进\n  >   引用\n > > - 嵌套条目'),
      '标题\n条目\n继续说明\n  普通缩进\n引用\n嵌套条目',
    );
    expect(cleanMarkdown('正文\n```text\n   - literal\n```'), '正文\n   - literal');
    expect(convertLatex(r'原样：\left(x^2'), r'原样：\left(x²');
  });

  test('裸公式不被误判为路径，支持 limits、命令上下标与常用三角算子幂', () {
    final samples = <String, String>{
      r'=\frac{\frac{x}{2x-1}}{1-\frac{x}{2x-1}}':
          '=((x)/(2x-1))/(1-(x)/(2x-1))',
      r'(7) \lim\limits_{x\to 2}\frac{\cos\frac{\pi}{x}}{2-\sqrt{2x}}':
          '(7) lim_(x→2) (cos (π)/(x))/(2-√(2x))',
      r'2-\sqrt{4+2t}=2-2\sqrt{1+\frac{t}{2}}\sim 2\left(-\frac{t}{4}\right)=-\frac{t}{2}':
          '2-√(4+2t)=2-2√(1+(t)/(2))~2(-(t)/(4))=-(t)/(2)',
      r'\text{原式}=\lim_{t\to 0}\frac{\pi t/4}{-t/2}=-\frac{\pi}{2}':
          '原式=lim_(t→0) (πt/4)/(-t/2)=-(π)/(2)',
      r'(2) \lim\limits_{x\to 0}(\cos x)^{1+\cot^2 x}':
          '(2) lim_(x→0)(cos x)^(1+cot² x)',
      r'解： 1+\cot^2 x=\csc^2 x=\frac{1}{\sin^2 x}，属于 1^\infty 型。':
          '解： 1+cot² x=csc² x=(1)/(sin² x)，属于 1^(∞) 型。',
      r'因为 \ln\cos x=\ln[1+(\cos x-1)]\sim \cos x-1\sim -\frac{1}{2}x^2，且 \sin^2 x\sim x^2，所以：':
          '因为 ln cos x=ln[1+(cos x-1)]~ cos x-1~ -½x²，且 sin² x~ x²，所以：',
      r'=\exp\left(-\frac{1}{2}\right)=e^{-1/2}':
          '=exp(-½)=e^(-1/2)',
      r'9. 求极限 \lim\limits_{x\to+\infty}\frac{\ln(1+2^x)}{\ln(1+3^x)}。':
          '9. 求极限 lim_(x→+∞)(ln(1+2ˣ))/(ln(1+3ˣ))。',
      r'11. 求极限 \lim\limits_{x\to\infty}\left(\frac{2^x+3^x}{2}\right)^{\frac{1}{x}}。':
          '11. 求极限 lim_(x→∞)((2ˣ+3ˣ)/(2))^((1)/(x))。',
      r'(1) y = (x-2\sqrt{x})^4':
          '(1) y=(x-2√(x))⁴',
      r"解：y' = 4(x-2\sqrt{x})^3\cdot\left(1-\frac{1}{\sqrt{x}}\right) = \frac{4(\sqrt{x}-1)(x-2\sqrt{x})^3}{\sqrt{x}}":
          "解：y' = 4(x-2√(x))³·(1-(1)/(√(x))) = (4(√(x)-1)(x-2√(x))³)/(√(x))",
    };
    for (final entry in samples.entries) {
      final converted = convertLatex(entry.key);
      expect(converted, isNot(contains(r'\')), reason: entry.key);
      expect(converted, entry.value, reason: entry.key);
      expect(convertLatex(cleanMarkdown(entry.key)), entry.value, reason: entry.key);
    }
    // 常规文件路径继续保留字面，不误转为公式。
    expect(
      convertLatex(r'参见 docs\readme.md、src/foo_bar 和 C:\new\alpha.txt'),
      r'参见 docs\readme.md、src/foo_bar 和 C:\new\alpha.txt',
    );
  });

  test('非链接括号题号不被误当 Markdown 链接剥离，且清理行首复制的 [图片] 占位符', () {
    expect(
      cleanMarkdown(
        '[图片]2. 已知 f(x)=1\n[图片](7) 求极限\n[图片](2) 计算\n[图片]\n[注](1) 说明\n[控制](https://x/Control_(theory)) 与 [文档](guide.md)',
      ),
      '2. 已知 f(x)=1\n(7) 求极限\n(2) 计算\n[注](1) 说明\n控制 与 文档',
    );
    expect(
      convertLatex(cleanMarkdown(r'[图片](7) \lim\limits_{x\to 2}\frac{\cos\frac{\pi}{x}}{2-\sqrt{2x}}')),
      '(7) lim_(x→2) (cos (π)/(x))/(2-√(2x))',
    );
    expect(
      convertLatex(cleanMarkdown(r'系数 [\frac{1}{2}](x+1) 与 `[图片]` 原样')),
      '系数 [½](x+1) 与 [图片] 原样',
    );
    expect(cleanMarkdown('`[图片]` 保留'), '[图片] 保留');
  });

  test('修复隐式乘积上标、单侧极限符号上标、间隔命令多余空格与对齐环境尾空行', () {
    expect(
      convertLatex(
        r'(2) \int_0^{+\infty} xe^{-x} \, \mathrm{d}x = 1 \quad \left(\lim\limits_{x \to +\infty} xe^{-x} = 0\right)。',
      ),
      '(2) ∫₀^(+∞) xe⁻ˣ dx = 1  (lim_(x→+∞) xe⁻ˣ=0)。',
    );
    expect(
      convertLatex(r'且 x \to 0^+ 时 \frac{1}{\sin x} \sim \frac{1}{x}'),
      '且 x → 0⁺ 时 (1)/(sin x) ~ (1)/(x)',
    );
    expect(
      convertLatex(r'\begin{aligned} a &= 1 \\ b &= 2 \\ \end{aligned}'),
      'a=1\nb=2',
    );
    expect(
      cleanMarkdown(
        '推导：\n- \\frac{1}{2}x^2\n+ \\int_0^1 x\\,\\mathrm{d}x',
        transformMath: convertLatex,
      ),
      '推导：\n-½x²\n+∫₀¹x dx',
    );
  });
}
