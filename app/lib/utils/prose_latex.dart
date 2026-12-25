import 'markdown_literals.dart';
import 'math_segments.dart';
import 'tabular_latex.dart';

const _maxKeyArgChars = 128;
const _maxOptionalArgChars = 256;
const _maxLiteralBraceChars = 512;
const _maxFootnoteChars = 2000;

final _commandPattern = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _asciiDigit = RegExp(r'[0-9]');
final _cjk = RegExp(r'[\u4E00-\u9FFF]');
final _whitespace = RegExp(r'\s');
final _validKey = RegExp(r'^[^\s\\{},]+$');
final _safeUrl = RegExp(
  r'^(?:https?://|ftp://|mailto:|www\.)\S+$',
  caseSensitive: false,
);
final _bareUrlPrefix = RegExp(
  r'(?:https?://|ftp://|mailto:|www\.)',
  caseSensitive: false,
);
final _digitsOnly = RegExp(r'^\d+$');
final _sectionNumber = RegExp(r'^\d+(?:\.\d+)*$');
final _verbatimBegin = RegExp(r'\\begin\{(verbatim\*?|lstlisting|minted)\}');
final _mathEnvBegin = RegExp(
  r'\\begin\{(subequations|equation\*?|eqnarray\*?|align\*?|gather\*?|multline\*?|flalign\*?)\}',
);
final _anyEnvToken = RegExp(r'\\(begin|end)\{([^{}]+)\}');
final _diagramEnvBegin = RegExp(r'\\begin\{(?:circuitikz|tikzpicture)\}');
final _tagWrapper = RegExp(
  r'^\\(?:text|mathrm|textrm|mathbf)\s*\{([^{}]*)\}$',
);
final _pathNameChar = RegExp(r'[A-Za-z0-9._-]');
final _tieCommandAhead = RegExp(r'[ \t]*(?:\\[A-Za-z]|\\\(|\\\[)');
final _tieSideOk = RegExp(r'[\u4E00-\u9FFFA-Za-z0-9()\[\]{}（）【】§¶$]');
final _tieUnitStart = RegExp(r'[A-Za-zμµΩ°℃℉%‰]');
final _tieAfterSymbol = RegExp(r'[0-9A-Za-z(\[\\$\u4E00-\u9FFF]');
final _tieAbbrNext = RegExp(r'[A-Za-z0-9(\[\\$]');
final _tieNounNext = RegExp(r'[0-9A-Z(\[\\$]');
final _lineStartsAscii = RegExp(r'^[ \t]*[A-Za-z]');
final _markdownTokenPattern = RegExp(
  '${RegExp.escape(markdownTokenStart)}+(?:HW(?:STAR)?[0-9]+\\uE101|CODE[0-9]+[\\uE111\\uE113]|CELL[0-9]+\\uE131)',
);
final _tableCodeTokenPattern = RegExp(
  '${RegExp.escape(tableCodeTokenStart)}+(?:CODE|PREPARED)[0-9]+\\u2421',
);
final _academicNoun = RegExp(
  r'\b(?:Theorem|Lemma|Proposition|Corollary|Definition|Remark|Example|'
  r'Problem|Exercise|Figure|Table|Section|Chapter|Appendix|Algorithm|'
  r'Equation|Step|Case|Part|Item|Page|Rule)$',
  caseSensitive: false,
);
final _prefixedKey = RegExp(
  r'^(eq|eqn|equ|thm|theorem|lem|lemma|prop|cor|def|defn|rem|ex|exa|prob|'
  r'fig|figure|tab|table|sec|sect|subsec|ch|chap|app|alg|algo|lst|item|step|'
  r'case|part):(.+)$',
  caseSensitive: false,
);

const _textBoxCommands = {
  'text',
  'textrm',
  'textbf',
  'textit',
  'textnormal',
  'textsf',
  'textup',
  'textmd',
};

const _citeCommands = {
  'cite',
  'citep',
  'citet',
  'citealt',
  'citealp',
  'citeauthor',
  'citeyear',
  'parencite',
  'textcite',
  'autocite',
};

const _zeroArgProseMacros = <String, String>{
  'LaTeX': 'LaTeX',
  'LaTeXe': 'LaTeX2ε',
  'TeX': 'TeX',
  'S': '§',
  'P': '¶',
  'copyright': '©',
  'textcopyright': '©',
  'textregistered': '®',
  'texttrademark': '™',
  'euro': '€',
  'texteuro': '€',
  'pounds': '£',
  'textsterling': '£',
  'yen': '¥',
  'textyen': '¥',
  'dag': '†',
  'textdagger': '†',
  'ddag': '‡',
  'textdaggerdbl': '‡',
  'textellipsis': '...',
};

const _proseSymbolsSet = '§¶©®™€£¥†‡';
const _proseLogos = ['LaTeX2ε', 'LaTeX', 'TeX'];

typedef _Span = ({int start, int end});

/// Canonical category key -> (kind, zh, enLower, enTitle, enPluralLower, enPluralTitle, isEq, prevZh, prevEn).
typedef _Category = ({
  String kind,
  String zh,
  String enLower,
  String enTitle,
  String enPluralLower,
  String enPluralTitle,
  bool isEq,
  List<String> prevZh,
  List<String> prevEn,
});

