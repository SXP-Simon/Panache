import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';

void main() {
  test('重复整理文本保持显式上下标与算子幂等', () {
    final samples = <String, String>{
      r'$y = e^{-x/2}$': 'y=e^(-x/2)',
      r'$A^{T+1}$': 'A^(T+1)',
      r'$x_{i,j} + y_{i,j} = 0$': 'x_(i,j)+y_(i,j)=0',
      r'设 $[A, B]_{i,j} = 0$': '设 [A,B]_(i,j)=0',
      r'(2) \lim\limits_{x\to 0}(\cos x)^{1+\cot^2 x}':
          '(2) lim_(x→0)(cos x)^(1+cot² x)',
      r'11. 求极限 \lim\limits_{x\to\infty}\left(\frac{2^x+3^x}{2}\right)^{\frac{1}{x}}。':
          '11. 求极限 lim_(x→∞)((2ˣ+3ˣ)/(2))^((1)/(x))。',
      r'$\left. F(x) \right|_{x=a}^{x=b} + \left. G(x) \right|_{x=c}^{x=d}$':
          '⟦ eval: F(x) ; lower="x=a" ; upper="x=b" ⟧+⟦ eval: G(x) ; lower="x=c" ; upper="x=d" ⟧',
      r'内积 $\langle u, v \rangle_H = \langle Tu, Tv \rangle_K$':
          '内积 ⟨u,v⟩_(H)=⟨Tu,Tv⟩_(K)',
      r'Sobolev 范数 $\|u\|_{H^1(\Omega)} \le C \|f\|_{L^2(\Omega)}$':
          'Sobolev 范数 ||u||_(H¹(Ω))≤C||f||_(L²(Ω))',
      r'嵌入 $\|u\|_{L^p(\Omega)} \le C \|u\|_{W^{1,q}(\Omega)}$':
          '嵌入 ||u||_(L^(p)(Ω))≤C||u||_(W^(1,q)(Ω))',
      r'重积分 $\iint_{D_1} f\,d\sigma + \iint_{D_2} f\,d\sigma$':
          '重积分 ∬_(D₁)f dσ+∬_(D₂)f dσ',
      r'上确界 $\sup_{x \in A} f(x) \le \sup_{x \in B} f(x)$':
          '上确界 ⟦ stack: sup ; below=x∈A ⟧ f(x)≤⟦ stack: sup ; below=x∈B ⟧ f(x)',
      r'张量 $\alpha_{i,j} + \beta_{i,j} = 0$': '张量 α_(i,j)+β_(i,j)=0',
      r'黑板粗体 $\mathbb{X}_{i,j} \oplus \mathbb{Y}_{i,j}$':
          '黑板粗体 𝕏_(i,j)⊕𝕐_(i,j)',
      r"导数 $f'_{n+1}(x) + g'_{n+1}(x) = 0$": '导数 fₙ₊₁′(x)+gₙ₊₁′(x)=0',
      "显式导数下标：f'_(n+1)(x)+g'_(n+1)(x)=0":
          "显式导数下标：f'_(n+1)(x)+g'_(n+1)(x)=0",
      r'代数运算：$\alpha \ast \beta = \beta \ast \alpha$': '代数运算：α*β=β*α',
      r'卷积交换律：$(f_1 + f_2) \ast (g_1 + g_2) = (g_1 + g_2) \ast (f_1 + f_2)$':
          '卷积交换律：(f₁+f₂)*(g₁+g₂)=(g₁+g₂)*(f₁+f₂)',
      r"导数卷积：$f' \ast (g + h) = (h + g) \ast (f')$":
          '导数卷积：f′*(g+h)=(h+g)*(f′)',
      "显式撇号卷积：f'*(g+h)=(h+g)*(f')":
          "显式撇号卷积：f'*(g+h)=(h+g)*(f')",
    };

    for (final entry in samples.entries) {
      final first = prepareHandwritingText(entry.key);
      expect(first, entry.value, reason: 'first pass for ${entry.key}');
      expect(
        prepareHandwritingText(first),
        first,
        reason: 'second pass for ${entry.key}',
      );
    }

    final kleene = prepareHandwritingText(r'正规式并：$(ab)^* + (ba)^*$ 与 `(ab)*+(ba)*`');
    expect(kleene, contains('(ab)^(*)+(ba)^(*)'));
    expect(prepareHandwritingText(kleene), kleene);
  });

  test('裸定界伴随星号与混合新增公式在重复整理时保持正确', () {
    final bareStar = prepareHandwritingText(r'伴随：\left( A^* + B^* \right)');
    expect(bareStar, '伴随：(A^(*)+B^(*))');
    expect(prepareHandwritingText(bareStar), bareStar);

    final mixed = prepareHandwritingText(r'y=e^(-x/2) + \frac{1}{2}');
    expect(mixed, 'y=e^(-x/2) + ½');
    expect(prepareHandwritingText(mixed), mixed);

    final table = prepareHandwritingText(
      '| 记号 | 公式 |\n'
      '| --- | --- |\n'
      '| 内积 | ⟨u,v⟩_(H)=⟨w,z⟩_(K) |\n'
      '| 闭包 | (01)^(*) (10)^(*) |\n'
      '| 卷积 | α*β=β*α |',
    );
    expect(table, contains('⟨u,v⟩_(H)=⟨w,z⟩_(K)'));
    expect(table, contains('(01)^(*) (10)^(*)'));
    expect(table, contains('α*β=β*α'));
    expect(prepareHandwritingText(table), table);
  });

  test('普通 Markdown 斜体强调与链接仍按预期清理', () {
    expect(
      cleanMarkdown('Read _(optional note)_ and _(second note)_.'),
      'Read (optional note) and (second note).',
    );
    expect(
      cleanMarkdown('She said "_(whispering) hello_" and (_(see note) above_).'),
      'She said "(whispering) hello" and ((see note) above).',
    );
    expect(cleanMarkdown('**闭包**：(01)^(*)，*说明*'), '闭包：(01)^(*)，说明');
    expect(cleanMarkdown('这是*重点*内容，(*italic*)，*f*(x)'), '这是重点内容，(italic)，f(x)');
    expect(
      cleanMarkdown("He said '*italic*' and '_under_'."),
      "He said 'italic' and 'under'.",
    );
    expect(
      cleanMarkdown("He said (wait)'_under_'."),
      "He said (wait)'under'.",
    );
    expect(cleanMarkdown('[控制](https://x/Control_(theory))'), '控制');
  });

  test('嵌套占位符不泄漏且显式上下标后的卷积星号与复合撇号完整保留', () {
    // Nested protected placeholders must restore inner-first without leaking \uFDD0HW...
    for (final nested in [
      r'x_($a$ + b)',
      r'e^($-x/2$)',
      r'f_(\left(x\right))',
      r'f_(\(x\))',
      r'f_(![插图 1])',
      r'f_(https://example.com)',
      'x_(⟦ matrix: 1  2 ⟧)',
    ]) {
      final cleaned = cleanMarkdown(nested);
      expect(cleaned, isNot(contains('\uFDD0')), reason: 'cleanMarkdown($nested)');
      expect(cleaned, isNot(contains('\uE101')), reason: 'cleanMarkdown($nested)');
      expect(cleaned, isNot(contains('\uE102')), reason: 'cleanMarkdown($nested)');
      final prepared = prepareHandwritingText(nested);
      expect(prepared, isNot(contains('\uFDD0')), reason: 'prepare($nested)');
      expect(prepared, isNot(contains('\uE101')), reason: 'prepare($nested)');
      expect(prepared, isNot(contains('\uE102')), reason: 'prepare($nested)');
    }

    // Explicit subscripts/superscripts replaced by placeholders must not break adjacent convolution `*`
    final subConv = prepareHandwritingText(
      r'$f_{b} \ast (g_{c} + h_{d}) = g_{c} \ast (f_{b} + h_{d})$',
    );
    expect(subConv, 'f_(b)*(g_(c)+h_(d))=g_(c)*(f_(b)+h_(d))');
    expect(prepareHandwritingText(subConv), subConv);

    for (final s in [
      'A^(*)*(B+C)+D^(*)*(E+F)',
      'f_(b)*(g+h)+h_(c)*(k+l)',
      "f''*(g) + h''*(k)",
      "f_{1}'*(g) + h_{2}'*(k)",
      "[A]'*(B) + [C]'*(D)",
      "⟨u⟩'*(v) + ⟨w⟩'*(z)",
      '||u||*(v) + ||w||*(z)',
      '‖u‖*(v) + ‖w‖*(z)',
      'a\u{0302}*(b) + c\u{0302}*(d)',
    ]) {
      expect(cleanMarkdown(s), s, reason: s);
    }

    final tableConv = prepareHandwritingText(
      '| 项 | 式 |\n'
      '| --- | --- |\n'
      '| 显式卷积 | f_(b)*(g+h)+h_(c)*(k+l) |\n'
      '| 星号上标 | A^(*)*(B+C)+D^(*)*(E+F) |',
    );
    expect(tableConv, contains('f_(b)*(g+h)+h_(c)*(k+l)'));
    expect(tableConv, contains('A^(*)*(B+C)+D^(*)*(E+F)'));
    expect(prepareHandwritingText(tableConv), tableConv);
  });

  test('大量未闭合显式下标与连续撇号保持线性时间与常量栈', () {
    final hostile = List.filled(5000, 'x_(').join();
    final watch = Stopwatch()..start();
    final output = cleanMarkdown(hostile);
    watch.stop();
    expect(output, hostile);
    expect(watch.elapsedMilliseconds, lessThan(500));

    final primes = "${"'" * 50000}_(x)";
    expect(cleanMarkdown(primes), primes);
  });
}
