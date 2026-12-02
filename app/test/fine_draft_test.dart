import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/services/fine_draft.dart';

void main() {
  final current = '4' * 64;
  final legacy = '3' * 64;
  final ramp = [
    [15, 20],
    [75, 85],
  ];
  final common = [
    for (var id = 1; id <= 3; id++)
      {
        'id': id,
        'dx': id,
        'dy': -3,
        'scale': 93,
        'angle': 13,
        'opacity': 74,
        'color': [120, 60, 30],
      },
  ];
  final parsed = FineEdits.fromJson({
    'key': current,
    'glyphs': [
      for (final row in common) {...row, 'opacity_ramp': ramp},
    ],
  });
  final draft = FineDraft.encode(
    FineEdits(current, parsed.glyphs, rollbackKey: legacy),
  );

  test(
    'a legacy save can reopen the complete current layout and gradients',
    () {
      expect(draft.edits['key'], legacy);
      final restored = FineDraft.read({
        'key': legacy,
        'glyphs': common,
      }, draft.extension)!;
      expect(restored.key, current);
      expect(restored.rollbackKey, legacy);
      expect(restored.glyphs, parsed.glyphs);
      expect(FineDraft.read(draft.edits, 'damaged')!.glyphs, parsed.glyphs);
      expect(FineDraft.read(draft.edits, null)!.key, current);
    },
  );

  test(
    'older edits retain their own layout, changed fields, and deletions',
    () {
      final restored = FineDraft.read({
        'key': legacy,
        'glyphs': [
          common.first,
          {...common[1], 'dx': 54},
          {...common.last, 'id': 4},
        ],
      }, draft.extension)!;
      expect(restored.key, legacy);
      expect(restored.rollbackKey, isNull);
      expect(restored.glyphs.keys, [1, 2, 4]);
      expect(restored.glyphs[1], parsed.glyphs[1]);
      expect(restored.glyphs[2]!.dx, 54);
      expect(restored.glyphs[2]!.opacityRamp, isNull);
      expect(restored.glyphs[4]!.opacityRamp, isNull);
    },
  );

  test(
    'invalid or unrelated recovery metadata preserves readable legacy fields',
    () {
      for (final bad in [
        '{',
        draft.extension!.replaceFirst(current, 'a${current.substring(1)}'),
        draft.extension!.replaceFirst('[[15,20]', '[[15,21]'),
        '[]',
        jsonEncode({'key': current}),
        jsonEncode({...jsonDecode(draft.extension!) as Map, 'layoutKey': 1}),
        jsonEncode({...jsonDecode(draft.extension!) as Map, 'ramps': []}),
      ]) {
        final restored = FineDraft.read({
          'key': legacy,
          'glyphs': common,
        }, bad)!;
        expect(restored.key, legacy);
        expect(restored.glyphs[1]!.dx, 1);
        expect(restored.glyphs[1]!.opacityRamp, isNull);
      }
      final different = FineDraft.read({
        'key': '2' * 64,
        'glyphs': common,
      }, draft.extension)!;
      expect(different.key, '2' * 64);
      expect(different.glyphs[1]!.opacityRamp, isNull);
    },
  );
}
