import 'markdown_literals.dart';
import 'math_segments.dart';

/// The editor uses visible Markdown, while drafts and the renderer retain the
/// existing preparation protocol. Renderer source offsets are UTF-16 offsets
/// in the latter, so they must be translated before selecting glyphs.
class EditorLiteralText {
  EditorLiteralText(this.prepared) {
    final output = StringBuffer();
    late final fence =
        '`' *
        (RegExp(r'`+').allMatches(prepared).fold(0, (longest, run) {
              final length = run.end - run.start;
              return length > longest ? length : longest;
            }) +
            1);
    var cursor = 0;
    final frames = preparedCodeSpans(prepared).toList();
    hasCode = frames.isNotEmpty;
    if (!hasCode) {
      text = prepared;
      return;
    }
    for (var i = 0; i < frames.length;) {
      final first = frames[i];
      var last = i;
      while (last + 1 < frames.length &&
          frames[last].end == frames[last + 1].start) {
        last++;
      }
      _writePlain(output, cursor, first.start);
      final body = frames
          .getRange(i, last + 1)
          .map((frame) => frame.body)
          .join();
      final multiline = body.contains('\n');
      final needsPadding =
          body.startsWith('`') ||
          body.endsWith('`') ||
          (body.startsWith(' ') &&
              body.endsWith(' ') &&
              body.trim().isNotEmpty);
      final marker = multiline && fence.length < 3 ? '```' : fence;
      final separator = multiline ? '\n' : (needsPadding ? ' ' : '');
      final opening = output.length;
      output.write(marker);
      output.write(separator);
      // Adjacent wire frames need one Markdown span: two visible delimiter
      // runs would otherwise join and be read as part of the payload.
      for (var j = i; j <= last; j++) {
        final frame = frames[j];
        final bodyStart = output.length;
        output.write(frame.body);
        final bodyEnd = output.length;
        if (j == last) {
          output.write(separator);
          output.write(marker);
        }
        _spans.add((
          start: j == i ? opening : bodyStart,
          bodyStart: bodyStart,
          bodyEnd: bodyEnd,
          end: output.length,
          source: frame.start,
          sourceEnd: frame.end,
          sourceBody: frame.bodyStart,
          sourceBodyEnd: frame.bodyEnd,
          escaped: false,
        ));
      }
      cursor = frames[last].end;
      i = last + 1;
    }
    _writePlain(output, cursor, prepared.length);
    text = output.toString();
  }

  final String prepared;
  late final String text;
  final _spans =
      <
        ({
          int start,
          int bodyStart,
          int bodyEnd,
          int end,
          int source,
          int sourceEnd,
          int sourceBody,
          int sourceBodyEnd,
          bool escaped,
        })
      >[];
  late final bool hasCode;

  static final _plainEscapes = RegExp(r'`|&(?=amp;|#96;)');
  static final _plainEntities = RegExp(r'&(amp|#96);');

  static Iterable<MathSegment> _circuits(String value) =>
      scanMathSegments(value).where(
        (segment) =>
            segment.display && segment.body.startsWith(r'\begin{circuitikz}'),
      );

  // Unmatched backticks are plain source in a prepared draft. Escape them in
  // the editor so they cannot join a delimiter or capture a later code span.
  void _writePlain(StringBuffer output, int start, int end) {
    final plain = prepared.substring(start, end);
    if (!_plainEscapes.hasMatch(plain)) {
      output.write(plain);
      return;
    }
    final circuits = _circuits(plain).iterator;
    var haveCircuit = circuits.moveNext();
    var cursor = 0;
    for (final match in _plainEscapes.allMatches(plain)) {
      while (haveCircuit && circuits.current.end <= match.start) {
        haveCircuit = circuits.moveNext();
      }
      if (haveCircuit && match.start >= circuits.current.start) continue;
      output.write(plain.substring(cursor, match.start));
      final from = output.length;
      output.write(match[0] == '`' ? '&#96;' : '&amp;');
      _spans.add((
        start: from,
        bodyStart: from,
        bodyEnd: output.length,
        end: output.length,
        source: start + match.start,
        sourceEnd: start + match.end,
        sourceBody: start + match.start,
        sourceBodyEnd: start + match.end,
        escaped: true,
      ));
      cursor = match.end;
    }
    output.write(plain.substring(cursor));
  }

  int sourceOffset(int offset, {bool selectionEnd = false}) {
    var shift = 0;
    for (final span in _spans) {
      if (offset < span.start) break;
      if (offset >= span.end) {
        if (selectionEnd && offset == span.bodyEnd && offset == span.end) {
          return span.sourceBodyEnd;
        }
        shift = span.sourceEnd - span.end;
        continue;
      }
      if (span.escaped) {
        return selectionEnd && offset > span.start
            ? span.sourceEnd
            : span.source;
      }
      if (offset < span.bodyStart) return span.source;
      if (offset >= span.bodyEnd) return span.sourceBodyEnd;
      final prefix = text.substring(span.bodyStart, offset);
      return span.sourceBody + prefix.length + preparedSeparatorCount(prefix);
    }
    return offset + shift;
  }

  /// Encode only code boundaries. The editor has already prepared all other
  /// material, so re-running the Markdown or TeX cleaner here would eat edits.
  static String encode(String visible) {
    var prefix = '${markdownTokenStart}EDITOR';
    while (visible.contains(prefix)) {
      prefix += markdownTokenStart;
    }
    final circuits = MarkdownPlaceholders(prefix, '\uE101');
    final masked = StringBuffer();
    var cursor = 0;
    for (final segment in scanMathSegments(visible)) {
      if (!segment.display || !segment.body.startsWith(r'\begin{circuitikz}')) {
        continue;
      }
      masked.write(visible.substring(cursor, segment.start));
      masked.write(circuits.save(segment.body));
      cursor = segment.end;
    }
    masked.write(visible.substring(cursor));
    final code = protectMarkdownCode(
      masked.toString(),
      encodeLiteral: encodePreparedCode,
      preserveCodeEdits: true,
    );
    final unescaped = code.text.replaceAllMapped(
      _plainEntities,
      (match) => match[1] == 'amp' ? '&' : '`',
    );
    return circuits.restore(code.restore(unescaped));
  }
}
