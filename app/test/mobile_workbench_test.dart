import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart'
    show LogicalKeyboardKey, StandardMessageCodec, SystemChannels;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:shared_preferences/shared_preferences.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/main.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/utils/markdown_literals.dart';
import 'package:handwriting_app/utils/paper_exif.dart';
import 'package:handwriting_app/widgets/workbench_preview.dart';
import 'package:handwriting_app/widgets/workbench_settings.dart';

class MobileTestApi extends HandwritingApi {
  MobileTestApi() : super('local://test-engine');
  String? cancelled;
  final terminal = Completer<Map<String, dynamic>>();
  Completer<void>? stoppingGate, previewGate;
  Completer<http.Response>? exportGate;
  Map<String, dynamic>? firstStatus;
  final submissions = <Map<String, String>>[];
  int previewReads = 0;
  int? nextQueueWait;
  @override
  Future<String> submit(
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) async {
    submissions.add(Map.of(fields));
    final wait = nextQueueWait;
    nextQueueWait = null;
    if (wait != null) {
      throw ApiException('busy', code: 'queue_full', waitSeconds: wait);
    }
    return 'mobile-task';
  }

  @override
  Future<Map<String, dynamic>> status(String id) async {
    final first = firstStatus;
    firstStatus = null;
    return first ?? await terminal.future;
  }

  @override
  Future<List<Uint8List>> preview(String id) async {
    previewReads++;
    await previewGate?.future;
    return [
      base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABAQAAAAA3bvkkAAAACklEQVR42mP4DwABAQEAHLCMmQAAAABJRU5ErkJggg==',
      ),
    ];
  }

  @override
  Future<http.Response> result(String id) =>
      exportGate?.future ?? super.result(id);

  @override
  bool get supportsCancel => true;
  @override
  Future<void> cancelTask(String id) async {
    cancelled = id;
    await stoppingGate?.future;
    if (!terminal.isCompleted) terminal.complete({'task_status': 'cancelled'});
  }
}

class _HeldImportPicker extends FilePicker {
  int calls = 0;
  FileType? requestedType;
  bool? multiple, withBytes;
  List<String>? extensions;
  final gate = Completer<FilePickerResult?>();
  @override
  Future<FilePickerResult?> pickFiles({
    String? dialogTitle,
    String? initialDirectory,
    FileType type = FileType.any,
    List<String>? allowedExtensions,
    Function(FilePickerStatus)? onFileLoading,
    bool allowCompression = false,
    int compressionQuality = 0,
    bool allowMultiple = false,
    bool withData = false,
    bool withReadStream = false,
    bool lockParentWindow = false,
    bool readSequential = false,
  }) {
    calls++;
    requestedType = type;
    multiple = allowMultiple;
    withBytes = withData;
    extensions = allowedExtensions;
    return gate.future;
  }
}

