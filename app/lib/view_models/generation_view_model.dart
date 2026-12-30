import 'dart:async';

import 'package:flutter/foundation.dart';

import '../models/engine_failure.dart';
import '../models/ink_page.dart';
import '../services/engine_contract.dart';

class _GenerationOperation {
  _GenerationOperation(
    this.engine, {
    required this.sampling,
    required this.livePreview,
    this.plotting = false,
  });
  final bool sampling, livePreview, plotting;
  final EngineGateway engine;
  final _submitted = Completer<String?>();
  bool cancelled = false;
  Future<void>? stopping;

  // Both user cancellation and shutdown must wait for the original engine's
  // identity. A locally reserved ID is usable before submission completes.
  void resolveId(String? id) {
    if (!_submitted.isCompleted) _submitted.complete(id);
  }

  Future<String?> get id => _submitted.future;
}

/// Task state owns engine operations; it has no navigation or editor controllers.
class GenerationViewModel extends ChangeNotifier {
  bool disposed = false, busy = false;
  String phase = '', stage = '', error = '', taskId = '';
  int pagesCompleted = 0;
  String? errorCode;
  int? queueWaitSeconds;
  int progress = 0, page = 0;
  DateTime? retryAt;
  Timer? _retryTimer;
  List<Uint8List> pages = [];
  List<InkPage?> inkPages = [];
  Uint8List? exportBytes;
  String exportExtension = '';
  int? previewRevision;
  String? previewTaskId;
  int _generation = 0;
  _GenerationOperation? _operation;
  bool get livePreviewRunning => _operation?.livePreview == true;
  bool get sampling => _operation?.sampling == true;
  bool get plotting => _operation?.plotting == true;
  bool get stopping => _operation?.stopping != null;
  bool get available =>
      !disposed &&
      !busy &&
      (retryAt == null || !DateTime.now().isBefore(retryAt!));

  Future<bool> generate(
    GenerationRequest request,
    EngineGateway engine, {
    required int revision,
    required bool preview,
    required bool pdf,
    bool livePreview = false,
    Future<void> Function()? onSubmitted,
    VoidCallback? onRateLimited,
    bool Function()? acceptPreview,
    ValueChanged<Uint8List>? deliverExport,
    int? samplePage,
  }) async {
    if (!available) return false;
    final generation = ++_generation;
    final operation = _GenerationOperation(
      engine,
      sampling: samplePage != null,
      livePreview: preview && livePreview,
      plotting: deliverExport != null,
    );
    _operation = operation;
    bool current() =>
        !disposed && generation == _generation && !operation.cancelled;
    bool acceptsFailure() =>
        !operation.livePreview || acceptPreview?.call() != false;
    var succeeded = false;
    var submissionAccepted = false;
    var queueRejected = false;
    _begin();
    try {
      final requestedId = engine.createTaskId();
      if (requestedId != null) {
        taskId = requestedId;
        operation.resolveId(requestedId);
      }
      final submittedId = await engine.submit(request, taskId: requestedId);
      submissionAccepted = true;
      operation.resolveId(submittedId);
      if (!current()) return false;
      taskId = submittedId;
      await onSubmitted?.call();
      if (!current()) return false;
      final deadline = DateTime.now().add(const Duration(minutes: 29));
      while (current()) {
        final task = await engine.status(submittedId);
        if (!current()) return false;
        if (_publishStatus(task, deadline)) break;
        await Future<void>.delayed(
          samplePage == null
              ? const Duration(seconds: 2)
              : const Duration(milliseconds: 100),
        );
      }
      if (!current()) return false;
      if (preview) {
        if (acceptPreview?.call() == false) return false;
        final rendered = await engine.preview(submittedId);
        if (!current() || acceptPreview?.call() == false) return false;
        if (samplePage == null) {
          _publishPreview(
            rendered,
            submittedId,
            revision,
            keepPage: acceptPreview != null,
          );
        } else if (rendered.length == 1 && page == samplePage) {
          _publishSample(rendered.single);
        }
      } else {
        final bytes = await engine.export(submittedId);
        if (!current()) return false;
        if (deliverExport == null) {
          exportBytes = bytes;
          exportExtension = pdf ? 'pdf' : 'zip';
        } else {
          // A dialog can own the download without replacing the main export.
          deliverExport(bytes);
        }
      }
      progress = 100;
      succeeded = true;
    } on EngineFailure catch (e) {
      if (!current()) return false;
      // Queue rejection precedes worker creation, even with a reserved ID.
      queueRejected = !submissionAccepted && e.code == 'queue_full';
      if (e.retryAfterSeconds case final seconds?) {
        _startRetryWindow(seconds);
        onRateLimited?.call();
      }
      if (acceptsFailure()) _publishFailure(e);
    } catch (e) {
      if (!current()) return false;
      if (acceptsFailure()) error = '$e';
    } finally {
      operation.resolveId(null);
      if (!succeeded && !queueRejected && current() && _needsStop(engine)) {
        final failure = error;
        await cancel();
        if (!disposed && generation + 1 == _generation && acceptsFailure()) {
          error = failure;
          emit();
        }
      }
      if (current()) {
        busy = false;
        _operation = null;
        emit();
      }
    }
    return current() && succeeded;
  }

