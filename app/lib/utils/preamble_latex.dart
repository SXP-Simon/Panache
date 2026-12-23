import '../tex_packages/tex_package.dart';
import '../tex_packages/tex_package_validator.dart';
import 'markdown_literals.dart';

const _maxPreambleInputChars = 64000;
const _maxAcceptedMacros = 64;
const _maxMacroAttempts = 128;
const _maxTemplateChars = 2048;
const _maxTemplateBraceDepth = 32;
const _maxOptArgChars = 512;
const _maxPkgArgChars = 512;
const _maxVersionArgChars = 128;
const _maxTitleChars = 512;
const _maxAuthorChars = 512;
const _maxDateChars = 256;
const _maxOpBodyChars = 256;
const _maxLiteralArgChars = 16000;

final _quickPreambleTrigger = RegExp(
  r'\\(?:new|renew|provide)command\*?(?![A-Za-z])'
  r'|\\DeclareMathOperator\*?(?![A-Za-z])'
  r'|\\(?:documentclass|usepackage|RequirePackage)(?![A-Za-z])'
  r'|\\(?:begin|end)\{document\}'
  r'|\\maketitle(?![A-Za-z])',
);

final _fenceLine = RegExp(r'^( {0,3})(`{3,}|~{3,})(.*)$', multiLine: true);
final _tickRuns = RegExp(r'`+');
final _preparedCodeSpan = RegExp(
  '$preparedCodeOpen(?:[^$preparedCodeSeparator]|'
  '$preparedCodeSeparator$preparedCodeSeparator)*$preparedCodeClose',
);
final _internalTokenSpan = RegExp(
  r'\uFDD0+[A-Z]+[0-9]+[\uE101\uE111\uE113]|\u2420+[A-Z]+[0-9]+\u2421',
);
final _controlWord = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _envBraceArg = RegExp(r'\{([A-Za-z][A-Za-z0-9*]*)\}');
final _blankLine = RegExp(r'\n[ \t]*\n');
final _asciiLetter = RegExp(r'[A-Za-z]');
final _alphaWord = RegExp(r'\\[A-Za-z]+');
final _whitespaceRun = RegExp(r'\s+');
final _cjk = RegExp(r'[\u3400-\u9fff]');
final _commandNameStrict = RegExp(r'^\\[A-Za-z]+$');
final _nArgsOpt = RegExp(r'\[[ \t]*([0-9])[ \t]*\]');
final _hSpaces = RegExp(r'[ \t]*');
final _hSpacesOneNewline = RegExp(r'[ \t]*(?:\n[ \t]*)?');
final _trailingCommentOnly = RegExp(r'^[ \t]*(?:%[^\n]*)?$');
final _authorRowBreak = RegExp(
  r'\\\\\*?(?:[ \t]*\[[ \t]*[+-]?(?:(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:[a-zA-Z]+|\\[a-zA-Z]+)|\\[a-zA-Z]+)[ \t]*\])?',
);

const _verbatimEnvs = {
  'verbatim',
  'verbatim*',
  'lstlisting',
  'minted',
  'circuitikz',
};

const _mathEnvs = {
  'equation',
  'equation*',
  'align',
  'align*',
  'alignat',
  'alignat*',
  'aligned',
  'alignedat',
  'gather',
  'gather*',
  'gathered',
  'split',
  'multline',
  'multline*',
  'flalign',
  'flalign*',
  'eqnarray',
  'eqnarray*',
  'cases',
  'dcases',
  'dcases*',
  'rcases',
  'rcases*',
  'matrix',
  'pmatrix',
  'bmatrix',
  'Bmatrix',
  'vmatrix',
  'Vmatrix',
  'smallmatrix',
  'array',
};

const _literalCommands = {
  'text',
  'textrm',
  'textbf',
  'textit',
  'texttt',
  'textnormal',
  'textsf',
  'textup',
  'textmd',
  'mbox',
  'hbox',
  'fbox',
};

const _reservedCommands = {
  r'\begin',
  r'\end',
  r'\left',
  r'\right',
  r'\middle',
  r'\verb',
  r'\text',
  r'\textrm',
  r'\textbf',
  r'\textit',
  r'\texttt',
  r'\textnormal',
  r'\textsf',
  r'\textup',
  r'\textmd',
  r'\mbox',
  r'\hbox',
  r'\fbox',
  r'\ce',
  r'\num',
  r'\si',
  r'\unit',
  r'\SI',
  r'\qty',
  r'\newcommand',
  r'\renewcommand',
  r'\providecommand',
  r'\DeclareMathOperator',
  r'\documentclass',
  r'\usepackage',
  r'\RequirePackage',
  r'\title',
  r'\author',
  r'\date',
  r'\maketitle',
  r'\operatorname',
  r'\limits',
  r'\nolimits',
  r'\frac',
  r'\dfrac',
  r'\tfrac',
  r'\sqrt',
};

typedef _Span = ({int start, int end});
typedef _Edit = ({int start, int end, String replacement});