void main() {
  Future<Workspace> openWorkbench(
    WidgetTester tester, {
    required Size size,
    Locale locale = const Locale('zh'),
    double textScale = 1,
    bool generating = false,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.textScaleFactorTestValue = textScale;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    addTearDown(tester.view.resetViewInsets);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    final workspace = Workspace(api: MobileTestApi())
      ..fonts = ['test.ttf']
      ..text = generating ? 'draft' : '';
    workspace.settings.font = 'test.ttf';
    if (generating) unawaited(workspace.generate());
    addTearDown(workspace.dispose);
    await tester.pumpWidget(
      HandwritingApp(locale: locale, workspace: workspace),
    );
    // Progress indicators intentionally keep animating during generation.
    await tester.pump();
    return workspace;
  }

  AppLocalizations labels(WidgetTester tester) => AppLocalizations.of(
    tester.element(find.byKey(const ValueKey('text-editor'))),
  )!;

  Future<void> waitPreparationWorker(WidgetTester tester) async {
    final deadline = DateTime.now().add(const Duration(seconds: 10));
    await tester.pump();
    while (find
        .byKey(const ValueKey('stop-text-preparation'))
        .evaluate()
        .isNotEmpty) {
      if (DateTime.now().isAfter(deadline)) fail('Text worker did not finish');
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      await tester.pump();
    }
  }

  Future<void> waitPreparation(WidgetTester tester) async {
    await waitPreparationWorker(tester);
    await tester.pump(const Duration(milliseconds: 500));
    await tester.pumpAndSettle();
  }

  testWidgets('task progress changes to result loading until preview arrives', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(1080, 800));
    final api = workspace.api as MobileTestApi;
    api.firstStatus = {'task_status': 'processing', 'task_progress': 46};
    api.previewGate = Completer<void>();
    workspace.text = 'draft';
    final generated = workspace.generate();
    await tester.pump();
    await tester.pump();
    final bar = find.byType(LinearProgressIndicator);
    expect(tester.widget<LinearProgressIndicator>(bar).value, .46);
    api.terminal.complete({'task_status': 'completed', 'task_progress': 100});
    await tester.pump(const Duration(seconds: 2));
    await tester.pump();
    expect(find.text(labels(tester).loadingTaskResult), findsOneWidget);
    expect(tester.widget<LinearProgressIndicator>(bar).value, isNull);
    api.previewGate!.complete();
    await tester.pumpAndSettle();
    await generated;
    expect(bar, findsNothing);
    expect(workspace.pages, hasLength(1));
  });

  testWidgets(
    'slash hint follows the edited ratio without changing the draft',
    (tester) async {
      final workspace = await openWorkbench(tester, size: const Size(375, 800));
      final editor = find.byKey(const ValueKey('text-editor'));
      final hint = find.text(labels(tester).editorSlashHint);
      for (final draft in ['mol/', 'mol/L', 'mol / L']) {
        await tester.enterText(editor, draft);
        await tester.pump();
        expect(hint, findsOneWidget);
        expect(workspace.text, draft);
      }
      for (final draft in [
        'https://example.org/a/b',
        '2026/11/22',
        'plain text',
      ]) {
        await tester.enterText(editor, draft);
        await tester.pump();
        expect(hint, findsNothing);
      }
      await tester.enterText(editor, 'a/b then more text');
      final field = tester.widget<TextField>(editor);
      field.controller!.selection = const TextSelection.collapsed(offset: 2);
      await tester.pump();
      expect(hint, findsOneWidget);
      field.focusNode!.unfocus();
      await tester.pump(const Duration(milliseconds: 500));
      expect(hint, findsNothing);
    },
  );

  testWidgets('editor state survives paper, preview and guide navigation', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(375, 800));
    final editor = find.byKey(const ValueKey('text-editor'));
    await tester.enterText(editor, '保持编辑状态');
    await tester.pumpAndSettle();
    final field = tester.widget<TextField>(editor);
    field.controller!.selection = const TextSelection.collapsed(offset: 2);
    final editable = find.descendant(
      of: editor,
      matching: find.byType(EditableText),
    );
    final state = tester.state<EditableTextState>(editable);
    for (final key in ['open-paper', 'open-preview']) {
      await tester.tap(find.byKey(ValueKey(key)));
      await tester.pumpAndSettle();
      expect(editor, findsNothing);
      await tester.tap(find.byKey(const ValueKey('back-to-editor')));
      await tester.pumpAndSettle();
      expect(tester.state<EditableTextState>(editable), same(state));
      expect(field.controller!.selection.baseOffset, 2);
    }
    final l = labels(tester);
    await tester.tap(find.byKey(const ValueKey('app-preferences')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(ListTile, l.guide));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('back-to-workspace')));
    await tester.pumpAndSettle();
    expect(tester.state<EditableTextState>(editable), same(state));
    expect(workspace.text, '保持编辑状态');
    expect(tester.takeException(), isNull);
  });

  for (final width in [390.0, 1280.0]) {
    testWidgets('guide reminder disappears and stays read at $width px', (
      tester,
    ) async {
      SharedPreferences.setMockInitialValues({});
      addTearDown(() => SharedPreferences.setMockInitialValues({}));
      final workspace = await openWorkbench(tester, size: Size(width, 820));
      await tester.pumpAndSettle();
      final l = labels(tester);
      final narrow = width < 900;
      final entry = find.byKey(
        ValueKey(narrow ? 'app-preferences' : 'open-guide'),
      );
      Finder visibleBadge(Finder parent) => find.descendant(
        of: parent,
        matching: find.byWidgetPredicate(
          (widget) => widget is Badge && widget.isLabelVisible,
        ),
      );
      expect(visibleBadge(entry), findsOneWidget);
      expect(
        visibleBadge(find.byKey(const ValueKey('open-beginner-guide'))),
        findsOneWidget,
      );

      await tester.tap(entry);
      await tester.pumpAndSettle();
      if (narrow) {
        final guide = find.widgetWithText(ListTile, l.guide);
        expect(find.text(l.guideUnread), findsOneWidget);
        expect(visibleBadge(guide), findsOneWidget);
        await tester.tap(guide);
        await tester.pumpAndSettle();
      }
      expect(find.byKey(const ValueKey('beginner-guide')), findsOneWidget);
      expect(visibleBadge(entry), findsNothing);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpWidget(HandwritingApp(workspace: workspace));
      await tester.pumpAndSettle();
      expect(entry, findsOneWidget);
      expect(visibleBadge(entry), findsNothing);
      expect(find.byKey(const ValueKey('beginner-guide')), findsNothing);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('quick start opens each panel and preserves the draft', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(390, 820));
    final l = labels(tester);
    Finder keyed(String key) => find.byKey(ValueKey(key));
    Future<void> openGuide() async {
      await tester.tap(keyed('app-preferences'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(ListTile, l.guide));
      await tester.pumpAndSettle();
    }

    Future<void> openStep(int step) async {
      final tile = keyed('guide-step-$step');
      await tester.ensureVisible(tile);
      await tester.tap(tile);
      await tester.pumpAndSettle();
    }

    await tester.tap(keyed('open-beginner-guide'));
    await tester.pumpAndSettle();
    expect(find.text(l.guideBeginner), findsOneWidget);
    await openStep(1);
    final editor = keyed('text-editor');
    expect(editor, findsOneWidget);
    await tester.enterText(editor, '保留这段草稿');
    tester.testTextInput.hide();
    await tester.pumpAndSettle();
    expect(keyed('open-beginner-guide'), findsNothing);

    await openGuide();
    final options = find.text(l.guidePreviewOptionsTitle);
    await tester.ensureVisible(options);
    await tester.tap(options);
    await tester.pumpAndSettle();
    expect(find.text(l.guidePreviewOptionsHint), findsOneWidget);
    await tester.ensureVisible(options);
    await tester.tap(options);
    await tester.pumpAndSettle();
    final math = find.text(l.guideMathTitle);
    await tester.ensureVisible(math);
    expect(find.text(l.guideMathHint), findsNothing);
    await tester.tap(math);
    await tester.pumpAndSettle();
    expect(find.text(l.guideMathHint), findsOneWidget);
    await openStep(2);
    expect(find.text(l.fontChoices), findsOneWidget);

    await openGuide();
    await openStep(3);
    expect(keyed('generate-preview'), findsOneWidget);
    expect(keyed('full-preview'), findsOneWidget);

    await openGuide();
    await openStep(4);
    await tester.tap(keyed('open-export'));
    await tester.pumpAndSettle();
    expect(keyed('export-pdf'), findsOneWidget);
    expect(keyed('export-zip'), findsOneWidget);
    expect(workspace.text, '保留这段草稿');
    expect((workspace.api as MobileTestApi).submissions, isEmpty);
    expect(tester.takeException(), isNull);
  });

  Future<void> selectGroup(WidgetTester tester, SettingsSection section) async {
    final menu = find.byKey(const ValueKey('settings-section'));
    final compact = menu.evaluate().isNotEmpty;
    if (compact) {
      await tester.tap(menu);
      await tester.pumpAndSettle();
    }
    final prefix = compact ? 'settings-section' : 'workspace-tool';
    final item = find.byKey(ValueKey('$prefix-${section.name}')).last;
    await tester.ensureVisible(item);
    await tester.pumpAndSettle();
    await tester.tap(item);
    await tester.pumpAndSettle();
  }

  Future<void> openPaperSettings(WidgetTester tester, bool narrow) async {
    if (narrow) {
      await tester.tap(find.byKey(const ValueKey('open-paper')));
      await tester.pumpAndSettle();
    }
    await selectGroup(tester, SettingsSection.paper);
  }

  for (final width in [375.0, 1280.0]) {
    testWidgets('every settings group opens directly at $width px', (
      tester,
    ) async {
      final workspace = await openWorkbench(tester, size: Size(width, 800));
      if (width < 900) {
        await tester.tap(find.byKey(const ValueKey('open-paper')));
        await tester.pumpAndSettle();
      }
      final firstControl = {
        SettingsSection.presets: 'scenario-presets-group',
        SettingsSection.fonts: 'font-picker-trigger',
        SettingsSection.layout: 'layout-style',
        SettingsSection.paper: 'paper-style-dots',
        SettingsSection.ink: 'han-thickness',
        SettingsSection.variation: 'writing_rhythm',
        SettingsSection.strike: 'enable-strikethrough',
        SettingsSection.notation: 'math-pen-dynamics',
      };
      for (final section in SettingsSection.values) {
        await selectGroup(tester, section);
        final panel = find.byType(WorkbenchSettings);
        expect(tester.widget<WorkbenchSettings>(panel).activeSection, section);
        expect(find.byType(ExpansionTile), findsNothing);
        for (final entry in firstControl.entries) {
          expect(
            find.byKey(ValueKey(entry.value)),
            entry.key == section ? findsOneWidget : findsNothing,
            reason: 'Expected only the controls for $section',
          );
        }
        final l = AppLocalizations.of(tester.element(panel))!;
        expect(
          find.text(l.transparentPng),
          section == SettingsSection.output ? findsOneWidget : findsNothing,
        );
        if (section == SettingsSection.ink) {
          final slider = find.byKey(const ValueKey('han-thickness'));
          tester.widget<Slider>(slider).onChanged!(0.5);
          await tester.pumpAndSettle();
        }
        if (section == SettingsSection.strike) {
          await tester.tap(find.byKey(const ValueKey('enable-strikethrough')));
          await tester.pumpAndSettle();
        }
        expect(tester.takeException(), isNull);
      }
      expect(workspace.settings.hanThickness, 0.5);
      expect(workspace.settings.strikethroughEnabled, isTrue);
      await selectGroup(tester, SettingsSection.ink);
      expect(
        tester
            .widget<Slider>(find.byKey(const ValueKey('han-thickness')))
            .value,
        0.5,
      );
    });
  }

  testWidgets(
    'phone paper picker offers albums and files and limits rotation to free slots',
    (tester) async {
      final workspace = await openWorkbench(tester, size: const Size(375, 812));
      final l = labels(tester);
      final picker = _HeldImportPicker();
      FilePicker.platform = picker;
      await openPaperSettings(tester, true);

      Future<void> tap(Finder button) async {
        await tester.ensureVisible(button);
        await tester.pumpAndSettle();
        await tester.tap(button);
        await tester.pumpAndSettle();
      }

      await tap(find.text(l.uploadBackground));
      expect(find.text(l.chooseFromGallery), findsOneWidget);
      await tap(find.text(l.cancel));
      expect(picker.calls, 0);
      expect(workspace.background, isNull);

      await tap(find.text(l.uploadBackground));
      await tap(find.text(l.chooseFromFiles));
      expect(picker.requestedType, FileType.custom);
      expect(picker.extensions, ['png', 'jpg', 'jpeg']);
      expect(picker.multiple, isFalse);
      picker.gate.complete(null);
      await tester.pumpAndSettle();
      expect(workspace.background, isNull);

      final bytes = (await workspace.api.preview('paper')).single;
      workspace.background = Upload('image_4f4c0a.png', bytes);
      workspace.emit();
      await tester.pumpAndSettle();
      expect(find.text('image_4f4c0a.png'), findsNothing);
      expect(find.text(l.replaceBackground), findsOneWidget);
      final gallery = _HeldImportPicker();
      FilePicker.platform = gallery;
      await tap(find.byKey(const ValueKey('add-rotation-paper')));
      await tap(find.text(l.chooseFromGallery));
      expect(gallery.requestedType, FileType.image);
      expect(gallery.extensions, isNull);
      expect(gallery.multiple, isTrue);
      expect(gallery.withBytes, isFalse);
      gallery.gate.complete(
        FilePickerResult([
          for (final name in ['a.png', 'b.png', 'c.png'])
            PlatformFile(name: name, bytes: bytes, size: bytes.length),
          PlatformFile(name: 'ignored.png', size: 100),
        ]),
      );
      await tester.pumpAndSettle();
      expect(workspace.backgrounds.map((file) => file.name), [
        'image_4f4c0a.png',
        'a.png',
        'b.png',
        'c.png',
      ]);
      expect(find.byKey(const ValueKey('add-rotation-paper')), findsNothing);
      // The paper list can settle before the draft save timer fires.
      await tester.pump(const Duration(milliseconds: 400));
    },
    variant: const TargetPlatformVariant({
      TargetPlatform.android,
      TargetPlatform.iOS,
    }),
  );

  testWidgets(
    'desktop paper upload opens the filtered file picker directly',
    (tester) async {
      await openWorkbench(tester, size: const Size(1440, 900));
      final picker = _HeldImportPicker();
      FilePicker.platform = picker;
      final l = labels(tester);
      await openPaperSettings(tester, false);
      final upload = find.text(l.uploadBackground);
      await tester.ensureVisible(upload);
      await tester.pumpAndSettle();
      await tester.tap(upload);
      await tester.pumpAndSettle();
      expect(find.text(l.chooseFromGallery), findsNothing);
      expect(picker.requestedType, FileType.custom);
      expect(picker.extensions, ['png', 'jpg', 'jpeg']);
      picker.gate.complete(null);
      await tester.pumpAndSettle();
    },
    variant: TargetPlatformVariant.only(TargetPlatform.linux),
  );

  for (final width in [375.0, 1440.0]) {
    testWidgets('paper camera follows the background and scrolls at $width px', (
      tester,
    ) async {
      final workspace = await openWorkbench(tester, size: Size(width, 740));
      final l = labels(tester);
      await openPaperSettings(tester, width < 900);
      final camera = find.text(l.paperCamera);
      final scrollable = find
          .descendant(
            of: find.byType(WorkbenchSettings),
            matching: find.byType(Scrollable),
          )
          .first;
      Future<void> scrollTo(Finder field, double delta) async {
        await tester.scrollUntilVisible(field, delta, scrollable: scrollable);
        await tester.pumpAndSettle();
      }

      final lastMargin = find.descendant(
        of: find.byKey(const PageStorageKey('parameter-right_margin')),
        matching: find.byType(TextFormField),
      );
      expect(camera, findsNothing);
      await scrollTo(lastMargin, 180);
      expect(lastMargin.hitTestable(), findsOneWidget);

      await selectGroup(tester, SettingsSection.output);
      expect(camera, findsNothing);
      expect(find.text(l.transparentPng), findsOneWidget);
      final plain = (await workspace.api.preview('paper')).first;
      final modelOnly = base64Decode('SUkqAAgAAAABABABAgAEAAAAQUJDAAAAAAA=');
      workspace.background = Upload(
        'paper.png',
        withPaperExif(plain, modelOnly),
      );
      workspace.emit();
      await tester.pumpAndSettle();
      await scrollTo(camera, 180);
      expect(find.textContaining('ABC'), findsOneWidget);
      expect(workspace.settings.camera, isEmpty);
      expect(find.widgetWithText(TextFormField, 'ISO'), findsOneWidget);

      workspace.background = Upload('paper.png', plain);
      workspace.emit();
      await tester.pumpAndSettle();
      await scrollTo(camera, -180);
      expect(find.textContaining('ABC'), findsNothing);
      expect(find.text(l.paperCameraEmpty), findsOneWidget);
      expect(tester.takeException(), isNull);
      final iso = find.widgetWithText(TextFormField, 'ISO');
      await scrollTo(iso, 180);
      await tester.enterText(iso, '400');
      expect(workspace.settings.camera['camera_iso'], '400');
      await selectGroup(tester, SettingsSection.paper);
      await scrollTo(lastMargin, 180);
      expect(lastMargin.hitTestable(), findsOneWidget);

      final remove = find.text(l.remove);
      await scrollTo(remove, -180);
      await tester.tap(remove);
      await tester.pump(const Duration(milliseconds: 400));
      await tester.pumpAndSettle();
      expect(workspace.background, isNull);
      await selectGroup(tester, SettingsSection.output);
      expect(camera, findsNothing);
      expect(tester.takeException(), isNull);
    });

    testWidgets(
      'live workbench keeps the latest draft and selected paper at $width px',
      (tester) async {
        final workspace = await openWorkbench(tester, size: Size(width, 880));
        final api = workspace.api as MobileTestApi;
        final narrow = width < 900;
        Finder keyed(String key) => find.byKey(ValueKey(key));
        final editor = keyed('text-editor');

        await openPaperSettings(tester, narrow);
        await tester.tap(keyed('paper-style-dots'));
        await tester.pumpAndSettle();
        expect(workspace.settings.paperStyle, PaperStyle.dots);

        if (narrow) {
          await tester.tap(keyed('open-preview'));
          await tester.pumpAndSettle();
        }
        await tester.tap(keyed('live-preview'));
        await tester.pumpAndSettle();
        await tester.tap(
          keyed(narrow ? 'back-to-editor' : 'workspace-tool-edit'),
        );
        await tester.pumpAndSettle();
        final field = tester.widget<TextField>(editor);
        await tester.enterText(editor, 'old draft');
        await tester.pump(const Duration(milliseconds: 400));
        expect(api.submissions.single['text'], 'old draft');
        await tester.enterText(editor, '新稿 Draft 123');
        api.terminal.complete({'task_status': 'completed'});
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 400));
        await tester.pumpAndSettle();
        expect(api.previewReads, 1);
        expect(api.submissions.last, containsPair('text', '新稿 Draft 123'));
        expect(api.submissions.last, containsPair('paper_pattern', 'dots'));
        expect(workspace.previewStale, isFalse);
        expect(
          tester.widget<TextField>(editor).controller,
          same(field.controller),
        );
        if (narrow) {
          await tester.tap(keyed('open-preview'));
          await tester.pumpAndSettle();
          await tester.tap(keyed('open-export'));
          await tester.pumpAndSettle();
        }
        expect(keyed('export-pdf'), findsOneWidget);
        expect(keyed('export-zip'), findsOneWidget);
        expect(tester.takeException(), isNull);
      },
    );
  }

  testWidgets('live preview waits for the IME to commit on mobile', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(390, 880));
    final api = workspace.api as MobileTestApi;
    Finder keyed(String key) => find.byKey(ValueKey(key));
    await tester.tap(keyed('open-preview'));
    await tester.pumpAndSettle();
    await tester.tap(keyed('live-preview'));
    await tester.tap(keyed('back-to-editor'));
    await tester.pumpAndSettle();
    await tester.showKeyboard(keyed('text-editor'));
    const value = TextEditingValue(
      text: '中文',
      selection: TextSelection.collapsed(offset: 2),
      composing: TextRange(start: 0, end: 2),
    );
    tester.testTextInput.updateEditingValue(value);
    await tester.pump(const Duration(seconds: 1));
    expect(workspace.text, value.text);
    expect(api.submissions, isEmpty);
    tester.testTextInput.updateEditingValue(
      value.copyWith(composing: TextRange.empty),
    );
    await tester.pump(const Duration(milliseconds: 349));
    expect(api.submissions, isEmpty);
    await tester.pump(const Duration(milliseconds: 1));
    expect(api.submissions.single['text'], value.text);
    api.terminal.complete({'task_status': 'completed'});
    await tester.pumpAndSettle();
    expect(api.previewReads, 1);
    expect(keyed('text-editor'), findsOneWidget);
  });

  for (final (narrow, rejectFirst) in [
    (false, false),
    (true, false),
    (false, true),
  ]) {
    testWidgets(
      'dragging spacing samples page two and settles the last value (narrow=$narrow, rejectFirst=$rejectFirst)',
      (tester) async {
        final w = await openWorkbench(
          tester,
          size: Size(narrow ? 390 : 1440, 900),
        );
        final api = w.api as MobileTestApi;
        api.supportsPreviewPage = true;
        api.terminal.complete({'task_status': 'completed'});
        w.text = List.filled(30, '这是一段跨页排版的正文。').join();
        w.settings.fullPreview = true;
        final original = (await api.preview('fixture')).single;
        w.pages = [original, original, original];
        w.page = 1;
        w.generation.previewRevision = w.editRevision;
        w.emit();
        Finder keyed(String key) => find.byKey(ValueKey(key));
        if (narrow) {
          await tester.tap(keyed('open-preview'));
          await tester.pumpAndSettle();
        }
        await tester.tap(keyed('live-preview'));
        await tester.pump();
        expect(
          tester.widget<FilterChip>(keyed('live-preview')).selected,
          isTrue,
        );
        await tester.tap(
          keyed(narrow ? 'open-paper' : 'workspace-tool-layout'),
        );
        await tester.pumpAndSettle();
        if (narrow) {
          await tester.tap(keyed('settings-section'));
          await tester.pumpAndSettle();
          await tester.tap(keyed('settings-section-layout').last);
          await tester.pumpAndSettle();
        }
        final slider = keyed('word_spacing-slider');
        await tester.scrollUntilVisible(
          slider,
          180,
          scrollable: find
              .descendant(
                of: find.byType(WorkbenchSettings),
                matching: find.byType(Scrollable),
              )
              .first,
        );
        await tester.ensureVisible(slider);
        await tester.pumpAndSettle();

        if (narrow) expect(keyed('compact-layout-preview'), findsOneWidget);
        if (rejectFirst) api.nextQueueWait = 2;
        final initialSpacing = w.settings.values['word_spacing'];
        final drag = await tester.startGesture(tester.getCenter(slider));
        await drag.moveBy(const Offset(25, 0));
        await tester.pump();
        expect(w.settings.values['word_spacing'], isNot(initialSpacing));
        await tester.pump(const Duration(milliseconds: 110));
        await tester.pump();
        if (rejectFirst) {
          expect(api.submissions.single['preview_page'], '2');
          expect(w.pages[1], same(original));
          await tester.pump(const Duration(seconds: 1));
          expect(api.submissions, hasLength(1));
          await tester.pump(const Duration(seconds: 1));
          await tester.pump(const Duration(milliseconds: 100));
          await tester.pump();
          expect(api.submissions.last, api.submissions.first);
        }
        final accepted = api.submissions.skip(rejectFirst ? 1 : 0);
        expect(accepted.single['preview_page'], '2');
        expect(w.pages, hasLength(3));
        expect(w.pages.first, same(original));
        expect(w.pages[1], isNot(same(original)));
        expect(w.previewStale, isTrue);
        final lastSample = w.pages[1];
        api.previewGate = Completer<void>();
        await drag.moveBy(const Offset(12, 0));
        await tester.pump(const Duration(milliseconds: 110));
        await tester.pump();
        expect(accepted, hasLength(2));
        expect(
          accepted.last['word_spacing'],
          isNot(accepted.first['word_spacing']),
        );
        await drag.moveBy(const Offset(-8, 0));
        await tester.pump();
        await drag.up();
        await tester.pump();
        expect(accepted, hasLength(2));
        expect(w.pages[1], same(lastSample));
        api.previewGate!.complete();
        await tester.pumpAndSettle();
        expect(accepted, hasLength(3));
        expect(accepted.last.containsKey('preview_page'), isFalse);
        expect(accepted.last['full_preview'], 'true');
        expect(
          accepted.last['word_spacing'],
          w.settings.values['word_spacing'],
        );
        // The fake settled document shrank to a single page.
        expect(w.page, 0);
        expect(w.previewStale, isFalse);
      },
    );
  }

  testWidgets('leaving the workbench pauses a pending full live preview', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(1280, 880));
    final api = workspace.api as MobileTestApi;
    Finder keyed(String key) => find.byKey(ValueKey(key));
    await tester.tap(keyed('full-preview'));
    await tester.pumpAndSettle();
    await tester.tap(keyed('live-preview'));
    await tester.pumpAndSettle();
    await tester.enterText(keyed('text-editor'), 'before leaving');
    await tester.pump(const Duration(milliseconds: 400));
    expect(api.submissions, isEmpty);
    await tester.tap(keyed('open-guide'));
    await tester.pump(const Duration(seconds: 1));
    expect(keyed('beginner-guide'), findsOneWidget);
    expect(api.submissions, isEmpty);
    final firstStep = keyed('guide-step-1');
    await tester.ensureVisible(firstStep);
    await tester.tap(firstStep);
    await tester.pump(const Duration(milliseconds: 749));
    expect(api.submissions, isEmpty);
    await tester.pump(const Duration(milliseconds: 1));
    expect(api.submissions.single['text'], 'before leaving');
    expect(api.submissions.single['full_preview'], 'true');
    api.terminal.complete({'task_status': 'completed'});
    await tester.pumpAndSettle();
    expect(api.previewReads, 1);
    expect(keyed('text-editor'), findsOneWidget);
  });

  testWidgets('can prepare a replacement during live preview', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(390, 880));
    final api = workspace.api as MobileTestApi;
    api.terminal.complete({'task_status': 'completed'});
    Finder keyed(String key) => find.byKey(ValueKey(key));
    final l = labels(tester);
    await tester.enterText(keyed('text-editor'), '### 第一段');
    await tester.tap(keyed('open-preview'));
    await tester.pumpAndSettle();
    await tester.tap(keyed('live-preview'));
    await tester.pump(const Duration(milliseconds: 350));
    await tester.pumpAndSettle();
    expect(api.submissions.single['text'], '### 第一段');
    await tester.tap(keyed('back-to-editor'));
    await tester.pumpAndSettle();
    await tester.tap(keyed('editor-tools'));
    await tester.pumpAndSettle();
    final cleanup = find.widgetWithText(ListTile, l.prepareText);
    await tester.ensureVisible(cleanup);
    await tester.pumpAndSettle();
    await tester.tap(cleanup);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, l.apply));
    await waitPreparation(tester);
    expect(workspace.text, '第一段');
    await tester.pump(const Duration(milliseconds: 350));
    expect(api.submissions.map((fields) => fields['text']), ['### 第一段', '第一段']);
    expect(workspace.previewStale, isFalse);

    const replacement = '### 第二段';
    final previousPreview = workspace.generation.previewRevision;
    await tester.enterText(keyed('text-editor'), replacement);
    final previewGate = Completer<void>();
    api.previewGate = previewGate;
    await tester.pump(const Duration(milliseconds: 350));
    expect(api.submissions.last['text'], replacement);
    expect(workspace.busy, isTrue);

    await tester.tap(keyed('editor-tools'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 500));
    await tester.ensureVisible(cleanup);
    await tester.pump();
    expect(tester.widget<ListTile>(cleanup).enabled, isTrue);
    await tester.tap(cleanup);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 500));
    expect(workspace.busy, isTrue);
    await tester.tap(find.widgetWithText(FilledButton, l.apply));
    await tester.pump();
    expect(keyed('stop-text-preparation'), findsOneWidget);

    await waitPreparationWorker(tester);
    expect(workspace.text, '第二段');
    expect(workspace.busy, isTrue);
    previewGate.complete();
    await tester.pump();
    expect(workspace.generation.previewRevision, previousPreview);
    expect(workspace.previewStale, isTrue);
    await tester.pump(const Duration(milliseconds: 350));
    await tester.pumpAndSettle();
    expect(api.submissions.map((fields) => fields['text']), [
      '### 第一段',
      '第一段',
      replacement,
      '第二段',
    ]);
    expect(workspace.previewStale, isFalse);
  });

  testWidgets(
    'toolbar and keyboard redo preserve prepared code during live preview',
    (tester) async {
      final workspace = await openWorkbench(
        tester,
        size: const Size(1440, 900),
      );
      final api = workspace.api as MobileTestApi;
      Finder keyed(String key) => find.byKey(ValueKey(key));
      final input = keyed('text-editor');
      final l = labels(tester);
      const source = r'**Code** `\sqrt{a}` and $\sqrt{b}$';
      final prepared = 'Code ${encodePreparedCode(r'\sqrt{a}')} and √(b)';

      Future<void> historyKey({bool redo = false}) async {
        await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
        if (redo) await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyZ);
        if (redo) await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
        await tester.pump();
      }

      await tester.enterText(input, source);
      if (keyed('editor-tools').evaluate().isNotEmpty) {
        await tester.tap(keyed('editor-tools'));
        await tester.pumpAndSettle();
        final cleanup = find.widgetWithText(ListTile, l.prepareText);
        await tester.ensureVisible(cleanup);
        await tester.tap(cleanup);
      } else {
        await tester.tap(find.widgetWithText(TextButton, l.prepareText));
      }
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(FilledButton, l.apply));
      await waitPreparation(tester);
      expect(workspace.text, prepared);
      await tester.tap(keyed('live-preview'));
      await tester.pump();
      final undo = find.widgetWithText(TextButton, l.undo);
      final redo = find.widgetWithText(TextButton, l.redo);
      await tester.ensureVisible(undo);
      await tester.tap(undo);
      await tester.pump();
      expect(workspace.text, source);
      await tester.showKeyboard(input);
      await historyKey(redo: true);
      expect(workspace.text, prepared);
      expect(api.submissions, isEmpty);

      api.previewGate = Completer<void>();
      api.terminal.complete({'task_status': 'completed'});
      await tester.pump(const Duration(milliseconds: 400));
      expect(api.submissions.single['text'], prepared);
      expect(api.previewReads, 1);
      expect(workspace.busy, isTrue);
      await historyKey();
      expect(workspace.text, source);
      expect(tester.widget<TextButton>(redo).onPressed, isNotNull);
      await tester.tap(redo);
      await tester.pump();
      expect(workspace.text, prepared);
      expect(
        tester.widget<TextField>(input).controller!.text,
        r'Code `\sqrt{a}` and √(b)',
      );
      await tester.showKeyboard(input);
      await historyKey();
      await historyKey(redo: true);
      expect(workspace.text, prepared);
      await historyKey();
      expect(workspace.text, source);
      expect(api.submissions, hasLength(1));

      api.previewGate!.complete();
      await tester.pump();
      expect(workspace.text, source);
      expect(workspace.pages, isEmpty);
      await tester.pump(const Duration(milliseconds: 400));
      await tester.pumpAndSettle();
      expect(api.submissions.map((fields) => fields['text']), [prepared, source]);
      expect(workspace.text, source);
      expect(workspace.previewStale, isFalse);
    },
  );

  testWidgets('page break stays available for live preview only', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(1440, 900));
    final api = workspace.api as MobileTestApi;
    api.terminal.complete({'task_status': 'completed'});
    Finder keyed(String key) => find.byKey(ValueKey(key));
    final pageBreak = find.widgetWithText(ListTile, labels(tester).pageBreak);

    Future<void> openTools() async {
      await tester.ensureVisible(keyed('editor-tools'));
      await tester.tap(keyed('editor-tools'));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 550));
      await tester.scrollUntilVisible(
        pageBreak,
        80,
        scrollable: find
            .descendant(
              of: find.byType(BottomSheet),
              matching: find.byType(Scrollable),
            )
            .first,
      );
      await tester.pump();
    }

    Future<void> closeTools() async {
      await tester.binding.handlePopRoute();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 550));
    }

    await tester.enterText(keyed('text-editor'), 'Page one');
    api.previewGate = Completer<void>();
    await tester.tap(keyed('live-preview'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(api.previewReads, 1);

    await openTools();
    expect(tester.widget<ListTile>(pageBreak).enabled, isTrue);
    await tester.tap(pageBreak);
    await tester.pump();
    expect(workspace.text, 'Page one\n---\n');
    expect(
      tester.widget<FilledButton>(keyed('generate-preview')).onPressed,
      isNull,
    );
    api.previewGate!.complete();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 900));
    await tester.pumpAndSettle();
    expect(api.submissions.last['text'], workspace.text);
    expect(workspace.previewStale, isFalse);

    api.previewGate = Completer<void>();
    await tester.tap(keyed('generate-preview'));
    await tester.pump();
    expect(workspace.busy, isTrue);
    await openTools();
    expect(tester.widget<ListTile>(pageBreak).enabled, isFalse);
    expect(tester.widget<ListTile>(keyed('prepare-text')).enabled, isFalse);
    await closeTools();
    api.previewGate!.complete();
    await tester.pumpAndSettle();

    api.exportGate = Completer<http.Response>();
    await tester.tap(keyed('export-pdf'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 550));
    expect(workspace.busy, isTrue);
    expect(api.submissions.last['pdf_save'], 'true');
    await openTools();
    expect(tester.widget<ListTile>(pageBreak).enabled, isFalse);
    expect(tester.widget<ListTile>(keyed('prepare-text')).enabled, isFalse);
    await closeTools();
    api.exportGate!.completeError(StateError('export fixture closed'));
    await tester.pumpAndSettle();
  });

  for (final manualFirst in [false, true]) {
    testWidgets(
      'live preview retries the same draft after a rejected '
      '${manualFirst ? "manual" : "automatic"} preview and a cooldown click',
      (tester) async {
        final workspace = await openWorkbench(
          tester,
          size: const Size(1440, 900),
        );
        final api = workspace.api as MobileTestApi;
        api.nextQueueWait = 2;
        api.terminal.complete({'task_status': 'completed'});
        final preview = find.byKey(const ValueKey('generate-preview'));
        final editor = find.byKey(const ValueKey('text-editor'));
        await tester.enterText(editor, 'draft');
        await tester.tap(find.byKey(const ValueKey('live-preview')));
        await tester.pump();
        final staleClick = tester.widget<FilledButton>(preview).onPressed!;
        if (manualFirst) {
          await tester.tap(preview);
        } else {
          await tester.pump(const Duration(milliseconds: 350));
        }
        await tester.pump();
        expect(api.submissions, hasLength(1));
        expect(workspace.generation.errorCode, 'queue_full');
        // A callback obtained before the cooldown can still arrive in this frame.
        staleClick();
        expect(tester.widget<FilledButton>(preview).onPressed, isNull);
        await tester.pump(const Duration(seconds: 2));
        await tester.pump(const Duration(milliseconds: 349));
        expect(api.submissions, hasLength(1));
        await tester.pump(const Duration(milliseconds: 1));
        await tester.pumpAndSettle();
        expect(api.submissions.map((s) => s['text']), ['draft', 'draft']);
        expect(api.previewReads, 1);
        expect(workspace.generation.previewRevision, workspace.editRevision);
      },
    );
  }

  for (final importFirst in [true, false]) {
    testWidgets(
      'same-frame import and export honor the first operation ($importFirst)',
      (tester) async {
        final workspace = await openWorkbench(
          tester,
          size: const Size(1440, 900),
        );
        final picker = _HeldImportPicker();
        FilePicker.platform = picker;
        addTearDown(() {
          if (!picker.gate.isCompleted) picker.gate.complete(null);
        });
        final api = workspace.api as MobileTestApi;
        api.terminal.complete({'task_status': 'completed'});
        api.exportGate = Completer<http.Response>();
        final editor = find.byKey(const ValueKey('text-editor'));
        final import = find.widgetWithText(
          TextButton,
          labels(tester).importText,
        );
        final pdf = find.byKey(const ValueKey('export-pdf'));
        var saves = 0;
        const saveChannel =
            'dev.flutter.pigeon.file_saver.FileSaverHostApi.saveAs';
        final messenger = tester.binding.defaultBinaryMessenger;
        messenger.setMockMessageHandler(saveChannel, (_) async {
          saves++;
          return const StandardMessageCodec().encodeMessage(['fixture.pdf']);
        });
        addTearDown(() => messenger.setMockMessageHandler(saveChannel, null));

        await tester.enterText(editor, 'draft');
        await tester.pumpAndSettle();
        if (importFirst) {
          await tester.tap(import);
          expect(picker.calls, 1);
          expect(picker.gate.isCompleted, isFalse);
          // These controls still have the callbacks from the last rendered frame.
          await tester.tap(pdf);
          await tester.tap(find.byKey(const ValueKey('generate-preview')));
          await tester.tap(find.byKey(const ValueKey('export-zip')));
          await tester.pump();
          expect(api.submissions, isEmpty);
          expect(workspace.exportBytes, isNull);
          expect(saves, 0);
          picker.gate.complete(null);
          await tester.pumpAndSettle();
          await tester.tap(pdf);
        } else {
          await tester.tap(pdf);
          await tester.tap(import);
          expect(picker.calls, 0);
        }
        await tester.pump();
        expect(api.submissions, hasLength(1));
        expect(api.submissions.single['pdf_save'], 'true');
        expect(api.submissions.single['text'], 'draft');
        api.exportGate!.complete(http.Response.bytes([37, 80, 68, 70], 200));
        await tester.pumpAndSettle();
        expect(saves, 1);
        expect(api.submissions, hasLength(1));
        expect(workspace.text, 'draft');
        expect(workspace.error, isEmpty);
      },
    );
  }

  testWidgets('generation completion respects navigation and newer edits', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(375, 800));
    final editor = find.byKey(const ValueKey('text-editor'));
    await tester.enterText(editor, 'submitted');
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('generate-preview')));
    await tester.pump();
    expect(workspace.busy, isTrue);
    expect(tester.widget<TextField>(editor).enabled, isTrue);
    await tester.enterText(editor, 'new draft');
    await tester.tap(find.byKey(const ValueKey('open-paper')));
    await tester.pump(const Duration(milliseconds: 300));
    (workspace.api as MobileTestApi).terminal.complete({
      'task_status': 'completed',
    });
    await tester.pumpAndSettle();
    expect(workspace.busy, isFalse);
    expect(workspace.previewStale, isTrue);
    expect(workspace.text, 'new draft');
    expect(find.byKey(const ValueKey('open-export')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('back-to-editor')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('open-preview')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('preview-stale')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('changing layout preserves the paper fields', (tester) async {
    final workspace = await openWorkbench(tester, size: const Size(375, 800));
    final l = labels(tester);
    final before = Map<String, String>.of(workspace.settings.values);
    await tester.tap(find.byKey(const ValueKey('open-paper')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('settings-section')));
    await tester.pumpAndSettle();
    await tester.tap(find.text(l.layout).last);
    await tester.pumpAndSettle();
    final group = find.byKey(const PageStorageKey('settings-layout'));
    final settingsList = find
        .descendant(
          of: find.byType(WorkbenchSettings),
          matching: find.byType(Scrollable),
        )
        .first;
    await tester.scrollUntilVisible(group, 150, scrollable: settingsList);
    await tester.pumpAndSettle();
    for (final label in [l.layoutHomework, l.layoutStandard]) {
      final option = find.text(label);
      await tester.ensureVisible(option);
      await tester.pumpAndSettle();
      await tester.tap(option);
      await tester.pumpAndSettle();
      expect(workspace.settings.values, before);
      expect(tester.takeException(), isNull);
    }
  });

  testWidgets('dragging the writing area updates the current paper layout', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(430, 890));
    final png = await tester.runAsync(() async {
      final recorder = ui.PictureRecorder();
      Canvas(recorder).drawColor(Colors.white, BlendMode.src);
      final picture = recorder.endRecording();
      final image = await picture.toImage(800, 1000);
      try {
        final data = (await image.toByteData(format: ui.ImageByteFormat.png))!;
        return data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes);
      } finally {
        image.dispose();
        picture.dispose();
      }
    });
    final paper = Upload('paper.png', png!);
    workspace.background = paper;
    workspace.emit();
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('open-preview')));
    await tester.pumpAndSettle();
    final adjust = find.byKey(const ValueKey('preview-adjust-paper-area'));
    await tester.runAsync(() async {
      await tester.tap(adjust);
      await Future<void>.delayed(const Duration(milliseconds: 100));
    });
    await tester.pumpAndSettle();
    final surface = find.byKey(const ValueKey('paper-area-image'));
    final box = tester.getRect(surface);
    await tester.timedDragFrom(
      Offset(box.left + box.width * .15, box.top + box.height * .30),
      Offset(box.width * .70, box.height * .42),
      const Duration(milliseconds: 300),
    );
    await tester.pumpAndSettle();
    await tester.timedDragFrom(
      Offset(box.left + box.width * .85, box.top + box.height * .72),
      Offset(0, box.height * .06),
      const Duration(milliseconds: 300),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const ValueKey('paper-area-rows')), '7');
    await tester.pumpAndSettle();
    final apply = find.byKey(const ValueKey('paper-area-apply'));
    await tester.ensureVisible(apply);
    expect(tester.widget<FilledButton>(apply).enabled, isTrue);
    await tester.tap(apply);
    await tester.pumpAndSettle();
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pumpAndSettle();
    expect(apply, findsNothing);
    expect(workspace.background, same(paper));
    expect(workspace.backgroundRuled, isTrue);
    expect(workspace.settings.values, containsPair('line_spacing', '80'));
    expect(workspace.settings.values, containsPair('left_margin', '120'));
    expect(workspace.settings.values, containsPair('top_margin', '220'));
    expect(workspace.settings.values, containsPair('bottom_margin', '200'));

    await tester.runAsync(() async {
      await tester.tap(adjust);
      await Future<void>.delayed(const Duration(milliseconds: 100));
    });
    await tester.pumpAndSettle();
    await tester.tap(find.text('自由圈选'));
    await tester.pumpAndSettle();
    final photo = tester.getRect(surface);
    Offset vertex(double x, double y) =>
        photo.topLeft + Offset(x * photo.width, y * photo.height);
    final path = await tester.startGesture(vertex(.1, .18));
    for (final (x, y) in [
      (.35, .18),
      (.35, .42),
      (.89, .42),
      (.89, .83),
      (.1, .83),
      (.1, .18),
    ]) {
      await path.moveTo(vertex(x, y));
      await tester.pump();
    }
    await path.up();
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const ValueKey('paper-area-rows')), '5');
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pumpAndSettle();
    await tester.ensureVisible(apply);
    await tester.pumpAndSettle();
    expect(tester.widget<FilledButton>(apply).enabled, isTrue);
    expect(apply.hitTestable(), findsOneWidget);
    await tester.tap(apply);
    await tester.pumpAndSettle();
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pumpAndSettle();
    expect(apply, findsNothing);
    expect(
      int.parse(workspace.settings.values['top_margin']!),
      greaterThanOrEqualTo(419),
    );
    expect(int.parse(workspace.settings.values['left_margin']!), lessThan(100));
  });

  testWidgets('system back preserves editor scrolling and undo history', (
    tester,
  ) async {
    await openWorkbench(tester, size: const Size(375, 800));
    final editor = find.byKey(const ValueKey('text-editor'));
    final original = List.generate(80, (i) => '第 $i 行，保留滚动位置。').join('\n');
    await tester.enterText(editor, original);
    await tester.pump(const Duration(milliseconds: 600));
    await tester.enterText(editor, '$original\n新增文字');
    await tester.pump(const Duration(milliseconds: 600));
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pumpAndSettle();
    final scrolling = tester.state<ScrollableState>(
      find.descendant(of: editor, matching: find.byType(Scrollable)),
    );
    scrolling.position.jumpTo(scrolling.position.maxScrollExtent / 2);
    await tester.pumpAndSettle();
    final offset = scrolling.position.pixels;
    expect(offset, greaterThan(0));
    await tester.tap(find.byKey(const ValueKey('open-paper')));
    await tester.pumpAndSettle();
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(editor, findsOneWidget);
    expect(scrolling.position.pixels, closeTo(offset, .1));
    await tester.tap(find.widgetWithText(TextButton, labels(tester).undo));
    await tester.pumpAndSettle();
    expect(tester.widget<TextField>(editor).controller!.text, original);
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'completion does not interrupt continued editing on the same page',
    (tester) async {
      final workspace = await openWorkbench(tester, size: const Size(375, 800));
      final editor = find.byKey(const ValueKey('text-editor'));
      await tester.enterText(editor, 'submitted');
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('generate-preview')));
      await tester.pump();
      await tester.enterText(editor, 'still composing');
      tester.testTextInput.updateEditingValue(
        const TextEditingValue(
          text: 'still composing中文',
          selection: TextSelection.collapsed(offset: 17),
          composing: TextRange(start: 15, end: 17),
        ),
      );
      await tester.pump();
      final state = tester.state<EditableTextState>(
        find.byType(EditableText).first,
      );
      (workspace.api as MobileTestApi).terminal.complete({
        'task_status': 'completed',
      });
      await tester.pumpAndSettle();
      expect(workspace.previewStale, isTrue);
      expect(editor, findsOneWidget);
      final field = tester.widget<TextField>(editor);
      expect(field.controller!.text, 'still composing中文');
      expect(
        field.controller!.value.composing,
        const TextRange(start: 15, end: 17),
      );
      expect(field.focusNode!.hasFocus, isTrue);
      expect(
        tester.state<EditableTextState>(find.byType(EditableText).first),
        same(state),
      );
      expect(tester.takeException(), isNull);
    },
  );

  for (final width in [320.0, 375.0]) {
    for (final locale in [const Locale('zh'), const Locale('en')]) {
      testWidgets(
        'mobile $width ${locale.languageCode} named tools insert a page',
        (tester) async {
          final workspace = await openWorkbench(
            tester,
            size: Size(width, 800),
            locale: locale,
          );
          final l = labels(tester);
          await tester.enterText(
            find.byKey(const ValueKey('text-editor')),
            'First page',
          );
          await tester.tap(find.byKey(const ValueKey('editor-tools')));
          await tester.pumpAndSettle();
          expect(find.text(l.editingToolsHint), findsOneWidget);
          expect(find.widgetWithText(ListTile, l.importText), findsOneWidget);
          expect(find.widgetWithText(ListTile, l.insertImage), findsOneWidget);
          final pageBreak = find.widgetWithText(ListTile, l.pageBreak);
          await tester.scrollUntilVisible(
            pageBreak,
            120,
            scrollable: find
                .descendant(
                  of: find.byType(BottomSheet),
                  matching: find.byType(Scrollable),
                )
                .first,
          );
          await tester.pumpAndSettle();
          expect(find.text(l.pageBreakHelp), findsOneWidget);
          await tester.tap(pageBreak);
          await tester.pumpAndSettle();
          expect(workspace.text, 'First page\n---\n');
          expect(find.byType(BottomSheet), findsNothing);
          expect(tester.takeException(), isNull);
        },
      );
    }
  }

  testWidgets(
    'keyboard edits visible Markdown code and submits intact frames',
    (tester) async {
      final workspace = await openWorkbench(
        tester,
        size: const Size(1280, 900),
      );
      final api = workspace.api as MobileTestApi;
      api.terminal.complete({'task_status': 'completed'});
      const raw = r'代码 `\sqrt{a}` 和 $\sqrt{b}$';
      const shown = r'代码 `\sqrt{a}` 和 √(b)';
      var clipboard = raw;
      final messenger = tester.binding.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.getData') return {'text': clipboard};
        if (call.method == 'Clipboard.setData') {
          clipboard = (call.arguments as Map)['text'] as String;
        }
        return null;
      });
      addTearDown(() {
        messenger.setMockMethodCallHandler(SystemChannels.platform, null);
      });
      final input = find.byKey(const ValueKey('text-editor'));
      final l = labels(tester);
      Future<void> chord(LogicalKeyboardKey key) async {
        await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
        await tester.sendKeyEvent(key);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
        await tester.pump();
      }

      await tester.tap(input);
      await chord(LogicalKeyboardKey.keyV);
      expect(workspace.text, raw);
      await tester.tap(find.byKey(const ValueKey('editor-tools')));
      await tester.pumpAndSettle();
      final cleanup = find.widgetWithText(ListTile, l.prepareText);
      await tester.ensureVisible(cleanup);
      await tester.tap(cleanup);
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(FilledButton, l.apply));
      await waitPreparation(tester);
      final controller = tester.widget<TextField>(input).controller!;
      expect(controller.text, shown);
      expect(
        find.text('${shown.runes.length} ${l.characters}'),
        findsOneWidget,
      );
      await tester.tap(input);
      await chord(LogicalKeyboardKey.keyA);
      await chord(LogicalKeyboardKey.keyC);
      expect(clipboard, shown);

      // Start from the end and backspace immediately inside the visible code
      // delimiter. No caret step or edit can hit a transport control.
      controller.selection = TextSelection.collapsed(offset: shown.length);
      final close = shown.lastIndexOf('`');
      for (var offset = shown.length; offset > close; offset--) {
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
      }
      expect(controller.selection.baseOffset, close);
      await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
      expect(controller.text, shown.replaceRange(close - 1, close, ''));
      expect(workspace.text, '代码 ${encodePreparedCode(r'\sqrt{a')} 和 √(b)');
      tester.testTextInput.updateEditingValue(
        TextEditingValue(
          text: shown.replaceFirst('{a}', '{c}'),
          selection: TextSelection.collapsed(offset: close),
        ),
      );
      await tester.pump();
      final expected = '代码 ${encodePreparedCode(r'\sqrt{c}')} 和 √(b)';
      expect(workspace.text, expected);
      await tester.tap(find.byKey(const ValueKey('generate-preview')));
      await tester.pumpAndSettle();
      expect(api.submissions.single['text'], expected);

      const alternative = '代码 ``x`` 后文';
      await tester.enterText(input, alternative);
      final start = alternative.indexOf('后文');
      controller.selection = TextSelection(
        baseOffset: start,
        extentOffset: start + 2,
      );
      await tester.pump();
      expect(controller.text, alternative);
      final preview = tester.widget<WorkbenchPreview>(
        find.byType(WorkbenchPreview),
      );
      final range = preview.fineSource!.value!;
      expect(workspace.text.substring(range.start, range.end), '后文');
      await tester.pump(const Duration(milliseconds: 500));
    },
  );

  for (final locale in [const Locale('zh'), const Locale('en')]) {
    testWidgets(
      'manual spacing survives until Markdown cleanup ${locale.languageCode}',
      (tester) async {
        final workspace = await openWorkbench(
          tester,
          size: const Size(375, 800),
          locale: locale,
        );
        const manual = '### 第一段\n\n---\n\n第二段 \$x^2\$；代码 `x^2`';
        final input = find.byKey(const ValueKey('text-editor'));
        await tester.enterText(input, manual);
        await tester.pumpAndSettle();
        expect(workspace.text, manual);
        expect(tester.widget<TextField>(input).controller!.text, manual);
        final l = labels(tester);
        Future<void> openCleanup() async {
          await tester.tap(find.byKey(const ValueKey('editor-tools')));
          await tester.pumpAndSettle();
          final cleanup = find.widgetWithText(ListTile, l.prepareText);
          expect(find.widgetWithText(ListTile, l.latex), findsNothing);
          expect(find.widgetWithText(ListTile, l.markdown), findsNothing);
          await tester.ensureVisible(cleanup);
          await tester.pumpAndSettle();
          await tester.tap(cleanup);
          await tester.pumpAndSettle();
        }

        await openCleanup();
        await tester.tap(find.widgetWithText(TextButton, l.cancel));
        await tester.pumpAndSettle();
        expect(workspace.text, manual);
        await openCleanup();
        await tester.tap(find.widgetWithText(FilledButton, l.apply));
        await waitPreparation(tester);
        final prepared = '第一段\n第二段 x²；代码 ${encodePreparedCode('x^2')}';
        expect(workspace.text, prepared);
        await openCleanup();
        await tester.tap(find.widgetWithText(FilledButton, l.apply));
        await waitPreparation(tester);
        expect(workspace.text, prepared);
        final undoButton = find.widgetWithText(TextButton, l.undo);
        await tester.ensureVisible(undoButton);
        await tester.tap(undoButton);
        await tester.pumpAndSettle();
        expect(workspace.text, manual);
        await tester.tap(find.widgetWithText(TextButton, l.redo));
        await tester.pumpAndSettle();
        expect(workspace.text, prepared);
        await tester.enterText(input, '新内容');
        await tester.pumpAndSettle();
        await tester.tap(find.widgetWithText(TextButton, l.redo));
        await tester.pumpAndSettle();
        expect(workspace.text, '新内容');
        expect(tester.takeException(), isNull);
      },
    );
  }

  testWidgets(
    'long text preparation can stop and retry without overwriting a changed source',
    (tester) async {
      final workspace = await openWorkbench(tester, size: const Size(375, 800));
      final l = labels(tester);
      final input = find.byKey(const ValueKey('text-editor'));
      final original = List.filled(
        12000,
        r'$\frac{1}{x^2}+\sqrt{3}$',
      ).join('\n');
      Future<void> start() async {
        await tester.tap(find.byKey(const ValueKey('editor-tools')));
        await tester.pumpAndSettle();
        await tester.tap(find.widgetWithText(ListTile, l.prepareText));
        await tester.pumpAndSettle();
        await tester.tap(find.widgetWithText(FilledButton, l.apply));
        await tester.pump();
      }

      await tester.enterText(input, original);
      await start();
      expect(
        find.byKey(const ValueKey('stop-text-preparation')),
        findsOneWidget,
      );
      await tester.tap(find.byKey(const ValueKey('stop-text-preparation')));
      await waitPreparation(tester);
      expect(workspace.text, original);
      await start();
      workspace.text = 'New source';
      workspace.emit();
      await waitPreparation(tester);
      expect(workspace.text, 'New source');
      await tester.enterText(input, r'**Retry** $x^2$');
      await start();
      await waitPreparation(tester);
      expect(workspace.text, 'Retry x²');
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets('mobile app settings name language and theme actions', (
    tester,
  ) async {
    await openWorkbench(tester, size: const Size(375, 800));
    var l = labels(tester);
    await tester.tap(find.byKey(const ValueKey('app-preferences')));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(ListTile, l.language), findsOneWidget);
    expect(find.widgetWithText(ListTile, l.theme), findsOneWidget);
    await tester.tap(find.widgetWithText(ListTile, l.language));
    await tester.pumpAndSettle();
    expect(
      Localizations.localeOf(
        tester.element(find.byKey(const ValueKey('text-editor'))),
      ).languageCode,
      'en',
    );
    l = labels(tester);
    await tester.tap(find.byKey(const ValueKey('app-preferences')));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(ListTile, l.theme));
    await tester.pumpAndSettle();
    expect(
      Theme.of(tester.element(find.byKey(const ValueKey('text-editor'))))
          .brightness,
      Brightness.dark,
    );
    expect(tester.takeException(), isNull);
  });

  Future<void> openPrepare(WidgetTester tester) async {
    final l = labels(tester);
    final more = find.byKey(const ValueKey('editor-tools'));
    if (more.evaluate().isNotEmpty) {
      await tester.tap(more);
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(ListTile, l.prepareText));
    } else {
      await tester.tap(find.widgetWithText(TextButton, l.prepareText));
    }
    await tester.pumpAndSettle();
  }

  for (final width in [375.0, 1440.0]) {
    testWidgets(
      'pasted integral is prepared from the toolbar at $width px',
      (tester) async {
        final workspace = await openWorkbench(tester, size: Size(width, 900));
        await tester.enterText(
          find.byKey(const ValueKey('text-editor')),
          r'\\[ I(m,n)=\int \cos^m x\sin^n x\\,dx \\]',
        );
        await tester.pumpAndSettle();
        await openPrepare(tester);
        await tester.tap(find.widgetWithText(FilledButton, labels(tester).apply));
        await waitPreparation(tester);
        expect(workspace.text, 'I(m,n)=∫cosᵐ xsinⁿ x dx');
      },
    );
  }

  testWidgets('changing table mode prepares the original and preserves code', (
    tester,
  ) async {
    final workspace = await openWorkbench(tester, size: const Size(1440, 1000));
    final l = labels(tester);
    const original = '代码 `x^2`\n| 变量 | 值 |\n| --- | --- |\n| a | \$x^2\$ |';
    final input = find.byKey(const ValueKey('text-editor'));
    await tester.enterText(input, original);
    await tester.pumpAndSettle();

    await openPrepare(tester);
    await tester.tap(find.widgetWithText(FilledButton, l.apply));
    await waitPreparation(tester);
    expect(workspace.text, contains('⟦'));
    expect(workspace.text, startsWith('代码 ${encodePreparedCode('x^2')}'));
    await openPrepare(tester);
    await tester.tap(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.byType(DropdownButtonFormField<String>),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text(l.listMode).last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, l.apply));
    await waitPreparation(tester);
    expect(workspace.text, startsWith('代码 ${encodePreparedCode('x^2')}'));
    expect(workspace.text, isNot(contains('⟦')));
    expect(workspace.text, contains('x²'));
    await tester.tap(find.widgetWithText(TextButton, l.undo));
    await tester.pumpAndSettle();
    expect(workspace.text, original);
    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'mobile editing survives keyboard with bottom navigation hidden',
    (tester) async {
      final workspace = await openWorkbench(
        tester,
        size: const Size(320, 800),
        locale: const Locale('en'),
      );
      expect(find.byType(NavigationBar), findsNothing);
      final editor = find.byKey(const ValueKey('text-editor'));
      await tester.tap(editor);
      await tester.pumpAndSettle();
      final focus = tester.widget<TextField>(editor).focusNode!;
      final editable = find.descendant(
        of: editor,
        matching: find.byType(EditableText),
      );
      final editingState = tester.state<EditableTextState>(editable);
      expect(focus.hasFocus, isTrue);
      tester.view.viewInsets = const FakeViewPadding(bottom: 300);
      await tester.pumpAndSettle();
      // Exercise the real Scaffold boundary: body descendants see consumed
      // insets, so footer visibility must use the value captured above it.
      expect(MediaQuery.viewInsetsOf(tester.element(editor)).bottom, 0);
      expect(find.byKey(const ValueKey('generate-preview')), findsNothing);
      expect(find.byKey(const ValueKey('export-pdf')), findsNothing);
      expect(find.byKey(const ValueKey('export-zip')), findsNothing);
      expect(focus.hasFocus, isTrue);
      expect(tester.state<EditableTextState>(editable), same(editingState));
      expect(tester.testTextInput.isVisible, isTrue);
      await tester.enterText(editor, 'Keyboard input');
      await tester.pump(const Duration(milliseconds: 500));
      await tester.pumpAndSettle();
      expect(workspace.text, 'Keyboard input');
      expect(focus.hasFocus, isTrue);
      tester.view.viewInsets = FakeViewPadding.zero;
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey('generate-preview')), findsOneWidget);
      expect(find.byKey(const ValueKey('open-paper')), findsOneWidget);
      expect(find.byKey(const ValueKey('open-preview')), findsOneWidget);
      expect(focus.hasFocus, isTrue);
      expect(tester.state<EditableTextState>(editable), same(editingState));
      tester.view.viewInsets = const FakeViewPadding(bottom: 300);
      await tester.pumpAndSettle();
      expect(focus.hasFocus, isTrue);
      expect(find.byType(NavigationBar), findsNothing);
      expect(find.byTooltip(labels(tester).dismissKeyboard), findsOneWidget);
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets('landscape workbench remains usable with larger text', (
    tester,
  ) async {
    final workspace = await openWorkbench(
      tester,
      size: const Size(740, 360),
      locale: const Locale('en'),
      textScale: 1.3,
    );
    await tester.enterText(
      find.byKey(const ValueKey('text-editor')),
      'Landscape',
    );
    await tester.pump(const Duration(milliseconds: 500));
    await tester.pumpAndSettle();
    expect(workspace.text, 'Landscape');
    expect(find.byKey(const ValueKey('editor-tools')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  for (final corruptImage in ['%%%', 'data:image/png;base64,SGVsbG8=']) {
    testWidgets('corrupt illustration stays editable: $corruptImage', (
      tester,
    ) async {
      final workspace = await openWorkbench(tester, size: const Size(375, 800));
      workspace.text = '![插图 1]';
      workspace.images = {'1': corruptImage};
      workspace.emit();
      await tester.pumpAndSettle();
      expect(find.text(labels(tester).imageUnavailable), findsOneWidget);
      expect(find.byKey(const ValueKey('text-editor')), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('generation can be cancelled directly from mobile editor', (
    tester,
  ) async {
    final workspace = await openWorkbench(
      tester,
      size: const Size(375, 800),
      generating: true,
    );
    final cancel = find.byKey(const ValueKey('cancel-generation'));
    expect(cancel, findsOneWidget);
    expect(find.byKey(const ValueKey('text-editor')), findsOneWidget);
    final api = workspace.api as MobileTestApi;
    api.stoppingGate = Completer<void>();
    await tester.tap(cancel);
    await tester.pump();
    expect(workspace.busy, isTrue);
    expect(find.textContaining(labels(tester).stoppingTask), findsOneWidget);
    expect(find.byKey(const ValueKey('cancel-generation')), findsNothing);
    api.stoppingGate!.complete();
    await tester.pumpAndSettle();
    expect((workspace.api as MobileTestApi).cancelled, 'mobile-task');
    expect(workspace.busy, isFalse);
    expect(tester.takeException(), isNull);
  });
}
