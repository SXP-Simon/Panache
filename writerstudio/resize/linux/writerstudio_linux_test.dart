import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:handwriting_app/main.dart' as app;
import 'package:handwriting_app/models/writerstudio_project.dart';
import 'package:handwriting_app/screens/dialogs/writerstudio_dialog.dart';
import 'package:handwriting_app/services/desktop_backend.dart';
import 'package:handwriting_app/widgets/writerstudio_preview.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets('Linux desktop real sidecar to plotter preview and GTK Save As', (
    tester,
  ) async {
    final root = Platform.environment['PANACHE_GTK_CHECK']!;
    expect(Platform.isLinux, isTrue);
    expect(Platform.environment['HOME'], '$root/home');
    expect(Platform.environment['XDG_DATA_HOME'], '$root/data');
    expect(
      Platform.resolvedExecutable,
      '$root/app/build/linux/x64/debug/bundle/handwriting_app',
    );
    // The debug build creates a new bundle on every invocation.
    final backend = Link(
      '${File(Platform.resolvedExecutable).parent.path}/backend',
    );
    await backend.create('$root/backend');
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool('panache.updates.autoCheck', false);
    Finder k(String name) => find.byKey(ValueKey(name));
    Future<void> pump(int ms) async {
      for (int i = 0; i < ms; i += 100) {
        await tester.pump(const Duration(milliseconds: 100));
      }
    }

    Future<void> waitFor(
      bool Function() condition,
      String what, {
      int seconds = 60,
    }) async {
      final cutoff = DateTime.now().add(Duration(seconds: seconds));
      while (!condition()) {
        if (DateTime.now().isAfter(cutoff)) {
          final notices = tester
              .widgetList<Text>(k('plot-message'))
              .map((t) => t.data);
          throw StateError('Timeout waiting for $what. Notices: $notices');
        }
        await pump(100);
      }
    }

    Future<void> gtk(String command) async {
      final result = await Process.run('bash', [
        '$root/gtk-window.sh',
        command,
        pid.toString(),
      ]);
      expect(result.exitCode, 0, reason: '$command: ${result.stderr}');
    }

    Future<void> tap(String name) async {
      final element = k(name);
      expect(element, findsOneWidget);
      await tester.ensureVisible(element);
      await pump(180);
      expect(element.hitTestable(), findsOneWidget, reason: 'Tap $name');
      await tester.tap(element);
      await pump(350);
    }

    app.main();
    await waitFor(
      () => find.byType(app.HandwritingApp).evaluate().isNotEmpty,
      'desktop startup',
    );
    final w = tester
        .widget<app.HandwritingApp>(find.byType(app.HandwritingApp))
        .workspace!;
    expect(DesktopBackend.activePid, isNotNull);
    expect(w.connected, isTrue);
    expect(w.supportsWriterStudio, isTrue);
    expect(w.fonts, contains('霞鹜文楷.ttf'));
    debugPrint(
      'LINUX_VERIFY desktop sidecar connected with a plotter-capable engine',
    );
    await gtk('enlarge');
    await pump(550);
    w.settings
      ..font = '霞鹜文楷.ttf'
      ..fullPreview = true
      ..handDrawnTables = true
      ..latinFont = 'kalam'
      ..latinDigits = true;
    w.settings.values.addAll({
      'width': '740',
      'height': '1050',
      'font_size': '44',
      'line_spacing': '78',
      'left_margin': '76',
      'right_margin': '60',
      'top_margin': '80',
      'bottom_margin': '60',
      'strikethrough_probability': '0',
    });
    const draft =
        '伏安法测电阻  Lab 01\n\n实验目的\n测量定值电阻的阻值。\n\n实验原理\nR=(U)/(I)\n\n改变电压，记录电流。\n每次读数后断开开关。\n---\n实验记录  Lab 02\n\n⟦ U / V | I / A ; ── ; 1.5 | 0.15 ; ── ; 3.0 | 0.30 ⟧\n\n实验结论\n电压与电流成正比。\nR=10 Ω';
    await tester.enterText(k('text-editor'), draft);
    FocusManager.instance.primaryFocus?.unfocus();
    await pump(500);
    expect(w.text, draft);
    expect(k('export-pdf'), findsOneWidget);
    expect(k('export-zip'), findsOneWidget);
    expect(k('export-writerstudio'), findsOneWidget);
    await tap('generate-preview');
    await waitFor(
      () => !w.busy && (w.pages.isNotEmpty || w.error.isNotEmpty),
      'normal two-page preview',
    );
    expect(w.error, isEmpty);
    expect(w.pages, hasLength(2));
    final previewId = w.previewTaskId;
    await pump(650);
    await gtk('workbench');
    debugPrint(
      'LINUX_VERIFY preview has ${w.pages.length} pages, export controls present',
    );
    await tap('export-writerstudio');
    await waitFor(
      () =>
          k('plot-canvas').evaluate().isNotEmpty ||
          k('plot-message').evaluate().isNotEmpty,
      'real plotter preview',
    );
    expect(k('plot-message'), findsNothing, reason: w.error);
    final initial = tester
        .widget<WriterStudioPreview>(find.byType(WriterStudioPreview))
        .project;
    expect(initial.pages.single.number, 1);
    expect(initial.pages.single.widthMm, 210);
    expect(initial.pages.single.strokes, isNotEmpty);
    await pump(500);
    await gtk('plot-single');
    await tap('plot-paper-A5');
    expect(k('plot-save'), findsNothing);
    await tap('plot-range-true');
    await tap('plot-compensation-light');
    await tap('plot-refresh');
    await waitFor(
      () =>
          k('plot-next').evaluate().isNotEmpty ||
          k('plot-message').evaluate().isNotEmpty,
      'A5 plotter preview',
    );
    expect(k('plot-message'), findsNothing, reason: w.error);
    final multi = tester
        .widget<WriterStudioPreview>(find.byType(WriterStudioPreview))
        .project;
    expect(multi.pages, hasLength(2));
    for (final p in multi.pages) {
      expect(p.widthMm, 148);
      expect(p.heightMm, 210);
      expect(p.strokeKinds, hasLength(p.strokes.length));
      expect(p.penDownMm, greaterThan(0));
      expect(p.nearEdge, isFalse);
      debugPrint(
        'LINUX_VERIFY page=${p.number} dimensions=${p.widthMm}x${p.heightMm} strokes=${p.strokes.length} native=${p.nativeStrokes} extra=${p.extraStrokes} down_mm=${p.penDownMm} up_mm=${p.penUpMm}',
      );
    }
    expect(multi.pages.last.nativeStrokes, greaterThanOrEqualTo(7));
    await tap('plot-next');
    expect(find.text('2 / 2'), findsOneWidget);
    await gtk('plot-multi');
    await tap('plot-kinds');
    expect(k('plot-legend'), findsOneWidget);
    expect(tester.widget<FilterChip>(k('plot-kinds')).selected, isTrue);
    await gtk('plot-kinds');
    await tap('plot-travel');
    await tap('plot-zoom-in');

    // Compare the point on the paper, in millimetres relative to the sheet centre.
    // The painter fits the sheet within a 12-pixel inset on each side.
    final canvas = k('plot-canvas');
    Offset pointOnPaper() {
      final page = multi.pages.last;
      final bounds = tester.getSize(canvas);
      final center = bounds.center(Offset.zero);
      final transform = tester
          .widget<InteractiveViewer>(canvas)
          .transformationController!;
      final scale = math.min(
        (bounds.width - 24) / page.widthMm,
        (bounds.height - 24) / page.heightMm,
      );
      return (transform.toScene(center) - center) / scale;
    }

    final drag = await tester.startGesture(tester.getCenter(canvas));
    await drag.moveBy(const Offset(30, 8));
    await pump(100);
    await drag.moveBy(const Offset(24, 22));
    await pump(350);
    await drag.up();
    await pump(600);
    final focus = pointOnPaper();
    expect(focus.distance, greaterThan(1));

    void checkSheet() {
      expect(find.text('2 / 2'), findsOneWidget);
      expect(find.text('160%'), findsOneWidget);
      final errorMm = (pointOnPaper() - focus).distance;
      expect(
        errorMm,
        lessThan(.01),
        reason: 'The inspected point on the paper moved',
      );
      debugPrint(
        'LINUX_VERIFY viewport=${tester.view.physicalSize} focus_error_mm=$errorMm',
      );
      expect(tester.widget<FilterChip>(k('plot-travel')).selected, isTrue);
      expect(tester.widget<FilterChip>(k('plot-kinds')).selected, isTrue);
      expect(k('plot-legend'), findsOneWidget);
      expect(k('plot-save').hitTestable(), findsOneWidget);
      expect(
        tester
            .widget<WriterStudioPreview>(find.byType(WriterStudioPreview))
            .project,
        same(multi),
      );
    }

    checkSheet();
    await gtk('plot-travel');
    for (final size in ['standard', 'compact', 'enlarge']) {
      await gtk(size);
      await pump(600);
      checkSheet();
      if (size == 'standard') {
        await gtk('plot-standard');
      }
      if (size == 'compact') {
        await gtk('plot-compact');
        await tap('plot-open-settings');
        expect(k('plot-pen'), findsOneWidget);
        await tap('plot-return');
        checkSheet();
      }
    }
    debugPrint(
      'LINUX_VERIFY page, zoom, travel and stroke colors persisted across layout changes',
    );
    await tap('plot-fit');
    expect(find.text('100%'), findsOneWidget);
    await tap('plot-travel');
    await tap('plot-save');
    await gtk('save-cancel');
    await pump(550);
    expect(k('plot-save'), findsOneWidget);
    expect(
      tester
          .widget<WriterStudioPreview>(find.byType(WriterStudioPreview))
          .project,
      same(multi),
    );
    const fileName = 'Panache.wsproj';
    final output = File('$root/output/$fileName');
    expect(output.existsSync(), isFalse);
    await tap('plot-save');
    await gtk('save-default');
    await waitFor(
      () =>
          output.existsSync() &&
          find.byType(WriterStudioDialog).evaluate().isEmpty,
      'GTK save result',
      seconds: 20,
    );
    final bytes = await output.readAsBytes();
    final support = '$root/data';
    final results =
        Directory('$support/io.github.sxpsimon.handwriting/results')
            .listSync()
            .whereType<File>()
            .where((f) => f.path.endsWith('.wsproj'))
            .toList()
          ..sort(
            (a, b) => b.lastModifiedSync().compareTo(a.lastModifiedSync()),
          );
    expect(
      results,
      hasLength(2),
      reason: 'Single page and full document render only once each',
    );
    expect(
      listEquals(bytes, await results.first.readAsBytes()),
      isTrue,
      reason: 'Saved file must be byte-identical to sidecar output',
    );
    debugPrint(
      'LINUX_VERIFY default filename Panache.wsproj, full file byte-for-byte equal to latest server response',
    );
    expect(jsonDecode(utf8.decode(bytes))['format'], 'writerstudio-project');
    final saved = await WriterStudioProject.read(bytes, (
      widthMm: 148.0,
      penMm: 0.35,
      compensation: 'light',
      mode: 'hybrid',
      page: null,
    ));
    expect(saved.pages, hasLength(2));
    for (var i = 0; i < saved.pages.length; i++) {
      final before = multi.pages[i], after = saved.pages[i];
      expect(before.strokes.length, after.strokes.length);
      expect(listEquals(before.strokeKinds, after.strokeKinds), isTrue);
      for (var n = 0; n < before.strokes.length; n++) {
        expect(listEquals(before.strokes[n], after.strokes[n]), isTrue);
      }
    }
    expect(w.previewTaskId, previewId);
    expect(w.text, draft);
    expect(tester.takeException(), isNull);
    debugPrint(
      'LINUX_VERIFY GTK cancel/retry saved $fileName (${bytes.length} bytes), every stroke equals preview',
    );
    await tester.pumpWidget(const SizedBox.shrink());
    await waitFor(() => DesktopBackend.activePid == null, 'sidecar shutdown');
    debugPrint('LINUX_VERIFY sidecar stopped');
  }, timeout: const Timeout(Duration(minutes: 5)));
}
