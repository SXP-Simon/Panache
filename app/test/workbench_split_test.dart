import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/main.dart';
import 'package:handwriting_app/services/appearance_preferences.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  const key = AppearancePreferences.paneWidthKey;
  final divider = find.byKey(const ValueKey('workbench-divider'));
  final editor = find.byKey(const ValueKey('text-editor'));

  Future<void> launch(WidgetTester tester, {String locale = 'zh'}) async {
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(1440, 900);
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final workspace = Workspace()..fonts = ['test.ttf'];
    workspace.settings.font = 'test.ttf';
    addTearDown(workspace.dispose);
    await tester.pumpWidget(
      HandwritingApp(locale: Locale(locale), workspace: workspace),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('拖动放开后记忆，窗口变窄和切换工具不覆盖偏好，双击复位', (tester) async {
    SharedPreferences.setMockInitialValues({});
    final prefs = await SharedPreferences.getInstance();
    await launch(tester);
    final start = tester.getCenter(divider);
    final initialWidth = tester.getSize(editor).width;
    final drag = await tester.startGesture(start);
    await drag.moveBy(const Offset(180, 0));
    await tester.pump();
    expect(tester.getSize(editor).width, closeTo(initialWidth + 180, .01));
    expect(prefs.containsKey(key), isFalse);
    await drag.up();
    await tester.pumpAndSettle();
    final saved = prefs.getDouble(key);
    expect(saved, closeTo(1440 * .29 + 180, .01));
    await tester.tap(find.byKey(const ValueKey('workspace-tool-layout')));
    await tester.pumpAndSettle();
    expect(tester.getCenter(divider).dx, closeTo(start.dx + 180, .01));
    for (final width in [900.0, 720.0, 1440.0]) {
      tester.view.physicalSize = Size(width, 900);
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(divider, width < 900 ? findsNothing : findsOneWidget);
      if (width == 900) expect(tester.getCenter(divider).dx, lessThan(440));
      expect(prefs.getDouble(key), saved);
    }
    expect(tester.getCenter(divider).dx, closeTo(start.dx + 180, .01));
    await tester.tap(divider);
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(divider);
    await tester.pumpAndSettle();
    expect(tester.getCenter(divider), start);
    expect(prefs.containsKey(key), isFalse);
  });

  testWidgets('restored pane has keyboard controls and a minimum width', (
    tester,
  ) async {
    SharedPreferences.setMockInitialValues({key: 330.0});
    await launch(tester, locale: 'en');
    final prefs = await SharedPreferences.getInstance();
    expect(
      find.bySemanticsLabel('Editor and settings pane width'),
      findsOneWidget,
    );
    final x = tester.getCenter(divider).dx;
    await tester.tap(divider);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    expect(tester.getCenter(divider).dx, closeTo(x + 20, .01));
    expect(prefs.getDouble(key), 350.0);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(prefs.containsKey(key), isFalse);
    await tester.drag(divider, const Offset(-600, 0));
    await tester.pumpAndSettle();
    expect(prefs.getDouble(key), 260.0);
  });

  test('a late restore cannot overwrite the latest width or reset', () async {
    SharedPreferences.setMockInitialValues({key: 340.0});
    final delayed = Completer<SharedPreferences>();
    final appearance = AppearancePreferences(open: () => delayed.future);
    addTearDown(appearance.dispose);
    final restoring = appearance.restore();
    appearance.setPaneWidth(460);
    appearance.setPaneWidth(null);
    delayed.complete(await SharedPreferences.getInstance());
    await restoring;
    await appearance.settled;
    expect(appearance.paneWidth, isNull);
    expect((await delayed.future).containsKey(key), isFalse);
  });
}
