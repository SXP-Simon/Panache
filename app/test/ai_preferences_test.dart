import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/screens/dialogs/ai_settings_dialog.dart';
import 'package:handwriting_app/services/ai_preferences.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('restores provider, default model and cached model lists', () async {
    SharedPreferences.setMockInitialValues({
      'panache.ai.provider': 'deepseek',
      'panache.ai.model': 'deepseek-v4-pro',
      'panache.ai.models': '{"deepseek":["deepseek-flash","deepseek-v4-pro"]}',
    });
    final prefs = AiPreferences();
    await prefs.restore();
    expect(prefs.provider, 'deepseek');
    expect(prefs.model, 'deepseek-v4-pro');
    expect(prefs.modelsFor('deepseek'), ['deepseek-flash', 'deepseek-v4-pro']);
    expect(prefs.modelsFor('openai'), isEmpty);
    expect(prefs.modelsFor(null), isEmpty);
  });

  test('saves provider, default model and models across instances', () async {
    SharedPreferences.setMockInitialValues({});
    final prefs = AiPreferences();
    await prefs.save(provider: 'openai', model: 'gpt-4o-mini');
    await prefs.setModels('openai', ['gpt-4o-mini', 'gpt-4o']);
    final again = AiPreferences();
    await again.restore();
    expect(again.provider, 'openai');
    expect(again.model, 'gpt-4o-mini');
    expect(again.modelsFor('openai'), ['gpt-4o-mini', 'gpt-4o']);
  });

  test('clearing provider removes stored key', () async {
    SharedPreferences.setMockInitialValues({
      'panache.ai.provider': 'deepseek',
      'panache.ai.model': 'deepseek-flash',
    });
    final prefs = AiPreferences();
    await prefs.restore();
    await prefs.save(provider: '', model: '');
    final again = AiPreferences();
    await again.restore();
    expect(again.provider, isNull);
    expect(again.model, isNull);
  });

  test('provider info parses key source and masked hint', () {
    final info = AiProviderInfo.fromJson({
      'id': 'deepseek',
      'name': 'DeepSeek',
      'base_url': 'https://api.deepseek.com/v1',
      'configured': true,
      'key_source': 'file',
      'key_hint': '••••1234',
      'env_api_key': 'HANDWRITING_AI_DEEPSEEK_API_KEY',
    });
    expect(info.configured, isTrue);
    expect(info.keySource, 'file');
    expect(info.keyHint, '••••1234');
    final unconfigured = AiProviderInfo.fromJson({'id': 'openai'});
    expect(unconfigured.configured, isFalse);
    expect(unconfigured.keySource, isNull);
    expect(unconfigured.keyHint, isNull);
  });
}
