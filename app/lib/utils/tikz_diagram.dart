/// tikzcd 与显式坐标 tikzpicture 交换图：解析为对象、态射和标签，交给手写引擎排版。
library;

import 'dart:convert';

import '../tex_packages/tex_package_syntax.dart';
import 'math_segments.dart';
import 'tikz_options.dart';

// The engine rejects larger diagrams, so they keep their source here.
const _maxItems = 128, _maxCells = 32, _maxLabels = 8, _maxBlock = 15000;

final _opening = RegExp(r'\\\\|\\%|%[^\n]*|\\begin\{(tikzcd|tikzpicture)\}');
final _comment = RegExp(r'(\\[\s\S])|%[^\n]*(?:\n[ \t]*)?');
final _spaces = RegExp(r'\s*');

/// Converts [source] with [formula], drawing the commutative diagrams in it.
/// Cells and labels go through the same [formula]. Returns null, so that the
/// whole source stays editable, when any part of a diagram has no counterpart.
String? convertTikzDiagrams(String source, String? Function(String) formula) {
  if (!source.contains(r'\begin{tikz')) return formula(source);
  final blocks = <String>[];
  final rest = StringBuffer();
  var cursor = 0;
  try {
    for (final match in _opening.allMatches(source)) {
      final name = match[1];
      if (name == null || match.start < cursor) continue;
      final end = texEnvironmentEnd(source, match.end, name);
      if (end == null) return null;
      final body = source
          .substring(match.end, end - '\\end{$name}'.length)
          .replaceAllMapped(_comment, (m) => m[1] ?? '');
      final diagram = name == 'tikzcd'
          ? _Grid(body, formula).toJson()
          : _Picture(body, formula).toJson();
      final json = jsonEncode(diagram);
      if (json.length > _maxBlock) return null;
      rest
        ..write(source.substring(cursor, match.start))
        ..write('\\text{${_marker(blocks.length)}}');
      blocks.add('⟦ diagram: $json ⟧');
      cursor = end;
    }
  } on FormatException {
    return null;
  }
  if (blocks.isEmpty) return formula(source);
  rest.write(source.substring(cursor));
  final surroundings = rest.toString().trim();
  if (blocks.length == 1 && surroundings == '\\text{${_marker(0)}}') {
    return blocks.single;
  }
  var output = formula(surroundings);
  for (var i = 0; output != null && i < blocks.length; i++) {
    final parts = output.split(_marker(i));
    // A diagram takes its own space on the line; it cannot sit in a table cell.
    final before = parts.first;
    if (parts.length != 2 ||
        '⟦'.allMatches(before).length != '⟧'.allMatches(before).length) {
      return null;
    }
    output = parts.join(blocks[i]);
  }
  return output;
}

String _marker(int index) => 'PNCHDGM${index}END';

abstract class _Diagram {
  _Diagram(this.source, this._formula);
  final String source;
  final String? Function(String) _formula;
  final nodes = <List<Object>>[];
  final edges = <Map<String, Object>>[];
  int cursor = 0;

  String formula(String tex) {
    if (tex.trim().isEmpty) return '';
    final text = _formula(tex)?.trim();
    if (text == null || text.contains(RegExp(r'[\x00-\x1f\x7f-\x9f]'))) {
      unsupportedTikz('formula $tex');
    }
    return text;
  }

  int addNode(double a, double b, String text) {
    final at = [tikzNumber(a), tikzNumber(b)];
    if (at.any((v) => v.abs() > 1000) ||
        nodes.any((node) => node[0] == at[0] && node[1] == at[1])) {
      unsupportedTikz('node position');
    }
    nodes.add([...at, text]);
    return nodes.length - 1;
  }

  void addEdge(TikzArrow arrow, int from, int to) {
    if (from == to || arrow.labels.length > _maxLabels) unsupportedTikz('edge');
    edges.add(arrow.toJson(from, to, formula));
  }

  Map<String, Object> get header => const {};
  Map<String, Object> toJson() {
    if (nodes.isEmpty || nodes.length > _maxItems || edges.length > _maxItems) {
      unsupportedTikz('diagram size');
    }
    return {...header, 'nodes': nodes, 'edges': edges};
  }

