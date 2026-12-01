import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/models/ink_page.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/services/workspace_storage.dart';

import 'workspace_test.dart' show ControlledApi;

void main() {
  final dir = Platform.environment['DRAFT_FIXTURE_DIR']!;
  final version = 'new';
  final phase = Platform.environment['STAGE']!;
  final phases = phase.split(',');
  for (final spec in phases) {
    final parts = spec.split('.');
    final store = File('$dir/store-${parts[0]}.json');
    final mode = parts[1];
    final layout = int.parse(parts[2]);
    test('$version $spec', () async {
      TestWidgetsFlutterBinding.ensureInitialized();
      final initial = store.existsSync()
          ? (jsonDecode(store.readAsStringSync()) as Map).cast<String, Object>()
          : <String, Object>{};
      SharedPreferences.setMockInitialValues({
        for (final e in initial.entries) "flutter.${e.key}": e.value,
      });
      final prefs = await SharedPreferences.getInstance();
      final w = Workspace(
        api: ControlledApi(fineEdit: true),
        storage: PreferencesWorkspaceStorage(prefs),
      );
      await w.initialize();
      if (mode == 'seed') {
        w.text = '回退 ABC';
        w.settings
          ..monospaced = true
          ..layoutStyle = 'homework'
          ..englishSpacing = true;
      }
      expect(w.text, '回退 ABC');
      final page = FinePage.fromJson(
        jsonDecode(File('$dir/$version-$layout.json').readAsStringSync()),
      );
      final ink = InkPage(Uint8List(0), null, fine: page);
      w.generation
        ..pages = [ink.paper]
        ..inkPages = [ink]
        ..previewRevision = w.editRevision;
      final ids = page.glyphs.take(3).map((e) => e.id).toList();
      expect(ids.length, 3);
      if (mode == 'seed') {
        w.applyFineEdits(page, [
          for (final id in ids)
            (
              id: id,
              dx: 10 + id,
              dy: -5,
              scale: 121,
              angle: 12,
              opacity: 70,
              color: 0xff115588,
              thickness: 2,
              softness: 1,
              warp: (1.0, .01, 1.0, .02, 1.0, -1.0, .0001, .0002),
              opacityRamp: (start: 15, from: 12, end: 81, to: 94),
            ),
        ]);
      } else {
        final edits = w.fineAdjustments(page);
        if (mode == 'cleared') {
          expect(edits, isEmpty);
        } else {
          expect(edits[ids.first]?.dx, mode == 'changed' ? 84 : 10 + ids.first);
          final check = edits[ids[1]]!;
          expect(check.dy, -5);
          expect(check.angle, 12);
          expect(check.color, 0xff115588);
          expect(check.warp?.$8, .0002);
          if (parts[0].startsWith("new")) {
            expect(check.opacityRamp, (start: 15, from: 12, end: 81, to: 94));
            if (mode == "changed") {
              expect(edits[ids.first]!.opacityRamp, isNull);
              expect(edits.containsKey(ids.last), isFalse);
            }
          }
          if (mode == 'edit') {
            w.applyFineEdits(page, [
              (
                id: ids.first,
                dx: 84,
                dy: 0,
                scale: 100,
                angle: 0,
                opacity: 80,
                color: null,
                thickness: 0,
                softness: 0,
                warp: null,
                opacityRamp: null,
              ),
              defaultFineAdjustment(ids.last),
            ]);
          } else if (mode == 'clear') {
            w.applyFineEdits(page, [
              for (final id in ids) defaultFineAdjustment(id),
            ]);
          }
        }
      }
      expect(await w.persistDraft(), isTrue);
      w.dispose();
      await w.persist();
      store.writeAsStringSync(
        jsonEncode({for (final k in prefs.getKeys()) k: prefs.get(k)}),
      );
      print('$version $spec key=${page.key} saved keys=${prefs.getKeys()}');
    });
  }
}
