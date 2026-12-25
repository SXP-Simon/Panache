/// Ready-to-paste Markdown for notation handled by the core converter.
/// These are examples, never package IDs or instructions to enable a package.
const standardTexExamples = <({String name, String topics, String markdown})>[
  (
    name: 'circuitikz',
    topics: 'plot function curve dashed sin sine 函数图 正弦 虚线',
    markdown: r'''\begin{circuitikz}
\draw[->] (-3.6,0) -- (3.6,0) node[right]{x};
\draw[->] (0,-1.5) -- (0,1.5) node[above]{y};
\draw[dashed] (-3.14,1) -- (3.14,1);
\draw[domain=-pi:pi] plot (\x,{sin(\x)});
\end{circuitikz}''',
  ),
  (
    name: 'tikzcd',
    topics: 'tikz 交换图 commutative diagram',
    markdown: r'\begin{tikzcd} A \arrow[r,"f"] & B \end{tikzcd}',
  ),
  (
    name: 'CD',
    topics: 'amscd 交换图 commutative diagram',
    markdown: r'\begin{CD} A @>f>> B \end{CD}',
  ),
  (
    name: 'xymatrix',
    topics: 'xy 交换图 commutative diagram',
    markdown: r'$\xymatrix{A \ar[r]^f & B}$',
  ),
  (
    name: 'inferrule',
    topics: 'mathpartir 推理规则 推理树 证明树 inference proof tree',
    markdown: r'$\inferrule{A \\ A\to B}{B}$',
  ),
  (
    name: 'algorithmic',
    topics: 'algorithm pseudocode 算法 伪代码',
    markdown: r'''\begin{algorithmic}
\State $s \gets 0$
\For{$i=1$ to $n$}
\State $s \gets s+i$
\EndFor
\end{algorithmic}''',
  ),
  (
    name: 'tabular',
    topics: 'table booktabs 表格 三线表',
    markdown: r'\begin{tabular}{lc}\toprule Group & $t$ \\ \midrule A & 2 \\ \bottomrule\end{tabular}',
  ),
  (
    name: 'crefrange',
    topics: 'cleveref 交叉引用 连续引用 reference range',
    markdown: r'''\begin{align}
x&=2\tag{1}\label{eq:x}\\
y&=3\tag{2}\label{eq:y}
\end{align}
See \crefrange{eq:x}{eq:y}.''',
  ),
  (
    name: 'eqref',
    topics: 'label tag 公式编号 交叉引用 equation reference',
    markdown: r'''\[v=at\tag{1}\label{eq:v}\]
See \eqref{eq:v}.''',
  ),
  (
    name: 'systeme',
    topics: 'linear system 方程组 线性方程',
    markdown: r'$$\systeme{x+y=3,x-y=1}$$',
  ),
  (
    name: 'cases',
    topics: 'piecewise 分段函数',
    markdown: r'$f(x)=\begin{cases} x^2 & x\ge 0 \\ -x & x<0 \end{cases}$',
  ),
  (
    name: 'bmatrix',
    topics: 'matrix 矩阵',
    markdown: r'$\begin{bmatrix}1&2\\3&4\end{bmatrix}$',
  ),
  (
    name: 'tensor',
    topics: 'indices 张量 交错指标',
    markdown: r'$\tensor{T}{^\mu_\nu}$',
  ),
  (
    name: 'cancel',
    topics: 'cancellation 划消 约分',
    markdown: r'$\frac{\cancel{x}y}{\cancel{x}}=y$',
  ),
  (
    name: 'binom',
    topics: 'binomial coefficient 二项式 组合数',
    markdown: r'$\binom{n}{k}$',
  ),
  (
    name: 'mathscr',
    topics: 'script alphabet 花体 字母',
    markdown: r'$\mathscr{F}(x)$',
  ),
  (
    name: 'mathbb',
    topics: 'blackboard bold 黑板粗体 字母',
    markdown: r'$x\in\mathbb{R}$',
  ),
  (name: 'mathfrak', topics: 'fraktur 哥特体 字母', markdown: r'$\mathfrak{g}$'),
  (
    name: 'qty',
    topics: 'siunitx quantity units uncertainty 测量 单位 不确定度',
    markdown: r'$\qty{9.810(12)}{\m\per\s\squared}$',
  ),
  (
    name: 'num',
    topics: 'siunitx number uncertainty 数值 不确定度 科学计数法',
    markdown: r'$\num{1.23(4)e-3}$',
  ),
  (name: 'ang', topics: 'siunitx angle 角度 度分秒', markdown: r'$\ang{30;15;45}$'),
  (
    name: 'qtyrange',
    topics: 'siunitx range 单位 区间',
    markdown: r'$\qtyrange{400}{700}{\nano\meter}$',
  ),
];

List<Map<String, String>> standardTexMatches(
  String query, {
  required bool exactOnly,
}) {
  final needle = query.trim().toLowerCase();
  if (needle.isEmpty) return const [];
  final name = needle.replaceFirst(RegExp(r'^\\'), '');
  final terms = name.split(RegExp(r'\s+'));
  final matches = <Map<String, String>>[];
  for (final item in standardTexExamples) {
    final row = {'name': item.name, 'markdown': item.markdown};
    if (item.name.toLowerCase() == name ||
        name == 'begin{${item.name.toLowerCase()}}') {
      return [row];
    }
    if (!exactOnly &&
        terms.every((term) => term.length >= 2 && item.topics.contains(term))) {
      matches.add(row);
    }
  }
  return matches.take(4).toList();
}
