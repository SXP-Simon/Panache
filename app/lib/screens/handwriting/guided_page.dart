import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/guided_session.dart';
import '../../models/hand_samples.dart';
import '../../models/handwriting_profile.dart';
import '../../services/workspace.dart';
import '../../widgets/handwriting_pad.dart';
import 'measurement_page.dart';
import 'profile_editor.dart';

class GuidedPage extends StatefulWidget {
  const GuidedPage({super.key, required this.workspace, this.previous});
  final Workspace workspace;
  final HandwritingProfile? previous;
  @override
  State<GuidedPage> createState() => _GuidedPageState();
}

class _GuidedPageState extends State<GuidedPage> {
  final forms = List<WrittenForm>.generate(GuidedSession.count, (_) => []);
  final input = HandwritingInput();
  final scroll = ScrollController();
  AppLocalizations get l => AppLocalizations.of(context)!;
  Workspace get w => widget.workspace;
  int index = 0;
  bool get last => index == GuidedSession.count - 1;
  bool get hasInput =>
      input.strokes.isNotEmpty || forms.any((form) => form.isNotEmpty);
  String get letter => GuidedSession.letters[index % 6];
  String? error;
  bool preparing = false;
  Uint8List? png;
  HandwritingProfile? prepared;
  bool separate = false;

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  Future<void> leave() async {
    final discard = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        content: Text(l.guidedDiscard),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: Text(l.cancel),
          ),
          FilledButton.icon(
            onPressed: () => Navigator.pop(ctx, true),
            icon: const Icon(Icons.delete_outline),
            label: Text(l.guidedLeave),
          ),
        ],
      ),
    );
    if (mounted && discard == true) Navigator.pop(context);
  }

  void go(int target) {
    setState(() {
      forms[index] = input.strokes;
      index = target;
      input.replace(forms[index]);
      error = null;
      png = null;
      prepared = null;
    });
    if (scroll.hasClients) scroll.jumpTo(0);
  }

  Future<void> next() async {
    if (input.invalid ||
        HandSamples.add(null, letter, GuidedSession.path(input.strokes)) ==
            null) {
      setState(() => error = l.guidedInvalid);
      return;
    }
    if (!last) {
      go(index + 1);
      return;
    }
    forms[index] = input.strokes;
    setState(() => preparing = true);
    try {
      final session = GuidedSession(forms);
      final previous = widget.previous;
      final combined = session.merge(
        previous == null ? w.settings.handSamples : previous.samples,
        replacing: previous?.session,
      );
      separate = combined == null;
      final pack = combined ?? session.merge(null)!;
      final style =
          previous ??
          HandwritingProfile.fromSettings(l.myHandwriting, w.settings);
      final profile = HandwritingProfile.create(
        previous == null || separate
            ? '${l.myHandwriting} ${w.profiles.length + 1}'
            : previous.name,
        {...style.changes, 'hand_samples': jsonDecode(pack.encoded)},
        session: session,
      );
      final image = await renderGuidedSheet(session);
      try {
        final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
        if (!mounted) return;
        if (bytes == null) throw const FormatException();
        setState(() {
          png = bytes.buffer.asUint8List(
            bytes.offsetInBytes,
            bytes.lengthInBytes,
          );
          prepared = profile;
        });
        if (scroll.hasClients) scroll.jumpTo(0);
      } finally {
        image.dispose();
      }
    } catch (_) {
      if (mounted) setState(() => error = l.profileError);
    } finally {
      if (mounted) setState(() => preparing = false);
    }
  }

  Future<void> review(
    HandwritingProfile profile, {
    required bool measure,
  }) async {
    final previous = separate ? null : widget.previous;
    final saved = await Navigator.push<bool>(
      context,
      MaterialPageRoute(
        builder: (_) => measure
            ? MeasurementPage(
                workspace: w,
                previous: previous,
                guided: profile,
                pickImage: ({required camera}) async => png,
              )
            : ProfileEditor(workspace: w, initial: profile, previous: previous),
      ),
    );
    if (saved == true && mounted) Navigator.pop(context);
  }

  Widget summary(HandwritingProfile profile) {
    final session = profile.session!;
    final theme = Theme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(l.guidedReview, style: theme.textTheme.headlineSmall),
        const SizedBox(height: 12),
        DecoratedBox(
          decoration: BoxDecoration(
            color: Colors.white,
            borderRadius: BorderRadius.circular(16),
          ),
          child: Image.memory(png!),
        ),
        const SizedBox(height: 16),
        Text(
          l.handCount(profile.samples!.characters, profile.samples!.forms),
          style: theme.textTheme.titleLarge,
        ),
        Text(
          [
            '${l.guidedStrokes} ${session.strokes.length}',
            '${l.guidedDuration} ${(session.writingMilliseconds / 1000).toStringAsFixed(1)} s',
            if (session.hasPressure) l.guidedPressure,
          ].join(' · '),
        ),
        const SizedBox(height: 14),
        Text(l.guidedLocal),
        if (separate)
          Text(
            l.guidedMissing,
            style: TextStyle(color: theme.colorScheme.error),
          ),
        const SizedBox(height: 16),
        FilledButton.icon(
          onPressed: () => review(profile, measure: true),
          icon: const Icon(Icons.analytics_outlined),
          label: Text(l.guidedMeasure),
        ),
        OutlinedButton.icon(
          onPressed: () => review(profile, measure: false),
          icon: const Icon(Icons.save_outlined),
          label: Text(separate ? l.guidedKeep : l.guidedSkip),
        ),
        TextButton.icon(
          onPressed: () => go(index),
          icon: const Icon(Icons.arrow_back),
          label: Text(l.guidedPrevious),
        ),
      ],
    );
  }

  Widget pad() {
    final theme = Theme.of(context), colors = theme.colorScheme;
    final idle = !input.drawing && !preparing;
    final canEdit = input.strokes.isNotEmpty && idle;
    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: LinearProgressIndicator(
                value: (index + 1) / GuidedSession.count,
                borderRadius: BorderRadius.circular(8),
              ),
            ),
            const SizedBox(width: 16),
            Text(
              '${index + 1} / ${GuidedSession.count}',
              style: theme.textTheme.titleLarge,
            ),
          ],
        ),
        const SizedBox(height: 12),
        Text(l.guidedInstruction),
        Text(
          letter,
          style: theme.textTheme.displayLarge?.copyWith(color: colors.primary),
        ),
        const SizedBox(height: 8),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceEvenly,
          children: [
            for (final (i, char) in GuidedSession.letters.split('').indexed)
              CircleAvatar(
                radius: 17,
                backgroundColor: index % 6 == i
                    ? colors.primary
                    : colors.surfaceContainerHigh,
                child: Text(
                  char,
                  style: TextStyle(
                    color: index % 6 == i
                        ? colors.onPrimary
                        : colors.onSurfaceVariant,
                  ),
                ),
              ),
          ],
        ),
        const SizedBox(height: 14),
        AbsorbPointer(
          absorbing: preparing,
          child: ColoredBox(
            color: colors.surfaceContainerLowest,
            child: HandwritingPad(
              input: input,
              onChanged: () => setState(() => error = null),
            ),
          ),
        ),
        if (error != null || input.invalid)
          Text(error ?? l.guidedInvalid, style: TextStyle(color: colors.error)),
        Wrap(
          spacing: 6,
          alignment: WrapAlignment.center,
          children: [
            TextButton.icon(
              onPressed: canEdit
                  ? () => setState(() {
                      input.undo();
                      error = null;
                    })
                  : null,
              icon: const Icon(Icons.undo),
              label: Text(l.undo),
            ),
            TextButton.icon(
              onPressed: canEdit
                  ? () => setState(() {
                      input.replace([]);
                      error = null;
                    })
                  : null,
              icon: const Icon(Icons.refresh),
              label: Text(l.guidedClear),
            ),
          ],
        ),
        Wrap(
          spacing: 12,
          alignment: WrapAlignment.center,
          children: [
            OutlinedButton.icon(
              onPressed: idle && index > 0 ? () => go(index - 1) : null,
              icon: const Icon(Icons.arrow_back),
              label: Text(l.guidedPrevious),
            ),
            FilledButton.icon(
              onPressed: canEdit && !input.invalid ? next : null,
              icon: Icon(last ? Icons.check : Icons.arrow_forward),
              label: Text(last ? l.guidedFinish : l.guidedNext),
            ),
          ],
        ),
        const SizedBox(height: 16),
        Text(l.guidedBatch, style: theme.textTheme.bodySmall),
        const SizedBox(height: 8),
        Text(l.guidedLocal, style: theme.textTheme.bodySmall),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: !hasInput,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) {
          if (png != null) {
            go(index);
          } else {
            leave();
          }
        }
      },
      child: Scaffold(
        appBar: AppBar(title: Text(l.guidedTitle)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 432),
              child: SingleChildScrollView(
                controller: scroll,
                padding: const EdgeInsets.all(20),
                child: prepared == null ? pad() : summary(prepared!),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
