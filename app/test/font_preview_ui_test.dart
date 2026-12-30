import 'dart:async';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/models/upload.dart';
import 'package:handwriting_app/screens/dialogs/font_picker_dialog.dart';
import 'package:handwriting_app/services/font_preview_loader.dart';
import 'package:handwriting_app/services/pdf_pages.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/font_specimen_preview.dart';
import 'package:handwriting_app/widgets/workbench_settings.dart';

void noop() {}

Widget workbench(
  Settings settings, {
  required List<String> fonts,
  Upload? upload,
  required ValueChanged<String?> onSelect,
  required Brightness brightness,
  required Locale locale,
  SettingsSection section = SettingsSection.fonts,
}) => MaterialApp(
  debugShowCheckedModeBanner: false,
  theme: handwritingTheme(brightness),
  locale: locale,
  supportedLocales: AppLocalizations.supportedLocales,
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  home: Scaffold(
    body: WorkbenchSettings(
      settings: settings,
      fonts: fonts,
      fontFile: upload,
      background: null,
      settingsRevision: 0,
      locked: false,
      activeSection: section,
      onInkChanged: (_) {},
      onEdited: noop,
      onSelectFont: onSelect,
      onUploadFont: noop,
      onRemoveFont: noop,
      onDefaultPreset: noop,
      onSmallPreset: noop,
      onSavePreset: noop,
      onLoadPreset: noop,
      onExportPreset: noop,
      onImportPreset: noop,
      onUploadBackground: noop,
      onDetectBackground: noop,
      onRemoveBackground: noop,
    ),
  ),
);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  tearDown(FontPreviewLoader.resetForTest);
  test(
    'stroke offsets survive drafts and forms independently of font routing',
    () {
      final settings = Settings()
        ..font = '云烟体.ttf'
        ..latinFont = 'kalam'
        ..latinDigits = true
        ..hanThickness = 0.6
        ..latinThickness = -0.4
        ..digitThickness = 0.3;
      final copy = Settings()..restore(settings.toJson());
      for (final preview in [true, false]) {
        final form = copy.form('中A1', preview: preview, pdf: !preview);
        expect(form['han_thickness'], '0.6');
        expect(form['latin_thickness'], '-0.4');
        expect(form['digit_thickness'], '0.3');
        expect(form['ink_thickness'], '0');
      }
      for (final draft in [
        {
          'han_thickness': 'NaN',
          'latin_thickness': 'NaN',
          'digit_thickness': 2.1,
        },
        {
          'han_thickness': 0.15,
          'latin_thickness': -0.15,
          'digit_thickness': 'no',
        },
        <String, dynamic>{},
      ]) {
        copy.restore(draft);
        expect(copy.hanThickness, 0);
        expect(copy.latinThickness, 0);
        expect(copy.digitThickness, 0);
        final fields = copy.form('A1', preview: true, pdf: false);
        expect(fields.keys, isNot(contains('han_thickness')));
        expect(fields.keys, isNot(contains('latin_thickness')));
        expect(fields.keys, isNot(contains('digit_thickness')));
      }
    },
  );

  testWidgets('Ink groups all four stroke sliders at 360px', (tester) async {
    FontPreviewLoader.resetForTest(overrideLoader: (_, _) async {});
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(360, 800);
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final settings = Settings.notebook()
      ..font = '华阳手写体.ttf'
      ..latinFont = 'kalam'
      ..latinDigits = true
      ..values['ink_thickness'] = '0.2';
    Future<void> show(SettingsSection section) async {
      await tester.pumpWidget(
        workbench(
          settings,
          fonts: [settings.font!],
          section: section,
          onSelect: (_) {},
          brightness: Brightness.light,
          locale: const Locale('zh'),
        ),
      );
      await tester.pumpAndSettle();
    }

    final overall = find.byKey(const ValueKey('ink-thickness'));
    final han = find.byKey(const ValueKey('han-thickness'));
    final latin = find.byKey(const ValueKey('latin-thickness'));
    final digit = find.byKey(const ValueKey('digit-thickness-number'));
    await show(SettingsSection.fonts);
    expect(find.byKey(const ValueKey('latin-font-scale')), findsOneWidget);
    expect(han, findsNothing);
    expect(latin, findsNothing);
    expect(digit, findsNothing);
    await show(SettingsSection.ink);
    expect(find.byKey(const ValueKey('latin-font-scale')), findsNothing);
    expect(tester.getCenter(overall).dy, lessThan(tester.getCenter(han).dy));
    expect(tester.getCenter(han).dy, lessThan(tester.getCenter(latin).dy));
    expect(tester.getCenter(latin).dy, lessThan(tester.getCenter(digit).dy));
    tester.widget<Slider>(han).onChanged!(0.6);
    expect(settings.latinThickness, 0);
    tester.widget<Slider>(latin).onChanged!(-0.4);
    expect(settings.digitThickness, 0);
    await tester.ensureVisible(digit);
    await tester.pumpAndSettle();
    await tester.enterText(digit, '0.3');
    await show(SettingsSection.ink);
    final sample = tester.widget<FontSpecimenPreview>(
      find.byType(FontSpecimenPreview),
    );
    expect(sample.hanThickness, 0.6);
    expect(sample.latinThickness, -0.4);
    expect(sample.digitThickness, 0.3);
    expect(sample.overallThickness, 0.2);
    expect(settings.inkLook.thickness, 0.2);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the specimen offsets only Han runs inside a mixed sample', (
    tester,
  ) async {
    const sample = '「中文，𠮷\u{E0100}A1。Ω」';
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: SpecimenSlip(
            text: sample,
            primaryFamily: null,
            latinFamily: null,
            latinScale: 100,
            latinDigits: false,
            baseFontSize: 24,
            paperFontSize: 48,
            inkColor: Colors.black,
            loading: false,
            hanThickness: -0.6,
          ),
        ),
      ),
    );
    final layers = tester.widgetList<Text>(
      find.byWidgetPredicate(
        (w) => w is Text && w.textSpan?.toPlainText() == sample,
      ),
    );
    expect(layers, hasLength(2));
    final strokes = (layers.last.textSpan! as TextSpan).children!
        .cast<TextSpan>();
    expect(strokes.map((run) => run.text), [
      '「',
      '中文',
      '，',
      '𠮷\u{E0100}',
      'A',
      '1',
      '。Ω」',
    ]);
    for (final run in strokes) {
      final stroke = run.style!.foreground!;
      if (run.text == '中文' || run.text == '𠮷\u{E0100}') {
        expect(stroke.blendMode, BlendMode.dstOut);
        expect(stroke.strokeWidth, closeTo(0.6, 1e-6));
      } else {
        expect(stroke.color, Colors.transparent);
      }
    }
  });

  test('display names remove only a final supported extension', () {
    for (final ext in ['ttf', 'OTF', 'ttc', 'Woff', 'woff2']) {
      expect(formatFontDisplayName('云烟.体.$ext'), '云烟.体');
    }
    for (final name in ['', '云烟体', 'font.ttf.old', 'notes.txt']) {
      expect(formatFontDisplayName(name), name);
    }
  });

  test('cache deduplicates requests, identifies uploads by content and retries failures', () async {
    final calls = <String>[];
    final gate = Completer<void>();
    final bytes = Uint8List.fromList([1, 2, 3]);
    FontPreviewLoader.resetForTest(
      overrideLoader: (family, read) async {
        calls.add(family);
        if (family.contains('Upload')) {
          expect((await read()).buffer.asUint8List(), bytes);
        }
        if (family.endsWith('missing.ttf') &&
            calls.where((f) => f == family).length == 1) {
          throw StateError('missing');
        }
        await gate.future;
      },
    );
    final loader = FontPreviewLoader.instance;
    expect(loader.cachedPrimaryFamily(fontName: '霞鹜文楷.ttf'), wenKaiFamily);
    expect(await loader.loadPrimaryFont(fontName: '霞鹜文楷.ttf'), wenKaiFamily);
    final primary = loader.loadPrimaryFont(fontName: '云烟体.ttf');
    final duplicate = loader.loadPrimaryFont(fontName: '云烟体.ttf');
    final upload = Upload('my.ttf', bytes);
    final custom = loader.loadPrimaryFont(
      fontName: '霞鹜文楷.ttf',
      fontFile: upload,
    );
    final latin = loader.loadLatinFont('handlee');
    expect(calls, hasLength(2));
    expect(loader.cachedLatinFamily('handlee'), isNull);
    gate.complete();
    final uploadedFamily = 'PanachePreview-Upload-${sha256.convert(bytes)}';
    expect(await Future.wait([primary, duplicate, custom, latin]), [
      'PanachePreview-云烟体.ttf',
      'PanachePreview-云烟体.ttf',
      uploadedFamily,
      'PanachePreview-Latin-handlee',
    ]);
    expect(loader.cachedPrimaryFamily(fontName: '云烟体.ttf'), await primary);
    expect(
      await loader.loadPrimaryFont(
        fontName: null,
        fontFile: Upload('copy.otf', bytes),
      ),
      uploadedFamily,
    );
    expect(
      await loader.loadLatinFont('handlee'),
      loader.cachedLatinFamily('handlee'),
    );
    expect(calls, hasLength(3));
    expect(await loader.loadPrimaryFont(fontName: 'missing.ttf'), isNull);
    expect(
      await loader.loadPrimaryFont(fontName: 'missing.ttf'),
      'PanachePreview-missing.ttf',
    );
  });

  test('preview loads the same filenames as the desktop engine', () async {
    const prefix = 'packages/handwriting_assets/font_assets/';
    final manifest = await AssetManifest.loadFromAssetBundle(rootBundle);
    final keys = manifest.listAssets();
    final fonts = Directory('../assets/font_assets')
        .listSync()
        .whereType<File>()
        .where((file) => file.path.endsWith('.ttf'));
    expect(fonts, isNotEmpty);
    for (final font in fonts) {
      final name = font.uri.pathSegments.last;
      expect(keys, contains('$prefix$name'));
      // WenKai is registered by Flutter, so the preview loader skips its bytes.
      if (name == '霞鹜文楷.ttf') {
        final bytes = await rootBundle.load('$prefix$name');
        expect(bytes.lengthInBytes, font.lengthSync());
      } else {
        final family = await FontPreviewLoader.instance.loadPrimaryFont(
          fontName: name,
        );
        expect(family, isNotNull, reason: name);
      }
    }
  });

  test('real asset bundle contains every Latin typeface and rejects missing or invalid data', () async {
    final loader = FontPreviewLoader.instance;
    expect(latinFontAssetFiles.keys, unorderedEquals(latinFonts.keys));
    for (final key in latinFonts.keys) {
      expect(await loader.loadLatinFont(key), 'PanachePreview-Latin-$key');
    }
    expect(await loader.loadPrimaryFont(fontName: 'missing.ttf'), isNull);
    expect(
      await loader.loadPrimaryFont(
        fontName: null,
        fontFile: Upload('bad.ttf', Uint8List(64)),
      ),
      isNull,
    );
  });

  testWidgets(
    'editable specimen follows font, upload, ink and mixed script settings',
    (tester) async {
      FontPreviewLoader.resetForTest(overrideLoader: (_, _) async {});
      final settings = Settings()
        ..font = '云烟体.ttf'
        ..latinFont = 'handlee'
        ..latinDigits = false
        ..latinScale = 125;
      Future<void> show({Upload? upload}) async {
        await tester.pumpWidget(
          workbench(
            settings,
            fonts: ['云烟体.ttf'],
            upload: upload,
            onSelect: (_) {},
            brightness: Brightness.light,
            locale: const Locale('zh'),
          ),
        );
        await tester.pumpAndSettle();
      }

      await show();
      final specimen = find.byKey(const ValueKey('font-specimen-preview'));
      expect(tester.widget(specimen), isA<FontSpecimenPreview>());
      expect(find.text('云烟体'), findsOneWidget);
      expect(find.text('云烟体 + Handlee'), findsOneWidget);
      await tester.tap(find.byTooltip('编辑试写文字'));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.descendant(of: specimen, matching: find.byType(TextFormField)),
        '墨Ab12。',
      );
      await tester.pumpAndSettle();
      List<TextSpan> runs() {
        final text = tester.widget<Text>(
          find.descendant(
            of: specimen,
            matching: find.byWidgetPredicate(
              (w) => w is Text && w.textSpan?.toPlainText() == '墨Ab12。',
            ),
          ),
        );
        return (text.textSpan! as TextSpan).children!.cast<TextSpan>();
      }

      expect(runs().map((s) => s.style!.fontFamily), [
        'PanachePreview-云烟体.ttf',
        'PanachePreview-Latin-handlee',
        'PanachePreview-云烟体.ttf',
        'PanachePreview-云烟体.ttf',
      ]);
      expect(runs().map((s) => s.style!.fontSize), [24, 30, 24, 24]);
      settings
        ..fill = '(255,255,255,1)'
        ..latinDigits = true
        ..latinScale = 75
        ..latinFont = 'kalam';
      final upload = Upload('个人.otf', Uint8List.fromList([9]));
      await show(upload: upload);
      expect(runs()[0].style!.fontFamily, startsWith('PanachePreview-Upload-'));
      expect(runs()[2].style!.fontFamily, 'PanachePreview-Latin-kalam');
      expect(runs()[2].style!.fontSize, 18);
      expect(runs()[0].style!.color, const Color(0xff23201b));
      expect(find.byTooltip('浅色墨水在样张中加深显示'), findsOneWidget);
      expect(find.text('个人 + Kalam'), findsOneWidget);
      settings.latinFont = null;
      await show(upload: upload);
      expect(runs()[1].style!.fontFamily, runs()[0].style!.fontFamily);
      expect(runs()[1].style!.fontSize, 18);
      expect(runs()[2].style!.fontSize, 18);
    },
  );

  for (final width in [360.0, 1280.0]) {
    for (final lang in ['en', 'zh']) {
      for (final brightness in Brightness.values) {
        testWidgets(
          'gallery at $width in $lang $brightness compares and selects real fonts',
          (tester) async {
            FontPreviewLoader.resetForTest(overrideLoader: (_, _) async {});
            tester.view.devicePixelRatio = 1;
            tester.view.physicalSize = Size(width, width == 360 ? 800 : 860);
            addTearDown(tester.view.resetPhysicalSize);
            addTearDown(tester.view.resetDevicePixelRatio);
            final manifest = (await tester.runAsync(
              () => AssetManifest.loadFromAssetBundle(rootBundle),
            ))!;
            final fonts = manifest
                .listAssets()
                .where(
                  (p) =>
                      p.startsWith(
                        'packages/handwriting_assets/font_assets/',
                      ) &&
                      p.endsWith('.ttf'),
                )
                .map((p) => p.split('/').last)
                .toList();
            expect(fonts, contains('云烟体.ttf'));
            String? picked;
            await tester.pumpWidget(
              workbench(
                Settings()..font = fonts.first,
                fonts: fonts,
                onSelect: (value) => picked = value,
                brightness: brightness,
                locale: Locale(lang),
              ),
            );
            await tester.pumpAndSettle();
            await tester.tap(find.byKey(const ValueKey('font-picker-trigger')));
            await tester.pumpAndSettle();
            final dialog = find.byType(FontPickerDialog);
            expect(dialog, findsOneWidget);
            await tester.enterText(
              find.byKey(const ValueKey('font-picker-sample-input')),
              '墨 Ab12',
            );
            await tester.pumpAndSettle();
            final scroll = find
                .descendant(of: dialog, matching: find.byType(Scrollable))
                .first;
            for (final font in fonts) {
              final card = find.byKey(ValueKey('font-picker-item-$font'));
              await tester.scrollUntilVisible(card, 120, scrollable: scroll);
              await tester.pumpAndSettle();
              expect(
                find.descendant(
                  of: card,
                  matching: find.text(formatFontDisplayName(font)),
                ),
                findsOneWidget,
              );
              expect(
                find.descendant(of: card, matching: find.text(font)),
                findsNothing,
              );
              final sample = tester.widget<Text>(
                find.descendant(
                  of: card,
                  matching: find.byWidgetPredicate(
                    (w) => w is Text && w.textSpan?.toPlainText() == '墨 Ab12',
                  ),
                ),
              );
              expect(
                (sample.textSpan! as TextSpan).style!.fontFamily,
                FontPreviewLoader.instance.cachedPrimaryFamily(fontName: font),
              );
            }
            await tester.tap(
              find.byKey(ValueKey('font-picker-item-${fonts.last}')),
            );
            await tester.pumpAndSettle();
            expect(picked, fonts.last);
            expect(dialog, findsNothing);
            expect(tester.takeException(), isNull);
          },
        );
      }
    }
  }

  test(
    'single-line SVG fonts format cleanly and skip binary FontLoader registration',
    () async {
      var registered = false;
      FontPreviewLoader.resetForTest(
        overrideLoader: (_, _) async {
          registered = true;
        },
      );
      expect(formatFontDisplayName('EMSReadability.svg'), 'EMSReadability');
      expect(
        isSingleLineSvgFont(fontName: 'EMSReadability.SVG'),
        isTrue,
      );
      final svgUpload = Upload(
        'EMSReadability.svg',
        Uint8List.fromList(
          '<svg xmlns="http://www.w3.org/2000/svg"><font id="EMS"/></svg>'
              .codeUnits,
        ),
      );
      expect(
        await FontPreviewLoader.instance.loadPrimaryFont(
          fontName: null,
          fontFile: svgUpload,
        ),
        isNull,
      );
      expect(
        await FontPreviewLoader.instance.loadPrimaryFont(
          fontName: 'EMSReadability.svg',
        ),
        isNull,
      );
      expect(registered, isFalse);
      expect(
        await loadPdfHandwritingFont(svgUpload, null),
        wenKaiFamily,
      );
      expect(
        await loadPdfHandwritingFont(null, 'EMSReadability.SVG'),
        wenKaiFamily,
      );
      // Switching from .svg back to a regular .ttf must register normally.
      expect(
        await FontPreviewLoader.instance.loadPrimaryFont(
          fontName: 'sample.ttf',
        ),
        'PanachePreview-sample.ttf',
      );
      expect(registered, isTrue);
    },
  );
}
