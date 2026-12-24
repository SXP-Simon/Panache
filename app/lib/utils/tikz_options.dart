/// TikZ 选项表与箭头语义：只接受能如实画出的写法，其余抛出 [FormatException]，由调用方整图保留原文。
library;

Never unsupportedTikz(String what) => throw FormatException('Unsupported TikZ: $what');

/// Index just after the group opened at [start].
int tikzGroupEnd(String source, int start) {
  final open = source[start];
  final close = const {'{': '}', '[': ']', '(': ')', '"': '"'}[open]!;
  for (var i = start + 1; i < source.length; i++) {
    final c = source[i];
    if (c == r'\') {
      i++;
    } else if (c == close) {
      return i + 1;
    } else if (c == '{' || (open == '[' && (c == '[' || c == '"'))) {
      i = tikzGroupEnd(source, i) - 1;
    }
  }
  unsupportedTikz('unbalanced $open');
}

/// Splits at [separator] outside braces, brackets and quoted labels.
List<String> _split(String source, String separator) {
  final parts = <String>[];
  var start = 0;
  for (var i = 0; i < source.length; i++) {
    final c = source[i];
    if (c == r'\') {
      i++;
    } else if (c == separator) {
      parts.add(source.substring(start, i));
      start = i + 1;
    } else if (c == '{' || c == '[' || c == '"') {
      i = tikzGroupEnd(source, i) - 1;
    }
  }
  return parts..add(source.substring(start));
}

String _unbraced(String source) {
  final value = source.trim();
  return value.startsWith('{') && tikzGroupEnd(value, 0) == value.length
      ? value.substring(1, value.length - 1).trim()
      : value;
}

/// One entry of an option list: `key`, `key=value`, or a quoted label whose
/// own options follow it.
class TikzOption {
  const TikzOption(this.key, {this.value, this.label, this.options = const []});
  final String key;
  final String? value, label;
  final List<TikzOption> options;

  static List<TikzOption> parse(String source) => [
    for (final entry in _split(source, ','))
      if (entry.trim().isNotEmpty) _entry(entry.trim()),
  ];

  static TikzOption _entry(String entry) {
    if (entry.startsWith('"')) {
      final end = tikzGroupEnd(entry, 0);
      var rest = entry.substring(end).trim();
      final swap = rest.startsWith("'");
      if (swap) rest = rest.substring(1);
      return TikzOption(
        '"',
        label: entry.substring(1, end - 1),
        options: [if (swap) const TikzOption('swap'), ...parse(_unbraced(rest))],
      );
    }
    final parts = _split(entry, '=');
    return TikzOption(
      parts.first.trim().replaceAll(RegExp(r'\s+'), ' '),
      value: parts.length == 1 ? null : _unbraced(entry.substring(parts.first.length + 1)),
    );
  }

  /// The option as a plain switch. A value it does not take is never dropped.
  String get flag => value == null ? key : unsupportedTikz('$key=$value');

  double get number =>
      double.tryParse(value ?? '') ?? unsupportedTikz('$key=$value');
}

const _emPerUnit = {
  'em': 1.0,
  'ex': 0.4306,
  'pt': 0.1,
  'bp': 0.10037,
  'pc': 1.2,
  'mm': 0.28453,
  'cm': 2.84528,
  'in': 7.227,
};
final _length = RegExp(r'^([+-]?(?:\d+\.?\d*|\.\d+)) ?(em|ex|pt|bp|pc|mm|cm|in)$');

/// A TeX length in em of ten-point type.
double tikzLength(String source) {
  final match = _length.firstMatch(source.trim());
  if (match == null) unsupportedTikz('length $source');
  return double.parse(match[1]!) * _emPerUnit[match[2]]!;
}

/// Three decimals keep the wire format compact. Whole numbers are integers so
/// that native and JavaScript builds write the same text.
num tikzNumber(double value) {
  // Coordinates have the widest range of all fields. Check before scaling
  // so neither NaN nor a large finite coordinate can overflow round().
  if (!value.isFinite || value.abs() > 1000) unsupportedTikz('number $value');
  final rounded = (value * 1000).round() / 1000;
  return rounded == rounded.truncateToDouble() ? rounded.toInt() : rounded;
}

