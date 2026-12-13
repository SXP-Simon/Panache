import 'dart:convert';
import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/handwriting_profile.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'workspace_test.dart' show ControlledApi, MemoryStorage;

void main() {
  for (final name in ['morning', 'evening', 'guided']) {
    test('roundtrip $name', () async {
      final dir = Platform.environment['PANACHE_EXCHANGE']!;
      final source = File(
        '$dir/$name-mcp.panache-profile.json',
      ).readAsStringSync();
      final p = HandwritingProfile.parse(source);
      final storage = MemoryStorage();
      Future<Workspace> boot() async {
        final w = Workspace(api: ControlledApi(), storage: storage);
        await w.initialize();
        addTearDown(w.dispose);
        return w;
      }

      final first = await boot();
      expect(await first.changeProfile(next: p), isTrue);
      final reloaded = await boot();
      final saved = reloaded.profiles.single;
      final settings = Settings();
      saved.apply(settings);
      final form = settings.form('明月', preview: true, pdf: false);
      expect(form['sample_blending'], 'true');
      expect(form['writing_rhythm'], '54');
      expect(form['optical_spacing'], '48');
      expect(form['math_pen_dynamics'], 'true');
      expect(settings.handSamples!.forms, name == 'guided' ? 24 : 50);
      expect(jsonDecode(jsonEncode(saved)), jsonDecode(source));
      File(
        '$dir/$name-flutter.panache-profile.json',
      ).writeAsStringSync(jsonEncode(saved));
    });
  }
}
