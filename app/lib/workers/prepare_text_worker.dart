import 'dart:convert';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import '../tex_packages/tex_package.dart';
import '../utils/prepare_text.dart';
import 'mcp_tex_packages.dart';

@JS('self')
external web.DedicatedWorkerGlobalScope get workerScope;

@JS('JSON.stringify')
external String _stringify(JSAny? value);

extension type _Input(JSObject _) implements JSObject {
  external String get text;
  external String? get tableMode;
  external bool? get english;
  external JSArray? get packages;
  external JSObject? get mcpTex;
}

Iterable<TexPackage> _decodePackages(JSArray? packages) =>
    packages == null || packages.length == 0
    ? const []
    : (jsonDecode(_stringify(packages)) as List)
          .cast<Map<String, dynamic>>()
          .map(TexPackage.fromJson);

void main() {
  workerScope.onmessage = ((web.MessageEvent event) {
    try {
      final input = event.data as _Input;
      final mcpTex = input.mcpTex;
      final packages = _decodePackages(input.packages);
      if (mcpTex != null) {
        final request = jsonDecode(_stringify(mcpTex)) as Map<String, dynamic>;
        workerScope.postMessage(
          handleMcpTex(request, input.text, packages).jsify(),
        );
        return;
      }
      final result = prepareHandwritingText(
        input.text,
        tableMode: input.tableMode ?? 'latex',
        english: input.english == true,
        packages: packages,
      );
      workerScope.postMessage({'result': result}.jsify());
    } catch (_) {
      workerScope.postMessage({'error': true}.jsify());
    }
  }).toJS;
}
