import 'dart:ui' show PointerDeviceKind;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/app_notice.dart';

final _card = find.byKey(const ValueKey('app-notice'));
final _close = find.byKey(const ValueKey('notice-close'));
final _action = find.byKey(const ValueKey('notice-action'));

Future<BuildContext> _open(WidgetTester tester, {VoidCallback? onTap}) async {
  await tester.pumpWidget(
    MaterialApp(
      theme: handwritingTheme(Brightness.dark),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      home: Scaffold(
        body: TextButton(onPressed: onTap, child: const Text('Other control')),
      ),
    ),
  );
  return tester.element(find.byType(Scaffold));
}

void main() {
  testWidgets('outside taps dismiss and other controls work on the first tap', (
    t,
  ) async {
    var taps = 0;
    final context = await _open(t, onTap: () => taps++);
    AppNotice.show(context, 'Saved');
    await t.pumpAndSettle();
    await t.tapAt(const Offset(360, 240));
    await t.pumpAndSettle();
    expect(_card, findsNothing);
    expect(taps, 0);

    AppNotice.show(context, 'Copied', kind: NoticeKind.success);
    await t.pumpAndSettle();
    await t.tap(find.text('Other control'));
    await t.pumpAndSettle();
    expect(_card, findsNothing);
    expect(taps, 1);
  });

  testWidgets('only the action undoes, and its follow-up stays visible', (
    t,
  ) async {
    final context = await _open(t);
    var undone = 0;
    Future<void> show() async {
      AppNotice.show(
        context,
        'Updated',
        kind: NoticeKind.success,
        action: (
          icon: Icons.undo,
          label: 'Undo',
          onPressed: () {
            undone++;
            AppNotice.show(context, 'Restored');
          },
        ),
      );
      await t.pumpAndSettle();
    }

    await show();
    expect(
      find.byTooltip(MaterialLocalizations.of(context).closeButtonTooltip),
      findsOneWidget,
    );
    await t.tap(_close);
    await t.pumpAndSettle();
    expect(_card, findsNothing);

    await show();
    await t.tapAt(const Offset(8, 240));
    await t.pumpAndSettle();
    expect(_card, findsNothing);

    await show();
    await t.drag(_card, const Offset(0, 150));
    await t.pumpAndSettle();
    expect(_card, findsNothing);

    await show();
    await t.pump(const Duration(seconds: 5));
    expect(_action.hitTestable(), findsOneWidget);
    await t.pump(const Duration(seconds: 2));
    await t.pumpAndSettle();
    expect(_card, findsNothing);
    expect(undone, 0);

    await show();
    await t.tap(find.text('Updated'));
    await t.pumpAndSettle();
    await t.tap(_action);
    await t.pumpAndSettle();
    expect(undone, 1);
    expect(find.text('Restored'), findsOneWidget);
    expect(_action, findsNothing);
    await t.pump(const Duration(seconds: 4));
    await t.pumpAndSettle();
    expect(_card, findsNothing);
  });

  testWidgets('new messages replace old ones, even during dismissal', (
    t,
  ) async {
    final context = await _open(t);
    AppNotice.show(context, 'First');
    await t.pumpAndSettle();
    await t.pump(const Duration(seconds: 3));
    await t.tap(_close);
    AppNotice.show(context, 'Second');
    AppNotice.show(context, 'Latest', kind: NoticeKind.error);
    await t.pumpAndSettle();
    await t.pump(const Duration(seconds: 2));
    expect(_card, findsOneWidget);
    expect(find.text('Latest'), findsOneWidget);
    expect(find.text('First'), findsNothing);
    expect(find.text('Second'), findsNothing);
    await t.pump(const Duration(seconds: 5));
    await t.pumpAndSettle();
    expect(_card, findsNothing);
  });

  testWidgets('holding or hovering pauses expiry until interaction ends', (
    t,
  ) async {
    final context = await _open(t);
    AppNotice.show(context, 'Saved');
    await t.pumpAndSettle();
    final touch = await t.startGesture(t.getCenter(find.text('Saved')));
    await t.pump(const Duration(seconds: 8));
    expect(_close.hitTestable(), findsOneWidget);
    await touch.up();

    final mouse = await t.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: t.getCenter(_card));
    await t.pump(const Duration(seconds: 8));
    expect(_close.hitTestable(), findsOneWidget);
    await mouse.moveTo(Offset.zero);
    await t.pump(const Duration(seconds: 4));
    await t.pumpAndSettle();
    expect(_card, findsNothing);
    await mouse.removePointer();
  });

  testWidgets('dialog notices clear the keyboard and keep paths selectable', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(320, 600);
    t.view.viewInsets = const FakeViewPadding(bottom: 240);
    addTearDown(t.view.reset);
    final context = await _open(t);
    showDialog<void>(
      context: context,
      builder: (dialog) => AlertDialog(
        content: TextButton(
          onPressed: () => AppNotice.show(
            dialog,
            'Open this folder: /a/long/path/to/your/fonts/',
            kind: NoticeKind.error,
            selectable: true,
          ),
          child: const Text('Open'),
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('Open'));
    await t.pumpAndSettle();
    expect(find.byType(SelectableText).hitTestable(), findsOneWidget);
    expect(t.getBottomLeft(_card).dy, lessThan(360));
    await t.tap(find.byType(SelectableText));
    await t.pumpAndSettle();
    await t.pump(const Duration(seconds: 8));
    expect(_close.hitTestable(), findsOneWidget);
    await t.tap(_close);
    await t.pumpAndSettle();
    expect(find.byType(AlertDialog), findsOneWidget);
    expect(_card, findsNothing);

    await t.tap(find.text('Open'));
    await t.pumpAndSettle();
    expect(_card, findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
    expect(_card, findsNothing);
  });

  testWidgets('long messages leave both controls above a tall mobile bar', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(320, 740);
    t.view.padding = const FakeViewPadding(bottom: 24);
    t.platformDispatcher.textScaleFactorTestValue = 2.0;
    addTearDown(t.view.reset);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    const bar = ValueKey('bar');
    await t.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => Scaffold(
            bottomNavigationBar: CompositedTransformTarget(
              key: bar,
              link: AppNotice.anchorOf(context),
              child: const SizedBox(height: 132),
            ),
          ),
        ),
      ),
    );
    final context = t.element(find.byType(Scaffold));
    AppNotice.show(
      context,
      'Applied “English essay draft”',
      detail: 'Line alignment and paper size unchanged',
      action: (icon: Icons.undo, label: 'Undo', onPressed: () {}),
    );
    await t.pumpAndSettle();
    expect(
      t.getBottomLeft(_card).dy,
      lessThan(t.getTopLeft(find.byKey(bar)).dy),
    );
    expect(_action.hitTestable(), findsOneWidget);
    expect(_close.hitTestable(), findsOneWidget);
    expect(t.getSize(_close).shortestSide, greaterThanOrEqualTo(48));
    await t.tap(_action);
    await t.pumpAndSettle();
    expect(_card, findsNothing);
  });

  testWidgets('actions adapt to long labels and a landscape keyboard', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(360, 640);
    t.view.padding = const FakeViewPadding(top: 24);
    addTearDown(t.view.reset);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    final context = await _open(t);
    void show(String label) => AppNotice.show(
      context,
      'Settings changed',
      action: (icon: Icons.undo, label: label, onPressed: () {}),
    );

    show('Restore all settings');
    await t.pumpAndSettle();
    expect(_action.hitTestable(), findsOneWidget);
    expect(_close.hitTestable(), findsOneWidget);

    t.view.physicalSize = const Size(640, 320);
    t.view.viewInsets = const FakeViewPadding(bottom: 204);
    t.platformDispatcher.textScaleFactorTestValue = 2;
    show('Undo');
    await t.pumpAndSettle();
    expect(t.getRect(_card).top, greaterThanOrEqualTo(24));
    expect(t.getRect(_card).bottom, lessThanOrEqualTo(320 - 204));
    expect(_action.hitTestable(), findsOneWidget);
    expect(_close.hitTestable(), findsOneWidget);
    await t.tap(_close);
    await t.pumpAndSettle();
    expect(_card, findsNothing);
  });

  testWidgets(
    'accessible navigation preserves the action with motion disabled',
    (t) async {
      t.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(
            accessibleNavigation: true,
            disableAnimations: true,
          );
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      final context = await _open(t);
      AppNotice.show(
        context,
        'Applied',
        action: (icon: Icons.undo, label: 'Undo', onPressed: () {}),
      );
      await t.pump();
      await t.pump(const Duration(seconds: 30));
      expect(_action.hitTestable(), findsOneWidget);
      await t.tap(_close);
      await t.pump();
      expect(_card, findsNothing);
    },
  );
}