  bool get atEnd => cursor >= source.length;
  void skipSpaces() => cursor = _spaces.matchAsPrefix(source, cursor)!.end;

  String? take(Pattern pattern) {
    skipSpaces();
    final match = pattern.matchAsPrefix(source, cursor);
    if (match == null) return null;
    cursor = match.end;
    return match[0];
  }

  /// The contents of the group that starts here with [open], if any.
  String? group(String open) {
    skipSpaces();
    if (!source.startsWith(open, cursor)) return null;
    final start = cursor;
    cursor = tikzGroupEnd(source, start);
    return source.substring(start + 1, cursor - 1);
  }

  List<TikzOption> options() {
    final result = <TikzOption>[];
    for (var list = group('['); list != null; list = group('[')) {
      result.addAll(TikzOption.parse(list));
    }
    return result;
  }
}

const _rowGaps = {
  'tiny': 0.45, 'small': 0.9, 'scriptsize': 1.35, 'normal': 1.8,
  'large': 2.7, 'huge': 3.6,
};
const _columnGaps = {
  'tiny': 0.6, 'small': 1.2, 'scriptsize': 1.8, 'normal': 2.4,
  'large': 3.6, 'huge': 4.8,
};
const _shorthands = {
  r'\rar': 'r', r'\lar': 'l', r'\dar': 'd', r'\uar': 'u',
  r'\drar': 'dr', r'\dlar': 'dl', r'\urar': 'ur', r'\ular': 'ul',
};
final _direction = RegExp(r'^[rlud]+$');
final _cellName = RegExp(r'^(\d+)-(\d+)$');

typedef _Cell = ({int row, int column});

class _Grid extends _Diagram {
  _Grid(super.source, super.formula) {
    for (final option in options()) {
      _environmentOption(option);
    }
    _readCells();
    _place();
  }

  double rowGap = _rowGaps['normal']!, columnGap = _columnGaps['normal']!;
  final _centers = <String, bool>{};
  final _defaults = <TikzOption>[];
  final _rows = <List<StringBuffer>>[
    [StringBuffer()],
  ];
  final _arrows = <({_Cell from, _Cell to, TikzArrow arrow})>[];

  @override
  Map<String, Object> get header => {
    'grid': [tikzNumber(rowGap), tikzNumber(columnGap)],
    if (_centers.containsValue(true)) 'centers': true,
  };

  void _environmentOption(TikzOption option) {
    switch (option.key) {
      case 'row sep':
        rowGap = _gap(option, _rowGaps, 'row');
      case 'column sep':
        columnGap = _gap(option, _columnGaps, 'column');
      case 'sep':
        rowGap = _gap(option, _rowGaps, 'row');
        columnGap = _gap(option, _columnGaps, 'column');
      case 'arrows':
        _defaults.addAll(TikzOption.parse(option.value ?? ''));
      case 'cramped':
        option.flag;
      case 'baseline':
        break;
      default:
        unsupportedTikz(option.key);
    }
  }

  double _gap(TikzOption option, Map<String, double> names, String axis) {
    final parts = (option.value ?? '').split(',').map((p) => p.trim()).toList();
    final centered = parts.length == 2 && parts[1] == 'between origins';
    if (parts.length > 1 && !centered) unsupportedTikz('$axis sep');
    _centers[axis] = centered;
    final gap = names[parts.first] ?? tikzLength(parts.first);
    if (gap < 0 || gap > 40) unsupportedTikz('$axis sep');
    return gap;
  }

  void _readCells() {
    var environments = 0;
    while (!atEnd) {
      final c = source[cursor];
      if (c == '{') {
        final start = cursor;
        cursor = tikzGroupEnd(source, cursor);
        _rows.last.last.write(source.substring(start, cursor));
        continue;
      }
      if (c == '&' && environments == 0) {
        cursor++;
        _rows.last.add(StringBuffer());
        continue;
      }
      final token = texToken.matchAsPrefix(source, cursor)?[0];
      cursor += token?.length ?? 1;
      if (token == r'\begin') environments++;
      if (token == r'\end') environments--;
      if (token == null || environments > 0) {
        _rows.last.last.write(token ?? c);
      } else if (token == r'\\') {
        // Extra space after one row has no place in a uniform grid.
        if (take(RegExp(r'[\[*]')) != null) unsupportedTikz('row length');
        _rows.add([StringBuffer()]);
      } else if (token == r'\arrow' || token == r'\ar') {
        skipSpaces();
        if (atEnd || source[cursor] != '[') unsupportedTikz(token);
        _readArrow(const []);
      } else if (_shorthands[token] case final direction?) {
        _readArrow([TikzOption(direction)]);
      } else {
        _rows.last.last.write(token);
      }
    }
  }

