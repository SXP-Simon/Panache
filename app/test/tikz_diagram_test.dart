import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/prepare_text.dart';
import 'package:handwriting_app/utils/text_tools.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';

/// The drawing block written for [source], which must be the whole output.
Map<String, dynamic> diagram(String source) {
  final output = convertLatex(source);
  final match = RegExp(r'^⟦ diagram: (.*) ⟧$').firstMatch(output);
  if (match == null) fail('Not converted: $output');
  return jsonDecode(match[1]!) as Map<String, dynamic>;
}

String cd(String body, [String options = '']) =>
    '\\begin{tikzcd}$options $body \\end{tikzcd}';

Map<String, dynamic> arrow(String options) =>
    (diagram(cd('A \\arrow[r, $options] & B'))['edges'] as List).single
        as Map<String, dynamic>;

Map<String, dynamic> label(String options) =>
    (arrow(options)['labels'] as List).single as Map<String, dynamic>;

String picture(String paths, [String options = '']) =>
    '\\begin{tikzpicture}$options\n'
    r'\node (A) at (0,0) {$A$};'
    '\n'
    r'\node (B) at (2,1) {$B$};'
    '\n'
    r'\node (C) at (4,0) {$C$};'
    '\n$paths\n\\end{tikzpicture}';

List<dynamic> pathEdges(String paths) =>
    diagram(picture(paths))['edges'] as List<dynamic>;

