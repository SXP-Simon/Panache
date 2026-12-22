import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/workbench_settings.dart';

// 1x1 valid transparent PNG bytes for Image.memory in widget tests.
final _pngBytes = Uint8List.fromList(const [
  0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D,
  0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
  0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
  0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
  0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
  0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
]);

Upload _sheet(String name) => Upload(name, _pngBytes);

void main() {
  test('Workspace preserves rotation sheets when replacing primary and caps at 4', () {
    final w = Workspace(api: HandwritingApi('http://127.0.0.1:5006'));
    addTearDown(w.dispose);

    w.background = _sheet('p1.png');
    final added = w.addBackgrounds([
      _sheet('p2.png'),
      _sheet('p3.png'),
      _sheet('p4.png'),
      _sheet('p5_ignored.png'),
    ]);
    expect(added, 3);
    expect(w.backgrounds.map((e) => e.name).toList(), [
      'p1.png',
      'p2.png',
      'p3.png',
      'p4.png',
    ]);

    // Replacing primary background (e.g. re-upload or auto-straighten) keeps sheets 2..4.
    w.backgroundRuled = true;
    w.background = _sheet('p1_straightened.png');
    expect(w.backgroundRuled, isFalse);
    expect(w.backgrounds.map((e) => e.name).toList(), [
      'p1_straightened.png',
      'p2.png',
      'p3.png',
      'p4.png',
    ]);

    // Removing sheet 0 promotes sheet 1 to primary and resets backgroundRuled.
    w.backgroundRuled = true;
    w.removeBackgroundAt(0);
    expect(w.backgroundRuled, isFalse);
    expect(w.background?.name, 'p2.png');
    expect(w.backgrounds.length, 3);

    // Setting background = null clears all rotation sheets.
    w.background = null;
    expect(w.background, isNull);
    expect(w.backgrounds, isEmpty);
  });

  testWidgets('multi-paper thumbnail strip renders cleanly on narrow 320px @ 2.0x text scale', (t) async {
    final sheets = [_sheet('a.png'), _sheet('b.png'), _sheet('c.png')];
    int? removedIndex;
    t.view.devicePixelRatio = 1.0;
    t.view.physicalSize = const Size(320, 800);
    addTearDown(t.view.resetDevicePixelRatio);
    addTearDown(t.view.resetPhysicalSize);

    await t.pumpWidget(
      MaterialApp(
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        theme: handwritingTheme(Brightness.light),
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context).copyWith(
            textScaler: const TextScaler.linear(2.0),
          ),
          child: child!,
        ),
        home: Scaffold(
          body: WorkbenchSettings(
            settings: Settings.notebook(),
            fonts: const ['霞鹜文楷.ttf'],
            fontFile: null,
            background: sheets.first,
            backgrounds: sheets,
            settingsRevision: 1,
            locked: false,
            activeSection: SettingsSection.paper,
            onEdited: () {},
            onSelectFont: (_) {},
            onColorSelected: (_) {},
            onUploadFont: () {},
            onRemoveFont: () {},
            onDefaultPreset: () {},
            onSmallPreset: () {},
            onSavePreset: () {},
            onLoadPreset: () {},
            onExportPreset: () {},
            onImportPreset: () {},
            onUploadBackground: () {},
            onAddBackground: () {},
            onRemoveBackgroundAt: (i) => removedIndex = i,
            onDetectBackground: () {},
            onRemoveBackground: () {},
          ),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(t.takeException(), isNull);
    final remove0 = find.byKey(const ValueKey('remove-paper-sheet-0'));
    await t.ensureVisible(remove0);
    await t.tap(remove0);
    await t.pumpAndSettle();
    expect(removedIndex, 0);
  });
}
