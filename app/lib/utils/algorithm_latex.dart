import 'markdown_literals.dart';

const _maxBlockChars = 16000;
const _maxNestingDepth = 16;
const _maxEmittedLines = 256;
const _maxInlineDepth = 16;

final _commandPattern = RegExp(r'\\([A-Za-z]+|.)', dotAll: true);
final _asciiLetter = RegExp(r'[A-Za-z]');
final _cjkPattern = RegExp(r'[\u3400-\u9fff]');
final _floatOptionPattern = RegExp(r'^[htbpH! \t]*$');
final _stepOptionPattern = RegExp(r'^[0-9]+$');
final _captionPrefixPattern = RegExp(r'^(?:算法|algorithm\b)', caseSensitive: false);
final _beginEnvPattern = RegExp(r'\\begin\{([A-Za-z*]+)\}');
final _envTagPattern = RegExp(r'\\(begin|end)\{([A-Za-z*]+)\}');
final _preparedCodeFrame = RegExp(
  '$preparedCodeOpen(?:[^$preparedCodeSeparator]|'
  '$preparedCodeSeparator$preparedCodeSeparator)*$preparedCodeClose',
);

const _textStyleCommands = {
  'textbf',
  'textit',
  'textrm',
  'textup',
  'textnormal',
  'emph',
};

const _structuralCommands = {
  'Require',
  'REQUIRE',
  'Ensure',
  'ENSURE',
  'Input',
  'INPUT',
  'Output',
  'OUTPUT',
  'Function',
  'FUNCTION',
  'EndFunction',
  'ENDFUNCTION',
  'Procedure',
  'PROCEDURE',
  'EndProcedure',
  'ENDPROCEDURE',
  'If',
  'IF',
  'ElsIf',
  'ELSIF',
  'Else',
  'ELSE',
  'EndIf',
  'ENDIF',
  'For',
  'FOR',
  'ForAll',
  'FORALL',
  'EndFor',
  'ENDFOR',
  'While',
  'WHILE',
  'EndWhile',
  'ENDWHILE',
  'Repeat',
  'REPEAT',
  'Until',
  'UNTIL',
  'Loop',
  'LOOP',
  'EndLoop',
  'ENDLOOP',
  'State',
  'STATE',
  'Statex',
  'STATEX',
  'Comment',
  'COMMENT',
};

const _legacyKeywords = {
  'AND': ('and', r'\ \text{and}\ '),
  'OR': ('or', r'\ \text{or}\ '),
  'XOR': ('xor', r'\ \text{xor}\ '),
  'NOT': ('not', r'\text{not}\ '),
  'TO': ('to', r'\ \text{to}\ '),
  'DOWNTO': ('downto', r'\ \text{downto}\ '),
  'TRUE': ('true', r'\text{true}'),
  'FALSE': ('false', r'\text{false}'),
};

class _Frame {
  _Frame(this.kind);
  final String kind;
  var hasElse = false;
}

