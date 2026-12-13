import 'dart:convert';
import 'dart:ui' show PointerDeviceKind;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/guided_session.dart';
import 'package:handwriting_app/models/hand_samples.dart';
import 'package:handwriting_app/models/handwriting_profile.dart';
import 'package:handwriting_app/screens/handwriting/guided_page.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/screens/handwriting/profiles_page.dart';
import 'package:handwriting_app/widgets/handwriting_pad.dart';

import 'workspace_test.dart' show ControlledApi, MemoryStorage;

GuidedSession capture(int start) => GuidedSession(
  List.generate(
    24,
    (i) => [
      WrittenStroke([
        [start, 100, i * 200, 300],
        [800, 100, i * 200 + 60, 720],
      ], i * 200 + 100),
    ],
  ),
);

void main() {
  testWidgets(
    'finish all 24 samples offline, review and save without discarding existing letters',
    (tester) async {
      final w = Workspace(api: ControlledApi(), storage: MemoryStorage());
      await w.initialize();
      w.connected = false;
      w.settings.handSamples = HandSamples.add(null, '人', [
        [
          [10, 10],
          [790, 810],
        ],
      ]);
      addTearDown(w.dispose);
      tester.view.physicalSize = const Size(430, 960);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        MaterialApp(
          locale: const Locale('zh'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: ProfilesPage(workspace: w),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('屏幕手写'));
      await tester.pumpAndSettle();
      for (var i = 0; i < 24; i++) {
        final center = tester.getCenter(find.byKey(const ValueKey('hand-pad')));
        final pen = await tester.startGesture(center - const Offset(80, 10));
        await pen.moveTo(center + const Offset(80, 10));
        await pen.up();
        await tester.pump();
        await tester.tap(find.text(i == 23 ? '查看样本' : '下一字'));
        await tester.pumpAndSettle();
      }
      final save = find.text('仅保存字形和当前设置');
      // Picture.toImage and PNG encoding run on the raster thread.
      for (var i = 0; i < 80 && save.evaluate().isEmpty; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 30)),
        );
        await tester.pumpAndSettle();
      }
      await tester.tap(save);
      await tester.pumpAndSettle();
      await tester.tap(find.text('保存'));
      await tester.pumpAndSettle();
      expect(w.profiles.single.samples!.forms, 25);
      expect(w.profiles.single.session!.hasPressure, isFalse);
      expect(w.settings.handSamples!.forms, 1);
    },
  );
  test('stylus timing and pressure survive a pen hold, secondary touches are ignored', () {
    final pad = HandwritingInput();
    pad.record(
      const PointerDownEvent(
        pointer: 1,
        kind: PointerDeviceKind.stylus,
        position: Offset(10, 10),
        pressure: .3,
        pressureMin: 0,
        pressureMax: 1,
        timeStamp: Duration(milliseconds: 100),
      ),
      100,
    );
    pad.record(
      const PointerDownEvent(pointer: 2, position: Offset(20, 20)),
      100,
    );
    pad.record(
      const PointerMoveEvent(
        pointer: 1,
        kind: PointerDeviceKind.stylus,
        position: Offset(50, 50),
        pressure: .7,
        pressureMin: 0,
        pressureMax: 1,
        timeStamp: Duration(milliseconds: 135),
      ),
      100,
    );
    pad.record(
      const PointerUpEvent(
        pointer: 1,
        kind: PointerDeviceKind.stylus,
        position: Offset(50, 50),
        timeStamp: Duration(milliseconds: 160),
      ),
      100,
    );
    final stroke = pad.strokes.single;
    expect(stroke.end, 60);
    expect(stroke.points, [
      [100, 100, 0, 300],
      [500, 500, 35, 700],
    ]);
    expect(stroke.path, [
      [100, 100],
      [500, 500],
    ]);
    pad.record(const PointerDownEvent(pointer: 3), 100);
    pad.record(const PointerCancelEvent(pointer: 3), 100);
    expect(pad.strokes.length, 1);
  });

  test(
    '24 paths survive re-capture and manual additions, telemetry stays local',
    () async {
      final store = MemoryStorage();
      final w = Workspace(api: ControlledApi(), storage: store);
      await w.initialize();
      final first = capture(50);
      final pack = first.merge(null)!;
      expect(pack.characters, 6);
      expect(pack.forms, 24);
      final extra = HandSamples.add(pack, '明', [
        [
          [100, 200],
          [300, 400],
        ],
      ]);
      final replacement = capture(120);
      final merged = replacement.merge(extra, replacing: first)!;
      expect(merged.forms, 25);
      expect(merged.encoded, contains('[100,200]'));
      expect(merged.encoded, isNot(contains('[50,100]')));
      final p = HandwritingProfile.create('课堂', {
        'hand_samples': jsonDecode(merged.encoded),
      }, session: replacement);
      expect(await w.changeProfile(next: p), isTrue);
      expect(jsonEncode(p), isNot(contains('session')));
      expect(HandwritingProfile.parse(jsonEncode(p)).session, isNull);
      w.applyProfile(p);
      expect(jsonEncode(w.settings.toJson()), isNot(contains('points')));
      expect(
        w.settings.form('明', preview: true, pdf: false)['hand_samples'],
        merged.encoded,
      );
      final restored = Workspace(api: ControlledApi(), storage: store);
      await restored.initialize();
      final saved = restored.profiles.single.session!;
      expect(saved.hasPressure, isTrue);
      expect(saved.writingMilliseconds, 2400);
      expect(saved.forms.last.single.points.last, [800, 100, 4660, 720]);
      w.dispose();
      restored.dispose();
    },
  );

  testWidgets('narrow pad supports undo, rewrite, previous and next', (
    tester,
  ) async {
    final w = Workspace(api: ControlledApi(), storage: MemoryStorage());
    await w.initialize();
    addTearDown(w.dispose);
    tester.view.physicalSize = const Size(320, 680);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: GuidedPage(workspace: w),
      ),
    );
    await tester.pumpAndSettle();
    final pad = find.byKey(const ValueKey('hand-pad'));
    Future<void> stroke() async {
      final center = tester.getCenter(pad);
      final pen = await tester.startGesture(center - const Offset(0, 70));
      await pen.moveTo(center + const Offset(0, 70));
      await pen.up();
      await tester.pumpAndSettle();
    }

    Future<void> tap(String label) async {
      await tester.ensureVisible(find.text(label));
      await tester.tap(find.text(label));
      await tester.pumpAndSettle();
    }

    await stroke();
    expect(tester.getTopLeft(pad).dy, greaterThan(120));
    await tap('撤销');
    await stroke();
    await tap('下一字');
    expect(find.text('2 / 24'), findsOneWidget);
    await tap('上一字');
    expect(
      tester
          .widget<HandwritingPad>(find.byType(HandwritingPad))
          .input
          .strokes
          .length,
      1,
    );
    await tap('重写');
    expect(
      tester.widget<HandwritingPad>(find.byType(HandwritingPad)).input.strokes,
      isEmpty,
    );
  });
}