const _eqCat = (
  kind: 'eq',
  zh: '式',
  enLower: 'eq.',
  enTitle: 'Eq.',
  enPluralLower: 'eqs.',
  enPluralTitle: 'Eqs.',
  isEq: true,
  prevZh: ['式', '方程', '公式'],
  prevEn: ['eq.', 'eq', 'eqs.', 'eqs', 'equation', 'equations'],
);
const _thmCat = (
  kind: 'thm',
  zh: '定理',
  enLower: 'theorem',
  enTitle: 'Theorem',
  enPluralLower: 'theorems',
  enPluralTitle: 'Theorems',
  isEq: false,
  prevZh: ['定理'],
  prevEn: ['theorem', 'theorems', 'thm.', 'thm'],
);
const _lemCat = (
  kind: 'lem',
  zh: '引理',
  enLower: 'lemma',
  enTitle: 'Lemma',
  enPluralLower: 'lemmas',
  enPluralTitle: 'Lemmas',
  isEq: false,
  prevZh: ['引理'],
  prevEn: ['lemma', 'lemmas', 'lem.', 'lem'],
);
const _propCat = (
  kind: 'prop',
  zh: '命题',
  enLower: 'proposition',
  enTitle: 'Proposition',
  enPluralLower: 'propositions',
  enPluralTitle: 'Propositions',
  isEq: false,
  prevZh: ['命题'],
  prevEn: ['proposition', 'propositions', 'prop.', 'prop'],
);
const _corCat = (
  kind: 'cor',
  zh: '推论',
  enLower: 'corollary',
  enTitle: 'Corollary',
  enPluralLower: 'corollaries',
  enPluralTitle: 'Corollaries',
  isEq: false,
  prevZh: ['推论'],
  prevEn: ['corollary', 'corollaries', 'cor.', 'cor'],
);
const _defCat = (
  kind: 'def',
  zh: '定义',
  enLower: 'definition',
  enTitle: 'Definition',
  enPluralLower: 'definitions',
  enPluralTitle: 'Definitions',
  isEq: false,
  prevZh: ['定义'],
  prevEn: ['definition', 'definitions', 'def.', 'def'],
);
const _remCat = (
  kind: 'rem',
  zh: '注',
  enLower: 'remark',
  enTitle: 'Remark',
  enPluralLower: 'remarks',
  enPluralTitle: 'Remarks',
  isEq: false,
  prevZh: ['注'],
  prevEn: ['remark', 'remarks', 'rem.', 'rem'],
);
const _exCat = (
  kind: 'ex',
  zh: '例',
  enLower: 'example',
  enTitle: 'Example',
  enPluralLower: 'examples',
  enPluralTitle: 'Examples',
  isEq: false,
  prevZh: ['例题', '例'],
  prevEn: ['example', 'examples', 'ex.', 'ex'],
);
const _probCat = (
  kind: 'prob',
  zh: '习题',
  enLower: 'problem',
  enTitle: 'Problem',
  enPluralLower: 'problems',
  enPluralTitle: 'Problems',
  isEq: false,
  prevZh: ['习题', '练习', '题'],
  prevEn: ['problem', 'problems', 'exercise', 'exercises', 'prob.'],
);
const _figCat = (
  kind: 'fig',
  zh: '图',
  enLower: 'fig.',
  enTitle: 'Figure',
  enPluralLower: 'figs.',
  enPluralTitle: 'Figures',
  isEq: false,
  prevZh: ['图'],
  prevEn: ['figure', 'figures', 'fig.', 'figs.', 'fig'],
);
const _tabCat = (
  kind: 'tab',
  zh: '表',
  enLower: 'table',
  enTitle: 'Table',
  enPluralLower: 'tables',
  enPluralTitle: 'Tables',
  isEq: false,
  prevZh: ['表'],
  prevEn: ['table', 'tables', 'tab.'],
);
const _secCat = (
  kind: 'sec',
  zh: '节',
  enLower: 'section',
  enTitle: 'Section',
  enPluralLower: 'sections',
  enPluralTitle: 'Sections',
  isEq: false,
  prevZh: ['小节', '节'],
  prevEn: ['section', 'sections', 'sec.', 'secs.', 'sec'],
);
const _chCat = (
  kind: 'ch',
  zh: '章',
  enLower: 'chapter',
  enTitle: 'Chapter',
  enPluralLower: 'chapters',
  enPluralTitle: 'Chapters',
  isEq: false,
  prevZh: ['章'],
  prevEn: ['chapter', 'chapters', 'ch.', 'chap.'],
);
const _appCat = (
  kind: 'app',
  zh: '附录',
  enLower: 'appendix',
  enTitle: 'Appendix',
  enPluralLower: 'appendices',
  enPluralTitle: 'Appendices',
  isEq: false,
  prevZh: ['附录'],
  prevEn: ['appendix', 'appendices', 'app.'],
);
const _algCat = (
  kind: 'alg',
  zh: '算法',
  enLower: 'algorithm',
  enTitle: 'Algorithm',
  enPluralLower: 'algorithms',
  enPluralTitle: 'Algorithms',
  isEq: false,
  prevZh: ['算法'],
  prevEn: ['algorithm', 'algorithms', 'alg.'],
);
const _lstCat = (
  kind: 'lst',
  zh: '代码',
  enLower: 'listing',
  enTitle: 'Listing',
  enPluralLower: 'listings',
  enPluralTitle: 'Listings',
  isEq: false,
  prevZh: ['代码', '清单'],
  prevEn: ['listing', 'listings', 'lst.'],
);
const _itemCat = (
  kind: 'item',
  zh: '项',
  enLower: 'item',
  enTitle: 'Item',
  enPluralLower: 'items',
  enPluralTitle: 'Items',
  isEq: false,
  prevZh: ['项'],
  prevEn: ['item', 'items'],
);
const _stepCat = (
  kind: 'step',
  zh: '步骤',
  enLower: 'step',
  enTitle: 'Step',
  enPluralLower: 'steps',
  enPluralTitle: 'Steps',
  isEq: false,
  prevZh: ['步骤', '步'],
  prevEn: ['step', 'steps'],
);
const _caseCat = (
  kind: 'case',
  zh: '情形',
  enLower: 'case',
  enTitle: 'Case',
  enPluralLower: 'cases',
  enPluralTitle: 'Cases',
  isEq: false,
  prevZh: ['情形', '情况'],
  prevEn: ['case', 'cases'],
);
const _partCat = (
  kind: 'part',
  zh: '部分',
  enLower: 'part',
  enTitle: 'Part',
  enPluralLower: 'parts',
  enPluralTitle: 'Parts',
  isEq: false,
  prevZh: ['部分'],
  prevEn: ['part', 'parts'],
);

_Category? _categoryForPrefix(String prefix) => switch (prefix.toLowerCase()) {
  'eq' || 'eqn' || 'equ' => _eqCat,
  'thm' || 'theorem' => _thmCat,
  'lem' || 'lemma' => _lemCat,
  'prop' => _propCat,
  'cor' => _corCat,
  'def' || 'defn' => _defCat,
  'rem' => _remCat,
  'ex' || 'exa' => _exCat,
  'prob' => _probCat,
  'fig' || 'figure' => _figCat,
  'tab' || 'table' => _tabCat,
  'sec' || 'sect' || 'subsec' => _secCat,
  'ch' || 'chap' => _chCat,
  'app' => _appCat,
  'alg' || 'algo' => _algCat,
  'lst' => _lstCat,
  'item' => _itemCat,
  'step' => _stepCat,
  'case' => _caseCat,
  'part' => _partCat,
  _ => null,
};

String normalizeProseLatex(String source) =>
    _normalizeProseLatex(source, outerTags: const {}, depth: 0);