/// Convert `algorithm`/`algorithm*` and `algorithmic` (`algpseudocode` and legacy
/// uppercase `algorithmic`) environments into indented handwriting pseudocode.
/// Malformed, oversized, or unsupported (`algorithm2e`) blocks stay verbatim.
String normalizeAlgorithmLatex(
  String text, {
  String Function(String)? protectLinePrefix,
}) {
  if (!text.contains(r'\begin{algorithm')) return text;

  final frameRanges = <({int start, int end})>[
    for (final m in _preparedCodeFrame.allMatches(text))
      (start: m.start, end: m.end),
  ];
  final maskedForCode = frameRanges.isEmpty
      ? text
      : text.replaceAllMapped(_preparedCodeFrame, (m) => 'x' * m[0]!.length);
  final protected = <({int start, int end})>[
    ...frameRanges,
    for (final span in editableCodeSpans(maskedForCode))
      (start: span.start, end: span.end),
  ]..sort((a, b) => a.start.compareTo(b.start));

  final out = StringBuffer();
  var cursor = 0;
  var rangeIndex = 0;
  var noCloseSingleDollar = false;
  var noCloseDoubleDollar = false;
  var noCloseParenMath = false;
  var noCloseBracketMath = false;

  while (cursor < text.length) {
    while (rangeIndex < protected.length &&
        protected[rangeIndex].end <= cursor) {
      rangeIndex++;
    }
    if (rangeIndex < protected.length &&
        cursor >= protected[rangeIndex].start) {
      final stop = protected[rangeIndex].end;
      out.write(text.substring(cursor, stop));
      cursor = stop;
      continue;
    }
    final ch = text[cursor];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(text, cursor);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(text, cmd.end);
        if (stop != null) {
          out.write(text.substring(cursor, stop));
          cursor = stop;
          continue;
        }
      }
      if (!noCloseParenMath && text.startsWith(r'\(', cursor)) {
        final close = _findMathClose(text, cursor + 2, r'\)');
        if (close != null) {
          out.write(text.substring(cursor, close));
          cursor = close;
          continue;
        }
        noCloseParenMath = true;
      }
      if (!noCloseBracketMath && text.startsWith(r'\[', cursor)) {
        final close = _findMathClose(text, cursor + 2, r'\]');
        if (close != null) {
          out.write(text.substring(cursor, close));
          cursor = close;
          continue;
        }
        noCloseBracketMath = true;
      }
      final env = _beginEnvPattern.matchAsPrefix(text, cursor);
      if (env != null &&
          (env[1] == 'algorithm' ||
              env[1] == 'algorithm*' ||
              env[1] == 'algorithmic')) {
        final envName = env[1]!;
        final bounds = _findEnvironmentEnd(text, env.end, envName);
        if (bounds == null) {
          out.write(text.substring(cursor, env.end));
          cursor = env.end;
          continue;
        }
        final inner = text.substring(env.end, bounds.bodyEnd);
        final converted = envName == 'algorithmic'
            ? _convertAlgorithmic(inner, protectLinePrefix)
            : _convertAlgorithmWrapper(inner, protectLinePrefix);
        out.write(converted ?? text.substring(cursor, bounds.end));
        cursor = bounds.end;
        continue;
      }
      if (cmd != null) {
        out.write(cmd[0]);
        cursor = cmd.end;
        continue;
      }
    }
    if (ch == r'$' && !_isEscaped(text, cursor)) {
      final display = text.startsWith(r'$$', cursor);
      final delim = display ? r'$$' : r'$';
      final blocked = display ? noCloseDoubleDollar : noCloseSingleDollar;
      if (!blocked) {
        final close = _findMathClose(text, cursor + delim.length, delim);
        if (close != null) {
          out.write(text.substring(cursor, close));
          cursor = close;
          continue;
        }
        if (display) {
          noCloseDoubleDollar = true;
        } else {
          noCloseSingleDollar = true;
        }
      }
    }
    out.write(ch);
    cursor++;
  }
  return out.toString();
}

bool _isEscaped(String source, int index) {
  var count = 0;
  var i = index - 1;
  while (i >= 0 && source[i] == r'\') {
    count++;
    i--;
  }
  return count.isOdd;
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

int? _findMathClose(String source, int start, String delim) {
  var i = start;
  while (i < source.length) {
    if (source[i] == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      if (delim.startsWith(r'\') && source.startsWith(delim, i)) {
        return i + delim.length;
      }
      i += 2;
      continue;
    }
    if (delim == r'$' && source[i] == r'$') {
      return i + 1;
    }
    if (delim == r'$$' && source.startsWith(r'$$', i)) {
      return i + 2;
    }
    i++;
  }
  return null;
}

({int bodyEnd, int end})? _findEnvironmentEnd(
  String source,
  int contentStart,
  String rootName,
) {
  final stack = <String>[rootName];
  var i = contentStart;
  while (i < source.length) {
    final ch = source[i];
    if (ch == '%' && !_isEscaped(source, i)) {
      final nl = source.indexOf('\n', i);
      i = nl < 0 ? source.length : nl + 1;
      continue;
    }
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      final tag = _envTagPattern.matchAsPrefix(source, i);
      if (tag != null) {
        final kind = tag[1]!;
        final name = tag[2]!;
        if (kind == 'begin') {
          stack.add(name);
          if (stack.length > 64) return null;
        } else {
          if (stack.isEmpty || stack.removeLast() != name) return null;
          if (stack.isEmpty) {
            return (bodyEnd: i, end: tag.end);
          }
        }
        i = tag.end;
        continue;
      }
      i += 2;
      continue;
    }
    i++;
  }
  return null;
}

({String body, int end})? _readBalanced(
  String source,
  int start,
  String open,
  String close, {
  bool allowNewline = true,
  bool skipHorizontal = true,
}) {
  var i = start;
  if (skipHorizontal) {
    while (i < source.length && (source[i] == ' ' || source[i] == '\t')) {
      i++;
    }
  }
  if (i >= source.length || source[i] != open) return null;
  var depth = 1;
  final bodyStart = i + 1;
  i = bodyStart;
  while (i < source.length) {
    final ch = source[i];
    if (!allowNewline && (ch == '\n' || ch == '\r')) return null;
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          i = stop;
          continue;
        }
      }
      i += 2;
      continue;
    }
    if (ch == open) {
      depth++;
    } else if (ch == close) {
      depth--;
      if (depth == 0) {
        return (body: source.substring(bodyStart, i), end: i + 1);
      }
    }
    i++;
  }
  return null;
}

