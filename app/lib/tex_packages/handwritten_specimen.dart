import 'dart:async';
import 'dart:typed_data';

import '../services/engine_gateway.dart';
import '../services/workspace.dart';

Future<Uint8List?> renderHandwrittenSpecimen(
  Workspace workspace,
  String output, {
  required bool Function() isCurrent,
}) async {
  final gateway = ApiEngineGateway(workspace.api);
  final fields =
      workspace.settings.form(
          output,
          preview: true,
          pdf: false,
          supportsPngBlur: workspace.api.supportsPngBlur,
        )
        ..addAll({
          'ink_layers': 'false',
          'transparent_background': 'true',
          'width': '720',
          'height': '220',
          'top_margin': '36',
          'bottom_margin': '24',
          'left_margin': '44',
          'right_margin': '44',
          'font_size': '70',
          'line_spacing': '125',
          'is_underlined': 'false',
          'isUnderlined': 'false',
          'full_preview': 'false',
        })
        ..remove('paper_pattern');
  const timeout = Duration(seconds: 15);
  final id = await gateway
      .submit(GenerationRequest(fields, {'font_file': ?workspace.fontFile}))
      .timeout(timeout);
  for (var i = 0; i < 40 && isCurrent(); i++) {
    final task = await gateway.status(id).timeout(timeout);
    if (!isCurrent()) return null;
    if (task.phase == TaskPhase.completed) {
      final pages = await gateway.preview(id).timeout(timeout);
      if (pages.isEmpty) throw const FormatException('Empty preview');
      return pages.first;
    }
    if (task.phase.terminal) {
      throw StateError(task.errorMessage ?? task.phase.name);
    }
    await Future<void>.delayed(const Duration(milliseconds: 250));
  }
  if (isCurrent()) throw TimeoutException('Preview timed out');
  return null;
}
