import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:http/http.dart' as http;

import '../models/engine_failure.dart';
import '../models/task_phase.dart';
import '../models/upload.dart';

export '../models/engine_failure.dart' show ApiException;
export '../models/upload.dart' show Upload;

class HandwritingApi {
  HandwritingApi(this.base, {http.Client? client, String? accessToken})
    : accessToken =
          accessToken ??
          (kIsWeb
              ? ''
              : const String.fromEnvironment('HANDWRITING_ACCESS_TOKEN')),
      client = client ?? http.Client();
  final String base;
  final String accessToken;
  bool get usesMobilePaperLimits => false;
  Future<Uint8List?> readPaperExif(Upload file) async => null;
  Map<String, String> get headers =>
      accessToken.isEmpty ? const {} : {'Authorization': 'Bearer $accessToken'};
  final http.Client client;
  Uri uri(String path) => Uri.parse('$base$path');

  Future<http.Response> checked(Future<http.Response> future) async {
    final response = await future.timeout(const Duration(seconds: 90));
    if (response.statusCode < 200 || response.statusCode >= 300) {
      dynamic data;
      try {
        data = jsonDecode(utf8.decode(response.bodyBytes));
      } catch (_) {
        /* Non-JSON HTTP error. */
      }
      throw ApiException(
        data is Map
            ? '${data['message'] ?? data['error'] ?? data['detail'] ?? response.statusCode}'
            : 'HTTP ${response.statusCode}',
        status: response.statusCode,
        code: data is Map
            ? (data['code'] ?? data['error_code']) as String?
            : null,
        waitSeconds: data is Map
            ? data['estimated_wait_seconds'] as int?
            : null,
      );
    }
    return response;
  }

  Future<dynamic> getJson(String path) async => jsonDecode(
    utf8.decode(
      (await checked(client.get(uri(path), headers: headers))).bodyBytes,
    ),
  );

  Future<http.Response> multipart(
    String path,
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) async {
    final request = http.MultipartRequest('POST', uri(path))
      ..fields.addAll(fields)
      ..headers.addAll(headers);
    if (taskId != null) request.headers['X-Panache-Task-Id'] = taskId;
    for (final entry in files.entries) {
      request.files.add(
        http.MultipartFile.fromBytes(
          entry.key,
          entry.value.bytes,
          filename: entry.value.name,
        ),
      );
    }
    return checked(client.send(request).then(http.Response.fromStream));
  }

  Future<Map<String, dynamic>> importFile(String path, Upload file) async {
    final response = await multipart(path, {}, {'file': file});
    return jsonDecode(utf8.decode(response.bodyBytes)) as Map<String, dynamic>;
  }

  Future<Map<String, dynamic>> pdfPage(
    Upload file,
    int pageIndex,
    String mode,
  ) async {
    final response = await multipart(
      '/api/pdfpageprocess',
      {'pageIndex': '$pageIndex', 'mode': mode},
      {'file': file},
    );
    return jsonDecode(utf8.decode(response.bodyBytes)) as Map<String, dynamic>;
  }

  Future<String> submit(
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) async {
    final response = await multipart(
      '/api/generate_handwriting',
      fields,
      files,
      taskId: taskId,
    );
    final data = jsonDecode(utf8.decode(response.bodyBytes)) as Map;
    if (data['task_id'] is! String) throw ApiException('Missing task_id');
    if (taskId != null && data['task_id'] != taskId) {
      throw ApiException('Task identity mismatch');
    }
    return data['task_id'];
  }

  Future<Map<String, dynamic>> status(String id) async =>
      (await getJson('/api/generate_handwriting/task/$id'))
          as Map<String, dynamic>;
  Future<http.Response> result(String id) => checked(
    client.get(
      uri('/api/generate_handwriting/task/$id/result'),
      headers: headers,
    ),
  );
  bool _supportsCancel = false;
  bool _supportsSubmissionId = false;
  String? createTaskId() {
    if (!_supportsSubmissionId) return null;
    final random = Random.secure();
    final bytes = List.generate(16, (_) => random.nextInt(256));
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    final hex = bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
    return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-${hex.substring(12, 16)}-${hex.substring(16, 20)}-${hex.substring(20)}';
  }

  bool get supportsCancel => _supportsCancel;
  bool supportsLocalFonts = false;
  bool supportsFineEdit = false;
  bool supportsPreviewPage = false;
  bool supportsPngBlur = false;
  void configureCapabilities(dynamic info) {
    supportsLocalFonts =
        info is Map &&
        info['capabilities'] is Map &&
        info['capabilities']['local_fonts'] == true;
    supportsPngBlur =
        info is Map &&
        info['capabilities'] is Map &&
        info['capabilities']['export_blur'] == true;
    supportsPreviewPage =
        info is Map &&
        info['capabilities'] is Map &&
        info['capabilities']['preview_page'] == true;
    supportsFineEdit =
        info is Map &&
        info['capabilities'] is Map &&
        info['capabilities']['fine_edit'] == true;
    _supportsCancel =
        info is Map &&
        info['capabilities'] is Map &&
        info['capabilities']['task_cancellation'] == true;
    _supportsSubmissionId =
        _supportsCancel && info['capabilities']['task_submission_id'] == true;
  }