  void _readArrow(List<TikzOption> leading) {
    final here = (row: _rows.length - 1, column: _rows.last.length - 1);
    var from = here;
    _Cell? to;
    final style = [..._defaults];
    // Only the first list belongs to the arrow. A bracket after it is content.
    final list = group('[');
    for (final option in [...leading, ...TikzOption.parse(list ?? '')]) {
      if (option.label == null &&
          option.value == null &&
          _direction.hasMatch(option.key)) {
        if (to != null) unsupportedTikz('two targets');
        int steps(String c) => c.allMatches(option.key).length;
        to = (
          row: here.row + steps('d') - steps('u'),
          column: here.column + steps('r') - steps('l'),
        );
      } else if (option.key == 'from' || option.key == 'to') {
        final cell = _cellName.firstMatch(option.value ?? '');
        if (cell == null) unsupportedTikz('${option.key}=${option.value}');
        final named = (row: int.parse(cell[1]!) - 1, column: int.parse(cell[2]!) - 1);
        if (option.key == 'from') {
          from = named;
        } else {
          to = named;
        }
      } else {
        style.add(option);
      }
    }
    if (to == null) unsupportedTikz('arrow without target');
    _arrows.add((from: from, to: to, arrow: TikzArrow(style)));
  }

  void _place() {
    final ends = {
      for (final arrow in _arrows) ...[arrow.from, arrow.to],
    };
    if (_rows.length > _maxCells || _rows.any((row) => row.length > _maxCells)) {
      unsupportedTikz('grid size');
    }
    if (_centers.length == 2 && _centers.values.toSet().length == 2 ||
        _centers.length == 1 && _centers.values.single) {
      unsupportedTikz('mixed separations');
    }
    final index = <_Cell, int>{};
    for (var row = 0; row < _rows.length; row++) {
      for (var column = 0; column < _rows[row].length; column++) {
        final cell = (row: row, column: column);
        final text = '${_rows[row][column]}'.trim();
        // A cell that starts with `|` carries matrix options, not content.
        if (text.startsWith('|')) unsupportedTikz('cell options');
        if (text.isEmpty && !ends.contains(cell)) continue;
        index[cell] = addNode(row.toDouble(), column.toDouble(), formula(text));
      }
    }
    for (final (:from, :to, :arrow) in _arrows) {
      final a = index[from], b = index[to];
      if (a == null || b == null) unsupportedTikz('arrow to a missing cell');
      addEdge(arrow, a, b);
    }
  }
}

final _command = RegExp(r'\\(?:node|draw|path)(?![A-Za-z])');
final _coordinate = RegExp(r'^([^,]+),([^,]+)$');
final _operation = RegExp(r'--|(?:to|edge)(?![A-Za-z])');
final _nodeWord = RegExp(r'node(?![A-Za-z])');
final _at = RegExp(r'at(?![A-Za-z])');
final _mathText = RegExp(r'^\$((?:\\[\s\S]|[^\\$])+)\$$');

/// Named nodes at explicit coordinates, joined by `--`, `to` or `edge`.
class _Picture extends _Diagram {
  _Picture(super.source, super.formula) {
    for (final option in options()) {
      _pictureOption(option);
    }
    // Reject options no path would otherwise read.
    TikzArrow(_defaults, head: 'none');
    while (true) {
      while (take(';') != null) {}
      if (atEnd) break;
      final command = take(_command);
      if (command == null) unsupportedTikz('statement');
      if (command == r'\node') {
        _readNode();
      } else {
        _readPath(drawn: command == r'\draw');
      }
      if (take(';') == null) unsupportedTikz('statement end');
    }
  }

  double _x = tikzLength('1cm'), _y = tikzLength('1cm');
  double _scaleX = 1, _scaleY = 1;
  final _defaults = <TikzOption>[];
  final _names = <String, int>{};

