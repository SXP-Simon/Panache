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
  await loadFont(
    'MaterialIcons',
    '/opt/flutter/bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf',
  );
}

Widget _buildPresetsHarness({
  required Settings settings,
  required Brightness brightness,
  Locale locale = const Locale('zh'),
  bool hasBackground = false,
  ValueChanged<ScenarioPreset>? onApply,
  double textScale = 1.0,
  Key? appKey,
  GlobalKey? boundaryKey,
}) {
  Widget body = StatefulBuilder(
    builder: (context, setState) {
      final l = AppLocalizations.of(context)!;
      return Scaffold(
        body: Padding(
          padding: const EdgeInsets.all(14),
          child: WorkbenchSettings(
            settings: settings,
            fonts: const ['霞鹜文楷.ttf'],
            fontFile: null,
            background: null,
            settingsRevision: 1,
            locked: false,
            activeSection: SettingsSection.presets,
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
  group('Track 8 ScenarioPreset settings model', () {
    test('all four presets tune layout & ink while preserving geometry and font', () {
      final settings = Settings.notebook()
        ..font = '云烟体.ttf'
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
        expect(settings.font, '云烟体.ttf');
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

      settings.applyScenarioPreset(ScenarioPreset.photoHomework);
      expect(settings.layoutStyle, 'homework');
      expect(settings.values['ink_opacity'], '82');
      expect(settings.values['ink_softness'], '0.6');
      expect(settings.writingRhythm, 40);
      expect(settings.opticalSpacing, 50);
      expect(settings.values['han_variation'], '55');
      expect(settings.matchesScenarioPreset(ScenarioPreset.photoHomework), isTrue);
      expectGeometryUnchanged();

      settings.applyScenarioPreset(ScenarioPreset.stemExercises);
      expect(settings.layoutStyle, 'homework');
      expect(settings.mathWritingStyle, MathWritingStyle.loose);
      expect(settings.values['ink_opacity'], '88');
      expect(settings.writingRhythm, 35);
      expect(settings.matchesScenarioPreset(ScenarioPreset.stemExercises), isTrue);
      expectGeometryUnchanged();

      settings.applyScenarioPreset(ScenarioPreset.englishEssay);
      expect(settings.layoutStyle, 'standard');
      expect(settings.englishSpacing, isTrue);
      expect(settings.writingRhythm, 55);
      expect(settings.opticalSpacing, 60);
      expect(settings.matchesScenarioPreset(ScenarioPreset.englishEssay), isTrue);
      expectGeometryUnchanged();

      // With uploaded background photo, gridNotes keeps existing paperStyle.
      settings.paperStyle = PaperStyle.ruled;
      settings.applyScenarioPreset(ScenarioPreset.gridNotes, hasBackground: true);
      expect(settings.monospaced, isTrue);
      expect(settings.paperStyle, PaperStyle.ruled);
      expect(
        settings.matchesScenarioPreset(ScenarioPreset.gridNotes, hasBackground: true),
        isTrue,
      );
      expectGeometryUnchanged();

      // Without uploaded background photo, gridNotes switches to grid paper.
      settings.applyScenarioPreset(ScenarioPreset.gridNotes, hasBackground: false);
      expect(settings.monospaced, isTrue);
      expect(settings.paperStyle, PaperStyle.grid);
      expect(
        settings.matchesScenarioPreset(ScenarioPreset.gridNotes, hasBackground: false),
        isTrue,
      );
      expectGeometryUnchanged();

      // Undo restores all fields cleanly.
      settings.restoreScenarioPresetSnapshot(initial);
      expect(settings.layoutStyle, initial.layoutStyle);
      expect(settings.mathWritingStyle, initial.mathWritingStyle);
      expect(settings.values['ink_opacity'], initial.inkOpacity);
      expect(settings.values['ink_softness'], initial.inkSoftness);
      expect(settings.writingRhythm, initial.writingRhythm);
      expect(settings.opticalSpacing, initial.opticalSpacing);
      expect(settings.values['han_variation'], initial.hanVariation);
      expect(settings.englishSpacing, initial.englishSpacing);
      expect(settings.monospaced, initial.monospaced);
      expect(settings.paperStyle, initial.paperStyle);
    });
  });

  group('Track 8 ScenarioPreset cards widget & responsive layout', () {
    testWidgets('applies scenario preset, highlights active badge, and supports one-tap Undo', (t) async {
      final settings = Settings.notebook();
      t.view.devicePixelRatio = 1.0;
      t.view.physicalSize = const Size(640, 820);
      addTearDown(t.view.resetDevicePixelRatio);
      addTearDown(t.view.resetPhysicalSize);

      await t.pumpWidget(
        _buildPresetsHarness(settings: settings, brightness: Brightness.light),
      );
      await t.pumpAndSettle();

      expect(find.byKey(const ValueKey('scenario-presets-group')), findsOneWidget);
      for (final preset in ScenarioPreset.values) {
        expect(find.byKey(ValueKey('scenario-preset-${preset.name}')), findsOneWidget);
      }

      await t.tap(find.byKey(const ValueKey('scenario-preset-stemExercises')));
      await t.pumpAndSettle();

      expect(settings.layoutStyle, 'homework');
      expect(settings.mathWritingStyle, MathWritingStyle.loose);
      expect(
        find.byKey(const ValueKey('scenario-preset-active-stemExercises')),
        findsOneWidget,
      );
      expect(find.byType(SnackBar), findsOneWidget);

      await t.tap(find.text('撤销'));
      await t.pumpAndSettle();

      expect(settings.layoutStyle, 'standard');
      expect(settings.mathWritingStyle, MathWritingStyle.neat);
      expect(
        find.byKey(const ValueKey('scenario-preset-active-stemExercises')),
        findsNothing,
      );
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
      await _loadAppFonts();
      Directory(outDir).createSync(recursive: true);

      final configs = [
        (
          'track8_presets_light.png',
          Brightness.light,
          const Size(960, 1080),
          1.5,
          ScenarioPreset.stemExercises,
          true,
        ),
        (
          'track8_presets_dark.png',
          Brightness.dark,
          const Size(960, 1080),
          1.5,
          ScenarioPreset.photoHomework,
          false,
        ),
        (
          'track8_presets_mobile.png',
          Brightness.light,
          const Size(585, 1170),
          1.5,
          ScenarioPreset.gridNotes,
          false,
        ),
      ];

      for (final (name, brightness, size, dpr, activePreset, showUndoBar) in configs) {
        final settings = Settings.notebook();
        if (!showUndoBar) {
          settings.applyScenarioPreset(activePreset);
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
