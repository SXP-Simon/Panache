import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/screens/dialogs/writerstudio_dialog.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/workspace.dart';

class _DelayedStop extends HandwritingApi {
  _DelayedStop() : super('http://example.invalid') {
    configureCapabilities({
      'capabilities': {'writerstudio': true, 'task_cancellation': true},
    });
  }

  final firstStop = Completer<void>();
  int stops = 0, submissions = 0;

  @override
  Future<String> submit(
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) async => 'job-${++submissions}';

  @override
  Future<Map<String, dynamic>> status(String id) async => {
    'task_status': 'processing',
  };

  @override
  Future<void> cancelTask(String id) async {
    if (++stops == 1) await firstStop.future;
  }
}

void main() {
  for (final retry in [false, true]) {
    testWidgets('stop waits for engine confirmation, retry=$retry', (t) async {
      final api = _DelayedStop();
      final w = Workspace(api: api)
        ..text = 'Sample'
        ..fonts = ['sample.ttf']
        ..settings.font = 'sample.ttf';
      addTearDown(w.dispose);
      await t.pumpWidget(
        MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          locale: retry ? const Locale('zh') : const Locale('en'),
          home: WriterStudioDialog(
            workspace: w,
            save: (_) async => 'Panache.wsproj',
          ),
        ),
      );
      await t.pump();
      final stop = find.byKey(const ValueKey('plot-cancel'));
      final refresh = find.byKey(const ValueKey('plot-refresh'));
      final l = AppLocalizations.of(t.element(stop))!;
      await t.tap(stop);
      // Let the generation status poll end while the cancel RPC is pending.
      await t.pump(const Duration(seconds: 3));
      await t.pump();
      expect(w.busy, isTrue);
      expect(find.text(l.stoppingTask), findsOneWidget);
      expect(find.text(l.plotFailed), findsNothing);
      expect(t.widget<TextButton>(stop).onPressed, isNull);
      expect(t.widget<FilledButton>(refresh).onPressed, isNull);
      if (retry) {
        api.firstStop.completeError(TimeoutException('lost acknowledgement'));
        await t.pumpAndSettle();
        expect(find.text(l.plotStopUnconfirmed), findsOneWidget);
        expect(t.widget<TextButton>(stop).onPressed, isNotNull);
        expect(t.widget<FilledButton>(refresh).onPressed, isNull);
        await t.tap(stop);
      } else {
        api.firstStop.complete();
      }
      await t.pumpAndSettle();
      expect(find.text(l.plotCancelled), findsOneWidget);
      expect(t.widget<FilledButton>(refresh).onPressed, isNotNull);
      expect(api.stops, retry ? 2 : 1);
      expect(api.submissions, 1);
    });
  }
}
