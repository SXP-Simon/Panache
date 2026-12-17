import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart' show compute;
import 'package:image/image.dart' as img;

Uint8List _encodeStraightPng(
  ({Uint8List pixels, int width, int height}) page,
) => img.encodePng(
  img.Image.fromBytes(
    width: page.width,
    height: page.height,
    bytes: page.pixels.buffer,
    bytesOffset: page.pixels.offsetInBytes,
    numChannels: 4,
  ),
  level: 1,
);

/// Keep the pen color at low alpha. Opaque pages can use the native PNG encoder.
Future<Uint8List> encodePagePng(Uint8List pixels, int width, int height) async {
  for (var i = 3; i < pixels.length; i += 4) {
    if (pixels[i] < 255) {
      // Keep straight RGB even for near-transparent color that a display image cannot encode.
      return compute(_encodeStraightPng, (
        pixels: pixels,
        width: width,
        height: height,
      ));
    }
  }
  final image = await decodeRgbaPixels(pixels, width, height);
  try {
    return (await image.toByteData(format: ui.ImageByteFormat.png))!.buffer
        .asUint8List();
  } finally {
    image.dispose();
  }
}

/// Trim the final composite so fine adjustments and translucent edges count.
Future<Uint8List?> trimTransparentPng(Uint8List png) => compute(_trimPng, png);

Uint8List? _trimPng(Uint8List png) {
  final page = img.decodePng(png)!;
  final [x, y, width, height] = img.findTrim(page, padding: 4);
  if (width == page.width && height == page.height) {
    // findTrim also returns the full page for an entirely transparent image.
    return page.any((pixel) => pixel.a != 0) ? png : null;
  }
  return img.encodePng(
    img.copyCrop(page, x: x, y: y, width: width, height: height),
    level: 1,
  );
}

Future<ui.Image> decodeRgbaPixels(Uint8List pixels, int width, int height) {
  final result = Completer<ui.Image>();
  ui.decodeImageFromPixels(
    pixels,
    width,
    height,
    ui.PixelFormat.rgba8888,
    result.complete,
  );
  return result.future;
}
