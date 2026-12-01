import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/workspace.dart';
import '../../tex_packages/tex_package.dart';
import 'tex_packages/package_display.dart';
import 'tex_packages/studio_widgets.dart';
import 'tex_packages/editor_tab.dart';
import 'tex_packages/guide_dialog.dart';
import 'tex_packages/library_tab.dart';
import 'tex_packages/playground_tab.dart';
import 'tex_packages/starter_templates.dart';

Future<void> showTexPackagesDialog(
  BuildContext context, {
  required Workspace workspace,
  int initialTabIndex = 0,
  Future<String?> Function()? onPickJsonFile,
  Future<void> Function(String filename, String content)? onSaveJsonFile,
  ValueChanged<String>? onInsertText,
}) => showDialog<void>(
  context: context,
  builder: (_) => _TexPackagesDialog(
    workspace,
    onPickJsonFile,
    onSaveJsonFile,
    onInsertText,
    initialTabIndex: initialTabIndex,
  ),
);

class _TexPackagesDialog extends StatefulWidget {
  const _TexPackagesDialog(
    this.workspace,
    this.pick,
    this.save,
    this.insert, {
    this.initialTabIndex = 0,
  });
  final int initialTabIndex;
  final Workspace workspace;
  final Future<String?> Function()? pick;
  final Future<void> Function(String, String)? save;
  final ValueChanged<String>? insert;
  @override
  State<_TexPackagesDialog> createState() => _ManagerState();
}