String _stripTexComments(String source) {
  source = source.replaceAll('\r\n', '\n').replaceAll('\r', '\n');
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final ch = source[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(source, cmd.end);
        if (stop != null) {
          out.write(source.substring(i, stop));
          i = stop;
          continue;
        }
      }
      if (i + 1 < source.length) {
        out.write(source.substring(i, i + 2));
        i += 2;
      } else {
        out.write(ch);
        i++;
      }
      continue;
    }
    if (ch == '%') {
      final nl = source.indexOf('\n', i);
      if (nl < 0) break;
      out.write('\n');
      i = nl + 1;
      continue;
    }
    out.write(ch);
    i++;
  }
  return out.toString();
}

int _skipWs(String source, int start) {
  var i = start;
  while (i < source.length) {
    final ch = source[i];
    if (ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r') {
      i++;
    } else {
      break;
    }
  }
  return i;
}

bool _isValidProcName(String value) {
  if (value.trim().isEmpty) return false;
  for (var i = 0; i < value.length; i++) {
    final code = value.codeUnitAt(i);
    if (code < 0x20 || code == 0x7f) return false;
    final ch = value[i];
    if (ch == r'\') {
      if (i + 1 >= value.length) return false;
      final next = value[i + 1];
      // flutter_math_fork does not define \- inside \text{...}; reject \\ too.
      if (next == '-' || next == r'\') return false;
      i++;
      continue;
    }
    if (r'$%#&_^~'.contains(ch)) return false;
  }
  return true;
}

bool _hasNonWs(String source, int start) => _skipWs(source, start) < source.length;

String _collapseSpaces(String value) {
  final out = StringBuffer();
  var i = 0;
  var pendingSpace = false;
  var trailingEscapedSpace = false;
  while (i < value.length) {
    final ch = value[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(value, i);
      if (cmd != null && cmd[1] == 'verb') {
        final stop = _verbEnd(value, cmd.end);
        if (stop != null) {
          if (pendingSpace && out.isNotEmpty) {
            out.write(' ');
            pendingSpace = false;
          }
          out.write(value.substring(i, stop));
          trailingEscapedSpace = false;
          i = stop;
          continue;
        }
      }
      if (i + 1 < value.length &&
          (value[i + 1] == ' ' ||
              value[i + 1] == '\t' ||
              value[i + 1] == r'\')) {
        if (pendingSpace && out.isNotEmpty) {
          out.write(' ');
          pendingSpace = false;
        }
        out.write(value.substring(i, i + 2));
        trailingEscapedSpace = value[i + 1] == ' ' || value[i + 1] == '\t';
        i += 2;
        continue;
      }
    }
    if (ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r') {
      pendingSpace = true;
      i++;
      continue;
    }
    if (pendingSpace && out.isNotEmpty) {
      out.write(' ');
    }
    pendingSpace = false;
    trailingEscapedSpace = false;
    out.write(ch);
    i++;
  }
  final result = out.toString();
  return trailingEscapedSpace ? result.trimLeft() : result.trim();
}

final _keywordSpaceAfter = RegExp(r'[A-Za-z0-9$([\\]');

String? _cleanInline(
  String raw, {
  bool inMath = false,
  int depth = 0,
}) {
  if (depth > _maxInlineDepth) return null;
  final out = StringBuffer();
  var i = 0;
  while (i < raw.length) {
    final ch = raw[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(raw, i);
      if (cmd != null) {
        final name = cmd[1]!;
        if (name == 'verb') {
          final stop = _verbEnd(raw, cmd.end);
          if (stop != null) {
            out.write(raw.substring(i, stop));
            i = stop;
            continue;
          }
        }
        if (name == 'Call' || name == 'CALL') {
          final proc = _readBalanced(raw, cmd.end, '{', '}');
          final args = proc == null
              ? null
              : _readBalanced(raw, proc.end, '{', '}');
          if (proc == null || args == null || !_isValidProcName(proc.body)) {
            return null;
          }
          final cleanArgs = _cleanInline(
            args.body,
            inMath: inMath,
            depth: depth + 1,
          );
          if (cleanArgs == null) return null;
          final trimmedArgs = cleanArgs.trim();
          final procName = proc.body.trim();
          if (inMath) {
            out.write(
              trimmedArgs.isEmpty
                  ? '\\text{$procName}()'
                  : '\\text{$procName}\\left($trimmedArgs\\right)',
            );
          } else {
            out.write(
              trimmedArgs.isEmpty ? '$procName()' : '$procName($trimmedArgs)',
            );
          }
          i = args.end;
          continue;
        }
        if (name == 'textproc' || name == 'textsc') {
          final arg = _readBalanced(raw, cmd.end, '{', '}');
          if (arg == null || !_isValidProcName(arg.body)) return null;
          final label = arg.body.trim();
          out.write(inMath ? '\\text{$label}' : label);
          i = arg.end;
          continue;
        }
        if (!inMath && _textStyleCommands.contains(name)) {
          final arg = _readBalanced(raw, cmd.end, '{', '}');
          if (arg == null) return null;
          final inner = _cleanInline(
            arg.body,
            inMath: false,
            depth: depth + 1,
          );
          if (inner == null) return null;
          out.write(inner);
          i = arg.end;
          continue;
        }
        if (name == 'Return' || name == 'RETURN') {
          final hasMore = _hasNonWs(raw, cmd.end);
          if (inMath) {
            out.write(hasMore ? r'\text{return}\ ' : r'\text{return}');
          } else {
            out.write('return');
            if (hasMore &&
                raw[cmd.end] != ' ' &&
                raw[cmd.end] != '\t' &&
                raw[cmd.end] != '\n' &&
                raw[cmd.end] != '\r' &&
                !raw.startsWith(r'\ ', cmd.end)) {
              out.write(' ');
            }
          }
          i = cmd.end;
          continue;
        }
        final kw = _legacyKeywords[name];
        if (kw != null) {
          final hasMore = _hasNonWs(raw, cmd.end);
          if (inMath) {
            var rep = kw.$2;
            if (!hasMore && rep.endsWith(r'\ ')) {
              rep = rep.substring(0, rep.length - 2);
            }
            if (rep.startsWith(r'\ ')) {
              final prev = out.toString();
              if (prev.trim().isEmpty || prev.endsWith(r'\ ')) {
                rep = rep.substring(2);
              }
            }
            out.write(rep);
          } else {
            if (out.isNotEmpty) {
              final prev = out.toString();
              if (!prev.endsWith(' ') &&
                  !prev.endsWith('(') &&
                  !prev.endsWith('[')) {
                out.write(' ');
              }
            }
            out.write(kw.$1);
            if (cmd.end < raw.length &&
                _keywordSpaceAfter.hasMatch(raw[cmd.end])) {
              out.write(' ');
            }
          }
          i = cmd.end;
          continue;
        }
        if (!inMath && raw.startsWith(r'\(', i)) {
          final close = _findMathClose(raw, i + 2, r'\)');
          if (close != null) {
            final inner = _cleanInline(
              raw.substring(i + 2, close - 2),
              inMath: true,
              depth: depth + 1,
            );
            if (inner == null) return null;
            out.write('\\($inner\\)');
            i = close;
            continue;
          }
        }
        out.write(cmd[0]);
        i = cmd.end;
        continue;
      }
    }
    if (!inMath && ch == r'$' && !_isEscaped(raw, i)) {
      final display = raw.startsWith(r'$$', i);
      final delim = display ? r'$$' : r'$';
      final close = _findMathClose(raw, i + delim.length, delim);
      if (close != null) {
        final inner = _cleanInline(
          raw.substring(i + delim.length, close - delim.length),
          inMath: true,
          depth: depth + 1,
        );
        if (inner == null) return null;
        out.write('$delim$inner$delim');
        i = close;
        continue;
      }
    }
    out.write(ch);
    i++;
  }
  return _collapseSpaces(out.toString());
}

({String body, String? comment})? _splitTrailingComment(String segment) {
  var i = 0;
  var commentStart = -1;
  String? commentText;
  var commentEnd = -1;
  while (i < segment.length) {
    final ch = segment[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(segment, i);
      if (cmd != null) {
        if (cmd[1] == 'verb') {
          final stop = _verbEnd(segment, cmd.end);
          if (stop != null) {
            i = stop;
            continue;
          }
        }
        if (cmd[1] == 'Comment' || cmd[1] == 'COMMENT') {
          final arg = _readBalanced(segment, cmd.end, '{', '}');
          if (arg == null) return null;
          // Only allow a single trailing \Comment{...} per statement.
          if (commentStart >= 0) return null;
          final after = _skipWs(segment, arg.end);
          if (after != segment.length) return null;
          commentStart = i;
          commentText = arg.body;
          commentEnd = arg.end;
          i = commentEnd;
          continue;
        }
        i = cmd.end;
        continue;
      }
    }
    i++;
  }
  if (commentStart < 0) {
    return (body: segment, comment: null);
  }
  return (body: segment.substring(0, commentStart), comment: commentText);
}

String? _convertAlgorithmWrapper(
  String rawInner,
  String Function(String)? protectLinePrefix,
) {
  if (rawInner.length > _maxBlockChars) return null;
  final stripped = _stripTexComments(rawInner);
  var i = _skipWs(stripped, 0);
  if (i < stripped.length && stripped[i] == '[') {
    final opt = _readBalanced(stripped, i, '[', ']', allowNewline: false);
    if (opt == null || !_floatOptionPattern.hasMatch(opt.body)) return null;
    i = _skipWs(stripped, opt.end);
  }
  String? caption;
  final blocks = <String>[];
  while (i < stripped.length) {
    if (stripped[i] != r'\') return null;
    final cmd = _commandPattern.matchAsPrefix(stripped, i);
    if (cmd == null) return null;
    final name = cmd[1]!;
    if (name == 'caption') {
      if (caption != null) return null;
      var next = _skipWs(stripped, cmd.end);
      if (next < stripped.length && stripped[next] == '[') {
        final shortArg = _readBalanced(stripped, next, '[', ']');
        if (shortArg == null) return null;
        next = _skipWs(stripped, shortArg.end);
      }
      final titleArg = _readBalanced(stripped, next, '{', '}');
      if (titleArg == null) return null;
      final titleBody = _stripLabels(titleArg.body);
      final cleaned = _cleanInline(titleBody);
      if (cleaned == null || cleaned.isEmpty) return null;
      caption = cleaned;
      i = _skipWs(stripped, titleArg.end);
      continue;
    }
    if (name == 'label') {
      final arg = _readBalanced(stripped, cmd.end, '{', '}', allowNewline: false);
      if (arg == null) return null;
      i = _skipWs(stripped, arg.end);
      continue;
    }
    final env = _beginEnvPattern.matchAsPrefix(stripped, i);
    if (env != null && env[1] == 'algorithmic') {
      final bounds = _findEnvironmentEnd(stripped, env.end, 'algorithmic');
      if (bounds == null) return null;
      final converted = _convertAlgorithmic(
        stripped.substring(env.end, bounds.bodyEnd),
        protectLinePrefix,
      );
      if (converted == null) return null;
      blocks.add(converted);
      i = _skipWs(stripped, bounds.end);
      continue;
    }
    // Reject algorithm2e commands or unknown prose outside algorithmic.
    return null;
  }
  if (blocks.isEmpty) return null;
  final out = <String>[];
  if (caption != null) {
    if (_captionPrefixPattern.hasMatch(caption)) {
      out.add(caption);
    } else {
      final hasCjk =
          _cjkPattern.hasMatch(caption) || blocks.any(_cjkPattern.hasMatch);
      out.add(hasCjk ? '算法：$caption' : 'Algorithm: $caption');
    }
  }
  out.addAll(blocks);
  return out.join('\n');
}

String _stripLabels(String source) {
  if (!source.contains(r'\label')) return source;
  final out = StringBuffer();
  var i = 0;
  while (i < source.length) {
    final ch = source[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null) {
        if (cmd[1] == 'verb') {
          final stop = _verbEnd(source, cmd.end);
          if (stop != null) {
            out.write(source.substring(i, stop));
            i = stop;
            continue;
          }
        }
        if (cmd[1] == 'label') {
          final arg = _readBalanced(source, cmd.end, '{', '}', allowNewline: false);
          if (arg != null) {
            i = arg.end;
            continue;
          }
        }
        out.write(cmd[0]);
        i = cmd.end;
        continue;
      }
    }
    out.write(ch);
    i++;
  }
  return out.toString();
}

bool _isAtOwnLine(String source, int index, int minStart) {
  var k = index - 1;
  while (k >= minStart && (source[k] == ' ' || source[k] == '\t')) {
    k--;
  }
  return k >= minStart && (source[k] == '\n' || source[k] == '\r');
}

({String name, int start, int end})? _nextStructuralCommand(
  String source,
  int start,
) {
  var i = start;
  while (i < source.length) {
    final ch = source[i];
    if (ch == r'\') {
      final cmd = _commandPattern.matchAsPrefix(source, i);
      if (cmd != null) {
        final name = cmd[1]!;
        if (name == 'verb') {
          final stop = _verbEnd(source, cmd.end);
          if (stop != null) {
            i = stop;
            continue;
          }
        }
        final isComment = name == 'Comment' || name == 'COMMENT';
        if (_structuralCommands.contains(name) &&
            (!isComment || _isAtOwnLine(source, i, start))) {
          return (name: name, start: i, end: cmd.end);
        }
        i = cmd.end;
        continue;
      }
    }
    if (ch == r'$' && !_isEscaped(source, i)) {
      final display = source.startsWith(r'$$', i);
      final delim = display ? r'$$' : r'$';
      final close = _findMathClose(source, i + delim.length, delim);
      if (close != null) {
        i = close;
        continue;
      }
    }
    if (source.startsWith(r'\(', i)) {
      final close = _findMathClose(source, i + 2, r'\)');
      if (close != null) {
        i = close;
        continue;
      }
    }
    i++;
  }
  return null;
}

({String? comment, int end})? _readOptionalTrailingComment(
  String source,
  int start,
) {
  var h = start;
  while (h < source.length && (source[h] == ' ' || source[h] == '\t')) {
    h++;
  }
  if (h < source.length) {
    final inlineCmd = _commandPattern.matchAsPrefix(source, h);
    if (inlineCmd != null &&
        (inlineCmd[1] == 'Comment' || inlineCmd[1] == 'COMMENT')) {
      final arg = _readBalanced(source, inlineCmd.end, '{', '}');
      if (arg == null) return null;
      final cleaned = _cleanInline(arg.body);
      if (cleaned == null) return null;
      return (comment: cleaned, end: _skipWs(source, arg.end));
    }
  }
  final next = _skipWs(source, start);
  if (next >= source.length) return (comment: null, end: next);
  final cmd = _commandPattern.matchAsPrefix(source, next);
  if (cmd == null) return null;
  if (_structuralCommands.contains(cmd[1]!)) {
    return (comment: null, end: next);
  }
  // Reject stray non-comment tokens after block headers/terminators.
  return null;
}

String? _convertAlgorithmic(
  String rawInner,
  String Function(String)? protectLinePrefix,
) {
  if (rawInner.length > _maxBlockChars) return null;
  final stripped = _stripTexComments(rawInner);
  var i = _skipWs(stripped, 0);
  var step = 0;
  if (i < stripped.length && stripped[i] == '[') {
    final opt = _readBalanced(stripped, i, '[', ']', allowNewline: false);
    if (opt == null) return null;
    final val = opt.body.trim();
    if (!_stepOptionPattern.hasMatch(val)) return null;
    final parsed = int.tryParse(val);
    if (parsed == null || parsed < 0 || parsed > 100) return null;
    step = parsed;
    i = _skipWs(stripped, opt.end);
  }

  final stack = <_Frame>[];
  final lines = <String>[];
  var lineNo = 0;

  bool emit(
    String content, {
    required bool numbered,
    required int indent,
    String? comment,
  }) {
    if (lines.length >= _maxEmittedLines) return false;
    final String rawPrefix;
    if (numbered && step > 0) {
      lineNo++;
      if (step == 1 || lineNo % step == 0) {
        rawPrefix = '$lineNo: ${'\u3000' * indent}';
      } else {
        rawPrefix = '\u3000' * (indent + 1);
      }
    } else {
      rawPrefix = '\u3000' * indent;
    }
    final prefix = rawPrefix.isEmpty
        ? ''
        : (protectLinePrefix?.call(rawPrefix) ?? rawPrefix);
    final suffix = comment == null || comment.isEmpty ? '' : '  // $comment';
    lines.add('$prefix$content$suffix');
    return true;
  }

  while (i < stripped.length) {
    final cmd = _commandPattern.matchAsPrefix(stripped, i);
    if (cmd == null) return null;
    final name = cmd[1]!;
    final cmdEnd = cmd.end;
    if (!_structuralCommands.contains(name)) return null;

    if (name == 'Require' ||
        name == 'REQUIRE' ||
        name == 'Ensure' ||
        name == 'ENSURE' ||
        name == 'Input' ||
        name == 'INPUT' ||
        name == 'Output' ||
        name == 'OUTPUT') {
      if (stack.isNotEmpty) return null;
      final next = _nextStructuralCommand(stripped, cmdEnd);
      final rawSeg = stripped.substring(cmdEnd, next?.start ?? stripped.length);
      final split = _splitTrailingComment(rawSeg);
      if (split == null) return null;
      final body = _cleanInline(split.body);
      final comment = split.comment == null ? null : _cleanInline(split.comment!);
      if (body == null || (split.comment != null && comment == null)) {
        return null;
      }
      if (body.isEmpty) return null;
      final isZh = RegExp(r'[\u4e00-\u9fff]').hasMatch(stripped);
      final label = switch (name.toLowerCase()) {
        'require' => isZh ? '前置条件' : 'Require',
        'ensure' => isZh ? '后置条件' : 'Ensure',
        'input' => isZh ? '输入' : 'Input',
        _ => isZh ? '输出' : 'Output',
      };
      final sep = isZh ? '：' : ': ';
      if (!emit('$label$sep$body', numbered: false, indent: 0, comment: comment)) {
        return null;
      }
      i = next?.start ?? stripped.length;
      continue;
    }

    if (name == 'Function' ||
        name == 'FUNCTION' ||
        name == 'Procedure' ||
        name == 'PROCEDURE') {
      if (stack.length >= _maxNestingDepth) return null;
      final proc = _readBalanced(stripped, cmdEnd, '{', '}');
      final args = proc == null
          ? null
          : _readBalanced(stripped, proc.end, '{', '}');
      if (proc == null || args == null || !_isValidProcName(proc.body)) {
        return null;
      }
      final cleanArgs = _cleanInline(args.body);
      if (cleanArgs == null) return null;
      final tail = _readOptionalTrailingComment(stripped, args.end);
      if (tail == null) return null;
      final isFn = name == 'Function' || name == 'FUNCTION';
      final kw = isFn ? 'function' : 'procedure';
      final header = '$kw ${proc.body.trim()}($cleanArgs)';
      if (!emit(
        header,
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      stack.add(_Frame(isFn ? 'function' : 'procedure'));
      i = tail.end;
      continue;
    }

    if (name == 'EndFunction' ||
        name == 'ENDFUNCTION' ||
        name == 'EndProcedure' ||
        name == 'ENDPROCEDURE') {
      final expected = (name == 'EndFunction' || name == 'ENDFUNCTION')
          ? 'function'
          : 'procedure';
      if (stack.isEmpty || stack.last.kind != expected) return null;
      final tail = _readOptionalTrailingComment(stripped, cmdEnd);
      if (tail == null) return null;
      stack.removeLast();
      if (!emit(
        'end $expected',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'If' || name == 'IF') {
      if (stack.length >= _maxNestingDepth) return null;
      final cond = _readBalanced(stripped, cmdEnd, '{', '}');
      if (cond == null) return null;
      final cleanCond = _cleanInline(cond.body);
      if (cleanCond == null || cleanCond.isEmpty) return null;
      final tail = _readOptionalTrailingComment(stripped, cond.end);
      if (tail == null) return null;
      if (!emit(
        'if $cleanCond then',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      stack.add(_Frame('if'));
      i = tail.end;
      continue;
    }

    if (name == 'ElsIf' || name == 'ELSIF') {
      if (stack.isEmpty || stack.last.kind != 'if' || stack.last.hasElse) {
        return null;
      }
      final cond = _readBalanced(stripped, cmdEnd, '{', '}');
      if (cond == null) return null;
      final cleanCond = _cleanInline(cond.body);
      if (cleanCond == null || cleanCond.isEmpty) return null;
      final tail = _readOptionalTrailingComment(stripped, cond.end);
      if (tail == null) return null;
      if (!emit(
        'else if $cleanCond then',
        numbered: true,
        indent: stack.length - 1,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'Else' || name == 'ELSE') {
      if (stack.isEmpty || stack.last.kind != 'if' || stack.last.hasElse) {
        return null;
      }
      final tail = _readOptionalTrailingComment(stripped, cmdEnd);
      if (tail == null) return null;
      stack.last.hasElse = true;
      if (!emit(
        'else',
        numbered: true,
        indent: stack.length - 1,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'EndIf' || name == 'ENDIF') {
      if (stack.isEmpty || stack.last.kind != 'if') return null;
      final tail = _readOptionalTrailingComment(stripped, cmdEnd);
      if (tail == null) return null;
      stack.removeLast();
      if (!emit(
        'end if',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'For' ||
        name == 'FOR' ||
        name == 'ForAll' ||
        name == 'FORALL' ||
        name == 'While' ||
        name == 'WHILE') {
      if (stack.length >= _maxNestingDepth) return null;
      final cond = _readBalanced(stripped, cmdEnd, '{', '}');
      if (cond == null) return null;
      final cleanCond = _cleanInline(cond.body);
      if (cleanCond == null || cleanCond.isEmpty) return null;
      final tail = _readOptionalTrailingComment(stripped, cond.end);
      if (tail == null) return null;
      final isWhile = name == 'While' || name == 'WHILE';
      final isForAll = name == 'ForAll' || name == 'FORALL';
      final kw = isWhile
          ? 'while'
          : isForAll
          ? 'for all'
          : 'for';
      if (!emit(
        '$kw $cleanCond do',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      stack.add(_Frame(isWhile ? 'while' : 'for'));
      i = tail.end;
      continue;
    }

    if (name == 'EndFor' ||
        name == 'ENDFOR' ||
        name == 'EndWhile' ||
        name == 'ENDWHILE') {
      final expected = (name == 'EndWhile' || name == 'ENDWHILE')
          ? 'while'
          : 'for';
      if (stack.isEmpty || stack.last.kind != expected) return null;
      final tail = _readOptionalTrailingComment(stripped, cmdEnd);
      if (tail == null) return null;
      stack.removeLast();
      if (!emit(
        'end $expected',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'Repeat' || name == 'REPEAT' || name == 'Loop' || name == 'LOOP') {
      if (stack.length >= _maxNestingDepth) return null;
      final tail = _readOptionalTrailingComment(stripped, cmdEnd);
      if (tail == null) return null;
      final kind = (name == 'Repeat' || name == 'REPEAT') ? 'repeat' : 'loop';
      if (!emit(
        kind,
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      stack.add(_Frame(kind));
      i = tail.end;
      continue;
    }

    if (name == 'Until' || name == 'UNTIL') {
      if (stack.isEmpty || stack.last.kind != 'repeat') return null;
      final cond = _readBalanced(stripped, cmdEnd, '{', '}');
      if (cond == null) return null;
      final cleanCond = _cleanInline(cond.body);
      if (cleanCond == null || cleanCond.isEmpty) return null;
      final tail = _readOptionalTrailingComment(stripped, cond.end);
      if (tail == null) return null;
      stack.removeLast();
      if (!emit(
        'until $cleanCond',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'EndLoop' || name == 'ENDLOOP') {
      if (stack.isEmpty || stack.last.kind != 'loop') return null;
      final tail = _readOptionalTrailingComment(stripped, cmdEnd);
      if (tail == null) return null;
      stack.removeLast();
      if (!emit(
        'end loop',
        numbered: true,
        indent: stack.length,
        comment: tail.comment,
      )) {
        return null;
      }
      i = tail.end;
      continue;
    }

    if (name == 'Comment' || name == 'COMMENT') {
      final arg = _readBalanced(stripped, cmdEnd, '{', '}');
      if (arg == null) return null;
      final cleaned = _cleanInline(arg.body);
      if (cleaned == null) return null;
      final line = cleaned.isEmpty ? '//' : '// $cleaned';
      if (!emit(line, numbered: false, indent: stack.length)) {
        return null;
      }
      i = _skipWs(stripped, arg.end);
      continue;
    }

    if (name == 'State' ||
        name == 'STATE' ||
        name == 'Statex' ||
        name == 'STATEX') {
      final numbered = name == 'State' || name == 'STATE';
      final next = _nextStructuralCommand(stripped, cmdEnd);
      final rawSeg = stripped.substring(cmdEnd, next?.start ?? stripped.length);
      final split = _splitTrailingComment(rawSeg);
      if (split == null) return null;
      final body = _cleanInline(split.body);
      final comment = split.comment == null ? null : _cleanInline(split.comment!);
      if (body == null || (split.comment != null && comment == null)) {
        return null;
      }
      if (body.isEmpty) {
        if (comment != null && comment.isNotEmpty) {
          if (!emit('// $comment', numbered: numbered, indent: stack.length)) {
            return null;
          }
        } else if (numbered) {
          return null;
        }
      } else {
        if (!emit(
          body,
          numbered: numbered,
          indent: stack.length,
          comment: comment,
        )) {
          return null;
        }
      }
      i = next?.start ?? stripped.length;
      continue;
    }

    return null;
  }

  if (stack.isNotEmpty || lines.isEmpty) return null;
  return lines.join('\n');
}
