@TestOn('vm')
library;

import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/screens/dialogs/tex_packages_dialog.dart';
import 'package:handwriting_app/screens/dialogs/tex_packages/playground_tab.dart'
    show playgroundExample;
import 'package:handwriting_app/screens/dialogs/text_tools_dialogs.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/utils/latex.dart';
import 'package:handwriting_app/tex_packages/tex_package_ai_prompt.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';

import 'workspace_test.dart' show ControlledApi, MemoryStorage;

const imported = TexPackage(
  id: 'custom.lab',
  name: 'Lab notes',
  macros: [TexMacroRule(command: 'lab', args: 1, template: 'L_{#1}')],
  examples: [TexPackageExample(input: r'\lab{x}')],
);

Future<void> host(
  WidgetTester t,
  void Function(BuildContext) open, {
  Size size = const Size(1200, 800),
  ThemeMode? themeMode,
  Locale locale = const Locale('en'),
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = size;
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    MaterialApp(
      theme: handwritingTheme(Brightness.light),
      darkTheme: handwritingTheme(Brightness.dark),
      themeMode: themeMode,
      locale: locale,
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      home: Scaffold(
        body: Builder(
          builder: (c) =>
              TextButton(onPressed: () => open(c), child: const Text('Open')),
        ),
      ),
    ),
  );
  await t.tap(find.text('Open'));
  await t.pumpAndSettle();
}

Finder field(String label) => find.byWidgetPredicate(
  (w) => w is TextField && w.decoration?.labelText == label,
);
Future<void> reveal(WidgetTester t, Finder f) async {
  if (f.evaluate().isEmpty) {
    final list = find
        .descendant(
          of: find.byType(ListView).first,
          matching: find.byType(Scrollable),
        )
        .first;
    final position = t.state<ScrollableState>(list).position;
    while (f.evaluate().isEmpty && position.extentAfter > 0) {
      position.jumpTo(
        (position.pixels + 320).clamp(0, position.maxScrollExtent),
      );
      await t.pump();
    }
  }
  await t.ensureVisible(f.first);
  await t.pumpAndSettle();
}

Future<void> press(WidgetTester t, String text) async {
  final f = find.text(text);
  await reveal(t, f);
  await t.tap(f.first);
  await t.pumpAndSettle();
}

