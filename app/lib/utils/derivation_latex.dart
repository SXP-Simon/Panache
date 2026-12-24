// Bounded amsmath/mathtools continued-fraction alignment, multi-line derivation
// commentary, answer boxing, multlined, and metric modifier normalization.
// Unsupported options and malformed invocations stay intact verbatim.
const _maxSource = 32768;
const _maxGroup = 4096;
const _maxDepth = 16;

final _commandPattern = RegExp(r'\\([A-Za-z]+|[^A-Za-z])', dotAll: true);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _singleToken = RegExp(r'^(?:[A-Za-z0-9Α-Ωα-ωϑϕϖϱϵϰ]|\\[A-Za-z]+)$');
final _moveEqNum = RegExp(r'^[+-]?(?:\d+(?:\.\d*)?|\.\d+)$');
final _texLength = RegExp(
  r'^(?:[+-]?(?:\d+(?:\.\d*)?|\.\d+)[ \t]*(?:pt|pc|in|bp|cm|mm|dd|cc|sp|em|ex|mu|\\[A-Za-z]+)|[+-]?\\[A-Za-z]+)$',
);
final _rootShift = RegExp(r'^[+-]?\d{1,3}$');
final _chainedRootMod = RegExp(
  r'\\(uproot|leftroot)\s*\{\s*[+-]?\d{1,3}\s*\}',
);
final _sqrtCommand = RegExp(r'\\sqrt(?![A-Za-z])');
final _hasDerivationConstruct = RegExp(
  r'\\(?:cfrac|intertext|shortintertext|MoveEqLeft|Aboxed|'
  r'shoveleft|shoveright|smash|uproot|leftroot)(?![A-Za-z])|'
  r'\\(?:begin|end)\{multlined\}',
);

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
  'operatorname',
  'ce',
};

const _intertextEnvs = {
  'align',
  'align*',
  'aligned',
  'gather',
  'gather*',
  'gathered',
  'flalign',
  'flalign*',
  'alignat',
  'alignat*',
  'alignedat',
  'multline',
  'multline*',
  'multlined',
  'split',
};

const _alignmentEnvs = {
  'align',
  'align*',
  'aligned',
  'flalign',
  'flalign*',
  'alignat',
  'alignat*',
  'alignedat',
  'split',
};

const _shoveEnvs = {'multline', 'multline*', 'multlined'};

const _colSpecEnvs = {'alignat', 'alignat*', 'alignedat', 'array', 'darray'};

const _targetCommands = {
  'cfrac',
  'intertext',
  'shortintertext',
  'MoveEqLeft',
  'Aboxed',
  'shoveleft',
  'shoveright',
  'smash',
  'uproot',
  'leftroot',
};

const _allowedTextEscapes = {r'$', '&', '%', '_', '{', '}', ' '};
const _allowedTextWrappers = {'textbf', 'textit', 'textrm', 'emph'};
const _cfracAligns = {'l', 'c', 'r'};
const _multlinedPos = {'t', 'b', 'c'};
const _smashPos = {'t', 'b', 'tb', 'bt'};

typedef _EnvFrame = ({String name, int bodyStart});

bool hasDerivationLatexConstruct(String source) =>
    _hasDerivationConstruct.hasMatch(source);

int _skipSpace(String source, int offset) {
  while (offset < source.length && source[offset].trim().isEmpty) {
    offset++;
  }
  return offset;
}

int _skipHorizontalSpace(String source, int offset) {
  while (offset < source.length &&
      (source[offset] == ' ' || source[offset] == '\t')) {
    offset++;
  }
  return offset;
}

int _skipSpaceBack(String source, int index) {
  while (index >= 0 && source[index].trim().isEmpty) {
    index--;
  }
  return index;
}

int _skipHorizontalSpaceBack(String source, int index) {
  while (index >= 0 && (source[index] == ' ' || source[index] == '\t')) {
    index--;
  }
  return index;
}

bool _isEscapedAt(String source, int index) {
  var slashes = 0;
  for (var i = index - 1; i >= 0 && source[i] == r'\'; i--) {
    slashes++;
  }
  return slashes.isOdd;
}

