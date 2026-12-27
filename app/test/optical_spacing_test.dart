import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/widgets/settings/layout_settings.dart';
import 'package:handwriting_app/widgets/settings/settings_fields.dart';

void main() {
  const key = 'optical_spacing';
  test('preserves optical_spacing in presets, previews, PNG and PDF', () {
    final settings = Settings.notebook();
    expect(settings.opticalSpacing, 0);
    settings.opticalSpacing = 75;
    settings.writingRhythm = 42;
    settings.handDrawnTables = true;
    final restored = Settings()..restore(settings.toJson());
    for (final (preview, pdf) in [
      (true, false),
      (false, false),
      (false, true),
    ]) {
      final form = restored.form('书写', preview: preview, pdf: pdf);
      expect(form[key], '75');
      expect(form['writing_rhythm'], '42');
      expect(form['hand_drawn_tables'], 'true');
    }
    for (final raw in [
      {},
      {key: -1},
      {key: 101},
      {key: 'bad'},
    ]) {
      restored.restore(Map<String, dynamic>.from(raw));
      expect(restored.opticalSpacing, 0);
    }
  });
  for (final (locale, label) in [('zh', '光学字距'), ('en', 'Optical spacing')]) {
    testWidgets('optical_spacing slider edits settings in $locale', (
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
            body: Builder(
              builder: (context) => ListView(
                children: [
                  opticalSpacingSettings(
                    AppLocalizations.of(context)!,
                    SettingsFields(settings, 0, false, () => edits++),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text(label), findsOneWidget);
      await tester.enterText(find.byKey(const ValueKey('$key-number')), '75');
      expect(settings.opticalSpacing, 75);
      expect(edits, 1);
    });
  }
}
