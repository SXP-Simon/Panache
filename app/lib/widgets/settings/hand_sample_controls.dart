import 'dart:convert';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:file_saver/file_saver.dart';
import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/hand_samples.dart';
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
  final HandForm strokes = [];
  bool invalid = false;
  int? pointer;
  int count = 0;
  void record(Offset local, double width) {
    final p = [
      for (final v in [local.dx, local.dy])
        (v * 1000 / width).round().clamp(0, 1000),
    ];
    final path = strokes.last;
    if (path.isNotEmpty &&
        (path.last[0] - p[0]).abs() + (path.last[1] - p[1]).abs() < 10) {
      return;
    }
    if (count >= 512) {
      setState(() => invalid = true);
      return;
    }
    setState(() {
      path.add(p);
      count++;
    });
  }

  void undo() {
    setState(() {
      count -= strokes.removeLast().length;
      invalid = false;
    });
  }

  void finish() {
    final next = HandSamples.add(widget.pack, character.trim(), strokes);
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
            AspectRatio(
              aspectRatio: 1,
              child: Builder(
                builder: (context) => Listener(
                  key: const ValueKey('hand-pad'),
                  behavior: HitTestBehavior.opaque,
                  onPointerDown: (e) {
                    if (pointer != null) return;
                    if (strokes.length >= 40 || count >= 512) {
                      setState(() => invalid = true);
                      return;
                    }
                    pointer = e.pointer;
                    strokes.add([]);
                    record(e.localPosition, context.size!.width);
                  },
                  onPointerMove: (e) {
                    if (pointer == e.pointer) {
                      record(e.localPosition, context.size!.width);
                    }
                  },
                  onPointerCancel: (e) {
                    if (pointer == e.pointer) {
                      pointer = null;
                      undo();
                    }
                  },
                  onPointerUp: (e) {
                    if (pointer != e.pointer) return;
                    record(e.localPosition, context.size!.width);
                    setState(() => pointer = null);
                    if (strokes.last.length < 2) undo();
                  },
                  child: GestureDetector(
                    onPanUpdate: (_) {},
                    child: CustomPaint(painter: _Pad(strokes, colors)),
                  ),
                ),
              ),
            ),
            if (invalid)
              Text(l.handError, style: TextStyle(color: colors.error)),
            TextButton.icon(
              onPressed: strokes.isEmpty || pointer != null ? null : undo,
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
              strokes.isEmpty ||
                  pointer != null ||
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

class _Pad extends CustomPainter {
  _Pad(this.strokes, this.colors);
  final HandForm strokes;
  final ColorScheme colors;
  @override
  void paint(Canvas canvas, Size size) {
    final guide = Paint()
      ..style = PaintingStyle.stroke
      ..color = colors.outlineVariant;
    canvas.drawRect(Offset.zero & size, guide);
    canvas.drawLine(
      Offset(size.width / 2, 0),
      Offset(size.width / 2, size.height),
      guide,
    );
    canvas.drawLine(
      Offset(0, size.height / 2),
      Offset(size.width, size.height / 2),
      guide,
    );
    canvas.scale(size.width / 1000);
    final pen = Paint()
      ..color = colors.onSurface
      ..strokeWidth = 28
      ..strokeCap = StrokeCap.round;
    Offset at(List<int> p) => Offset(p[0].toDouble(), p[1].toDouble());
    for (final stroke in strokes) {
      for (var i = 1; i < stroke.length; i++) {
        canvas.drawLine(at(stroke[i - 1]), at(stroke[i]), pen);
      }
    }
  }

  @override
  bool shouldRepaint(_Pad oldDelegate) => true;
}