  Future<void> cancelTask(String id) async {
    if (!supportsCancel) throw UnsupportedError('Cancellation unavailable');
    await checked(
      client.post(
        uri('/api/generate_handwriting/task/$id/cancel'),
        headers: headers,
      ),
    );
    await waitForTaskExit(id);
  }

  /// A cancellation acknowledgement is not proof that the renderer has exited.
  Future<void> waitForTaskExit(String id) async {
    final deadline = DateTime.now().add(const Duration(minutes: 2));
    while (true) {
      final data = await status(id);
      final phase = data['task_status'] ?? data['status'];
      if (TaskPhase.fromWire(phase)?.terminal == true) return;
      if (DateTime.now().isAfter(deadline)) {
        throw TimeoutException('Task cancellation has not been confirmed');
      }
      await Future<void>.delayed(const Duration(milliseconds: 150));
    }
  }

  Future<List<Uint8List>> preview(String id) async {
    final response = await result(id);
    if (response.headers['content-type']?.contains('json') ?? false) {
      final data = jsonDecode(utf8.decode(response.bodyBytes)) as Map;
      if (data['layers'] case final List layers) {
        return [
          for (final page in layers)
            Uint8List.fromList(utf8.encode(jsonEncode(page))),
        ];
      }
      if (data['ink_layers'] case final List inks) {
        final papers = data['images'] as List;
        if (papers.length != inks.length) {
          throw ApiException('Invalid ink layers');
        }
        return [
          for (var i = 0; i < papers.length; i++)
            Uint8List.fromList(
              utf8.encode(jsonEncode({'paper': papers[i], 'ink': inks[i]})),
            ),
        ];
      }
      return [
        for (final image in data['images'] as List)
          base64Decode(image as String),
      ];
    }
    return [response.bodyBytes];
  }

  /// AI 撰写辅助：读取服务端已配置的 AI 服务商（密钥来自环境变量或服务端本地配置）。
  Future<Map<String, dynamic>> aiConfig() async {
    final data = await getJson('/api/ai/config');
    return data is Map<String, dynamic> ? data : <String, dynamic>{};
  }

  /// AI 撰写辅助：拉取某个服务商的可用模型列表。
  Future<List<String>> aiModels(String? provider) async {
    final query = provider == null || provider.isEmpty
        ? ''
        : '?provider=${Uri.encodeQueryComponent(provider)}';
    final data = await getJson('/api/ai/models$query');
    if (data is Map && data['models'] is List) {
      return [for (final m in data['models'] as List) '$m'];
    }
    return const [];
  }

  /// AI 撰写辅助：在应用设置里保存某个服务商的 API Key，写入服务端本地配置文件。
  /// 传入空串表示清除界面保存的密钥（若容器环境变量里有则回退到环境变量）。
  Future<Map<String, dynamic>> aiSetKey(String provider, String apiKey) async {
    final response = await checked(
      client.put(
        uri('/api/ai/config'),
        headers: {
          'Content-Type': 'application/json',
          'Accept': 'application/json',
          ...headers,
        },
        body: jsonEncode({'provider': provider, 'api_key': apiKey}),
      ),
    );
    final data = jsonDecode(utf8.decode(response.bodyBytes));
    return data is Map<String, dynamic> ? data : <String, dynamic>{};
  }

  /// AI 撰写辅助：按写作要求生成正文（超时比普通请求长，服务端默认 120 秒）。
  Future<String> aiChat({
    String? provider,
    String? model,
    required String instruction,
    String? context,
    bool chinese = true,
  }) async {
    final response = await client
        .post(
          uri('/api/ai/chat'),
          headers: {
            'Content-Type': 'application/json',
            'Accept': 'application/json',
            ...headers,
          },
          body: jsonEncode({
            if (provider != null && provider.isNotEmpty) 'provider': provider,
            if (model != null && model.isNotEmpty) 'model': model,
            'instruction': instruction,
            if (context != null && context.isNotEmpty) 'context': context,
            'chinese': chinese,
          }),
        )
        .timeout(const Duration(seconds: 240));
    if (response.statusCode < 200 || response.statusCode >= 300) {
      dynamic data;
      try {
        data = jsonDecode(utf8.decode(response.bodyBytes));
      } catch (_) {
        /* Non-JSON HTTP error. */
      }
      throw ApiException(
        data is Map
            ? '${data['message'] ?? data['error'] ?? response.statusCode}'
            : 'HTTP ${response.statusCode}',
        status: response.statusCode,
        code: data is Map ? data['error_code'] as String? : null,
      );
    }
    final data = jsonDecode(utf8.decode(response.bodyBytes)) as Map;
    return '${data['text'] ?? ''}';
  }

  void close() => client.close();
}
