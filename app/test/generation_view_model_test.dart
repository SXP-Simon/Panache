import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/services/engine_gateway.dart';
import 'package:handwriting_app/screens/live_preview_scheduler.dart';
import 'package:handwriting_app/view_models/generation_view_model.dart';
import 'package:handwriting_app/models/engine_failure.dart';

class ControlledEngine implements EngineGateway {
  final submitted = Completer<String>();
  final exited = Completer<void>();
  final cancelled = <String>[];
  bool failIdentity = false;
  String? reservedId;
  int previewReads = 0;
  @override
  bool get supportsCancel => true;
  @override
  String? createTaskId() {
    if (failIdentity) throw StateError('identity unavailable');
    return reservedId;
  }

  @override
  Future<String> submit(GenerationRequest request, {String? taskId}) =>
      submitted.future;
  @override
  Future<void> cancel(String id) {
    cancelled.add(id);
    return exited.future;
  }

  @override
  Future<EngineTask> status(String id) async =>
      const EngineTask(phase: TaskPhase.completed, progress: 100);
  @override
  Future<List<Uint8List>> preview(String id) async {
    previewReads++;
    return [
      Uint8List.fromList([1]),
    ];
  }

  @override
  Future<Uint8List> export(String id) async => Uint8List.fromList([2]);
}

