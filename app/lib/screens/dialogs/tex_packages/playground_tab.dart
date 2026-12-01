import 'package:flutter/material.dart';
import 'package:flutter_math_fork/flutter_math.dart';

import '../../../l10n/app_localizations.dart';
import '../../../tex_packages/tex_package.dart';
import '../../../tex_packages/tex_package_engine.dart';
import '../../../utils/latex.dart';
import '../../../utils/math_segments.dart';
import 'diagnostic_text.dart';

const playgroundExample = r'$\ce{A ->[Pt][H2O] B}$';

class PlaygroundTab extends StatefulWidget {
  const PlaygroundTab({
    super.key,
    required this.controller,
    required this.packages,
    required this.draft,
    required this.includeDraft,
    required this.onOverlay,
    this.onInsertText,
  });
  final TextEditingController controller;
  final List<TexPackage> packages;
  final TexPackage? draft;
  final bool includeDraft;
  final ValueChanged<bool> onOverlay;
  final ValueChanged<String>? onInsertText;
  @override
  State<PlaygroundTab> createState() => _PlaygroundTabState();
}

class _PlaygroundTabState extends State<PlaygroundTab> {
  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final draft = widget.includeDraft ? widget.draft : null;
    final packages = [
      for (final p in widget.packages)
        if (p.id != draft?.id) p,
      ?draft,
    ];
    final compiled = CompiledTexPackages.compile(packages);
    final input = widget.controller.text;
    final report = convertLatexDetailed(input, packages: packages);
    final segments = scanMathSegments(
      input,
      packageCommandEnd: compiled.bareCommandEnd,
      includeBareCommands: true,
    );
    final formulas = segments.where((s) => s.math).map((s) => s.body).toList();
    Widget panel(String title, List<Widget> contents) => Card(
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(title, style: Theme.of(context).textTheme.titleMedium),
            const Divider(),
            ...contents,
          ],
        ),
      ),
    );
    final preview = panel(l.texFormula, [
      for (final formula
          in formulas.isEmpty && input.trim().isNotEmpty && segments.isEmpty
              ? [input]
              : formulas)
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Math.tex(
            compiled.prepareFormulaForPreview(formula),
            onErrorFallback: (_) => Text(formula),
          ),
        ),
    ]);
    final output = panel(l.texOutput, [
      SelectableText(
        report.output,
        style: const TextStyle(fontFamily: 'monospace'),
      ),
      Text(l.texCounts(report.formulasConverted, report.formulasFallback)),
      Wrap(
        spacing: 6,
        children: [for (final c in report.usedCommands) Chip(label: Text(c))],
      ),
      for (final issue in report.diagnostics) Text(diagnosticText(l, issue)),
    ]);
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        TextField(
          controller: widget.controller,
          minLines: 2,
          maxLines: 8,
          decoration: InputDecoration(labelText: l.texSnippet),
          onChanged: (_) => setState(() {}),
        ),
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(l.texOverlay),
          value: draft != null,
          onChanged: widget.draft == null ? null : widget.onOverlay,
        ),
        if (widget.onInsertText != null)
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: FilledButton.icon(
              onPressed: input.isEmpty
                  ? null
                  : () => widget.onInsertText!(input),
              icon: const Icon(Icons.input),
              label: Text(l.texInsert),
            ),
          ),
        LayoutBuilder(
          builder: (_, box) => box.maxWidth >= 720
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: preview),
                    Expanded(child: output),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [preview, output],
                ),
        ),
        for (final p in packages.where((p) => p.examples.isNotEmpty)) ...[
          Text(p.name, style: Theme.of(context).textTheme.titleSmall),
          Wrap(
            spacing: 6,
            children: [
              for (final e in p.examples)
                ActionChip(
                  avatar: const Icon(Icons.functions),
                  label: Text(e.input, overflow: TextOverflow.ellipsis),
                  tooltip: e.note.isEmpty ? e.input : e.note,
                  onPressed: () =>
                      setState(() => widget.controller.text = e.input),
                ),
            ],
          ),
        ],
      ],
    );
  }
}
