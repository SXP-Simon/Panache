import 'ink_page.dart';
import 'png_blur.dart';
import 'render_parameter.dart';

export 'render_parameter.dart';

enum PaperStyle { blank, ruled, grid, dots }

enum MathWritingStyle { neat, loose }

enum SettingsIssueKind {
  emptyText,
  missingFont,
  parameterRange,
  lineSpacingTooSmall,
  widthTooSmall,
  heightTooSmall,
  invalidCamera,
  invalidPngBlur,
}

class SettingsValidationIssue {
  const SettingsValidationIssue(
    this.kind, {
    this.parameter,
    this.fieldKey,
    this.actual,
    this.requiredMin,
    this.available,
  });

  final SettingsIssueKind kind;
  final Parameter? parameter;
  final String? fieldKey;
  final num? actual;
  final num? requiredMin;
  final num? available;
}

class Settings {
  Settings();
  PngBlur pngBlur = PngBlur();

  /// A portrait exercise-book page sized for comfortable mobile previews.
  /// The usable area targets about twenty CJK characters and sixteen lines;
  /// actual glyph advances remain determined by the selected handwriting font.
  factory Settings.notebook() {
    final settings = Settings();
    settings.values.addAll({
      'width': '1600',
      'height': '2200',
      'font_size': '70',
      'word_spacing': '2',
      'left_margin': '80',
      'right_margin': '80',
      'top_margin': '100',
      'bottom_margin': '100',
      'line_spacing': '120',
      'font_size_sigma': '1',
      'word_spacing_sigma': '1',
      'perturb_x_sigma': '1',
      'perturb_y_sigma': '1',
      'perturb_theta_sigma': '0.025',
      'strikethrough_probability': '0',
    });
    return settings;
  }

  final Map<String, String> values = {
    for (final p in [...parameters, ...inkParameters]) p.key: '${p.value}',
  };
  static const cameraKeys = [
    'camera_make',
    'camera_model',
    'camera_lens',
    'camera_iso',
  ];
  final Map<String, String> camera = {};
  static bool validCameraValue(String key, String value) {
    if (value.isEmpty) return true;
    if (key == 'camera_iso') {
      final n = int.tryParse(value);
      return RegExp(r'^[0-9]+$').hasMatch(value) &&
          n != null &&
          n >= 1 &&
          n <= 65535;
    }
    return value.trim().isNotEmpty &&
        value.length <= 96 &&
        !RegExp(r'[^ -~]').hasMatch(value);
  }

  bool strikethroughEnabled = false;
  bool handDrawnTables = false;
  int writingRhythm = 0;
  int opticalSpacing = 0;
  String fill = '(0, 0, 0, 255)';
  String layoutStyle = 'standard';
  MathWritingStyle mathWritingStyle = MathWritingStyle.neat;
  bool mathPenDynamics = false;
  String? font;
  String? latinFont;
  int latinScale = 100;

  // Keep calibration local to the two faces seen together on paper. When
  // digits follow the primary, changing only the Latin face leaves them alone.
  String? uploadedFontHash;
  final _strokeMemory = <String, double>{};
  String get _primaryKey => uploadedFontHash == null
      ? 'font:${font ?? ''}'
      : 'upload:$uploadedFontHash';
  String get _hanKey => 'han:$_primaryKey';
  String get _letterKey => 'letters:${latinFont ?? ''}:$_primaryKey';
  String get _digitKey =>
      'digits:${latinDigits ? latinFont ?? '' : ''}:$_primaryKey';

  double get hanThickness => _strokeMemory[_hanKey] ?? 0;
  set hanThickness(double value) => _strokeMemory[_hanKey] = value;
  double get latinThickness => _strokeMemory[_letterKey] ?? 0;
  set latinThickness(double value) => _strokeMemory[_letterKey] = value;
  double get digitThickness => _strokeMemory[_digitKey] ?? 0;
  set digitThickness(double value) => _strokeMemory[_digitKey] = value;

  // Preset exports carry only the current offsets. Workspace storage also
  // remembers inactive combinations without naming uploaded font files.
  Map<String, double> get strokeMemory => Map.unmodifiable(_strokeMemory);
  void restoreStrokeMemory(Object? data) {
    if (data is! Map) return;
    _strokeMemory.clear();
    for (final entry in data.entries) {
      final value = inkThicknessParameter.valueFromDraft(entry.value);
      if (entry.key is String && value != null) {
        _strokeMemory[entry.key as String] = double.parse(value);
      }
    }
  }

