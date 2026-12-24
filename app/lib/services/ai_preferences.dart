import 'dart:convert';

import 'package:shared_preferences/shared_preferences.dart';

/// 保存在本机（Web 即 localStorage）的 AI 撰写偏好：选中的服务商、默认模型与模型列表缓存。
/// API Key 只在服务端环境变量里，这里从不保存密钥。
class AiPreferences {
  static const providerKey = 'panache.ai.provider';
  static const modelKey = 'panache.ai.model';
  static const modelsKey = 'panache.ai.models';

  String? provider;
  String? model;
  final Map<String, List<String>> _models = {};

  Future<void> restore() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      provider = prefs.getString(providerKey);
      model = prefs.getString(modelKey);
      final raw = prefs.getString(modelsKey);
      if (raw != null && raw.isNotEmpty) {
        final decoded = jsonDecode(raw);
        if (decoded is Map) {
          for (final entry in decoded.entries) {
            if (entry.value is List) {
              _models['${entry.key}'] = [
                for (final m in entry.value as List) '$m',
              ];
            }
          }
        }
      }
    } catch (_) {
      /* Unavailable storage keeps empty defaults. */
    }
  }

  List<String> modelsFor(String? provider) =>
      provider == null ? const [] : (_models[provider] ?? const []);

  Future<void> setModels(String provider, List<String> models) async {
    _models[provider] = List.unmodifiable(models);
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString(modelsKey, jsonEncode(_models));
    } catch (_) {
      /* Ignore storage failures: models stay in memory for this session. */
    }
  }

  Future<void> save({String? provider, String? model}) async {
    this.provider = provider;
    this.model = model;
    try {
      final prefs = await SharedPreferences.getInstance();
      if (provider != null && provider.isNotEmpty) {
        await prefs.setString(providerKey, provider);
      } else {
        await prefs.remove(providerKey);
      }
      if (model != null && model.isNotEmpty) {
        await prefs.setString(modelKey, model);
      } else {
        await prefs.remove(modelKey);
      }
    } catch (_) {
      /* Ignore storage failures: preferences stay in memory for this session. */
    }
  }
}
