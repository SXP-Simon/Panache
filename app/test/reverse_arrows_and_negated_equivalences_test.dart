import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/course_latex.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

void main() {
  const cases = {
    r'$f: A \mapsfrom B$': 'f:A↤B',
    r'$A \longmapsfrom B$': 'A↤B',
    r'$x \leftsquigarrow y$': 'x⇜y',
    r'$M \ncong N$': 'M≇N',
    r'$M \not\cong N$': 'M≇N',
    r'$x \napprox y$': 'x≉y',
    r'$\psi \nsimeq \varphi$': 'ψ≄φ',
    r'$a \nequiv b$': 'a≢b',
    r'$a : b \Colon c : d$': 'a:b∷c:d',
    r'$A \mapsfrom_i^2 B$': 'A↤ᵢ²B',
    r'$\overset{f}\mapsfrom$': '⟦ stack: ↤ ; above=f ⟧',
    r'$\overset{?}\ncong$': '⟦ stack: ≇ ; above=? ⟧',
    r'$\begin{pmatrix} A \mapsfrom B & M \ncong N \end{pmatrix}$':
        '⟦ pmatrix: A↤B  M≇N ⟧',
    r'f: A \mapsfrom B': 'f:A↤B',
    '反向映射 A \\mapsfrom B，且 M \\ncong N，比例 a:b \\Colon c:d。':
        '反向映射 A ↤ B，且 M ≇ N，比例 a:b ∷ c:d。',
  };

  for (final entry in cases.entries) {
    test('转写：${entry.key}', () {
      final out = prepareHandwritingText(entry.key);
      expect(out, entry.value);
      expect(prepareHandwritingText(out), out);
      expect(findUnconvertedTexSpans(out), isEmpty);
    });
  }

  test('保护文本命令、verb、转义换行与长词前缀', () {
    for (final entry in const {
      r'\text{literal \mapsfrom \ncong \Colon}':
          r'\text{literal \mapsfrom \ncong \Colon}',
      r'\mbox{\mapsfrom \Colon}': r'\text{\mapsfrom \Colon}',
      r'\hbox{\napprox \nsimeq}': r'\text{\napprox \nsimeq}',
      r'\textsf{\ncong}': r'\textsf{\ncong}',
      r'\fbox{\mapsfrom}': r'\fbox{\mapsfrom}',
    }.entries) {
      expect(normalizeCourseLatex(entry.key), entry.value);
      expect(prepareHandwritingText('\$${entry.key}\$'), '\$${entry.key}\$');
    }
    expect(
      prepareHandwritingText(r'$\verb|\mapsfrom \ncong| + x \ncong y$'),
      r'\mapsfrom \ncong+x≇y',
    );
    expect(
      prepareHandwritingText(r'$\verb*+\leftsquigarrow+ + x \leftsquigarrow y$'),
      r'\leftsquigarrow+x⇜y',
    );
    expect(
      prepareHandwritingText('\\verb|\\mapsfrom\nx \\ncong y'),
      '\\verb|\\mapsfrom\nx≇y',
    );
    expect(normalizeCourseLatex(r'\\mapsfrom'), r'\\mapsfrom');
    expect(prepareHandwritingText(r'x\\mapsfrom'), 'x\nmapsfrom');
    for (final literal in [
      r'$\mapsfromfoo$',
      r'$\ncongbar$',
      r'$\Colonz$',
    ]) {
      expect(prepareHandwritingText(literal), literal);
    }
  });

  test('预览公式组件可正常解析全部 8 个命令', () {
    for (final formula in [
      r'A \mapsfrom B',
      r'A \longmapsfrom B',
      r'x \leftsquigarrow y',
      r'M \ncong N',
      r'x \napprox y',
      r'\psi \nsimeq \varphi',
      r'a \nequiv b',
      r'a : b \Colon c : d',
    ]) {
      final preview = prepareFormulaForPreview(formula);
      expect(Math.tex(preview).parseError, isNull, reason: formula);
    }
  });
}
