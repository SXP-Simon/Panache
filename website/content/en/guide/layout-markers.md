# Page breaks, signatures, maths and diagrams

Put `---` on a line by itself to start a new page. Begin a line with `>>>` to right-align a date or signature.

```text
The end of the first poem
>>> November
---
The start of the second poem
```

## Maths

Use LaTeX for fractions, radicals and matrices. The homework layout indents continuation lines and prefers relation symbols when breaking long equations. Chemistry, units, statistics and other notation come from built-in packages, and you can write your own; see [Formulas and TeX packages](site:guide/tex-packages). The [math reference](https://github.com/SXP-Simon/Panache/blob/main/docs/math-support.md) covers the full syntax.

## Tables

Paste a Markdown table, then use **Prepare text** under **Editing tools** to convert it to a LaTeX grid, and generate a preview. Handwritten tables have a full border and row and column rules of even weight, with each cell centred.

## Circuits and flowcharts

Paste a complete `circuitikz` environment into the text and generate a preview. The engine draws components, wires and labels with the stroke width of the current font:

```tex
\begin{circuitikz}[american]
\draw (0,0) to[V,l=$U_s$] (0,3)
  to[R,l=$R$] (3,3) to[L,l=$L$] (6,3)
  to[C,l=$C$] (6,0) -- (0,0);
\end{circuitikz}
```

Common resistors, capacitors, inductors, sources, diodes, switches and grounds are supported. Flowchart boxes and arrows use the same environment, for example `\draw[->] (0,0) -| (3,-1);`. Lines wobble slightly along their length; turn off position and rotation variation for straight lines. Anything the engine does not recognise stays as source text, so no component is silently dropped.

| Flowchart | Circuit |
| --- | --- |
| [![Flowchart close-up: nodes, arrows and labels follow the paper's perspective](asset:examples/process-states-detail-4d6d2092bf9d.webp)](asset:examples/process-states-detail-4d6d2092bf9d.webp) | [![Circuit close-up: switch, resistor, capacitor and source between the dotted lines](asset:examples/rc-circuit-detail-cac3dc4f1dee.webp)](asset:examples/rc-circuit-detail-cac3dc4f1dee.webp) |

## Commutative diagrams

If the rulings overlap an arrow, select Blank under Paper and generate the preview again.

Paste a complete `tikzcd` environment into the text and generate a preview. Diagonal, spanning and curved arrows, long labels, and dashed or double lines are written with the stroke width of the current font:

```tex
\[
\begin{tikzcd}
A \arrow[r, "f"] \arrow[dr, "g\circ f"'] & B \arrow[d, "g"] \\
& C
\end{tikzcd}
\]
```

To choose positions yourself, place objects in a `tikzpicture` with `\node (A) at (0,0) {$A$};` and connect them with `\draw[->] (A) -- node[above] {$f$} (B);`. A diagram with anything the engine does not recognise stays as source text. The [math reference](https://github.com/SXP-Simon/Panache/blob/main/docs/math-support.md#交换图) lists what is supported.