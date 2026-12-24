/// Standard single-argument braced LaTeX text-box and font-style commands.
const latexTextBoxCommands = {
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
  'textsf',
  'textnormal',
  'textup',
  'textmd',
  'textsl',
  'textsc',
  'emph',
  'mbox',
  'hbox',
};

typedef VerbLiteral = ({String body, int end, bool starred});

bool _isAsciiLetter(int codeUnit) =>
    (codeUnit >= 65 && codeUnit <= 90) || (codeUnit >= 97 && codeUnit <= 122);

bool _isUtf16Surrogate(int codeUnit) => codeUnit >= 0xD800 && codeUnit <= 0xDFFF;

bool _isVerbDelimiter(
  String source,
  int index, {
  required bool allowAsciiLetter,
}) {
  if (index >= source.length) return false;
  final codeUnit = source.codeUnitAt(index);
  if ((!allowAsciiLetter && _isAsciiLetter(codeUnit)) ||
      _isUtf16Surrogate(codeUnit)) {
    return false;
  }
  final ch = source[index];
  if (ch == '{' || ch == '}' || ch.trim().isEmpty) return false;
  return true;
}

/// Returns true when the character at [index] is preceded by an odd number of
/// backslashes (so a leading `\` at [index] is escaped rather than starting a
/// command).
bool isOddPrecedingBackslashes(String source, int index) {
  var count = 0;
  var cursor = index;
  while (cursor > 0 && source.codeUnitAt(--cursor) == 92) {
    count++;
  }
  return count.isOdd;
}

int? _verbDelimiterIndex(String source, int start) {
  if (start < 0 || start + 6 >= source.length) return null;
  if (!source.startsWith(r'\verb', start)) return null;
  if (isOddPrecedingBackslashes(source, start)) return null;
  var cursor = start + 5;
  if (cursor < source.length && _isAsciiLetter(source.codeUnitAt(cursor))) {
    return null;
  }
  var starred = false;
  if (cursor < source.length && source.codeUnitAt(cursor) == 42) {
    starred = true;
    cursor++;
  }
  if (!_isVerbDelimiter(source, cursor, allowAsciiLetter: starred)) return null;
  return cursor;
}

/// Matches a complete same-line `\verb<d>...<d>` or `\verb*<d>...<d>` literal.
///
/// Braces (`{` / `}`), ASCII letters, whitespace, and UTF-16 surrogates are
/// rejected as delimiters so non-standard braced `\verb{...}` keeps falling
/// back to the braced-argument handlers. Backslashes inside `\verb` do not
/// escape the closing delimiter.
VerbLiteral? matchVerbLiteral(String source, int start) {
  final delimIndex = _verbDelimiterIndex(source, start);
  if (delimIndex == null) return null;
  final starred = delimIndex > start + 5;
  final delimiter = source.codeUnitAt(delimIndex);
  for (var i = delimIndex + 1; i < source.length; i++) {
    final codeUnit = source.codeUnitAt(i);
    if (codeUnit == 10 || codeUnit == 13) return null;
    if (codeUnit == delimiter) {
      return (
        body: source.substring(delimIndex + 1, i),
        end: i + 1,
        starred: starred,
      );
    }
  }
  return null;
}

/// Returns the end offset to skip for a delimiter-bounded `\verb` / `\verb*`.
///
/// A complete literal skips through its closing delimiter. An unclosed literal
/// with a valid delimiter skips to the end of the current line (`\n` / `\r` or
/// end-of-string) so macro/normalizer passes do not mutate trailing verbatim
/// text. Returns `null` when [start] does not begin a valid delimiter-bounded
/// `\verb` (such as `\verbatim` or braced `\verb{...}`).
int? skipProtectedVerbEnd(String source, int start) {
  final matched = matchVerbLiteral(source, start);
  if (matched != null) return matched.end;
  final delimIndex = _verbDelimiterIndex(source, start);
  if (delimIndex == null) return null;
  for (var i = delimIndex + 1; i < source.length; i++) {
    final codeUnit = source.codeUnitAt(i);
    if (codeUnit == 10 || codeUnit == 13) return i;
  }
  return source.length;
}