bool _endsWithControlWordAt(String source, int endExclusive) {
  var i = endExclusive;
  while (i > 0 && _asciiLetter.hasMatch(source[i - 1])) {
    i--;
  }
  if (i == endExclusive || i == 0) return false;
  return _isEscapedAt(source, i);
}

bool _endsWithControlWord(String value) =>
    _endsWithControlWordAt(value, value.length);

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

({String body, int end})? _groupAt(String source, int offset) {
  final start = _skipSpace(source, offset);
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var cursor = start + 1; cursor < source.length; cursor++) {
    if (cursor - start > _maxGroup) return null;
    final ch = source[cursor];
    if (ch == r'\') {
      if (cursor + 1 >= source.length) return null;
      cursor++;
    } else if (ch == '{') {
      if (++depth > _maxDepth) return null;
    } else if (ch == '}' && --depth == 0) {
      return (body: source.substring(start + 1, cursor), end: cursor + 1);
    }
  }
  return null;
}

({String body, int end})? _bracketAt(String source, int offset) {
  final start = _skipSpace(source, offset);
  if (start >= source.length || source[start] != '[') return null;
  var braceDepth = 0;
  var bracketDepth = 1;
  for (var cursor = start + 1; cursor < source.length; cursor++) {
    if (cursor - start > _maxGroup) return null;
    final ch = source[cursor];
    if (ch == r'\') {
      if (cursor + 1 >= source.length) return null;
      cursor++;
    } else if (ch == '{') {
      if (++braceDepth > _maxDepth) return null;
    } else if (ch == '}') {
      if (braceDepth == 0) return null;
      braceDepth--;
    } else if (ch == '[' && braceDepth == 0) {
      if (++bracketDepth > _maxDepth) return null;
    } else if (ch == ']' && braceDepth == 0 && --bracketDepth == 0) {
      return (body: source.substring(start + 1, cursor), end: cursor + 1);
    }
  }
  return null;
}

({String body, int end, bool braced})? _mathArgAt(String source, int offset) {
  final start = _skipSpace(source, offset);
  if (start >= source.length) return null;
  final ch = source[start];
  if (ch == '{') {
    final group = _groupAt(source, start);
    return group == null ? null : (body: group.body, end: group.end, braced: true);
  }
  if (ch == '}' || ch == '[' || ch == ']') return null;
  if (ch == r'\') {
    final cmd = _commandPattern.matchAsPrefix(source, start);
    if (cmd == null) return null;
    return (body: cmd[0]!, end: cmd.end, braced: false);
  }
  final cu = source.codeUnitAt(start);
  if (cu >= 0xD800 && cu <= 0xDBFF && start + 1 < source.length) {
    final nextCu = source.codeUnitAt(start + 1);
    if (nextCu >= 0xDC00 && nextCu <= 0xDFFF) {
      return (body: source.substring(start, start + 2), end: start + 2, braced: false);
    }
  }
  return (body: ch, end: start + 1, braced: false);
}

bool _isPrecededByRowBreak(String source, int start) {
  var i = _skipSpaceBack(source, start - 1);
  if (i < 0) return false;
  if (source[i] == ']') {
    var open = i - 1;
    while (open >= 0 && i - open <= 64) {
      final ch = source[open];
      if (ch == '\n' || ch == '\r' || ch == ']') return false;
      if (ch == '[') {
        i = _skipHorizontalSpaceBack(source, open - 1);
        break;
      }
      open--;
    }
    if (i < 0 || source[i] == ']') return false;
  }
  return i >= 1 &&
      source[i] == r'\' &&
      source[i - 1] == r'\' &&
      !_isEscapedAt(source, i - 1);
}

bool _isFollowedByRowBreak(String source, int end) {
  final next = _skipSpace(source, end);
  return next + 1 < source.length &&
      source[next] == r'\' &&
      source[next + 1] == r'\' &&
      !_isEscapedAt(source, next);
}

String? _validatePlainTextSlice(String text) {
  final out = StringBuffer();
  var i = 0;
  while (i < text.length) {
    final ch = text[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(text, i);
      if (cmd == null) return null;
      final name = cmd[1]!;
      if (_allowedTextEscapes.contains(name)) {
        out.write(cmd[0]);
        i = cmd.end;
        continue;
      }
      if (_allowedTextWrappers.contains(name)) {
        final sub = _groupAt(text, cmd.end);
        if (sub == null) return null;
        final inner = _validatePlainTextSlice(sub.body);
        if (inner == null) return null;
        out.write(inner);
        i = sub.end;
        continue;
      }
      return null;
    }
    if ('&_^%#\${}'.contains(ch)) return null;
    out.write(ch);
    i++;
  }
  return out.toString();
}