/// Extracts document-level LaTeX preamble declarations (`\newcommand`,
/// `\renewcommand`, `\providecommand`, `\DeclareMathOperator`, `\documentclass`,
/// `\usepackage`, `\RequirePackage`, `\begin{document}`/`\end{document}`, and
/// `\title`/`\author`/`\date`/`\maketitle`) into reusable [TexPackage] macros
/// while keeping code spans, verbatim blocks, math environments, literal
/// commands, and formula-local definitions untouched.
({String body, List<TexPackage> packages}) extractLatexPreamble(
  String source, {
  Iterable<TexPackage> basePackages = const [],
}) {
  final baseList = basePackages.toList(growable: false);
  if (source.isEmpty ||
      source.length > _maxPreambleInputChars ||
      !_quickPreambleTrigger.hasMatch(source)) {
    return (body: source, packages: baseList);
  }
  final s = source.replaceAll('\r\n', '\n').replaceAll('\r', '\n');
  final protected = _computeProtectedIntervals(s);

  final docInfo = _scanDocumentMarkers(s, protected);
  final hasValidDoc =
      docInfo.begins.length == 1 &&
      docInfo.ends.length == 1 &&
      docInfo.begins.single.end <= docInfo.ends.single.start;
  final hasMaketitle = docInfo.maketitles.isNotEmpty;
  final metadataActive = hasValidDoc || hasMaketitle;
  final beginDoc = hasValidDoc ? docInfo.begins.single : null;
  final endDoc = hasValidDoc ? docInfo.ends.single : null;

  final existingBaseCommands = <String>{};
  for (final pkg in baseList) {
    for (final m in pkg.macros) {
      existingBaseCommands.add(m.command);
    }
    for (final d in pkg.drawings) {
      existingBaseCommands.add(d.command);
    }
  }

  final definedInPreamble = <String, TexMacroRule>{};
  final edits = <_Edit>[];
  var acceptedCount = 0;
  var macroAttempts = 0;

  var titleText = '';
  var authorText = '';
  var dateText = '';
  var hasTitle = false;
  var hasAuthor = false;
  var hasDate = false;

  var i = 0;
  var intervalIdx = 0;
  var lastStrippedLineEnd = -1;

  bool isAtLineStart(int pos) {
    final lineStart = pos == 0 ? 0 : s.lastIndexOf('\n', pos - 1) + 1;
    return _isHorizontalWhitespace(s, lineStart, pos);
  }

  bool inPreambleRegion(int pos) => beginDoc != null && pos < beginDoc.start;

  while (i < s.length) {
    while (intervalIdx < protected.length && protected[intervalIdx].end <= i) {
      intervalIdx++;
    }
    if (intervalIdx < protected.length && protected[intervalIdx].start <= i) {
      i = protected[intervalIdx].end;
      continue;
    }

    final ch = s[i];
    if (ch == '%') {
      final lineEnd = s.indexOf('\n', i);
      final isComment =
          isAtLineStart(i) ||
          inPreambleRegion(i) ||
          (lastStrippedLineEnd != -1 &&
              i >= lastStrippedLineEnd &&
              _isHorizontalWhitespace(s, lastStrippedLineEnd, i));
      if (isComment) {
        i = lineEnd == -1 ? s.length : lineEnd + 1;
        continue;
      }
      i++;
      continue;
    }

    if (ch == r'$') {
      i = _skipMathDollar(s, i, protected, intervalIdx);
      continue;
    }

    if (ch != r'\') {
      i++;
      continue;
    }

    final cmdMatch = _controlWord.matchAsPrefix(s, i);
    if (cmdMatch == null) {
      i++;
      continue;
    }
    final name = cmdMatch[1]!;
    final cmdEnd = cmdMatch.end;

    if (name.length == 1 && !_asciiLetter.hasMatch(name)) {
      if (name == '[' || name == '(') {
        final close = name == '[' ? r'\]' : r'\)';
        i = _findDelimitedMathEnd(s, cmdEnd, close, protected, intervalIdx) ??
            cmdEnd;
      } else {
        i = cmdEnd;
      }
      continue;
    }

    if (name == 'verb') {
      i = _verbEnd(s, cmdEnd) ?? cmdEnd;
      continue;
    }

    if (name == 'begin') {
      final envMatch = _envBraceArg.matchAsPrefix(s, cmdEnd);
      if (envMatch != null) {
        final envName = envMatch[1]!;
        if (_verbatimEnvs.contains(envName) || _mathEnvs.contains(envName)) {
          i = _findEnvEnd(
                s,
                envMatch.end,
                envName,
                nested: _mathEnvs.contains(envName),
              ) ??
              s.length;
          continue;
        }
        if (envName == 'document' &&
            beginDoc != null &&
            i == beginDoc.start) {
          edits.add((start: i, end: envMatch.end, replacement: ''));
          lastStrippedLineEnd = envMatch.end;
          i = envMatch.end;
          continue;
        }
      }
      i = cmdEnd;
      continue;
    }

    if (name == 'end') {
      final envMatch = _envBraceArg.matchAsPrefix(s, cmdEnd);
      if (envMatch != null &&
          envMatch[1] == 'document' &&
          endDoc != null &&
          i == endDoc.start) {
        edits.add((start: i, end: envMatch.end, replacement: ''));
        lastStrippedLineEnd = envMatch.end;
        i = envMatch.end;
        continue;
      }
      i = cmdEnd;
      continue;
    }

    if (_literalCommands.contains(name)) {
      final arg = _readBalancedBraces(
        s,
        cmdEnd,
        maxChars: _maxLiteralArgChars,
        allowNewlines: true,
      );
      i = arg?.end ?? cmdEnd;
      continue;
    }

    if (name == 'documentclass' ||
        name == 'usepackage' ||
        name == 'RequirePackage') {
      final parsedEnd = _parsePackageWrapper(s, cmdEnd);
      if (parsedEnd != null) {
        edits.add((start: i, end: parsedEnd, replacement: ''));
        lastStrippedLineEnd = parsedEnd;
        i = parsedEnd;
        continue;
      }
      i = cmdEnd;
      continue;
    }

    if (metadataActive &&
        (name == 'title' || name == 'author' || name == 'date')) {
      final allowedPos =
          hasMaketitle || beginDoc == null || i < beginDoc.start;
      if (allowedPos) {
        final parsed = _parseMetadataDecl(s, name, cmdEnd);
        if (parsed != null) {
          switch (name) {
            case 'title':
              titleText = parsed.value;
              hasTitle = true;
            case 'author':
              authorText = parsed.value;
              hasAuthor = true;
            case 'date':
              dateText = parsed.value;
              hasDate = true;
          }
          edits.add((start: i, end: parsed.end, replacement: ''));
          lastStrippedLineEnd = parsed.end;
          i = parsed.end;
          continue;
        }
      }
      i = cmdEnd;
      continue;
    }

    if (metadataActive && name == 'maketitle') {
      final block = _formatMaketitle(
        hasTitle ? titleText : '',
        hasAuthor ? authorText : '',
        hasDate ? dateText : '',
      );
      edits.add((start: i, end: cmdEnd, replacement: block));
      if (block.isEmpty) lastStrippedLineEnd = cmdEnd;
      i = cmdEnd;
      continue;
    }

    if (name == 'newcommand' ||
        name == 'renewcommand' ||
        name == 'providecommand') {
      final parsed = _parseCommandDecl(s, cmdEnd);
      if (parsed != null &&
          !_reservedCommands.contains(parsed.command) &&
          acceptedCount < _maxAcceptedMacros &&
          macroAttempts < _maxMacroAttempts) {
        macroAttempts++;
        final applied = _tryCommitMacro(
          kind: name,
          rule: TexMacroRule(
            command: parsed.command,
            args: parsed.args,
            optionalArgDefault: parsed.optionalDefault,
            template: parsed.template,
          ),
          baseList: baseList,
          existingBaseCommands: existingBaseCommands,
          definedInPreamble: definedInPreamble,
        );
        if (applied.accepted) {
          if (applied.addedCount) acceptedCount++;
          edits.add((start: i, end: parsed.end, replacement: ''));
          lastStrippedLineEnd = parsed.end;
          i = parsed.end;
          continue;
        }
      }
      i = cmdEnd;
      continue;
    }

    if (name == 'DeclareMathOperator') {
      final parsed = _parseOperatorDecl(s, cmdEnd);
      if (parsed != null &&
          !_reservedCommands.contains(parsed.command) &&
          acceptedCount < _maxAcceptedMacros &&
          macroAttempts < _maxMacroAttempts) {
        macroAttempts++;
        final applied = _tryCommitMacro(
          kind: 'newcommand',
          rule: TexMacroRule(
            command: parsed.command,
            args: 0,
            template: parsed.starred
                ? '\\operatorname*{${parsed.body}}'
                : '\\operatorname{${parsed.body}}',
          ),
          baseList: baseList,
          existingBaseCommands: existingBaseCommands,
          definedInPreamble: definedInPreamble,
        );
        if (applied.accepted) {
          if (applied.addedCount) acceptedCount++;
          edits.add((start: i, end: parsed.end, replacement: ''));
          lastStrippedLineEnd = parsed.end;
          i = parsed.end;
          continue;
        }
      }
      i = cmdEnd;
      continue;
    }

    i = cmdEnd;
  }

  if (edits.isEmpty) {
    return (body: source, packages: baseList);
  }

  final mergedEdits = _collapseWholeLineEdits(s, edits);
  final out = StringBuffer();
  var cursor = 0;
  for (final edit in mergedEdits) {
    if (edit.start < cursor) continue;
    out.write(s.substring(cursor, edit.start));
    out.write(edit.replacement);
    cursor = edit.end;
  }
  out.write(s.substring(cursor));

  final packages = definedInPreamble.isEmpty
      ? baseList
      : <TexPackage>[
          ...baseList,
          TexPackage(
            id: 'panache.preamble',
            name: 'Preamble Macros',
            macros: definedInPreamble.values.toList(growable: false),
          ),
        ];
  return (body: out.toString(), packages: packages);
}