  bool latinDigits = false, firstLineIndent = false, monospaced = false;
  String? _paperPattern;
  bool transparentBackground = false;
  bool underlined = true, englishSpacing = false, fullPreview = false;

  PaperStyle get paperStyle => switch (_paperPattern) {
    'grid' => PaperStyle.grid,
    'dots' => PaperStyle.dots,
    _ => underlined ? PaperStyle.ruled : PaperStyle.blank,
  };
  set paperStyle(PaperStyle style) {
    underlined = style == PaperStyle.ruled;
    _paperPattern = switch (style) {
      PaperStyle.grid || PaperStyle.dots => style.name,
      _ => null,
    };
  }

  InkLook get inkLook {
    final rgb = fill
        .replaceAll(RegExp(r'[()\[\]\s]'), '')
        .split(',')
        .map(int.tryParse)
        .toList();
    int channel(int index, [int fallback = 0]) =>
        index < rgb.length ? (rgb[index] ?? fallback).clamp(0, 255) : fallback;
    return (
      opacity: int.parse(values['ink_opacity']!),
      thickness: double.parse(values['ink_thickness']!),
      softness: double.parse(values['ink_softness']!),
      color:
          (channel(3, 255) << 24) |
          (channel(0) << 16) |
          (channel(1) << 8) |
          channel(2),
    );
  }

  Map<String, dynamic> toJson() => {
    ...values,
    ...camera,
    'pngBlur': pngBlur.toJson(),
    'fill': fill,
    'layoutStyle': layoutStyle,
    'math_writing_style': mathWritingStyle.name,
    'math_pen_dynamics': mathPenDynamics,
    'font_option': font,
    'latin_font_option': latinFont,
    'latin_font_scale': latinScale,
    'han_thickness': hanThickness,
    'latin_thickness': latinThickness,
    'digit_thickness': digitThickness,
    'digit_font': latinDigits ? 'latin' : 'primary',
    'first_line_indent': firstLineIndent,
    'monospaced': monospaced,
    'paper_pattern': _paperPattern,
    'isUnderlined': underlined,
    'transparent_background': transparentBackground,
    'enableEnglishSpacing': englishSpacing,
    'full_preview': fullPreview,
    'strikethroughEnabled': strikethroughEnabled,
    'hand_drawn_tables': handDrawnTables,
    'writing_rhythm': writingRhythm,
    'optical_spacing': opticalSpacing,
  };

  void restore(Map<String, dynamic> json) {
    json = {
      ...json,
      for (final entry in legacyFields.entries)
        if (json.containsKey(entry.key)) entry.value: json[entry.key],
    };
    pngBlur = PngBlur.restore(json['pngBlur']);
    _restoreCamera(json);
    for (final p in [...parameters, ...inkParameters]) {
      final value = p.valueFromDraft(json[p.key]);
      if (value != null) values[p.key] = value;
    }
    _restoreStrikethrough(json);
    handDrawnTables = json['hand_drawn_tables'] == true;
    final level = json['writing_rhythm'];
    writingRhythm = level is int && level >= 0 && level <= 100 ? level : 0;
    final spacingLevel = json['optical_spacing'];
    opticalSpacing =
        spacingLevel is int && spacingLevel >= 0 && spacingLevel <= 100
        ? spacingLevel
        : 0;
    layoutStyle = (json['layoutStyle'] ?? json['layout_style']) == 'homework'
        ? 'homework'
        : 'standard';
    mathWritingStyle = json['math_writing_style'] == 'loose'
        ? MathWritingStyle.loose
        : MathWritingStyle.neat;
    _restoreInkAndFont(json);
    mathPenDynamics = json['math_pen_dynamics'] == true;
    firstLineIndent = json['first_line_indent'] == true;
    monospaced = json['monospaced'] == true;
    _paperPattern = switch (json['paper_pattern']) {
      'grid' => 'grid',
      'dots' => 'dots',
      _ => null,
    };
    transparentBackground =
        (json['transparent_background'] ?? json['transparentBackground']) ==
        true;
    if (json.containsKey('isUnderlined')) {
      underlined = json['isUnderlined'] == true;
    }
    if (json.containsKey('enableEnglishSpacing')) {
      englishSpacing = json['enableEnglishSpacing'] == true;
    }
    if (json.containsKey('full_preview') ||
        json.containsKey('enableFullPreview')) {
      fullPreview = (json['full_preview'] ?? json['enableFullPreview']) == true;
    }
  }