void main() {
  test('invalid numeric options and coordinates keep the source intact', () {
    for (final source in [
      cd(r'A \arrow[r,bend left=NaN] & B'),
      cd(r'A \arrow[r,"f"{pos=NaN}] & B'),
      cd(r'A \arrow[r,shift right=NaN] & B'),
      picture('', '[scale=Infinity]'),
      picture('', '[scale=1e307]'),
    ]) {
      expect(convertLatex(source), source);
    }
  });

  final fixtures = (jsonDecode(
    File('../crates/handwriting-core/tests/fixtures/commutative-diagrams.json')
        .readAsStringSync(),
  ) as List<Object?>).cast<Map<String, Object?>>();
  for (final fixture in fixtures) {
    test('${fixture['id']}: source becomes the block the engine draws', () {
      final source = fixture['source']! as String;
      final prepared = fixture['prepared']! as String;
      for (final wrapped in [source, '\\[\n$source\n\\]', '\$\$$source\$\$']) {
        expect(prepareHandwritingText(wrapped), prepared);
      }
      // Preparing a draft again must not disturb the block.
      expect(prepareHandwritingText(prepared), prepared);
      expect(
        prepareHandwritingText(source, packages: builtInTexPackages()),
        prepared,
      );
      expect(findUnconvertedTexSpans(prepared), isEmpty);
    });
  }

  test('objects and labels keep the structures of ordinary formulas', () {
    final source = cd(
      r'\sqrt[k]{a} \arrow[r, "\overbrace{x+y}^{2}"] '
      r'\arrow[d, "x^3\sqrt{x}", swap] & \overset{f}{B} \\ '
      r'\binom{n}{k} \arrow[r, "\left. F \right|_{a}^{b}"] & C',
    );
    final d = diagram(source);
    expect(d['nodes'], [
      [0, 0, '⟦ root: a ; index=k ⟧'],
      [0, 1, '⟦ stack: B ; above=f ⟧'],
      [1, 0, '⟦ binom: n ; k ⟧'],
      [1, 1, 'C'],
    ]);
    expect([
      for (final edge in d['edges'] as List)
        ((edge as Map)['labels'] as List).single['text'],
    ], [
      '⟦ brace[over]: x+y ; above=2 ⟧',
      'x³√(x)',
      '⟦ eval: F ; lower=a ; upper=b ⟧',
    ]);
    final prepared = prepareHandwritingText(source);
    expect(prepareHandwritingText(prepared), prepared);
  });

  test('objects and labels convert exactly like the formulas around them', () {
    for (final tex in [
      r'\hat{\theta}_{\mathrm{MLE}}',
      r'\limsup_{k\to\infty} a_k',
      r'\operatorname{rank} A_1',
      r'\llbracket x \rrbracket',
      r'\textsc{Set}',
      r'\text{P & Q}',
    ]) {
      final plain = convertLatex('\\($tex\\)');
      expect(plain, isNot(contains(r'\')), reason: tex);
      final d = diagram(cd('{$tex} \\arrow[r, "{$tex}"] & B'));
      expect((d['nodes'] as List).first, [0, 0, plain], reason: tex);
      expect(d['edges'], [
        {'from': 0, 'to': 1, 'labels': [{'text': plain}]}, //
      ], reason: tex);
    }
  });

  test('directions, spans and explicit cells reach the intended objects', () {
    final d = diagram(cd(
      r'A \arrow[drr] \arrow[d] & B \arrow[l] & \\ '
      r'C \arrow[ur] \arrow[from=2-1, to=1-2] & & D \arrow[ul]',
    ));
    expect(d['nodes'], [
      [0, 0, 'A'],
      [0, 1, 'B'],
      [1, 0, 'C'],
      [1, 2, 'D'],
    ]);
    expect(
      [for (final e in d['edges'] as List) (e['from'], e['to'])],
      [(0, 3), (0, 2), (1, 0), (2, 1), (2, 1), (3, 1)],
    );
  });

  test('label sides, positions and quoted commas follow tikz-cd', () {
    expect(label('"f"'), {'text': 'f'});
    expect(label('"f"\''), {'text': 'f', 'side': 'right'});
    expect(label('swap, "f"'), {'text': 'f', 'side': 'right'});
    expect(label('swap, "f"\''), {'text': 'f'});
    expect(label('"f" description')['side'], 'center');
    expect(label('"f"{near start, sloped}'), {
      'text': 'f', 'at': 0.25, 'sloped': true, //
    });
    expect(label('"f" pos=.7')['at'], 0.7);
    expect(label('"{(f, g\')}"')['text'], '(f,g′)');
    expect(label('"f, g"')['text'], 'f,g');
    expect((arrow('"f", "g"\'')['labels'] as List).length, 2);
  });

  test('bends, shifts and arrow styles keep their meaning', () {
    expect(arrow('bend left')['bend'], 30);
    expect(arrow('bend right=18')['bend'], -18);
    expect(arrow('shift right=2')['shift'], -0.48);
    expect(arrow('shift left=1ex')['shift'], 0.431);
    expect(arrow("hook'")['tail'], 'hook-right');
    expect(arrow('<->')['tail'], 'arrow');
    expect(arrow('leftarrow'), containsPair('head', 'none'));
    expect(arrow('dash')['head'], 'none');
    expect(arrow('phantom, "\\simeq" description')['line'], 'none');
    expect(arrow('Rightarrow')['line'], 'double');
    expect(arrow('two heads, dashed'), {
      'from': 0, 'to': 1, 'line': 'dashed', 'head': 'two', //
    });
  });

  test('separations are read as names, lengths or distances of centers', () {
    expect(diagram(cd('A & B', '[column sep=small]'))['grid'], [1.8, 1.2]);
    expect(diagram(cd('A & B', '[sep=30pt]'))['grid'], [3, 3]);
    final centered = diagram(
      cd('A & B', '[row sep={4em,between origins}, column sep={3em,between origins}]'),
    );
    expect(centered['grid'], [4, 3]);
    expect(centered['centers'], isTrue);
  });

  test('nested matrices and comments do not split the grid', () {
    final d = diagram(cd(
      '{\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}} \\arrow[r] % & X \\\\ \n'
      '& \\begin{pmatrix} 1 & 0 \\end{pmatrix}',
    ));
    expect([for (final n in d['nodes'] as List) n.sublist(0, 2)], [
      [0, 0],
      [0, 1],
    ]);
  });

  test('coordinate pictures place named nodes and read every path form', () {
    final d = diagram(picture(r'\draw[->] (A) -- (C);', '[scale=2, x=1em]'));
    expect(d.containsKey('grid'), isFalse);
    expect(d['nodes'], [
      [0, 0, 'A'],
      [4, 5.691, 'B'],
      [8, 0, 'C'],
    ]);
    expect(pathEdges(r'\draw (A) -- node[above left] {$f$} (B);'), [
      {
        'from': 0,
        'to': 1,
        'head': 'none',
        'labels': [
          {'text': 'f', 'side': {'toward': [-1, 1]}}, //
        ],
      },
    ]);
    // One path has one arrowhead; separate edges leave from the same node.
    expect(
      [for (final e in pathEdges(r'\draw[->] (A) -- (B) -- (C);')) e['head']],
      ['none', null],
    );
    expect(
      [
        for (final e in pathEdges(
          r'\path[->, auto] (A) edge[bend left] node {$f$} (B) edge node[swap] {$g$} (C);',
        ))
          (e['from'], e['to'], e['bend'], e['labels'][0]['side']),
      ],
      [(0, 1, 30, null), (0, 2, null, 'right')],
    );
    expect(
      pathEdges(r'\draw[->] (A) to["$h$"] (B);').single['labels'],
      [{'text': 'h'}],
    );
    expect(
      pathEdges(r'\draw[->] (A) -- (B) node[midway, right] {id};').single['labels'],
      [{'text': 'id', 'side': {'toward': [1, 0]}}], //
    );
  });

  test('text and formulas around a diagram stay in place', () {
    final block = convertLatex(cd('A \\arrow[r] & B'));
    expect(convertLatex('\\[${cd('A \\arrow[r] & B')}.\\]'), '$block.');
    expect(
      prepareHandwritingText('## 图\n\\[${cd('A \\arrow[r] & B')}\\]\n其中 \$x^2\$。'),
      '图\n$block\n其中 x²。',
    );
    expect('⟦ diagram:'.allMatches(
      convertLatex('\\[${cd('A \\arrow[r] & B')} \\quad ${cd('C')}\\]'),
    ).length, 2);
  });

  test('amscd grids and tikz-cd diagrams share a formula', () {
    const grid = r'\begin{CD} A @>f>> B \end{CD}';
    final drawn = cd(r'A \arrow[r, "f"] & B');
    for (final packages in [null, builtInTexPackages()]) {
      String convert(String tex) =>
          convertLatex('\\[$tex\\]', packages: packages ?? const []);
      expect(convert(grid), startsWith('⟦ matrix: '));
      expect(
        convert('$drawn \\quad $grid'),
        '${convert(drawn)} ${convert(grid)}',
      );
    }
  });

  test('diagrams convert inside document structures', () {
    final block = convertLatex(cd(r'A \arrow[r, "\operatorname{Hom}(f,B)"] & B'));
    expect(block, startsWith('⟦ diagram: '));
    final source = cd(r'A \arrow[r, "\Hm{f}{B}"] & B');
    const macro = r'\newcommand{\Hm}[2]{\operatorname{Hom}(#1,#2)}';
    String inDocument(String body) => prepareHandwritingText(
      '\\documentclass{article}\n$macro\n'
      '\\begin{document}\n$body\n\\end{document}',
    );
    for (final name in ['center', 'displaymath', 'equation*']) {
      expect(inDocument('\\begin{$name}\n$source\n\\end{$name}'), block);
    }
    expect(
      inDocument('\\begin{itemize}\n\\item \\[$source\\]\n\\end{itemize}'),
      '• $block',
    );
    expect(
      inDocument(
        '\\begin{equation}\\label{eq:hom}\\tag{1}\n$source\n\\end{equation}\n'
        r'见 \eqref{eq:hom}。',
      ),
      '(1)　　$block\n见 (1)。',
    );
  });

  test('a diagram that keeps its source leaves no equation system settings', () {
    const system = r'$\systeme{x+y=1,x-y=2}$';
    const cell = r'\sysdelim[]\systeme{a+b=1,a-b=2}';
    final kept = '\\[${cd('$cell \\arrow[r, "\\mystery{x}"] & B')}\\]';
    // The same cell does change later systems when it is converted.
    expect(convertLatex('\$$cell\$ $system'), isNot(endsWith(convertLatex(system))));
    expect(convertLatex('$kept $system'), '$kept ${convertLatex(system)}');
    expect(
      convertLatex('$kept $system', packages: builtInTexPackages()),
      '$kept ${convertLatex(system)}',
    );
  });

  // Dropping any of these would change what the diagram says or silently lose
  // part of it, so the source must stay whole and editable.
  final unsupported = {
    'unknown option': cd(r'A \arrow[r, squiggly] & B'),
    'colour': cd(r'A \arrow[r, red] & B'),
    'loop': cd(r'A \arrow[loop right]'),
    'self arrow': cd(r'A \arrow[from=1-1, to=1-1] & B'),
    'missing target': cd(r'A \arrow[rr] & B'),
    'arrow without direction': cd(r'A \arrow["f"] & B'),
    'old brace syntax': cd(r'A \arrow{r}{f} & B'),
    'named label': cd(r'A \arrow[r, "f"{name=U}] & B'),
    'row length': cd('A \\arrow[d] \\\\[2ex] B'),
    'mixed separations': cd('A & B', '[row sep={4em,between origins}]'),
    'unknown environment option': cd('A & B', '[nodes={draw}]'),
    'cell options': cd(r'|[draw]| A \arrow[r] & B'),
    'unknown command in a label': cd(r'A \arrow[r, "\mystery{x}"] & B'),
    'dashed double line': cd(r'A \arrow[r, equal, dashed] & B'),
    'unbalanced label': cd(r'A \arrow[r, "f] & B'),
    'empty diagram': cd(' '),
    'unknown node': picture(r'\draw[->] (A) -- (Z);'),
    'bare coordinates': picture(r'\draw[->] (0,0) -- (1,1);'),
    'node anchors': picture(r'\draw[->] (A.east) -- (B);'),
    'node shapes': picture(r'\node[draw] (D) at (1,1) {$D$};'),
    'relative placement': picture(r'\node[right=of A] (D) {$D$};'),
    'label at the end': picture(r'\draw[->] (A) -- (B) node {$f$};'),
    'invisible path': picture(r'\path (A) -- (B);'),
    'statement': picture(r'\fill (A) circle (2pt);'),
    'overlapping nodes': picture(r'\node (D) at (0,0) {$D$};'),
    'missing semicolon': picture(r'\draw[->] (A) -- (B)'),
    'picture colour': picture(r'\draw[->] (A) -- (B);', '[red]'),
    'inside a table': '\\begin{matrix} ${cd('A')} & x \\end{matrix}',
  };
  for (final MapEntry(key: name, value: source) in unsupported.entries) {
    test('$name keeps the whole source', () {
      expect(convertLatex(source), source);
      expect(convertLatex('\\[$source\\]'), '\\[$source\\]');
      expect(convertLatex(source, packages: builtInTexPackages()), source);
      expect(findUnconvertedTexSpans(convertLatex(source)), isNotEmpty);
    });
  }

  test('an unsupported diagram with table-like labels survives cleanup', () {
    const source =
        '\\begin{tikzcd}\n'
        'A \\arrow[r, squiggly, "f|_U"] & B \\\\\n'
        '| --- | --- |\n'
        '\\end{tikzcd}';
    for (final mode in ['latex', 'list', 'aligned', 'raw_pipe']) {
      expect(cleanMarkdown(source, tableMode: mode), source, reason: mode);
    }
  });

  test('diagrams beyond the engine limits keep their source', () {
    final wide = cd(List.filled(33, 'A').join(' & '));
    expect(convertLatex(wide), wide);
    final labels = cd('A \\arrow[r, ${List.filled(9, '"f"').join(', ')}] & B');
    expect(convertLatex(labels), labels);
  });
}