bool _isHorizontalWhitespace(String s, int start, int end) {
  for (var j = start; j < end; j++) {
    final c = s.codeUnitAt(j);
    if (c != 32 && c != 9) return false;
  }
  return true;
}

({bool accepted, bool addedCount}) _tryCommitMacro({
  required String kind,
  required TexMacroRule rule,
  required List<TexPackage> baseList,
  required Set<String> existingBaseCommands,
  required Map<String, TexMacroRule> definedInPreamble,
}) {
  final cmd = rule.command;
  if (kind == 'providecommand') {
    if (definedInPreamble.containsKey(cmd) ||
        existingBaseCommands.contains(cmd)) {
      return (accepted: true, addedCount: false);
    }
  } else if (kind == 'newcommand') {
    final prev = definedInPreamble[cmd];
    if (prev != null) {
      final identical =
          prev.args == rule.args &&
          prev.optionalArgDefault == rule.optionalArgDefault &&
          prev.template == rule.template;
      return (accepted: identical, addedCount: false);
    }
  }

  final hadPrev = definedInPreamble.containsKey(cmd);
  final nextMap = <String, TexMacroRule>{...definedInPreamble, cmd: rule};
  final candidatePkg = TexPackage(
    id: 'panache.preamble',
    name: 'Preamble Macros',
    macros: nextMap.values.toList(growable: false),
  );
  final diagnostics = validatePackageSet([...baseList, candidatePkg]);
  final hasPreambleError = diagnostics.any(
    (d) =>
        d.severity == TexDiagnosticSeverity.error &&
        d.packageId == 'panache.preamble',
  );
  if (hasPreambleError) {
    return (accepted: false, addedCount: false);
  }
  definedInPreamble[cmd] = rule;
  return (accepted: true, addedCount: !hadPrev);
}

