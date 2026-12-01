import 'dart:convert';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import '../tex_packages/tex_package.dart';
import '../utils/prepare_text.dart';

@JS('self')
external web.DedicatedWorkerGlobalScope get workerScope;

@JS('JSON.stringify')
external String _stringify(JSAny? value);

extension type _Input(JSObject _) implements JSObject {
  external String get text;
  external String? get tableMode;
  external bool? get english;
  external JSArray? get packages;
}

void main() {
  workerScope.onmessage = ((web.MessageEvent event) {
    try {
      final input = event.data as _Input;
      final packages = input.packages;
      final result = prepareHandwritingText(
        input.text,
        tableMode: input.tableMode ?? 'latex',
        english: input.english == true,
        packages: packages == null || packages.length == 0
            ? const []
            : (jsonDecode(_stringify(packages)) as List)
                  .cast<Map<String, dynamic>>()
                  .map(TexPackage.fromJson),
      );
      workerScope.postMessage({'result': result}.jsify());
    } catch (_) {
      workerScope.postMessage({'error': true}.jsify());
    }
  }).toJS;
}
