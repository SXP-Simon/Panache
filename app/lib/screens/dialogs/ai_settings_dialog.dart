import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/ai_preferences.dart';
import '../../services/api.dart';

/// 服务端 `/api/ai/config` 返回的服务商信息。
class AiProviderInfo {
  const AiProviderInfo({
    required this.id,
    required this.name,
    required this.baseUrl,
    required this.configured,
    required this.defaultModel,
    required this.envApiKey,
    required this.keySource,
    required this.keyHint,
  });

  factory AiProviderInfo.fromJson(Map json) => AiProviderInfo(
    id: '${json['id'] ?? ''}',
    name: '${json['name'] ?? json['id'] ?? ''}',
    baseUrl: '${json['base_url'] ?? ''}',
    configured: json['configured'] == true,
    defaultModel: json['default_model'] as String?,
    envApiKey: '${json['env_api_key'] ?? ''}',
    keySource: json['key_source'] as String?,
    keyHint: json['key_hint'] as String?,
  );

  final String id, name, baseUrl, envApiKey;
  final bool configured;
  final String? defaultModel;

  /// 生效密钥的来源：`file`（应用设置写入的本地配置文件）、`env`（环境变量）。
  final String? keySource;

  /// 掩码后的密钥末四位。
  final String? keyHint;
}

/// 应用设置 →「AI 模型服务」：配置 API Key、选择服务商并拉取可用模型，选定默认模型。
Future<bool?> showAiSettingsDialog(
  BuildContext context, {
  required HandwritingApi api,
  required AiPreferences prefs,
}) => showDialog<bool>(
  context: context,
  builder: (_) => _AiSettingsDialog(api: api, prefs: prefs),
);

class _AiSettingsDialog extends StatefulWidget {
  const _AiSettingsDialog({required this.api, required this.prefs});
  final HandwritingApi api;
  final AiPreferences prefs;

  @override
  State<_AiSettingsDialog> createState() => _AiSettingsDialogState();
}

class _AiSettingsDialogState extends State<_AiSettingsDialog> {
  final _keyController = TextEditingController();
  bool _loadingConfig = true;
  bool _loadingModels = false;
  bool _savingKey = false;
  String? _configError;
  String? _modelError;
  String? _keyMessage;
  bool _keyMessageIsError = false;
  List<AiProviderInfo> _providers = const [];
  String? _provider;
  List<String> _models = const [];
  String? _model;

  @override
  void initState() {
    super.initState();
    _provider = widget.prefs.provider;
    _model = widget.prefs.model;
    _loadConfig();
  }

  @override
  void dispose() {
    _keyController.dispose();
    super.dispose();
  }

  AiProviderInfo? _providerInfo(String? id) {
    for (final p in _providers) {
      if (p.id == id) return p;
    }
    return null;
  }

  Future<void> _loadConfig() async {
    setState(() {
      _loadingConfig = true;
      _configError = null;
    });
    try {
      final data = await widget.api.aiConfig();
      final providers = [
        for (final p in (data['providers'] as List? ?? const []))
          if (p is Map) AiProviderInfo.fromJson(p),
      ];
      final configured = [
        for (final p in providers)
          if (p.configured) p,
      ];
      var provider = _provider;
      if (provider == null || !configured.any((p) => p.id == provider)) {
        provider = configured.isEmpty ? null : configured.first.id;
      }
      if (!mounted) return;
      setState(() {
        _providers = providers;
        _provider = provider;
        _loadingConfig = false;
        if (provider != null) {
          _models = widget.prefs.modelsFor(provider);
          if (_model == null || !_models.contains(_model)) {
            _model = _defaultSelection(provider);
          }
        } else {
          _models = const [];
        }
      });
      if (provider != null) await _loadModels(provider);
    } catch (e) {
      if (mounted) {
        setState(() {
          _loadingConfig = false;
          _configError = '$e';
        });
      }
    }
  }

  String? _defaultSelection(String provider) {
    final info = _providerInfo(provider);
    final preferred = widget.prefs.provider == provider
        ? widget.prefs.model
        : null;
    if (preferred != null && _models.contains(preferred)) return preferred;
    if (info?.defaultModel != null && _models.contains(info!.defaultModel)) {
      return info.defaultModel;
    }
    return _models.isEmpty ? info?.defaultModel : _models.first;
  }