List<_Span> _mergeSpans(List<_Span> spans) {
  if (spans.length <= 1) return spans;
  spans.sort((a, b) => a.start != b.start ? a.start - b.start : a.end - b.end);
  final merged = <_Span>[spans.first];
  for (var idx = 1; idx < spans.length; idx++) {
    final next = spans[idx];
    final last = merged.last;
    if (next.start <= last.end) {
      if (next.end > last.end) {
        merged[merged.length - 1] = (start: last.start, end: next.end);
      }
    } else {
      merged.add(next);
    }
  }
  return merged;
}

List<_Span> _computeProtectedIntervals(String s) {
  final tokenSpans = <_Span>[];
  for (final m in _preparedCodeSpan.allMatches(s)) {
    tokenSpans.add((start: m.start, end: m.end));
  }
  for (final m in _internalTokenSpan.allMatches(s)) {
    tokenSpans.add((start: m.start, end: m.end));
  }
  final mergedTokens = _mergeSpans(tokenSpans);

  final allSpans = <_Span>[...mergedTokens];
  var cursor = 0;
  for (final token in mergedTokens) {
    if (token.start > cursor) {
      _addMarkdownCodeSpans(s, cursor, token.start, allSpans);
    }
    cursor = token.end;
  }
  if (cursor < s.length) {
    _addMarkdownCodeSpans(s, cursor, s.length, allSpans);
  }
  return _mergeSpans(allSpans);
}

void _addMarkdownCodeSpans(String s, int start, int end, List<_Span> out) {
  final slice = s.substring(start, end);
  if (!slice.contains('`') && !slice.contains('~~~')) return;
  RegExpMatch? opening;
  var cursor = 0;
  for (final line in _fenceLine.allMatches(slice)) {
    final mark = line[2]!;
    if (opening == null) {
      if (mark[0] != '`' || !line[3]!.contains('`')) {
        opening = line;
      }
      continue;
    }
    final fence = opening[2]!;
    if (mark[0] != fence[0] ||
        mark.length < fence.length ||
        line[3]!.trim().isNotEmpty) {
      continue;
    }
    _addInlineTicks(slice, start, cursor, opening.start, out);
    out.add((start: start + opening.start, end: start + line.end));
    cursor = line.end;
    opening = null;
  }
  if (opening != null) {
    _addInlineTicks(slice, start, cursor, opening.start, out);
    out.add((start: start + opening.start, end: end));
  } else {
    _addInlineTicks(slice, start, cursor, slice.length, out);
  }
}

void _addInlineTicks(
  String slice,
  int baseOffset,
  int start,
  int end,
  List<_Span> out,
) {
  if (start >= end) return;
  final runs = _tickRuns.allMatches(slice.substring(start, end)).toList();
  if (runs.isEmpty) return;
  final nextByLength = <int, int>{};
  final nextRun = List<int?>.filled(runs.length, null);
  for (var i = runs.length - 1; i >= 0; i--) {
    final length = runs[i].end - runs[i].start;
    nextRun[i] = nextByLength[length];
    nextByLength[length] = i;
  }
  for (var index = 0; index < runs.length; index++) {
    final closing = nextRun[index];
    if (closing == null) continue;
    out.add((
      start: baseOffset + start + runs[index].start,
      end: baseOffset + start + runs[closing].end,
    ));
    index = closing;
  }
}

