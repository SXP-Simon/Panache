import 'dart:convert';

import 'package:crypto/crypto.dart';

import '../models/fine_edit.dart';

/// Older clients rewrite only the fields they understand in flutter.workspace.
/// Keep the layout identity and gradients they cannot round-trip in a second slot.
class FineDraft {
  static const extensionSlot = 'flutter.workspace.fine';

  static ({Map<String, dynamic> edits, String? extension}) encode(
    FineEdits fine, {
    FinePage? page,
  }) {
    final edits = fine.toJson();
    // A previously saved single-key draft can learn its alias from a new preview.
    final rollbackKey =
        fine.rollbackKey ??
        (page?.key == fine.key ? page?.rollbackKey : null) ??
        fine.key;
    final ramps = <String, Object>{};
    final common = <Map<String, dynamic>>[];
    for (final row in (edits['glyphs'] as List).cast<Map<String, dynamic>>()) {
      final fields = Map.of(row);
      final ramp = fields.remove('opacity_ramp');
      if (ramp != null) {
        ramps[row['id'].toString()] = {
          'common': _digest(fields),
          'value': ramp,
        };
      }
      common.add(fields);
    }
    String? extension;
    if (rollbackKey != fine.key || ramps.isNotEmpty) {
      final recovery = {
        'key': rollbackKey,
        'layoutKey': fine.key,
        'common': _digest(common),
        'ramps': ramps,
      };
      extension = jsonEncode({...recovery, 'checksum': _digest(recovery)});
    }
    return (
      edits: {...edits, 'key': rollbackKey, 'layoutKey': fine.key},
      extension: extension,
    );
  }

  static FineEdits? read(Map<String, dynamic> json, String? extension) {
    final FineEdits common;
    try {
      common = FineEdits.fromJson(json);
    } on FormatException {
      return null;
    } on TypeError {
      return null;
    }

    try {
      if (json.containsKey('layoutKey')) {
        return _withLayout(json, json['layoutKey'], common.key);
      }
      if (extension == null || extension.isEmpty) return common;
      final extra = jsonDecode(extension) as Map<String, dynamic>;
      final checksum = extra.remove('checksum');
      if (extra['key'] != common.key || checksum != _digest(extra)) {
        return common;
      }
      final rows = (common.toJson()['glyphs'] as List)
          .cast<Map<String, dynamic>>();
      // An edit made on the older renderer uses its own geometry. An unchanged
      // legacy save can reopen with the exact original layout.
      final layout = extra['common'] == _digest(rows)
          ? extra['layoutKey']
          : common.key;
      final ramps = extra['ramps'] as Map<String, dynamic>;
      for (final row in rows) {
        final saved = ramps[row['id'].toString()];
        // A deleted or independently replaced glyph can reuse the same ID.
        if (!row.containsKey('opacity_ramp') &&
            saved is Map &&
            saved['common'] == _digest(row)) {
          row['opacity_ramp'] = saved['value'];
        }
      }
      return _withLayout({'glyphs': rows}, layout, common.key);
    } on FormatException {
      return common;
    } on TypeError {
      return common;
    }
  }

  static FineEdits _withLayout(
    Map<String, dynamic> json,
    Object? layout,
    String rollbackKey,
  ) {
    final restored = FineEdits.fromJson({...json, 'key': layout});
    return FineEdits(
      restored.key,
      restored.glyphs,
      rollbackKey: restored.key == rollbackKey ? null : rollbackKey,
    );
  }

  static String _digest(Object value) =>
      sha256.convert(utf8.encode(jsonEncode(value))).toString();
}
