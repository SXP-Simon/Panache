import 'dart:convert';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:file_saver/file_saver.dart';
import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/handwriting_profile.dart';
import '../../services/font_preview_loader.dart';
import '../../services/workspace.dart';
import 'profile_editor.dart';
import 'guided_page.dart';
import 'measurement_page.dart';
import 'profile_preview.dart';
import '../../services/illustration_import.dart';

class ProfilesPage extends StatefulWidget {
  const ProfilesPage({super.key, required this.workspace});
  final Workspace workspace;
  @override
  State<ProfilesPage> createState() => _ProfilesPageState();
}

class _ProfilesPageState extends State<ProfilesPage> {
  Workspace get w => widget.workspace;
  AppLocalizations get l => AppLocalizations.of(context)!;

  void notify(String text) =>
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));

  Future<void> edit(
    HandwritingProfile initial, {
    HandwritingProfile? previous,
  }) async {
    await Navigator.push<bool>(
      context,
      MaterialPageRoute(
        builder: (_) =>
            ProfileEditor(workspace: w, initial: initial, previous: previous),
      ),
    );
  }

  void fromSettings([HandwritingProfile? previous]) {
    if (w.fontFile != null) return notify(l.profileCustomFont);
    try {
      edit(
        HandwritingProfile.fromSettings(
          previous?.name ?? '${l.myHandwriting} ${w.profiles.length + 1}',
          w.settings,
        ),
        previous: previous,
      );
    } on FormatException {
      notify(l.profileError);
    }
  }

  void guide([HandwritingProfile? previous]) {
    Navigator.push<void>(
      context,
      MaterialPageRoute(
        builder: (_) => GuidedPage(workspace: w, previous: previous),
      ),
    );
  }

  void measure([HandwritingProfile? previous]) {
    Navigator.push<bool>(
      context,
      MaterialPageRoute(
        builder: (_) => MeasurementPage(workspace: w, previous: previous),
      ),
    );
  }

  Future<void> preview(HandwritingProfile item) async {
    if (!await allowProfileUpload(context, w, image: false) || !mounted) return;
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(item.name),
        scrollable: true,
        content: SizedBox(
          width: 540,
          child: ProfilePreview(workspace: w, profile: item),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx), child: Text(l.close)),
        ],
      ),
    );
  }

  Future<void> load() async {
    try {
      final selection = await FilePicker.platform.pickFiles(
        type: FileType.custom,
        allowedExtensions: ['json'],
        withData: false,
        withReadStream: true,
      );
      if (!mounted || selection == null) return;
      final bytes = (await readIllustrationFile(
        selection.files.single,
        byteLimit: HandwritingProfile.maxBytes,
      )).bytes;
      if (!mounted) return;
      await edit(HandwritingProfile.parse(utf8.decode(bytes)));
    } on FormatException {
      if (mounted) notify(l.profileError);
    } catch (_) {
      if (mounted) notify(l.profileExportFailed);
    }
  }

  Future<void> export(HandwritingProfile item) async {
    try {
      await FileSaver.instance.saveAs(
        name: 'Panache.panache-profile',
        bytes: Uint8List.fromList(utf8.encode(jsonEncode(item))),
        fileExtension: 'json',
        mimeType: MimeType.json,
      );
    } catch (_) {
      if (mounted) notify(l.profileExportFailed);
    }
  }

  Future<void> remove(HandwritingProfile item) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(item.name),
        content: Text(l.profileRemove),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: Text(l.cancel),
          ),
          FilledButton.icon(
            onPressed: () => Navigator.pop(ctx, true),
            icon: const Icon(Icons.delete_outline),
            label: Text(l.texDelete),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    final saved = await w.changeProfile(previous: item);
    if (!saved && mounted) notify(l.profileSaveError);
  }

  Future<void> compare(HandwritingProfile item) async {
    final other = await showDialog<HandwritingProfile>(
      context: context,
      builder: (ctx) => SimpleDialog(
        title: Text(l.profileCompare),
        children: [
          for (final entry in w.profiles)
            if (entry != item)
              SimpleDialogOption(
                onPressed: () => Navigator.pop(ctx, entry),
                child: Text(entry.name),
              ),
        ],
      ),
    );
    if (!mounted || other == null) return;
    final zh = Localizations.localeOf(context).languageCode == 'zh';
    String? pressure(HandwritingProfile p) =>
        switch (p.changes['math_pen_dynamics']) {
          true => l.profileOn,
          false => l.profileOff,
          _ => null,
        };
    TableRow row(String label, String? a, String? b) => TableRow(
      children: [
        for (final value in [label, a, b])
          Padding(
            padding: const EdgeInsets.all(6),
            child: Text(
              value ?? '—',
              style: TextStyle(
                fontWeight: a == b ? FontWeight.normal : FontWeight.bold,
              ),
            ),
          ),
      ],
    );
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.profileCompare),
        scrollable: true,
        content: SizedBox(
          width: 540,
          child: Table(
            children: [
              row('', item.name, other.name),
              row(l.font, item.font, other.font),
              row(l.profileColor, item.ink, other.ink),
              row(l.mathPenDynamics, pressure(item), pressure(other)),
              for (final (key, label) in [
                ('writing_rhythm', l.writingRhythm),
                ('optical_spacing', l.opticalSpacing),
              ])
                row(
                  '$label (%)',
                  item.changes[key]?.toString(),
                  other.changes[key]?.toString(),
                ),
              row(
                l.handTitle,
                item.samples?.forms.toString(),
                other.samples?.forms.toString(),
              ),
              for (final p in HandwritingProfile.fields)
                if (item.changes.containsKey(p.key) ||
                    other.changes.containsKey(p.key))
                  row(
                    zh ? p.zh : p.en,
                    item.changes[p.key]?.toString(),
                    other.changes[p.key]?.toString(),
                  ),
            ],
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx), child: Text(l.close)),
        ],
      ),
    );
  }

  Widget profile(HandwritingProfile item) {
    final pack = item.samples;
    final font = item.font;
    final available = font == null || w.fonts.contains(font);
    final ink = item.ink;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                if (ink != null) ...[
                  CircleAvatar(
                    radius: 10,
                    backgroundColor: Color(
                      int.parse('ff${ink.substring(1)}', radix: 16),
                    ),
                  ),
                  const SizedBox(width: 10),
                ],
                Expanded(
                  child: Text(
                    item.name,
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Text(
              [
                font == null ? l.profileInherit : formatFontDisplayName(font),
                ?ink,
              ].join('  ·  '),
            ),
            Text(
              pack == null
                  ? l.profileNoSamples
                  : l.handCount(pack.characters, pack.forms),
            ),
            if (!available)
              Text(
                l.profileMissingFont,
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            if (item.session case final session?)
              Text(
                [
                  '${l.guidedStrokes} ${session.strokes.length}',
                  '${l.guidedDuration} ${(session.writingMilliseconds / 1000).toStringAsFixed(1)} s',
                  if (session.hasPressure) l.guidedPressure,
                ].join(' · '),
              ),
            const Divider(),
            Wrap(
              spacing: 6,
              children: [
                FilledButton.tonalIcon(
                  onPressed: available
                      ? () => Navigator.pop(context, item)
                      : null,
                  icon: const Icon(Icons.check),
                  label: Text(l.profileApply),
                ),
                TextButton.icon(
                  onPressed: () => edit(item, previous: item),
                  icon: const Icon(Icons.edit_outlined),
                  label: Text(l.texEdit),
                ),
                TextButton.icon(
                  onPressed: available ? () => preview(item) : null,
                  icon: const Icon(Icons.border_color_outlined),
                  label: Text(l.measurePreview),
                ),
                if (w.profiles.length > 1)
                  TextButton.icon(
                    onPressed: () => compare(item),
                    icon: const Icon(Icons.compare_arrows),
                    label: Text(l.profileCompare),
                  ),
              ],
            ),
            ExpansionTile(
              tilePadding: EdgeInsets.zero,
              title: Text(l.profileEdit),
              leading: const Icon(Icons.tune),
              children: [
                ListTile(
                  leading: const Icon(Icons.draw_outlined),
                  title: Text(l.guidedRepeat),
                  onTap: () => guide(item),
                ),
                ListTile(
                  leading: const Icon(Icons.add_a_photo_outlined),
                  title: Text(l.measureAgain),
                  onTap: () => measure(item),
                ),
                ListTile(
                  leading: const Icon(Icons.sync),
                  title: Text(l.profileReplace),
                  onTap: () => fromSettings(item),
                ),
                ListTile(
                  leading: const Icon(Icons.download_outlined),
                  title: Text(l.profileExport),
                  onTap: () => export(item),
                ),
                ListTile(
                  leading: const Icon(Icons.delete_outline),
                  title: Text(l.texDelete),
                  onTap: () => remove(item),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(l.myHandwriting)),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 720),
            child: ListenableBuilder(
              listenable: w,
              builder: (context, _) => ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  if (w.profilesDamaged)
                    Text(l.profileReadError)
                  else ...[
                    Card(
                      color: theme.colorScheme.secondaryContainer,
                      child: Padding(
                        padding: const EdgeInsets.all(18),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              l.profileCreate,
                              style: theme.textTheme.headlineSmall,
                            ),
                            const SizedBox(height: 8),
                            Text(l.profileHint),
                            const SizedBox(height: 12),
                            Wrap(
                              spacing: 8,
                              children: [
                                FilledButton.icon(
                                  onPressed: () => guide(),
                                  icon: const Icon(Icons.draw_outlined),
                                  label: Text(l.guidedTitle),
                                ),
                                OutlinedButton.icon(
                                  onPressed: () => measure(),
                                  icon: const Icon(Icons.add_a_photo_outlined),
                                  label: Text(l.measureStart),
                                ),
                                OutlinedButton.icon(
                                  onPressed: () => fromSettings(),
                                  icon: const Icon(Icons.add),
                                  label: Text(l.profileCurrent),
                                ),
                                OutlinedButton.icon(
                                  onPressed: load,
                                  icon: const Icon(Icons.file_open_outlined),
                                  label: Text(l.profileImport),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ),
                    ),
                    const SizedBox(height: 16),
                    Text(l.profileLibrary, style: theme.textTheme.titleLarge),
                    Text(l.profileSaveHint),
                    if (!w.managedBackend) Text(l.profileRemote),
                    const SizedBox(height: 10),
                    for (final item in w.profiles) profile(item),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
