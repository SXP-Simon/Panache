import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/prepare_text.dart';

void main() {
  const data = r'\begin{tabular}{cc}A & B \\ 1 & 2\end{tabular}';
  String sheet(String caption, {String label = r'\label{tab:lab}'}) =>
      '\\begin{table}[ht]\n$caption$label\n$data\n\\end{table}';

  test('explicit caption number resolves on both sides of the table', () {
    final table = sheet(r'\caption[表 9]{表~2.1：实验数据}');
    final result = prepareHandwritingText(
      r'见表~\ref{tab:lab}。'
      '\n$table\n'
      r'See \autoref{tab:lab}.',
    );
    expect(result, startsWith('见表 2.1。'));
    expect(result, endsWith('See Table 2.1.'));
    expect(prepareHandwritingText(result), result);
  });

  test('a table number does not supply a page number or a title', () {
    const refs = r'See \nameref{tab:lab} on p.~\pageref{tab:lab}.';
    final table = sheet(r'\caption{Table 42. Results}');
    expect(
      prepareHandwritingText('$refs\n$table'),
      startsWith(prepareHandwritingText(refs)),
    );
  });

  test('English caption below table and label before caption', () {
    final result = prepareHandwritingText(
      '\\begin{table*}\n$data\n'
      r'\label{table:lab}\caption*{Table 3-2. Results}\end{table*}'
      '\n'
      r'参见 \cref{table:lab}。',
    );
    expect(result, endsWith('参见 表 3-2。'));
  });

  test('unprinted or ambiguous numbers keep the existing key fallback', () {
    for (final table in [
      sheet(r'\caption{2026 年测量}'),
      sheet(r'\caption{表 20°C 时的温度}'),
      sheet(r'\caption{表 1}\caption{表 2}'),
      sheet(r'\caption{表 1}', label: r'\label{tab:lab}\label{tab:b}'),
      sheet(r'\caption{表 1}').replaceFirst('end{table}', 'end{figure}'),
      '```\n${sheet(r'\caption{表 1}')}\n```',
    ]) {
      expect(
        prepareHandwritingText('见表~\\ref{tab:lab}。\n$table'),
        startsWith('见表 lab。'),
        reason: table,
      );
    }
  });
}
