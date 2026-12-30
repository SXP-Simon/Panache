import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/main.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/models/upload.dart';
import 'package:handwriting_app/screens/workbench.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/workbench_guide.dart';
import 'package:handwriting_app/widgets/workbench_settings.dart';
import 'package:image/image.dart' as img;
import 'package:shared_preferences/shared_preferences.dart';

import 'workspace_test.dart' show ControlledApi, MemoryStorage;

Uint8List _samplePaperPng() {
  final image = img.Image(width: 240, height: 320);
  img.fill(image, color: img.ColorRgb8(245, 242, 234));
  for (var y = 60; y < 280; y += 24) {
    img.drawLine(
      image,
      x1: 24,
      y1: y,
      x2: 216,
      y2: y,
      color: img.ColorRgb8(180, 190, 200),
    );
  }
  return img.encodePng(image);
}

void main() {
  test(
    'photo homework defaults preserve aligned paper geometry and undo cleanly',
    () {
      final settings = Settings()
        ..font = '云烟体.ttf'
        ..values['width'] = '1800'
        ..values['height'] = '2500'
        ..values['left_margin'] = '142'
        ..values['right_margin'] = '136'
        ..values['top_margin'] = '310'
        ..values['bottom_margin'] = '195'
        ..values['line_spacing'] = '86'
        ..values['font_size'] = '62'
        ..values['word_spacing'] = '4';

      final before = settings.photoHomeworkSnapshot();
      settings.applyPhotoHomeworkStyle();

      expect(settings.layoutStyle, 'homework');
      expect(settings.values['ink_opacity'], '82');
      expect(settings.values['ink_softness'], '0.6');
      expect(settings.writingRhythm, 40);
      expect(settings.opticalSpacing, 50);
      expect(settings.values['han_variation'], '55');
      expect(settings.values['latin_flow'], '45');

      // Aligned paper geometry and chosen font must remain untouched.
      expect(settings.font, '云烟体.ttf');
      expect(settings.values['width'], '1800');
      expect(settings.values['height'], '2500');
      expect(settings.values['left_margin'], '142');
      expect(settings.values['right_margin'], '136');
      expect(settings.values['top_margin'], '310');
      expect(settings.values['bottom_margin'], '195');
      expect(settings.values['line_spacing'], '86');
      expect(settings.values['font_size'], '62');
      expect(settings.values['word_spacing'], '4');
      expect(settings.pngBlur.active, isFalse);

      settings.restorePhotoHomeworkSnapshot(before);
      expect(settings.layoutStyle, 'standard');
      expect(settings.values['ink_opacity'], '100');
      expect(settings.values['ink_softness'], '0');
      expect(settings.writingRhythm, 0);
      expect(settings.opticalSpacing, 0);
      expect(settings.values['han_variation'], '0');
      expect(settings.values['latin_flow'], '0');
    },
  );

  for (final size in [const Size(360, 800), const Size(1280, 860)]) {
    for (final language in ['zh', 'en']) {
      for (final brightness in Brightness.values) {
        testWidgets(
          'photo homework guide navigation and hints at $size in $language, $brightness',
          (t) async {
            SharedPreferences.setMockInitialValues({});
            t.view.devicePixelRatio = 1;
            t.view.physicalSize = size;
            t.platformDispatcher.platformBrightnessTestValue = brightness;
            addTearDown(t.view.resetDevicePixelRatio);
            addTearDown(t.view.resetPhysicalSize);
            addTearDown(t.platformDispatcher.clearPlatformBrightnessTestValue);

            final workspace = Workspace(
              api: ControlledApi(),
              storage: MemoryStorage(),
            );
            addTearDown(workspace.dispose);

            await t.pumpWidget(
              HandwritingApp(locale: Locale(language), workspace: workspace),
            );
            await t.pumpAndSettle();

            Finder keyed(String key) => find.byKey(ValueKey(key));
            Future<void> tap(String key) async {
              final target = keyed(key);
              await t.ensureVisible(target);
              await t.pumpAndSettle();
              await t.tap(target);
              await t.pumpAndSettle();
            }

            Finder settingsScrollable() => find
                .descendant(
                  of: find.byType(WorkbenchSettings),
                  matching: find.byType(Scrollable),
                )
                .first;

            Future<void> openGuide() async {
              if (size.width >= 900) {
                await tap('open-guide');
              } else {
                await tap('app-preferences');
                final l = AppLocalizations.of(
                  t.element(find.byType(BottomSheet)),
                )!;
                final guideTile = find.text(l.guide);
                await t.ensureVisible(guideTile);
                await t.pumpAndSettle();
                await t.tap(guideTile);
                await t.pumpAndSettle();
              }
            }

            // Open guide via inline empty-editor button first.
            await tap('open-beginner-guide');
            expect(keyed('guide-photo-homework-card'), findsOneWidget);
            for (var step = 1; step <= 5; step++) {
              expect(keyed('guide-photo-step-$step'), findsOneWidget);
            }

            // Step 1 -> Paper section with pre-upload photo tip.
            await tap('guide-photo-step-1');
            await t.scrollUntilVisible(
              keyed('paper-upload-tip'),
              150,
              scrollable: settingsScrollable(),
            );
            expect(keyed('paper-upload-tip'), findsOneWidget);

            // Step 3 opens Layout directly at the homework style control.
            await openGuide();
            await tap('guide-photo-step-3');
            await t.scrollUntilVisible(
              keyed('layout-style'),
              150,
              scrollable: settingsScrollable(),
            );
            expect(keyed('layout-style'), findsOneWidget);

            // Step 4 opens Ink, with rhythm and variation in their own section.
            await openGuide();
            await tap('guide-photo-step-4');
            expect(keyed('ink-effects-hint'), findsOneWidget);
            expect(keyed('writing_rhythm'), findsNothing);
            if (size.width >= 900) {
              await tap('workspace-tool-variation');
            } else {
              await tap('settings-section');
              await tap('settings-section-variation');
            }
            expect(keyed('writing_rhythm'), findsOneWidget);
            await t.scrollUntilVisible(
              keyed('variation-hint'),
              150,
              scrollable: settingsScrollable(),
            );
            expect(keyed('variation-hint'), findsOneWidget);

            // A server with PNG finish support can open it directly from step 5.
            workspace.api.supportsPngBlur = true;
            await openGuide();
            await tap('guide-photo-step-5');
            expect(
              t
                  .widget<WorkbenchSettings>(find.byType(WorkbenchSettings))
                  .activeSection,
              SettingsSection.output,
            );
            expect(keyed('png-blur-gradient'), findsOneWidget);

            // Guide one-click apply + Undo restores previous values.
            await openGuide();
            await tap('guide-apply-photo-homework');
            expect(workspace.settings.layoutStyle, 'homework');
            expect(workspace.settings.values['ink_opacity'], '82');
            expect(workspace.settings.values['ink_softness'], '0.6');
            expect(workspace.settings.writingRhythm, 40);
            expect(workspace.settings.opticalSpacing, 50);
            expect(workspace.settings.values['han_variation'], '55');

            if (size.width < 900) {
              expect(
                t.getBottomLeft(keyed('app-notice')).dy,
                lessThan(t.getTopLeft(keyed('open-paper')).dy),
              );
            }
            final undoButton = keyed('notice-action');
            expect(undoButton.hitTestable(), findsOneWidget);
            await t.tap(undoButton);
            await t.pumpAndSettle();
            expect(workspace.settings.layoutStyle, 'standard');
            expect(workspace.settings.values['ink_opacity'], '100');
            expect(workspace.settings.writingRhythm, 0);
            final restored = AppLocalizations.of(
              t.element(find.byType(Workbench)),
            )!.photoWorkflowRestored;
            expect(find.text(restored), findsOneWidget);
            await t.pump(const Duration(seconds: 5));
            await t.pumpAndSettle();
            expect(find.text(restored), findsNothing);

            if (size.width < 900) {
              await openGuide();
              await tap('guide-apply-photo-homework');
              expect(undoButton.hitTestable(), findsOneWidget);
              await t.tapAt(Offset(size.width / 2, 20));
              await t.pumpAndSettle();
              expect(keyed('app-notice'), findsNothing);
              expect(workspace.settings.values['ink_opacity'], '82');
              await t.pump(const Duration(seconds: 1));
            }
            expect(t.takeException(), isNull);
          },
        );
      }
    }
  }

  testWidgets(
    'uploaded paper shows workflow card, clarified align label, preview hint, direct dialog from guide, and keeps preview bar compact',
    (t) async {
      SharedPreferences.setMockInitialValues({});
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(1280, 860);
      addTearDown(t.view.resetDevicePixelRatio);
      addTearDown(t.view.resetPhysicalSize);

      final paperBytes = _samplePaperPng();
      final workspace =
          Workspace(api: ControlledApi(), storage: MemoryStorage())
            ..background = Upload('homework-photo.png', paperBytes)
            ..backgroundRuled = true;
      workspace.settings
        ..values['width'] = '240'
        ..values['height'] = '320'
        ..values['left_margin'] = '24'
        ..values['right_margin'] = '24'
        ..values['top_margin'] = '60'
        ..values['bottom_margin'] = '40'
        ..values['line_spacing'] = '24'
        ..values['font_size'] = '17';
      addTearDown(workspace.dispose);

      await t.pumpWidget(
        HandwritingApp(locale: const Locale('zh'), workspace: workspace),
      );
      await t.pumpAndSettle();

      // Empty preview shows loaded paper ready hint and clarified Align button,
      // while keeping preview bar compact without an inline ink-effects drawer.
      final l = AppLocalizations.of(t.element(find.byType(Scaffold)))!;
      expect(
        find.byKey(const ValueKey('preview-paper-ready-hint')),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: find.byKey(const ValueKey('preview-adjust-paper-area')),
          matching: find.text(l.paperAreaAction),
        ),
        findsOneWidget,
      );
      expect(find.byKey(const ValueKey('preview-ink-effects')), findsNothing);

      // Navigate to Paper section on wide rail.
      await t.tap(find.byKey(const ValueKey('workspace-tool-paper')));
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('paper-upload-tip')), findsNothing);
      expect(
        find.byKey(const ValueKey('photo-homework-workflow-card')),
        findsOneWidget,
      );

      // Apply realistic defaults from the paper workflow card and verify
      // geometry preservation + Undo.
      final applyButton = find.byKey(
        const ValueKey('apply-photo-homework-preset'),
      );
      await t.ensureVisible(applyButton);
      await t.pumpAndSettle();
      await t.tap(applyButton);
      await t.pumpAndSettle();
      expect(workspace.settings.layoutStyle, 'homework');
      expect(workspace.settings.values['line_spacing'], '24');
      expect(workspace.settings.values['top_margin'], '60');
      expect(workspace.settings.values['font_size'], '17');

      await t.tap(find.byKey(const ValueKey('notice-action')));
      await t.pumpAndSettle();
      expect(workspace.settings.layoutStyle, 'standard');
      expect(workspace.settings.values['ink_opacity'], '100');

      // Cross-section shortcuts jump to Layout and Ink cleanly.
      final goFonts = find.byKey(const ValueKey('photo-workflow-go-fonts'));
      await t.ensureVisible(goFonts);
      await t.pumpAndSettle();
      await t.tap(goFonts);
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('font-picker-trigger')), findsOneWidget);
      await t.tap(find.byKey(const ValueKey('workspace-tool-paper')));
      await t.pumpAndSettle();

      final goLayout = find.byKey(const ValueKey('photo-workflow-go-layout'));
      await t.ensureVisible(goLayout);
      await t.pumpAndSettle();
      await t.tap(goLayout);
      await t.pumpAndSettle();
      final layoutScrollable = find
          .descendant(
            of: find.byType(WorkbenchSettings),
            matching: find.byType(Scrollable),
          )
          .first;
      await t.scrollUntilVisible(
        find.byKey(const ValueKey('layout-style')),
        150,
        scrollable: layoutScrollable,
      );
      expect(find.byKey(const ValueKey('layout-style')), findsOneWidget);

      await t.tap(find.byKey(const ValueKey('workspace-tool-paper')));
      await t.pumpAndSettle();
      final goInk = find.byKey(const ValueKey('photo-workflow-go-ink'));
      await t.ensureVisible(goInk);
      await t.pumpAndSettle();
      await t.tap(goInk);
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('ink-effects-hint')), findsOneWidget);

      // With paper already loaded, Guide step 2 opens PaperAreaDialog directly.
      await t.tap(find.byKey(const ValueKey('open-guide')));
      await t.pumpAndSettle();
      final step2 = find.byKey(const ValueKey('guide-photo-step-2'));
      await t.ensureVisible(step2);
      await t.pumpAndSettle();
      await t.tap(step2);
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('paper-area-rows')), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    },
  );

  for (final language in ['zh', 'en']) {
    for (final brightness in Brightness.values) {
      testWidgets(
        '320px narrow layout at 2.0x text scale fits guide and paper/ink guidance in $language, $brightness',
        (t) async {
          t.view.devicePixelRatio = 1;
          t.view.physicalSize = const Size(320, 800);
          t.platformDispatcher.textScaleFactorTestValue = 2.0;
          addTearDown(t.view.resetDevicePixelRatio);
          addTearDown(t.view.resetPhysicalSize);
          addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);

          Widget harness(Widget child) => MaterialApp(
            locale: Locale(language),
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            theme: handwritingTheme(brightness),
            home: Scaffold(body: child),
          );

          // 1. WorkbenchGuide photo-homework card at 320px / 2.0x scale.
          await t.pumpWidget(
            harness(
              WorkbenchGuide(
                onOpen: (_) {},
                hasPaperBackground: true,
                onAdjustPaperArea: () {},
                onApplyPhotoHomework: () {},
              ),
            ),
          );
          await t.pumpAndSettle();
          final guideCard = find.byKey(
            const ValueKey('guide-photo-homework-card'),
          );
          await t.ensureVisible(guideCard);
          await t.pumpAndSettle();
          expect(guideCard, findsOneWidget);
          expect(t.takeException(), isNull);

          // 2. WorkbenchSettings paper & ink sections at 320px / 2.0x scale.
          final settings = Settings();
          for (final section in [SettingsSection.paper, SettingsSection.ink]) {
            await t.pumpWidget(
              harness(
                WorkbenchSettings(
                  settings: settings,
                  fonts: const ['云烟体.ttf'],
                  fontFile: null,
                  background: Upload('photo.png', _samplePaperPng()),
                  settingsRevision: 0,
                  locked: false,
                  activeSection: section,
                  onSectionChanged: (_) {},
                  onOpenSection: (_) {},
                  onInkChanged: (_) {},
                  supportsPngBlur: true,
                  onEdited: () {},
                  onSelectFont: (_) {},
                  onUploadFont: () {},
                  onRemoveFont: () {},
                  onDefaultPreset: () {},
                  onSmallPreset: () {},
                  onSavePreset: () {},
                  onLoadPreset: () {},
                  onExportPreset: () {},
                  onImportPreset: () {},
                  onUploadBackground: () {},
                  onDetectBackground: () {},
                  onAdjustBackground: () {},
                  onApplyPhotoHomework: () {},
                  onRemoveBackground: () {},
                ),
              ),
            );
            await t.pumpAndSettle();
            expect(t.takeException(), isNull);
          }
        },
      );
    }
  }

  final gallery = Platform.environment['PANACHE_ONBOARDING_GALLERY'];
  testWidgets(
    'capture visual gallery for photo homework onboarding',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(1280, 860);
      addTearDown(t.view.resetDevicePixelRatio);
      addTearDown(t.view.resetPhysicalSize);

      await t.runAsync(() async {
        await (FontLoader('MaterialIcons')
              ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf')))
            .load();
        await (FontLoader('packages/handwriting_assets/LXGW WenKai')..addFont(
              rootBundle.load(
                'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
              ),
            ))
            .load();
        await (FontLoader('Playfair Display')
              ..addFont(rootBundle.load('assets/fonts/PlayfairDisplay.ttf')))
            .load();
      });

      final dir = Directory(gallery!)..createSync(recursive: true);
      final paperFile = File('$gallery/photo-paper.png');
      final paperBytes = paperFile.existsSync()
          ? paperFile.readAsBytesSync()
          : _samplePaperPng();
      final renderedFile = File('$gallery/after-rendered.png');
      final renderedBytes = renderedFile.existsSync()
          ? renderedFile.readAsBytesSync()
          : null;

      for (final brightness in Brightness.values) {
        final workspace =
            Workspace(api: ControlledApi(), storage: MemoryStorage())
              ..background = Upload('aligned-paper.png', paperBytes)
              ..backgroundRuled = true
              ..fonts = ['云烟体.ttf', '华阳手写体.ttf', '李国夫手写体.ttf']
              ..connected = true
              ..initialized = true;
        workspace.settings
          ..font = '云烟体.ttf'
          ..values['width'] = '1200'
          ..values['height'] = '1650'
          ..values['left_margin'] = '110'
          ..values['right_margin'] = '100'
          ..values['top_margin'] = '250'
          ..values['bottom_margin'] = '140'
          ..values['line_spacing'] = '76'
          ..values['font_size'] = '54';
        addTearDown(workspace.dispose);

        final boundary = GlobalKey();
        await t.pumpWidget(
          MaterialApp(
            debugShowCheckedModeBanner: false,
            locale: const Locale('zh'),
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            theme: handwritingTheme(brightness),
            home: RepaintBoundary(
              key: boundary,
              child: Workbench(
                workspace: workspace,
                toggleLocale: () {},
                toggleTheme: () {},
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        await t.runAsync(
          () => precacheImage(
            MemoryImage(paperBytes),
            t.element(find.byType(Workbench)),
          ),
        );
        await t.pumpAndSettle();

        Future<void> capture(String name) async {
          await t.runAsync(() async {
            final image =
                await (boundary.currentContext!.findRenderObject()!
                        as RenderRepaintBoundary)
                    .toImage();
            final bytes = await image.toByteData(
              format: ui.ImageByteFormat.png,
            );
            await File('${dir.path}/$name-${brightness.name}.png')
                .writeAsBytes(bytes!.buffer.asUint8List());
            image.dispose();
          });
        }

        // 1. Paper uploaded + tuning workflow card + empty preview ready hint.
        await t.tap(find.byKey(const ValueKey('workspace-tool-paper')));
        await t.pumpAndSettle();
        await capture('ui-paper-workflow');

        // 2. Apply realistic defaults -> show notice + switch to Ink panel
        //    with rendered homework preview on the right.
        if (brightness == Brightness.light) {
          final applyBtn = find.byKey(
            const ValueKey('apply-photo-homework-preset'),
          );
          await t.ensureVisible(applyBtn);
          await t.pumpAndSettle();
          await t.tap(applyBtn);
          await t.pumpAndSettle();
          if (renderedBytes != null) {
            workspace.pages = <Uint8List>[renderedBytes];
            await t.runAsync(
              () => precacheImage(
                MemoryImage(renderedBytes),
                t.element(find.byType(Workbench)),
              ),
            );
            workspace.emit();
            await t.pumpAndSettle();
          }
          await t.tap(find.byKey(const ValueKey('workspace-tool-ink')));
          await t.pumpAndSettle();
          await capture('ui-ink-tuned');

          // 3. Beginner Guide showing the 5-step photo homework card at top.
          await t.tap(find.byKey(const ValueKey('open-guide')));
          await t.pumpAndSettle();
          await capture('ui-guide-photo-case');
        }
        await t.pumpWidget(const SizedBox());
      }

      // 4. Mobile (375x812) visual audit across editor, guide, paper, ink, preview.
      t.view.physicalSize = const Size(375, 812);
      for (final brightness in Brightness.values) {
        final workspace =
            Workspace(api: ControlledApi(), storage: MemoryStorage())
              ..background = Upload('aligned-paper.png', paperBytes)
              ..backgroundRuled = true
              ..fonts = ['云烟体.ttf', '华阳手写体.ttf', '李国夫手写体.ttf']
              ..connected = true
              ..initialized = true;
        workspace.settings
          ..font = '云烟体.ttf'
          ..values['width'] = '1200'
          ..values['height'] = '1650'
          ..values['left_margin'] = '110'
          ..values['right_margin'] = '100'
          ..values['top_margin'] = '250'
          ..values['bottom_margin'] = '140'
          ..values['line_spacing'] = '76'
          ..values['font_size'] = '54';
        addTearDown(workspace.dispose);

        final boundary = GlobalKey();
        await t.pumpWidget(
          MaterialApp(
            debugShowCheckedModeBanner: false,
            locale: const Locale('zh'),
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            theme: handwritingTheme(brightness),
            home: RepaintBoundary(
              key: boundary,
              child: Workbench(
                workspace: workspace,
                guideUnread: true,
                toggleLocale: () {},
                toggleTheme: () {},
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        await t.runAsync(
          () => precacheImage(
            MemoryImage(paperBytes),
            t.element(find.byType(Workbench)),
          ),
        );
        await t.pumpAndSettle();

        Future<void> captureMobile(String name) async {
          await t.runAsync(() async {
            final image =
                await (boundary.currentContext!.findRenderObject()!
                        as RenderRepaintBoundary)
                    .toImage();
            final bytes = await image.toByteData(
              format: ui.ImageByteFormat.png,
            );
            await File('${dir.path}/$name-${brightness.name}.png')
                .writeAsBytes(bytes!.buffer.asUint8List());
            image.dispose();
          });
        }

        if (brightness == Brightness.light) {
          // Cold-start mobile editor with prominent guide button.
          await captureMobile('ui-mobile-editor');
          // Tap cold-start guide button -> 5-step walkthrough immediately visible.
          await t.tap(find.byKey(const ValueKey('open-beginner-guide')));
          await t.pumpAndSettle();
          await captureMobile('ui-mobile-guide');
          // Tap Step 1 -> Paper panel with uploaded sheet & workflow card.
          await t.tap(find.byKey(const ValueKey('guide-photo-step-1')));
          await t.pumpAndSettle();
          await captureMobile('ui-mobile-paper');
          // Scroll down slightly to inspect workflow card + transparent PNG hint.
          final scrollable = find
              .descendant(
                of: find.byType(WorkbenchSettings),
                matching: find.byType(Scrollable),
              )
              .first;
          await t.drag(scrollable, const Offset(0, -240));
          await t.pumpAndSettle();
          await captureMobile('ui-mobile-paper-card');
          // Tap Ink shortcut -> Ink panel with plain hint.
          final goInk = find.byKey(const ValueKey('photo-workflow-go-ink'));
          await t.ensureVisible(goInk);
          await t.pumpAndSettle();
          await t.tap(goInk);
          await t.pumpAndSettle();
          await captureMobile('ui-mobile-ink');
          // Open Preview tab -> loaded paper ready hint + Align button.
          await t.tap(find.byKey(const ValueKey('open-preview')));
          await t.pumpAndSettle();
          await captureMobile('ui-mobile-preview');
        } else {
          await t.tap(find.byKey(const ValueKey('open-beginner-guide')));
          await t.pumpAndSettle();
          await t.tap(find.byKey(const ValueKey('guide-photo-step-1')));
          await t.pumpAndSettle();
          final scrollable = find
              .descendant(
                of: find.byType(WorkbenchSettings),
                matching: find.byType(Scrollable),
              )
              .first;
          await t.drag(scrollable, const Offset(0, -220));
          await t.pumpAndSettle();
          await captureMobile('ui-mobile-paper-card');
        }
        await t.pumpWidget(const SizedBox());
      }
    },
    skip: gallery == null,
  );
}