String _normalizeProseLatex(
  String source, {
  required Map<String, String> outerTags,
  required int depth,
}) {
  if (depth > 8 ||
      source.isEmpty ||
      (!source.contains(r'\') && !source.contains('~'))) {
    return source;
  }
  final protectedSpans = _collectProtectedSpans(source);
  final masked = _maskSpans(source, protectedSpans);
  final segments = scanMathSegments(masked);
  final localTags = _collectReferenceTags(source, masked, segments);
  final tags = outerTags.isEmpty
      ? localTags
      : localTags.isEmpty
          ? outerTags
          : {...outerTags, ...localTags};
  final docHasCjk = _cjk.hasMatch(source);

  final out = StringBuffer();
  final lastCloseBrace = source.lastIndexOf('}');
  var cursor = 0;
  var segIdx = 0;
  var subeqDepth = 0;
  while (segIdx < segments.length) {
    final seg = segments[segIdx];
    if (seg.end <= cursor) {
      segIdx++;
      continue;
    }
    if (seg.start > cursor) {
      if (subeqDepth > 0) {
        out.write(source.substring(cursor, seg.start));
      } else {
        // Check whether a prose wrapper (\url, \href, \footnote, \footnotetext)
        // starts in the prose gap before seg.start and spans into/across seg.
        final wrapper = _findSpanningProseWrapper(
          source,
          cursor,
          seg.start,
          lastCloseBrace: lastCloseBrace,
          protectedSpans: protectedSpans,
        );
        if (wrapper != null) {
          var endIdx = segIdx;
          var maxEnd = wrapper.end;
          var unsafe = false;
          while (endIdx < segments.length &&
              segments[endIdx].start < wrapper.end) {
            final inner = segments[endIdx];
            if (!wrapper.isLink && inner.math && inner.end > wrapper.end) {
              unsafe = true;
              break;
            }
            if (inner.end > maxEnd) maxEnd = inner.end;
            endIdx++;
          }
          if (!unsafe) {
            out.write(
              _rewriteProse(
                source.substring(cursor, wrapper.end),
                tags: tags,
                docHasCjk: docHasCjk,
                allowFootnotes: true,
                depth: depth,
                fullSource: source,
                sliceOffset: cursor,
              ),
            );
            if (maxEnd > wrapper.end) {
              out.write(
                _normalizeProseLatex(
                  source.substring(wrapper.end, maxEnd),
                  outerTags: tags,
                  depth: depth + 1,
                ),
              );
            }
            cursor = maxEnd;
            segIdx = endIdx;
            continue;
          }
        }
        out.write(
          _rewriteProse(
            source.substring(cursor, seg.start),
            tags: tags,
            docHasCjk: docHasCjk,
            allowFootnotes: true,
            depth: depth,
            fullSource: source,
            sliceOffset: cursor,
          ),
        );
      }
    }
    final emitStart = seg.start < cursor ? cursor : seg.start;
    final raw = source.substring(emitStart, seg.end);
    if (!seg.math) {
      if (raw.startsWith(r'\begin{subequations}') &&
          !raw.endsWith(r'\end{subequations}')) {
        subeqDepth++;
      } else if (raw == r'\end{subequations}' && subeqDepth > 0) {
        subeqDepth--;
      }
    }
    if (seg.start < cursor || !seg.math || _diagramEnvBegin.hasMatch(raw)) {
      out.write(raw);
    } else {
      out.write(
        _rewriteMathTextBoxes(
          raw,
          tags: tags,
          docHasCjk: docHasCjk,
          fullSource: source,
          sliceOffset: emitStart,
        ),
      );
    }
    cursor = seg.end;
    segIdx++;
  }
  if (cursor < source.length) {
    out.write(
      _rewriteProse(
        source.substring(cursor),
        tags: tags,
        docHasCjk: docHasCjk,
        allowFootnotes: true,
        depth: depth,
        fullSource: source,
        sliceOffset: cursor,
      ),
    );
  }
  return out.toString();
}

bool _isProtectedTrigger(String ch) =>
    ch == r'\' ||
    ch == '⟦' ||
    ch == preparedCodeSeparator ||
    ch == markdownTokenStart ||
    ch == tableCodeTokenStart ||
    ch == '`';

({int start, int end, bool isLink})? _findSpanningProseWrapper(
  String source,
  int start,
  int segStart, {
  required int lastCloseBrace,
  required List<_Span> protectedSpans,
}) {
  var i = start;
  while (i < segStart) {
    final ch = source[i];
    if (_isProtectedTrigger(ch)) {
      final skip = _skipLiteralToken(source, i, lastCloseBrace: lastCloseBrace);
      if (skip != null && skip > i) {
        i = skip;
        continue;
      }
    }
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null) {
        final name = cmd[1]!;
        if ((name == 'url' || name == 'href') &&
            !_overlapsProtected(i, cmd.end, protectedSpans)) {
          if (name == 'url') {
            final arg = _bracedArg(
              source,
              cmd.end,
              maxChars: _maxLiteralBraceChars,
              lastCloseBrace: lastCloseBrace,
              stopAtNewline: true,
            );
            if (arg != null && arg.end > segStart) {
              return (start: i, end: arg.end, isLink: true);
            }
          } else {
            final u = _bracedArg(
              source,
              cmd.end,
              maxChars: _maxLiteralBraceChars,
              lastCloseBrace: lastCloseBrace,
              stopAtNewline: true,
            );
            final label = u == null
                ? null
                : _bracedArg(
                    source,
                    u.end,
                    maxChars: _maxFootnoteChars,
                    lastCloseBrace: lastCloseBrace,
                  );
            if (label != null && label.end > segStart) {
              return (start: i, end: label.end, isLink: true);
            }
          }
        } else if (_citeCommands.contains(name) &&
            !_overlapsProtected(i, cmd.end, protectedSpans)) {
          var pos = cmd.end;
          if (pos < source.length && source[pos] == '*') pos++;
          final opt1 = _optionalArg(
            source,
            pos,
            maxChars: _maxOptionalArgChars,
            stopAtNewline: true,
          );
          if (opt1 != null) pos = opt1.end;
          final opt2 = opt1 == null
              ? null
              : _optionalArg(
                  source,
                  pos,
                  maxChars: _maxOptionalArgChars,
                  stopAtNewline: true,
                );
          if (opt2 != null) pos = opt2.end;
          final keysArg = _bracedArg(
            source,
            pos,
            maxChars: _maxLiteralBraceChars,
            lastCloseBrace: lastCloseBrace,
            stopAtNewline: true,
          );
          if (keysArg != null && keysArg.end > segStart) {
            return (start: i, end: keysArg.end, isLink: false);
          }
        } else if ((name == 'footnote' || name == 'footnotetext') &&
            !_overlapsProtected(i, cmd.end, protectedSpans)) {
          var pos = cmd.end;
          final opt = _optionalArg(
            source,
            pos,
            maxChars: 16,
            stopAtNewline: true,
          );
          if (opt == null || _digitsOnly.hasMatch(opt.body.trim())) {
            if (opt != null) pos = opt.end;
            final body = _bracedArg(
              source,
              pos,
              maxChars: _maxFootnoteChars,
              lastCloseBrace: lastCloseBrace,
            );
            if (body != null && body.end > segStart) {
              return (start: i, end: body.end, isLink: false);
            }
          }
        }
        i = cmd.end;
        continue;
      }
    }
    i++;
  }
  return null;
}

int? _verbEnd(String source, int end) {
  var i = end;
  if (i < source.length && source[i] == '*') i++;
  if (i >= source.length) return null;
  final delim = source[i];
  if (delim == '\n' || delim == '\r') return null;
  if (i == end && _asciiLetter.hasMatch(delim)) return null;
  final nextLf = source.indexOf('\n', i + 1);
  final nextCr = source.indexOf('\r', i + 1);
  final lineEnd = nextLf != -1 && nextCr != -1
      ? (nextLf < nextCr ? nextLf : nextCr)
      : (nextLf != -1 ? nextLf : nextCr);
  final close = source.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

({String body, int end})? _bracedArg(
  String source,
  int start, {
  int? maxChars,
  int? lastCloseBrace,
  bool stopAtNewline = false,
}) {
  while (start < source.length) {
    final ch = source[start];
    if (stopAtNewline) {
      if (ch != ' ' && ch != '\t') break;
    } else if (!_whitespace.hasMatch(ch)) {
      break;
    }
    start++;
  }
  if (start >= source.length || source[start] != '{') return null;
  if (lastCloseBrace != null && start >= lastCloseBrace) return null;
  final limit = maxChars == null
      ? source.length
      : (start + maxChars + 2).clamp(0, source.length);
  var depth = 1;
  for (var i = start + 1; i < limit; i++) {
    final ch = source[i];
    if (stopAtNewline && (ch == '\n' || ch == '\r')) return null;
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          i = stop - 1;
          continue;
        }
      }
      i++;
      continue;
    }
    if (ch == '{') {
      depth++;
    } else if (ch == '}' && --depth == 0) {
      return (body: source.substring(start + 1, i), end: i + 1);
    }
  }
  return null;
}

