import 'package:flutter/widgets.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  test(r'\phase 支持交流电路相角记号与顶层加减自动括号', () {
    expect(convertLatex(r'$Z = 5\phase{-30^\circ}\,\Omega$'), 'Z=5∠-30° Ω');
    expect(convertLatex(r'$I = 10\phase{\frac{\pi}{4}}$'), 'I=10∠(π)/(4)');
    expect(
      convertLatex(r'$U_m\phase{\omega t + \varphi_0}$'),
      'Uₘ∠(ωt+φ₀)',
    );
    expect(convertLatex(r'$I\phase{10^{-3}}$'), 'I∠10⁻³');
    expect(convertLatex(r'\phase{-45^\circ}'), '∠-45°');
    expect(convertLatex(r'$\phase{}$'), r'$\phase{}$');
  });

  test(r'\smashoperator 支持默认及 l/r/lr/rl 选项与非法回退', () {
    expect(
      convertLatex(r'$\smashoperator{\sum_{1 \le i < j \le n}} a_{ij}$'),
      '∑_(1≤i<j≤n)aᵢⱼ',
    );
    expect(
      convertLatex(r'$$\smashoperator[r]{\sum_{k \in S}} f(k)$$'),
      '∑_(k∈S)f(k)',
    );
    for (final opt in ['l', 'r', 'lr', 'rl', '']) {
      expect(
        convertLatex('\$\\smashoperator[$opt]{\\sum_{i=1}^n} x_i\$'),
        '∑ᵢ₌₁ⁿxᵢ',
      );
    }
    expect(
      convertLatex(r'\smashoperator[r]{\sum_{k \in S}} f(k)'),
      '∑_(k∈S)f(k)',
    );
    expect(
      convertLatex(r'$\smashoperator[t]{\sum_i} x_i$'),
      r'$\smashoperator[t]{\sum_i} x_i$',
    );
    expect(
      convertLatex(r'$\smashoperator[{\sum_i} x_i$'),
      r'$\smashoperator[{\sum_i} x_i$',
    );
  });

  test(r'\sideset 支持撇号求和、双侧大算子上下标与严格回退', () {
    expect(
      convertLatex(r"$\sideset{}{'}\sum_{n=1}^{N} a_n$"),
      '∑′ₙ₌₁^(N)aₙ',
    );
    expect(
      convertLatex(r'$\sideset{}{^\prime}\sum_{n=1}^{N} a_n$'),
      '∑′ₙ₌₁^(N)aₙ',
    );
    expect(
      convertLatex(r"$\sideset{}{''}\sum_{n=1}^{N} a_n$"),
      '∑″ₙ₌₁^(N)aₙ',
    );
    expect(
      convertLatex(r'$\sideset{}{^*}\sum_{d \mid n} \mu(d)$'),
      '∑^(*)_(d|n)μ(d)',
    );
    expect(
      convertLatex(r'$\sideset{_a^b}{_c^d}\prod_{k=1}^m x_k$'),
      'ₐ^(b)∏_(c)^(d)ₖ₌₁ᵐxₖ',
    );
    expect(
      convertLatex(r'$\sideset{^b_a}{}\bigoplus_{i=1}^r V_i$'),
      '⟦ prescript: ⨁ ; above=b ; below=a ⟧ᵢ₌₁^(r)Vᵢ',
    );
    expect(
      convertLatex(r"$\sideset{}{'}\sum a_n$"),
      '∑′aₙ',
    );
    expect(
      convertLatex(r"\sideset{}{'}\sum_{n=1}^{N} a_n"),
      '∑′ₙ₌₁^(N)aₙ',
    );
    for (final invalid in [
      r'$\sideset{a}{b}\sum$',
      r"$\sideset{}{'^2}\sum$",
      r'$\sideset{_1}{_2}x$',
    ]) {
      expect(convertLatex(invalid), invalid);
    }
  });

  test(r'\textproc 与 \Call 支持算法伪代码过程名与嵌套调用', () {
    expect(
      convertLatex(r'$\textproc{QuickSort}(A, p, r)$'),
      'QuickSort(A,p,r)',
    );
    expect(
      convertLatex(r'$\textproc{Merge-Sort}(A)$'),
      'Merge-Sort(A)',
    );
    expect(
      convertLatex(r'$\Call{Partition}{A, p, r}$'),
      'Partition(A,p,r)',
    );
    expect(convertLatex(r'$\Call{Init}{}$'), 'Init()');
    expect(
      convertLatex(r'$\Call{Find\_Max}{A, 1, n}$'),
      'Find_Max(A,1,n)',
    );
    expect(
      convertLatex(r'$\Call{Merge}{\Call{Sort}{L}, \Call{Sort}{R}}$'),
      'Merge(Sort(L),Sort(R))',
    );
    expect(
      convertLatex(r'调用 \Call{Partition}{A, p, r} 完成'),
      '调用 Partition(A,p,r) 完成',
    );
    for (final invalid in [
      r'$\Call{}{x}$',
      r'$\textproc{\frac{1}{2}}$',
    ]) {
      expect(convertLatex(invalid), invalid);
    }
  });

  test(r'保护 \verb 与 \text 字面量并验证完整作业链路与幂等性', () {
    expect(
      normalizeCourseLatex(r'\verb|\phase{30}| \text{\Call{A}{B}}'),
      r'\verb|\phase{30}| \text{\Call{A}{B}}',
    );
    const doc = r'''
1. 电路阻抗：$Z = 5\phase{-30^\circ}\,\Omega$
2. 素数求和：$\sideset{}{'}\sum_{n=1}^{N} a_n$
3. 宽下标求和：$\smashoperator{\sum_{1 \le i < j \le n}} a_{ij}$
4. 归并算法：$T(n) = \Call{Merge}{\Call{Sort}{L}, \Call{Sort}{R}}$
''';
    final out = prepareHandwritingText(doc);
    expect(
      out,
      '1. 电路阻抗：Z=5∠-30° Ω\n'
      '2. 素数求和：∑′ₙ₌₁^(N)aₙ\n'
      '3. 宽下标求和：∑_(1≤i<j≤n)aᵢⱼ\n'
      '4. 归并算法：T(n)=Merge(Sort(L),Sort(R))',
    );
    expect(prepareHandwritingText(out), out);
  });

  testWidgets(r'Math.tex 预览兼容 5 类课程宏展开结果', (tester) async {
    for (final raw in [
      r'5\phase{-30^\circ}\,\Omega',
      r'U_m\phase{\omega t + \varphi_0}',
      r'\smashoperator[r]{\sum_{k \in S}} f(k)',
      r"\sideset{}{'}\sum_{n=1}^{N} a_n",
      r"\sideset{}{''}\sum_{n=1}^{N} a_n",
      r'\sideset{_a^b}{_c^d}\prod_{k=1}^m x_k',
      r"\sideset{}{'}\ointclockwise_C f(z)\,dz",
      r'\textproc{QuickSort}(A, p, r)',
      r'\Call{Find\_Max}{A, 1, n}',
    ]) {
      var fellBack = false;
      final normalized = normalizeCourseLatex(raw);
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: Math.tex(
            normalized,
            textStyle: const TextStyle(
              inherit: false,
              fontSize: 16,
              color: Color(0xFF000000),
            ),
            onErrorFallback: (_) {
              fellBack = true;
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(fellBack, isFalse, reason: 'Math.tex fallback on $raw -> $normalized');
    }
  });

  test('复审边界：非法过程名、sideset 积分/多重撇号、phase 运算、verb 参数与递归深度', () {
    for (final badProc in [
      r'$\textproc{A%B}$',
      '\$\$\n\\textproc{A%B} + x\ny}}\n\$\$',
      r'$\textproc{A&B}$',
      r'$\textproc{A_B}$',
      r'$\textproc{A#1}$',
      r'$\textproc{Foo\-Bar}$',
      r'$\Call{A~B}{x}$',
    ]) {
      expect(convertLatex(badProc), badProc, reason: badProc);
    }
    expect(
      convertLatex(r'\textproc{QuickSort}(A, p, r)'),
      'QuickSort(A, p, r)',
    );
    expect(convertLatex(r'$\textproc{A\&B}(x)$'), 'A&B(x)');

    expect(convertLatex(r'$\phase{a-b}$'), '∠(a-b)');
    expect(convertLatex(r'$\phase{a−b}$'), '∠(a-b)');
    expect(convertLatex(r'$\phase{a\pm b}$'), '∠(a±b)');
    expect(convertLatex(r'$\phase{\pm 30^\circ}$'), '∠±30°');
    expect(convertLatex(r'$\phase{\left(a+b\right)}$'), '∠(a+b)');
    expect(convertLatex(r'$\phase{\frac{a+b}{c}}$'), '∠(a+b)/(c)');
    expect(convertLatex(r'$\phase{x^-}$'), '∠x⁻');

    expect(convertLatex(r"$\sideset{}{'''}\sum_{n=1}^N a_n$"), '∑‴ₙ₌₁^(N)aₙ');
    expect(convertLatex(r"$\sideset{}{''''}\sum_{n=1}^N a_n$"), '∑⁗ₙ₌₁^(N)aₙ');
    expect(convertLatex(r"$\sideset{}{'''''}\sum_{n=1}^N a_n$"), r"$\sideset{}{'''''}\sum_{n=1}^N a_n$");
    expect(convertLatex(r'$\sideset{_a_b}{}\sum$'), r'$\sideset{_a_b}{}\sum$');
    expect(convertLatex(r'$\sideset{^a^b}{}\sum$'), r'$\sideset{^a^b}{}\sum$');
    expect(convertLatex(r'$\sideset{_{}}{}\sum$'), r'$\sideset{_{}}{}\sum$');
    expect(convertLatex(r'$\sideset{^{}}{}\sum$'), r'$\sideset{^{}}{}\sum$');
    expect(convertLatex(r"$\sideset{}{'}{\sum}_{n=1}^N a_n$"), '∑′ₙ₌₁^(N)aₙ');
    expect(convertLatex(r'$\sideset{}{}\sum_{n=1}^N a_n$'), '∑ₙ₌₁^(N)aₙ');
    expect(
      convertLatex(r"$\sideset{}{'}\sum\limits_{n=1}^N a_n$"),
      '⟦ stack: ∑′ ; above=N ; below="n=1" ⟧aₙ',
    );
    expect(convertLatex(r"$\sideset{}{'}\sum\nolimits_{n=1}^N a_n$"), '∑′ₙ₌₁^(N)aₙ');
    expect(convertLatex(r"$\sideset{}{'}\ointclockwise_C f(z)\,dz$"), contains('∲'));
    expect(convertLatex(r"$\sideset{}{'}\iiiint_V f\,dV$"), contains('⨌'));
    expect(convertLatex(r"$\sideset{}{'}\idotsint_D f\,dx$"), contains('∫···∫'));

    expect(
      normalizeCourseLatex(r'\Call{F}{\verb|}|} \phase{\verb*|}|}'),
      r'{\text{F}\left(\verb|}|\right)} {\angle{\verb*|}|}}',
    );

    var deepPhase = 'x';
    var deepCall = 'x';
    for (var i = 0; i < 18; i++) {
      deepPhase = '\\phase{$deepPhase}';
      deepCall = '\\Call{A}{$deepCall}';
    }
    expect(normalizeCourseLatex(deepPhase), contains(r'\phase{'));
    expect(normalizeCourseLatex(deepCall), contains(r'\Call{A}{'));
  });
}
