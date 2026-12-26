import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';

import '../models/upload.dart';

bool get usesMobileImagePicker =>
    !kIsWeb &&
    (defaultTargetPlatform == TargetPlatform.android ||
        defaultTargetPlatform == TargetPlatform.iOS);

enum ImageSource {
  gallery,
  files;

  Future<FilePickerResult?> pick({
    required List<String> extensions,
    bool multiple = false,
    bool stream = false,
    FilePicker? picker,
  }) {
    final album = this == gallery;
    return (picker ?? FilePicker.platform).pickFiles(
      type: album ? FileType.image : FileType.custom,
      allowedExtensions: album ? null : extensions,
      allowMultiple: multiple,
      // On iOS this asks PHPicker for a compatible representation of HEIC.
      compressionQuality: album && defaultTargetPlatform == TargetPlatform.iOS
          ? 100
          : 0,
      withReadStream: stream,
      withData: !stream && !(usesMobileImagePicker && multiple),
    );
  }
}

Future<List<Upload>> pickPaperImages(
  ImageSource source, {
  required int limit,
  FilePicker? picker,
}) async {
  if (limit <= 0) return const [];
  final result = await source.pick(
    extensions: const ['png', 'jpg', 'jpeg'],
    multiple: limit > 1,
    picker: picker,
  );
  if (result == null) return const [];
  final images = <Upload>[];
  // Native galleries may return unlimited selections. Only load the sheets
  // that still fit in the rotation into Dart memory.
  for (final file in result.files.take(limit)) {
    if (file.bytes == null && (kIsWeb || file.path == null)) {
      throw const FormatException('image-unreadable');
    }
    final bytes = file.bytes ?? await file.xFile.readAsBytes();
    if (bytes.isEmpty) throw const FormatException('image-empty');
    images.add(Upload.picked(file.name, bytes));
  }
  return images;
}
