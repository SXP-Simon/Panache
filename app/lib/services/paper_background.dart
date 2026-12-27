import 'dart:math' as math;
import 'dart:ui' as ui;
import 'dart:typed_data';

import '../models/engine_failure.dart';
import '../models/upload.dart';
import '../utils/paper_exif.dart';

const mobileImageBytes = 16 * 1024 * 1024;
const mobilePaperPixels = 12000000;

/// A resized paper and its actual pixel coordinates belong to the same layout.
Future<({Upload file, int width, int height})> preparePaperBackground(
  Upload file, {
  required bool mobile,
  Future<Uint8List?> Function(Upload)? readPaperExif,
  ({int width, int height})? correctedSize,
}) async {
  final buffer = await ui.ImmutableBuffer.fromUint8List(file.bytes);
  try {
    final descriptor = await ui.ImageDescriptor.encoded(buffer);
    try {
      final width = descriptor.width;
      final height = descriptor.height;
      final plan = _decodePlan(
        width,
        height,
        file.bytes,
        mobile: mobile,
        correctedSize: correctedSize,
      );
      if (!plan.encodePng && correctedSize == null) {
        return (file: file, width: width, height: height);
      }
      final exif = plan.encodePng ? await readPaperExif?.call(file) : null;
      for (final scale in plan.scales) {
        final prepared = await _decodePaper(
          descriptor,
          file,
          scale: scale,
          encodePng: plan.encodePng,
          exif: exif,
        );
        if (prepared != null) return prepared;
      }
      throw ApiException(
        'Could not fit paper within mobile limits',
        code: 'image_limit',
      );
    } finally {
      descriptor.dispose();
    }
  } finally {
    buffer.dispose();
  }
}

bool _isJpegOrPng(Uint8List bytes) => switch (bytes) {
  [0xff, 0xd8, 0xff, ...] || [0x89, 0x50, 0x4e, 0x47, ...] => true,
  _ => false,
};

({bool encodePng, List<double> scales}) _decodePlan(
  int width,
  int height,
  Uint8List bytes, {
  required bool mobile,
  required ({int width, int height})? correctedSize,
}) {
  final originalPixels = width * height;
  if (correctedSize != null &&
      (width != correctedSize.width ||
          height != correctedSize.height ||
          originalPixels > 32000000)) {
    throw const FormatException('Invalid corrected background dimensions');
  }
  if (mobile && originalPixels > 64000000) {
    throw ApiException(
      'Paper source exceeds 64 megapixels',
      code: 'image_limit',
    );
  }

  final reserveForDeskew = correctedSize == null;
  // The Rust detector searches angles up to about 12.5 degrees. Deskew can
  // expand both sides of the image, so leave space for that bounding box.
  final area = reserveForDeskew
      ? originalPixels + ((width * width + height * height) * .22).ceil()
      : originalPixels;
  // Galleries may supply HEIC and other formats that only the platform
  // can decode. Use the same bounded PNG conversion as for large images.
  final encodePng =
      mobile &&
      (area > mobilePaperPixels ||
          bytes.length > mobileImageBytes ||
          (correctedSize == null && !_isJpegOrPng(bytes)));
  if (!encodePng) return (encodePng: false, scales: const [1.0]);
  final initial = math.min(1.0, math.sqrt(11800000 / area));
  // A 3.8 MP RGBA image leaves room for PNG overhead within 16 MiB.
  final fallback = math.min(initial, math.sqrt(3800000 / originalPixels));
  return (encodePng: true, scales: [initial, fallback]);
}

Future<({Upload file, int width, int height})?> _decodePaper(
  ui.ImageDescriptor descriptor,
  Upload file, {
  required double scale,
  required bool encodePng,
  required Uint8List? exif,
}) async {
  final codec = await descriptor.instantiateCodec(
    targetWidth: math.max(1, (descriptor.width * scale).floor()),
    targetHeight: math.max(1, (descriptor.height * scale).floor()),
  );
  try {
    final frame = await codec.getNextFrame();
    final image = frame.image;
    try {
      if (!encodePng) {
        return (file: file, width: descriptor.width, height: descriptor.height);
      }
      final png = await image.toByteData(format: ui.ImageByteFormat.png);
      if (png == null ||
          png.lengthInBytes +
                  (exif == null || exif.isEmpty ? 0 : exif.length + 12) >
              mobileImageBytes) {
        return null;
      }
      final stem = file.name.replaceFirst(RegExp(r'\.[^.]+$'), '');
      return (
        file: Upload(
          '$stem.png',
          withPaperExif(Uint8List.sublistView(png), exif),
        ),
        width: image.width,
        height: image.height,
      );
    } finally {
      image.dispose();
    }
  } finally {
    codec.dispose();
  }
}
