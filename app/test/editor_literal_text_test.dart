import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/utils/editor_literal_text.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';

void main() {
  test('fine selections follow the delimiters actually typed', () {
    for (final visible in ['甲 ``字𠀀`` 乙', '甲\n  ~~~~txt\n  字𠀀\n  ~~~~\n乙']) {
      final projection = EditorLiteralText.fromVisible(visible);
      expect(projection.text, visible);
      expect(projection.prepared, contains(encodePreparedCode('字𠀀')));
      for (final word in ['字', '𠀀', '乙']) {
        final start = visible.indexOf(word);
        expect(
          projection.prepared.substring(
            projection.sourceOffset(start),
            projection.sourceOffset(start + word.length, selectionEnd: true),
          ),
          word,
        );
      }
    }
  });
  test(
    'editor offsets refer to the encoded UTF-16 payload and the text after it',
    () {
      const literal = '𠀀`x\u2063z';
      final prepared = 'A ${encodePreparedCode(literal)} Z';
      final editor = EditorLiteralText(prepared);
      expect(editor.text, 'A ``$literal`` Z');
      expect(EditorLiteralText.encode(editor.text), prepared);
      for (final char in ['𠀀', 'x', 'z', 'Z']) {
        final start = editor.text.indexOf(char);
        final source = editor.sourceOffset(start);
        final end = editor.sourceOffset(start + char.length);
        expect(prepared.substring(source, end), char);
      }
    },
  );

  test('multiline literal code round-trips and keeps editable blank lines', () {
    final prepared = 'A\n${encodePreparedCode('x\n---\n```\ny')}\nZ';
    final editor = EditorLiteralText(prepared);
    expect(editor.text, 'A\n````\nx\n---\n```\ny\n````\nZ');
    expect(EditorLiteralText.encode(editor.text), prepared);
    expect(
      EditorLiteralText.encode(editor.text.replaceFirst('\n---', '\n\n---')),
      'A\n${encodePreparedCode('x\n\n---\n```\ny')}\nZ',
    );
  });

  test(
    'adjacent transport frames have one visible code span and precise ranges',
    () {
      final prepared = '${encodePreparedCode('A')}${encodePreparedCode('B')}';
      final editor = EditorLiteralText(prepared);
      expect(editor.text, '`AB`');
      expect(editor.prepared, prepared);
      final seam = editor.text.indexOf('B');
      expect(editor.sourceOffset(seam, selectionEnd: true), 3);
      expect(editor.sourceOffset(seam), 7);
      expect(EditorLiteralText.encode(editor.text), encodePreparedCode('AB'));
    },
  );

  test(
    'actual circuits retain their source next to a literal circuit example',
    () {
      const circuit =
          r'\begin{circuitikz}\draw (0,0) to[R,l=`R`] (2,0);\end{circuitikz}';
      final literal = encodePreparedCode(circuit);
      for (final prepared in ['$circuit\n$literal', '$literal\n$circuit']) {
        final editor = EditorLiteralText(prepared);
        expect(EditorLiteralText.encode(editor.text), prepared);
      }
    },
  );

  test('plain tick next to a code span remains outside it on later edits', () {
    final prepared = 'A ${encodePreparedCode('x &amp;')}`Z &amp; &#96;';
    final editor = EditorLiteralText(prepared);
    expect(editor.text, 'A ``x &amp;``&#96;Z &amp;amp; &amp;#96;');
    expect(EditorLiteralText.encode(editor.text), prepared);
    expect(
      EditorLiteralText.encode(editor.text.replaceFirst('A ', 'B ')),
      prepared.replaceFirst('A ', 'B '),
    );
  });
}
