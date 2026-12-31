import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/writerstudio_project.dart';
import 'package:handwriting_app/screens/dialogs/writerstudio_dialog.dart';
import 'package:handwriting_app/screens/workbench.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/workbench_layout.dart';
import 'package:http/http.dart' as http;

import 'support/writerstudio_sample.dart';

class _PlotWorkspace extends Workspace {
  _PlotWorkspace() {
    api.supportsWriterStudio = true;
    text = '伏安法测电阻   Lab 01';
    fonts = ['test.ttf'];
    settings.font = fonts.first;
  }

  final requests = <WriterStudioRequest>[];
  Uint8List Function(WriterStudioRequest) buildFile = projectBytes;
  Uint8List? received, saved, savedSvg;
  int? savedSvgPage;
  final savedExtra = <(String ext, String name, Uint8List bytes)>[];
  Completer<void>? gate;
  String? failure;
  @override
  Future<void> cancel() async {
    phase = 'cancelled';
    gate?.complete();
    gate = null;
  }

  @override
  Future<Uint8List?> generateWriterStudio({
    required double widthMm,
    required double penMm,
    required String compensation,
    required String mode,
    int? page,
  }) async {
    final request = (
      widthMm: widthMm,
      penMm: penMm,
      compensation: compensation,
      mode: mode,
      page: page,
    );
    requests.add(request);
    error = '';
    if (failure != null) {
      error = '第 2 页：本页没有可书写的墨迹';
      generation.errorCode = failure;
      emit();
      return null;
    }
    if (gate != null) {
      busy = true;
      emit();
      await gate!.future;
      busy = false;
      if (phase == 'cancelled') return null;
    }
    return received = buildFile(request);
  }
}

class _PendingPlotApi extends HandwritingApi {
  _PendingPlotApi() : super('http://example.invalid');

  final gate = Completer<String>();

  @override
  Future<dynamic> getJson(String path) async {
    if (path == '/api/fonts_info') return ['test.ttf'];
    return {
      'version': 'test',
      'capabilities': {
        'writerstudio': true,
        'fine_edit': true,
        'preview_page': true,
        'export_blur': true,
        'task_cancellation': true,
      },
    };
  }

  @override
  Future<String> submit(
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) => gate.future;

  @override
  Future<Map<String, dynamic>> status(String id) async => {
    'task_status': 'completed',
    'pages_completed': 1,
  };

  @override
  Future<http.Response> result(String id) async => http.Response.bytes(
    projectBytes((
      widthMm: 210,
      penMm: 0.35,
      compensation: 'off',
      mode: 'hybrid',
      page: 1,
    )),
    200,
  );
}

Uint8List _taggedBytes(WriterStudioRequest request) {
  final file = jsonDecode(utf8.decode(projectBytes(request)));
  for (final page in file['metadata']['panache']['pages']) {
    page['stroke_kinds'] = 'CN';
  }
  return utf8.encode(jsonEncode(file));
}

// A one-to-one byte mapping preserves both the save arguments and UTF-8 payload.
String _packetText(ByteData packet) => latin1.decode(
  packet.buffer.asUint8List(packet.offsetInBytes, packet.lengthInBytes),
);

List<String> _captureClipboard(WidgetTester t) {
  final messenger = t.binding.defaultBinaryMessenger;
  final copied = <String>[];
  messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
    if (call.method == 'Clipboard.setData') {
      copied.add(call.arguments['text']);
    }
    return null;
  });
  addTearDown(
    () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
  );
  return copied;
}

Finder _key(String key) => find.byKey(ValueKey(key));
Future<void> _tap(WidgetTester t, String key) async {
  await t.ensureVisible(_key(key));
  await t.pumpAndSettle();
  await t.tap(_key(key));
  await t.pumpAndSettle();
}

Future<_PlotWorkspace> _open(
  WidgetTester t, {
  Size size = const Size(1270, 860),
  String language = 'zh',
  bool dark = false,
  double textScale = 1,
  GlobalKey? capture,
  bool workbench = false,
  void Function(_PlotWorkspace)? configure,
}) async {
  final w = _PlotWorkspace();
  configure?.call(w);
  addTearDown(w.dispose);
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = size;
  t.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.pumpWidget(
    MaterialApp(
      theme: handwritingTheme(dark ? Brightness.dark : Brightness.light),
      locale: Locale(language),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      builder: (_, child) => RepaintBoundary(key: capture, child: child),
      home: workbench
          ? Workbench(workspace: w, toggleLocale: () {}, toggleTheme: () {})
          : Builder(
              builder: (context) => Scaffold(
                body: TextButton(
                  key: const ValueKey('open'),
                  onPressed: () => showDialog<String>(
                    context: context,
                    builder: (_) => WriterStudioDialog(
                      workspace: w,
                      save: (bytes) async {
                        w.saved = bytes;
                        return 'Panache.wsproj';
                      },
                      saveSvg: (bytes, page) async {
                        w.savedSvg = bytes;
                        w.savedSvgPage = page;
                        return 'Panache-p$page.svg';
                      },
                      saveExtra: (bytes, ext, name) async {
                        w.savedExtra.add((ext, name, bytes));
                        return '/tmp/$name.$ext';
                      },
                    ),
                  ),
                  child: const Text('Open'),
                ),
              ),
            ),
    ),
  );
  await t.pumpAndSettle();
  if (!workbench) {
    await t.tap(_key('open'));
    await t.pump();
    if (w.gate == null) await t.pumpAndSettle();
  }
  return w;
}

