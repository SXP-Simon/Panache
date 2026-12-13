import 'dart:async';

import 'package:file_saver/file_saver.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;
import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/handwriting_profile.dart';
import '../../services/api.dart';
import '../../services/font_preview_loader.dart';
import '../../services/handwriting_measurement.dart';
import '../../services/workspace.dart';
import 'profile_editor.dart';
import 'profile_preview.dart';

class MeasurementPage extends StatefulWidget {
  const MeasurementPage({
    super.key,
    required this.workspace,
    this.previous,
    this.guided,
    this.pickImage = pickHandwritingImage,
  });
  final Workspace workspace;
  final HandwritingProfile? previous, guided;
  final Future<Uint8List?> Function({required bool camera}) pickImage;
  @override
  State<MeasurementPage> createState() => _MeasurementPageState();
}

class _MeasurementPageState extends State<MeasurementPage> {
  Workspace get w => widget.workspace;
  AppLocalizations get l => AppLocalizations.of(context)!;
  SampleSource mode = SampleSource.sheet;
  bool get guided => widget.guided != null;
  @override
  void initState() {
    super.initState();
    if (guided) {
      mode = SampleSource.guided;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) analyze();
      });
    }
  }

  MeasurementRequest? request;
  HandwritingMeasurement? report;
  String? error;
  bool picking = false;
  int selected = 0;
  bool get busy => request != null || picking;
  bool get cameraAvailable =>
      !kIsWeb &&
      {
        TargetPlatform.android,
        TargetPlatform.iOS,
      }.contains(defaultTargetPlatform);

  @override
  void dispose() {
    unawaited(request?.cancel());
    super.dispose();
  }

  Future<void> saveSheet() async {
    setState(() {
      picking = true;
      error = null;
    });
    try {
      final language = Localizations.localeOf(context).languageCode;
      final data = await rootBundle.load(
        language == 'zh'
            ? 'assets/hand-profile.html'
            : 'assets/hand-profile-en.html',
      );
      await FileSaver.instance.saveAs(
        name: 'Panache-A4',
        bytes: Uint8List.sublistView(data),
        fileExtension: 'html',
        mimeType: MimeType.custom,
        customMimeType: 'text/html',
      );
    } catch (_) {
      if (mounted) setState(() => error = l.measureSaveFailed);
    } finally {
      if (mounted) setState(() => picking = false);
    }
  }

  Future<void> analyze({bool camera = false}) async {
    if (!w.connected || !w.api.supportsMeasurement) {
      setState(() => error = l.measureOffline);
      return;
    }
    setState(() {
      picking = true;
      error = null;
    });
    final Uint8List? bytes;
    try {
      bytes = await widget.pickImage(camera: camera);
      if (bytes == null || !mounted) return;
      if (!await allowProfileUpload(context, w, image: true, guided: guided) ||
          !mounted) {
        return;
      }
    } catch (e) {
      if (mounted) {
        setState(
          () => error = camera && e is! FormatException
              ? l.measureCameraError
              : l.measureHelp,
        );
      }
      return;
    } finally {
      if (mounted) setState(() => picking = false);
    }
    final job = MeasurementRequest(w.api);
    setState(() {
      request = job;
      report = null;
    });
    try {
      final data = await job.run(
        bytes,
        mode,
        int.tryParse(w.settings.values['font_size']!) ?? 48,
      );
      if (!mounted || request != job || w.api != job.api) return;
      final next = HandwritingMeasurement.parse(
        data,
        mode,
        w.fonts,
        widget.guided?.name ??
            widget.previous?.name ??
            '${l.myHandwriting} ${w.profiles.length + 1}',
        previous: widget.guided ?? widget.previous,
      );
      setState(() {
        report = next;
        selected = 0;
      });
    } catch (e) {
      if (!mounted || request != job) return;
      setState(
        () => error = switch (e) {
          ApiException(code: 'queue_full') => l.measureQueue,
          ApiException(
            code: 'invalid_image' ||
                'image_limit' ||
                'invalid_upload' ||
                'upload_limit',
          ) =>
            l.measureHelp,
          ApiException(code: 'cancelled') => null,
          _ => l.measureFailure,
        },
      );
    } finally {
      if (mounted && request == job) setState(() => request = null);
    }
  }

  Future<void> save(HandwritingProfile profile) async {
    final saved = await Navigator.push<bool>(
      context,
      MaterialPageRoute(
        builder: (_) => ProfileEditor(
          workspace: w,
          initial: profile,
          previous: widget.previous,
        ),
      ),
    );
    if (saved == true && mounted) Navigator.pop(context, true);
  }

  Widget results(HandwritingMeasurement data) {
    final theme = Theme.of(context);
    final profile = data.candidates[selected];
    final metrics = data.metrics;
    String px(String k) => '${metrics[k]!.toStringAsFixed(2)} px';
    String degrees(String k) => '${metrics[k]!.toStringAsFixed(1)}°';
    final displayed = [
      (l.measureAspect, metrics['aspect']!.toStringAsFixed(3)),
      (
        l.measureCoverage,
        '${(metrics['ink_fraction']! * 100).toStringAsFixed(1)}%',
      ),
      (l.measureStroke, px('stroke_px')),
      (l.measureRise, degrees('horizontal_rise_deg')),
      (l.measureBaseline, px('baseline_sigma_px')),
      (l.measureHeight, px('size_sigma_px')),
      (l.measureRow, px('pitch_y_px')),
      (l.measureGap, px('gap_px')),
      (l.measureTilt, degrees('vertical_tilt_deg')),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Wrap(
          spacing: 12,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            Text(l.measureResults, style: theme.textTheme.titleLarge),
            if (data.rectified) Text(l.measureRectified),
            if (profile.ink case final value?)
              Chip(
                avatar: CircleAvatar(
                  backgroundColor: Color(
                    int.parse('ff${value.substring(1)}', radix: 16),
                  ),
                ),
                label: Text(value),
              ),
          ],
        ),
        const SizedBox(height: 8),
        LayoutBuilder(
          builder: (context, box) {
            final cols = (box.maxWidth / 104).floor().clamp(1, 3);
            return Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final (key, value) in displayed)
                  Container(
                    width: (box.maxWidth - (cols - 1) * 8) / cols,
                    decoration: BoxDecoration(
                      color: theme.colorScheme.surfaceContainerHigh,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    padding: const EdgeInsets.all(10),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(key, style: theme.textTheme.bodySmall),
                        Text(
                          value,
                          style: theme.textTheme.titleMedium?.copyWith(
                            color: theme.colorScheme.primary,
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            );
          },
        ),
        const SizedBox(height: 18),
        Text(l.measureFont, style: theme.textTheme.titleLarge),
        Text(l.measureHint),
        Wrap(
          spacing: 8,
          children: [
            for (final (i, item) in data.candidates.indexed)
              ChoiceChip(
                label: Text('${i + 1}  ${formatFontDisplayName(item.font!)}'),
                selected: i == selected,
                onSelected: (_) => setState(() => selected = i),
              ),
          ],
        ),
        const SizedBox(height: 12),
        ProfilePreview(workspace: w, profile: profile),
        const SizedBox(height: 12),
        Text(l.measureAdvice, style: theme.textTheme.bodySmall),
        const SizedBox(height: 12),
        FilledButton.icon(
          onPressed: () => save(profile),
          icon: const Icon(Icons.history_edu_outlined),
          label: Text(
            widget.previous == null ? l.profileCreate : l.profileEdit,
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Text(
          guided
              ? l.guidedTitle
              : widget.previous == null
              ? l.measureStart
              : l.measureAgain,
        ),
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 700),
            child: ListView(
              padding: const EdgeInsets.all(18),
              children: [
                if (report case final result?) ...[
                  results(result),
                  TextButton.icon(
                    onPressed: guided
                        ? () => Navigator.pop(context)
                        : () => setState(() => report = null),
                    icon: const Icon(Icons.refresh),
                    label: Text(l.measureAgain),
                  ),
                ] else ...[
                  if (!guided) ...[
                    SegmentedButton<SampleSource>(
                      segments: [
                        ButtonSegment(
                          value: SampleSource.sheet,
                          label: Text(l.measureSheet),
                          icon: const Icon(Icons.grid_on),
                        ),
                        ButtonSegment(
                          value: SampleSource.notes,
                          label: Text(l.measureNotes),
                          icon: const Icon(Icons.menu_book_outlined),
                        ),
                      ],
                      selected: {mode},
                      onSelectionChanged: busy
                          ? null
                          : (s) => setState(() {
                              mode = s.single;
                              error = null;
                            }),
                    ),
                    const SizedBox(height: 22),
                    Text(
                      mode == SampleSource.sheet
                          ? l.measureSheetHelp
                          : l.measureNotesHelp,
                      style: theme.textTheme.titleMedium,
                    ),
                    if (mode == SampleSource.sheet)
                      Padding(
                        padding: const EdgeInsets.symmetric(vertical: 16),
                        child: Table(
                          border: TableBorder.all(
                            color: theme.colorScheme.outlineVariant,
                          ),
                          children: List.generate(
                            4,
                            (_) => TableRow(
                              children: [
                                for (final c in '明月山河天地'.split(''))
                                  Padding(
                                    padding: const EdgeInsets.all(8),
                                    child: Center(
                                      child: Text(
                                        c,
                                        style: theme.textTheme.titleLarge,
                                      ),
                                    ),
                                  ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    if (mode == SampleSource.sheet)
                      TextButton.icon(
                        onPressed: busy ? null : saveSheet,
                        icon: const Icon(Icons.print_outlined),
                        label: Text(l.measureSaveSheet),
                      ),
                    const SizedBox(height: 10),
                    Text(l.measureHelp),
                  ],
                  const SizedBox(height: 10),
                  Text(
                    w.managedBackend
                        ? l.measureLocal
                        : guided
                        ? l.guidedWarning
                        : l.measureWarning,
                    style: theme.textTheme.bodySmall,
                  ),
                  const SizedBox(height: 20),
                  if (request case final job?) ...[
                    const LinearProgressIndicator(),
                    Text(l.measureBusy),
                    TextButton.icon(
                      onPressed: () {
                        setState(() => request = null);
                        unawaited(job.cancel());
                      },
                      icon: const Icon(Icons.close),
                      label: Text(l.cancel),
                    ),
                  ] else ...[
                    FilledButton.icon(
                      onPressed: busy ? null : analyze,
                      icon: Icon(
                        guided
                            ? Icons.refresh
                            : Icons.add_photo_alternate_outlined,
                      ),
                      label: Text(guided ? l.measureRetry : l.measureFile),
                    ),
                    if (!guided && cameraAvailable)
                      OutlinedButton.icon(
                        onPressed: busy ? null : () => analyze(camera: true),
                        icon: const Icon(Icons.photo_camera_outlined),
                        label: Text(l.measureCamera),
                      ),
                  ],
                  if (error != null)
                    Text(
                      error!,
                      style: TextStyle(color: theme.colorScheme.error),
                    ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