const _positions = {
  'at start': 0.0,
  'very near start': 0.125,
  'near start': 0.25,
  'midway': 0.5,
  'near end': 0.75,
  'very near end': 0.875,
  'at end': 1.0,
};
const _compass = {
  'above': [0, 1],
  'below': [0, -1],
  'left': [-1, 0],
  'right': [1, 0],
  'above left': [-1, 1],
  'above right': [1, 1],
  'below left': [-1, -1],
  'below right': [1, -1],
};

/// These only pad a shape. The engine spaces handwriting from its measured ink.
const tikzSpacingKeys = {'inner sep', 'outer sep'};

class TikzLabel {
  /// [side] is `left` or `right` of the direction of travel, `center`, or a
  /// compass direction.
  TikzLabel(this.source, this.side);
  final String source;
  Object side;
  double at = 0.5;
  bool sloped = false, placed = false;

  /// Whether [option] describes a label. Unknown values throw.
  bool accept(TikzOption option) {
    if (option.key == 'pos') {
      at = option.number;
      if (at < 0 || at > 1) unsupportedTikz('pos=$at');
      placed = true;
      return true;
    }
    if (option.key == 'anchor' && option.value == 'center') {
      side = 'center';
      return true;
    }
    if (option.key == 'fill' && option.value == 'white') return true;
    if (option.key == 'auto' && option.value != null) {
      if (option.value != 'left' && option.value != 'right') return false;
      side = option.value!;
      return true;
    }
    if (tikzSpacingKeys.contains(option.key)) return true;
    final position = _positions[option.key], compass = _compass[option.key];
    if (position != null) {
      at = position;
      placed = true;
    } else if (compass != null) {
      side = {'toward': compass};
    } else if (option.key == 'description') {
      side = 'center';
    } else if (option.key == 'sloped') {
      sloped = true;
    } else if (option.key == 'auto') {
      side = 'left';
    } else if (option.key == 'swap') {
      if (side is String) {
        side = const {'left': 'right', 'right': 'left'}[side] ?? side;
      }
    } else {
      return false;
    }
    option.flag;
    return true;
  }

  Map<String, Object> toJson(String Function(String) formula) => {
    'text': formula(source),
    if (at != 0.5) 'at': tikzNumber(at),
    if (side != 'left') 'side': side,
    if (sloped) 'sloped': true,
  };
}

final _tip = RegExp(r'^-\{?(?:to|To|stealth|Stealth|latex|Latex)\}?$');

/// `(tail, head)` of every supported arrow specification.
const _ends = {
  '-': ('none', 'none'),
  '->': ('none', 'arrow'),
  '<-': ('arrow', 'none'),
  '<->': ('arrow', 'arrow'),
  '->>': ('none', 'two'),
  '>->': ('feather', 'arrow'),
  '|->': ('bar', 'arrow'),
  'dash': ('none', 'none'),
  'rightarrow': ('none', 'arrow'),
  'leftarrow': ('arrow', 'none'),
  'leftrightarrow': ('arrow', 'arrow'),
  'Rightarrow': ('none', 'arrow'),
  'Leftarrow': ('arrow', 'none'),
  'Leftrightarrow': ('arrow', 'arrow'),
  'equal': ('none', 'none'),
  'equals': ('none', 'none'),
  'hookrightarrow': ('hook-left', 'arrow'),
  'twoheadrightarrow': ('none', 'two'),
  'rightarrowtail': ('feather', 'arrow'),
  'mapsto': ('bar', 'arrow'),
  'dashrightarrow': ('none', 'arrow'),
};
const _tails = {
  'no tail': 'none',
  'tail': 'feather',
  'maps to': 'bar',
  'hook': 'hook-left',
  "hook'": 'hook-right',
};
const _heads = {'no head': 'none', 'two heads': 'two'};
const _lines = {
  'dashed': 'dashed',
  'dashrightarrow': 'dashed',
  'dotted': 'dotted',
  'double': 'double',
  'Rightarrow': 'double',
  'Leftarrow': 'double',
  'Leftrightarrow': 'double',
  'equal': 'double',
  'equals': 'double',
};