  void _restoreCamera(Map<String, dynamic> json) {
    camera.clear();
    for (final key in cameraKeys) {
      final value = json[key]?.toString() ?? '';
      if (value.isNotEmpty && validCameraValue(key, value)) camera[key] = value;
    }
  }

  void _restoreStrikethrough(Map<String, dynamic> json) {
    if (json['strikethroughEnabled'] is bool) {
      strikethroughEnabled = json['strikethroughEnabled'] as bool;
    } else if (json.containsKey('strikethrough_probability')) {
      strikethroughEnabled =
          (num.tryParse('${json['strikethrough_probability']}') ?? 0) > 0;
    }
  }

  void _restoreInkAndFont(Map<String, dynamic> json) {
    if (json['fill'] is String) fill = json['fill'];
    if (json['font_option'] is String) font = json['font_option'];
    final latin = json['latin_font_option'];
    latinFont = latin is String && latinFonts.containsKey(latin) ? latin : null;
    final scale = '${json['latin_font_scale']}';
    latinScale = latinScaleParameter.accepts(scale) ? int.parse(scale) : 100;
    latinDigits = json['digit_font'] == 'latin';
    // Legacy drafts have no calibration. A missing value must not pin
    // a zero offset when a recommended pair is later applied explicitly.
    void restoreOffset(String key, String profile) {
      final value = inkThicknessParameter.valueFromDraft(json[key]);
      if (value == null) {
        _strokeMemory.remove(profile);
      } else {
        _strokeMemory[profile] = double.parse(value);
      }
    }

    restoreOffset('han_thickness', _hanKey);
    restoreOffset('latin_thickness', _letterKey);
    restoreOffset('digit_thickness', _digitKey);
  }

  SettingsValidationIssue? firstIssue({bool hasBackground = false}) {
    for (final entry in camera.entries) {
      if (!validCameraValue(entry.key, entry.value)) {
        return SettingsValidationIssue(
          SettingsIssueKind.invalidCamera,
          fieldKey: entry.key,
        );
      }
    }
    for (final p in parameters) {
      if (!p.accepts(values[p.key])) {
        return SettingsValidationIssue(
          SettingsIssueKind.parameterRange,
          parameter: p,
        );
      }
    }
    final fontSize = num.parse(values['font_size']!);
    final lineSpacing = num.parse(values['line_spacing']!);
    if (lineSpacing < fontSize) {
      return SettingsValidationIssue(
        SettingsIssueKind.lineSpacingTooSmall,
        actual: lineSpacing,
        requiredMin: fontSize,
      );
    }
    if (!hasBackground) {
      final width = num.parse(values['width']!);
      final height = num.parse(values['height']!);
      final leftMargin = num.parse(values['left_margin']!);
      final rightMargin = num.parse(values['right_margin']!);
      final topMargin = num.parse(values['top_margin']!);
      final bottomMargin = num.parse(values['bottom_margin']!);
      final wordSpacing = num.parse(values['word_spacing']!);
      final horizontalNeeded =
          leftMargin + (rightMargin - wordSpacing * 2) + fontSize;
      if (leftMargin + rightMargin >= width || horizontalNeeded > width) {
        final minWidth = horizontalNeeded > leftMargin + rightMargin
            ? horizontalNeeded.ceil()
            : (leftMargin + rightMargin).ceil() + 1;
        return SettingsValidationIssue(
          SettingsIssueKind.widthTooSmall,
          available: width,
          requiredMin: minWidth,
        );
      }
      final verticalNeeded = topMargin + bottomMargin + lineSpacing;
      if (topMargin + bottomMargin >= height || verticalNeeded > height) {
        return SettingsValidationIssue(
          SettingsIssueKind.heightTooSmall,
          available: height,
          requiredMin: verticalNeeded.ceil(),
        );
      }
    }
    return null;
  }