class _ManagerState extends State<_TexPackagesDialog>
    with SingleTickerProviderStateMixin {
  late final tabs = TabController(
    length: 3,
    vsync: this,
    initialIndex: widget.initialTabIndex.clamp(0, 2),
  )..addListener(tabChanged);
  final input = TextEditingController(text: playgroundExample);
  TexPackage? seed, draft, trial;
  String? editedId;
  TexPackage? lastSaved;
  bool overlay = false;
  Workspace get w => widget.workspace;
  AppLocalizations get l => AppLocalizations.of(context)!;
  Iterable<String> get ids => w.allTexPackages.map((p) => p.id);
  void tabChanged() => setState(() {
    if (tabs.index != 2) trial = null;
  });
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (seed == null) {
      seed = customCopy(starterTemplates(l).first, ids);
      draft = seed;
    }
  }

  @override
  void dispose() {
    tabs.removeListener(tabChanged);
    tabs.dispose();
    input.dispose();
    super.dispose();
  }

  void edit(TexPackage p, {bool existing = false}) {
    setState(() {
      seed = existing ? p : customCopy(p, ids);
      draft = seed;
      editedId = existing ? p.id : null;
    });
    tabs.animateTo(1);
  }

  void play(TexPackage p, {bool withDraft = false}) {
    setState(() {
      overlay = withDraft;
      trial = !withDraft && !w.enabledTexPackageIds.contains(p.id) ? p : null;
      final example = primaryExampleInput(p);
      if (example.isNotEmpty) input.text = example;
    });
    tabs.animateTo(2);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context), scheme = theme.colorScheme;
    final border = OutlineInputBorder(
      borderRadius: BorderRadius.circular(12),
      borderSide: BorderSide(color: scheme.outlineVariant),
    );
    return Theme(
      data: theme.copyWith(
        inputDecorationTheme: theme.inputDecorationTheme.copyWith(
          isDense: true,
          filled: true,
          border: border,
          enabledBorder: border,
          focusedBorder: border.copyWith(
            borderSide: BorderSide(color: scheme.secondary, width: 1.8),
          ),
          contentPadding: const EdgeInsets.symmetric(
            horizontal: 14,
            vertical: 12,
          ),
        ),
        cardTheme: theme.cardTheme.copyWith(
          margin: EdgeInsets.zero,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(16),
            side: BorderSide(color: scheme.outlineVariant),
          ),
        ),
      ),
      child: ListenableBuilder(
        listenable: w,
        builder: (context, _) => Dialog(
          insetPadding: MediaQuery.sizeOf(context).width >= 700
              ? const EdgeInsets.all(20)
              : const EdgeInsets.symmetric(horizontal: 8, vertical: 12),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1180, maxHeight: 860),
            child: Column(
              children: [
                Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(20, 14, 12, 12),
                  child: LayoutBuilder(
                    builder: (context, bounds) {
                      final compact = bounds.maxWidth < 600;
                      final heading = Row(
                        children: [
                          Container(
                            width: 36,
                            height: 36,
                            decoration: BoxDecoration(
                              color: scheme.primaryContainer,
                              borderRadius: BorderRadius.circular(10),
                            ),
                            child: Icon(
                              Icons.extension_outlined,
                              color: scheme.primary,
                              size: 20,
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: Wrap(
                              spacing: 12,
                              runSpacing: 4,
                              crossAxisAlignment: WrapCrossAlignment.center,
                              children: [
                                Text(
                                  l.texPackages,
                                  style: theme.textTheme.titleLarge?.copyWith(
                                    fontSize: 22,
                                  ),
                                ),
                                StudioBadge(
                                  l.texEnabledCount(
                                    w.enabledTexPackageIds.length,
                                    w.allTexPackages.length,
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ],
                      );
                      final actions = Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          TextButton.icon(
                            icon: const Icon(
                              Icons.auto_awesome_outlined,
                              size: 18,
                            ),
                            label: Text(l.texGuide),
                            onPressed: () => showTexPackagesGuideDialog(
                              context,
                              w.allTexPackages,
                            ),
                          ),
                          IconButton(
                            tooltip: l.close,
                            onPressed: () => Navigator.pop(context),
                            icon: const Icon(Icons.close),
                          ),
                        ],
                      );
                      if (compact) {
                        return Column(
                          crossAxisAlignment: CrossAxisAlignment.end,
                          children: [heading, actions],
                        );
                      }
                      return Row(
                        children: [
                          Expanded(child: heading),
                          actions,
                        ],
                      );
                    },
                  ),
                ),
                TabBar(
                  controller: tabs,
                  labelPadding: const EdgeInsets.symmetric(horizontal: 4),
                  indicatorColor: scheme.primary,
                  dividerColor: scheme.outlineVariant,
                  overlayColor: WidgetStateProperty.resolveWith(
                    (states) => states.contains(WidgetState.hovered)
                        ? scheme.primary.withValues(alpha: .06)
                        : Colors.transparent,
                  ),
                  tabs: [
                    for (final (icon, label) in [
                      (Icons.widgets_outlined, l.texLibrary),
                      (Icons.tune_outlined, l.texEditor),
                      (Icons.science_outlined, l.texPlay),
                    ])
                      Tab(
                        height: 44,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Icon(icon, size: 18),
                            const SizedBox(width: 8),
                            Flexible(
                              child: Text(
                                label,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
                Expanded(
                  child: IndexedStack(
                    index: tabs.index,
                    sizing: StackFit.expand,
                    children: [
                      LibraryTab(
                        key: ObjectKey(lastSaved),
                        initialQuery: lastSaved?.id ?? '',
                        workspace: w,
                        onPick: widget.pick,
                        onSave: widget.save,
                        onNew: () => edit(starterTemplates(l).first),
                        onEdit: (p) => edit(p, existing: !p.builtIn),
                        onTry: play,
                      ),
                      EditorTab(
                        key: ObjectKey(seed),
                        initial: seed!,
                        installedPackages: w.allTexPackages,
                        unavailableIds: {
                          for (final id in ids)
                            if (id != editedId) id,
                        },
                        onTemplate: edit,
                        onDraft: (p) => draft = p,
                        onTry: (p) => play(p, withDraft: true),
                        onSave: (p) {
                          final issues = w.saveCustomTexPackage(
                            p,
                            enabled: true,
                          );
                          if (issues.any(
                            (d) => d.severity == TexDiagnosticSeverity.error,
                          )) {
                            return;
                          }
                          if (editedId != null && editedId != p.id) {
                            w.deleteCustomTexPackage(editedId!);
                          }
                          lastSaved = p;
                          editedId = p.id;
                          draft = p;
                          tabs.animateTo(0);
                        },
                      ),
                      if (tabs.index == 2)
                        PlaygroundTab(
                          workspace: w,
                          controller: input,
                          packages: [
                            ...w.activeTexPackages,
                            if (trial != null &&
                                !w.enabledTexPackageIds.contains(trial!.id))
                              trial!,
                          ],
                          draft: draft,
                          includeDraft: overlay,
                          onOverlay: (v) => setState(() => overlay = v),
                          onInsertText: widget.insert == null
                              ? null
                              : (s) {
                                  widget.insert!(s);
                                  Navigator.pop(context);
                                },
                        )
                      else
                        const SizedBox.shrink(),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
