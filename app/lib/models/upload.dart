import 'dart:typed_data';

import 'package:crypto/crypto.dart';

class Upload {
  const Upload(this.name, this.bytes);

  // Some file providers include folders in the display name.
  Upload.picked(String filename, this.bytes)
    : name = filename.split(RegExp(r'[/\\]')).last;

  final String name;
  final Uint8List bytes;

  static final _hashes = Expando<String>();
  String get contentHash => _hashes[this] ??= sha256.convert(bytes).toString();
}