  SettingsValidationIssue? issueForParameter(Parameter p, String? raw) {
    if (!p.accepts(raw)) {
      return SettingsValidationIssue(
        SettingsIssueKind.parameterRange,
        parameter: p,
      );
    }
    if (p.key == 'line_spacing') {
      final fontSize = num.tryParse(values['font_size'] ?? '');
      final lineSpacing = num.parse(raw!);
      if (fontSize != null && fontSize >= 1 && lineSpacing < fontSize) {
        return SettingsValidationIssue(
          SettingsIssueKind.lineSpacingTooSmall,
          actual: lineSpacing,
          requiredMin: fontSize,
        );
      }
    } else if (p.key == 'font_size') {
      final lineSpacing = num.tryParse(values['line_spacing'] ?? '');
      final fontSize = num.parse(raw!);
      if (lineSpacing != null && lineSpacing >= 1 && lineSpacing < fontSize) {
        return SettingsValidationIssue(
          SettingsIssueKind.lineSpacingTooSmall,
          actual: lineSpacing,
          requiredMin: fontSize,
        );
      }
    }
    return null;
  }

  bool get valid => firstIssue() == null;

  Map<String, String> form(
    String text, {
    required bool preview,
    required bool pdf,
    bool supportsPngBlur = true,
  }) => {
    if (!pdf && supportsPngBlur) ...{'seed': '0', ...pngBlur.fields},
    ...values,
    ...camera,
    if (!strikethroughEnabled) 'strikethrough_probability': '0',
    'hand_drawn_tables': '$handDrawnTables',
    'writing_rhythm': '$writingRhythm',
    'optical_spacing': '$opticalSpacing',
    'text': text,
    'fill': fill,
    'font_option': ?font,
    'latin_font_option': ?latinFont,
    'latin_font_scale': '$latinScale',
    if (hanThickness != 0) 'han_thickness': '$hanThickness',
    if (latinThickness != 0) 'latin_thickness': '$latinThickness',
    if (digitThickness != 0) 'digit_thickness': '$digitThickness',
    'digit_font': latinDigits ? 'latin' : 'primary',
    'first_line_indent': '$firstLineIndent',
    'monospaced': '$monospaced',
    'paper_pattern': ?_paperPattern,
    'preview': '$preview',
    'pdf_save': '$pdf',
    'transparent_background': '${transparentBackground && !pdf}',
    'full_preview': '$fullPreview',
    'ink_layers': 'true',
    'layout_style': layoutStyle,
    'math_writing_style': mathWritingStyle.name,
    'math_pen_dynamics': '$mathPenDynamics',
    'isUnderlined': '$underlined',
    'enableEnglishSpacing': '$englishSpacing',
  };

  void setStrikethroughEnabled(bool enabled) {
    strikethroughEnabled = enabled;
    if (enabled &&
        (num.tryParse(values['strikethrough_probability'] ?? '') ?? 0) <= 0) {
      values['strikethrough_probability'] = '0.005';
    }
  }

  void smallPreset() {
    strikethroughEnabled = false;
    values.addAll({for (final p in parameters) p.key: '${p.value}'});
    englishSpacing = false;
    values.addAll({
      'font_size': '70',
      'line_spacing': '100',
      'word_spacing': '2',
      'top_margin': '150',
      'bottom_margin': '150',
      'left_margin': '150',
      'right_margin': '150',
      'line_spacing_sigma': '1',
      'font_size_sigma': '1',
      'perturb_x_sigma': '1',
      'perturb_y_sigma': '1',
      'strikethrough_probability': '0',
    });
    paperStyle = PaperStyle.ruled;
  }

  /// Captures the non-geometric layout and ink realism fields modified by
  /// [applyPhotoHomeworkStyle] so users can undo the one-click suggestion.
  PhotoHomeworkSnapshot photoHomeworkSnapshot() => (
    layoutStyle: layoutStyle,
    inkOpacity: values['ink_opacity']!,
    inkSoftness: values['ink_softness']!,
    writingRhythm: writingRhythm,
    opticalSpacing: opticalSpacing,
    hanVariation: values['han_variation']!,
    latinFlow: values['latin_flow']!,
  );

  /// Applies recommended layout and ink realism defaults for photographed
  /// homework paper while preserving paper dimensions, margins, line spacing,
  /// font size, font selection, and camera/blur settings.
  void applyPhotoHomeworkStyle() {
    layoutStyle = 'homework';
    values['ink_opacity'] = '82';
    values['ink_softness'] = '0.6';
    writingRhythm = 40;
    opticalSpacing = 50;
    values['han_variation'] = '55';
    values['latin_flow'] = '45';
  }