String? _convertIntertextBody(
  String rawBody,
  int depth,
  bool Function(String name)? isOverridden,
) {
  final trimmed = rawBody.trim();
  if (trimmed.isEmpty) return null;
  final segments = <String>[];
  final textBuf = StringBuffer();

  void flushText() {
    if (textBuf.isEmpty) return;
    segments.add('\\text{${textBuf.toString()}}');
    textBuf.clear();
  }

  var i = 0;
  while (i < trimmed.length) {
    final ch = trimmed[i];
    if (ch == r'$') {
      if (i + 1 < trimmed.length && trimmed[i + 1] == r'$') return null;
      var close = -1;
      for (var j = i + 1; j < trimmed.length; j++) {
        if (trimmed[j] == r'\') {
          if (j + 1 >= trimmed.length) return null;
          j++;
        } else if (trimmed[j] == r'$') {
          close = j;
          break;
        }
      }
      if (close == -1) return null;
      final mathBody = trimmed.substring(i + 1, close);
      if (mathBody.trim().isEmpty) return null;
      final normMath = _normalizeFragment(
        mathBody,
        depth + 1,
        envStack: const [],
        isOverridden: isOverridden,
      );
      if (normMath == null) return null;
      flushText();
      segments.add('{${normMath.trim()}}');
      i = close + 1;
      continue;
    }
    if (ch == r'\') {
      if (trimmed.startsWith(r'\(', i)) {
        var close = -1;
        for (var j = i + 2; j < trimmed.length; j++) {
          if (trimmed[j] == r'\') {
            if (trimmed.startsWith(r'\)', j)) {
              close = j;
              break;
            }
            if (j + 1 >= trimmed.length) return null;
            j++;
          }
        }
        if (close == -1) return null;
        final mathBody = trimmed.substring(i + 2, close);
        if (mathBody.trim().isEmpty) return null;
        final normMath = _normalizeFragment(
          mathBody,
          depth + 1,
          envStack: const [],
          isOverridden: isOverridden,
        );
        if (normMath == null) return null;
        flushText();
        segments.add('{${normMath.trim()}}');
        i = close + 2;
        continue;
      }
      if (trimmed.startsWith(r'\)', i)) return null;
      final cmd = _commandPattern.matchAsPrefix(trimmed, i);
      if (cmd == null) return null;
      final name = cmd[1]!;
      if (_allowedTextEscapes.contains(name)) {
        textBuf.write(cmd[0]);
        i = cmd.end;
        continue;
      }
      if (_allowedTextWrappers.contains(name)) {
        final sub = _groupAt(trimmed, cmd.end);
        if (sub == null) return null;
        final inner = _validatePlainTextSlice(sub.body);
        if (inner == null) return null;
        textBuf.write(inner);
        i = sub.end;
        continue;
      }
      return null;
    }
    if ('&_^%#{}'.contains(ch)) return null;
    textBuf.write(ch);
    i++;
  }
  flushText();
  return segments.isEmpty ? null : segments.join();
}

int? _findSingleTopLevelAmpersand(String body) {
  var braceDepth = 0;
  final envNames = <String>[];
  var found = -1;
  var scan = 0;
  while (scan < body.length) {
    final ch = body[scan];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(body, scan);
      if (cmd == null) return -2;
      final name = cmd[1]!;
      scan = cmd.end;
      if (name == 'verb') {
        final stop = _verbEnd(body, scan);
        if (stop == null) return -2;
        scan = stop;
      } else if (_literalCommands.contains(name)) {
        final litStart = _skipSpace(body, scan);
        if (litStart < body.length && body[litStart] == '{') {
          final group = _groupAt(body, scan);
          if (group == null) return -2;
          scan = group.end;
        }
      } else if (name == 'begin') {
        final group = _groupAt(body, scan);
        if (group == null) return -2;
        envNames.add(group.body.trim());
        scan = group.end;
      } else if (name == 'end') {
        final group = _groupAt(body, scan);
        if (group == null) return -2;
        if (envNames.isEmpty || envNames.removeLast() != group.body.trim()) {
          return -2;
        }
        scan = group.end;
      }
      continue;
    }
    if (ch == '{') {
      braceDepth++;
    } else if (ch == '}') {
      if (braceDepth == 0) return -2;
      braceDepth--;
    } else if (ch == '&' && braceDepth == 0 && envNames.isEmpty) {
      if (found != -1) return -2;
      found = scan;
    }
    scan++;
  }
  if (braceDepth != 0 || envNames.isNotEmpty) return -2;
  return found;
}

