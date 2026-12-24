import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/inference_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  const gap = '    ';

  group('mathpartir（\\inferrule / \\inferrule* / mathpar）', () {
    test('基础推理规则、多前提、公理规则与左右标签', () {
      expect(convertLatex(r'$\inferrule{A \\ B}{C}$'), '(A${gap}B)/(C)');
      expect(convertLatex(r'$\inferrule{A \and B}{C}$'), '(A${gap}B)/(C)');
      expect(convertLatex(r'$\inferrule{}{C}$'), '()/(C)');
      expect(
        convertLatex(r'$\inferrule[T-Var]{x:\tau \in \Gamma}{\Gamma \vdash x:\tau}$'),
        '(x:τ∈Γ)/(Γ⊢x:τ) T-Var',
      );
      expect(
        convertLatex(
          r'$\inferrule*[Left=\textsc{App},Right=(T-App)]{\Gamma \vdash e_1 : \tau_1 \to \tau_2 \\ \Gamma \vdash e_2 : \tau_1}{\Gamma \vdash e_1 e_2 : \tau_2}$',
        ),
        'App (Γ⊢e₁:τ₁→τ₂$gapΓ⊢e₂:τ₁)/(Γ⊢e₁e₂:τ₂) (T-App)',
      );
      expect(
        convertLatex(r'$$\inferrule*[lab=($\wedge$-Elim$_1$)]{A \wedge B}{A}$$'),
        '(A∧B)/(A) (∧-Elim₁)',
      );
      expect(
        convertLatex(r'$\inferrule*[lab=(\wedge\text{-Elim}_1)]{A \wedge B}{A}$'),
        '(A∧B)/(A) (∧(-Elim)₁)',
      );
      expect(
        convertLatex(r'$\inferrule*[Right=\scriptsize A & B]{P}{Q}$'),
        '(P)/(Q) A & B',
      );
      expect(
        prepareFormulaForPreview(r'\inferrule*[Right=(T-Var)]{x:\tau \in \Gamma}{\Gamma \vdash x:\tau}'),
        r'{\frac{x:\tau \in \Gamma}{\Gamma \vdash x:\tau}\;{\text{(T-Var)}}}',
      );
      expect(
        prepareFormulaForPreview(r'\inferrule{}{C}'),
        r'\frac{\;}{C}',
      );
    });

    test('mathpar 多规则环境支持 \\and、空行与 \\mprset/\\label 清理', () {
      const src = r'''\begin{mathpar}
\mprset{flushleft}
\inferrule*[Right=(T-Var)]{x:\tau \in \Gamma}{\Gamma \vdash x:\tau} \label{eq:var}
\and
\inferrule*[Right=(T-App)]{\Gamma \vdash e_1 : \tau_1 \to \tau_2 \\ \Gamma \vdash e_2 : \tau_1}{\Gamma \vdash e_1 e_2 : \tau_2}

\inferrule{}{C}
\end{mathpar}''';
      expect(
        convertLatex(src),
        '(x:τ∈Γ)/(Γ⊢x:τ) (T-Var)\n(Γ⊢e₁:τ₁→τ₂$gapΓ⊢e₂:τ₁)/(Γ⊢e₁e₂:τ₂) (T-App)\n()/(C)',
      );
    });
  });

  group('proof.sty（\\infer）', () {
    test('支持单/多前提、公理、可选标签与 \\infer 嵌套', () {
      expect(
        convertLatex(r'$\infer[(\wedge\mathrm{I})]{\Gamma \vdash A \wedge B}{\Gamma \vdash A & \Gamma \vdash B}$'),
        '(Γ⊢A$gapΓ⊢B)/(Γ⊢A∧B) (∧I)',
      );
      expect(convertLatex(r'$\infer{A}{}$'), '()/(A)');
      expect(
        convertLatex(r'$\infer[MP]{B}{A & \infer{A \to B}{}}$'),
        '(A$gap()/(A→B))/(B) MP',
      );
      expect(convertLatex(r'$\infer*{B}{A}$'), r'$\infer*{B}{A}$');
    });
  });

  group('bussproofs（prooftree 与 \\AxiomC...\\DisplayProof）', () {
    test('支持多层证明树、缩写命令与多行段内 DisplayProof', () {
      const env = r'''\begin{prooftree}
\AxiomC{$A \to (B \to C)$}
\AxiomC{$A$}
\RightLabel{($\to$E)}
\BinaryInfC{$B \to C$}
\AxiomC{$B$}
\RightLabel{($\to$E)}
\BinaryInfC{$C$}
\end{prooftree}''';
      expect(
        convertLatex(env),
        '((A→(B→C)${gap}A)/(B→C) (→E)${gap}B)/(C) (→E)',
      );

      const abbrev = r'\AXC{$P$} \AXC{$Q$} \LL{Intro} \BIC{$P \wedge Q$} \DP';
      expect(convertLatex(abbrev), 'Intro (P${gap}Q)/(P∧Q)');

      const inlineMath = r'$$ \AxiomC{$A$}\UnaryInfC{$B$}\DisplayProof \triangleright_\beta B $$';
      expect(convertLatex(inlineMath), '(A)/(B)▹_(β)B');

      const axiomBar = r'\AxiomC{}\UnaryInfC{A}\DisplayProof';
      expect(convertLatex(axiomBar), '()/(A)');
    });
  });

  group('流水线兼容、裸文本分组、字面量保护与回退', () {
    test('兼容 builtInTexPackages()、裸文本斜线分组与超长文档', () {
      final all = builtInTexPackages();
      expect(
        convertLatex(
          r'$\inferrule*[Right=(T-Var)]{x:\tau \in \Gamma}{\Gamma \vdash x:\tau}$',
          packages: all,
        ),
        '(x:τ∈Γ)/(Γ⊢x:τ) (T-Var)',
      );
      expect(
        convertLatex(r'规则 \inferrule*[Right=R]{A}{B} 与 \infer{B}{A}/2'),
        '规则 (A)/(B) R 与 ((A)/(B))/2',
      );
      expect(
        convertLatex(r'不支持 \infer*{B}{A} 但后续 \frac{1}{2} 仍可转写'),
        r'不支持 \infer*{B}{A} 但后续 ½ 仍可转写',
      );
      final longDoc =
          '${'甲' * 16500}\n记作 \\inferrule*[Right=R_1]{A_1}{B_1} 结束。';
      final longOut = prepareHandwritingText(longDoc, packages: all);
      expect(longOut, contains('(A₁)/(B₁) R₁'));
    });

    test('保护 \\verb、\\text、代码块、preparedCode 帧与不支持语法', () {
      const verb = r'$\verb|\inferrule{A}{B}|$';
      expect(convertLatex(verb), r'\inferrule{A}{B}');
      expect(normalizeInferenceLatex(verb), verb);
      const textBox = r'$\text{\inferrule{A}{B}}$';
      expect(convertLatex(textBox), contains(r'\inferrule'));
      const inline = r'`\inferrule{A}{B}` 与 `\AxiomC{A}\DisplayProof`';
      expect(
        prepareHandwritingText(inline),
        '${encodePreparedCode(r'\inferrule{A}{B}')} 与 ${encodePreparedCode(r'\AxiomC{A}\DisplayProof')}',
      );
      final encoded = encodePreparedCode(r'\infer{B}{A}');
      expect(prepareHandwritingText(encoded), encoded);

      for (final unsupported in [
        r'$\inferrule*[vdots=2em]{A}{B}$',
        r'$\inferrule*[unknown=1]{A}{B}$',
        r'\begin{prooftree}\AxiomC{$A$}\noLine\UnaryInfC{$B$}\end{prooftree}',
        r'\begin{prooftree}\AxiomC{$A$}\doubleLine\UnaryInfC{$B$}\end{prooftree}',
        r'\begin{prooftree}\AxiomC{$A$}\BinaryInfC{$B$}\end{prooftree}',
        r'\begin{prooftree}\AxiomC{$A$}\AxiomC{$B$}\end{prooftree}',
      ]) {
        expect(convertLatex(unsupported), unsupported, reason: unsupported);
      }
    });

    test('含推理规则与证明树的作业两遍整理幂等', () {
      const doc = r'''\begin{mathpar}
\inferrule*[Right=(T-Var)]{x:\tau \in \Gamma}{\Gamma \vdash x:\tau}
\end{mathpar}
证明：\AxiomC{$A \to B$} \AxiomC{$A$} \RightLabel{($\to$E)} \BinaryInfC{$B$} \DisplayProof''';
      final once = prepareHandwritingText(doc, packages: builtInTexPackages());
      expect(once, contains('(x:τ∈Γ)/(Γ⊢x:τ) (T-Var)'));
      expect(once, contains('(A→B${gap}A)/(B) (→E)'));
      expect(prepareHandwritingText(once, packages: builtInTexPackages()), once);
    });

    test('审查回归：嵌套占位符、scriptStars、注释、转义、控制字间隔与边界回退', () {
      final all = builtInTexPackages();
      // Bare inference rules wrapping $...$, \left...\right, \boxed, and ^*
      // must never leak \uFDD0 placeholders or corrupt ^*.
      for (final sample in [
        r'规则 \inferrule*[Right=($\wedge$-Elim)]{A}{B}',
        r'规则 \inferrule{\left( A \right)}{B}',
        r'规则 \infer{B}{$A$ & C}',
        r'规则 \infer{\boxed{B}}{A}',
        r'规则 \inferrule*[Right=a^*]{A}{B}',
      ]) {
        final out = prepareHandwritingText(sample, packages: all);
        expect(out, isNot(contains('\uFDD0')), reason: sample);
        expect(out, isNot(contains('\uE101')), reason: sample);
      }
      expect(
        prepareHandwritingText(r'规则 \inferrule*[Right=a^*]{A}{B}', packages: all),
        '规则 (A)/(B) a^(*)',
      );
      expect(
        prepareHandwritingText(r'规则 \inferrule{\left( A \right)}{B}', packages: all),
        '规则 ((A))/(B)',
      );
      expect(
        prepareHandwritingText(r'规则 \infer{B}{$A$ & C}', packages: all),
        r'规则 \infer{B}{A & C}',
      );
      expect(
        prepareHandwritingText(r'规则 \infer{\boxed{B}}{A}', packages: all),
        '规则 (A)/(⟦ box: B ⟧)',
      );

      // Escaped double backslash must not be treated as a bare \inferrule command.
      expect(
        prepareHandwritingText(r'正文 \\inferrule{A}{B}', packages: all),
        isNot(contains('(A)/(B)')),
      );

      // % comments containing braces, commas, or = inside arguments/options.
      expect(
        convertLatex(
          "\\begin{mathpar}\n\\inferrule{ A % }\n}{B}\n\\end{mathpar}",
        ),
        '(A)/(B)',
      );
      expect(
        convertLatex(
          "\\begin{mathpar}\n\\inferrule*[Right=A % foo=bar,x=y\n]{P}{Q}\n\\end{mathpar}",
        ),
        '(P)/(Q) A',
      );
      expect(
        convertLatex(
          "\\begin{prooftree}\n\\AxiomC{\$A\$ % {\n}\n\\UnaryInfC{\$B\$}\n\\end{prooftree}",
        ),
        '(A)/(B)',
      );

      // Label switch stripping must separate control word from following letter.
      expect(
        convertLatex(r'$$\inferrule*[Right=\alpha\small x]{P}{Q}$$'),
        '(P)/(Q) αx',
      );
      // \TirNameStyle takes one argument.
      expect(
        convertLatex(r'$$\inferrule*[Right=\TirNameStyle{App}]{P}{Q}$$'),
        '(P)/(Q) App',
      );
      // Unstarred \inferrule[x=0] treats bracket arg as literal label.
      expect(
        convertLatex(r'$\inferrule[x=0]{P}{Q}$'),
        '(P)/(Q) x=0',
      );
      // Mixed text/math escapes must not double-escape valid TeX escapes.
      expect(
        convertLatex(
          r'\begin{prooftree}\AxiomC{$A$}\RightLabel{($\to$E) \& 100\%}\UnaryInfC{$B$}\end{prooftree}',
        ),
        '(A)/(B) (→E) & 100%',
      );
      expect(
        convertLatex(
          r'\begin{prooftree}\AxiomC{cost \$5, $x$}\UnaryInfC{$y$}\end{prooftree}',
        ),
        '(cost \$5, x)/(y)',
      );
      expect(
        convertLatex(
          r'\begin{prooftree}\AxiomC{$A$}\RightLabel{$x$ \\textbf{tag}}\UnaryInfC{$B$}\end{prooftree}',
        ),
        r'(A)/(B) x \textbf{tag}',
      );
      // Fallback on unsupported mathpar rule, dangling label, and command cap.
      const badMathpar = r'\begin{mathpar}\inferrule*[vdots=2em]{A}{B}\end{mathpar}';
      expect(convertLatex(badMathpar), badMathpar);
      const danglingLabel =
          r'\begin{prooftree}\AxiomC{$A$}\RightLabel{L}\DisplayProof\end{prooftree}';
      expect(convertLatex(danglingLabel), danglingLabel);
    });
  });
}
