import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../services/text_preparation/prepare.dart';
import '../services/text_preparation/trace_native.dart'
    if (dart.library.js_interop) '../services/text_preparation/trace_web.dart';
import '../tex_packages/tex_package.dart';

/// Coordinates a preparation job with the editor that requested it. The caller
/// owns the editor and its native undo stack; this stores one formatting step.
class EditorPreparation extends ChangeNotifier {
  EditorPreparation({
    required this.readText,
    required this.applyText,
    required this.onFailure,
    this.start,
  });

  final String Function() readText;
  final ValueChanged<String> applyText;
  final VoidCallback onFailure;
  final TextPreparationJob Function(
    String, {
    required String tableMode,
    required bool english,
  })?
  start;

  String tableMode = 'latex';
  TextPreparationJob? _job;
  bool _stopping = false;
  ({String original, String formatted, String mode, String fingerprint})? _last;

  bool get running => _job != null;
  bool get stopping => _stopping;

  void forgetFormatting() => _last = null;

  String? undoText(String text) =>
      text == _last?.formatted ? _last?.original : null;
  String? redoText(String text) =>
      text == _last?.original ? _last?.formatted : null;

  Future<void> run(
    String mode, {
    required bool english,
    List<TexPackage> packages = const [],
  }) async {
    if (running) return;
    tableMode = mode;
    final input = readText();
    final previous = _last;
    final alreadyFormatted = previous != null && input == previous.formatted;
    final packagesJson = packages.map((p) => p.toJson()).toList();
    final fingerprint = jsonEncode(packagesJson);
    if (alreadyFormatted &&
        mode == previous.mode &&
        fingerprint == previous.fingerprint) {
      return;
    }
    final original = alreadyFormatted ? previous.original : input;
    final job =
        start?.call(original, tableMode: mode, english: english) ??
        startTextPreparation(
          original,
          tableMode: mode,
          english: english,
          packages: packagesJson,
        );
    _job = job;
    _stopping = false;
    notifyListeners();
    try {
      final formatted = await job.result;
      unawaited(tracePreparation(original, prepared: formatted));
      if (_job != job || _stopping || readText() != input) {
        return;
      }
      if (formatted == original) {
        _last = null;
      } else {
        _last = (
          original: original,
          formatted: formatted,
          mode: mode,
          fingerprint: fingerprint,
        );
      }
      if (formatted != input) applyText(formatted);
    } on TextPreparationCancelled {
      // Cancellation preserves the previous formatting step and editor text.
    } catch (error) {
      unawaited(tracePreparation(original, error: error));
      if (_job == job) onFailure();
    } finally {
      if (_job == job) {
        _job = null;
        _stopping = false;
        notifyListeners();
      }
    }
  }

  Future<void> stop() async {
    final job = _job;
    if (job == null || _stopping) return;
    _stopping = true;
    notifyListeners();
    await job.cancel();
  }

  @override
  void dispose() {
    final job = _job;
    _job = null;
    if (job != null) unawaited(job.cancel());
    super.dispose();
  }
}
