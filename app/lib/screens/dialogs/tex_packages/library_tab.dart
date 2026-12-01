import 'package:flutter/material.dart';

import '../../../l10n/app_localizations.dart';
import '../../../services/workspace.dart';
import '../../../tex_packages/tex_package.dart';

import 'diagnostic_text.dart';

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
      TextButton.icon(onPressed: action, icon: Icon(icon), label: Text(label));

  @override
  Widget build(BuildContext context) {
    final query = search.text.trim().toLowerCase();
    final custom = w.allTexPackages.where((p) => !p.builtIn).map((p) => p.id);
    List<String> commands(TexPackage p) => [
      ...p.macros.map((m) => m.command),
      ...p.drawings.map((d) => d.command),
    ];
    final matches = w.allTexPackages.where(
      (p) => [
        p.name,
        p.id,
        p.description,
        ...commands(p),
      ].any((s) => s.toLowerCase().contains(query)),
    );
    final issues = w.compiledTexPackages.diagnostics;
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Text(l.texPackagesHelp),
        Wrap(
          spacing: 8,
          children: [
            button(l.texNew, Icons.add, widget.onNew),
            button(
              l.texPick,
              Icons.file_open_outlined,
              widget.onPick == null ? null : () => importSource(widget.onPick!),
            ),
            button(l.texPaste, Icons.content_paste, () => importSource(paste)),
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
        TextField(
          controller: search,
          decoration: InputDecoration(
            labelText: l.texSearch,
            prefixIcon: const Icon(Icons.search),
          ),
          onChanged: (_) => setState(() {}),
        ),
        if (feedback.isNotEmpty) SelectableText(feedback),
        if (issues.isNotEmpty)
          Card(
            color: Theme.of(context).colorScheme.errorContainer,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Text(
                [
                  l.texPackageIssues(issues.length),
                  ...issues.map((issue) => diagnosticText(l, issue)),
                ].join('\n'),
              ),
            ),
          ),
        if (matches.isEmpty) Text(l.texEmpty),
        for (final p in matches)
          Card(
            key: ValueKey(p.id),
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          p.name,
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                      ),
                      Semantics(
                        label: p.name,
                        child: Switch(
                          value: w.enabledTexPackageIds.contains(p.id),

                          onChanged: (v) => w.setTexPackageEnabled(p.id, v),
                        ),
                      ),
                    ],
                  ),
                  Text(
                    [
                      p.id,
                      p.version,
                      if (p.author.isNotEmpty) p.author,
                    ].join(' · '),
                  ),
                  Chip(label: Text(p.builtIn ? l.texBuiltIn : l.texCustom)),
                  if (p.description.isNotEmpty) Text(p.description),
                  Text(
                    l.texStats(
                      p.macros.length,
                      p.drawings.length,
                      p.transforms.length,
                      p.examples.length,
                    ),
                  ),
                  Wrap(
                    spacing: 6,
                    children: [
                      for (final command in commands(p))
                        Chip(label: Text(command)),
                    ],
                  ),
                  Wrap(
                    spacing: 8,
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
                        widget.onSave == null
                            ? null
                            : () => export(p.id, [p.id]),
                      ),
                      if (!p.builtIn)
                        button(l.texDelete, Icons.delete_outline, () async {
                          if (await confirm(
                                l.texDeleteConfirm(p.name),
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
          ),
      ],
    );
  }
}
