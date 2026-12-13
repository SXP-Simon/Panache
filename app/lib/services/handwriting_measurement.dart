import 'dart:math';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:image_picker/image_picker.dart';

import '../models/handwriting_profile.dart';
import '../utils/image_data.dart';
import 'api.dart';
import 'illustration_import.dart';

enum SampleSource { sheet, notes, guided }

class HandwritingMeasurement {
  HandwritingMeasurement._(this.metrics, this.rectified, this.candidates);
  final Map<String, num> metrics;
  final bool rectified;
  final List<HandwritingProfile> candidates;

  factory HandwritingMeasurement.parse(
    Map<String, dynamic> json,
    SampleSource source,
    List<String> fonts,
    String name, {
    HandwritingProfile? previous,
  }) {
    final raw = json['measurements'];
    final ranked = json['candidates'];
    if (json['version'] != 1 ||
        json['mode'] != source.name ||
        raw is! Map ||
        ranked is! List ||
        ranked.isEmpty ||
        ranked.length > 3) {
      throw const FormatException();
    }
    final metrics = <String, num>{};
    for (final key in [
      'aspect',
      'ink_fraction',
      'stroke_px',
      'vertical_tilt_deg',
      'horizontal_rise_deg',
      'baseline_sigma_px',
      'size_sigma_px',
      'pitch_y_px',
      'gap_px',
    ]) {
      final value = raw[key];
      if (value is! num || !value.isFinite) throw const FormatException();
      metrics[key] = value;
    }
    final candidates = <HandwritingProfile>[];
    for (final item in ranked) {
      if (item is! Map || item['changes'] is! Map<String, dynamic>) {
        throw const FormatException();
      }
      final changes = item['changes'] as Map<String, dynamic>;
      if (!fonts.contains(item['font']) ||
          item['font'] != changes['font'] ||
          changes.containsKey('hand_samples')) {
        throw const FormatException();
      }
      candidates.add(
        HandwritingProfile.create(name, {
          ...?previous?.changes,
          ...changes,
        }, session: previous?.session),
      );
    }
    return HandwritingMeasurement._(
      metrics,
      raw['rectified'] == true,
      candidates,
    );
  }
}

class MeasurementRequest {
  MeasurementRequest(this.api);
  final HandwritingApi api;
  final String id = List.generate(
    16,
    (_) => Random.secure().nextInt(256).toRadixString(16).padLeft(2, '0'),
  ).join();
  Future<Map<String, dynamic>> run(
    Uint8List png,
    SampleSource mode,
    int size,
  ) => api.measureHandwriting(Upload('sample.png', png), {
    'mode': mode.name,
    'target_size': '${size.clamp(16, 180)}',
    'request_id': id,
  });
  Future<void> cancel() async {
    try {
      await api.cancelMeasurement(id);
    } catch (_) {
      // Responses for abandoned requests are always ignored by the caller.
    }
  }
}

Future<Uint8List?> pickHandwritingImage({required bool camera}) async {
  const limit = 16 * 1024 * 1024;
  final Uint8List bytes;
  if (camera) {
    final shot = await ImagePicker().pickImage(
      source: ImageSource.camera,
      maxWidth: 3000,
      maxHeight: 3000,
      requestFullMetadata: false,
    );
    if (shot == null) return null;
    if (await shot.length() > limit) throw const FormatException();
    bytes = await shot.readAsBytes();
  } else {
    final selection = await FilePicker.platform.pickFiles(
      type: FileType.custom,
      allowedExtensions: ['png', 'jpg', 'jpeg'],
      withData: false,
      withReadStream: true,
    );
    if (selection == null) return null;
    bytes = (await readIllustrationFile(
      selection.files.single,
      byteLimit: limit,
    )).bytes;
  }
  if (bytes.isEmpty || bytes.length > limit) throw const FormatException();
  return normalizedImagePng(bytes);
}
