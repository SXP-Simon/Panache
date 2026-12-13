import 'dart:convert';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:file_saver/file_saver.dart';
import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/hand_samples.dart';
import '../../models/guided_session.dart';
import '../handwriting_pad.dart';
import 'settings_fields.dart';

class HandSampleControls extends StatelessWidget {
  const HandSampleControls({super.key, required this.fields});
  final SettingsFields fields;
  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final pack = fields.settings.handSamples;
    void commit(HandSamples? next) {
      if (!context.mounted || fields.settings.handSamples != pack) return;
      fields.settings.handSamples = next;
      fields.onEdited();
    }

    void fail(String message) {
      if (context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(message)));
      }
    }

    Future<void> load() async {
      try {
        final file = await FilePicker.platform.pickFiles(
          type: FileType.custom,
          allowedExtensions: ['json'],
          withData: true,
        );
        if (file == null) return;
        final bytes = file.files.single.bytes;
        if (bytes == null || bytes.length > HandSamples.maxBytes) {
          return fail(l.handError);
        }
        final next = HandSamples.parse(utf8.decode(bytes));
        if (next == null) return fail(l.handError);
        commit(next);
      } catch (_) {
        fail(l.handFileError);
      }
    }

    Future<void> save() async {
      try {
        await FileSaver.instance.saveAs(
          name: 'Panache.panache-hand',
          bytes: Uint8List.fromList(utf8.encode(pack!.encoded)),
          fileExtension: 'json',
          mimeType: MimeType.json,
        );
      } catch (_) {
        fail(l.handFileError);
      }
    }

    Future<void> write() async {
      final next = await showDialog<HandSamples>(
        context: context,
        builder: (_) => WriteSampleDialog(pack),
      );
      if (next != null) commit(next);
    }

    Future<void> remove() async {
      final ok = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l.handOff),
          content: Text(l.handConfirm),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: Text(l.cancel),
            ),
            FilledButton.icon(
              onPressed: () => Navigator.pop(ctx, true),
              icon: const Icon(Icons.delete_outline),
              label: Text(l.handOff),
            ),
          ],
        ),
      );
      if (ok == true) commit(null);
    }

    Widget action(String title, IconData icon, VoidCallback f) =>
        TextButton.icon(
          onPressed: fields.locked ? null : f,
          icon: Icon(icon),
          label: Text(title),
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(l.handHint),
        if (pack != null)
          Text(
            '${pack.name} · ${pack.license}\n${l.handCount(pack.characters, pack.forms)}',
            style: Theme.of(context).textTheme.titleSmall,
          ),
        Wrap(
          children: [
            if (pack == null || pack.license == 'private')
              action(l.handWrite, Icons.draw_outlined, write),
            if (pack == null)
              action(l.handImport, Icons.file_open_outlined, load)
            else ...[
              action(l.handExport, Icons.file_download_outlined, save),
              action(l.handOff, Icons.delete_outline, remove),
            ],
          ],
        ),
      ],
    );
  }
}

class WriteSampleDialog extends StatefulWidget {
  const WriteSampleDialog(this.pack, {super.key});
  final HandSamples? pack;
  @override
  State<WriteSampleDialog> createState() => _WriteSampleState();
}

class _WriteSampleState extends State<WriteSampleDialog> {
  String character = '';
  final input = HandwritingInput();
  bool invalid = false;

  void finish() {
    final next = HandSamples.add(
      widget.pack,
      character.trim(),
      GuidedSession.path(input.strokes),
    );
    if (next == null) {
      setState(() => invalid = true);
      return;
    }
    Navigator.pop(context, next);
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final colors = Theme.of(context).colorScheme;
    return AlertDialog(
      scrollable: true,
      title: Text(l.handWrite),
      content: SizedBox(
        width: 280,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              maxLength: 1,
              onChanged: (s) => setState(() {
                character = s;
                invalid = false;
              }),
              decoration: InputDecoration(labelText: l.handInput),
            ),
            HandwritingPad(
              input: input,
              onChanged: () => setState(() => invalid = input.invalid),
            ),
            if (invalid)
              Text(l.handError, style: TextStyle(color: colors.error)),
            TextButton.icon(
              onPressed: input.strokes.isEmpty || input.drawing
                  ? null
                  : () => setState(() {
                      input.undo();
                      invalid = false;
                    }),
              icon: const Icon(Icons.undo),
              label: Text(l.undo),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton.icon(
          onPressed:
              input.strokes.isEmpty ||
                  input.drawing ||
                  input.invalid ||
                  !HandSamples.isHan(character.trim())
              ? null
              : finish,
          icon: const Icon(Icons.check),
          label: Text(l.save),
        ),
      ],
    );
  }
}