void main() {
  for (final width in [390.0, 1270.0]) {
    testWidgets('export joins PDF and ZIP in the workbench at $width', (
      t,
    ) async {
      final w = await _open(t, size: Size(width, 850), workbench: true);
      if (width < 900) {
        await _tap(t, 'open-preview');
        await _tap(t, 'open-export');
      }
      expect(_key('export-pdf'), findsOneWidget);
      expect(_key('export-zip'), findsOneWidget);
      await _tap(t, 'export-writerstudio');
      expect(_key('plot-canvas'), findsOneWidget);
      expect(w.requests.single, testPlot);
      await _tap(t, 'plot-close');
      expect(find.byType(WriterStudioDialog), findsNothing);
      expect(w.text, '伏安法测电阻   Lab 01');
    });
  }

  testWidgets('older engines still offer PDF and ZIP only', (t) async {
    await _open(
      t,
      workbench: true,
      configure: (w) => w.api.supportsWriterStudio = false,
    );
    expect(_key('export-pdf'), findsOneWidget);
    expect(_key('export-zip'), findsOneWidget);
    expect(_key('export-writerstudio'), findsNothing);
  });

  testWidgets(
    'preview, zoom, inspect pen lifts and save identical project bytes',
    (t) async {
      final w = await _open(t);
      expect(w.requests.single, testPlot);
      expect(find.text('落笔 12 mm'), findsOneWidget);
      expect(find.text('空程 3 mm'), findsOneWidget);
      await _tap(t, 'plot-zoom-in');
      expect(find.text('160%'), findsOneWidget);
      await _tap(t, 'plot-fit');
      expect(find.text('100%'), findsOneWidget);
      await _tap(t, 'plot-travel');
      await _tap(t, 'plot-save');
      expect(w.requests, hasLength(1));
      expect(w.saved, same(w.received));
      expect(find.byType(WriterStudioDialog), findsNothing);
    },
  );

  testWidgets('refresh on change and flip through a multi-page file locally', (
    t,
  ) async {
    final w = await _open(t, size: const Size(375, 814), language: 'en');
    await _tap(t, 'plot-open-settings');
    await t.enterText(_key('plot-pen'), '0,5');
    await _tap(t, 'plot-paper-A5');
    await _tap(t, 'plot-range-true');
    await _tap(t, 'plot-mode-centerline');
    await _tap(t, 'plot-compensation-pressure');
    expect(_key('plot-save'), findsNothing);
    await _tap(t, 'plot-refresh');
    expect(w.requests.last, (
      widthMm: 148.0,
      penMm: .5,
      mode: 'centerline',
      compensation: 'pressure',
      page: null,
    ));
    expect(find.text('1 / 2'), findsOneWidget);
    await _tap(t, 'plot-next');
    expect(find.text('2 / 2'), findsOneWidget);
    await _tap(t, 'plot-open-settings');
    await _tap(t, 'plot-return');
    expect(find.text('2 / 2'), findsOneWidget);
    await _tap(t, 'plot-previous');
    expect(w.requests, hasLength(2));
    await _tap(t, 'plot-save');
    expect(w.saved, same(w.received));
  });

  test('only absolute desktop destinations can be copied', () {
    const file = '/tmp/实验 1.wsproj';
    const url = 'file:///tmp/%E5%AE%9E%E9%AA%8C%201.wsproj';
    const win = r'C:\Users\文稿\实验 1.wsproj';
    for (final platform in TargetPlatform.values) {
      for (final source in [
        'Panache.wsproj',
        'Downloads',
        'content://files/a',
        'sftp://host/a',
        'file://host/share/a',
        'file:///tmp/a%2Fb',
      ]) {
        expect(writerStudioDesktopPath(source, platform), isNull);
      }
    }
    expect(writerStudioDesktopPath(file, TargetPlatform.linux), file);
    expect(writerStudioDesktopPath(url, TargetPlatform.macOS), file);
    expect(writerStudioDesktopPath(win, TargetPlatform.windows), win);
    expect(writerStudioDesktopPath(file, TargetPlatform.windows), isNull);
    expect(writerStudioDesktopPath(file, TargetPlatform.android), isNull);
    expect(writerStudioDesktopPath(url, TargetPlatform.iOS), isNull);
  });

  for (final locale in ['zh', 'en']) {
    testWidgets('Web only reports a download request in $locale', (t) async {
      await _open(t, language: locale, workbench: true);
      final context = t.element(find.byType(Workbench));
      final l = AppLocalizations.of(context)!;
      showWriterStudioSaveNotice(context, '/local/demo.wsproj', web: true);
      await t.pumpAndSettle();
      expect(find.text(l.plotDownloadRequested), findsOneWidget);
      expect(find.text(l.plotSaved), findsNothing);
      expect(find.byType(SnackBarAction), findsNothing);
      ScaffoldMessenger.of(context).hideCurrentSnackBar();
      await t.pumpAndSettle();
      showWriterStudioSaveNotice(
        context,
        '/local/demo.svg',
        web: true,
        svg: true,
      );
      await t.pumpAndSettle();
      expect(find.text(l.plotSvgDownloadRequested), findsOneWidget);
    }, variant: TargetPlatformVariant.only(TargetPlatform.linux));
  }

  testWidgets('exports current previewed page SVG without closing dialog', (
    t,
  ) async {
    final w = await _open(t, size: const Size(1270, 860), language: 'zh');
    await _tap(t, 'plot-range-true');
    await _tap(t, 'plot-refresh');
    expect(find.text('1 / 2'), findsOneWidget);
    await _tap(t, 'plot-next');
    expect(find.text('2 / 2'), findsOneWidget);
    await _tap(t, 'plot-save-svg');
    expect(w.savedSvgPage, 2);
    expect(w.savedSvg, isNotNull);
    final svg = utf8.decode(w.savedSvg!);
    expect(svg, contains('width="210mm" height="297mm" viewBox="0 0 210 297"'));
    expect(svg, contains('<path id="panache"'));
    expect(find.byType(WriterStudioDialog), findsOneWidget);
    expect(
      find.text('已保存本页 .svg。可在 WriterStudio 用「插入 → SVG 矢量图」放入现有页面。'),
      findsOneWidget,
    );
    await _tap(t, 'plot-save');
    expect(w.saved, same(w.received));
    expect(find.byType(WriterStudioDialog), findsNothing);
  });

  testWidgets('a failed clipboard request does not undo the save', (t) async {
    await _open(t, language: 'en', workbench: true);
    final context = t.element(find.byType(Workbench));
    final l = AppLocalizations.of(context)!;
    final messenger = t.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        throw PlatformException(code: 'unavailable');
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    showWriterStudioSaveNotice(context, 'file:///tmp/panache.wsproj');
    await t.pumpAndSettle();
    await t.tap(find.text(l.plotCopyPath));
    await t.pumpAndSettle();
    expect(find.text(l.plotPathCopyFailed), findsOneWidget);
  }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

  testWidgets('SVG feedback stays visible in a full-screen phone preview', (
    t,
  ) async {
    await _open(t, size: const Size(390, 850), language: 'en');
    final l = AppLocalizations.of(t.element(find.byType(WriterStudioDialog)))!;
    await _tap(t, 'plot-save-svg');
    expect(find.text(l.plotSvgSaved).hitTestable(), findsOneWidget);
    expect(_key('plot-save').hitTestable(), findsOneWidget);
    expect(find.byType(SnackBarAction), findsNothing);
    await _tap(t, 'plot-open-settings');
    expect(find.byIcon(Icons.settings_outlined), findsNothing);
    await _tap(t, 'plot-return');
    expect(find.byIcon(Icons.settings_outlined), findsOneWidget);
  }, variant: TargetPlatformVariant.only(TargetPlatform.android));

  testWidgets(
    'the system picker receives the selected page as SVG, without a new render',
    (t) async {
      const channel = 'dev.flutter.pigeon.file_saver.FileSaverHostApi.saveAs';
      final messenger = t.binding.defaultBinaryMessenger;
      final copied = _captureClipboard(t);
      final requests = <String>[];
      messenger.setMockMessageHandler(channel, (packet) async {
        requests.add(_packetText(packet!));
        return const StandardMessageCodec().encodeMessage([
          requests.length == 1 ? null : '/tmp/Panache-p2.svg',
        ]);
      });
      addTearDown(() => messenger.setMockMessageHandler(channel, null));
      final w = await _open(t, workbench: true);
      await _tap(t, 'export-writerstudio');
      await _tap(t, 'plot-range-true');
      await _tap(t, 'plot-refresh');
      await _tap(t, 'plot-next');
      await _tap(t, 'plot-save-svg');
      expect(requests.single, contains('Panache-p2'));
      expect(requests.single, contains('.svg'));
      expect(requests.single, contains('image/svg+xml'));
      expect(requests.single, contains('<path id="panache"'));
      expect(w.requests, hasLength(2));
      expect(find.byType(WriterStudioDialog), findsOneWidget);
      expect(find.byType(SnackBar), findsNothing);
      await _tap(t, 'plot-save-svg');
      final l = AppLocalizations.of(t.element(find.byType(Workbench)))!;
      expect(find.text(l.plotSvgSaved).hitTestable(), findsOneWidget);
      await t.tap(find.text(l.plotCopyPath));
      await t.pumpAndSettle();
      expect(copied, ['/tmp/Panache-p2.svg']);
      expect(find.text(l.plotSvgPathCopied).hitTestable(), findsOneWidget);
      expect(requests.last, requests.first);
      expect(w.requests, hasLength(2));
      expect(_key('plot-save').hitTestable(), findsOneWidget);
    },
    variant: TargetPlatformVariant.only(TargetPlatform.linux),
  );

  testWidgets(
    'the native save dialog can cancel, fail and retry without rendering again',
    (t) async {
      const channel = 'dev.flutter.pigeon.file_saver.FileSaverHostApi.saveAs';
      final messenger = t.binding.defaultBinaryMessenger;
      final copied = _captureClipboard(t);
      const destination = '/tmp/我的 实验笔记.wsproj';
      final requests = <String>[];
      messenger.setMockMessageHandler(channel, (packet) async {
        requests.add(_packetText(packet!));
        return const StandardMessageCodec().encodeMessage(
          switch (requests.length) {
            1 => [null],
            2 => ['io', 'Write failed', null],
            _ => [destination],
          },
        );
      });
      addTearDown(() => messenger.setMockMessageHandler(channel, null));
      final w = await _open(t, workbench: true);
      await _tap(t, 'export-writerstudio');
      await _tap(t, 'plot-save');
      expect(_key('plot-save'), findsOneWidget);
      expect(_key('plot-message'), findsNothing);
      expect(find.byType(SnackBar), findsNothing);
      await _tap(t, 'plot-save');
      expect(_key('plot-message'), findsOneWidget);
      expect(find.byType(SnackBar), findsNothing);
      await _tap(t, 'plot-save');
      expect(find.byType(WriterStudioDialog), findsNothing);
      final l = AppLocalizations.of(t.element(find.byType(Workbench)))!;
      expect(find.widgetWithText(SnackBar, l.plotSaved), findsOneWidget);
      expect(find.textContaining(destination), findsNothing);
      expect(copied, isEmpty);
      await t.tap(find.text(l.plotCopyPath));
      await t.pumpAndSettle();
      expect(copied, [destination]);
      expect(find.text(l.plotPathCopied), findsOneWidget);
      expect(w.requests, hasLength(1));
      expect(requests, hasLength(3));
      for (final packet in requests) {
        expect(packet, contains('.wsproj'));
        expect(packet, contains('application/octet-stream'));
        expect(packet, contains(latin1.decode(w.received!)));
      }
    },
    variant: TargetPlatformVariant.only(TargetPlatform.linux),
  );

  testWidgets('stopping leaves the dialog available for a new request', (
    t,
  ) async {
    final w = await _open(
      t,
      configure: (w) {
        w.api.configureCapabilities({
          'capabilities': {'writerstudio': true, 'task_cancellation': true},
        });
        w.gate = Completer<void>();
      },
    );
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(_key('plot-cancel'));
    await t.pumpAndSettle();
    expect(w.phase, 'cancelled');
    expect(_key('plot-feedback'), findsOneWidget);
    expect(_key('plot-correct'), findsNothing);
    expect(_key('plot-message'), findsOneWidget);
    expect(_key('plot-save'), findsNothing);
    await _tap(t, 'plot-refresh');
    expect(_key('plot-save'), findsOneWidget);
    expect(w.requests, hasLength(2));
  });

  testWidgets('plotter failures stay localized after the dialog closes', (
    t,
  ) async {
    final w = await _open(
      t,
      language: 'en',
      workbench: true,
      configure: (w) {
        w.failure = 'writerstudio_blank';
      },
    );
    final l = AppLocalizations.of(t.element(_key('export-writerstudio')))!;
    await _tap(t, 'export-writerstudio');
    expect(t.widget<Text>(_key('plot-message')).data, l.plotBlank);
    for (final (code, message) in [
      ('writerstudio_limit', l.plotLimit),
      ('writerstudio_size', l.plotSizeError),
      ('writerstudio', l.plotFailed),
      ('writerstudio_format', l.plotInvalid),
      ('writerstudio_page', l.plotMissingPage),
    ]) {
      w.failure = code;
      await _tap(t, 'plot-refresh');
      expect(t.widget<Text>(_key('plot-message')).data, message);
    }
    await _tap(t, 'plot-close');
    expect(find.textContaining(l.plotMissingPage), findsOneWidget);
    expect(find.text(w.error), findsNothing);
  });

  testWidgets(
    'a blank sheet is announced once and can be fixed without losing settings',
    (t) async {
      final w = await _open(t, size: const Size(390, 844));
      await _tap(t, 'plot-open-settings');
      await _tap(t, 'plot-range-true');
      await _tap(t, 'plot-compensation-light');
      w.failure = 'writerstudio_blank';
      await _tap(t, 'plot-refresh');
      final l = AppLocalizations.of(t.element(_key('plot-message')))!;
      expect(find.text(w.error), findsOneWidget);
      expect(find.text(l.plotBlankHelp), findsOneWidget);
      expect(find.text(l.plotCheck), findsNothing);
      expect(_key('plot-save'), findsNothing);
      final info = t.getSemantics(_key('plot-announcement')).getSemanticsData();
      expect(info.flagsCollection.isLiveRegion, isTrue);
      expect(info.label, contains(w.error));
      expect(info.label, contains(l.plotBlankHelp));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await _tap(t, 'plot-correct');
      final page = t.widget<TextField>(_key('plot-page'));
      expect(page.focusNode!.hasFocus, isTrue);
      expect(page.controller!.selection.textInside(page.controller!.text), '1');
      expect(w.requests, hasLength(2));
      w.failure = null;
      await t.enterText(_key('plot-page'), '3');
      await _tap(t, 'plot-refresh');
      expect(w.requests.last.page, 3);
      expect(w.requests.last.compensation, 'light');
      expect(find.text(l.plotSheet(3)), findsOneWidget);
      expect(_key('plot-message'), findsNothing);
    },
  );

  for (final (width, height, scale) in [
    (1270.0, 840.0, 1.0),
    (320.0, 640.0, 2.0),
    (850.0, 390.0, 1.4),
  ]) {
    testWidgets(
      'paper correction, decimals and scrolling at $width × $height',
      (t) async {
        final w = await _open(
          t,
          size: Size(width, height),
          textScale: scale,
          language: 'en',
          configure: (w) => w.failure = 'writerstudio_size',
        );
        expect(_key('plot-message'), findsOneWidget);
        expect(_key('plot-advice'), findsOneWidget);
        await _tap(t, 'plot-correct');
        final paper = t.widget<TextField>(_key('plot-width'));
        expect(paper.focusNode!.hasFocus, isTrue);
        expect(paper.keyboardType.decimal, isTrue);
        expect(
          t.widget<TextField>(_key('plot-pen')).keyboardType.decimal,
          isTrue,
        );
        expect(w.requests, hasLength(1));
        w.failure = null;
        await t.enterText(_key('plot-width'), '148，5');
        await t.enterText(_key('plot-pen'), '0.45');
        await t.pumpAndSettle();
        await _tap(t, 'plot-refresh');
        expect(w.requests.last.widthMm, 148.5);
        expect(w.requests.last.penMm, .45);
        expect(_key('plot-canvas'), findsOneWidget);
      },
    );
  }

  testWidgets('a changed draft drops paths returned by a late engine', (
    t,
  ) async {
    final gate = Completer<void>();
    final w = await _open(t, configure: (w) => w.gate = gate);
    w.text = 'a newer draft';
    gate.complete();
    await t.pumpAndSettle();
    final l = AppLocalizations.of(t.element(_key('plot-message')))!;
    expect(find.text(l.plotStale), findsOneWidget);
    expect(_key('plot-feedback'), findsOneWidget);
    expect(_key('plot-canvas'), findsNothing);
    expect(_key('plot-save'), findsNothing);
    await _tap(t, 'plot-refresh');
    expect(_key('plot-save'), findsOneWidget);
  });

  for (final (size, language, scale) in [
    (const Size(390, 844), 'zh', 1.0),
    (const Size(375, 812), 'en', 1.0),
    (const Size(320, 640), 'en', 2.0),
    (const Size(850, 390), 'en', 1.4),
  ]) {
    testWidgets(
      'path colors and travel share the preview at $size / $language',
      (t) async {
        final w = await _open(
          t,
          size: size,
          language: language,
          textScale: scale,
          dark: true,
          configure: (w) => w.buildFile = _taggedBytes,
        );
        final before = t.getSize(_key('plot-canvas'));
        expect(before.height, greaterThanOrEqualTo(280));
        await _tap(t, 'plot-kinds');
        await _tap(t, 'plot-travel');
        expect(_key('plot-legend'), findsOneWidget);
        expect(t.widget<FilterChip>(_key('plot-kinds')).selected, isTrue);
        expect(t.widget<FilterChip>(_key('plot-travel')).selected, isTrue);
        expect(
          t.getSize(_key('plot-canvas')).height,
          greaterThanOrEqualTo(280),
        );
        if (scale == 1) {
          await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
          await expectLater(t, meetsGuideline(androidTapTargetGuideline));
        }
        await _tap(t, 'plot-save');
        expect(w.saved, same(w.received));
        expect(w.requests, hasLength(1));
      },
    );
  }

  testWidgets('retain the inspected page across wide and narrow layouts', (
    t,
  ) async {
    final w = await _open(
      t,
      size: const Size(1440, 960),
      configure: (w) => w.buildFile = _taggedBytes,
    );
    await _tap(t, 'plot-range-true');
    await _tap(t, 'plot-refresh');
    await _tap(t, 'plot-next');
    await _tap(t, 'plot-zoom-in');
    await _tap(t, 'plot-travel');
    await _tap(t, 'plot-kinds');

    final canvas = _key('plot-canvas');
    Offset inspectedMm() {
      final size = t.getSize(canvas);
      final center = size.center(Offset.zero);
      final transform = t
          .widget<InteractiveViewer>(canvas)
          .transformationController!;
      final fit = math.min((size.width - 24) / 210, (size.height - 24) / 297);
      return (transform.toScene(center) - center) / fit;
    }

    await t.drag(canvas, const Offset(-47, 28));
    await t.pumpAndSettle();
    final spot = inspectedMm();
    expect(spot.distance, greaterThan(1));
    for (final (size, scale) in [
      (const Size(1280, 720), 1.0),
      (const Size(760, 900), 1.0),
      (const Size(390, 844), 1.0),
      (const Size(1440, 960), 1.0),
      (const Size(1440, 960), 1.5),
      (const Size(1440, 960), 1.0),
    ]) {
      t.view.physicalSize = size;
      t.platformDispatcher.textScaleFactorTestValue = scale;
      await t.pumpAndSettle();
      expect(find.text('2 / 2'), findsOneWidget);
      expect(find.text('160%'), findsOneWidget);
      expect((inspectedMm() - spot).distance, lessThan(.01));
      expect(t.widget<FilterChip>(_key('plot-travel')).selected, isTrue);
      expect(t.widget<FilterChip>(_key('plot-kinds')).selected, isTrue);
      expect(w.requests, hasLength(2));
    }

    for (final key in ['plot-compensation-light', 'plot-mode-centerline']) {
      final oldBytes = w.received;
      await _tap(t, key);
      expect(_key('plot-save'), findsNothing);
      await _tap(t, 'plot-refresh');
      expect(w.received, isNot(same(oldBytes)));
      expect(find.text('2 / 2'), findsOneWidget);
      expect(find.text('160%'), findsOneWidget);
      expect((inspectedMm() - spot).distance, lessThan(.01));
      expect(t.widget<FilterChip>(_key('plot-travel')).selected, isTrue);
      expect(t.widget<FilterChip>(_key('plot-kinds')).selected, isTrue);
    }
    await _tap(t, 'plot-save');
    expect(w.saved, same(w.received));
  });

  testWidgets('compare pen widths on mobile and reset when the sheet changes', (
    t,
  ) async {
    final w = await _open(t, size: const Size(390, 844));
    await _tap(t, 'plot-zoom-in');
    await _tap(t, 'plot-travel');
    await _tap(t, 'plot-open-settings');
    await t.enterText(_key('plot-pen'), '0.5');
    await t.pumpAndSettle();
    // Exercise a real gap between the two canvases.
    final gate = w.gate = Completer<void>();
    await t.tap(_key('plot-refresh'));
    await t.pump();
    expect(_key('plot-canvas'), findsNothing);
    expect(_key('plot-save'), findsNothing);
    gate.complete();
    w.gate = null;
    await t.pumpAndSettle();
    expect(w.requests.last.penMm, .5);
    expect(find.text('160%'), findsOneWidget);
    expect(t.widget<FilterChip>(_key('plot-travel')).selected, isTrue);

    for (final key in ['plot-paper-A5', 'plot-range-true']) {
      await _tap(t, 'plot-open-settings');
      await _tap(t, key);
      await _tap(t, 'plot-refresh');
      expect(find.text('100%'), findsOneWidget);
      expect(t.widget<FilterChip>(_key('plot-travel')).selected, isFalse);
      await _tap(t, 'plot-zoom-in');
      await _tap(t, 'plot-travel');
    }
    await _tap(t, 'plot-next');
    await _tap(t, 'plot-zoom-in');
    w.text = 'A new document';
    w.emit();
    await t.pumpAndSettle();
    await _tap(t, 'plot-refresh');
    expect(find.text('1 / 2'), findsOneWidget);
    expect(find.text('100%'), findsOneWidget);
    expect(t.widget<FilterChip>(_key('plot-travel')).selected, isFalse);
  });

  testWidgets('invalid fields and draft changes invalidate saving', (t) async {
    final w = await _open(t);
    for (final (key, value) in [('width', '0'), ('pen', '3'), ('page', '0')]) {
      final field = _key('plot-$key');
      final initial = t.widget<TextField>(field).controller!.text;
      await t.enterText(field, value);
      await t.pumpAndSettle();
      expect(_key('plot-save'), findsNothing);
      expect(t.widget<FilledButton>(_key('plot-refresh')).onPressed, isNull);
      await t.enterText(field, initial);
      await t.pumpAndSettle();
      expect(_key('plot-save'), findsOneWidget);
    }
    w.text = 'changed';
    w.emit();
    await t.pumpAndSettle();
    expect(_key('plot-save'), findsNothing);
    expect(_key('plot-canvas'), findsOneWidget);
    expect(_key('plot-feedback'), findsNothing);
    expect(_key('plot-message'), findsOneWidget);
    expect(w.saved, isNull);
  });

  testWidgets('invalid file is never presented as a project', (t) async {
    final w = await _open(
      t,
      configure: (w) => w.buildFile = (_) => Uint8List.fromList([80, 75, 3, 4]),
    );
    expect(_key('plot-save'), findsNothing);
    expect(_key('plot-canvas'), findsNothing);
    expect(_key('plot-message'), findsOneWidget);
    w.buildFile = projectBytes;
    await _tap(t, 'plot-refresh');
    expect(_key('plot-save'), findsOneWidget);
  });

  testWidgets('dismissal discards a late project', (t) async {
    final gate = Completer<void>();
    final w = await _open(t, configure: (w) => w.gate = gate);
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(_key('plot-close'));
    await t.pumpAndSettle();
    gate.complete();
    await t.pumpAndSettle();
    expect(_key('plot-canvas'), findsNothing);
    expect(w.saved, isNull);
    expect(t.takeException(), isNull);
  });

  for (final (width, height, scale) in [
    (320.0, 660.0, 1.4),
    (850.0, 430.0, 1.0),
    (420.0, 860.0, 2.0),
  ]) {
    testWidgets('settings and preview fit $width with text scaled $scale', (
      t,
    ) async {
      await _open(
        t,
        size: Size(width, height),
        textScale: scale,
        language: 'en',
      );
      await _tap(t, 'plot-open-settings');
      await _tap(t, 'plot-compensation-light');
      await _tap(t, 'plot-refresh');
      expect(t.takeException(), isNull);
    });
  }

  for (final (size, scale) in [
    (const Size(1270, 860), 1.0),
    (const Size(320, 640), 1.4),
  ]) {
    testWidgets(
      'more formats menu exports Z-axis G-code, servo G-code, and plotter JSON at $size / $scale',
      (t) async {
        final copied = _captureClipboard(t);
        final w = await _open(t, size: size, textScale: scale);
        final l = AppLocalizations.of(t.element(_key('plot-more-formats')))!;

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-gcode-frame');
        expect(w.savedExtra.last.$1, 'gcode');
        expect(w.savedExtra.last.$2, 'Panache-p1-frame');
        final frameText = utf8.decode(w.savedExtra.last.$3);
        expect(frameText, contains('; Pen-up dry-run framing rectangle'));
        expect(frameText, isNot(contains('G1 Z')));
        expect(find.text(l.plotFrameGcodeSaved), findsOneWidget);

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-gcode-z');
        expect(w.savedExtra.last.$1, 'gcode');
        expect(w.savedExtra.last.$2, 'Panache-p1');
        expect(utf8.decode(w.savedExtra.last.$3), contains('G0 Z3'));
        expect(find.byType(WriterStudioDialog), findsOneWidget);
        expect(find.text(l.plotGcodeSaved), findsOneWidget);

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-gcode-servo');
        expect(w.savedExtra.last.$1, 'gcode');
        expect(w.savedExtra.last.$2, 'Panache-p1-servo');
        expect(utf8.decode(w.savedExtra.last.$3), contains('M3 S90'));

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-hpgl');
        expect(w.savedExtra.last.$1, 'hpgl');
        expect(w.savedExtra.last.$2, 'Panache-p1');
        final hpglText = utf8.decode(w.savedExtra.last.$3);
        expect(hpglText, startsWith('IN;\nSP1;\n'));
        expect(hpglText, endsWith('PU0,0;\nSP0;\n'));
        expect(find.text(l.plotHpglSaved), findsOneWidget);

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-json');
        expect(w.savedExtra.last.$1, 'json');
        expect(w.savedExtra.last.$2, 'Panache.plotter');
        final decoded =
            jsonDecode(utf8.decode(w.savedExtra.last.$3))
                as Map<String, dynamic>;
        expect(decoded['format'], 'panache-plotter');
        expect(decoded['origin'], 'top_left');
        expect(find.text(l.plotJsonSaved), findsOneWidget);
        if (size.width >= 900) {
          await t.tap(find.text(l.plotCopyPath));
          await t.pumpAndSettle();
          expect(copied, ['/tmp/Panache.plotter.json']);
        }
        expect(t.takeException(), isNull);
      },
      variant: TargetPlatformVariant.only(TargetPlatform.linux),
    );
  }

  for (final (size, scale) in [
    (const Size(1270, 860), 1.0),
    (const Size(320, 640), 1.4),
  ]) {
    testWidgets(
      'loads 4-block calibration sheet, exports offline G-code/HP-GL, and returns to manuscript at $size / $scale',
      (t) async {
        final w = await _open(t, size: size, textScale: scale);
        final narrow = size.width < 900 || scale * 16 > 22;
        if (narrow) await _tap(t, 'plot-open-settings');
        await t.ensureVisible(_key('plot-load-calibration'));
        await _tap(t, 'plot-load-calibration');
        await t.pumpAndSettle();
        expect(_key('plot-canvas'), findsOneWidget);

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-hpgl');
        expect(w.savedExtra.last.$1, 'hpgl');
        expect(utf8.decode(w.savedExtra.last.$3), startsWith('IN;\nSP1;\n'));

        await _tap(t, 'plot-more-formats');
        await _tap(t, 'plot-save-gcode-z');
        expect(w.savedExtra.last.$1, 'gcode');
        expect(utf8.decode(w.savedExtra.last.$3), contains('G0 Z3'));

        if (narrow) await _tap(t, 'plot-open-settings');
        await t.ensureVisible(_key('plot-back-to-manuscript'));
        await _tap(t, 'plot-back-to-manuscript');
        await t.pumpAndSettle();
        expect(_key('plot-canvas'), findsOneWidget);
        expect(t.takeException(), isNull);
      },
      variant: TargetPlatformVariant.only(TargetPlatform.linux),
    );
  }

  testWidgets(
    'calibration validates pen width separately and preserves range selection',
    (t) async {
      final w = await _open(
        t,
        size: const Size(1270, 860),
        configure: (w) => w.failure = 'writerstudio_size',
      );
      final l = AppLocalizations.of(t.element(_key('plot-width')))!;

      await t.enterText(_key('plot-pen'), '0.05');
      await t.pumpAndSettle();
      await t.ensureVisible(_key('plot-load-calibration'));
      await _tap(t, 'plot-load-calibration');
      await t.pumpAndSettle();

      expect(find.text(l.plotPenRangeError), findsOneWidget);
      expect(find.text(l.plotCalibrationSizeError), findsNothing);
      expect(find.text(l.plotChangePen), findsOneWidget);
      await _tap(t, 'plot-correct');
      await t.pumpAndSettle();
      final penField = t.widget<TextField>(_key('plot-pen'));
      expect(penField.focusNode?.hasFocus, isTrue);

      // Switch to all pages first so we verify calibration does not mutate it.
      w.failure = null;
      await _tap(t, 'plot-range-true');
      await t.enterText(_key('plot-pen'), '0.5');
      await t.pumpAndSettle();
      await t.ensureVisible(_key('plot-load-calibration'));
      await _tap(t, 'plot-load-calibration');
      await t.pumpAndSettle();
      expect(_key('plot-canvas'), findsOneWidget);

      // Range selection stays on "all pages" even after loading calibration.
      final range = t.widget<SegmentedButton<bool>>(_key('plot-range'));
      expect(range.selected, {true});
      expect(t.takeException(), isNull);
    },
    variant: TargetPlatformVariant.only(TargetPlatform.linux),
  );

  testWidgets(
    'background workbench preview does not pulse generating while plotting',
    (t) async {
      final api = _PendingPlotApi();
      final w = Workspace(api: api)
        ..text = '伏安法测电阻'
        ..initialized = true;
      await w.connect();
      addTearDown(w.dispose);

      t.view.physicalSize = const Size(1270, 860);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.resetPhysicalSize);
      addTearDown(t.view.resetDevicePixelRatio);
      await t.pumpWidget(
        MaterialApp(
          theme: handwritingTheme(Brightness.light),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          locale: const Locale('zh'),
          home: Workbench(workspace: w, toggleLocale: () {}, toggleTheme: () {}),
        ),
      );
      await t.pumpAndSettle();
      await t.tap(_key('export-writerstudio'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 50));

      expect(w.busy, isTrue);
      expect(w.generation.plotting, isTrue);
      final layout = t.widget<WorkbenchLayout>(find.byType(WorkbenchLayout));
      expect(layout.busy, isTrue);
      expect(layout.generating, isFalse);

      api.gate.complete('plot-task');
      await t.pumpAndSettle();
      expect(w.busy, isFalse);
      expect(w.generation.plotting, isFalse);
      expect(t.takeException(), isNull);
    },
  );

  // Optional visual regression run against a real, generated .wsproj.
  final input = Platform.environment['PANACHE_WRITERSTUDIO_PROJECT'];
  final gallery = Platform.environment['PANACHE_WRITERSTUDIO_GALLERY'];
  if (input == null || gallery == null) return;
  final bytes = File(input).readAsBytesSync();
  final root = jsonDecode(utf8.decode(bytes));
  final settings = root['metadata']['panache'];
  final sheets = root['doc']['pages'] as List?;
  final page = (sheets?.first ?? root['doc'])['page'];
  for (final (name, size, locale) in [
    ('desktop', const Size(1320, 900), 'zh'),
    ('mobile', const Size(390, 844), 'zh'),
    ('mobile-english', const Size(375, 812), 'en'),
    ('english', const Size(1120, 810), 'en'),
  ]) {
    testWidgets('gallery previews a real project on $name', (t) async {
      final boundary = GlobalKey();
      final mobile = size.width < 900;
      await t.runAsync(() async {
        for (final font in [
          ('MaterialIcons', 'fonts/MaterialIcons-Regular.otf'),
          (
            'packages/handwriting_assets/LXGW WenKai',
            'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
          ),
          ('Playfair Display', 'assets/fonts/PlayfairDisplay.ttf'),
        ]) {
          await (FontLoader(font.$1)..addFont(rootBundle.load(font.$2))).load();
        }
      });
      Future<void> snapshot(String suffix) async {
        await t.pumpAndSettle();
        await t.runAsync(() async {
          final render =
              boundary.currentContext!.findRenderObject()!
                  as RenderRepaintBoundary;
          final image = await render.toImage(pixelRatio: mobile ? 2 : 1.5);
          try {
            final png = await image.toByteData(format: ui.ImageByteFormat.png);
            File('$gallery/$name$suffix.png')
                .writeAsBytesSync(png!.buffer.asUint8List());
          } finally {
            image.dispose();
          }
        });
      }

      final w = await _open(
        t,
        size: size,
        language: locale,
        capture: boundary,
        workbench: true,
        dark: mobile,
        configure: (w) {
          final source = Platform.environment['PANACHE_WRITERSTUDIO_SOURCE'];
          if (source != null) w.text = File(source).readAsStringSync();
          w.fonts = ['李国夫手写体.ttf'];
          w.settings.font = w.fonts.single;
        },
      );
      if (mobile) {
        await _tap(t, 'open-preview');
        await _tap(t, 'open-export');
      }
      await snapshot('-entry');
      await _tap(t, 'export-writerstudio');
      if (mobile) await _tap(t, 'plot-open-settings');
      await t.enterText(
        _key('plot-width'),
        '${page['width']}'.replaceFirst(RegExp(r'\.0$'), ''),
      );
      await t.enterText(_key('plot-pen'), '${settings['pen_mm']}');
      if (sheets != null) await _tap(t, 'plot-range-true');
      await _tap(t, 'plot-mode-${settings['mode']}');
      await _tap(t, 'plot-compensation-${settings['compensation']}');
      w.buildFile = (_) => bytes;
      await t.ensureVisible(_key('plot-refresh'));
      await t.tap(_key('plot-refresh'));
      await t.pump();
      // Larger projects decode on a separate isolate.
      for (var i = 0; i < 50 && _key('plot-canvas').evaluate().isEmpty; i++) {
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pump();
      }
      expect(w.received, same(bytes));
      expect(_key('plot-canvas'), findsOneWidget);
      final l = AppLocalizations.of(t.element(_key('plot-canvas')))!;
      expect(
        find.text(l.plotCount(settings['pages'][0]['strokes'])),
        findsOneWidget,
      );
      await snapshot('');
      if (mobile) {
        await _tap(t, 'plot-open-settings');
        await snapshot('-settings');
        await _tap(t, 'plot-return');
      }
      final canColor = t.any(_key('plot-kinds'));
      if (canColor) {
        await _tap(t, 'plot-kinds');
        await snapshot('-kinds');
        await _tap(t, 'plot-kinds');
      }
      await _tap(t, 'plot-zoom-in');
      await _tap(t, 'plot-zoom-in');
      await snapshot('-zoom');
      if (canColor) {
        await _tap(t, 'plot-kinds');
        await snapshot('-kinds-zoom');
      }
      await _tap(t, 'plot-travel');
      if (canColor) {
        await snapshot('-kinds-travel');
        await _tap(t, 'plot-kinds');
      }
      await snapshot('-travel');
      if (sheets != null) {
        await _tap(t, 'plot-next');
        await snapshot('-next');
      }
      expect(t.takeException(), isNull);
    });
  }
}
