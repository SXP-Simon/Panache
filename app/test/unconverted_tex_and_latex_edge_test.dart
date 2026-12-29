import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/utils/unconverted_tex.dart';
import 'package:handwriting_app/widgets/app_notice.dart';
import 'package:handwriting_app/widgets/workbench_editor.dart';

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
  final icons = FontLoader('MaterialIcons')
    ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
  await icons.load();
  if (File('/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf').existsSync()) {
    await loadFont(
      'monospace',
      '/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf',
    );
  } else {
    await loadFont('monospace', '../assets/font_assets/霞鹜文楷.ttf');
  }
}

void main() {
  group('Track 7 bare LaTeX edge-case fixes', () {
    test('handles delim sizing commands \\big \\Big \\bigg \\Bigg variants', () {
      final out = convertLatex(r'求 \Bigl( x + 1 \Bigr) + \big| y \big| 的值');
      expect(out, isNot(contains(r'\Bigl')));
      expect(out, isNot(contains(r'\Bigr')));
      expect(out, isNot(contains(r'\big')));
      expect(out, contains('( x + 1 )'));
    });

    test('handles unbraced single-letter arguments \\frac x y and \\sqrt x', () {
      final out = convertLatex(r'已知 \frac x y = \sqrt x，求 y。');
      expect(out, isNot(contains(r'\frac')));
      expect(out, isNot(contains(r'\sqrt')));
      expect(out, contains('(x)/(y)'));
      expect(out, contains('√(x)'));
      // Multi-letter prose after \frac should still bail out cleanly
      final prose = convertLatex(r'\frac hello world');
      expect(prose, contains(r'\frac'));
    });

    test('handles bracketed scripts [x+1]^2 without breaking plain brackets', () {
      final out = convertLatex(r'计算 [x+1]^2 与普通 [说明] 文字');
      expect(out, contains('[x+1]²'));
      expect(out, contains('[说明]'));
    });

    test('handles multi-letter ^ superscripts like dx^2 and sin^2 x while keeping snake_case', () {
      final out = convertLatex(r'计算 sin^2 x + cos^2 x = 1 与 dx^2，保留 foo_bar 变量');
      expect(out, contains('sin² x'));
      expect(out, contains('cos² x'));
      expect(out, contains('dx²'));
      expect(out, contains('foo_bar'));
    });

    test('handles split, multline*, flalign*, and dcases environments', () {
      final splitOut = convertLatex(r'$$\begin{split} a &= b + c \\ &= d \end{split}$$');
      expect(splitOut, isNot(contains(r'\begin{split}')));
      expect(splitOut, contains('a=b+c'));
      expect(splitOut, contains('=d'));

      final dcasesOut = convertLatex(
        r'$$f(x) = \begin{dcases} \frac{1}{x} & x > 0 \\ 0 & x = 0 \end{dcases}$$',
      );
      expect(dcasesOut, isNot(contains(r'\begin{dcases}')));
      expect(dcasesOut, contains('cases:'));
    });

    test('handles \\bm, \\boldsymbol, \\textbf, \\textrm and \\substack in script mode', () {
      final bmOut = convertLatex(r'向量 \bm{v} = \boldsymbol{a} + \textbf{b}');
      expect(bmOut, isNot(contains(r'\bm')));
      expect(bmOut, isNot(contains(r'\boldsymbol')));
      expect(bmOut, isNot(contains(r'\textbf')));

      final subOut = convertLatex(r'$$\sum_{\substack{1 \le i \le n \\ i \ne j}} a_i$$');
      expect(subOut, isNot(contains(r'\substack')));
      expect(subOut, contains('1≤i≤n, i≠j'));
    });
  });

  group('Track 7 unconverted TeX diagnostic scanner', () {
    test('detects leftover TeX commands and delimiters while skipping code, URLs, paths, currency and ⟦...⟧', () {
      const sample =
          '正文结果：a = 1，价格 \$100，路径 C:\\Users\\test\\note.txt，'
          '代码 `\\frac{1}{2}`，结构 ⟦ cases: x  x>0 ; 0  x=0 ⟧，'
          '残留命令 \\customop{x} 以及未闭合 \\begin{weirdenv} 和 \$x+1';
      final spans = findUnconvertedTexSpans(sample);
      final snippets = spans.map((s) => s.snippet).toList();
      expect(snippets, contains(r'\customop{x}'));
      expect(snippets, contains(r'\begin{weirdenv}'));
      expect(snippets, contains(r'$'));
      expect(snippets, isNot(contains(r'\frac{1}{2}')));
      expect(snippets, isNot(contains(r'\Users')));
      for (final span in spans) {
        expect(sample.substring(span.start, span.end), span.snippet);
      }
    });
  });

  testWidgets('unconverted-TeX banner displays chips, jumps cursor on tap, and dismisses cleanly', (t) async {
    const sample = '1. 化简结果：f(x) = x² + 1。\n2. 特殊宏残留：\\mycustom{a,b} 与 \\begin{unknown} x \\end{unknown}。';
    final spans = findUnconvertedTexSpans(sample);
    expect(spans.length, greaterThanOrEqualTo(2));

    final controller = TextEditingController(text: sample);
    final focusNode = FocusNode();
    final undo = UndoHistoryController();
    addTearDown(() {
      controller.dispose();
      focusNode.dispose();
      undo.dispose();
    });

    var currentSpans = spans;
    await t.pumpWidget(
      MaterialApp(
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        theme: handwritingTheme(Brightness.light),
        home: Scaffold(
          body: StatefulBuilder(
            builder: (context, setState) {
              return WorkbenchEditor(
                controller: controller,
                focusNode: focusNode,
                undo: undo,
                locked: false,
                toolbar: const SizedBox(height: 36, child: Text('工具栏')),
                images: const {},
                onChanged: (_) {},
                unconvertedTexSpans: currentSpans,
                onCopyUnconvertedTexAiPrompt: () {
                  final prompt = buildUnconvertedTexAiPrompt(
                    controller.text,
                    currentSpans,
                  );
                  expect(prompt, contains(currentSpans.first.snippet));
                  expect(prompt, contains('标准基础 LaTeX'));
                  AppNotice.show(context, 'copied-ai-prompt');
                },
                onJumpToUnconvertedTex: (span) {
                  controller.selection = TextSelection(
                    baseOffset: span.start,
                    extentOffset: span.end,
                  );
                  focusNode.requestFocus();
                },
                onDismissUnconvertedTex: () =>
                    setState(() => currentSpans = const []),
              );
            },
          ),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('unconverted-tex-banner')), findsOneWidget);
    expect(find.byKey(const ValueKey('unconverted-tex-fix-hints')), findsOneWidget);
    expect(
      find.byKey(const ValueKey('copy-unconverted-tex-ai-prompt')),
      findsOneWidget,
    );

    await t.tap(find.byKey(const ValueKey('copy-unconverted-tex-ai-prompt')));
    await t.pumpAndSettle();
    expect(find.text('copied-ai-prompt'), findsOneWidget);

    await t.tap(find.byKey(const ValueKey('unconverted-tex-chip-0')));
    await t.pumpAndSettle();

    expect(find.text('copied-ai-prompt'), findsNothing);
    expect(controller.selection.baseOffset, spans[0].start);
    expect(controller.selection.extentOffset, spans[0].end);
    expect(
      controller.text.substring(
        controller.selection.start,
        controller.selection.end,
      ),
      spans[0].snippet,
    );

    await t.tap(find.byKey(const ValueKey('dismiss-unconverted-tex')));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('unconverted-tex-banner')), findsNothing);
  });

  test('buildUnconvertedTexAiPrompt includes categorized rules and context in zh and en', () {
    const sample =
        '1. 已知 \\mycustom{a,b} 与 \\begin{unknownenv} x \\end{unknownenv}，多余 \\[ 未闭合。';
    final spans = findUnconvertedTexSpans(sample);
    final zh = buildUnconvertedTexAiPrompt(sample, spans, chinese: true);
    expect(zh, contains(r'\mycustom{a,b}'));
    expect(zh, contains(r'\begin{unknownenv}'));
    expect(zh, contains('aligned'));
    expect(zh, contains('标准基础 LaTeX'));
    expect(zh, contains('定界符'));
    expect(zh, contains(sample));

    final en = buildUnconvertedTexAiPrompt(sample, spans, chinese: false);
    expect(en, contains(r'\mycustom{a,b}'));
    expect(en, contains('aligned'));
    expect(en, contains('unmatched math delimiters'));
    expect(en, contains(sample));
  });

  testWidgets('unconverted-TeX AI banner fits narrow 320px @ 2.0x text scale without overflow', (t) async {
    const sample = '结果 \\mycustom{a,b} 与 \\begin{unknownenv} x \\end{unknownenv}';
    final spans = findUnconvertedTexSpans(sample);
    final controller = TextEditingController(text: sample);
    final focusNode = FocusNode();
    final undo = UndoHistoryController();
    addTearDown(controller.dispose);
    addTearDown(focusNode.dispose);
    addTearDown(undo.dispose);

    t.view.devicePixelRatio = 1.0;
    t.view.physicalSize = const Size(320, 800);
    addTearDown(t.view.resetDevicePixelRatio);
    addTearDown(t.view.resetPhysicalSize);

    await t.pumpWidget(
      MaterialApp(
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        theme: handwritingTheme(Brightness.light),
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context).copyWith(
            textScaler: const TextScaler.linear(2.0),
          ),
          child: child!,
        ),
        home: Scaffold(
          body: WorkbenchEditor(
            controller: controller,
            focusNode: focusNode,
            undo: undo,
            locked: false,
            toolbar: const SizedBox(height: 36),
            images: const {},
            onChanged: (_) {},
            unconvertedTexSpans: spans,
            onCopyUnconvertedTexAiPrompt: () {},
            onJumpToUnconvertedTex: (_) {},
            onDismissUnconvertedTex: () {},
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(
      find.byKey(const ValueKey('copy-unconverted-tex-ai-prompt')),
      findsOneWidget,
    );
  });

  testWidgets('capture visual screenshots for Track 7 unconverted-TeX banner', (t) async {
    final outDir = Platform.environment['TRACK7_CAPTURE_DIR'];
    if (outDir == null || outDir.isEmpty) return;
    await t.runAsync(_loadAppFonts);
    Directory(outDir).createSync(recursive: true);

    const sample =
        '1. 已自动转换的常见公式：\n'
        '   (x)/(y) = √(x)，sin² x + cos² x = 1，[x+1]²，dx²，\n'
        '   ∑_(1 ≤ i ≤ n, i ≠ j) aᵢ，⟦ cases: (1)/(x)  x > 0 ; 0  x = 0 ⟧\n\n'
        '2. 无法自动转换的自定义宏与未知环境：\n'
        '   结果记作 \\mycustom{a,b}，并在 \\begin{unknownenv} x + y \\end{unknownenv} 中验证。';
    final spans = findUnconvertedTexSpans(sample);

    for (final (name, theme, size) in [
      ('track7_banner_light.png', handwritingTheme(Brightness.light), const Size(1080, 1080)),
      ('track7_banner_dark.png', handwritingTheme(Brightness.dark), const Size(1080, 1080)),
      ('track7_banner_mobile.png', handwritingTheme(Brightness.light), const Size(585, 1170)),
    ]) {
      final controller = TextEditingController(text: sample);
      final focusNode = FocusNode();
      final undo = UndoHistoryController();
      controller.selection = TextSelection(
        baseOffset: spans.first.start,
        extentOffset: spans.first.end,
      );
      final boundaryKey = GlobalKey();
      t.view.devicePixelRatio = 1.5;
      t.view.physicalSize = size;
      addTearDown(t.view.resetDevicePixelRatio);
      addTearDown(t.view.resetPhysicalSize);

      await t.pumpWidget(
        MaterialApp(
          key: ValueKey(name),
          debugShowCheckedModeBanner: false,
          locale: const Locale('zh'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          theme: theme,
          home: RepaintBoundary(
            key: boundaryKey,
            child: Scaffold(
              body: Padding(
                padding: const EdgeInsets.all(14),
                child: WorkbenchEditor(
                  controller: controller,
                  focusNode: focusNode,
                  undo: undo,
                  locked: false,
                  toolbar: Wrap(
                    spacing: 8,
                    children: [
                      FilledButton.tonalIcon(
                        onPressed: () {},
                        icon: const Icon(Icons.auto_fix_high_outlined, size: 18),
                        label: const Text('整理文本'),
                      ),
                      OutlinedButton.icon(
                        onPressed: () {},
                        icon: const Icon(Icons.upload_file_outlined, size: 18),
                        label: const Text('导入文档'),
                      ),
                    ],
                  ),
                  images: const {},
                  onChanged: (_) {},
                  unconvertedTexSpans: spans,
                  onCopyUnconvertedTexAiPrompt: () {},
                  onJumpToUnconvertedTex: (_) {},
                  onDismissUnconvertedTex: () {},
                ),
              ),
            ),
          ),
        ),
      );
      focusNode.requestFocus();
      await t.pump();
      await t.pump(const Duration(milliseconds: 50));

      final bytes = await t.runAsync(() async {
        final boundary =
            boundaryKey.currentContext!.findRenderObject()!
                as RenderRepaintBoundary;
        final image = await boundary.toImage(pixelRatio: 1.5);
        final byteData = await image.toByteData(format: ui.ImageByteFormat.png);
        image.dispose();
        return byteData!.buffer.asUint8List();
      });
      File('$outDir/$name').writeAsBytesSync(bytes!);
      controller.dispose();
      focusNode.dispose();
      undo.dispose();
    }
  });
}

