import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/hand_samples.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/settings/hand_sample_controls.dart';
import 'package:handwriting_app/widgets/settings/settings_fields.dart';

void main() {
  test('validate the wire format and restore the full draft', () {
    final form = [
      [
        [50, 270],
        [200, 265],
      ],
    ];
    var pack = HandSamples.add(null, '一', form)!;
    expect(HandSamples.add(null, 'A', form), isNull);
    expect(
      HandSamples.add(null, '一', [
        [
          [0, 0],
          [1001, 0],
        ],
      ]),
      isNull,
    );
    expect(HandSamples.parse('{"version":1}'), isNull);
    for (var i = 1; i < 8; i++) {
      pack = HandSamples.add(pack, '一', form)!;
    }
    expect(pack.forms, 8);
    expect(HandSamples.add(pack, '一', form), isNull);
    final s = Settings()..handSamples = pack;
    final old = Settings()..restore(s.toJson());
    expect(
      old.form('一', preview: true, pdf: false)['hand_samples'],
      pack.encoded,
    );
    old.restore({});
    expect(old.toJson(), isNot(contains('hand_samples')));
  });
  test('old drafts keep their pen until a new pack is attached', () {
    final pack = HandSamples.add(null, '一', [
      [
        [0, 500],
        [900, 500],
      ],
    ])!;
    final settings = Settings()..restore({'hand_samples': pack.encoded});
    expect(settings.toJson(), isNot(contains('sample_blending')));
    expect(
      settings.form('一', preview: true, pdf: false),
      isNot(contains('sample_blending')),
    );
    settings
      ..handSamples = pack
      ..mathPenDynamics = true
      ..writingRhythm = 62
      ..opticalSpacing = 72;
    final restored = Settings()..restore(settings.toJson());
    for (final (preview, pdf) in [
      (true, false),
      (false, false),
      (false, true),
    ]) {
      final wire = restored.form('一', preview: preview, pdf: pdf);
      expect(wire['hand_samples'], pack.encoded);
      expect(wire['sample_blending'], 'true');
      expect(wire['writing_rhythm'], '62');
      expect(wire['optical_spacing'], '72');
      expect(wire['math_pen_dynamics'], 'true');
    }
    restored.handSamples = null;
    expect(restored.toJson(), isNot(contains('sample_blending')));
  });
  testWidgets('capture separate strokes, undo and save', (tester) async {
    final gallery = Platform.environment['PANACHE_SAMPLE_GALLERY'];
    tester.view.physicalSize = const Size(390, 720);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    if (gallery != null) {
      await tester.runAsync(() async {
        await (FontLoader(
          'Playfair Display',
        )..addFont(rootBundle.load('assets/fonts/PlayfairDisplay.ttf'))).load();
        await (FontLoader(
          'MaterialIcons',
        )..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'))).load();
        await (FontLoader('packages/handwriting_assets/LXGW WenKai')..addFont(
              rootBundle.load(
                'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
              ),
            ))
            .load();
      });
    }
    final boundary = GlobalKey();
    final s = Settings();
    var edits = 0;
    await tester.pumpWidget(
      RepaintBoundary(
        key: boundary,
        child: MaterialApp(
          locale: const Locale('zh'),
          debugShowCheckedModeBanner: false,
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          theme: handwritingTheme(Brightness.light),
          home: Scaffold(
            body: Padding(
              padding: const EdgeInsets.all(20),
              child: HandSampleControls(
                fields: SettingsFields(s, 0, false, () => edits++),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('写一个字'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), '人');
    await tester.pumpAndSettle();
    final pad = tester.getRect(find.byKey(const ValueKey('hand-pad')));
    Future<void> stroke(List<Offset> points) async {
      Offset at(Offset p) => pad.topLeft + p * pad.width;
      final gesture = await tester.startGesture(at(points.first));
      for (final p in points.skip(1)) {
        await gesture.moveTo(at(p));
      }
      await gesture.up();
      await tester.pumpAndSettle();
    }

    await stroke([const Offset(.3, .3), const Offset(.7, .7)]);
    await tester.tap(find.byIcon(Icons.undo));
    await tester.pumpAndSettle();
    await stroke([
      const Offset(.54, .15),
      const Offset(.49, .37),
      const Offset(.42, .55),
      const Offset(.33, .68),
      const Offset(.15, .82),
    ]);
    await stroke([
      const Offset(.49, .37),
      const Offset(.6, .59),
      const Offset(.7, .72),
      const Offset(.85, .8),
    ]);
    if (gallery != null) {
      await tester.runAsync(() async {
        final image =
            await (boundary.currentContext!.findRenderObject()
                    as RenderRepaintBoundary)
                .toImage(pixelRatio: 2);
        final data = await image.toByteData(format: ui.ImageByteFormat.png);
        File('$gallery/ui.png').writeAsBytesSync(data!.buffer.asUint8List());
        image.dispose();
      });
    }
    await tester.tap(find.text('保存'));
    await tester.pumpAndSettle();
    expect(edits, 1);
    expect(s.handSamples!.forms, 1);
    expect(s.handSamples!.encoded, contains('人'));
  });
}
