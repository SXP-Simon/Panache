import 'verb_literal.dart';

// Bounded physics-package aliases. Semantics follow physics.pdf §2.1 / §2.5 / §2.6:
// https://mirrors.ctan.org/macros/latex/contrib/physics/physics.pdf
// Mixed partial derivatives and bounded Dirac/commutator/vector macros are
// supported; starred forms, multi-variable \dv, and long-form \dv{x}(f(x)) stay intact.
const _maxSource = 32768;
const _maxGroup = 4096;
const _maxDepth = 16;
final _command = RegExp(r'\\([A-Za-z]+|[^A-Za-z])');
final _derivativeOrder = RegExp(r'\[([1-9]\d?|[A-Za-z])\]');
final _integerOrder = RegExp(r'^[1-9]\d?$');
const _literalCommands = {
  ...latexTextBoxCommands,
  'operatorname',
  'ce',
};
const _variablePattern =
    r'(?:[A-Za-zΑ-Ωα-ωϑϕϖϱϵϰ]|\\[A-Za-z]+)(?:_(?:[A-Za-z0-9]|\{(?:[A-Za-z0-9]{1,16}|\\[A-Za-z]+)\}))?';
final _variable = RegExp('^$_variablePattern\$');
final _variableWithPower = RegExp(
  '^($_variablePattern)(?:\\^(?:([1-9]\\d?)|\\{([1-9]\\d?)\\}))?\$',
);
const _physicsCommands = {
  'dv',
  'pdv',
  'abs',
  'norm',
  'braket',
  'expval',
  'ketbra',
  'mel',
  'matrixel',
  'comm',
  'acomm',
  'va',
  'vb',
  'vu',
};

int _skipSpace(String source, int offset) {
  while (offset < source.length && source[offset].trim().isEmpty) {
    offset++;
  }
  return offset;
}

({String body, int end})? _groupAt(String source, int offset) {
  final start = _skipSpace(source, offset);
  if (start >= source.length || source[start] != '{') return null;
  var depth = 1;
  for (var cursor = start + 1; cursor < source.length; cursor++) {
    if (cursor - start > _maxGroup) return null;
    if (source[cursor] == r'\') {
      final verbEnd = skipProtectedVerbEnd(source, cursor);
      if (verbEnd != null) {
        if (verbEnd - start > _maxGroup) return null;
        cursor = verbEnd - 1;
        continue;
      }
      cursor++;
    } else if (source[cursor] == '{') {
      if (++depth > _maxDepth) return null;
    } else if (source[cursor] == '}' && --depth == 0) {
      return (body: source.substring(start + 1, cursor), end: cursor + 1);
    }
  }
  return null;
}

String? _readDerivative(
  String source,
  int offset,
  String name,
  int depth,
  void Function(String) write,
) {
  var order = '';
  offset = _skipSpace(source, offset);
  if (source.startsWith('[', offset)) {
    final option = _derivativeOrder.matchAsPrefix(source, offset);
    if (option == null) return null;
    order = option[1]!;
    offset = option.end;
  }

  final first = _groupAt(source, offset);
  if (first == null || first.body.trim().isEmpty) return null;

  final groups = <({String body, int end})>[first];
  final maxGroups = name == 'pdv' ? 5 : 2;
  var end = first.end;
  while (groups.length < maxGroups) {
    final nextOffset = _skipSpace(source, end);
    if (nextOffset >= source.length || source[nextOffset] != '{') break;
    final next = _groupAt(source, nextOffset);
    if (next == null || next.body.trim().isEmpty) return null;
    groups.add(next);
    end = next.end;
  }

  final tailOffset = _skipSpace(source, end);
  final tail = tailOffset < source.length ? source[tailOffset] : '';
  if (tail == '{' || tail == '(' || tail == '[') return null;

  if (name == 'pdv' && groups.length >= 3) {
    final body = _normalizeFragment(groups.first.body, depth + 1);
    if (body == null) return null;
    var sumOrder = 0;
    final denominator = StringBuffer();
    for (final group in groups.skip(1)) {
      final match = _variableWithPower.firstMatch(group.body.trim());
      if (match == null) return null;
      final base = match[1]!;
      final exp = int.parse(match[2] ?? match[3] ?? '1');
      sumOrder += exp;
      if (sumOrder > 99) return null;
      if (base.contains('_') && exp > 1) {
        denominator.write('\\partial $base^{$exp}');
      } else {
        denominator.write('\\partial{$base}');
        if (exp > 1) denominator.write('^{$exp}');
      }
    }
    if (order.isNotEmpty &&
        (!_integerOrder.hasMatch(order) || int.parse(order) != sumOrder)) {
      return null;
    }
    write('\\frac{\\partial^{$sumOrder}{$body}}{$denominator}');
    return '$end';
  }

  final operand = groups.length == 2 ? groups.first.body : null;
  final variable = (groups.length == 2 ? groups[1].body : groups[0].body).trim();
  if (!_variable.hasMatch(variable)) return null;
  final body = operand == null ? '' : _normalizeFragment(operand, depth + 1);
  if (body == null) return null;
  final differential = name == 'dv' ? r'\mathrm{d}' : r'\partial';
  final power = order.isNotEmpty && order != '1' ? '^{$order}' : '';
  final numerator = body.isEmpty ? '' : '{$body}';
  final denomVar =
      variable.contains('_') && power.isNotEmpty ? ' $variable' : '{$variable}';
  write('\\frac{$differential$power$numerator}{$differential$denomVar$power}');
  return '$end';
}