  void _begin() {
    busy = true;
    taskId = '';
    error = '';
    errorCode = null;
    queueWaitSeconds = null;
    progress = 0;
    phase = 'pending';
    stage = 'preparing';
    pagesCompleted = 0;
    emit();
  }

  bool _publishStatus(EngineTask task, DateTime deadline) {
    phase = task.phase.name;
    progress = task.progress;
    stage = task.stage ?? '';
    pagesCompleted = task.pagesCompleted;
    emit();
    if (task.phase == TaskPhase.failed || task.phase == TaskPhase.cancelled) {
      throw EngineFailure(
        task.errorMessage ?? 'Task failed',
        code: task.errorCode,
      );
    }
    if (task.phase == TaskPhase.completed) return true;
    if (DateTime.now().isAfter(deadline)) {
      throw TimeoutException('Task timed out');
    }
    return false;
  }

  void _publishSample(Uint8List packet) {
    // Only a settled preview can replace the page count and draft revision.
    final ink = InkPage.fromPacket(packet);
    if (pages.isEmpty && page == 0) {
      pages = [ink?.paper ?? packet];
      inkPages = [ink];
    } else if (page < pages.length) {
      pages = [...pages]..[page] = ink?.paper ?? packet;
      inkPages = [
        for (var i = 0; i < pages.length; i++)
          i == page ? ink : inkPages.elementAtOrNull(i),
      ];
    }
  }

  void _publishPreview(
    List<Uint8List> rendered,
    String id,
    int revision, {
    required bool keepPage,
  }) {
    inkPages = rendered.map(InkPage.fromPacket).toList(growable: false);
    pages = [
      for (var i = 0; i < rendered.length; i++)
        inkPages[i]?.paper ?? rendered[i],
    ];
    previewRevision = revision;
    previewTaskId = id;
    page = !keepPage || pages.isEmpty ? 0 : page.clamp(0, pages.length - 1);
  }

  void _publishFailure(EngineFailure e) {
    error = e.message;
    errorCode = e.code;
    queueWaitSeconds = e.retryAfterSeconds;
  }

  void _startRetryWindow(int seconds) {
    final delay = Duration(seconds: seconds);
    final deadline = DateTime.now().add(delay);
    retryAt = deadline;
    _retryTimer?.cancel();
    _retryTimer = Timer(delay, () {
      if (retryAt != deadline) return;
      retryAt = null;
      emit();
    });
  }

  bool _needsStop(EngineGateway engine) =>
      taskId.isNotEmpty &&
      engine.supportsCancel &&
      TaskPhase.fromWire(phase)?.terminal != true;

  Future<void> cancel() {
    final operation = _operation;
    if (!busy ||
        disposed ||
        operation == null ||
        !operation.engine.supportsCancel) {
      return Future.value();
    }
    if (operation.stopping != null) return operation.stopping!;
    operation.cancelled = true;
    phase = 'cancelling';
    error = '';
    final stopped = () async {
      try {
        final id = await operation.id;
        if (id != null) await operation.engine.cancel(id);
        if (disposed || !identical(operation, _operation)) return;
        ++_generation;
        busy = false;
        phase = 'cancelled';
        _operation = null;
      } catch (e) {
        if (disposed || !identical(operation, _operation)) return;
        // Keep the slot locked until termination is confirmed; retry is safe.
        error = '$e';
      } finally {
        operation.stopping = null;
        emit();
      }
    }();
    operation.stopping = stopped;
    emit();
    return stopped;
  }

  void emit() {
    if (!disposed) notifyListeners();
  }

  /// The transport stays alive until a submitted worker has confirmed exit.
  void shutdown(VoidCallback closeTransport) {
    final operation = _operation;
    dispose();
    if (operation != null && operation.engine.supportsCancel) {
      operation.cancelled = true;
      unawaited(() async {
        try {
          final id = await operation.id;
          if (id != null) await operation.engine.cancel(id);
        } catch (_) {
          // Shutdown cannot publish a new UI error.
        } finally {
          closeTransport();
        }
      }());
    } else {
      closeTransport();
    }
  }

  @override
  void dispose() {
    ++_generation;
    disposed = true;
    _retryTimer?.cancel();
    pages = [];
    exportBytes = null;
    super.dispose();
  }
}
