import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/settings.dart';

void main() {
  test(
    'photo homework defaults preserve aligned paper geometry and undo cleanly',
    () {
      final settings = Settings()
        ..font = '云烟体.ttf'
        ..values['width'] = '1800'
        ..values['height'] = '2500'
        ..values['left_margin'] = '142'
        ..values['right_margin'] = '136'
        ..values['top_margin'] = '310'
        ..values['bottom_margin'] = '195'
        ..values['line_spacing'] = '86'
        ..values['font_size'] = '62'
        ..values['word_spacing'] = '4';

      final before = settings.photoHomeworkSnapshot();
      settings.applyPhotoHomeworkStyle();

      expect(settings.layoutStyle, 'homework');
      expect(settings.values['ink_opacity'], '82');
      expect(settings.values['ink_softness'], '0.6');
      expect(settings.writingRhythm, 40);
      expect(settings.opticalSpacing, 50);
      expect(settings.values['han_variation'], '55');

      // Aligned paper geometry and chosen font must remain untouched.
      expect(settings.font, '云烟体.ttf');
      expect(settings.values['width'], '1800');
      expect(settings.values['height'], '2500');
      expect(settings.values['left_margin'], '142');
      expect(settings.values['right_margin'], '136');
      expect(settings.values['top_margin'], '310');
      expect(settings.values['bottom_margin'], '195');
      expect(settings.values['line_spacing'], '86');
      expect(settings.values['font_size'], '62');
      expect(settings.values['word_spacing'], '4');
      expect(settings.pngBlur.active, isFalse);

      settings.restorePhotoHomeworkSnapshot(before);
      expect(settings.layoutStyle, 'standard');
      expect(settings.values['ink_opacity'], '100');
      expect(settings.values['ink_softness'], '0');
      expect(settings.writingRhythm, 0);
      expect(settings.opticalSpacing, 0);
      expect(settings.values['han_variation'], '0');
    },
  );
}