class TikzArrow {
  /// [quoted] reads a quoted label. tikz-cd sets it as a formula, the default.
  TikzArrow(
    Iterable<TikzOption> options, {
    this.head = 'arrow',
    String Function(String)? quoted,
  }) {
    final own = <TikzOption>[];
    for (final option in options) {
      if (option.label != null) {
        own.add(option);
      } else if (!_accept(option)) {
        _inherited.add(option);
      }
    }
    // An option of the arrow itself, such as `description`, applies to all its
    // labels. Check it even when there is none.
    _styled(TikzLabel('', 'left'), const []);
    for (final option in own) {
      final source = quoted?.call(option.label!) ?? option.label!;
      labels.add(_styled(TikzLabel(source, 'left'), option.options));
    }
  }

  String line = 'solid', tail = 'none', head;
  double bend = 0, shift = 0;
  bool over = false, hidden = false;
  final labels = <TikzLabel>[];
  final _inherited = <TikzOption>[];

  /// Adds a `node` written on the path, which sits on the shaft by default.
  TikzLabel addNode(String source, List<TikzOption> options) {
    final label = _styled(TikzLabel(source, 'center'), options);
    labels.add(label);
    return label;
  }

  TikzLabel _styled(TikzLabel label, List<TikzOption> own) {
    for (final option in [..._inherited, ...own]) {
      if (!label.accept(option)) unsupportedTikz(option.key);
    }
    return label;
  }

  bool _accept(TikzOption option) {
    final key = option.key;
    switch (key) {
      case 'bend left' || 'bend right':
        final angle = option.value == null ? 30.0 : option.number;
        if (angle.abs() > 90) unsupportedTikz('$key=$angle');
        bend = key == 'bend left' ? angle : -angle;
        return true;
      case 'shift left' || 'shift right':
        final value = option.value;
        // A bare number counts tikz-cd's default step of 0.56ex.
        final steps = value == null ? 1.0 : double.tryParse(value);
        final distance = steps == null ? tikzLength(value!) : steps * 0.24;
        if (distance.abs() > 10) unsupportedTikz('$key=$value');
        shift = key == 'shift left' ? distance : -distance;
        return true;
      case 'draw' when option.value == 'none':
        hidden = true;
        return true;
      case '>':
        // The pen has one arrowhead; its printed shape carries no meaning.
        return true;
      case 'phantom':
        hidden = true;
      case 'crossing over':
        over = true;
      case 'double equal sign distance':
        break;
      default:
        final spec = _tip.hasMatch(key) ? '->' : key;
        final ends = _ends[spec];
        final newLine = _lines[spec];
        tail = _tails[spec] ?? ends?.$1 ?? tail;
        head = _heads[spec] ?? ends?.$2 ?? head;
        if (newLine != null) {
          // A dashed double shaft has no counterpart in the drawing.
          if (line != 'solid' && line != newLine) unsupportedTikz('$line $newLine');
          line = newLine;
        }
        if (ends == null &&
            newLine == null &&
            !_tails.containsKey(spec) &&
            !_heads.containsKey(spec)) {
          return false;
        }
    }
    option.flag;
    return true;
  }

  Map<String, Object> toJson(int from, int to, String Function(String) formula) => {
    'from': from,
    'to': to,
    if (bend != 0) 'bend': tikzNumber(bend),
    if (shift != 0) 'shift': tikzNumber(shift),
    if (hidden || line != 'solid') 'line': hidden ? 'none' : line,
    if (tail != 'none') 'tail': tail,
    if (head != 'arrow') 'head': head,
    if (over) 'over': true,
    if (labels.isNotEmpty)
      'labels': [for (final label in labels) label.toJson(formula)],
  };
}
