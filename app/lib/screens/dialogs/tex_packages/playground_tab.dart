import 'package:flutter/material.dart';

import '../../../services/workspace.dart';
import 'studio_widgets.dart';
import 'handwritten_preview.dart';
import 'package_display.dart';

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
    this.workspace,
    this.onInsertText,
  });
  final Workspace? workspace;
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

    final scheme = Theme.of(context).colorScheme;
    final preview = StudioCard(l.texFormula, [
      PaperWell(
        Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            if (formulas.isEmpty) Text(l.texNoFormula),
            for (final formula in formulas)
              FormulaLine(compiled.prepareFormulaForPreview(formula), 22),
          ],
        ),
        height: 150,
        center: true,
      ),
    ]);
    final workspace = widget.workspace;
    final handwriting = HandwrittenPreview(
      workspace: workspace,
      output: report.output,
      available:
          workspace != null &&
          workspace.connected &&
          workspace.generation.available,
    );
    final overlay = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(child: Text(l.texOverlay)),
        Switch(
          value: draft != null,
          onChanged: widget.draft == null ? null : widget.onOverlay,
        ),
      ],
    );
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 12,
                children: [
                  OverflowBar(
                    alignment: MainAxisAlignment.spaceBetween,
                    spacing: 12,
                    overflowSpacing: 6,
                    children: [
                      Text(
                        l.texSnippet,
                        style: Theme.of(context).textTheme.titleSmall,
                      ),
                      Wrap(
                        spacing: 12,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          Tooltip(message: l.texOverlayHint, child: overlay),
                          if (widget.onInsertText != null)
                            FilledButton.icon(
                              icon: const Icon(Icons.input),
                              label: Text(l.texInsert),
                              onPressed: input.isEmpty
                                  ? null
                                  : () => widget.onInsertText!(input),
                            ),
                        ],
                      ),
                    ],
                  ),
                  TextField(
                    key: const ValueKey('tex-playground-input'),
                    controller: widget.controller,
                    minLines: 2,
                    maxLines: 4,
                    style: mono,
                    decoration: const InputDecoration(
                      hintText: playgroundExample,
                    ),
                    onChanged: (_) => setState(() {}),
                  ),
                ],
              ),
            ),
          ),
          LayoutBuilder(
            builder: (_, box) => box.maxWidth >= 720
                ? Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 14,
                    children: [
                      Expanded(child: preview),
                      Expanded(child: handwriting),
                    ],
                  )
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 14,
                    children: [preview, handwriting],
                  ),
          ),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 8,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Wrap(
                          spacing: 8,
                          runSpacing: 6,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            Text(
                              l.texOutput,
                              style: Theme.of(context).textTheme.titleSmall,
                            ),
                            StudioBadge(
                              l.texCounts(
                                report.formulasConverted,
                                report.formulasFallback,
                              ),
                            ),
                            for (final c in report.usedCommands)
                              StudioBadge(c, code: true),
                          ],
                        ),
                      ),
                      IconButton(
                        tooltip: l.texCopyOutput,
                        icon: const Icon(Icons.copy_outlined),
                        onPressed: () => copyStudioText(context, report.output),
                      ),
                    ],
                  ),
                  Text(
                    l.texEngineHint,
                    style: Theme.of(context).textTheme.bodySmall
                        ?.copyWith(color: scheme.onSurfaceVariant),
                  ),
                  Container(
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: scheme.surfaceContainerHigh,
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: SelectableText(report.output, style: mono),
                  ),
                  if (report.diagnostics.isNotEmpty)
                    Card(
                      color: scheme.errorContainer,
                      child: Padding(
                        padding: const EdgeInsets.all(12),
                        child: Text(
                          report.diagnostics
                              .map((d) => diagnosticText(l, d))
                              .join('\n'),
                          style: TextStyle(color: scheme.onErrorContainer),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
          for (final p in packages.where((p) => p.examples.isNotEmpty)) ...[
            Wrap(
              spacing: 8,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                Text(
                  displayPackageName(p, Localizations.localeOf(context)),
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                StudioBadge('${p.examples.length}'),
              ],
            ),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final e in p.examples)
                  OutlinedButton(
                    style: OutlinedButton.styleFrom(
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(12),
                      ),
                      backgroundColor: e.input == input
                          ? scheme.secondaryContainer
                          : null,
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                    ),
                    onPressed: () =>
                        setState(() => widget.controller.text = e.input),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (e.note.isNotEmpty)
                          Text(
                            e.note,
                            style: const TextStyle(
                              fontSize: 12,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        Text(
                          e.input,
                          style: mono.copyWith(
                            fontSize: 11.5,
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
