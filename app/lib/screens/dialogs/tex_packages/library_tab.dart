import 'package:flutter/material.dart';

import '../../../l10n/app_localizations.dart';
import '../../../services/workspace.dart';
import '../../../tex_packages/tex_package.dart';

import 'diagnostic_text.dart';
import 'package_display.dart';
import 'studio_widgets.dart';
import 'guide_dialog.dart';

enum _Filter { all, enabled, builtIn, custom }

class LibraryTab extends StatefulWidget {
  const LibraryTab({
    super.key,
    required this.workspace,
    required this.onNew,
    required this.onEdit,
    required this.onTry,
    this.initialQuery = '',
    this.onPick,
    this.onSave,
  });
  final String initialQuery;
  final Workspace workspace;
  final VoidCallback onNew;
  final ValueChanged<TexPackage> onEdit, onTry;
  final Future<String?> Function()? onPick;
  final Future<void> Function(String, String)? onSave;
  @override
  State<LibraryTab> createState() => _LibraryTabState();
}

class _LibraryTabState extends State<LibraryTab> {
  late final search = TextEditingController(text: widget.initialQuery);
  @override
  void dispose() {
    search.dispose();
    super.dispose();
  }

  String feedback = '';
  _Filter filter = _Filter.all;
  Workspace get w => widget.workspace;
  AppLocalizations get l => AppLocalizations.of(context)!;

