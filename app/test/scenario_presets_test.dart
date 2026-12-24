import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/settings/scenario_preset_cards.dart';
import 'package:handwriting_app/widgets/workbench_settings.dart';

Future<void> _loadAppFonts() async {
  Future<void> loadFont(String family, String path) async {
    final file = File(path);
    if (!file.existsSync()) return;
    final loader = FontLoader(family);
    loader.addFont(Future.value(ByteData.sublistView(file.readAsBytesSync())));
    await loader.load();
  }

  await loadFont(
    'packages/handwriting_assets/LXGW WenKai',
    '../assets/font_assets/霞鹜文楷.ttf',
  );
  await loadFont('Playfair Display', 'assets/fonts/PlayfairDisplay.ttf');
  final icons = FontLoader('MaterialIcons')
    ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
  await icons.load();
}

const _bundledFonts = [
  '霞鹜文楷.ttf',
  '华阳手写体.ttf',
  '李国夫手写体.ttf',
  '青叶手写体.ttf',
  '云烟体.ttf',
];

Widget _buildPresetsHarness({
  required Settings settings,
  required Brightness brightness,
  Locale locale = const Locale('zh'),
  bool hasBackground = false,
  bool initialApplyRecommendedFont = true,
  ValueChanged<ScenarioPreset>? onApply,
  double textScale = 1.0,
  Key? appKey,
  GlobalKey? boundaryKey,
}) {
  var applyRecommendedFont = initialApplyRecommendedFont;
  Widget body = StatefulBuilder(
    builder: (context, setState) {
      final l = AppLocalizations.of(context)!;
      return Scaffold(
        body: Padding(
          padding: const EdgeInsets.all(14),
          child: WorkbenchSettings(
            settings: settings,
            fonts: _bundledFonts,
            fontFile: null,
            background: null,
            settingsRevision: 1,
            locked: false,
            activeSection: SettingsSection.presets,
            applyScenarioRecommendedFont: applyRecommendedFont,
            onApplyScenarioRecommendedFontChanged: (value) =>
                setState(() => applyRecommendedFont = value),
            onEdited: () => setState(() {}),
            onSelectFont: (_) {},
            onColorSelected: (_) {},
            onUploadFont: () {},
            onRemoveFont: () {},
            onDefaultPreset: () {},
            onSmallPreset: () {},
            onApplyScenarioPreset: (preset) {
              if (onApply != null) {
                onApply(preset);
                setState(() {});
                return;
              }
              final prev = settings.scenarioPresetSnapshot();
              settings.applyScenarioPreset(
                preset,
                hasBackground: hasBackground,
                applyRecommendedFont: applyRecommendedFont,
                availableFonts: _bundledFonts,
              );
              setState(() {});
              ScaffoldMessenger.of(context)
                ..hideCurrentSnackBar()
                ..showSnackBar(
                  SnackBar(
                    content: Text(
                      l.scenarioPresetApplied(scenarioPresetTitle(l, preset)),
                    ),
                    action: SnackBarAction(
                      label: l.photoWorkflowAppliedUndo,
                      onPressed: () {
                        settings.restoreScenarioPresetSnapshot(prev);
                        setState(() {});
                      },
                    ),
                  ),
                );
            },
            onSavePreset: () {},
            onLoadPreset: () {},
            onExportPreset: () {},
            onImportPreset: () {},
            onUploadBackground: () {},
            onDetectBackground: () {},
            onRemoveBackground: () {},
          ),
        ),
      );
    },
  );
  if (boundaryKey != null) {
    body = RepaintBoundary(key: boundaryKey, child: body);
  }
  return MaterialApp(
    key: appKey,
    debugShowCheckedModeBanner: false,
    locale: locale,
    localizationsDelegates: AppLocalizations.localizationsDelegates,
    supportedLocales: AppLocalizations.supportedLocales,
    theme: handwritingTheme(brightness),
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        textScaler: TextScaler.linear(textScale),
      ),
      child: child!,
    ),
    home: body,
  );
}

