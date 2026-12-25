import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/prose_latex.dart';

void main() {
  test(
    'ranges use explicit tags in either order and avoid duplicate nouns',
    () {
      const source = r'''
由\crefrange{eq:start}{eq:end}，参见式~\crefrange*{eq:start}{eq:end}。
\begin{align}
a&=b\tag{2.1}\label{eq:start}\\
c&=d\tag{2.4}\label{eq:end}
\end{align}
See \Crefrange{eq:start}{eq:end}.
''';
      final result = prepareHandwritingText(source);
      expect(result, contains('由式 (2.1)至(2.4)，参见式 (2.1)至(2.4)。'));
      expect(result, contains('See Eqs. (2.1)–(2.4).'));
      expect(prepareHandwritingText(result), result);
    },
  );
  test('section, figure and table ranges use their own categories', () {
    expect(normalizeProseLatex(r'参见\crefrange{sec:1}{sec:3}。'), '参见第 1至3 节。');
    expect(
      normalizeProseLatex(r'See \crefrange{tab:1}{table:3}.'),
      'See tables 1–3.',
    );
    expect(normalizeProseLatex(r'参见图~\crefrange{fig:2}{fig:5}。'), '参见图 2至5。');
  });
  test('keep ambiguous ranges and literals', () {
    for (final input in [
      r'\crefrange{eq:1}{fig:2}',
      r'\crefrange{eq:1,eq:2}{eq:3}',
      r'\crefrange{eq:1}',
      r'\crefrange{}{eq:2}',
      r'\crefrange{one}{two}',
      r'`\crefrange{eq:1}{eq:3}`',
      r'\verb|\crefrange{eq:1}{eq:3}|',
    ]) {
      expect(normalizeProseLatex(input), input);
    }
  });
}