  void restorePhotoHomeworkSnapshot(PhotoHomeworkSnapshot snapshot) {
    layoutStyle = snapshot.layoutStyle;
    values['ink_opacity'] = snapshot.inkOpacity;
    values['ink_softness'] = snapshot.inkSoftness;
    writingRhythm = snapshot.writingRhythm;
    opticalSpacing = snapshot.opticalSpacing;
    values['han_variation'] = snapshot.hanVariation;
    values['latin_flow'] = snapshot.latinFlow;
  }

  /// Captures the non-geometric layout, ink, spacing, font, and paper style
  /// fields modified by [applyScenarioPreset] so users can undo in one tap.
  ScenarioPresetSnapshot scenarioPresetSnapshot() => (
    layoutStyle: layoutStyle,
    mathWritingStyle: mathWritingStyle,
    mathPenDynamics: mathPenDynamics,
    inkOpacity: values['ink_opacity']!,
    inkSoftness: values['ink_softness']!,
    writingRhythm: writingRhythm,
    opticalSpacing: opticalSpacing,
    hanVariation: values['han_variation']!,
    latinFlow: values['latin_flow']!,
    englishSpacing: englishSpacing,
    monospaced: monospaced,
    paperStyle: paperStyle,
    font: font,
    latinFont: latinFont,
    latinDigits: latinDigits,
    latinScale: latinScale,
    strokeMemory: strokeMemory,
  );

  /// Applies one of the built-in handwriting scenario presets without altering
  /// paper dimensions, aligned margins, line spacing, font size, or blur.
  /// When [applyRecommendedFont] is true (default), switches to the scenario's
  /// handwritten primary and Latin fonts.
  void applyScenarioPreset(
    ScenarioPreset preset, {
    bool hasBackground = false,
    bool applyRecommendedFont = true,
    List<String> availableFonts = const [],
  }) {
    if (applyRecommendedFont && preset.canUseFont(availableFonts)) {
      font = preset.recommendedFont;
      final pair = preset.lettering;
      latinFont = pair.face;
      latinDigits = pair.face != null;
      latinScale = pair.scale;
      // A deliberate zero is also a preference. Never replace a user's
      // calibration with the starting point for this pair.
      _strokeMemory.putIfAbsent(_letterKey, () => pair.letters);
      _strokeMemory.putIfAbsent(_digitKey, () => pair.digits);
    }
    switch (preset) {
      case ScenarioPreset.photoHomework:
        layoutStyle = 'homework';
        values['ink_opacity'] = '82';
        values['ink_softness'] = '0.6';
        writingRhythm = 40;
        opticalSpacing = 50;
        values['han_variation'] = '55';
        values['latin_flow'] = '45';
        englishSpacing = false;
        monospaced = false;
      case ScenarioPreset.stemExercises:
        layoutStyle = 'homework';
        mathWritingStyle = MathWritingStyle.loose;
        mathPenDynamics = true;
        values['ink_opacity'] = '88';
        values['ink_softness'] = '0.4';
        writingRhythm = 35;
        opticalSpacing = 45;
        values['han_variation'] = '45';
        values['latin_flow'] = '35';
        englishSpacing = false;
        monospaced = false;
      case ScenarioPreset.englishEssay:
        layoutStyle = 'standard';
        values['ink_opacity'] = '86';
        values['ink_softness'] = '0.4';
        writingRhythm = 55;
        opticalSpacing = 60;
        values['han_variation'] = '20';
        values['latin_flow'] = '60';
        englishSpacing = true;
        monospaced = false;
      case ScenarioPreset.gridNotes:
        layoutStyle = 'standard';
        mathPenDynamics = false;
        values['ink_opacity'] = '90';
        values['ink_softness'] = '0.3';
        writingRhythm = 20;
        opticalSpacing = 30;
        values['han_variation'] = '30';
        values['latin_flow'] = '0';
        englishSpacing = false;
        monospaced = true;
        if (!hasBackground) paperStyle = PaperStyle.grid;
    }
  }

  void restoreScenarioPresetSnapshot(ScenarioPresetSnapshot snapshot) {
    layoutStyle = snapshot.layoutStyle;
    mathWritingStyle = snapshot.mathWritingStyle;
    mathPenDynamics = snapshot.mathPenDynamics;
    values['ink_opacity'] = snapshot.inkOpacity;
    values['ink_softness'] = snapshot.inkSoftness;
    writingRhythm = snapshot.writingRhythm;
    opticalSpacing = snapshot.opticalSpacing;
    values['han_variation'] = snapshot.hanVariation;
    values['latin_flow'] = snapshot.latinFlow;
    englishSpacing = snapshot.englishSpacing;
    monospaced = snapshot.monospaced;
    paperStyle = snapshot.paperStyle;
    font = snapshot.font;
    latinFont = snapshot.latinFont;
    latinDigits = snapshot.latinDigits;
    latinScale = snapshot.latinScale;
    restoreStrokeMemory(snapshot.strokeMemory);
  }

