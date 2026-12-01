import 'dart:js_interop';

String get benchMode => Uri.base.queryParameters['mode'] ?? 'far';

@JS('benchStart')
external void benchStart();

@JS('benchFinish')
external void _finish(JSString result);

void benchFinish(String report) => _finish(report.toJS);
