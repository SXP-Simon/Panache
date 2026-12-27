import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/settings.dart';

void main() {
  test('stroke memory follows font pairs and the active digit source', () {
    final s = Settings()
      ..font = '华阳手写体.ttf'
      ..latinFont = 'kalam'
      ..latinDigits = true
      ..hanThickness = 0.6
      ..latinThickness = -0.5
      ..digitThickness = 0.3;
    s.latinFont = 'handlee';
    expect(s.hanThickness, 0.6);
    expect((s.latinThickness, s.digitThickness), (0, 0));
    s.latinThickness = 0.4;
    s.digitThickness = 0.2;
    s.latinFont = 'kalam';
    expect((s.latinThickness, s.digitThickness), (-0.5, 0.3));
    s.latinDigits = false;
    expect(s.digitThickness, 0);
    s.digitThickness = -0.1;
    s.latinFont = 'handlee';
    expect(s.hanThickness, 0.6);
    expect((s.latinThickness, s.digitThickness), (0.4, -0.1));
    s.font = '云烟体.ttf';
    expect(s.hanThickness, 0);
    expect((s.latinThickness, s.digitThickness), (0, 0));
    final portable = Settings()..restore(s.toJson());
    portable.font = '华阳手写体.ttf';
    expect(portable.hanThickness, 0);
    expect(portable.latinThickness, 0);
    portable.restoreStrokeMemory(s.strokeMemory);
    expect(portable.hanThickness, 0.6);
    expect((portable.latinThickness, portable.digitThickness), (0.4, -0.1));
    portable.latinDigits = true;
    expect(portable.digitThickness, 0.2);
  });

  for (final key in ['han_variation', 'latin_flow']) {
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