({List<_Span> begins, List<_Span> ends, List<_Span> maketitles})
_scanDocumentMarkers(String s, List<_Span> protected) {
  final begins = <_Span>[];
  final ends = <_Span>[];
  final maketitles = <_Span>[];
  var i = 0;
  var intervalIdx = 0;
  var lastDeclEnd = -1;

  bool isAtLineStart(int pos) {
    final lineStart = pos == 0 ? 0 : s.lastIndexOf('\n', pos - 1) + 1;
    return _isHorizontalWhitespace(s, lineStart, pos);
  }

  while (i < s.length) {
    while (intervalIdx < protected.length && protected[intervalIdx].end <= i) {
      intervalIdx++;
    }
    if (intervalIdx < protected.length && protected[intervalIdx].start <= i) {
      i = protected[intervalIdx].end;
      continue;
    }
    final ch = s[i];
    if (ch == '%') {
      final isComment =
          isAtLineStart(i) ||
          (lastDeclEnd != -1 &&
              i >= lastDeclEnd &&
              _isHorizontalWhitespace(s, lastDeclEnd, i));
      if (isComment) {
        final nl = s.indexOf('\n', i);
        i = nl == -1 ? s.length : nl + 1;
        continue;
      }
      i++;
      continue;
    }
    if (ch == r'$') {
      i = _skipMathDollar(s, i, protected, intervalIdx);
      continue;
    }
    if (ch != r'\') {
      i++;
      continue;
    }
    final cmdMatch = _controlWord.matchAsPrefix(s, i);
    if (cmdMatch == null) {
      i++;
      continue;
    }
    final name = cmdMatch[1]!;
    final cmdEnd = cmdMatch.end;
    if (name.length == 1 && !_asciiLetter.hasMatch(name)) {
      if (name == '[' || name == '(') {
        i = _findDelimitedMathEnd(
              s,
              cmdEnd,
              name == '[' ? r'\]' : r'\)',
              protected,
              intervalIdx,
            ) ??
            cmdEnd;
      } else {
        i = cmdEnd;
      }
      continue;
    }
    if (name == 'verb') {
      i = _verbEnd(s, cmdEnd) ?? cmdEnd;
      continue;
    }
    if (name == 'begin') {
      final envMatch = _envBraceArg.matchAsPrefix(s, cmdEnd);
      if (envMatch != null) {
        final envName = envMatch[1]!;
        if (_verbatimEnvs.contains(envName) || _mathEnvs.contains(envName)) {
          i = _findEnvEnd(
                s,
                envMatch.end,
                envName,
                nested: _mathEnvs.contains(envName),
              ) ??
              s.length;
          continue;
        }
        if (envName == 'document') {
          begins.add((start: i, end: envMatch.end));
          lastDeclEnd = envMatch.end;
          i = envMatch.end;
          continue;
        }
      }
      i = cmdEnd;
      continue;
    }
    if (name == 'end') {
      final envMatch = _envBraceArg.matchAsPrefix(s, cmdEnd);
      if (envMatch != null && envMatch[1] == 'document') {
        ends.add((start: i, end: envMatch.end));
        lastDeclEnd = envMatch.end;
        i = envMatch.end;
        continue;
      }
      i = cmdEnd;
      continue;
    }
    if (name == 'maketitle') {
      maketitles.add((start: i, end: cmdEnd));
      lastDeclEnd = cmdEnd;
      i = cmdEnd;
      continue;
    }
    if (_literalCommands.contains(name)) {
      i = _readBalancedBraces(
            s,
            cmdEnd,
            maxChars: _maxLiteralArgChars,
            allowNewlines: true,
          )?.end ??
          cmdEnd;
      continue;
    }
    if (name == 'documentclass' ||
        name == 'usepackage' ||
        name == 'RequirePackage') {
      final end = _parsePackageWrapper(s, cmdEnd);
      if (end != null) lastDeclEnd = end;
      i = end ?? cmdEnd;
      continue;
    }
    if (name == 'newcommand' ||
        name == 'renewcommand' ||
        name == 'providecommand') {
      final end = _parseCommandDecl(s, cmdEnd)?.end;
      if (end != null) lastDeclEnd = end;
      i = end ?? cmdEnd;
      continue;
    }
    if (name == 'DeclareMathOperator') {
      final end = _parseOperatorDecl(s, cmdEnd)?.end;
      if (end != null) lastDeclEnd = end;
      i = end ?? cmdEnd;
      continue;
    }
    if (name == 'title' || name == 'author' || name == 'date') {
      final end = _parseMetadataDecl(s, name, cmdEnd)?.end;
      if (end != null) lastDeclEnd = end;
      i = end ?? cmdEnd;
      continue;
    }
    i = cmdEnd;
  }
  return (begins: begins, ends: ends, maketitles: maketitles);
}

int _skipMathDollar(
  String s,
  int start,
  List<_Span> protected,
  int intervalIdx,
) {
  final isDisplay = start + 1 < s.length && s[start + 1] == r'$';
  if (isDisplay) {
    var i = start + 2;
    var pIdx = intervalIdx;
    while (i < s.length) {
      while (pIdx < protected.length && protected[pIdx].end <= i) {
        pIdx++;
      }
      if (pIdx < protected.length && protected[pIdx].start <= i) {
        return start + 2;
      }
      if (s[i] == r'\') {
        if (s.startsWith(r'\verb', i) &&
            (i + 5 == s.length || !_asciiLetter.hasMatch(s[i + 5]))) {
          i = _verbEnd(s, i + 5) ?? (i + 2);
          continue;
        }
        i += 2;
        continue;
      }
      if (s[i] == r'$' && i + 1 < s.length && s[i + 1] == r'$') {
        return i + 2;
      }
      i++;
    }
    return start + 2;
  }

  // Inline $ must stay on one line and not open on whitespace (matches scanMathSegments).
  if (start + 1 >= s.length) return start + 1;
  final first = s[start + 1];
  if (first == ' ' || first == '\t' || first == '\n') return start + 1;

  var i = start + 1;
  var braceDepth = 0;
  var pIdx = intervalIdx;
  while (i < s.length) {
    while (pIdx < protected.length && protected[pIdx].end <= i) {
      pIdx++;
    }
    if (pIdx < protected.length && protected[pIdx].start <= i) {
      return start + 1;
    }
    final c = s[i];
    if (c == r'\') {
      if (s.startsWith(r'\verb', i) &&
          (i + 5 == s.length || !_asciiLetter.hasMatch(s[i + 5]))) {
        i = _verbEnd(s, i + 5) ?? (i + 2);
        continue;
      }
      i += 2;
      continue;
    }
    if (c == '\n') return start + 1;
    if (c == '{') {
      braceDepth++;
      i++;
      continue;
    }
    if (c == '}') {
      if (braceDepth > 0) braceDepth--;
      i++;
      continue;
    }
    if (c == r'$' && braceDepth == 0) {
      if (i + 1 < s.length && s[i + 1] == r'$') return start + 1;
      return i + 1;
    }
    i++;
  }
  return start + 1;
}