  Future<bool> confirm(String message, String action) async =>
      await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          content: Text(message),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c),
              child: Text(l.cancel),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(action),
            ),
          ],
        ),
      ) ??
      false;

  Future<void> importSource(Future<String?> Function() read) async {
    try {
      final source = await read();
      if (!mounted || source == null) return;
      final result = w.importTexPackagesJson(source);
      setState(
        () => feedback = [
          l.texImportDone(result.imported.length),
          ...result.diagnostics.map((issue) => diagnosticText(l, issue)),
        ].join('\n'),
      );
    } catch (e) {
      if (mounted) setState(() => feedback = e.toString());
    }
  }

  Future<String?> paste() {
    var source = '';
    return showDialog<String>(
      context: context,
      builder: (c) => AlertDialog(
        scrollable: true,
        title: Text(l.texPaste),
        content: TextField(
          minLines: 4,
          maxLines: 8,
          onChanged: (v) => source = v,
          decoration: InputDecoration(labelText: l.texJson),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c), child: Text(l.cancel)),
          FilledButton.icon(
            icon: const Icon(Icons.download),
            label: Text(l.texPaste),
            onPressed: () => Navigator.pop(c, source),
          ),
        ],
      ),
    );
  }

  Future<void> export(String name, Iterable<String> ids) async {
    try {
      await widget.onSave!(
        '$name.panache-tex.json',
        w.exportTexPackagesJson(ids: ids),
      );
    } catch (e) {
      if (mounted) setState(() => feedback = e.toString());
    }
  }

  Widget button(String label, IconData icon, VoidCallback? action) =>
      TextButton.icon(
        style: TextButton.styleFrom(
          visualDensity: VisualDensity.compact,
          foregroundColor: label == l.texDelete
              ? Theme.of(context).colorScheme.error
              : null,
        ),
        onPressed: action,
        icon: Icon(icon),
        label: Text(label),
      );

  @override
  Widget build(BuildContext context) {
    final query = search.text.trim().toLowerCase();
    final custom = w.allTexPackages.where((p) => !p.builtIn).map((p) => p.id);
    List<String> commands(TexPackage p) => [
      ...p.macros.map((m) => m.command),
      ...p.drawings.map((d) => d.command),
    ];
    final theme = Theme.of(context), scheme = theme.colorScheme;
    final all = w.allTexPackages;
    bool accepts(TexPackage p, _Filter f) => switch (f) {
      _Filter.all => true,
      _Filter.enabled => w.enabledTexPackageIds.contains(p.id),
      _Filter.builtIn => p.builtIn,
      _Filter.custom => !p.builtIn,
    };
    final matches = all
        .where(
          (p) =>
              accepts(p, filter) &&
              [
                p.name,
                p.id,
                p.description,
                ...commands(p),
              ].any((s) => s.toLowerCase().contains(query)),
        )
        .toList();
    final issues = w.compiledTexPackages.diagnostics;
    Widget card(TexPackage p) {
      final enabled = w.enabledTexPackageIds.contains(p.id), tags = commands(p);
      final muted = TextStyle(color: scheme.onSurfaceVariant, fontSize: 12);
      return Card(
        key: ValueKey(p.id),
        color: enabled
            ? Color.alphaBlend(
                scheme.secondary.withValues(alpha: .06),
                theme.cardTheme.color ?? scheme.surface,
              )
            : null,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(16),
          side: BorderSide(
            color: enabled
                ? scheme.secondary.withValues(alpha: .65)
                : scheme.outlineVariant,
            width: enabled ? 1.5 : 1,
          ),
        ),
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 8,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Wrap(
                      crossAxisAlignment: WrapCrossAlignment.center,
                      spacing: 8,
                      children: [
                        Text(
                          displayPackageName(
                            p,
                            Localizations.localeOf(context),
                          ),
                          style: theme.textTheme.titleMedium?.copyWith(
                            fontSize: 17,
                            fontWeight: FontWeight.bold,
                          ),
                        ),
                        StudioBadge(p.builtIn ? l.texBuiltIn : l.texCustom),
                      ],
                    ),
                  ),
                  Semantics(
                    label: p.name,
                    child: Switch(
                      value: enabled,
                      onChanged: (v) => w.setTexPackageEnabled(p.id, v),
                    ),
                  ),
                ],
              ),
              Text(
                [
                  p.id,
                  'v${p.version}',
                  if (p.author.isNotEmpty) p.author,
                ].join(' · '),
                style: muted,
              ),
              if (p.description.isNotEmpty)
                Text(
                  p.description,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 13),
                ),
              PackageSpecimen(p),
              Wrap(
                spacing: 5,
                runSpacing: 5,
                children: [
                  for (final t in tags.take(5)) StudioBadge(t, code: true),
                  if (tags.length > 5)
                    StudioBadge('+${tags.length - 5}', code: true),
                ],
              ),
              Text(
                l.texStats(
                  p.macros.length,
                  p.drawings.length,
                  p.transforms.length,
                  p.examples.length,
                ),
                style: muted.copyWith(fontSize: 11.5),
              ),
              const Divider(height: 16),
              Wrap(
                spacing: 4,
                children: [
                  button(
                    l.texTry,
                    Icons.science_outlined,
                    () => widget.onTry(p),
                  ),
                  button(
                    p.builtIn ? l.texDuplicate : l.texEdit,
                    p.builtIn ? Icons.copy : Icons.edit,
                    () => widget.onEdit(p),
                  ),
                  button(
                    l.texExport,
                    Icons.save_alt,
                    widget.onSave == null ? null : () => export(p.id, [p.id]),
                  ),
                  if (!p.builtIn)
                    button(l.texDelete, Icons.delete_outline, () async {
                      if (await confirm(
                            l.texDeleteConfirm(
                              displayPackageName(
                                p,
                                Localizations.localeOf(context),
                              ),
                            ),
                            l.texDelete,
                          ) &&
                          mounted) {
                        w.deleteCustomTexPackage(p.id);
                      }
                    }),
                ],
              ),
            ],
          ),
        ),
      );
    }

    return LayoutBuilder(
      builder: (context, box) {
        final wide = box.maxWidth >= 760;
        return ListView(
          padding: const EdgeInsets.fromLTRB(20, 16, 20, 20),
          children: [
            Text(
              l.texLibraryHelp,
              style: theme.textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 14),
            Wrap(
              spacing: 12,
              runSpacing: 8,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                SizedBox(
                  width: wide ? 320 : box.maxWidth - 40,
                  child: TextField(
                    controller: search,
                    onChanged: (_) => setState(() {}),
                    decoration: InputDecoration(
                      labelText: l.texSearch,
                      prefixIcon: const Icon(Icons.search),
                      suffixIcon: search.text.isEmpty
                          ? null
                          : IconButton(
                              tooltip: l.texClearSearch,
                              icon: const Icon(Icons.close),
                              onPressed: () => setState(search.clear),
                            ),
                    ),
                  ),
                ),
                for (final (f, label) in [
                  (_Filter.all, l.texFilterAll),
                  (_Filter.enabled, l.texFilterEnabled),
                  (_Filter.builtIn, l.texBuiltIn),
                  (_Filter.custom, l.texCustom),
                ])
                  ChoiceChip(
                    showCheckmark: false,
                    selected: filter == f,
                    label: Text(
                      '$label · ${all.where((p) => accepts(p, f)).length}',
                    ),
                    onSelected: (_) => setState(() => filter = f),
                  ),
              ],
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 8,
              runSpacing: 6,
              children: [
                FilledButton.icon(
                  onPressed: widget.onNew,
                  icon: const Icon(Icons.add),
                  label: Text(l.texNew),
                ),
                OutlinedButton.icon(
                  label: Text(l.texPick),
                  icon: const Icon(Icons.file_open_outlined),
                  onPressed: widget.onPick == null
                      ? null
                      : () => importSource(widget.onPick!),
                ),
                OutlinedButton.icon(
                  label: Text(l.texPaste),
                  icon: const Icon(Icons.content_paste),
                  onPressed: () => importSource(paste),
                ),
                OutlinedButton.icon(
                  icon: const Icon(Icons.auto_awesome_outlined),
                  label: Text(l.texWriteAi),
                  onPressed: () =>
                      showTexPackagesGuideDialog(context, w.allTexPackages),
                ),
                button(
                  l.texExportAll,
                  Icons.save_alt,
                  custom.isEmpty || widget.onSave == null
                      ? null
                      : () => export('custom', custom),
                ),
                button(l.texReset, Icons.restore, () async {
                  if (custom.isEmpty ||
                      await confirm(l.texResetConfirm, l.texReset)) {
                    if (mounted) {
                      w.resetTexPackagesToDefaults();
                      setState(() => feedback = '');
                    }
                  }
                }),
              ],
            ),

            const SizedBox(height: 12),
            if (feedback.isNotEmpty)
              Card(
                color: scheme.secondaryContainer,
                child: Padding(
                  padding: const EdgeInsets.all(12),
                  child: Row(
                    children: [
                      const Icon(Icons.info_outline),
                      const SizedBox(width: 8),
                      Expanded(child: SelectableText(feedback)),
                      IconButton(
                        tooltip: l.close,
                        onPressed: () => setState(() => feedback = ''),
                        icon: const Icon(Icons.close),
                      ),
                    ],
                  ),
                ),
              ),
            if (issues.isNotEmpty)
              Card(
                color: scheme.errorContainer,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                ),
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Icon(
                        Icons.warning_amber_rounded,
                        color: scheme.onErrorContainer,
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: Text(
                          [
                            l.texPackageIssues(issues.length),
                            ...issues.map(
                              (issue) => '• ${diagnosticText(l, issue)}',
                            ),
                          ].join('\n'),
                          style: TextStyle(color: scheme.onErrorContainer),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            if (matches.isEmpty) Text(l.texEmpty),
            for (var i = 0; i < matches.length; i += wide ? 2 : 1) ...[
              if (i > 0 || feedback.isNotEmpty || issues.isNotEmpty)
                SizedBox(height: wide ? 14 : 12),
              if (wide)
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: card(matches[i])),
                    const SizedBox(width: 14),
                    Expanded(
                      child: i + 1 < matches.length
                          ? card(matches[i + 1])
                          : const SizedBox.shrink(),
                    ),
                  ],
                )
              else
                card(matches[i]),
            ],
          ],
        );
      },
    );
  }
}