  Future<void> _loadModels(String provider) async {
    setState(() {
      _loadingModels = true;
      _modelError = null;
    });
    try {
      final models = await widget.api.aiModels(provider);
      if (models.isEmpty) {
        if (mounted) {
          setState(() => _modelError = AppLocalizations.of(context)!.aiNoModelsFetched);
        }
        return;
      }
      await widget.prefs.setModels(provider, models);
      if (!mounted) return;
      setState(() {
        if (_provider == provider) {
          _models = models;
          if (_model == null || !models.contains(_model)) {
            _model = _defaultSelection(provider);
          }
        }
      });
    } catch (e) {
      if (mounted) setState(() => _modelError = '$e');
    } finally {
      if (mounted) setState(() => _loadingModels = false);
    }
  }

  Future<void> _selectProvider(String provider) async {
    final info = _providerInfo(provider);
    setState(() {
      _provider = provider;
      _models = widget.prefs.modelsFor(provider);
      _model = _defaultSelection(provider);
      _modelError = null;
      _keyMessage = null;
    });
    _keyController.clear();
    if (info?.configured == true) await _loadModels(provider);
  }

  Future<void> _saveKey({required bool clear}) async {
    final provider = _provider;
    if (provider == null || _savingKey) return;
    final l = AppLocalizations.of(context)!;
    setState(() {
      _savingKey = true;
      _keyMessage = null;
    });
    try {
      await widget.api.aiSetKey(provider, clear ? '' : _keyController.text.trim());
      if (!mounted) return;
      _keyController.clear();
      setState(() {
        _keyMessage = clear ? l.aiApiKeyCleared : l.aiApiKeySaved;
        _keyMessageIsError = false;
      });
      await _loadConfig();
    } catch (e) {
      if (mounted) {
        setState(() {
          _keyMessage = '$e';
          _keyMessageIsError = true;
        });
      }
    } finally {
      if (mounted) setState(() => _savingKey = false);
    }
  }

  bool get _canSave => _provider != null && _model != null && _model!.isNotEmpty;

  String _keyStatusLabel(BuildContext context, AiProviderInfo info) {
    final l = AppLocalizations.of(context)!;
    final source = switch (info.keySource) {
      'file' => l.aiKeyFromFile,
      'env' => l.aiKeyFromEnv,
      _ => l.aiKeyMissing,
    };
    return info.keyHint == null ? source : '$source · ${info.keyHint}';
  }

  Widget _keySection(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final info = _providerInfo(_provider);
    if (info == null) return const SizedBox.shrink();
    final configured = info.configured;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const SizedBox(height: 16),
        Text(l.aiApiKey, style: theme.textTheme.labelLarge),
        const SizedBox(height: 4),
        Text(
          _keyStatusLabel(context, info),
          key: const ValueKey('ai-key-status'),
          style: theme.textTheme.bodySmall?.copyWith(
            color: configured
                ? theme.colorScheme.primary
                : theme.colorScheme.error,
          ),
        ),
        const SizedBox(height: 8),
        TextField(
          key: const ValueKey('ai-api-key'),
          controller: _keyController,
          obscureText: true,
          enabled: !_savingKey,
          decoration: InputDecoration(
            hintText: l.aiApiKeyPlaceholder,
            helperText: l.aiApiKeyHint,
            helperMaxLines: 3,
          ),
          onChanged: (_) => setState(() {}),
          onSubmitted: (_) => _saveKey(clear: false),
        ),
        const SizedBox(height: 8),
        Row(
          children: [
            FilledButton.tonalIcon(
              key: const ValueKey('ai-save-key'),
              onPressed: _savingKey || _keyController.text.trim().isEmpty
                  ? null
                  : () => _saveKey(clear: false),
              icon: const Icon(Icons.key, size: 18),
              label: Text(l.aiApiKeySave),
            ),
            const SizedBox(width: 8),
            if (info.keySource == 'file')
              TextButton(
                key: const ValueKey('ai-clear-key'),
                onPressed: _savingKey ? null : () => _saveKey(clear: true),
                child: Text(l.aiApiKeyClear),
              ),
          ],
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    return AlertDialog(
      title: Text(l.aiSettings),
      content: SizedBox(
        width: 480,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(l.aiSettingsHint, style: theme.textTheme.bodySmall),
              const SizedBox(height: 12),
              if (_loadingConfig)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 16),
                  child: LinearProgressIndicator(),
                )
              else if (_configError != null)
                Text(
                  _configError!,
                  style: TextStyle(color: theme.colorScheme.error),
                )
              else ..._buildBody(context, l, theme),
              if (_keyMessage != null)
                Padding(
                  padding: const EdgeInsets.only(top: 10),
                  child: Text(
                    _keyMessage!,
                    key: const ValueKey('ai-key-message'),
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: _keyMessageIsError
                          ? theme.colorScheme.error
                          : theme.colorScheme.primary,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const ValueKey('ai-settings-save'),
          onPressed: _canSave
              ? () async {
                  await widget.prefs.save(provider: _provider, model: _model);
                  if (context.mounted) Navigator.pop(context, true);
                }
              : null,
          child: Text(l.save),
        ),
      ],
    );
  }

