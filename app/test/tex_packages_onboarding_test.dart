import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/main.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'workspace_test.dart' show ControlledApi, MemoryStorage;

void main() {
  for (final size in [const Size(360, 800), const Size(1280, 860)]) {
    for (final language in ['zh', 'en']) {
      for (final brightness in Brightness.values) {
        testWidgets('TeX onboarding at $size in $language, $brightness', (
          t,
        ) async {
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
            final button = keyed(key);
            await t.ensureVisible(button);
            await t.pumpAndSettle();
            await t.tap(button);
            await t.pumpAndSettle();
          }

          Future<void> closeDialog() async {
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
            expect(find.byType(Dialog), findsNothing);
          }

          final banner = keyed('home-tex-packages-hint');
          final context = t.element(banner);
          final l = AppLocalizations.of(context)!;
          expect(Theme.of(context).brightness, brightness);
          expect(l.localeName, language);
          expect(
            find.descendant(
              of: banner,
              matching: find.text(l.homeTexPackagesBanner(10)),
            ),
            findsOneWidget,
          );
          await tap('home-open-tex-packages');
          expect(t.widget<TabBar>(find.byType(TabBar)).controller!.index, 0);
          await closeDialog();
          await tap('home-open-tex-guide');
          expect(find.text(l.texGuideTitle), findsOneWidget);
          await closeDialog();

          await tap('open-beginner-guide');
          final card = keyed('guide-tex-packages-card');
          expect(
            find.descendant(
              of: card,
              matching: find.text(l.guideTexPackagesCount(10)),
            ),
            findsOneWidget,
          );
          await tap('guide-open-tex-guide');
          expect(find.text(l.texGuideTitle), findsOneWidget);
          await closeDialog();
          await tap('guide-open-tex-packages');
          expect(t.widget<TabBar>(find.byType(TabBar)).controller!.index, 0);
          await closeDialog();
          await tap('open-beginner-guide');
          await tap('guide-open-tex-playground');
          expect(t.widget<TabBar>(find.byType(TabBar)).controller!.index, 2);
          expect(keyed('tex-playground-input'), findsOneWidget);
          await closeDialog();
          expect(keyed('text-editor'), findsOneWidget);
          expect(keyed('beginner-guide'), findsNothing);
          expect(t.takeException(), isNull);
        });
      }
    }
  }
}
