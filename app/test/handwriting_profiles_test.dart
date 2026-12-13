import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/hand_samples.dart';
import 'package:handwriting_app/models/handwriting_profile.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/screens/handwriting/profiles_page.dart';
import 'package:handwriting_app/services/workspace.dart';

import 'workspace_test.dart' show ControlledApi, MemoryStorage;

void main() {
  test('page style survives exchange, omission inherits the draft', () {
    final original = Settings()
      ..writingRhythm = 54
      ..opticalSpacing = 48
      ..mathPenDynamics = true;
    final item = HandwritingProfile.fromSettings('月光', original);
    final output = Settings();
    HandwritingProfile.parse(jsonEncode(item)).apply(output);
    HandwritingProfile.create('换色', {'ink': '#233957'}).apply(output);
    expect(output.writingRhythm, 54);
    expect(output.opticalSpacing, 48);
    expect(output.mathPenDynamics, isTrue);
    for (final bad in [
      {'optical_spacing': -1},
      {'writing_rhythm': 10.5},
      {'math_pen_dynamics': 1},
    ]) {
      expect(() => HandwritingProfile.create('x', bad), throwsFormatException);
    }
  });

  late Workspace w;
  late MemoryStorage store;
  setUp(() async {
    store = MemoryStorage();
    w = Workspace(api: ControlledApi(), storage: store);
    await w.initialize();
  });
  tearDown(() => w.dispose());

  test(
    'profile JSON is an allowlist and applies only handwriting fields',
    () async {
      w.text = '稿件';
      w.settings.handSamples = HandSamples.add(null, '一', [
        [
          [10, 40],
          [970, 40],
        ],
      ]);
      final p = HandwritingProfile.fromSettings('日常', w.settings);
      final obj = jsonDecode(jsonEncode(p));
      expect(obj.keys, unorderedEquals(['version', 'name', 'changes']));
      expect(obj['changes']['hand_samples']['version'], 1);
      expect(obj['changes'].containsKey('width'), isFalse);
      final imported = HandwritingProfile.parse(jsonEncode(p));
      w.settings.values['width'] = '1024';
      final style = HandwritingProfile.create('试写', {
        'ink': '#4020ef',
        'word_spacing': 2.7,
        'perturb_y_sigma': 1.5,
        'font_size_sigma': 0.6,
      });
      expect(w.applyProfile(style), isTrue);
      expect(w.settings.handSamples, isNull);
      expect(w.settings.fill, '(64, 32, 239, 255)');
      expect(w.settings.values['word_spacing'], '2.7');
      final restored = Settings()..restore(w.settings.toJson());
      expect(restored.valid, isTrue);
      expect(restored.values['font_size_sigma'], '0.6');
      expect(restored.values['perturb_y_sigma'], '1.5');
      expect(restored.values['word_spacing'], '2.7');
      expect(style.changes['word_spacing'], 2.7);
      expect(w.applyProfile(imported), isTrue);
      expect(w.settings.handSamples?.forms, 1);
      expect(w.settings.values['width'], '1024');
      expect(w.text, '稿件');
      expect(
        w.applyProfile(
          HandwritingProfile.create('缺失', {'font': 'missing.ttf'}),
        ),
        isFalse,
      );
      expect(w.settings.handSamples?.forms, 1);
    },
  );

  test('unsafe fields, invalid ranges and malformed packs are rejected', () {
    for (final changes in <Map<String, dynamic>>[
      {},
      {'text': '!'},
      {'font': '../test.ttf'},
      {'ink': 'black'},
      {'hand_samples': {}},
      {'line_spacing': 0},
      {'font_size': 2049},
      {'ink_opacity': 0.5},
      {'ink_softness': 1.235},
      {'word_spacing': -1},
      {'perturb_theta_sigma': double.nan},
    ]) {
      expect(
        () => HandwritingProfile.create('bad', changes),
        throwsFormatException,
      );
    }
  });

  test(
    'storage restores changes and rejects duplicates, failed and stale writes',
    () async {
      final a = HandwritingProfile.fromSettings('日常', w.settings),
          b = HandwritingProfile.fromSettings('练字', w.settings);
      expect(await w.changeProfile(next: a), isTrue);
      expect(await w.changeProfile(next: a), isFalse);
      store.fail = true;
      expect(await w.changeProfile(previous: a, next: b), isFalse);
      expect(w.profiles.single, a);
      store.fail = false;
      expect(await w.changeProfile(previous: a, next: b), isTrue);
      expect(await w.changeProfile(previous: a), isFalse);
      final restored = Workspace(api: ControlledApi(), storage: store);
      await restored.initialize();
      expect(restored.profiles.single.name, '练字');
      expect(
        await restored.changeProfile(previous: restored.profiles.single),
        isTrue,
      );
      expect(restored.profiles, isEmpty);
      restored.dispose();
    },
  );

  testWidgets('create, name, compare and edit profiles on a phone', (
    tester,
  ) async {
    final w = Workspace(api: ControlledApi(), storage: MemoryStorage());
    await w.initialize();
    addTearDown(w.dispose);
    tester.view.physicalSize = const Size(390, 860);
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
    Future<void> tap(String s) async {
      final f = find.text(s).first;
      await tester.ensureVisible(f);
      await tester.tap(f);
      await tester.pumpAndSettle();
    }

    for (final name in ['日常', '练字']) {
      await tap('从当前设置创建');
      await tester.enterText(find.byType(TextFormField).first, name);
      await tap('保存');
      expect(find.text(name), findsOneWidget);
    }
    await tap('对比');
    await tester.tap(find.byType(SimpleDialogOption));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsOneWidget);
    await tester.tap(find.widgetWithText(TextButton, '关闭'));
    await tester.pumpAndSettle();
    await tap('编辑');
    await tester.enterText(find.byType(TextFormField).first, '课堂');
    await tap('保存');
    expect(w.profiles.first.name, '课堂');
    await tester.pumpWidget(const SizedBox.shrink());
  });
}
