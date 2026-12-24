import 'dart:typed_data';

import 'package:crypto/crypto.dart';

class Upload {
  const Upload(this.name, this.bytes);
  final String name;
  final Uint8List bytes;

  static final _hashes = Expando<String>();
  String get contentHash => _hashes[this] ??= sha256.convert(bytes).toString();
}
