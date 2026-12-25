import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/workers/mcp_standard_tex.dart';
import 'package:handwriting_app/workers/mcp_tex_packages.dart';

void main() {
  Map list(String query) =>
      handleMcpTex({'action': 'list', 'query': query}, '', const [])['catalog']
          as Map;
  test('unfiltered packages and exact extension commands stay compact', () {
    expect(list('').containsKey('standard_examples'), isFalse);
    expect(list('ce').containsKey('standard_examples'), isFalse);
    expect(list('unknowncommand')['note'], isNotNull);
    expect(
      list(r'\begin{tikzcd}')['standard_examples'],
      list('tikzcd')['standard_examples'],
    );
    expect((list('交换图')['standard_examples'] as List).length, 3);
    expect(
      (list('linear system')['standard_examples'] as List).single['name'],
      'systeme',
    );
  });
  for (final item in standardTexExamples) {
    test('MCP discovery and preparation of ${item.name}', () {
      final row = (list(item.name)['standard_examples'] as List).single;
      expect(row['markdown'], item.markdown);
      for (final defaults in [true, false]) {
        final text =
            handleMcpTex(
                  {'action': 'prepare', if (!defaults) 'choices': []},
                  item.markdown,
                  const [],
                )['result']
                as String;
        // Circuit source goes unchanged to Rust. The stdio smoke test
        // checks that it produces a drawing and survives PNG export.
        if (item.name == 'circuitikz') {
          expect(text, item.markdown);
          continue;
        }
        expect(text, isNotEmpty);
        expect(text, isNot(contains(r'\')), reason: text);
        expect(text, isNot(contains(r'$')), reason: text);
      }
    });
  }
}