({String text, int end})? _expandCfrac(
  String source,
  int scan,
  int depth,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && source[scan] == '*') return null;
  final next = _skipSpace(source, scan);
  if (next >= source.length || source[next] != '[') return null;
  final opt = _bracketAt(source, next);
  if (opt == null || !_cfracAligns.contains(opt.body.trim())) return null;
  final arg1 = _mathArgAt(source, opt.end);
  if (arg1 == null || arg1.body.trim().isEmpty) return null;
  final arg2 = _mathArgAt(source, arg1.end);
  if (arg2 == null || arg2.body.trim().isEmpty) return null;
  final norm1 = _normalizeFragment(
    arg1.body,
    depth + 1,
    envStack: const [],
    isOverridden: isOverridden,
  );
  final norm2 = _normalizeFragment(
    arg2.body,
    depth + 1,
    envStack: const [],
    isOverridden: isOverridden,
  );
  if (norm1 == null || norm2 == null) return null;
  return (text: '\\cfrac{${norm1.trim()}}{${norm2.trim()}}', end: arg2.end);
}

({String text, int end, bool emittedTrailingBreak})? _expandIntertext(
  String source,
  int start,
  int scan,
  int depth,
  List<_EnvFrame> envStack,
  bool prevEmittedBreak,
  bool Function(String name)? isOverridden,
) {
  if (envStack.isEmpty || !_intertextEnvs.contains(envStack.last.name)) {
    return null;
  }
  if (scan < source.length && source[scan] == '*') return null;
  final next = _skipSpace(source, scan);
  if (next >= source.length || source[next] == '[') return null;
  final group = _groupAt(source, next);
  if (group == null) return null;
  final converted = _convertIntertextBody(group.body, depth, isOverridden);
  if (converted == null) return null;

  final prev = _skipSpaceBack(source, start - 1);
  final atEnvStart = prev < envStack.last.bodyStart;
  final prefix =
      (!atEnvStart && !prevEmittedBreak && !_isPrecededByRowBreak(source, start))
      ? r'\\ '
      : '';
  final after = _skipSpace(source, group.end);
  final atEnvEnd = source.startsWith(r'\end{', after);
  final emitsTrailing = !atEnvEnd && !_isFollowedByRowBreak(source, group.end);
  final suffix = emitsTrailing ? (after > group.end ? r' \\' : r' \\ ') : '';
  return (
    text: '$prefix$converted$suffix',
    end: group.end,
    emittedTrailingBreak: emitsTrailing,
  );
}

({String text, int end})? _expandMoveEqLeft(
  String source,
  int scan,
  List<_EnvFrame> envStack,
) {
  if (envStack.isEmpty || !_alignmentEnvs.contains(envStack.last.name)) {
    return null;
  }
  if (scan < source.length && source[scan] == '*') return null;
  var end = scan;
  final next = _skipSpace(source, scan);
  if (next < source.length && source[next] == '[') {
    final bracket = _bracketAt(source, next);
    if (bracket == null || !_moveEqNum.hasMatch(bracket.body.trim())) {
      return null;
    }
    end = bracket.end;
  }
  return (text: '&', end: end);
}

