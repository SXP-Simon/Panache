import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/widgets/settings/notation_settings.dart';
import 'package:handwriting_app/widgets/settings/settings_fields.dart';

void main() {
  test('table rules persist in presets and reach previews, PNG and PDF', () {
    final settings = Settings.notebook();
    expect(settings.handDrawnTables, isFalse);
    settings.handDrawnTables = true;
    final restored = Settings()..restore(settings.toJson());
    for (final (preview, pdf) in [
      (true, false),
      (false, false),
      (false, true),
    ]) {
      final form = restored.form('table', preview: preview, pdf: pdf);
      expect(form['hand_drawn_tables'], 'true');
    }
    restored.restore({});
    expect(restored.handDrawnTables, isFalse);
    expect(
      restored.form('table', preview: true, pdf: false)['hand_drawn_tables'],
      'false',
    );
  });

  for (final (locale, label) in [
    ('zh', '手绘格线'),
    ('en', 'Hand-drawn grid lines'),
  ]) {
    testWidgets('table switch edits notation settings in $locale', (
      tester,
    ) async {
      final settings = Settings();
      var edits = 0;
      await tester.pumpWidget(
        MaterialApp(
          locale: Locale(locale),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: Scaffold(
            body: StatefulBuilder(
              builder: (context, setState) {
                final fields = SettingsFields(
                  settings,
                  0,
                  false,
                  () => setState(() => edits++),
                );
                return ListView(
                  children: notationSettings(
                    AppLocalizations.of(context)!,
                    fields,
                  ),
                );
              },
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.scrollUntilVisible(
        find.byKey(const ValueKey('hand-drawn-tables')),
        200,
        scrollable: find.byType(Scrollable).first,
      );
      await tester.pumpAndSettle();
      for (final enabled in [true, false]) {
        await tester.tap(find.text(label));
        await tester.pumpAndSettle();
        expect(settings.handDrawnTables, enabled);
        final tile = tester.widget<SwitchListTile>(
          find.byKey(const ValueKey('hand-drawn-tables')),
        );
        expect(tile.value, enabled);
      }
      expect(edits, 2);
    });
  }
}