void main() {
  test(
    'obsolete automatic failure does not replace current draft status',
    () async {
      final model = GenerationViewModel();
      addTearDown(model.dispose);
      final engine = ControlledEngine();
      var revision = 1;
      final pending = model.generate(
        GenerationRequest({}, {}),
        engine,
        revision: revision,
        preview: true,
        pdf: false,
        livePreview: true,
        acceptPreview: () => revision == 1,
      );
      revision++;
      engine.submitted.completeError(
        const EngineFailure('obsolete', code: 'old'),
      );
      expect(await pending, isFalse);
      expect(model.error, isEmpty);
      expect(model.errorCode, isNull);
      expect(model.available, isTrue);
    },
  );

  test(
    'rejected queue submission with a reserved ID has no worker to stop',
    () async {
      final model = GenerationViewModel();
      addTearDown(model.dispose);
      final engine = ControlledEngine()..reservedId = 'reserved';
      final pending = model.generate(
        GenerationRequest({}, {}),
        engine,
        revision: 1,
        preview: true,
        pdf: false,
        livePreview: true,
      );
      engine.submitted.completeError(
        const EngineFailure('busy', code: 'queue_full', retryAfterSeconds: 30),
      );
      await Future<void>.delayed(Duration.zero);
      expect(engine.cancelled, isEmpty);
      expect(await pending, isFalse);
      expect(model.busy, isFalse);
      expect(model.error, 'busy');
    },
  );

  test('obsolete failure stays hidden after cancellation cleanup', () async {
    final model = GenerationViewModel();
    addTearDown(model.dispose);
    final engine = ControlledEngine()..reservedId = 'reserved';
    var revision = 1;
    final pending = model.generate(
      GenerationRequest({}, {}),
      engine,
      revision: revision,
      preview: true,
      pdf: false,
      livePreview: true,
      acceptPreview: () => revision == 1,
    );
    engine.submitted.completeError(const EngineFailure('uncertain upload'));
    await Future<void>.delayed(Duration.zero);
    expect(engine.cancelled, ['reserved']);
    expect(model.busy, isTrue);
    revision++;
    engine.exited.complete();
    expect(await pending, isFalse);
    expect(model.error, isEmpty);
    expect(model.available, isTrue);
  });

  testWidgets('rate limit expiry notifies availability without another edit', (
    tester,
  ) async {
    final model = GenerationViewModel();
    addTearDown(model.dispose);
    final engine = ControlledEngine();
    final availability = <bool>[];
    model.addListener(() => availability.add(model.available));
    final pending = model.generate(
      GenerationRequest({}, {}),
      engine,
      revision: 1,
      preview: true,
      pdf: false,
      livePreview: true,
    );
    engine.submitted.completeError(
      const EngineFailure('busy', retryAfterSeconds: 2),
    );
    expect(await pending, isFalse);
    expect(availability, [false, false]);
    await tester.pump(const Duration(milliseconds: 1999));
    expect(availability, [false, false]);
    await tester.pump(const Duration(milliseconds: 1));
    expect(availability, [false, false, true]);
  });

  testWidgets('automatic retry waits for cooldown; ordinary error stops', (
    tester,
  ) async {
    final model = GenerationViewModel();
    addTearDown(model.dispose);
    final engines = <ControlledEngine>[];
    final scheduler = LivePreviewScheduler(
      canSubmit: () => model.available,
      readDraft: () =>
          (revision: 1, previewRevision: model.previewRevision, full: false),
      submit: (allowRetry) {
        final engine = ControlledEngine();
        engines.add(engine);
        unawaited(
          model.generate(
            GenerationRequest({}, {}),
            engine,
            revision: 1,
            preview: true,
            pdf: false,
            livePreview: true,
            onRateLimited: allowRetry,
          ),
        );
      },
    );
    addTearDown(scheduler.dispose);
    model.addListener(scheduler.refresh);
    scheduler.setEnabled(true);
    await tester.pump(const Duration(milliseconds: 350));
    expect(engines, hasLength(1));
    engines.single.submitted.completeError(
      const EngineFailure('busy', retryAfterSeconds: 2),
    );
    await tester.pump();
    await tester.pump(const Duration(seconds: 2));
    await tester.pump(const Duration(milliseconds: 349));
    expect(engines, hasLength(1));
    await tester.pump(const Duration(milliseconds: 1));
    expect(engines, hasLength(2));
    engines.last.submitted.completeError(const EngineFailure('bad draft'));
    await tester.pump();
    await tester.pump(const Duration(seconds: 10));
    expect(engines, hasLength(2));
    expect(model.error, 'bad draft');
  });

  test(
    'queue failures preserve code and retry delay without parsing text',
    () async {
      final model = GenerationViewModel();
      final engine = ControlledEngine();
      final pending = model.generate(
        GenerationRequest({'text': 'draft'}, {}),
        engine,
        revision: 1,
        preview: true,
        pdf: false,
      );
      engine.submitted.completeError(
        const EngineFailure('busy', code: 'queue_full', retryAfterSeconds: 30),
      );
      expect(await pending, isFalse);
      expect(model.error, 'busy');
      expect(model.errorCode, 'queue_full');
      expect(model.queueWaitSeconds, 30);
      expect(model.busy, isFalse);
      expect(model.available, isFalse);
      model.dispose();
    },
  );

  test(
    'shutdown waits for late submission and confirmed exit before closing',
    () async {
      final model = GenerationViewModel();
      final engine = ControlledEngine();
      final pending = model.generate(
        GenerationRequest({'text': 'draft'}, {}),
        engine,
        revision: 7,
        preview: true,
        pdf: false,
      );
      var closed = false;
      model.shutdown(() => closed = true);
      expect(closed, isFalse);
      engine.submitted.complete('late');
      expect(await pending, isFalse);
      await Future<void>.delayed(Duration.zero);
      expect(engine.cancelled, ['late']);
      expect(closed, isFalse);
      engine.exited.complete();
      await Future<void>.delayed(Duration.zero);
      expect(closed, isTrue);
      expect(model.pages, isEmpty);
    },
  );

  test('cancellation from the completed status notification prevents the result read', () async {
    final model = GenerationViewModel();
    final engine = ControlledEngine();
    final previous = Uint8List.fromList([9]);
    model.pages = [previous];
    final completed = Completer<void>();
    late Future<void> stopping;
    model.addListener(() {
      if (model.phase == 'completed' && !completed.isCompleted) {
        stopping = model.cancel();
        completed.complete();
      }
    });
    final pending = model.generate(
      GenerationRequest({}, {}),
      engine,
      revision: 2,
      preview: true,
      pdf: false,
    );
    engine.submitted.complete('task');
    await completed.future;
    expect(await pending, isFalse);
    expect(model.busy, isTrue);
    expect(engine.previewReads, 0);
    expect(model.pages.single, same(previous));
    engine.exited.complete();
    await stopping;
    expect(model.available, isTrue);
    model.dispose();
  });

  test('identity failure releases the task slot for retry', () async {
    final model = GenerationViewModel();
    final engine = ControlledEngine()..failIdentity = true;
    final request = GenerationRequest({'text': 'draft'}, {});
    expect(
      await model.generate(
        request,
        engine,
        revision: 1,
        preview: true,
        pdf: false,
      ),
      isFalse,
    );
    expect(model.available, isTrue);
    engine.failIdentity = false;
    engine.submitted.complete('retry');
    expect(
      await model.generate(
        request,
        engine,
        revision: 2,
        preview: true,
        pdf: false,
      ),
      isTrue,
    );
    expect(model.previewRevision, 2);
    expect(model.previewTaskId, 'retry');
    model.dispose();
  });
}