({String text, int end})? _expandAboxed(
  String source,
  int scan,
  int depth,
  List<_EnvFrame> envStack,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && source[scan] == '*') return null;
  final next = _skipSpace(source, scan);
  if (next >= source.length || source[next] == '[') return null;
  final group = _groupAt(source, next);
  if (group == null || group.body.trim().isEmpty) return null;
  final amp = _findSingleTopLevelAmpersand(group.body);
  if (amp == null || amp == -2) return null;
  if (amp == -1) {
    final norm = _normalizeFragment(
      group.body,
      depth + 1,
      envStack: const [],
      isOverridden: isOverridden,
    );
    if (norm == null || norm.trim().isEmpty) return null;
    return (text: '\\boxed{${norm.trim()}}', end: group.end);
  }
  if (envStack.isEmpty || !_alignmentEnvs.contains(envStack.last.name)) {
    return null;
  }
  final lhsNorm = _normalizeFragment(
    group.body.substring(0, amp),
    depth + 1,
    envStack: const [],
    isOverridden: isOverridden,
  );
  final rhsNorm = _normalizeFragment(
    group.body.substring(amp + 1),
    depth + 1,
    envStack: const [],
    isOverridden: isOverridden,
  );
  if (lhsNorm == null || rhsNorm == null) return null;
  final lhs = lhsNorm.trim();
  final rhs = rhsNorm.trim();
  if (lhs.isEmpty && rhs.isEmpty) return null;
  final gap = lhs.isNotEmpty && rhs.isNotEmpty ? ' ' : '';
  return (text: '\\boxed{$lhs$gap$rhs}&', end: group.end);
}

({String text, int end})? _expandShove(
  String source,
  int start,
  int scan,
  int depth,
  List<_EnvFrame> envStack,
  bool Function(String name)? isOverridden,
) {
  if (envStack.isEmpty || !_shoveEnvs.contains(envStack.last.name)) {
    return null;
  }
  if (scan < source.length && source[scan] == '*') return null;
  var cursor = scan;
  final next = _skipSpace(source, cursor);
  if (next < source.length && source[next] == '[') {
    final bracket = _bracketAt(source, next);
    if (bracket == null || !_texLength.hasMatch(bracket.body.trim())) {
      return null;
    }
    cursor = bracket.end;
  }
  final group = _groupAt(source, cursor);
  if (group == null || group.body.trim().isEmpty) return null;
  final norm = _normalizeFragment(
    group.body,
    depth + 1,
    envStack: const [],
    isOverridden: isOverridden,
  );
  if (norm == null || norm.trim().isEmpty) return null;
  final trimmed = norm.trim();
  final lead =
      (_endsWithControlWordAt(source, start) &&
          _asciiLetter.hasMatch(trimmed[0]))
      ? ' '
      : '';
  final trail =
      (_endsWithControlWord(trimmed) &&
          group.end < source.length &&
          _asciiLetter.hasMatch(source[group.end]))
      ? ' '
      : '';
  return (text: '$lead$trimmed$trail', end: group.end);
}

({String text, int end})? _expandSmash(
  String source,
  int start,
  int scan,
  int depth,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && source[scan] == '*') return null;
  var cursor = scan;
  final next = _skipSpace(source, cursor);
  if (next < source.length && source[next] == '[') {
    final bracket = _bracketAt(source, next);
    if (bracket == null || !_smashPos.contains(bracket.body.trim())) {
      return null;
    }
    cursor = bracket.end;
  }
  final arg = _mathArgAt(source, cursor);
  if (arg == null || arg.body.trim().isEmpty) return null;
  if (!arg.braced && arg.body.startsWith(r'\')) {
    if (arg.body == r'\cfrac') return null;
    final afterArg = _skipSpace(source, arg.end);
    if (afterArg < source.length &&
        (source[afterArg] == '[' || source[afterArg] == '*')) {
      return null;
    }
  }
  final normRaw = _normalizeFragment(
    arg.body,
    depth + 1,
    envStack: const [],
    isOverridden: isOverridden,
  );
  if (normRaw == null || normRaw.trim().isEmpty) return null;
  final norm = normRaw.trim();

  final prev = _skipHorizontalSpaceBack(source, start - 1);
  final precededByScript =
      prev >= 0 &&
      (source[prev] == '^' || source[prev] == '_') &&
      !_isEscapedAt(source, prev);
  if (precededByScript) {
    return (text: '{$norm}', end: arg.end);
  }
  final lead =
      (_endsWithControlWordAt(source, start) &&
          _asciiLetter.hasMatch(norm[0]))
      ? ' '
      : '';
  final after = _skipHorizontalSpace(source, arg.end);
  final followedByScript =
      after < source.length && (source[after] == '^' || source[after] == '_');
  if (followedByScript) {
    return (
      text: _singleToken.hasMatch(norm) ? '$lead$norm' : '$lead{$norm}',
      end: arg.end,
    );
  }
  final trail =
      (_endsWithControlWord(norm) &&
          arg.end < source.length &&
          _asciiLetter.hasMatch(source[arg.end]))
      ? ' '
      : '';
  return (text: '$lead$norm$trail', end: arg.end);
}

