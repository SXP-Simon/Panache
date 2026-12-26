import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../models/upload.dart';

// The bundled Rust bridge accepts document uploads up to 16 MiB.
const maxMobileDocumentImportBytes = 16 * 1024 * 1024;
const documentImportExtensions = ['txt', 'docx', 'doc', 'pdf', 'rtf'];
const _documents = MethodChannel('io.github.sxpsimon.panache/documents');

class DocumentPickerException implements Exception {
  const DocumentPickerException(this.code);
  final String code;

  @override
  String toString() => code;
}

bool get _android => !kIsWeb && defaultTargetPlatform == TargetPlatform.android;
bool get _mobile =>
    !kIsWeb && (_android || defaultTargetPlatform == TargetPlatform.iOS);

/// Keep the usual picker; the caller offers recovery only after user consent.
Future<Upload?> pickDocument({FilePicker? picker}) async {
  final FilePickerResult? result;
  try {
    result = await (picker ?? FilePicker.platform).pickFiles(
      type: FileType.custom,
      allowedExtensions: documentImportExtensions,
      withData: true,
    );
  } on PlatformException catch (error) {
    if (error.code == 'unknown_path') {
      throw DocumentPickerException(
        _android ? 'document_picker_recoverable' : 'document_unreadable',
      );
    }
    if (_mobile) throw const DocumentPickerException('document_unreadable');
    rethrow;
  }
  if (result == null) return null;
  if (result.files.length != 1) {
    throw const DocumentPickerException('document_unreadable');
  }
  final file = result.files.single;
  if (_mobile && file.size > maxMobileDocumentImportBytes) {
    throw const DocumentPickerException('document_too_large');
  }
  if (file.bytes == null) {
    throw DocumentPickerException(
      _android ? 'document_picker_recoverable' : 'document_unreadable',
    );
  }
  return _checkedUpload(file.name, file.bytes!);
}

/// Called only from the explicit recovery button, never from [pickDocument].
Future<Upload?> recoverAndroidDocument() async {
  if (!_android) {
    throw const DocumentPickerException('document_picker_unavailable');
  }
  final Map<Object?, Object?>? result;
  try {
    result = await _documents.invokeMapMethod<Object?, Object?>('pick');
  } on MissingPluginException {
    throw const DocumentPickerException('document_picker_unavailable');
  } on PlatformException catch (error) {
    throw DocumentPickerException(error.code);
  }
  if (result == null) return null;
  final name = result['name'];
  final bytes = result['bytes'];
  if (name is! String || bytes is! Uint8List) {
    throw const DocumentPickerException('document_unreadable');
  }
  return _checkedUpload(name, bytes);
}

Upload _checkedUpload(String name, Uint8List bytes) {
  if (_mobile && bytes.length > maxMobileDocumentImportBytes) {
    throw const DocumentPickerException('document_too_large');
  }
  if (bytes.isEmpty || name.isEmpty) {
    throw const DocumentPickerException('document_unreadable');
  }
  if (!name.contains('.') ||
      !documentImportExtensions.contains(name.split('.').last.toLowerCase())) {
    throw const DocumentPickerException('document_type_unsupported');
  }
  return Upload.picked(name, bytes);
}