({String body, int end})? _optionalArg(
  String source,
  int start, {
  int maxChars = _maxOptionalArgChars,
  bool stopAtNewline = false,
}) {
  while (start < source.length) {
    final ch = source[start];
    if (stopAtNewline) {
      if (ch != ' ' && ch != '\t') break;
    } else if (!_whitespace.hasMatch(ch)) {
      break;
    }
    start++;
  }
  if (start >= source.length || source[start] != '[') return null;
  final limit = (start + maxChars + 2).clamp(0, source.length);
  var bracketDepth = 1;
  var braceDepth = 0;
  for (var i = start + 1; i < limit; i++) {
    final ch = source[i];
    if (stopAtNewline && (ch == '\n' || ch == '\r')) return null;
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          i = stop - 1;
          continue;
        }
      }
      i++;
      continue;
    }
    if (ch == '{') {
      braceDepth++;
    } else if (ch == '}' && braceDepth > 0) {
      braceDepth--;
    } else if (braceDepth == 0) {
      if (ch == '[') {
        bracketDepth++;
      } else if (ch == ']' && --bracketDepth == 0) {
        return (body: source.substring(start + 1, i), end: i + 1);
      }
    }
  }
  return null;
}

int _matrixEnd(String text, int start) {
  var end = start + 1;
  var depth = 1;
  var quoted = false;
  var escaped = false;
  while (end < text.length && depth > 0) {
    final value = text[end++];
    if (quoted) {
      if (escaped) {
        escaped = false;
      } else if (value == r'\') {
        escaped = true;
      } else if (value == '"') {
        quoted = false;
      }
      continue;
    }
    if (value == '"') {
      quoted = true;
    } else if (value == '⟦') {
      depth++;
    } else if (value == '⟧') {
      depth--;
    }
  }
  return end;
}

int _skipBacktickSpan(String source, int i) {
  var len = 0;
  while (i + len < source.length && source[i + len] == '`') {
    len++;
  }
  final stopOnBlank = len < 3;
  var j = i + len;
  while (j < source.length) {
    final ch = source[j];
    if (stopOnBlank && (ch == '\n' || ch == '\r')) {
      var k = j + (ch == '\r' && j + 1 < source.length && source[j + 1] == '\n' ? 2 : 1);
      while (k < source.length && (source[k] == ' ' || source[k] == '\t')) {
        k++;
      }
      if (k < source.length && (source[k] == '\n' || source[k] == '\r')) {
        return i + len;
      }
      j = k;
      continue;
    }
    if (ch == '`') {
      var closeLen = 0;
      while (j + closeLen < source.length && source[j + closeLen] == '`') {
        closeLen++;
      }
      if (closeLen == len) return j + closeLen;
      j += closeLen;
      continue;
    }
    j++;
  }
  return i + len;
}

int? _skipBareUrl(String text, int i) {
  if (i > 0 && _asciiLetter.hasMatch(text[i - 1])) return null;
  if (_bareUrlPrefix.matchAsPrefix(text, i) == null) return null;
  var j = i;
  while (j < text.length) {
    final ch = text[j];
    if (_whitespace.hasMatch(ch) ||
        '<>"\'{}`|\\^'.contains(ch) ||
        _cjk.hasMatch(ch)) {
      break;
    }
    j++;
  }
  return j > i ? j : null;
}

int? _skipPlaceholder(String source, int i) {
  final ch = source[i];
  if (ch == markdownTokenStart) {
    if (source.startsWith('$markdownTokenStart\uFDD1', i)) return i + 2;
    return _markdownTokenPattern.matchAsPrefix(source, i)?.end;
  }
  if (ch == tableCodeTokenStart) {
    if (source.startsWith('$tableCodeTokenStart\u2421', i)) return i + 2;
    return _tableCodeTokenPattern.matchAsPrefix(source, i)?.end;
  }
  if (ch == preparedCodeSeparator && source.startsWith(preparedCodeOpen, i)) {
    var j = i + preparedCodeOpen.length;
    while (j < source.length) {
      if (source[j] == preparedCodeSeparator) {
        if (j + 1 < source.length &&
            source[j + 1] == preparedCodeSeparator) {
          j += 2;
          continue;
        }
        if (source.startsWith(preparedCodeClose, j)) {
          return j + preparedCodeClose.length;
        }
      }
      j++;
    }
    return source.length;
  }
  return null;
}

int? _skipLiteralToken(String source, int i, {int? lastCloseBrace}) {
  final ch = source[i];
  final placeholderEnd = _skipPlaceholder(source, i);
  if (placeholderEnd != null) return placeholderEnd;
  if (ch == '`') {
    return _skipBacktickSpan(source, i);
  }
  if (ch == '⟦') {
    return _matrixEnd(source, i);
  }
  if (ch == r'\') {
    final cmd = _commandPattern.matchAsPrefix(source, i);
    if (cmd == null) return null;
    final name = cmd[1]!;
    if (name == 'verb') {
      return _verbEnd(source, cmd.end);
    }
    if (name == 'texttt' || name == 'mathtt') {
      final arg = _bracedArg(
        source,
        cmd.end,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
      );
      return arg?.end;
    }
    if (name == 'begin') {
      final verbEnv = _verbatimBegin.matchAsPrefix(source, i);
      if (verbEnv != null) {
        final envName = verbEnv[1]!;
        final closeTag = '\\end{$envName}';
        final end = source.indexOf(closeTag, verbEnv.end);
        return end >= 0 ? end + closeTag.length : source.length;
      }
    }
  }
  return null;
}

List<_Span> _collectProtectedSpans(String source) {
  final spans = <_Span>[];
  final lastCloseBrace = source.lastIndexOf('}');
  var i = 0;
  while (i < source.length) {
    final ch = source[i];
    if (_isProtectedTrigger(ch)) {
      final end = _skipLiteralToken(source, i, lastCloseBrace: lastCloseBrace);
      if (end != null && end > i) {
        spans.add((start: i, end: end));
        i = end;
        continue;
      }
      if (ch == r'\' && i + 1 < source.length && source[i + 1] == r'\') {
        i += 2;
        continue;
      }
    }
    i++;
  }
  return spans;
}

String _maskSpans(String source, List<_Span> spans) {
  if (spans.isEmpty) return source;
  final out = StringBuffer();
  var cursor = 0;
  for (final span in spans) {
    if (span.start > cursor) out.write(source.substring(cursor, span.start));
    for (var i = span.start; i < span.end; i++) {
      final ch = source[i];
      out.write(ch == '\n' || ch == '\r' ? ch : 'x');
    }
    cursor = span.end;
  }
  if (cursor < source.length) out.write(source.substring(cursor));
  return out.toString();
}

String _cleanTagText(String raw) {
  var s = raw.trim();
  while (true) {
    final m = _tagWrapper.firstMatch(s);
    if (m != null) {
      s = m[1]!.trim();
      continue;
    }
    if (s.length >= 2 && s.startsWith('(') && s.endsWith(')')) {
      var depth = 0;
      var wrapsAll = true;
      for (var i = 0; i < s.length; i++) {
        if (s[i] == '(') depth++;
        if (s[i] == ')') depth--;
        if (depth == 0 && i < s.length - 1) {
          wrapsAll = false;
          break;
        }
      }
      if (wrapsAll && depth == 0) {
        s = s.substring(1, s.length - 1).trim();
        continue;
      }
    }
    break;
  }
  return s;
}

bool _overlapsProtected(int start, int end, List<_Span> spans) {
  for (final span in spans) {
    if (span.end <= start) continue;
    if (span.start >= end) break;
    return true;
  }
  return false;
}

({int start, int end}) _stripOuterMathDelims(String raw) {
  var start = 0;
  var end = raw.length;
  for (final (open, close) in const [
    (r'\[', r'\]'),
    (r'$$', r'$$'),
    (r'\(', r'\)'),
    (r'$', r'$'),
  ]) {
    if (end - start >= open.length + close.length &&
        raw.startsWith(open, start) &&
        raw.endsWith(close)) {
      start += open.length;
      end -= close.length;
      break;
    }
  }
  return (start: start, end: end);
}