void main() {
  group('Track 8 ScenarioPreset settings model & section ordering', () {
    test('SettingsSection.presets is promoted to first position', () {
      expect(SettingsSection.values.first, SettingsSection.presets);
    });

    test('old drafts keep their ink until a preset is selected', () {
      final s = Settings()..restore({
        'font_option': '李国夫手写体.ttf',
        'latin_font_option': 'kalam',
        'digit_font': 'latin',
      });
      expect((s.latinThickness, s.digitThickness), (0, 0));
      final before = s.scenarioPresetSnapshot();
      s.applyScenarioPreset(ScenarioPreset.stemExercises);
      expect((s.latinThickness, s.digitThickness), (-0.3, -0.2));
      s.restoreScenarioPresetSnapshot(before);
      expect((s.latinThickness, s.digitThickness), (0, 0));
      expect(s.strokeMemory, isEmpty);
    });

    test('presets respect saved offsets and restore prior scale and memory', () {
      final s = Settings.notebook()
        ..font = '李国夫手写体.ttf'
        ..latinFont = 'kalam'
        ..latinScale = 117
        ..latinDigits = true
        ..latinThickness = 0
        ..digitThickness = 0.4;
      final before = s.scenarioPresetSnapshot();
      s.applyScenarioPreset(ScenarioPreset.stemExercises);
      expect((s.latinThickness, s.digitThickness), (0, 0.4));
      s.applyScenarioPreset(ScenarioPreset.englishEssay);
      s.restoreScenarioPresetSnapshot(before);
      expect(s.latinScale, 117);
      expect(s.strokeMemory, before.strokeMemory);
      for (final enabled in [true, false]) {
        s.applyScenarioPreset(
          ScenarioPreset.gridNotes,
          applyRecommendedFont: enabled,
          availableFonts: enabled ? [s.font!] : _bundledFonts,
        );
        expect(s.font, before.font);
        expect(s.latinFont, before.latinFont);
        expect(s.latinDigits, before.latinDigits);
        expect(s.latinScale, 117);
        expect(s.strokeMemory, before.strokeMemory);
      }
    });

    test('all four presets apply recommended handwritten fonts by default, preserve geometry, and undo cleanly', () {
      final settings = Settings.notebook()
        ..font = '霞鹜文楷.ttf'
        ..latinFont = null
        ..latinDigits = false
        ..values['width'] = '2100'
        ..values['height'] = '2970'
        ..values['left_margin'] = '142'
        ..values['right_margin'] = '138'
        ..values['top_margin'] = '186'
        ..values['bottom_margin'] = '164'
        ..values['line_spacing'] = '114'
        ..values['font_size'] = '68'
        ..values['word_spacing'] = '3';

      void expectGeometryUnchanged() {
        expect(settings.values['width'], '2100');
        expect(settings.values['height'], '2970');
        expect(settings.values['left_margin'], '142');
        expect(settings.values['right_margin'], '138');
        expect(settings.values['top_margin'], '186');
        expect(settings.values['bottom_margin'], '164');
        expect(settings.values['line_spacing'], '114');
        expect(settings.values['font_size'], '68');
        expect(settings.values['word_spacing'], '3');
      }

      final initial = settings.scenarioPresetSnapshot();

      settings.applyScenarioPreset(
        ScenarioPreset.photoHomework,
        availableFonts: _bundledFonts,
      );
      expect(settings.font, '华阳手写体.ttf');
      expect(settings.latinFont, isNull);
      expect(settings.latinDigits, isFalse);
      expect(settings.latinScale, 100);
      expect(settings.layoutStyle, 'homework');
      expect(settings.values['ink_opacity'], '82');
      expect(settings.values['latin_flow'], '45');
      expect(settings.matchesScenarioPreset(ScenarioPreset.photoHomework), isTrue);
      expectGeometryUnchanged();

      settings.applyScenarioPreset(
        ScenarioPreset.stemExercises,
        availableFonts: _bundledFonts,
      );
      expect(settings.font, '李国夫手写体.ttf');
      expect(settings.latinFont, 'kalam');
      expect(settings.latinDigits, isTrue);
      expect(settings.latinScale, 92);
      expect((settings.latinThickness, settings.digitThickness), (-0.3, -0.2));
      expect(settings.mathWritingStyle, MathWritingStyle.loose);
      expect(settings.mathPenDynamics, isTrue);
      expect(settings.values['latin_flow'], '35');
      expect(settings.matchesScenarioPreset(ScenarioPreset.stemExercises), isTrue);
      expectGeometryUnchanged();

      settings.applyScenarioPreset(
        ScenarioPreset.englishEssay,
        availableFonts: _bundledFonts,
      );
      expect(settings.font, '青叶手写体.ttf');
      expect(settings.latinFont, 'handlee');
      expect(settings.latinDigits, isTrue);
      expect(settings.latinScale, 94);
      expect((settings.latinThickness, settings.digitThickness), (-0.1, 0));
      expect(settings.englishSpacing, isTrue);
      expect(settings.values['latin_flow'], '60');
      expect(settings.matchesScenarioPreset(ScenarioPreset.englishEssay), isTrue);
      expectGeometryUnchanged();

      settings.paperStyle = PaperStyle.ruled;
      settings.applyScenarioPreset(
        ScenarioPreset.gridNotes,
        hasBackground: true,
        availableFonts: _bundledFonts,
      );
      expect(settings.font, '云烟体.ttf');
      expect(settings.latinFont, isNull);
      expect(settings.latinScale, 104);
      expect(settings.latinDigits, isFalse);
      expect(settings.monospaced, isTrue);
      expect(settings.values['latin_flow'], '0');
      expect(settings.paperStyle, PaperStyle.ruled);
      expectGeometryUnchanged();

      // Opting out of recommended font keeps the current font choice.
      settings.font = '霞鹜文楷.ttf';
      settings.applyScenarioPreset(
        ScenarioPreset.photoHomework,
        applyRecommendedFont: false,
        availableFonts: _bundledFonts,
      );
      expect(settings.font, '霞鹜文楷.ttf');

      // Undo restores both font fields and layout/ink settings losslessly.
      settings.restoreScenarioPresetSnapshot(initial);
      expect(settings.font, '霞鹜文楷.ttf');
      expect(settings.latinFont, isNull);
      expect(settings.latinDigits, isFalse);
      expect(settings.mathPenDynamics, isFalse);
      expect(settings.layoutStyle, initial.layoutStyle);
      expect(settings.mathWritingStyle, initial.mathWritingStyle);
      expect(settings.values['ink_opacity'], initial.inkOpacity);
      expect(settings.values['latin_flow'], initial.latinFlow);
      expect(settings.paperStyle, initial.paperStyle);
    });
  });

  group('Track 8 ScenarioPreset cards widget & responsive layout', () {
    testWidgets('applies preset with default-ON recommended font and restores both on Undo', (t) async {
      final settings = Settings.notebook()..font = '霞鹜文楷.ttf';
      t.view.devicePixelRatio = 1.0;
      t.view.physicalSize = const Size(640, 960);
      addTearDown(t.view.resetDevicePixelRatio);
      addTearDown(t.view.resetPhysicalSize);

      await t.pumpWidget(
        _buildPresetsHarness(settings: settings, brightness: Brightness.light),
      );
      await t.pumpAndSettle();

      final fontSwitch = find.byKey(
        const ValueKey('scenario-apply-recommended-font'),
      );
      expect(fontSwitch, findsOneWidget);
      expect(t.widget<SwitchListTile>(fontSwitch).value, isTrue);

      await t.tap(find.byKey(const ValueKey('scenario-preset-stemExercises')));
      await t.pumpAndSettle();

      expect(settings.font, '李国夫手写体.ttf');
      expect(settings.latinFont, 'kalam');
      expect(settings.mathPenDynamics, isTrue);
      expect(
        find.byKey(const ValueKey('scenario-preset-active-stemExercises')),
        findsOneWidget,
      );

      await t.tap(find.text('撤销'));
      await t.pumpAndSettle();

      expect(settings.font, '霞鹜文楷.ttf');
      expect(settings.latinFont, isNull);
      expect(settings.mathPenDynamics, isFalse);

      // Turning toggle off keeps current font when picking a preset.
      await t.tap(fontSwitch);
      await t.pumpAndSettle();
      await t.tap(find.byKey(const ValueKey('scenario-preset-photoHomework')));
      await t.pumpAndSettle();
      expect(settings.font, '霞鹜文楷.ttf');
      expect(settings.layoutStyle, 'homework');
    });

    testWidgets('renders without overflow on narrow 320px mobile at 2.0x text scale (zh & en)', (t) async {
      for (final locale in const [Locale('zh'), Locale('en')]) {
        final settings = Settings.notebook()
          ..applyScenarioPreset(ScenarioPreset.englishEssay);
        t.view.devicePixelRatio = 1.0;
        t.view.physicalSize = const Size(320, 800);
        addTearDown(t.view.resetDevicePixelRatio);
        addTearDown(t.view.resetPhysicalSize);

        await t.pumpWidget(
          _buildPresetsHarness(
            appKey: ValueKey('mobile-${locale.languageCode}'),
            settings: settings,
            brightness: Brightness.light,
            locale: locale,
            textScale: 2.0,
          ),
        );
        await t.pumpAndSettle();

        expect(t.takeException(), isNull);
        expect(
          find.byKey(const ValueKey('scenario-preset-active-englishEssay')),
          findsOneWidget,
        );
      }
    });

    testWidgets('capture visual screenshots for Track 8 scenario presets', (t) async {
      final outDir = Platform.environment['TRACK8_CAPTURE_DIR'];
      if (outDir == null || outDir.isEmpty) return;
      await t.runAsync(_loadAppFonts);
      Directory(outDir).createSync(recursive: true);

      final configs = [
        (
          'track8_presets_light.png',
          Brightness.light,
          const Size(960, 1260),
          1.5,
          ScenarioPreset.stemExercises,
          true,
        ),
        (
          'track8_presets_dark.png',
          Brightness.dark,
          const Size(960, 1260),
          1.5,
          ScenarioPreset.photoHomework,
          false,
        ),
        (
          'track8_presets_mobile.png',
          Brightness.light,
          const Size(585, 1320),
          1.5,
          ScenarioPreset.gridNotes,
          false,
        ),
      ];

      for (final (name, brightness, size, dpr, activePreset, showUndoBar) in configs) {
        final settings = Settings.notebook()..font = '霞鹜文楷.ttf';
        if (!showUndoBar) {
          settings.applyScenarioPreset(
            activePreset,
            availableFonts: _bundledFonts,
          );
        }
        final boundaryKey = GlobalKey();
        t.view.devicePixelRatio = dpr;
        t.view.physicalSize = size;
        addTearDown(t.view.resetDevicePixelRatio);
        addTearDown(t.view.resetPhysicalSize);

        await t.pumpWidget(
          _buildPresetsHarness(
            appKey: ValueKey(name),
            boundaryKey: boundaryKey,
            settings: settings,
            brightness: brightness,
          ),
        );
        await t.pumpAndSettle();
        if (showUndoBar) {
          await t.tap(find.byKey(ValueKey('scenario-preset-${activePreset.name}')));
          await t.pumpAndSettle();
        }

        final bytes = await t.runAsync(() async {
          final boundary =
              boundaryKey.currentContext!.findRenderObject()!
                  as RenderRepaintBoundary;
          final image = await boundary.toImage(pixelRatio: dpr);
          final byteData = await image.toByteData(format: ui.ImageByteFormat.png);
          image.dispose();
          return byteData!.buffer.asUint8List();
        });
        File('$outDir/$name').writeAsBytesSync(bytes!);
      }
    });
  });
}
