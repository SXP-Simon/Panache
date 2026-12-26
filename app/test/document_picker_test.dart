import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/services/document_picker.dart';

class _Picker extends FilePicker {
  _Picker({this.file, this.error});
  final PlatformFile? file;
  final PlatformException? error;
  int calls = 0;

  @override
  Future<FilePickerResult?> pickFiles({
    String? dialogTitle,
    String? initialDirectory,
    FileType type = FileType.any,
    List<String>? allowedExtensions,
    Function(FilePickerStatus)? onFileLoading,
    bool allowCompression = false,
    int compressionQuality = 0,
    bool allowMultiple = false,
    bool withData = false,
    bool withReadStream = false,
    bool lockParentWindow = false,
    bool readSequential = false,
  }) async {
    calls++;
    expect(type, FileType.custom);
    expect(allowedExtensions, documentImportExtensions);
    expect(withData, isTrue);
    expect(allowMultiple, isFalse);
    if (error != null) throw error!;
    return file == null ? null : FilePickerResult([file!]);
  }
}

Matcher failure(String code) =>
    isA<DocumentPickerException>().having((error) => error.code, 'code', code);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel = MethodChannel('io.github.sxpsimon.panache/documents');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  var nativeCalls = 0;
  setUp(() {
    debugDefaultTargetPlatformOverride = TargetPlatform.android;
    nativeCalls = 0;
    messenger.setMockMethodCallHandler(channel, (call) async {
      nativeCalls++;
      expect(call.method, 'pick');
      return null;
    });
  });
  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    messenger.setMockMethodCallHandler(channel, null);
  });

  test(
    'normal selection and cancellation never launch native recovery',
    () async {
      final bytes = Uint8List.fromList([37, 80, 68, 70]);
      final file = await pickDocument(
        picker: _Picker(
          file: PlatformFile(name: '/storage/下载/题目.PDF', size: 4, bytes: bytes),
        ),
      );
      expect(file!.name, '题目.PDF');
      expect(file.bytes, bytes);
      expect(await pickDocument(picker: _Picker()), isNull);
      expect(nativeCalls, 0);
    },
  );

  test('mobile picker failures do not expose provider paths', () async {
    final picker = _Picker(
      error: PlatformException(
        code: 'read_failed',
        message: '/storage/draft.pdf',
      ),
    );
    await expectLater(
      pickDocument(picker: picker),
      throwsA(failure('document_unreadable')),
    );
  });

  test(
    'unknown_path only offers recovery on Android without retrying',
    () async {
      final error = PlatformException(
        code: 'unknown_path',
        message: 'Failed to retrieve path.',
      );
      final picker = _Picker(error: error);
      await expectLater(
        pickDocument(picker: picker),
        throwsA(failure('document_picker_recoverable')),
      );
      expect(picker.calls, 1);
      expect(nativeCalls, 0);
      debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
      await expectLater(
        pickDocument(picker: picker),
        throwsA(failure('document_unreadable')),
      );
    },
  );

  test(
    'missing bytes offer recovery but empty bytes and size failure do not',
    () async {
      await expectLater(
        pickDocument(
          picker: _Picker(file: PlatformFile(name: 'cloud.pdf', size: 10)),
        ),
        throwsA(failure('document_picker_recoverable')),
      );
      await expectLater(
        pickDocument(
          picker: _Picker(
            file: PlatformFile(name: 'empty.pdf', size: 0, bytes: Uint8List(0)),
          ),
        ),
        throwsA(failure('document_unreadable')),
      );
      await expectLater(
        pickDocument(
          picker: _Picker(
            file: PlatformFile(name: 'big.pdf', size: 16 * 1024 * 1024 + 1),
          ),
        ),
        throwsA(failure('document_too_large')),
      );
      expect(nativeCalls, 0);
    },
  );

  test(
    'explicit recovery accepts bytes and returns null for user cancellation',
    () async {
      expect(await recoverAndroidDocument(), isNull);
      messenger.setMockMethodCallHandler(
        channel,
        (call) async => {
          'name': '云端题目.pdf',
          'bytes': Uint8List.fromList([37, 80, 68, 70]),
        },
      );
      final file = await recoverAndroidDocument();
      expect(file!.name, '云端题目.pdf');
      expect(file.bytes, [37, 80, 68, 70]);
    },
  );

  test(
    'native errors propagate a stable code without opening another picker',
    () async {
      for (final code in [
        'document_too_large',
        'document_picker_unavailable',
        'document_unreadable',
      ]) {
        messenger.setMockMethodCallHandler(channel, (call) async {
          nativeCalls++;
          throw PlatformException(code: code);
        });
        await expectLater(recoverAndroidDocument(), throwsA(failure(code)));
      }
      expect(nativeCalls, 3);
    },
  );

  test(
    'recovery validates native payload and actual byte length independently',
    () async {
      for (final entry in [
        ({'name': 'bad.pdf', 'bytes': 'not bytes'}, 'document_unreadable'),
        (
          {'name': 'bad.exe', 'bytes': Uint8List(1)},
          'document_type_unsupported',
        ),
        ({'name': 'pdf', 'bytes': Uint8List(1)}, 'document_type_unsupported'),
        ({'name': 'empty.pdf', 'bytes': Uint8List(0)}, 'document_unreadable'),
        (
          {'name': 'large.pdf', 'bytes': Uint8List(16 * 1024 * 1024 + 1)},
          'document_too_large',
        ),
      ]) {
        messenger.setMockMethodCallHandler(channel, (_) async => entry.$1);
        await expectLater(recoverAndroidDocument(), throwsA(failure(entry.$2)));
      }
    },
  );
}