  List<Widget> _buildBody(
    BuildContext context,
    AppLocalizations l,
    ThemeData theme,
  ) {
    final selected = _providerInfo(_provider);
    return [
      Text(l.aiProvider, style: theme.textTheme.labelLarge),
      const SizedBox(height: 6),
      Wrap(
        spacing: 8,
        runSpacing: 6,
        children: [
          for (final p in _providers)
            ChoiceChip(
              key: ValueKey('ai-provider-${p.id}'),
              label: Text(
                p.configured ? p.name : '${p.name} · ${l.aiNotConfigured}',
              ),
              selected: _provider == p.id,
              onSelected: (_) => _selectProvider(p.id),
            ),
        ],
      ),
      if (_providers.every((p) => !p.configured)) ...[
        const SizedBox(height: 10),
        Text(
          l.aiNoService,
          style: TextStyle(color: theme.colorScheme.error),
        ),
        const SizedBox(height: 8),
        for (final p in _providers)
          Padding(
            padding: const EdgeInsets.only(bottom: 4),
            child: Text(
              '${p.name}: ${p.baseUrl} · ${l.aiEnvVar} ${p.envApiKey}',
              style: theme.textTheme.bodySmall,
            ),
          ),
      ],
      if (_provider != null && selected != null) ...[
        _keySection(context),
        if (selected.configured) ...[
          const SizedBox(height: 16),
          Row(
            children: [
              Expanded(
                child: DropdownButtonFormField<String>(
                  key: ValueKey('ai-model-$_provider-${_models.length}'),
                  initialValue: _models.contains(_model) ? _model : null,
                  isExpanded: true,
                  decoration: InputDecoration(labelText: l.aiDefaultModel),
                  items: [
                    for (final m in _models)
                      DropdownMenuItem(value: m, child: Text(m)),
                  ],
                  onChanged: _models.isEmpty
                      ? null
                      : (value) => setState(() => _model = value),
                ),
              ),
              const SizedBox(width: 8),
              OutlinedButton.icon(
                key: const ValueKey('ai-fetch-models'),
                onPressed: _loadingModels || _provider == null
                    ? null
                    : () => _loadModels(_provider!),
                icon: const Icon(Icons.refresh, size: 18),
                label: Text(
                  _loadingModels ? l.aiFetchingModels : l.aiFetchModels,
                ),
              ),
            ],
          ),
          if (_models.isEmpty && !_loadingModels)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(l.aiModelsEmpty, style: theme.textTheme.bodySmall),
            ),
          if (_modelError != null)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(
                _modelError!,
                style: TextStyle(color: theme.colorScheme.error),
              ),
            ),
        ] else
          Padding(
            padding: const EdgeInsets.only(top: 10),
            child: Text(l.aiModelNoKey, style: theme.textTheme.bodySmall),
          ),
      ],
    ];
  }
}