({String text, int end})? _expandRootModifier(
  String source,
  int scan,
  bool Function(String name)? isOverridden,
) {
  if (scan < source.length && source[scan] == '*') return null;
  final next = _skipSpace(source, scan);
  if (next >= source.length || source[next] == '[') return null;
  final group = _groupAt(source, next);
  if (group == null || !_rootShift.hasMatch(group.body.trim())) return null;

  var look = _skipSpace(source, group.end);
  while (look < source.length) {
    final chain = _chainedRootMod.matchAsPrefix(source, look);
    if (chain == null) break;
    if (isOverridden?.call(chain[1]!) == true) return null;
    look = _skipSpace(source, chain.end);
  }
  if (_sqrtCommand.matchAsPrefix(source, look) == null) return null;
  final consumed = _skipHorizontalSpace(source, group.end);
  return (text: '', end: consumed);
}

String? _normalizeFragment(
  String source,
  int depth, {
  required List<_EnvFrame> envStack,
  bool Function(String name)? isOverridden,
}) {
  if (depth > _maxDepth) return null;
  final localStack = List<_EnvFrame>.from(envStack);
  var multlinedDepth = localStack.where((e) => e.name == 'multlined').length;
  var lastEmittedRowBreakEnd = -1;
  final result = StringBuffer();
  var cursor = 0;
  var scan = 0;
  var braceDepth = 0;

  bool scanPlain(int limit) {
    while (scan < limit) {
      final ch = source[scan];
      if (ch == '{') {
        braceDepth++;
      } else if (ch == '}') {
        if (braceDepth > 0) braceDepth--;
      } else if (ch == '&' &&
          braceDepth == 0 &&
          localStack.isNotEmpty &&
          localStack.last.name == 'multlined') {
        return false;
      }
      scan++;
    }
    return true;
  }

  while (scan < source.length) {
    final slash = source.indexOf(r'\', scan);
    if (slash == -1) {
      if (!scanPlain(source.length)) return null;
      break;
    }
    if (!scanPlain(slash)) return null;
    final match = _commandPattern.matchAsPrefix(source, slash);
    if (match == null) break;
    scan = match.end;
    final name = match[1]!;
    if (name == 'verb') {
      final stop = _verbEnd(source, scan);
      if (stop == null) return null;
      scan = stop;
      continue;
    }
    if (_literalCommands.contains(name)) {
      final litStart = _skipSpace(source, scan);
      if (litStart < source.length && source[litStart] == '{') {
        final group = _groupAt(source, scan);
        if (group == null) return null;
        scan = group.end;
      }
      continue;
    }
    if (name == 'begin') {
      final group = _groupAt(source, scan);
      if (group == null) continue;
      final envName = group.body.trim();
      if (envName == 'multlined') {
        var optCursor = group.end;
        final opt1Start = _skipSpace(source, optCursor);
        if (opt1Start < source.length && source[opt1Start] == '[') {
          final opt1 = _bracketAt(source, opt1Start);
          if (opt1 == null) return null;
          final v1 = opt1.body.trim();
          optCursor = opt1.end;
          final opt2Start = _skipSpace(source, optCursor);
          if (opt2Start < source.length && source[opt2Start] == '[') {
            if (!_multlinedPos.contains(v1)) return null;
            final opt2 = _bracketAt(source, opt2Start);
            if (opt2 == null || !_texLength.hasMatch(opt2.body.trim())) {
              return null;
            }
            optCursor = opt2.end;
            final opt3Start = _skipSpace(source, optCursor);
            if (opt3Start < source.length && source[opt3Start] == '[') {
              return null;
            }
          } else if (!_multlinedPos.contains(v1) && !_texLength.hasMatch(v1)) {
            return null;
          }
        }
        localStack.add((name: 'multlined', bodyStart: optCursor));
        multlinedDepth++;
        result.write(source.substring(cursor, match.start));
        result.write(r'\begin{aligned}');
        cursor = optCursor;
        scan = optCursor;
        continue;
      }
      var bodyStart = group.end;
      final optStart = _skipSpace(source, bodyStart);
      if (optStart < source.length && source[optStart] == '[') {
        final opt = _bracketAt(source, optStart);
        if (opt != null) bodyStart = opt.end;
      }
      if (_colSpecEnvs.contains(envName)) {
        final colStart = _skipSpace(source, bodyStart);
        if (colStart < source.length && source[colStart] == '{') {
          final col = _groupAt(source, colStart);
          if (col != null) bodyStart = col.end;
        }
      }
      localStack.add((name: envName, bodyStart: bodyStart));
      scan = group.end;
      continue;
    }
    if (name == 'end') {
      final group = _groupAt(source, scan);
      if (group == null) continue;
      final envName = group.body.trim();
      if (envName == 'multlined') {
        if (braceDepth != 0 ||
            localStack.isEmpty ||
            localStack.last.name != 'multlined') {
          return null;
        }
        localStack.removeLast();
        multlinedDepth--;
        result.write(source.substring(cursor, match.start));
        result.write(r'\end{aligned}');
        cursor = group.end;
        scan = group.end;
        continue;
      }
      if (localStack.isNotEmpty && localStack.last.name == envName) {
        localStack.removeLast();
      } else if (multlinedDepth > 0) {
        return null;
      }
      scan = group.end;
      continue;
    }

    if (!_targetCommands.contains(name)) continue;
    if (isOverridden?.call(name) == true) continue;

    final ({String text, int end})? expanded;
    if (name == 'cfrac') {
      final next = _skipSpace(source, scan);
      if (next >= source.length || source[next] != '[') {
        if (scan < source.length && source[scan] == '*') return null;
        continue;
      }
      expanded = _expandCfrac(source, scan, depth, isOverridden);
    } else if (name == 'intertext' || name == 'shortintertext') {
      final prevEmittedBreak =
          lastEmittedRowBreakEnd >= 0 &&
          _skipSpace(source, lastEmittedRowBreakEnd) == match.start;
      final intertextRes = _expandIntertext(
        source,
        match.start,
        scan,
        depth,
        localStack,
        prevEmittedBreak,
        isOverridden,
      );
      if (intertextRes == null) return null;
      lastEmittedRowBreakEnd = intertextRes.emittedTrailingBreak
          ? intertextRes.end
          : -1;
      expanded = (text: intertextRes.text, end: intertextRes.end);
    } else if (name == 'MoveEqLeft') {
      expanded = _expandMoveEqLeft(source, scan, localStack);
    } else if (name == 'Aboxed') {
      expanded = _expandAboxed(source, scan, depth, localStack, isOverridden);
    } else if (name == 'shoveleft' || name == 'shoveright') {
      expanded = _expandShove(
        source,
        match.start,
        scan,
        depth,
        localStack,
        isOverridden,
      );
    } else if (name == 'smash') {
      expanded = _expandSmash(source, match.start, scan, depth, isOverridden);
    } else if (name == 'uproot' || name == 'leftroot') {
      expanded = _expandRootModifier(source, scan, isOverridden);
    } else {
      continue;
    }

    if (expanded == null) return null;
    result.write(source.substring(cursor, match.start));
    result.write(expanded.text);
    cursor = expanded.end;
    scan = expanded.end;
  }

  if (multlinedDepth > 0) return null;
  if (cursor == 0) return source;
  result.write(source.substring(cursor));
  return result.toString();
}

String? tryNormalizeDerivationLatex(
  String source, {
  bool Function(String name)? isOverridden,
}) {
  if (source.length > _maxSource) return null;
  if (!hasDerivationLatexConstruct(source)) return source;
  return _normalizeFragment(
    source,
    0,
    envStack: const [],
    isOverridden: isOverridden,
  );
}

String normalizeDerivationLatex(String source) =>
    tryNormalizeDerivationLatex(source) ?? source;