bool _isTableKey(String key) {
  final prefix = _prefixedKey.firstMatch(key)?[1];
  return prefix != null && _categoryForPrefix(prefix)?.kind == 'tab';
}

Map<String, String> _collectReferenceTags(
  String source,
  String masked,
  List<MathSegment> segments,
) {
  final tags = <String, String>{};
  for (final seg in segments) {
    if (!seg.math) continue;
    final maskedRaw = masked.substring(seg.start, seg.end);
    if (!maskedRaw.contains(r'\label')) continue;
    if (maskedRaw.startsWith(r'\begin{table')) {
      final ref = explicitTableReference(maskedRaw);
      if (ref != null && _isValidKey(ref.key) && _isTableKey(ref.key)) {
        tags.putIfAbsent(ref.key, () => ref.number);
      }
      continue;
    }
    if (!maskedRaw.contains(r'\tag')) continue;
    if (_diagramEnvBegin.hasMatch(maskedRaw)) continue;
    final raw = source.substring(seg.start, seg.end);
    final inner = _stripOuterMathDelims(raw);
    var bodyStart = inner.start;
    var bodyEnd = inner.end;
    while (bodyStart < bodyEnd && _whitespace.hasMatch(maskedRaw[bodyStart])) {
      bodyStart++;
    }
    var trimmedEnd = bodyEnd;
    while (trimmedEnd > bodyStart &&
        _whitespace.hasMatch(maskedRaw[trimmedEnd - 1])) {
      trimmedEnd--;
    }
    String? envName;
    final envMatch = _mathEnvBegin.matchAsPrefix(maskedRaw, bodyStart);
    if (envMatch != null) {
      final candidate = envMatch[1]!;
      final closeTag = '\\end{$candidate}';
      if (trimmedEnd - envMatch.end >= closeTag.length &&
          maskedRaw.substring(trimmedEnd - closeTag.length, trimmedEnd) ==
              closeTag) {
        envName = candidate;
        bodyStart = envMatch.end;
        bodyEnd = trimmedEnd - closeTag.length;
      }
    }
    final body = raw.substring(bodyStart, bodyEnd);
    final maskedBody = maskedRaw.substring(bodyStart, bodyEnd);

    void scanRow(int rowStart, int end) {
      final maskedRow = maskedBody.substring(rowStart, end);
      if (!maskedRow.contains(r'\tag') || !maskedRow.contains(r'\label')) return;
      final row = body.substring(rowStart, end);
      String? tagText;
      final labels = <String>[];
      var i = 0;
      while (i < maskedRow.length) {
        final ch = maskedRow[i];
        if (ch == '%') {
          final nl = maskedRow.indexOf('\n', i + 1);
          i = nl < 0 ? maskedRow.length : nl + 1;
          continue;
        }
        if (ch != r'\') {
          i++;
          continue;
        }
        final cmd = _commandPattern.matchAsPrefix(maskedRow, i);
        if (cmd == null) {
          i++;
          continue;
        }
        final name = cmd[1]!;
        if (name == 'tag') {
          var pos = cmd.end;
          if (pos < maskedRow.length && maskedRow[pos] == '*') pos++;
          final arg = _bracedArg(
            row,
            pos,
            maxChars: _maxKeyArgChars,
          );
          if (arg != null) {
            final cleaned = _cleanTagText(arg.body);
            if (cleaned.isNotEmpty) tagText = cleaned;
            i = arg.end;
            continue;
          }
        }
        if (name == 'label') {
          final arg = _bracedArg(
            row,
            cmd.end,
            maxChars: _maxKeyArgChars,
            stopAtNewline: true,
          );
          if (arg != null) {
            final key = arg.body.trim();
            if (_isValidKey(key)) labels.add(key);
            i = arg.end;
            continue;
          }
        }
        i = cmd.end;
      }
      if (tagText != null) {
        // First definition wins deterministically on duplicate labels.
        for (final key in labels) {
          tags.putIfAbsent(key, () => tagText!);
        }
      }
    }

    if (envName == 'equation' || envName == 'equation*') {
      scanRow(0, body.length);
      continue;
    }

    var braceDepth = 0;
    var innerEnvDepth = 0;
    var rowStart = 0;
    var i = 0;
    while (i < maskedBody.length) {
      final ch = maskedBody[i];
      if (ch == '%') {
        final nl = maskedBody.indexOf('\n', i + 1);
        i = nl < 0 ? maskedBody.length : nl + 1;
        continue;
      }
      if (ch == r'\') {
        if (i + 1 < maskedBody.length &&
            maskedBody[i + 1] == r'\' &&
            braceDepth == 0 &&
            innerEnvDepth == 0) {
          scanRow(rowStart, i);
          i += 2;
          rowStart = i;
          continue;
        }
        final envTok = _anyEnvToken.matchAsPrefix(maskedBody, i);
        if (envTok != null) {
          if (envTok[1] == 'begin') {
            innerEnvDepth++;
          } else if (innerEnvDepth > 0) {
            innerEnvDepth--;
          }
          i = envTok.end;
          continue;
        }
        i += 2;
        continue;
      }
      if (ch == '{') {
        braceDepth++;
      } else if (ch == '}' && braceDepth > 0) {
        braceDepth--;
      }
      i++;
    }
    scanRow(rowStart, body.length);
  }
  return tags;
}

bool _isValidKey(String key) =>
    key.isNotEmpty && _validKey.hasMatch(key) && !key.endsWith(':');

bool _isValidKeyList(List<String> keys) =>
    keys.isNotEmpty && keys.every(_isValidKey);

