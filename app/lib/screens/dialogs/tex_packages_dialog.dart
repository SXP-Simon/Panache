import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/workspace.dart';
import '../../tex_packages/tex_package.dart';
import 'tex_packages/editor_tab.dart';
import 'tex_packages/library_tab.dart';
import 'tex_packages/playground_tab.dart';
import 'tex_packages/starter_templates.dart';

Future<void> showTexPackagesDialog(
  BuildContext context, {
  required Workspace workspace,
  Future<String?> Function()? onPickJsonFile,
  Future<void> Function(String filename, String content)? onSaveJsonFile,
  ValueChanged<String>? onInsertText,
}) => showDialog<void>(
  context: context,
  builder: (_) =>
      _Manager(workspace, onPickJsonFile, onSaveJsonFile, onInsertText),
);

class _Manager extends StatefulWidget {
  const _Manager(this.workspace, this.pick, this.save, this.insert);
  final Workspace workspace;
  final Future<String?> Function()? pick;
  final Future<void> Function(String, String)? save;
  final ValueChanged<String>? insert;
  @override
  State<_Manager> createState() => _ManagerState();
}

class _ManagerState extends State<_Manager>
    with SingleTickerProviderStateMixin {
  late final tabs = TabController(length: 3, vsync: this)
    ..addListener(tabChanged);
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
      input.text =
          [
            ...p.examples.map((example) => example.input),
            ...p.macros.map((rule) => rule.example),
            ...p.drawings.map((rule) => rule.example),
          ].where((example) => example.isNotEmpty).firstOrNull ??
          input.text;
    });
    tabs.animateTo(2);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: w,
    builder: (context, _) => Dialog(
      insetPadding: const EdgeInsets.symmetric(horizontal: 8, vertical: 12),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 1120, maxHeight: 840),
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 8, 0),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      l.texPackages,
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ),
                  IconButton(
                    tooltip: l.close,
                    onPressed: () => Navigator.pop(context),
                    icon: const Icon(Icons.close),
                  ),
                ],
              ),
            ),
            TabBar(
              controller: tabs,
              tabs: [
                Tab(text: l.texLibrary),
                Tab(text: l.texEditor),
                Tab(text: l.texPlay),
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
                    unavailableIds: {
                      for (final id in ids)
                        if (id != editedId) id,
                    },
                    onTemplate: edit,
                    onDraft: (p) => draft = p,
                    onTry: (p) => play(p, withDraft: true),
                    onSave: (p) {
                      final issues = w.saveCustomTexPackage(p, enabled: true);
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
  );
}
