import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/widgets/workbench_shell.dart';

void main() {
  Widget shell({
    VoidCallback? onLocale,
    ValueChanged<int>? onDestination,
    Widget Function(bool, double)? workspaceBuilder,
    Locale locale = const Locale('en'),
    Brightness brightness = Brightness.light,
    bool showBadges = false,
  }) => MaterialApp(
    locale: locale,
    theme: ThemeData(brightness: brightness),
    localizationsDelegates: AppLocalizations.localizationsDelegates,
    supportedLocales: AppLocalizations.supportedLocales,
    home: WorkbenchShell(
      destination: 0,
      onDestinationSelected: onDestination ?? (_) {},
      connected: true,
      managedBackend: false,
      locked: false,
      guideUnread: showBadges,
      updateAvailable: showBadges,
      onConnection: () {},
      onToggleLocale: onLocale ?? () {},
      onToggleTheme: () {},
      workspaceBuilder: workspaceBuilder ?? (_, _) => const SizedBox.expand(),
      informationBuilder: () => const SizedBox.expand(),
    ),
  );

  for (final locale in AppLocalizations.supportedLocales) {
    for (final width in [320.0, 900.0, 1100.0, 1600.0]) {
      for (final brightness in Brightness.values) {
        testWidgets('support and settings at $width in $locale $brightness', (
          tester,
        ) async {
          tester.view.physicalSize = Size(width, 800);
          tester.view.devicePixelRatio = 1;
          addTearDown(tester.view.reset);
          final destinations = <int>[];
          final workspace = find.byKey(
            const ValueKey('support-test-workspace'),
          );
          await tester.pumpWidget(
            shell(
              locale: locale,
              brightness: brightness,
              showBadges: true,
              onDestination: destinations.add,
              workspaceBuilder: (_, _) => const SizedBox.expand(
                key: ValueKey('support-test-workspace'),
              ),
            ),
          );
          final originalWorkspace = tester.element(workspace);
          final l = AppLocalizations.of(originalWorkspace)!;
          final appBar = find.byType(AppBar);
          final support = find.byKey(const ValueKey('open-support-author'));
          final settings = find.byKey(const ValueKey('app-preferences'));
          final heart = find.descendant(
            of: support,
            matching: find.byIcon(Icons.favorite),
          );
          expect(
            tester.widget<Icon>(heart).color,
            brightness == Brightness.dark
                ? const Color(0xffff8db7)
                : const Color(0xffe3397a),
          );
          expect(find.byTooltip(l.supportAuthor), findsOneWidget);
          expect(find.byTooltip(l.appPreferences), findsOneWidget);
          expect(
            tester.getCenter(support).dx,
            lessThan(tester.getCenter(settings).dx),
          );
          expect(
            find.descendant(
              of: settings,
              matching: find.byIcon(Icons.settings_outlined),
            ),
            findsOneWidget,
          );
          expect(
            find.descendant(of: appBar, matching: find.text(l.appPreferences)),
            findsNothing,
          );
          if (width < 900) {
            expect(tester.widget(support), isA<IconButton>());
            expect(
              find.descendant(of: appBar, matching: find.byType(IconButton)),
              findsNWidgets(2),
            );
            expect(find.text(l.supportAuthor), findsNothing);
            final badge = find.descendant(
              of: settings,
              matching: find.byType(Badge),
            );
            expect(tester.widget<Badge>(badge).isLabelVisible, isTrue);
          } else {
            final guide = find.byKey(const ValueKey('open-guide'));
            expect(tester.widget(support), isA<TextButton>());
            expect(find.text(l.supportAuthor), findsOneWidget);
            expect(
              tester.getCenter(support).dx,
              lessThan(tester.getCenter(guide).dx),
            );
            if (width >= 1100) {
              final tendrils = find.byKey(const ValueKey('workbench-tendrils'));
              final project = find.byKey(const ValueKey('project-source-link'));
              if (width == 1600) {
                expect(tester.getSize(tendrils).width, greaterThan(0));
              }
              expect(
                tester.getTopLeft(tendrils).dx,
                greaterThanOrEqualTo(tester.getTopRight(project).dx),
              );
              expect(
                tester.getTopRight(tendrils).dx,
                lessThanOrEqualTo(tester.getTopLeft(support).dx),
              );
            }
            final info = find.byTooltip(l.about);
            expect(
              tester.getCenter(info).dx,
              lessThan(tester.getCenter(settings).dx),
            );
            final badge = find.descendant(
              of: info,
              matching: find.byType(Badge),
            );
            expect(tester.widget<Badge>(badge).isLabelVisible, isTrue);
          }

          await tester.tap(support);
          await tester.pumpAndSettle();
          final dialog = find.byType(AlertDialog);
          expect(
            find.descendant(of: dialog, matching: find.text(l.supportAuthor)),
            findsOneWidget,
          );
          expect(find.text(l.wechatTipHint), findsOneWidget);
          await tester.tap(find.widgetWithText(TextButton, l.close));
          await tester.pumpAndSettle();
          expect(dialog, findsNothing);
          expect(tester.element(workspace), same(originalWorkspace));
          expect(destinations, isEmpty);

          await tester.tap(settings);
          await tester.pumpAndSettle();
          expect(
            find.byKey(const ValueKey('app-settings-list')),
            findsOneWidget,
          );
          expect(destinations, isEmpty);
          expect(tester.takeException(), isNull);
        });
      }
    }
  }

  for (final width in [320.0, 375.0, 1280.0]) {
    testWidgets('repository link stays accessible at $width px', (
      tester,
    ) async {
      tester.view.physicalSize = Size(width, 800);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      String? openedUrl;
      const channel = MethodChannel('plugins.flutter.io/url_launcher');
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
        call,
      ) async {
        if (call.method == 'launch') {
          openedUrl =
              (call.arguments as Map<Object?, Object?>)['url'] as String;
        }
        return true;
      });
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          channel,
          null,
        ),
      );
      await tester.pumpWidget(shell());
      if (width < 900) {
        expect(find.byType(AppBar), findsOneWidget);
        await tester.tap(find.byKey(const ValueKey('app-preferences')));
        await tester.pumpAndSettle();
      }
      final link = find.byKey(const ValueKey('project-source-link'));
      if (width < 900) {
        final scrollable = find.descendant(
          of: find.byKey(const ValueKey('app-settings-list')),
          matching: find.byType(Scrollable),
        );
        await tester.scrollUntilVisible(link, 160, scrollable: scrollable);
        await tester.pumpAndSettle();
      }
      expect(link, findsOneWidget);
      expect(find.byKey(const ValueKey('panache-brand-mark')), findsNothing);
      expect(find.text('SXP-Simon/Panache'), findsOneWidget);

      await tester.ensureVisible(link);
      await tester.pumpAndSettle();
      await tester.tap(link);
      await tester.pumpAndSettle();
      expect(openedUrl, 'https://github.com/SXP-Simon/Panache');
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('mobile preferences expose named actions and return callbacks', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(375, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    var localeCalls = 0;
    await tester.pumpWidget(shell(onLocale: () => localeCalls++));
    await tester.tap(find.byKey(const ValueKey('app-preferences')));
    await tester.pumpAndSettle();
    final context = tester.element(find.byType(WorkbenchShell));
    final l = AppLocalizations.of(context)!;
    final language = find.widgetWithText(ListTile, l.language);
    expect(language, findsOneWidget);
    expect(find.widgetWithText(ListTile, l.theme), findsOneWidget);
    expect(find.widgetWithText(ListTile, l.connection), findsOneWidget);
    await tester.tap(language);
    await tester.pumpAndSettle();
    expect(localeCalls, 1);
    expect(find.byType(BottomSheet), findsNothing);
  });

  for (final width in [899.0, 900.0, 1099.0, 1100.0]) {
    testWidgets('keyboard and navigation actions at width ${width.toInt()}', (
      tester,
    ) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = Size(width, 800);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetViewInsets);
      tester.view.padding = const FakeViewPadding(left: 25, right: 25);
      addTearDown(tester.view.resetPadding);
      bool? bodyWide;
      final focus = FocusNode();
      addTearDown(focus.dispose);
      await tester.pumpWidget(
        shell(
          workspaceBuilder: (wide, _) {
            bodyWide = wide;
            return TextField(focusNode: focus);
          },
        ),
      );
      final labels = AppLocalizations.of(
        tester.element(find.byType(WorkbenchShell)),
      )!;
      expect(bodyWide, width - 50 >= 900);
      expect(
        find.byKey(const ValueKey('open-guide')),
        width >= 900 ? findsOneWidget : findsNothing,
      );
      expect(
        find.byTooltip(labels.language),
        width >= 1100 ? findsOneWidget : findsNothing,
      );
      expect(find.byIcon(Icons.keyboard_hide_outlined), findsNothing);
      await tester.tap(find.byType(TextField));
      tester.view.viewInsets = const FakeViewPadding(bottom: 200);
      await tester.pumpAndSettle();
      expect(focus.hasFocus, isTrue);
      if (width >= 1100) {
        expect(find.byIcon(Icons.keyboard_hide_outlined), findsNothing);
      } else {
        final button = find.widgetWithIcon(
          width < 900 ? FloatingActionButton : TextButton,
          Icons.keyboard_hide_outlined,
        );
        expect(button, findsOneWidget);
        await tester.tap(button);
        await tester.pumpAndSettle();
        expect(focus.hasFocus, isFalse);
      }
    });
  }
}
