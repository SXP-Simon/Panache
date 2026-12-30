import 'dart:async';
import 'dart:collection';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../models/upload.dart';

const wenKaiFamily = 'packages/handwriting_assets/LXGW WenKai';
const latinFontAssetFiles = {
  'handlee': 'Handlee-Regular.ttf',
  'patrick_hand': 'PatrickHand-Regular.ttf',
  'indie_flower': 'IndieFlower-Regular.ttf',
  'kalam': 'Kalam-Regular.ttf',
  'shadows_into_light': 'ShadowsIntoLight.ttf',
};

final _extension = RegExp(
  r'\.(ttf|otf|ttc|woff2?|svg)$',
  caseSensitive: false,
);
String formatFontDisplayName(String filename) =>
    filename.replaceFirst(_extension, '');

bool isSingleLineSvgFont({String? fontName, Upload? fontFile}) {
  if (fontFile != null) {
    return fontFile.name.toLowerCase().endsWith('.svg');
  }
  return fontName != null && fontName.toLowerCase().endsWith('.svg');
}

typedef PreviewFontRegistrar = Future<void> Function(
  String family,
  Future<ByteData> Function() read,
);

class FontPreviewLoader {
  FontPreviewLoader._();
  static FontPreviewLoader instance = FontPreviewLoader._();
  static const maxConcurrent = 2;
  final _loaded = <String>{};
  final _pending = <String, Future<String?>>{};
  final _waiting = Queue<Completer<void>>();
  int _active = 0;

  @visibleForTesting
  static void resetForTest({PreviewFontRegistrar? overrideLoader}) {
    instance = FontPreviewLoader._()
      .._register = overrideLoader ?? _registerFont;
  }

  PreviewFontRegistrar _register = _registerFont;
  static Future<void> _registerFont(
    String family,
    Future<ByteData> Function() read,
  ) async {
    final bytes = await read();
    // Some engine backends silently ignore invalid font data.
    if (bytes.lengthInBytes < 12 ||
        !const {
          0x00010000,
          0x4f54544f,
          0x74727565,
          0x74746366,
          0x774f4646,
          0x774f4632,
        }.contains(bytes.getUint32(0))) {
      throw const FormatException('Invalid font header');
    }
    await (FontLoader(family)..addFont(Future.value(bytes))).load();
  }

  String? _primaryKey(String? name, Upload? upload) {
    if (isSingleLineSvgFont(fontName: name, fontFile: upload)) {
      return null;
    }
    if (upload != null) {
      return 'PanachePreview-Upload-${upload.contentHash}';
    }
    if (name == null || name.isEmpty) return null;
    return name == '霞鹜文楷.ttf' ? wenKaiFamily : 'PanachePreview-$name';
  }

  String? _cached(String? family) =>
      family == wenKaiFamily || _loaded.contains(family) ? family : null;

  String? cachedPrimaryFamily({required String? fontName, Upload? fontFile}) =>
      _cached(_primaryKey(fontName, fontFile));

  Future<String?> loadPrimaryFont({
    required String? fontName,
    Upload? fontFile,
  }) => _load(
    _primaryKey(fontName, fontFile),
    () => fontFile == null
        ? rootBundle.load('packages/handwriting_assets/font_assets/$fontName')
        : Future.value(ByteData.sublistView(fontFile.bytes)),
  );

  String? _latinKey(String? key) =>
      latinFontAssetFiles.containsKey(key) ? 'PanachePreview-Latin-$key' : null;

  String? cachedLatinFamily(String? latinKey) => _cached(_latinKey(latinKey));

  Future<String?> loadLatinFont(String? latinKey) => _load(
    _latinKey(latinKey),
    () => rootBundle.load(
      'packages/handwriting_assets/latin_fonts/${latinFontAssetFiles[latinKey]}',
    ),
  );

  Future<String?> _load(String? family, Future<ByteData> Function() read) {
    if (family == null || _cached(family) != null) return Future.value(family);
    return _pending.putIfAbsent(family, () => _registerQueued(family, read));
  }

  Future<String?> _registerQueued(
    String family,
    Future<ByteData> Function() read,
  ) async {
    if (_active == maxConcurrent) {
      final turn = Completer<void>();
      _waiting.add(turn);
      await turn.future;
    } else {
      _active++;
    }
    try {
      await Future.sync(() => _register(family, read));
      _loaded.add(family);
      return family;
    } catch (_) {
      return null;
    } finally {
      _pending.remove(family);
      if (_waiting.isEmpty) {
        _active--;
      } else {
        _waiting.removeFirst().complete();
      }
    }
  }
}
