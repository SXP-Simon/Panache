import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/settings.dart';

void main() {
  for (final key in [
    'han_variation',
    'line_start_drift',
    'end_of_line_squeeze',
    'line_ink_variation',
  ]) {
    test('$key is opt-in, bounded and saved with the draft', () {
      final field = parameters.singleWhere((p) => p.key == key);
      final settings = Settings.notebook()..restore({});
      expect(settings.values[field.key], '0');
      for (final invalid in ['-1', '40.5', '101']) {
        expect(field.accepts(invalid), isFalse);
      }
      settings.values[field.key] = '60';
      expect((Settings()..restore(settings.toJson())).values[field.key], '60');
    });
  }

  test('legacy values win and malformed fields preserve notebook defaults', () {
    final settings = Settings.notebook();
    settings.restore({
      'font_size': 20,
      'fontSize': 44.8,
      'height': -1,
      'ink_thickness': 0.25,
      'ink_softness': 0.3,
      'full_preview': false,
      'enableFullPreview': true,
    });
    expect(settings.values['font_size'], '44');
    expect(settings.values['height'], '2200');
    expect(settings.values['ink_thickness'], '0');
    expect(settings.values['ink_softness'], '0.3');
    expect(settings.fullPreview, isFalse);
    expect(
      (Settings()..restore(settings.toJson())).toJson(),
      settings.toJson(),
    );
  });
}
