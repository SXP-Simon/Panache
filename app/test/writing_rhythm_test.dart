import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/widgets/settings/ink_settings.dart';
import 'package:handwriting_app/widgets/settings/settings_fields.dart';

void main() {
  const key = 'writing_rhythm';
  test('preserves writing_rhythm in presets, previews, PNG and PDF', () {
    final settings = Settings.notebook();
    expect(settings.writingRhythm, 0);
    settings.writingRhythm = 75;
    final restored = Settings()..restore(settings.toJson());
    for (final (preview, pdf) in [
      (true, false),
      (false, false),
      (false, true),
    ]) {
      expect(restored.form('书写', preview: preview, pdf: pdf)[key], '75');
    }
    for (final raw in [
      {},
      {key: -1},
      {key: 101},
      {key: 'bad'},
    ]) {
      restored.restore(Map<String, dynamic>.from(raw));
      expect(restored.writingRhythm, 0);
    }
  });
  for (final (locale, label) in [('zh', '连续书写节奏'), ('en', 'Writing rhythm')]) {
    testWidgets('writing_rhythm slider edits settings in $locale', (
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
                children: inkSettings(
                  AppLocalizations.of(context)!,
                  SettingsFields(settings, 0, false, () => edits++),
                  null,
                  null,
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text(label), findsOneWidget);
      await tester.enterText(find.byKey(const ValueKey('$key-number')), '75');
      expect(settings.writingRhythm, 75);
      expect(edits, 1);
    });
  }
}