  void _pictureOption(TikzOption option) {
    switch (option.key) {
      case 'scale':
        _scaleX *= option.number;
        _scaleY *= option.number;
      case 'xscale':
        _scaleX *= option.number;
      case 'yscale':
        _scaleY *= option.number;
      case 'x':
        _x = tikzLength(option.value ?? '');
      case 'y':
        _y = tikzLength(option.value ?? '');
      case 'baseline':
        break;
      case 'every node/.style':
        _onlySpacing(TikzOption.parse(option.value ?? ''));
      default:
        _defaults.add(option);
    }
  }

  void _onlySpacing(List<TikzOption> options) {
    for (final option in options) {
      if (!tikzSpacingKeys.contains(option.key)) unsupportedTikz(option.key);
    }
  }

  double _coordinateValue(String source, double unit, double scale) {
    final number = double.tryParse(source.trim());
    return (number == null ? tikzLength(source) : number * unit) * scale;
  }

  void _readNode() {
    String? name;
    (double, double)? at;
    while (true) {
      _onlySpacing(options());
      if (take(_at) != null) {
        final match = _coordinate.firstMatch(group('(') ?? '');
        if (match == null || at != null) unsupportedTikz('coordinate');
        at = (
          _coordinateValue(match[1]!, _x, _scaleX),
          _coordinateValue(match[2]!, _y, _scaleY),
        );
      } else if (group('(') case final value?) {
        if (name != null) unsupportedTikz('node name');
        name = value.trim();
      } else {
        break;
      }
    }
    final text = group('{');
    if (text == null || at == null || _names.containsKey(name)) {
      unsupportedTikz('node');
    }
    final index = addNode(at.$1, at.$2, formula(_nodeText(text)));
    if (name != null) _names[name] = index;
  }

  /// Node text is horizontal material: a whole `$…$` formula, or plain words.
  String _nodeText(String source) {
    final text = source.trim();
    final math = _mathText.firstMatch(text);
    if (math != null) return math[1]!;
    if (text.contains(RegExp(r'[\\$&%#_^{}~]'))) unsupportedTikz('node text');
    return text.isEmpty ? '' : '\\text{$text}';
  }

  int? _reference() {
    final name = group('(');
    if (name == null) return null;
    return _names[name.trim()] ?? unsupportedTikz('reference ($name)');
  }

  void _readPath({required bool drawn}) {
    final shared = [..._defaults, ...options()];
    var from = _reference() ?? unsupportedTikz('path start');
    final path = <({int from, int to, TikzArrow arrow})>[];
    final edgesHere = <({int from, int to, TikzArrow arrow})>[];
    for (var word = take(_operation); word != null; word = take(_operation)) {
      final own = word == '--' ? const <TikzOption>[] : options();
      final arrow = TikzArrow([...shared, ...own], head: 'none', quoted: _nodeText);
      _readLabels(arrow);
      final to = _reference() ?? unsupportedTikz('path target');
      if (word == 'edge') {
        // Every edge leaves from the current point and does not move it.
        edgesHere.add((from: from, to: to, arrow: arrow));
        continue;
      }
      if (!drawn || (word == '--' && arrow.bend != 0)) unsupportedTikz('path');
      // A node after the target sits at the target unless it names a position.
      if (_readLabels(arrow).any((label) => !label.placed)) {
        unsupportedTikz('node at the end of a path');
      }
      path.add((from: from, to: to, arrow: arrow));
      from = to;
    }
    if (path.isEmpty && edgesHere.isEmpty) unsupportedTikz('path');
    // One connected path has a single tail and a single head.
    for (final segment in path) {
      if (segment != path.first) segment.arrow.tail = 'none';
      if (segment != path.last) segment.arrow.head = 'none';
    }
    for (final edge in [...path, ...edgesHere]) {
      addEdge(edge.arrow, edge.from, edge.to);
    }
  }

  List<TikzLabel> _readLabels(TikzArrow arrow) {
    final labels = <TikzLabel>[];
    while (take(_nodeWord) != null) {
      final style = options();
      final text = group('{');
      if (text == null) unsupportedTikz('label');
      labels.add(arrow.addNode(_nodeText(text), style));
    }
    return labels;
  }
}