int? _findDelimitedMathEnd(
  String s,
  int start,
  String close,
  List<_Span> protected,
  int intervalIdx,
) {
  var i = start;
  var pIdx = intervalIdx;
  while (i < s.length) {
    while (pIdx < protected.length && protected[pIdx].end <= i) {
      pIdx++;
    }
    if (pIdx < protected.length && protected[pIdx].start <= i) {
      return null;
    }
    if (s[i] == r'\') {
      if (s.startsWith(close, i)) return i + close.length;
      if (s.startsWith(r'\verb', i) &&
          (i + 5 == s.length || !_asciiLetter.hasMatch(s[i + 5]))) {
        i = _verbEnd(s, i + 5) ?? (i + 2);
        continue;
      }
      i += 2;
      continue;
    }
    i++;
  }
  return null;
}

int? _verbEnd(String s, int end) {
  var i = end;
  if (i < s.length && s[i] == '*') i++;
  if (i >= s.length) return null;
  final delim = s[i];
  if (delim == '\n' || delim == '\r') return null;
  if (i == end && _asciiLetter.hasMatch(delim)) return null;
  final lineEnd = s.indexOf('\n', i + 1);
  final close = s.indexOf(delim, i + 1);
  if (close != -1 && (lineEnd == -1 || close < lineEnd)) {
    return close + 1;
  }
  return null;
}

int? _findEnvEnd(String s, int start, String name, {bool nested = false}) {
  final open = '\\begin{$name}';
  final close = '\\end{$name}';
  if (!nested) {
    var i = start;
    while (i < s.length) {
      final hit = s.indexOf(close, i);
      if (hit == -1) return null;
      if (!_isEscaped(s, hit)) return hit + close.length;
      i = hit + 1;
    }
    return null;
  }
  var depth = 1;
  var i = start;
  while (i < s.length) {
    final nextOpen = s.indexOf(open, i);
    final nextClose = s.indexOf(close, i);
    if (nextClose == -1) return null;
    if (nextOpen != -1 && nextOpen < nextClose) {
      if (!_isEscaped(s, nextOpen)) depth++;
      i = nextOpen + open.length;
    } else {
      if (!_isEscaped(s, nextClose)) {
        depth--;
        if (depth == 0) return nextClose + close.length;
      }
      i = nextClose + close.length;
    }
  }
  return null;
}

bool _isEscaped(String s, int index) {
  var count = 0;
  var j = index;
  while (j > 0 && s[--j] == r'\') {
    count++;
  }
  return count.isOdd;
}