({List<String> args, int end})? _readBracedArgs(
  String source,
  int offset,
  int minCount,
  int maxCount,
) {
  final args = <String>[];
  var cursor = offset;
  while (args.length < maxCount) {
    final nextOffset = _skipSpace(source, cursor);
    if (nextOffset >= source.length || source[nextOffset] != '{') {
      if (args.length >= minCount) break;
      return null;
    }
    final group = _groupAt(source, nextOffset);
    if (group == null || group.body.trim().isEmpty) return null;
    args.add(group.body);
    cursor = group.end;
  }
  final tailOffset = _skipSpace(source, cursor);
  if (tailOffset < source.length && source[tailOffset] == '{') return null;
  return (args: args, end: cursor);
}

String? _normalizeFragment(String source, int depth) {
  if (depth > _maxDepth) return null;
  final result = StringBuffer();
  var cursor = 0, scan = 0;
  while (scan < source.length) {
    final matches = _command.allMatches(source, scan).iterator;
    if (!matches.moveNext()) break;
    final match = matches.current;
    scan = match.end;
    final name = match[1]!;
    if (name == 'verb') {
      scan =
          skipProtectedVerbEnd(source, match.start) ??
          (_groupAt(source, scan)?.end ?? scan);
      continue;
    }
    if (_literalCommands.contains(name)) {
      scan = _groupAt(source, scan)?.end ?? scan;
      continue;
    }
    if (!_physicsCommands.contains(name)) continue;

    String? replacement;
    int? consumedEnd;

    if (name == 'dv' || name == 'pdv') {
      final out = StringBuffer();
      final endText = _readDerivative(source, scan, name, depth, out.write);
      if (endText == null) return null;
      replacement = out.toString();
      consumedEnd = int.parse(endText);
    } else if (name == 'abs' || name == 'norm') {
      final first = _groupAt(source, scan);
      if (first == null || first.body.trim().isEmpty) return null;
      final body = _normalizeFragment(first.body, depth + 1);
      if (body == null) return null;
      final delimiter = name == 'abs' ? '|' : r'\Vert';
      replacement = '\\left$delimiter{$body}\\right$delimiter';
      consumedEnd = first.end;
    } else if (name == 'braket') {
      final afterName = _skipSpace(source, scan);
      if (afterName < source.length && source[afterName] == '*') return null;
      final first = _groupAt(source, afterName);
      if (first == null || first.body.trim().isEmpty) return null;
      final secondOffset = _skipSpace(source, first.end);
      if (secondOffset >= source.length || source[secondOffset] != '{') {
        // Leave native 1-arg \braket{\psi|\phi} for KaTeX while still
        // normalizing nested physics macros and keeping atomic rollback.
        final inner = _normalizeFragment(first.body, depth + 1);
        if (inner == null) return null;
        if (inner == first.body) {
          scan = first.end;
          continue;
        }
        final prefix = source.substring(
          match.start,
          first.end - first.body.length - 1,
        );
        replacement = '$prefix$inner}';
        consumedEnd = first.end;
      } else {
        final second = _groupAt(source, secondOffset);
        if (second == null || second.body.trim().isEmpty) return null;
        final thirdOffset = _skipSpace(source, second.end);
        if (thirdOffset < source.length && source[thirdOffset] == '{') {
          return null;
        }
        final a = _normalizeFragment(first.body, depth + 1);
        final b = _normalizeFragment(second.body, depth + 1);
        if (a == null || b == null) return null;
        replacement = '\\left\\langle{$a}\\middle|{$b}\\right\\rangle';
        consumedEnd = second.end;
      }
    } else if (name == 'expval') {
      final afterName = _skipSpace(source, scan);
      if (afterName < source.length &&
          (source[afterName] == '*' || source[afterName] == '[')) {
        return null;
      }
      final parsed = _readBracedArgs(source, afterName, 1, 2);
      if (parsed == null) return null;
      final a = _normalizeFragment(parsed.args[0], depth + 1);
      if (a == null) return null;
      if (parsed.args.length == 1) {
        replacement = '\\left\\langle{$a}\\right\\rangle';
      } else {
        final psi = _normalizeFragment(parsed.args[1], depth + 1);
        if (psi == null) return null;
        replacement =
            '\\left\\langle{$psi}\\middle|{$a}\\middle|{$psi}\\right\\rangle';
      }
      consumedEnd = parsed.end;
    } else if (name == 'ketbra') {
      final parsed = _readBracedArgs(source, scan, 2, 2);
      if (parsed == null) return null;
      final a = _normalizeFragment(parsed.args[0], depth + 1);
      final b = _normalizeFragment(parsed.args[1], depth + 1);
      if (a == null || b == null) return null;
      replacement = '\\left|{$a}\\right\\rangle\\left\\langle{$b}\\right|';
      consumedEnd = parsed.end;
    } else if (name == 'mel' || name == 'matrixel') {
      final parsed = _readBracedArgs(source, scan, 3, 3);
      if (parsed == null) return null;
      final a = _normalizeFragment(parsed.args[0], depth + 1);
      final b = _normalizeFragment(parsed.args[1], depth + 1);
      final c = _normalizeFragment(parsed.args[2], depth + 1);
      if (a == null || b == null || c == null) return null;
      replacement =
          '\\left\\langle{$a}\\middle|{$b}\\middle|{$c}\\right\\rangle';
      consumedEnd = parsed.end;
    } else if (name == 'comm' || name == 'acomm') {
      final afterName = _skipSpace(source, scan);
      if (afterName < source.length &&
          (source[afterName] == '*' || source[afterName] == '[')) {
        return null;
      }
      final parsed = _readBracedArgs(source, afterName, 2, 2);
      if (parsed == null) return null;
      final a = _normalizeFragment(parsed.args[0], depth + 1);
      final b = _normalizeFragment(parsed.args[1], depth + 1);
      if (a == null || b == null) return null;
      replacement = name == 'comm'
          ? '\\left[{$a},{$b}\\right]'
          : '\\left\\{{$a},{$b}\\right\\}';
      consumedEnd = parsed.end;
    } else {
      // \va, \vb, \vu
      final afterName = _skipSpace(source, scan);
      if (afterName < source.length && source[afterName] == '*') return null;
      final parsed = _readBracedArgs(source, afterName, 1, 1);
      if (parsed == null) return null;
      final a = _normalizeFragment(parsed.args[0], depth + 1);
      if (a == null) return null;
      replacement = switch (name) {
        'va' => '\\vec{$a}',
        'vb' => '\\boldsymbol{$a}',
        _ => '\\hat{\\boldsymbol{$a}}',
      };
      consumedEnd = parsed.end;
    }

    result.write(source.substring(cursor, match.start));
    result.write(replacement);
    cursor = consumedEnd;
    scan = consumedEnd;
  }
  result.write(source.substring(cursor));
  return result.toString();
}

String? tryNormalizePhysicsLatex(String source) {
  if (source.length > _maxSource) return null;
  return _normalizeFragment(source, 0);
}

String normalizePhysicsLatex(String source) =>
    tryNormalizePhysicsLatex(source) ?? source;