  bool matchesScenarioPreset(
    ScenarioPreset preset, {
    bool hasBackground = false,
  }) {
    bool closeSoftness(String expected) =>
        ((double.tryParse(values['ink_softness'] ?? '') ?? -1) -
                double.parse(expected))
            .abs() <
        0.01;
    return switch (preset) {
      ScenarioPreset.photoHomework =>
        layoutStyle == 'homework' &&
            values['ink_opacity'] == '82' &&
            closeSoftness('0.6') &&
            writingRhythm == 40 &&
            opticalSpacing == 50 &&
            values['han_variation'] == '55' &&
            values['latin_flow'] == '45' &&
            !englishSpacing &&
            !monospaced,
      ScenarioPreset.stemExercises =>
        layoutStyle == 'homework' &&
            mathWritingStyle == MathWritingStyle.loose &&
            mathPenDynamics &&
            values['ink_opacity'] == '88' &&
            closeSoftness('0.4') &&
            writingRhythm == 35 &&
            opticalSpacing == 45 &&
            values['han_variation'] == '45' &&
            values['latin_flow'] == '35' &&
            !englishSpacing &&
            !monospaced,
      ScenarioPreset.englishEssay =>
        layoutStyle == 'standard' &&
            values['ink_opacity'] == '86' &&
            closeSoftness('0.4') &&
            writingRhythm == 55 &&
            opticalSpacing == 60 &&
            values['han_variation'] == '20' &&
            values['latin_flow'] == '60' &&
            englishSpacing &&
            !monospaced,
      ScenarioPreset.gridNotes =>
        layoutStyle == 'standard' &&
            values['ink_opacity'] == '90' &&
            closeSoftness('0.3') &&
            writingRhythm == 20 &&
            opticalSpacing == 30 &&
            values['han_variation'] == '30' &&
            values['latin_flow'] == '0' &&
            !englishSpacing &&
            monospaced &&
            (hasBackground || paperStyle == PaperStyle.grid),
    };
  }
}

enum ScenarioPreset { photoHomework, stemExercises, englishEssay, gridNotes }

extension ScenarioPresetMeta on ScenarioPreset {
  String get recommendedFont => switch (this) {
    ScenarioPreset.photoHomework => '华阳手写体.ttf',
    ScenarioPreset.stemExercises => '李国夫手写体.ttf',
    ScenarioPreset.englishEssay => '青叶手写体.ttf',
    ScenarioPreset.gridNotes => '云烟体.ttf',
  };

  bool canUseFont(List<String> fonts) =>
      fonts.isEmpty || fonts.contains(recommendedFont);

  // Offsets are paper pixels, independent of the English size percentage.
  ({String? face, int scale, double letters, double digits}) get lettering =>
      switch (this) {
        ScenarioPreset.photoHomework => (
          face: null,
          scale: 100,
          letters: 0.0,
          digits: 0.0,
        ),
        ScenarioPreset.stemExercises => (
          face: 'kalam',
          scale: 92,
          letters: -0.3,
          digits: -0.2,
        ),
        ScenarioPreset.englishEssay => (
          face: 'handlee',
          scale: 94,
          letters: -0.1,
          digits: 0.0,
        ),
        ScenarioPreset.gridNotes => (
          face: null,
          scale: 104,
          letters: 0.0,
          digits: 0.0,
        ),
      };
}

typedef PhotoHomeworkSnapshot = ({
  String layoutStyle,
  String inkOpacity,
  String inkSoftness,
  int writingRhythm,
  int opticalSpacing,
  String hanVariation,
  String latinFlow,
});

typedef ScenarioPresetSnapshot = ({
  String layoutStyle,
  MathWritingStyle mathWritingStyle,
  bool mathPenDynamics,
  String inkOpacity,
  String inkSoftness,
  int writingRhythm,
  int opticalSpacing,
  String hanVariation,
  String latinFlow,
  bool englishSpacing,
  bool monospaced,
  PaperStyle paperStyle,
  String? font,
  String? latinFont,
  bool latinDigits,
  int latinScale,
  Map<String, double> strokeMemory,
});