({String body, int end})? _readBalancedBraces(
  String s,
  int offset, {
  int maxChars = _maxTemplateChars,
  int maxDepth = _maxTemplateBraceDepth,
  bool allowNewlines = false,
  bool skipVerb = true,
}) {
  final start = _hSpaces.matchAsPrefix(s, offset)!.end;
  if (start >= s.length || s[start] != '{') return null;
  var depth = 1;
  var i = start + 1;
  while (i < s.length) {
    if (i - (start + 1) > maxChars) return null;
    final c = s[i];
    if (c == r'\') {
      if (skipVerb &&
          s.startsWith(r'\verb', i) &&
          (i + 5 == s.length || !_asciiLetter.hasMatch(s[i + 5]))) {
        final stop = _verbEnd(s, i + 5);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      i += 2;
      continue;
    }
    if (!allowNewlines && c == '\n' && _blankLine.matchAsPrefix(s, i) != null) {
      return null;
    }
    if (c == '{') {
      depth++;
      if (depth > maxDepth) return null;
    } else if (c == '}') {
      depth--;
      if (depth == 0) {
        return (body: s.substring(start + 1, i), end: i + 1);
      }
    }
    i++;
  }
  return null;
}

({String body, int end})? _readBalancedBrackets(
  String s,
  int offset, {
  int maxChars = _maxOptArgChars,
}) {
  final start = _hSpaces.matchAsPrefix(s, offset)!.end;
  if (start >= s.length || s[start] != '[') return null;
  var braceDepth = 0;
  var bracketDepth = 1;
  var i = start + 1;
  while (i < s.length) {
    if (i - (start + 1) > maxChars) return null;
    final c = s[i];
    if (c == r'\') {
      i += 2;
      continue;
    }
    if (c == '\n' && _blankLine.matchAsPrefix(s, i) != null) return null;
    if (c == '{') {
      braceDepth++;
    } else if (c == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
    } else if (c == '[' && braceDepth == 0) {
      bracketDepth++;
    } else if (c == ']' && braceDepth == 0) {
      bracketDepth--;
      if (bracketDepth == 0) {
        return (body: s.substring(start + 1, i), end: i + 1);
      }
    }
    i++;
  }
  return null;
}

int? _parsePackageWrapper(String s, int cmdEnd) {
  var cursor = _hSpaces.matchAsPrefix(s, cmdEnd)!.end;
  if (cursor < s.length && s[cursor] == '[') {
    final opt = _readBalancedBrackets(s, cursor, maxChars: _maxOptArgChars);
    if (opt == null) return null;
    cursor = _hSpaces.matchAsPrefix(s, opt.end)!.end;
  }
  final pkg = _readBalancedBraces(
    s,
    cursor,
    maxChars: _maxPkgArgChars,
    allowNewlines: false,
    skipVerb: false,
  );
  if (pkg == null || pkg.body.trim().isEmpty) return null;
  cursor = pkg.end;
  final afterPkg = _hSpaces.matchAsPrefix(s, cursor)!.end;
  if (afterPkg < s.length && s[afterPkg] == '[') {
    final version = _readBalancedBrackets(
      s,
      afterPkg,
      maxChars: _maxVersionArgChars,
    );
    if (version == null) return null;
    cursor = version.end;
  }
  return cursor;
}

({String value, int end})? _parseMetadataDecl(
  String s,
  String name,
  int cmdEnd,
) {
  var cursor = _hSpaces.matchAsPrefix(s, cmdEnd)!.end;
  if (name == 'title' && cursor < s.length && s[cursor] == '[') {
    final short = _readBalancedBrackets(s, cursor, maxChars: 256);
    if (short == null) return null;
    cursor = _hSpaces.matchAsPrefix(s, short.end)!.end;
  }
  final maxChars = switch (name) {
    'title' => _maxTitleChars,
    'author' => _maxAuthorChars,
    _ => _maxDateChars,
  };
  final arg = _readBalancedBraces(
    s,
    cursor,
    maxChars: maxChars,
    allowNewlines: false,
  );
  if (arg == null) return null;
  return (value: arg.body.trim(), end: arg.end);
}

String _formatMaketitle(String title, String author, String date) {
  final cleanTitle = title.replaceAll(_whitespaceRun, ' ').trim();
  final hasCjk =
      _cjk.hasMatch(title) || _cjk.hasMatch(author) || _cjk.hasMatch(date);
  final cleanAuthor = _cleanAuthor(author, hasCjk: hasCjk);
  final trimmedDate = date.trim();
  final cleanDate = (trimmedDate.isEmpty || trimmedDate == r'\today')
      ? ''
      : trimmedDate.replaceAll(_whitespaceRun, ' ');
  final metaParts = [
    if (cleanAuthor.isNotEmpty) cleanAuthor,
    if (cleanDate.isNotEmpty) cleanDate,
  ];
  final metaLine = metaParts.join(hasCjk ? ' · ' : ' | ');
  final lines = [
    if (cleanTitle.isNotEmpty) cleanTitle,
    if (metaLine.isNotEmpty) metaLine,
  ];
  return lines.isEmpty ? '' : '${lines.join('\n')}\n\n';
}

String _cleanAuthor(String raw, {required bool hasCjk}) {
  if (raw.trim().isEmpty) return '';
  final parts = <String>[];
  var buf = StringBuffer();
  var depth = 0;
  var i = 0;
  void flush() {
    final item = buf.toString().replaceAll(_whitespaceRun, ' ').trim();
    if (item.isNotEmpty) parts.add(item);
    buf = StringBuffer();
  }

  while (i < raw.length) {
    final c = raw[i];
    if (c == '{') {
      depth++;
      buf.write(c);
      i++;
      continue;
    }
    if (c == '}') {
      if (depth > 0) depth--;
      buf.write(c);
      i++;
      continue;
    }
    if (depth == 0 && c == r'\') {
      final rowBreak = _authorRowBreak.matchAsPrefix(raw, i);
      if (rowBreak != null) {
        flush();
        i = rowBreak.end;
        continue;
      }
      if (raw.startsWith(r'\and', i) &&
          (i + 4 == raw.length || !_asciiLetter.hasMatch(raw[i + 4]))) {
        flush();
        i += 4;
        continue;
      }
    }
    if (c == r'\' && i + 1 < raw.length) {
      buf.write(raw.substring(i, i + 2));
      i += 2;
      continue;
    }
    buf.write(c);
    i++;
  }
  flush();
  return parts.join(hasCjk ? '、' : ', ');
}

({String command, int args, String? optionalDefault, String template, int end})?
_parseCommandDecl(String s, int cmdEnd) {
  var cursor = cmdEnd;
  if (cursor < s.length && s[cursor] == '*') cursor++;
  cursor = _hSpacesOneNewline.matchAsPrefix(s, cursor)!.end;
  final target = _readTargetCommand(s, cursor);
  if (target == null) return null;
  cursor = _hSpaces.matchAsPrefix(s, target.end)!.end;

  var args = 0;
  var hadExplicitN = false;
  if (cursor < s.length && s[cursor] == '[') {
    final nMatch = _nArgsOpt.matchAsPrefix(s, cursor);
    if (nMatch == null) return null;
    args = int.parse(nMatch[1]!);
    hadExplicitN = true;
    cursor = _hSpaces.matchAsPrefix(s, nMatch.end)!.end;
  }

  String? optionalDefault;
  if (cursor < s.length && s[cursor] == '[') {
    if (!hadExplicitN || args < 1) return null;
    final opt = _readBalancedBrackets(s, cursor, maxChars: _maxOptArgChars);
    if (opt == null || opt.body.contains('#')) return null;
    optionalDefault = opt.body;
    cursor = opt.end;
  }

  cursor = _hSpacesOneNewline.matchAsPrefix(s, cursor)!.end;
  final body = _readBalancedBraces(
    s,
    cursor,
    maxChars: _maxTemplateChars,
    maxDepth: _maxTemplateBraceDepth,
    allowNewlines: false,
  );
  if (body == null || !_validTemplatePlaceholders(body.body, args)) {
    return null;
  }
  return (
    command: target.command,
    args: args,
    optionalDefault: optionalDefault,
    template: body.body,
    end: body.end,
  );
}

({String command, bool starred, String body, int end})? _parseOperatorDecl(
  String s,
  int cmdEnd,
) {
  var cursor = cmdEnd;
  var starred = false;
  if (cursor < s.length && s[cursor] == '*') {
    starred = true;
    cursor++;
  }
  cursor = _hSpacesOneNewline.matchAsPrefix(s, cursor)!.end;
  final target = _readTargetCommand(s, cursor);
  if (target == null) return null;
  cursor = _hSpaces.matchAsPrefix(s, target.end)!.end;
  if (cursor < s.length && s[cursor] == '[') return null;
  final body = _readBalancedBraces(
    s,
    cursor,
    maxChars: _maxOpBodyChars,
    allowNewlines: false,
    skipVerb: false,
  );
  if (body == null || body.body.trim().isEmpty || body.body.contains('#')) {
    return null;
  }
  return (
    command: target.command,
    starred: starred,
    body: body.body,
    end: body.end,
  );
}

({String command, int end})? _readTargetCommand(String s, int offset) {
  if (offset >= s.length) return null;
  if (s[offset] == '{') {
    final arg = _readBalancedBraces(
      s,
      offset,
      maxChars: 64,
      maxDepth: 2,
      allowNewlines: false,
      skipVerb: false,
    );
    if (arg == null) return null;
    final trimmed = arg.body.trim();
    if (!_commandNameStrict.hasMatch(trimmed)) return null;
    return (command: trimmed, end: arg.end);
  }
  if (s[offset] == r'\') {
    final m = _alphaWord.matchAsPrefix(s, offset);
    if (m == null) return null;
    return (command: m[0]!, end: m.end);
  }
  return null;
}

bool _validTemplatePlaceholders(String template, int args) {
  var i = 0;
  while (i < template.length) {
    final c = template[i];
    if (c == r'\') {
      if (i + 1 < template.length && template[i + 1] == '#') {
        if (i + 2 < template.length && _isAsciiDigit(template.codeUnitAt(i + 2))) {
          return false;
        }
        i += 2;
        continue;
      }
      i += i + 1 < template.length ? 2 : 1;
      continue;
    }
    if (c == '#') {
      if (i + 1 >= template.length) return false;
      final next = template.codeUnitAt(i + 1);
      if (next < 49 || next > 57) return false;
      final param = next - 48;
      if (param > args) return false;
      if (i + 2 < template.length && _isAsciiDigit(template.codeUnitAt(i + 2))) {
        return false;
      }
      i += 2;
      continue;
    }
    i++;
  }
  return true;
}

bool _isAsciiDigit(int codeUnit) => codeUnit >= 48 && codeUnit <= 57;

List<_Edit> _collapseWholeLineEdits(String s, List<_Edit> edits) {
  edits.sort((a, b) => a.start - b.start);
  final result = <_Edit>[];
  var idx = 0;
  while (idx < edits.length) {
    final edit = edits[idx];
    if (edit.replacement.isNotEmpty) {
      result.add(edit);
      idx++;
      continue;
    }
    final lineStart =
        edit.start == 0 ? 0 : s.lastIndexOf('\n', edit.start - 1) + 1;
    var groupEndIdx = idx;
    var groupLineEnd = s.indexOf('\n', edit.end);
    if (groupLineEnd == -1) groupLineEnd = s.length;
    while (groupEndIdx + 1 < edits.length) {
      final next = edits[groupEndIdx + 1];
      if (next.replacement.isNotEmpty) break;
      final nextLineStart =
          next.start == 0 ? 0 : s.lastIndexOf('\n', next.start - 1) + 1;
      if (nextLineStart > groupLineEnd) break;
      final gap = s.substring(edits[groupEndIdx].end, next.start);
      if (gap.trim().isNotEmpty) break;
      groupEndIdx++;
      final nextLineEnd = s.indexOf('\n', next.end);
      if (nextLineEnd == -1) {
        groupLineEnd = s.length;
      } else if (nextLineEnd > groupLineEnd) {
        groupLineEnd = nextLineEnd;
      }
    }
    final leading = s.substring(lineStart, edit.start);
    final trailing = s.substring(edits[groupEndIdx].end, groupLineEnd);
    final onlyWhitespaceLeading =
        _isHorizontalWhitespace(leading, 0, leading.length);
    if (onlyWhitespaceLeading && _trailingCommentOnly.hasMatch(trailing)) {
      final deleteEnd =
          groupLineEnd < s.length ? groupLineEnd + 1 : groupLineEnd;
      result.add((start: lineStart, end: deleteEnd, replacement: ''));
      idx = groupEndIdx + 1;
      continue;
    }
    final groupStart = edit.start;
    final groupEnd = edits[groupEndIdx].end;
    final hasLeftSpace = groupStart > 0 && s[groupStart - 1] == ' ';
    final hasRightSpace = groupEnd < s.length && s[groupEnd] == ' ';
    final dropTrailingSpace =
        onlyWhitespaceLeading ? hasRightSpace : (hasLeftSpace && hasRightSpace);
    result.add((
      start: groupStart,
      end: dropTrailingSpace ? groupEnd + 1 : groupEnd,
      replacement: '',
    ));
    idx = groupEndIdx + 1;
  }
  return result;
}