void main() {
  late Workspace w;
  setUp(() => w = Workspace(storage: MemoryStorage(), api: ControlledApi()));
  tearDown(() => w.dispose());

  for (final width in [360.0, 1200.0]) {
    for (final language in ['en', 'zh']) {
      for (final mode in [ThemeMode.light, ThemeMode.dark]) {
        testWidgets('guide and clipboard at $width in $language, $mode', (
          t,
        ) async {
          String? clipboard;
          final messenger = t.binding.defaultBinaryMessenger;
          messenger.setMockMethodCallHandler(SystemChannels.platform, (
            call,
          ) async {
            if (call.method == 'Clipboard.setData') {
              clipboard = call.arguments['text'] as String;
            }
            return null;
          });
          addTearDown(
            () => messenger.setMockMethodCallHandler(
              SystemChannels.platform,
              null,
            ),
          );
          w.saveCustomTexPackage(imported, enabled: true);
          await host(
            t,
            (c) => showTexPackagesDialog(c, workspace: w),
            size: Size(width, 740),
            locale: Locale(language),
            themeMode: mode,
          );
          final l = AppLocalizations.of(t.element(find.byType(TabBar)))!;
          await press(t, l.texGuide);
          expect(find.text(l.texGuideTitle), findsOneWidget);
          expect(t.takeException(), isNull);
          final prompt = buildTexPackageAiPrompt(
            zh: language == 'zh',
            installedPackages: w.allTexPackages,
          );
          expect(
            find.byWidgetPredicate(
              (w) => w is SelectableText && w.data == prompt,
            ),
            findsOneWidget,
          );
          for (final (label, expected, feedback) in [
            (l.texCopyPrompt, prompt, l.texPromptCopied),
            (
              l.texCopyTemplate,
              minimalTexPackageTemplateJson(),
              l.texTemplateCopied,
            ),
          ]) {
            await press(t, label);
            expect(clipboard, expected);
            expect(find.text(feedback), findsOneWidget);
            expect(t.takeException(), isNull);
            await t.pump(const Duration(seconds: 5));
            await t.pumpAndSettle();
          }
        });
      }
    }
  }

  testWidgets('switch, copy, edit and enable a built-in macro package', (
    t,
  ) async {
    await host(t, (c) => showTexPackagesDialog(c, workspace: w));
    expect(w.enabledTexPackageIds, hasLength(10));
    await t.enterText(
      field('Search names, IDs, descriptions or commands'),
      'probability',
    );
    await t.pumpAndSettle();
    await t.tap(find.byType(Switch));
    await t.pumpAndSettle();
    expect(w.enabledTexPackageIds, isNot(contains('panache.probability')));
    await press(t, 'Create a copy');
    await t.enterText(field('Name').first, 'Course statistics');
    final template = field('Expansion template');
    await reveal(t, template);
    await t.enterText(template.first, 'Z(#1)');
    await press(t, 'Save and enable');
    expect(find.text('Library').hitTestable(), findsOneWidget);
    expect(
      w.activeTexPackages.map((p) => p.name),
      contains('Course statistics'),
    );
    expect(convertLatex(r'\expect{x}', packages: w.activeTexPackages), 'Z(x)');
    await reveal(t, find.text('Course statistics'));
  });

  testWidgets(
    'form and JSON share a draft, block errors and save a drawing template',
    (t) async {
      await host(t, (c) => showTexPackagesDialog(c, workspace: w));
      await press(t, 'New package');
      await press(t, 'JSON source');
      final jsonField = field('JSON source');
      await t.enterText(jsonField, '{');
      await press(t, 'Visual form');
      expect(jsonField, findsOneWidget);
      final bad = imported.toJson()..['id'] = 'BAD ID';
      (bad['macros'] as List).first['template'] = '';
      await t.enterText(jsonField, jsonEncode(bad));
      await press(t, 'Visual form');
      final error = find.textContaining(
        'A macro requires an expansion template',
      );
      await reveal(t, error);
      expect(
        t.widget<Text>(error).data,
        contains('Invalid package identifier'),
      );
      expect(
        t
            .widget<FilledButton>(
              find.widgetWithText(FilledButton, 'Save and enable'),
            )
            .onPressed,
        isNull,
      );
      final list = find
          .descendant(
            of: find.byType(ListView).first,
            matching: find.byType(Scrollable),
          )
          .first;
      t.state<ScrollableState>(list).position.jumpTo(0);
      await t.pumpAndSettle();
      await press(t, 'Reaction arrows');
      await press(t, 'Test draft');
      expect(
        find.byWidgetPredicate(
          (v) => v is SelectableText && (v.data ?? '').contains('⟦ arrow:'),
        ),
        findsOneWidget,
      );
      expect(w.enabledTexPackageIds, isNot(contains('custom.reaction')));
      await press(t, 'Editor');
      await press(t, 'Save and enable');
      expect(w.enabledTexPackageIds, contains('custom.reaction'));
    },
  );

  testWidgets(
    'file and pasted JSON imports, diagnostics and custom-only export',
    (t) async {
      String? filename, content;
      await host(
        t,
        (c) => showTexPackagesDialog(
          c,
          workspace: w,
          onPickJsonFile: () async => imported.toPrettyJson(),
          onSaveJsonFile: (n, s) async {
            filename = n;
            content = s;
          },
        ),
      );
      await press(t, 'Import JSON file');
      expect(w.enabledTexPackageIds, contains(imported.id));
      for (final source in [
        '{',
        imported.copyWith(id: 'custom.paste').toPrettyJson(),
      ]) {
        await press(t, 'Import pasted JSON');
        await t.enterText(field('JSON source'), source);
        await t.tap(find.widgetWithText(FilledButton, 'Import pasted JSON'));
        await t.pumpAndSettle();
        if (source == '{') {
          expect(
            find.textContaining('Invalid TeX package JSON'),
            findsOneWidget,
          );
        }
      }
      expect(w.enabledTexPackageIds, contains('custom.paste'));
      await press(t, 'Export custom packages');
      expect(filename, 'custom.panache-tex.json');
      expect((jsonDecode(content!)['packages'] as List).map((p) => p['id']), [
        imported.id,
        'custom.paste',
      ]);
    },
  );

  for (final width in [360.0, 760.0, 1200.0, 1280.0]) {
    testWidgets('live previews and insertion at width $width', (t) async {
      String? inserted;
      w.saveCustomTexPackage(imported, enabled: true);
      await host(
        t,
        (c) => showTexPackagesDialog(
          c,
          workspace: w,
          onInsertText: (s) => inserted = s,
        ),
        size: Size(width, width == 360 ? 720 : 800),
      );
      await press(t, 'Editor');
      await press(t, 'Playground');
      const snippet = r'$\lab{x}$ and $\ce{A <=>[H2O][OH-] B}$';
      await t.enterText(
        find.byWidgetPredicate(
          (w) => w is TextField && w.decoration?.hintText == playgroundExample,
        ),
        snippet,
      );
      await t.pumpAndSettle();
      expect(find.byType(Math), findsNWidgets(2));
      expect(
        find.byWidgetPredicate(
          (v) =>
              v is SelectableText &&
              (v.data ?? '').contains('⟦ arrow: <=> ; above=H₂O ; below=OH⁻ ⟧'),
        ),
        findsOneWidget,
      );
      expect(find.text(r'\lab'), findsOneWidget);
      await press(t, 'Insert into editor');
      expect(inserted, snippet);
      expect(t.takeException(), isNull);
    });
  }

  for (final width in [360.0, 760.0, 1200.0, 1280.0]) {
    for (final theme in [ThemeMode.light, ThemeMode.dark]) {
      for (final lang in ['en', 'zh']) {
        testWidgets('Gallery, studio and playground • $width $theme $lang', (
          t,
        ) async {
          await host(
            t,
            (c) => showTexPackagesDialog(c, workspace: w),
            size: Size(width, 800),
            themeMode: theme,
            locale: Locale(lang),
          );
          final l = AppLocalizations.of(t.element(find.byType(TabBar)))!;
          final name = lang == 'en' ? 'mhchem Reaction Arrows' : '化学反应箭头';
          await reveal(t, find.text(name));
          expect(find.text(w.activeTexPackages.first.name), findsNothing);
          expect(t.takeException(), isNull);
          await press(t, l.texEditor);
          await reveal(t, field(l.texId));
          expect(t.takeException(), isNull);
          await press(t, l.texJson);
          await reveal(t, field(l.texJson));
          await t.enterText(field(l.texJson), '{');
          await t.pumpAndSettle();
          expect(find.textContaining(l.texIssueJson), findsOneWidget);
          expect(t.takeException(), isNull);
          await press(t, l.texPlay);
          expect(find.text(l.texHandwrittenOffline), findsOneWidget);
          expect((w.api as ControlledApi).submittedFields, isNull);
          expect(t.takeException(), isNull);
        });
      }
    }
  }
  testWidgets('Category filters combine with a clearable search', (t) async {
    w.saveCustomTexPackage(imported, enabled: false);
    await host(t, (c) => showTexPackagesDialog(c, workspace: w));
    for (final (label, expected) in [
      ('Enabled · 10', 'mhchem Reaction Arrows'),
      ('Custom · 1', 'Lab notes'),
      ('Built-in · 10', 'mhchem Reaction Arrows'),
      ('All · 11', 'mhchem Reaction Arrows'),
    ]) {
      await press(t, label);
      expect(
        t.widget<ChoiceChip>(find.widgetWithText(ChoiceChip, label)).selected,
        isTrue,
      );
      expect(find.text(expected), findsOneWidget);
      if (label.startsWith('Custom')) {
        expect(find.text('mhchem Reaction Arrows'), findsNothing);
      }
    }
    await t.enterText(
      field('Search names, IDs, descriptions or commands'),
      'no-match',
    );
    await t.pumpAndSettle();
    expect(find.text('No matching packages'), findsOneWidget);
    await t.tap(find.byTooltip('Clear search'));
    await t.pumpAndSettle();
    expect(find.text('mhchem Reaction Arrows'), findsOneWidget);
  });
  testWidgets('Connected playground renders its own debounced PNG', (t) async {
    final api = ControlledApi();
    w.api = api;
    w.connected = true;
    await host(t, (c) => showTexPackagesDialog(c, workspace: w));
    await t.tap(find.text('Playground'));
    await t.pump();
    await t.enterText(
      find.byWidgetPredicate(
        (w) => w is TextField && w.decoration?.hintText == playgroundExample,
      ),
      'first',
    );
    await t.pump(const Duration(milliseconds: 300));
    await t.enterText(
      find.byWidgetPredicate(
        (w) => w is TextField && w.decoration?.hintText == playgroundExample,
      ),
      'second',
    );
    await t.pump();
    await t.pump(const Duration(milliseconds: 449));
    expect(api.submittedFields, isNull);
    await t.pump(const Duration(milliseconds: 1));
    expect(api.submittedFields, containsPair('text', 'second'));
    expect(api.submittedFields, containsPair('width', '720'));
    expect(api.submittedFields, containsPair('ink_layers', 'false'));
    expect(api.submittedFields, containsPair('transparent_background', 'true'));
    expect(api.submittedFields, isNot(contains('paper_pattern')));
    final png = base64Decode(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4////fwAJ+wP9KobjigAAAABJRU5ErkJggg==',
    );
    api.submission.complete('specimen');
    api.rendered.complete([png]);
    await t.pumpAndSettle();
    expect(
      t
          .widgetList<Image>(find.byType(Image))
          .where((image) => image.image is MemoryImage)
          .single
          .image,
      isA<MemoryImage>().having((m) => m.bytes, 'PNG', png),
    );
    expect(w.pages, isEmpty);
    expect(w.previewTaskId, isNull);
    expect(w.generation.available, isTrue);
  });

  testWidgets('English dark theme renders all tabs at mobile width', (t) async {
    await host(
      t,
      (c) => showTexPackagesDialog(c, workspace: w),
      size: const Size(360, 720),
      themeMode: ThemeMode.dark,
    );
    expect(
      Theme.of(t.element(find.text('Library'))).brightness,
      Brightness.dark,
    );
    expect(
      find.text(
        'Enabled packages apply automatically to Prepare Text, Formula Preview, and Render Preview without breaking built-in LaTeX.',
      ),
      findsOneWidget,
    );
    expect(t.takeException(), isNull);
    await press(t, 'Editor');
    expect(find.text('Visual form'), findsOneWidget);
    expect(find.text('Save and enable'), findsOneWidget);
    expect(t.takeException(), isNull);
    await press(t, 'Playground');
    expect(
      find.byWidgetPredicate(
        (w) => w is TextField && w.decoration?.hintText == playgroundExample,
      ),
      findsOneWidget,
    );
    expect(find.text('Formula preview'), findsOneWidget);
    expect(find.text('Handwriting engine output'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('library reports conflicts between imported enabled packages', (
    t,
  ) async {
    final first = imported.copyWith(
      id: 'custom.first',
      name: 'First package',
      macros: const [
        TexMacroRule(command: r'\foo', args: 1, template: 'A(#1)'),
      ],
    );
    final second = imported.copyWith(
      id: 'custom.second',
      name: 'Second package',
      macros: const [
        TexMacroRule(command: r'\foo', args: 1, template: 'B(#1)'),
      ],
    );
    expect(
      w.importTexPackagesJson(first.toPrettyJson()).imported,
      hasLength(1),
    );
    expect(
      w.importTexPackagesJson(second.toPrettyJson()).imported,
      hasLength(1),
    );
    expect(
      w.enabledTexPackageIds,
      containsAll(['custom.first', 'custom.second']),
    );
    await host(t, (c) => showTexPackagesDialog(c, workspace: w));
    final banner = find.textContaining(
      'A later package overrides this command',
    );
    expect(banner, findsOneWidget);
    final text = t.widget<Text>(banner).data!;
    expect(text, contains('custom.first'));
    expect(text, contains('custom.second'));
    expect(text, contains(r'\foo'));
  });

  testWidgets('deleting a custom package requires confirmation', (t) async {
    w.saveCustomTexPackage(imported, enabled: true);
    await host(t, (c) => showTexPackagesDialog(c, workspace: w));
    final card = find.byKey(const ValueKey('custom.lab'));
    await reveal(t, card);
    final delete = find.descendant(of: card, matching: find.text('Delete'));
    await reveal(t, delete);
    await t.tap(delete);
    await t.pumpAndSettle();
    expect(find.text('Delete package Lab notes?'), findsOneWidget);
    await t.tap(find.text('Cancel').last);
    await t.pumpAndSettle();
    expect(w.allTexPackages.map((p) => p.id), contains(imported.id));
    await t.tap(delete);
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(FilledButton, 'Delete'));
    await t.pumpAndSettle();
    expect(w.allTexPackages.map((p) => p.id), isNot(contains(imported.id)));
    expect(find.byKey(const ValueKey('custom.lab')), findsNothing);
  });

  testWidgets(
    'restore defaults clears custom packages and restores selection',
    (t) async {
      final defaults = Set<String>.of(w.enabledTexPackageIds);
      w.saveCustomTexPackage(imported, enabled: true);
      w.setTexPackageEnabled('panache.mhchem-arrows', false);
      await host(t, (c) => showTexPackagesDialog(c, workspace: w));
      await press(t, 'Restore defaults');
      expect(
        find.text(
          'Delete all custom packages and restore the default selection?',
        ),
        findsOneWidget,
      );
      await t.tap(find.widgetWithText(FilledButton, 'Restore defaults'));
      await t.pumpAndSettle();
      expect(w.allTexPackages.where((p) => !p.builtIn), isEmpty);
      expect(w.enabledTexPackageIds, defaults);
      expect(w.enabledTexPackageIds, contains('panache.mhchem-arrows'));
    },
  );

  testWidgets('editing a custom package ID and template updates playground', (
    t,
  ) async {
    w.saveCustomTexPackage(imported, enabled: true);
    await host(t, (c) => showTexPackagesDialog(c, workspace: w));
    final card = find.byKey(const ValueKey('custom.lab'));
    await reveal(t, card);
    final edit = find.descendant(of: card, matching: find.text('Edit'));
    await reveal(t, edit);
    await t.tap(edit);
    await t.pumpAndSettle();
    await t.enterText(field('Package ID'), 'custom.updated');
    final template = field('Expansion template');
    await reveal(t, template);
    await t.enterText(template.first, 'Z(#1)');
    await press(t, 'Save and enable');
    expect(w.allTexPackages.map((p) => p.id), isNot(contains('custom.lab')));
    expect(w.enabledTexPackageIds, contains('custom.updated'));
    expect(convertLatex(r'\lab{x}', packages: w.activeTexPackages), 'Z(x)');
    await press(t, 'Playground');
    await t.enterText(
      find.byWidgetPredicate(
        (w) => w is TextField && w.decoration?.hintText == playgroundExample,
      ),
      r'\lab{x}',
    );
    await t.pumpAndSettle();
    expect(
      find.byWidgetPredicate((v) => v is SelectableText && v.data == 'Z(x)'),
      findsOneWidget,
    );
    expect(t.takeException(), isNull);
  });

  testWidgets('prepare dialog refreshes enabled packages after management', (
    t,
  ) async {
    await host(
      t,
      (c) => showPrepareTextDialog(
        c,
        initialMode: 'latex',
        activePackages: w.activeTexPackages,
        onManagePackages: () async => [imported],
      ),
    );
    expect(find.widgetWithText(Chip, 'mhchem Reaction Arrows'), findsOneWidget);
    await press(t, 'Manage TeX packages');
    expect(find.widgetWithText(Chip, imported.name), findsOneWidget);
  });
}