String _rewriteMathTextBoxes(
  String raw, {
  required Map<String, String> tags,
  required bool docHasCjk,
  required String fullSource,
  required int sliceOffset,
}) {
  if (!raw.contains(r'\') && !raw.contains('~')) return raw;
  final lastCloseBrace = raw.lastIndexOf('}');
  final out = StringBuffer();
  var i = 0;
  while (i < raw.length) {
    if (raw[i] != r'\') {
      out.write(raw[i++]);
      continue;
    }
    final cmd = _commandPattern.matchAsPrefix(raw, i);
    if (cmd == null) {
      out.write(raw[i++]);
      continue;
    }
    final name = cmd[1]!;
    if (name == 'verb') {
      final stop = _verbEnd(raw, cmd.end);
      if (stop != null) {
        out.write(raw.substring(i, stop));
        i = stop;
        continue;
      }
    }
    if (name == 'texttt' || name == 'mathtt') {
      final arg = _bracedArg(
        raw,
        cmd.end,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
      );
      if (arg != null) {
        out.write(raw.substring(i, arg.end));
        i = arg.end;
        continue;
      }
    }
    if (_textBoxCommands.contains(name)) {
      final arg = _bracedArg(
        raw,
        cmd.end,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
      );
      if (arg != null) {
        final braceStart = raw.indexOf('{', cmd.end);
        final rewritten = _rewriteProse(
          arg.body,
          tags: tags,
          docHasCjk: docHasCjk,
          allowFootnotes: false,
          depth: 0,
          fullSource: fullSource,
          sliceOffset: sliceOffset + braceStart + 1,
        );
        if (rewritten == arg.body) {
          out.write(raw.substring(i, arg.end));
        } else {
          out.write(raw.substring(i, braceStart + 1));
          out.write(rewritten);
          out.write('}');
        }
        i = arg.end;
        continue;
      }
    }
    out.write(cmd[0]);
    i = cmd.end;
  }
  return out.toString();
}

bool _trimmedEndsWithDi(String prevText) {
  var end = prevText.length;
  while (end > 0 &&
      (prevText[end - 1] == ' ' ||
          prevText[end - 1] == '\t' ||
          prevText[end - 1] == '~')) {
    end--;
  }
  return end > 0 && prevText[end - 1] == '第';
}

String _resolveSingleRef(
  String key,
  Map<String, String> tags, {
  required bool withCategory,
  required bool titleCase,
  required bool hasCjk,
  required String prevText,
  required bool wrapEq,
}) {
  final tagLabel = tags[key];
  final pref = _prefixedKey.firstMatch(key);
  final cat = pref == null ? null : _categoryForPrefix(pref[1]!);
  final label = tagLabel ?? pref?[2] ?? key;

  if (!withCategory) {
    return wrapEq ? '($label)' : label;
  }
  final effectiveIsEq = wrapEq || (cat?.isEq ?? false);
  final displayLabel = effectiveIsEq ? '($label)' : label;
  if (cat == null) return displayLabel;
  if (_precededByCategory(prevText, cat)) {
    return displayLabel;
  }
  if (hasCjk) {
    if ((cat.kind == 'sec' || cat.kind == 'ch') &&
        _sectionNumber.hasMatch(label)) {
      return _trimmedEndsWithDi(prevText)
          ? '$label ${cat.zh}'
          : '第 $label ${cat.zh}';
    }
    return '${cat.zh} $displayLabel';
  }
  final noun = titleCase ? cat.enTitle : cat.enLower;
  return '$noun $displayLabel';
}

String _resolveMultiRef(
  List<String> keys,
  Map<String, String> tags, {
  required bool titleCase,
  required bool hasCjk,
  required String prevText,
  bool range = false,
}) {
  if (keys.length == 1) {
    return _resolveSingleRef(
      keys.single,
      tags,
      withCategory: true,
      titleCase: titleCase,
      hasCjk: hasCjk,
      prevText: prevText,
      wrapEq: false,
    );
  }
  final parsed = keys.map((k) {
    final pref = _prefixedKey.firstMatch(k);
    final cat = pref == null ? null : _categoryForPrefix(pref[1]!);
    final label = tags[k] ?? pref?[2] ?? k;
    return (key: k, cat: cat, label: label);
  }).toList();
  final firstCat = parsed.first.cat;
  final sameCat = firstCat != null &&
      parsed.every((p) => p.cat?.kind == firstCat.kind);
  if (sameCat) {
    final labels = [
      for (final p in parsed) firstCat.isEq ? '(${p.label})' : p.label,
    ];
    final separator = range ? (hasCjk ? '至' : '–') : (hasCjk ? '、' : ', ');
    final joined = labels.join(separator);
    if (_precededByCategory(prevText, firstCat)) {
      return joined;
    }
    if (hasCjk) {
      if ((firstCat.kind == 'sec' || firstCat.kind == 'ch') &&
          parsed.every((p) => _sectionNumber.hasMatch(p.label))) {
        return _trimmedEndsWithDi(prevText)
            ? '$joined ${firstCat.zh}'
            : '第 $joined ${firstCat.zh}';
      }
      return '${firstCat.zh} $joined';
    }
    final noun = titleCase ? firstCat.enPluralTitle : firstCat.enPluralLower;
    return '$noun $joined';
  }
  return [
    for (var i = 0; i < keys.length; i++)
      _resolveSingleRef(
        keys[i],
        tags,
        withCategory: true,
        titleCase: i == 0 && titleCase,
        hasCjk: hasCjk,
        prevText: i == 0 ? prevText : '',
        wrapEq: false,
      ),
  ].join(hasCjk ? '、' : ', ');
}

bool _precededByCategory(String prevText, _Category cat) {
  var end = prevText.length;
  while (end > 0 &&
      (prevText[end - 1] == ' ' ||
          prevText[end - 1] == '\t' ||
          prevText[end - 1] == '~')) {
    end--;
  }
  if (end == 0) return false;
  final trimmed = prevText.substring(0, end);
  for (final zh in cat.prevZh) {
    if (trimmed.endsWith(zh)) return true;
  }
  final lower = trimmed.toLowerCase();
  for (final en in cat.prevEn) {
    if (lower.endsWith(en)) {
      final start = lower.length - en.length;
      if (start == 0 || !_asciiLetter.hasMatch(lower[start - 1])) {
        return true;
      }
    }
  }
  return false;
}

bool _isPathTilde(String s, int i) {
  if (i > 0 &&
      !_whitespace.hasMatch(s[i - 1]) &&
      !'([{"\':：，；'.contains(s[i - 1])) {
    return false;
  }
  var j = i + 1;
  while (j < s.length && _pathNameChar.hasMatch(s[j])) {
    j++;
  }
  return j < s.length && (s[j] == '/' || s[j] == r'\');
}

bool _precededByNumericInlineMath(String doc, int di) {
  // Match $<digits/dots>$ immediately ending at di - 1 (e.g. $5$~kg).
  if (di < 3 || doc[di - 1] != r'$') return false;
  var k = di - 2;
  var hasDigit = false;
  while (k >= 0 && (_asciiDigit.hasMatch(doc[k]) || doc[k] == '.')) {
    if (_asciiDigit.hasMatch(doc[k])) hasDigit = true;
    k--;
  }
  return hasDigit && k >= 0 && doc[k] == r'$';
}

bool _isTieTilde(
  String text,
  int i, {
  required String doc,
  required int sliceOffset,
  required String outTail,
}) {
  final di = sliceOffset + i;
  if ((di > 0 && doc[di - 1] == '~') ||
      (di + 1 < doc.length && doc[di + 1] == '~')) {
    return false;
  }
  // Odd number of preceding backslashes escapes ~; even (e.g. \\~a) does not.
  var bsCount = 0;
  for (var k = di - 1; k >= 0 && doc[k] == r'\'; k--) {
    bsCount++;
  }
  if (bsCount.isOdd) return false;
  if (_isPathTilde(doc, di)) return false;

  // 1. Followed by optional horizontal whitespace and a TeX control word or \( / \[.
  if (_tieCommandAhead.matchAsPrefix(doc, di + 1) != null) {
    return true;
  }
  final prev = i > 0
      ? text[i - 1]
      : (di > 0 ? doc[di - 1] : '');
  final next = i + 1 < text.length
      ? text[i + 1]
      : (di + 1 < doc.length ? doc[di + 1] : '');
  final prevExpanded = outTail.isEmpty ? '' : outTail[outTail.length - 1];
  if ((prev.isEmpty && prevExpanded.isEmpty) || next.isEmpty) return false;

  // 1b. Zero-arg prose symbol or logo immediately before ~ (e.g. \S~3.2, \LaTeX~2).
  if (_tieAfterSymbol.hasMatch(next)) {
    if (prevExpanded.isNotEmpty && _proseSymbolsSet.contains(prevExpanded)) {
      return true;
    }
    if (i > 0 &&
        text[i - 1] != ' ' &&
        _proseLogos.any((logo) => outTail.endsWith(logo))) {
      return true;
    }
  }

  // 2. At least one side is CJK and the other is CJK/word/digit/paren/§/¶/$.
  final prevCjk = prev.isNotEmpty && _cjk.hasMatch(prev);
  final nextCjk = _cjk.hasMatch(next);
  if ((prevCjk && _tieSideOk.hasMatch(next)) ||
      (nextCjk && prev.isNotEmpty && _tieSideOk.hasMatch(prev))) {
    return true;
  }

  // 2b. Chained CJK~<number>~<unit> (e.g. 约~5~m, 约~5~μm) or $<number>$~<unit>.
  if (_tieUnitStart.hasMatch(next)) {
    if (prev.isNotEmpty && _asciiDigit.hasMatch(prev)) {
      var k = di - 1;
      while (k >= 0 && (_asciiDigit.hasMatch(doc[k]) || doc[k] == '.')) {
        k--;
      }
      if (k >= 1 && doc[k] == '~' && _cjk.hasMatch(doc[k - 1])) {
        return true;
      }
    } else if (prev == r'$' && _precededByNumericInlineMath(doc, di)) {
      return true;
    }
  }

  // 3. English abbreviation period before ~ (e.g. Fig.~1, Eq.~$1$, Fig.~\(x\)).
  if (prev == '.' &&
      di >= 2 &&
      _asciiLetter.hasMatch(doc[di - 2]) &&
      _tieAbbrNext.hasMatch(next)) {
    return true;
  }

  // 4. English academic noun before ~ (e.g. Theorem~2.1, Theorem~$2$).
  if (_tieNounNext.hasMatch(next) &&
      _academicNoun.hasMatch(doc.substring((di - 16).clamp(0, di), di))) {
    return true;
  }
  return false;
}

class _TailBuffer {
  final List<String> _chunks = [];
  String _tail = '';
  bool _lineHasChars = false;
  bool _lineHasNonSpace = false;

  void write(String s) {
    if (s.isEmpty) return;
    _chunks.add(s);
    final combined = _tail.length >= 32
        ? (_tail.substring(_tail.length - 32) + s)
        : (_tail + s);
    _tail = combined.length > 32
        ? combined.substring(combined.length - 32)
        : combined;
    final nl = s.lastIndexOf('\n');
    if (nl >= 0) {
      final after = s.substring(nl + 1);
      _lineHasChars = after.isNotEmpty;
      _lineHasNonSpace = after.trim().isNotEmpty;
    } else {
      _lineHasChars = true;
      if (s.trim().isNotEmpty) _lineHasNonSpace = true;
    }
  }

  String get tail => _tail;

  void dropLineOnlySpaces() {
    if (!_lineHasChars || _lineHasNonSpace) return;
    while (_chunks.isNotEmpty) {
      final last = _chunks.last;
      final nl = last.lastIndexOf('\n');
      if (nl >= 0) {
        _chunks[_chunks.length - 1] = last.substring(0, nl + 1);
        break;
      }
      _chunks.removeLast();
    }
    _lineHasChars = false;
    _lineHasNonSpace = false;
    _tail = '';
    for (var idx = _chunks.length - 1; idx >= 0 && _tail.length < 32; idx--) {
      _tail = _chunks[idx] + _tail;
    }
    if (_tail.length > 32) {
      _tail = _tail.substring(_tail.length - 32);
    }
  }

  @override
  String toString() => _chunks.join();
}

String _rewriteProse(
  String text, {
  required Map<String, String> tags,
  required bool docHasCjk,
  required bool allowFootnotes,
  required int depth,
  String? fullSource,
  int sliceOffset = 0,
}) {
  if (depth > 8 || (!text.contains(r'\') && !text.contains('~'))) return text;
  final doc = fullSource ?? text;
  final lastCloseBrace = text.lastIndexOf('}');
  final out = _TailBuffer();
  var i = 0;

  bool lineHasCjkAt(int pos) {
    final docPos = sliceOffset + pos;
    final ls = doc.lastIndexOf('\n', docPos > 0 ? docPos - 1 : 0);
    final le = doc.indexOf('\n', docPos);
    final line = doc.substring(ls < 0 ? 0 : ls + 1, le < 0 ? doc.length : le);
    if (_cjk.hasMatch(line)) return true;
    return docHasCjk && !_lineStartsAscii.hasMatch(line);
  }

  while (i < text.length) {
    final ch = text[i];
    if (_isProtectedTrigger(ch)) {
      final skip = _skipLiteralToken(text, i, lastCloseBrace: lastCloseBrace);
      if (skip != null && skip > i) {
        out.write(text.substring(i, skip));
        i = skip;
        continue;
      }
    }
    if (ch == 'h' || ch == 'H' || ch == 'f' || ch == 'F' || ch == 'm' || ch == 'M' || ch == 'w' || ch == 'W') {
      final urlEnd = _skipBareUrl(text, i);
      if (urlEnd != null) {
        out.write(text.substring(i, urlEnd));
        i = urlEnd;
        continue;
      }
    }
    if (ch == '~') {
      out.write(
        _isTieTilde(
          text,
          i,
          doc: doc,
          sliceOffset: sliceOffset,
          outTail: out.tail,
        )
            ? ' '
            : '~',
      );
      i++;
      continue;
    }
    if (ch != r'\') {
      out.write(ch);
      i++;
      continue;
    }
    final cmd = _commandPattern.matchAsPrefix(text, i);
    if (cmd == null) {
      out.write(ch);
      i++;
      continue;
    }
    final name = cmd[1]!;
    final end = cmd.end;

    // Zero-arg prose logos and symbols.
    final zero = _zeroArgProseMacros[name];
    if (zero != null) {
      out.write(zero);
      var next = end;
      if (next + 1 < text.length && text[next] == '{' && text[next + 1] == '}') {
        next += 2;
      }
      i = next;
      continue;
    }

    // Metadata labels in prose.
    if (name == 'label' || name == 'index') {
      final arg = _bracedArg(
        text,
        end,
        maxChars: _maxKeyArgChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      if (arg != null && _isValidKey(arg.body.trim())) {
        if (arg.end < text.length &&
            (text[arg.end] == '\n' || text[arg.end] == '\r')) {
          out.dropLineOnlySpaces();
        }
        i = arg.end;
        continue;
      }
    }

    // A range needs two single keys of the same kind. Do not turn
    // mismatched endpoints or lists into a plausible-looking interval.
    if (name == 'crefrange' || name == 'Crefrange') {
      final pos = end < text.length && text[end] == '*' ? end + 1 : end;
      ({String body, int end})? endpoint(int at) => _bracedArg(
        text,
        at,
        maxChars: _maxKeyArgChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      final left = endpoint(pos);
      final right = left == null ? null : endpoint(left.end);
      if (left != null && right != null) {
        final keys = [left.body.trim(), right.body.trim()];
        String? kind(String key) {
          final prefix = _prefixedKey.firstMatch(key)?[1];
          return prefix == null ? null : _categoryForPrefix(prefix)?.kind;
        }
        final first = kind(keys.first);
        if (_isValidKeyList(keys) && first != null && first == kind(keys.last)) {
          out.write(_resolveMultiRef(
            keys,
            tags,
            titleCase: name == 'Crefrange',
            hasCjk: lineHasCjkAt(i),
            prevText: out.tail,
            range: true,
          ));
        } else {
          out.write(text.substring(i, right.end));
        }
        i = right.end;
        continue;
      }
    }

    // Cross-references.
    if (name == 'eqref' ||
        name == 'ref' ||
        name == 'pageref' ||
        name == 'autoref' ||
        name == 'nameref' ||
        name == 'cref' ||
        name == 'Cref') {
      var pos = end;
      if (name != 'eqref' && pos < text.length && text[pos] == '*') pos++;
      final arg = _bracedArg(
        text,
        pos,
        maxChars: _maxKeyArgChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      if (arg != null) {
        final rawKeys = arg.body.split(',').map((s) => s.trim()).toList();
        final isMultiAllowed = name == 'cref' || name == 'Cref';
        if (_isValidKeyList(rawKeys) && (isMultiAllowed || rawKeys.length == 1)) {
          final hasCjk = lineHasCjkAt(i);
          final prev = out.tail;
          // A printed table number is neither a page nor a title.
          final ignoreTableNumber = (name == 'pageref' || name == 'nameref') &&
              _isTableKey(rawKeys.first);
          final String rendered;
          if (name == 'eqref') {
            rendered = _resolveSingleRef(
              rawKeys.single,
              tags,
              withCategory: false,
              titleCase: false,
              hasCjk: hasCjk,
              prevText: prev,
              wrapEq: true,
            );
          } else if (name == 'ref' || name == 'pageref') {
            rendered = _resolveSingleRef(
              rawKeys.single,
              ignoreTableNumber ? const {} : tags,
              withCategory: false,
              titleCase: false,
              hasCjk: hasCjk,
              prevText: prev,
              wrapEq: false,
            );
          } else if (name == 'autoref' || name == 'nameref') {
            rendered = _resolveSingleRef(
              rawKeys.single,
              ignoreTableNumber ? const {} : tags,
              withCategory: true,
              titleCase: true,
              hasCjk: hasCjk,
              prevText: prev,
              wrapEq: false,
            );
          } else {
            rendered = _resolveMultiRef(
              rawKeys,
              tags,
              titleCase: name == 'Cref',
              hasCjk: hasCjk,
              prevText: prev,
            );
          }
          out.write(rendered);
          i = arg.end;
          continue;
        }
        out.write(text.substring(i, arg.end));
        i = arg.end;
        continue;
      }
    }

    // Citations.
    if (name == 'nocite') {
      final arg = _bracedArg(
        text,
        end,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      if (arg != null &&
          _isValidKeyList(arg.body.split(',').map((s) => s.trim()).toList())) {
        if (arg.end < text.length &&
            (text[arg.end] == '\n' || text[arg.end] == '\r')) {
          out.dropLineOnlySpaces();
        }
        i = arg.end;
        continue;
      }
    }
    if (_citeCommands.contains(name)) {
      var pos = end;
      if (pos < text.length && text[pos] == '*') pos++;
      final opt1 = _optionalArg(
        text,
        pos,
        maxChars: _maxOptionalArgChars,
        stopAtNewline: true,
      );
      if (opt1 != null) pos = opt1.end;
      final opt2 = opt1 == null
          ? null
          : _optionalArg(
              text,
              pos,
              maxChars: _maxOptionalArgChars,
              stopAtNewline: true,
            );
      if (opt2 != null) pos = opt2.end;
      final keysArg = _bracedArg(
        text,
        pos,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      if (keysArg != null) {
        final keys = keysArg.body.split(',').map((s) => s.trim()).toList();
        if (_isValidKeyList(keys)) {
          final keyList = keys.join(', ');
          if (opt1 == null) {
            out.write('[$keyList]');
          } else if (opt2 == null) {
            final post = _rewriteProse(
              opt1.body.trim(),
              tags: tags,
              docHasCjk: docHasCjk,
              allowFootnotes: false,
              depth: depth + 1,
            );
            out.write(post.isEmpty ? '[$keyList]' : '[$keyList, $post]');
          } else {
            final pre = _rewriteProse(
              opt1.body.trim(),
              tags: tags,
              docHasCjk: docHasCjk,
              allowFootnotes: false,
              depth: depth + 1,
            );
            final post = _rewriteProse(
              opt2.body.trim(),
              tags: tags,
              docHasCjk: docHasCjk,
              allowFootnotes: false,
              depth: depth + 1,
            );
            final prefix = pre.isEmpty ? keyList : '$pre $keyList';
            out.write(post.isEmpty ? '[$prefix]' : '[$prefix, $post]');
          }
          i = keysArg.end;
          continue;
        }
        out.write(text.substring(i, keysArg.end));
        i = keysArg.end;
        continue;
      }
    }

    // Footnotes.
    if (allowFootnotes && (name == 'footnote' || name == 'footnotetext')) {
      var pos = end;
      final opt = _optionalArg(
        text,
        pos,
        maxChars: 16,
        stopAtNewline: true,
      );
      if (opt != null) {
        if (!_digitsOnly.hasMatch(opt.body.trim())) {
          final skipBody = _bracedArg(
            text,
            opt.end,
            maxChars: _maxFootnoteChars,
            lastCloseBrace: lastCloseBrace,
          );
          final fallbackEnd = skipBody?.end ?? opt.end;
          out.write(text.substring(i, fallbackEnd));
          i = fallbackEnd;
          continue;
        }
        pos = opt.end;
      }
      final bodyArg = _bracedArg(
        text,
        pos,
        maxChars: _maxFootnoteChars,
        lastCloseBrace: lastCloseBrace,
      );
      if (bodyArg != null && bodyArg.body.trim().isNotEmpty) {
        var cleaned = _normalizeProseLatex(
          bodyArg.body.trim(),
          outerTags: tags,
          depth: depth + 1,
        );
        final prev = out.tail;
        final prevLast = prev.isNotEmpty
            ? prev[prev.length - 1]
            : (sliceOffset > 0 ? doc[sliceOffset - 1] : '');
        final isZh = _cjk.hasMatch(cleaned) || _cjk.hasMatch(prevLast);
        if (isZh) {
          if (cleaned.endsWith('。')) {
            cleaned = cleaned.substring(0, cleaned.length - 1).trimRight();
          }
          out.write('（注：$cleaned）');
        } else {
          final nextCh = bodyArg.end < text.length ? text[bodyArg.end] : '';
          if ((nextCh == '.' ||
                  nextCh == ',' ||
                  nextCh == ';' ||
                  nextCh == ':') &&
              cleaned.endsWith('.')) {
            cleaned = cleaned.substring(0, cleaned.length - 1).trimRight();
          }
          if (prevLast.isNotEmpty &&
              !_whitespace.hasMatch(prevLast) &&
              !'([{"\''.contains(prevLast)) {
            out.write(' ');
          }
          out.write('(Note: $cleaned)');
        }
        i = bodyArg.end;
        continue;
      }
      final fallbackEnd = bodyArg?.end ?? pos;
      out.write(text.substring(i, fallbackEnd));
      i = fallbackEnd;
      continue;
    }

    // URLs and hyperlinks.
    if (name == 'url') {
      final arg = _bracedArg(
        text,
        end,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      if (arg != null) {
        final u = arg.body.trim();
        if (_safeUrl.hasMatch(u)) {
          out.write(u);
          i = arg.end;
          continue;
        }
        out.write(text.substring(i, arg.end));
        i = arg.end;
        continue;
      }
    }
    if (name == 'href') {
      final urlArg = _bracedArg(
        text,
        end,
        maxChars: _maxLiteralBraceChars,
        lastCloseBrace: lastCloseBrace,
        stopAtNewline: true,
      );
      final labelArg = urlArg == null
          ? null
          : _bracedArg(
              text,
              urlArg.end,
              maxChars: _maxFootnoteChars,
              lastCloseBrace: lastCloseBrace,
            );
      if (urlArg != null && labelArg != null) {
        final u = urlArg.body.trim();
        if (_safeUrl.hasMatch(u) || u.startsWith('#')) {
          final label = _rewriteProse(
            labelArg.body.trim(),
            tags: tags,
            docHasCjk: docHasCjk,
            allowFootnotes: false,
            depth: depth + 1,
          );
          out.write(label.isEmpty ? u : label);
          i = labelArg.end;
          continue;
        }
        out.write(text.substring(i, labelArg.end));
        i = labelArg.end;
        continue;
      }
    }

    out.write(cmd[0]!);
    i = end;
  }
  return out.toString();
}
