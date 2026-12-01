@TestOn('vm')
library;

import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/screens/dialogs/text_preview_dialog.dart';
import 'package:handwriting_app/screens/editor_preparation.dart';
import 'package:handwriting_app/services/tex_package_store.dart';
import 'package:handwriting_app/services/text_preparation/prepare.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/tex_packages/tex_package.dart';
import 'package:handwriting_app/tex_packages/tex_package_builtins.dart';

import 'workspace_test.dart' show ControlledApi, MemoryStorage;

const custom = TexPackage(
  id: 'user.expect',
  name: 'Expectation',
  macros: [TexMacroRule(command: 'expect', args: 1, template: 'E(#1)')],
);
const chemistryId = 'panache.mhchem-arrows';

void main() {
  final builtinIds = builtInTexPackages().map((p) => p.id).toSet();
  test(
    'store validates imports, preserves order and invalidates its cache',
    () {
      final store = TexPackageStore();
      expect(store.enabledIds, builtinIds);
      final initial = store.compiled;
      expect(store.compiled, same(initial));
      final reserved = custom.copyWith(id: chemistryId);
      expect(
        store.upsertCustomPackage(reserved).single.code,
        'builtin_id_reserved',
      );
      final imported = store.importJson(
        jsonEncode([reserved.toJson(), custom.toJson()]),
      );
      expect(imported.diagnostics.single.code, 'builtin_id_reserved');
      expect(imported.diagnostics.single.severity, TexDiagnosticSeverity.error);
      expect(imported.imported.single.id, custom.id);
      expect(store.compiled, isNot(same(initial)));
      expect(store.activePackages.map((p) => p.id), [...builtinIds, custom.id]);
      expect(jsonDecode(store.exportJson(ids: [custom.id])), custom.toJson());
      expect(
        jsonDecode(store.exportJson(ids: [chemistryId, custom.id]))['packages'],
        hasLength(2),
      );

      final next = custom.copyWith(name: 'Changed');
      store.upsertCustomPackage(next);
      final restored = TexPackageStore()
        ..restoreStorageJson(store.toStorageJson());
      expect(restored.customPackages.single.name, 'Changed');
      restored.applyDocumentSnapshot(
        TexPackageSnapshot.capture([custom]).toJson(),
      );
      expect(restored.activePackages.single.name, 'Changed');
      expect(restored.deleteCustomPackage(chemistryId), isFalse);
      expect(restored.deleteCustomPackage(custom.id), isTrue);
      expect(restored.enabledIds, isEmpty);
      store.resetToDefaults();
      expect(store.customPackages, isEmpty);
      expect(store.enabledIds, builtinIds);
    },
  );

  test('corrupt storage preserves the current registry', () {
    final store = TexPackageStore()..upsertCustomPackage(custom, enabled: true);
    final before = store.toStorageJson();
    final compiled = store.compiled;
    for (final invalid in ['{', '{}', '[]']) {
      store.restoreStorageJson(invalid);
      expect(store.toStorageJson(), before);
      expect(store.compiled, same(compiled));
    }
  });

  test('document snapshot merges custom packages and protects built-ins', () {
    final store = TexPackageStore();
    final builtin = store.allPackages.firstWhere((p) => p.id == chemistryId);
    final impostor = custom.copyWith(id: chemistryId, name: 'Impostor');
    store.applyDocumentSnapshot(
      TexPackageSnapshot.capture([impostor, custom]).toJson(),
    );
    expect(store.customPackages.single.toJson(), custom.toJson());
    expect(
      store.allPackages.firstWhere((p) => p.id == chemistryId).toJson(),
      builtin.toJson(),
    );
    expect(store.enabledIds, {chemistryId, custom.id});
  });

  test('single and bundled exports round-trip and array imports parse', () {
    final second = custom.copyWith(id: 'user.second', name: 'Second');
    final store = TexPackageStore()
      ..upsertCustomPackage(custom)
      ..upsertCustomPackage(second);
    final single = store.exportJson(ids: [custom.id]);
    final bundle = store.exportJson(ids: [custom.id, second.id]);
    expect(jsonDecode(single), custom.toJson());
    expect(jsonDecode(bundle), {
      'packages': [custom.toJson(), second.toJson()],
    });
    for (final source in [single, bundle]) {
      final imported = TexPackageStore().importJson(source);
      expect(imported.diagnostics, isEmpty);
      final expected = source == single ? [custom] : [custom, second];
      expect(
        imported.imported.map((p) => p.toJson()).toList(),
        expected.map((p) => p.toJson()).toList(),
      );
    }
    final parsed = parseTexPackageBundleJson(
      jsonEncode([custom.toJson(), second.toJson()]),
    );
    expect(parsed.diagnostics, isEmpty);
    expect(parsed.packages.map((p) => p.toJson()).toList(), [
      custom.toJson(),
      second.toJson(),
    ]);
  });

  test(
    'workspace installs missing definitions from a portable draft',
    () async {
      final storage = MemoryStorage();
      final first = Workspace(storage: storage, api: ControlledApi());
      await first.initialize();
      first.text = r'$\expect{X}$';
      for (final id in builtinIds) {
        first.setTexPackageEnabled(id, false);
      }
      expect(
        first.importTexPackagesJson(custom.toPrettyJson()).diagnostics,
        isEmpty,
      );
      expect(await first.persistDraft(), isTrue);
      final draft = storage.values['flutter.workspace']!;
      expect(
        jsonDecode(draft)['texPackages'],
        first.texPackageSnapshot.toJson(),
      );
      final installed = TexPackageStore()
        ..restoreStorageJson(storage.values['flutter.tex_packages']!);
      expect(installed.activePackages.single.toJson(), custom.toJson());
      first.dispose();

      final recipient = MemoryStorage()..values['flutter.workspace'] = draft;
      final second = Workspace(storage: recipient, api: ControlledApi());
      await second.initialize();
      expect(second.text, first.text);
      expect(second.enabledTexPackageIds, {custom.id});
      expect(second.activeTexPackages.single.toJson(), custom.toJson());
      expect(
        recipient.values['flutter.tex_packages'],
        installed.toStorageJson(),
      );
      second.resetTexPackagesToDefaults();
      expect(await second.persistDraft(), isTrue);
      expect(second.enabledTexPackageIds, builtinIds);
      expect(second.allTexPackages.any((p) => p.id == custom.id), isFalse);
      second.dispose();

      final legacy = MemoryStorage()
        ..values.addAll({
          'flutter.tex_packages': installed.toStorageJson(),
          'flutter.workspace': jsonEncode({'text': 'legacy'}),
        });
      final third = Workspace(storage: legacy, api: ControlledApi());
      await third.initialize();
      expect(third.enabledTexPackageIds, {custom.id});
      expect(third.text, 'legacy');
      third.dispose();
    },
  );

  test('editing an enabled macro reformats the original text', () async {
    const original = r'$\expect{X}$';
    var text = original;
    final preparation = EditorPreparation(
      readText: () => text,
      applyText: (value) => text = value,
      onFailure: () => fail('Preparation failed'),
    );
    addTearDown(preparation.dispose);
    await preparation.run('latex', english: true, packages: [custom]);
    expect(text, 'E(X)');
    final updated = custom.copyWith(
      macros: const [
        TexMacroRule(command: 'expect', args: 1, template: 'P(#1)'),
      ],
    );
    await preparation.run('latex', english: true, packages: [updated]);
    expect(text, 'P(X)');
    expect(preparation.undoText(text), original);
    await preparation.run('latex', english: true);
    expect(text, original);
  });

  test(
    'native isolate receives macros and annotated reaction arrows',
    () async {
      final job = startTextPreparation(
        r'$\expect{X}$ $\ce{H2 ->[\Delta] H}$',
        packages: [custom.toJson(), builtInTexPackages().first.toJson()],
      );
      expect(await job.result, 'E(X) H₂⟦ arrow: -> ; above=Δ ⟧H');
    },
  );

  testWidgets('preview renders expanded formulas and reports conflicts', (
    tester,
  ) async {
    const macro = r'\expect{X}';
    const reaction = r'\ce{H2 ->[\Delta] H}';
    const drawing = r'\frameit{x}';
    final override = custom.copyWith(
      id: 'user.override',
      drawings: const [
        TexDrawingRule(
          command: 'frameit',
          args: 1,
          primitive: TexDrawingPrimitive.box,
          bodyTemplate: '#1',
          previewTemplate: r'\boxed{#1}',
        ),
      ],
    );
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () => showTextPreviewDialog(
              context,
              text: '$macro\n\n$reaction\n\n\\($drawing\\)',
              onOpenLink: (_) {},
              packages: [builtInTexPackages().first, custom, override],
            ),
            child: const Text('Open'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    expect(find.text('TeX package issues (1)'), findsOneWidget);
    expect(find.textContaining('overrides user.expect'), findsOneWidget);
    final formulas = tester.widgetList<Math>(find.byType(Math));
    expect(formulas, hasLength(3));
    for (final formula in formulas) {
      expect(formula.parseError, isNull);
      expect(formula.ast, isNotNull);
    }
    for (final raw in [macro, reaction, '\\($drawing\\)']) {
      expect(
        find.byWidgetPredicate((w) => w is Text && w.data == raw),
        findsNothing,
      );
    }
    expect(tester.takeException(), isNull);
  });
}
