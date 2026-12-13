import 'dart:convert';

import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/handwriting_profile.dart';
import '../../models/hand_samples.dart';
import '../../services/font_preview_loader.dart';
import '../../services/workspace.dart';
import '../../widgets/settings/hand_sample_controls.dart';

class ProfileEditor extends StatefulWidget {
  const ProfileEditor({
    super.key,
    required this.workspace,
    required this.initial,
    this.previous,
  });
  final Workspace workspace;
  final HandwritingProfile initial;
  final HandwritingProfile? previous;
  @override
  State<ProfileEditor> createState() => _ProfileEditorState();
}

class _ProfileEditorState extends State<ProfileEditor> {
  late String name = widget.initial.name;
  late final values = {...widget.initial.changes};
  late HandSamples? samples = widget.initial.samples;
  String? error;
  bool saving = false;
  AppLocalizations get l => AppLocalizations.of(context)!;

  Future<void> save() async {
    final w = widget.workspace;
    if (!HandwritingProfile.validName(name) ||
        w.profiles.any(
          (item) => item != widget.previous && item.name == name.trim(),
        )) {
      setState(() => error = l.profileBadName);
      return;
    }
    try {
      final updated = HandwritingProfile.create(
        name,
        values,
        session: widget.initial.session,
      );
      setState(() => saving = true);
      final ok = await w.changeProfile(
        previous: widget.previous,
        next: updated,
      );
      if (!mounted) return;
      if (ok) {
        Navigator.pop(context, true);
        return;
      }
      setState(() {
        saving = false;
        error = l.profileSaveError;
      });
    } on FormatException {
      setState(() => error = l.profileError);
    }
  }

  Future<void> addForm() async {
    final next = await showDialog<HandSamples>(
      context: context,
      builder: (_) => WriteSampleDialog(samples),
    );
    if (!mounted || next == null) return;
    setState(() {
      samples = next;
      values['hand_samples'] = jsonDecode(next.encoded);
    });
  }

  @override
  Widget build(BuildContext context) {
    final fonts = {...widget.workspace.fonts, ?widget.initial.font};
    final zh = Localizations.localeOf(context).languageCode == 'zh';
    final pack = samples;
    return Scaffold(
      appBar: AppBar(
        title: Text(widget.previous == null ? l.profileCreate : l.profileEdit),
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 680),
            child: ListView(
              padding: const EdgeInsets.all(20),
              children: [
                TextFormField(
                  initialValue: name,
                  maxLength: 48,
                  decoration: InputDecoration(labelText: l.profileName),
                  onChanged: (s) => name = s,
                ),
                DropdownButtonFormField<String>(
                  isExpanded: true,
                  initialValue: values['font'] ?? '',
                  decoration: InputDecoration(labelText: l.font),
                  items: [
                    DropdownMenuItem(value: '', child: Text(l.profileInherit)),
                    for (final font in fonts)
                      DropdownMenuItem(
                        value: font,
                        child: Text(formatFontDisplayName(font)),
                      ),
                  ],
                  onChanged: (s) {
                    if (s == null || s.isEmpty) {
                      values.remove('font');
                    } else {
                      values['font'] = s;
                    }
                  },
                ),
                const SizedBox(height: 16),
                TextFormField(
                  initialValue: values['ink'],
                  decoration: InputDecoration(
                    labelText: l.profileColor,
                    hintText: l.profileInherit,
                  ),
                  onChanged: (s) {
                    if (s.trim().isEmpty) {
                      values.remove('ink');
                    } else {
                      values['ink'] = s.trim();
                    }
                  },
                ),
                const SizedBox(height: 12),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          l.handTitle,
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        Text(
                          pack == null
                              ? l.profileNoSamples
                              : l.handCount(pack.characters, pack.forms),
                        ),
                        if (pack == null || pack.license == 'private')
                          TextButton.icon(
                            onPressed: addForm,
                            icon: const Icon(Icons.draw_outlined),
                            label: Text(l.handWrite),
                          ),
                      ],
                    ),
                  ),
                ),
                const SizedBox(height: 12),
                DropdownButtonFormField<String>(
                  initialValue: values['math_pen_dynamics']?.toString() ?? '',
                  decoration: InputDecoration(labelText: l.mathPenDynamics),
                  items: [
                    DropdownMenuItem(value: '', child: Text(l.profileInherit)),
                    DropdownMenuItem(value: 'true', child: Text(l.profileOn)),
                    DropdownMenuItem(value: 'false', child: Text(l.profileOff)),
                  ],
                  onChanged: (v) {
                    if (v == null || v.isEmpty) {
                      values.remove('math_pen_dynamics');
                    } else {
                      values['math_pen_dynamics'] = v == 'true';
                    }
                  },
                ),
                const SizedBox(height: 12),
                LayoutBuilder(
                  builder: (context, box) => Wrap(
                    spacing: 12,
                    runSpacing: 16,
                    children: [
                      for (final (key, label) in [
                        ('writing_rhythm', l.writingRhythm),
                        ('optical_spacing', l.opticalSpacing),
                      ])
                        SizedBox(
                          width: box.maxWidth < 300
                              ? box.maxWidth
                              : (box.maxWidth - 12) / 2,
                          child: TextFormField(
                            initialValue: values[key]?.toString(),
                            keyboardType: TextInputType.number,
                            decoration: InputDecoration(
                              labelText: label,
                              suffixText: '%',
                              hintText: l.profileInherit,
                            ),
                            onChanged: (s) {
                              if (s.trim().isEmpty) {
                                values.remove(key);
                              } else {
                                values[key] = int.tryParse(s);
                              }
                            },
                          ),
                        ),
                      for (final p in HandwritingProfile.fields)
                        SizedBox(
                          width: box.maxWidth < 300
                              ? box.maxWidth
                              : (box.maxWidth - 12) / 2,
                          child: TextFormField(
                            initialValue: values[p.key]?.toString(),
                            keyboardType: TextInputType.numberWithOptions(
                              decimal: true,
                              signed: p.minimum < 0,
                            ),
                            decoration: InputDecoration(
                              labelText: zh ? p.zh : p.en,
                              hintText: l.profileInherit,
                            ),
                            onChanged: (s) {
                              if (s.trim().isEmpty) {
                                values.remove(p.key);
                              } else {
                                values[p.key] = num.tryParse(s);
                              }
                            },
                          ),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
      bottomNavigationBar: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (error != null)
                Text(
                  error!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              FilledButton.icon(
                onPressed: saving ? null : save,
                icon: const Icon(Icons.save_outlined),
                label: Text(l.save),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
