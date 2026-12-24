import 'dart:async';

import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../services/ai_preferences.dart';
import '../../services/api.dart';
import 'ai_settings_dialog.dart' show AiProviderInfo;

/// 编辑器「AI 辅助录入」：输入写作要求，选模型，生成符合 Panache 书写约定的正文并返回。
Future<String?> showAiWriteDialog(
  BuildContext context, {
  required HandwritingApi api,
  required AiPreferences prefs,
  String? editorText,
}) => showDialog<String>(
  context: context,
  builder: (_) => _AiWriteDialog(api: api, prefs: prefs, editorText: editorText),
);

class _AiWriteDialog extends StatefulWidget {
  const _AiWriteDialog({
    required this.api,
    required this.prefs,
    this.editorText,
  });
  final HandwritingApi api;
  final AiPreferences prefs;
  final String? editorText;

  @override
  State<_AiWriteDialog> createState() => _AiWriteDialogState();
}

class _AiWriteDialogState extends State<_AiWriteDialog> {
  final _controller = TextEditingController();
  bool _loadingConfig = true;
  bool _loadingModels = false;
  bool _generating = false;
  String? _error;
  String? _configError;
  List<AiProviderInfo> _providers = const [];
  String? _provider;
  List<String> _models = const [];
  String? _model;
  bool _useContext = false;

  @override
  void initState() {
    super.initState();
    _loadConfig();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  String? _defaultModelFor(String provider) {
    AiProviderInfo? info;
    for (final p in _providers) {
      if (p.id == provider) {
        info = p;
        break;
      }
    }
    final preferred = widget.prefs.provider == provider
        ? widget.prefs.model
        : null;
    if (preferred != null && _models.contains(preferred)) return preferred;
    if (info?.defaultModel != null && _models.contains(info!.defaultModel)) {
      return info.defaultModel;
    }
    if (_models.isNotEmpty) return _models.first;
    return info?.defaultModel;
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
          if (p is Map && p['configured'] == true) AiProviderInfo.fromJson(p),
      ];
      String? provider = widget.prefs.provider;
      if (provider == null || !providers.any((p) => p.id == provider)) {
        provider = providers.isEmpty ? null : providers.first.id;
      }
      if (!mounted) return;
      setState(() {
        _providers = providers;
        _provider = provider;
        _loadingConfig = false;
        _models = widget.prefs.modelsFor(provider);
        _model = provider == null ? null : _defaultModelFor(provider);
      });
      if (provider != null && _models.isEmpty) await _loadModels(provider);
    } catch (e) {
      if (mounted) {
        setState(() {
          _loadingConfig = false;
          _configError = '$e';
        });
      }
    }
  }

  Future<void> _loadModels(String provider) async {
    setState(() {
      _loadingModels = true;
      _error = null;
    });
    try {
      final models = await widget.api.aiModels(provider);
      if (models.isNotEmpty) await widget.prefs.setModels(provider, models);
      if (!mounted) return;
      setState(() {
        if (_provider == provider) {
          if (models.isNotEmpty) _models = models;
          if (_model == null || !_models.contains(_model)) {
            _model = _defaultModelFor(provider);
          }
        }
      });
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _loadingModels = false);
    }
  }

  Future<void> _selectProvider(String? provider) async {
    if (provider == null) return;
    setState(() {
      _provider = provider;
      _models = widget.prefs.modelsFor(provider);
      _model = _defaultModelFor(provider);
      _error = null;
    });
    await _loadModels(provider);
  }

  Future<void> _generate() async {
    final l = AppLocalizations.of(context)!;
    final instruction = _controller.text.trim();
    if (instruction.isEmpty) {
      setState(() => _error = l.aiEmptyInstruction);
      return;
    }
    setState(() {
      _generating = true;
      _error = null;
    });
    try {
      final chinese = Localizations.localeOf(context).languageCode != 'en';
      final text = await widget.api.aiChat(
        provider: _provider,
        model: _model,
        instruction: instruction,
        context: _useContext ? widget.editorText : null,
        chinese: chinese,
      );
      if (!mounted) return;
      if (text.trim().isEmpty) {
        setState(() => _error = l.aiNoModelsFetched);
        return;
      }
      Navigator.pop(context, text);
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _generating = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final hasContext = (widget.editorText ?? '').trim().isNotEmpty;
    final canGenerate =
        !_generating &&
        !_loadingConfig &&
        _provider != null &&
        (_model == null || _model!.isNotEmpty);
    return AlertDialog(
      title: Row(
        children: [
          const Icon(Icons.auto_awesome_outlined, size: 20),
          const SizedBox(width: 8),
          Expanded(child: Text(l.aiAssistTitle)),
        ],
      ),
      content: SizedBox(
        width: 520,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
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
              else if (_providers.isEmpty)
                Text(
                  l.aiNoService,
                  style: TextStyle(color: theme.colorScheme.error),
                )
              else ...[
                TextField(
                  key: const ValueKey('ai-instruction'),
                  controller: _controller,
                  autofocus: true,
                  minLines: 4,
                  maxLines: 10,
                  decoration: InputDecoration(
                    labelText: l.aiInstruction,
                    hintText: l.aiInstructionHint,
                    alignLabelWithHint: true,
                  ),
                ),
                const SizedBox(height: 12),
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (_providers.length > 1) ...[
                      Expanded(
                        child: DropdownButtonFormField<String>(
                          key: const ValueKey('ai-write-provider'),
                          initialValue: _provider,
                          isExpanded: true,
                          decoration: InputDecoration(labelText: l.aiProvider),
                          items: [
                            for (final p in _providers)
                              DropdownMenuItem(value: p.id, child: Text(p.name)),
                          ],
                          onChanged: _generating ? null : _selectProvider,
                        ),
                      ),
                      const SizedBox(width: 8),
                    ],
                    Expanded(
                      flex: 2,
                      child: DropdownButtonFormField<String>(
                        key: ValueKey(
                          'ai-write-model-$_provider-${_models.length}',
                        ),
                        initialValue: _models.contains(_model) ? _model : null,
                        isExpanded: true,
                        decoration: InputDecoration(labelText: l.aiModel),
                        items: [
                          for (final m in _models)
                            DropdownMenuItem(value: m, child: Text(m)),
                          if (_models.isEmpty && _model != null)
                            DropdownMenuItem(value: _model!, child: Text(_model!)),
                        ],
                        onChanged: _generating || _models.isEmpty
                            ? null
                            : (value) => setState(() => _model = value),
                      ),
                    ),
                    IconButton(
                      key: const ValueKey('ai-write-refresh-models'),
                      tooltip: l.aiFetchModels,
                      onPressed: _generating || _loadingModels || _provider == null
                          ? null
                          : () => _loadModels(_provider!),
                      icon: _loadingModels
                          ? const SizedBox(
                              width: 18,
                              height: 18,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.refresh),
                    ),
                  ],
                ),
                if (_models.isEmpty && !_loadingModels && _provider != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Text(l.aiModelsEmpty, style: theme.textTheme.bodySmall),
                  ),
                if (hasContext)
                  Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: InkWell(
                      onTap: _generating
                          ? null
                          : () => setState(() => _useContext = !_useContext),
                      child: Row(
                        children: [
                          Checkbox(
                            value: _useContext,
                            onChanged: _generating
                                ? null
                                : (value) =>
                                    setState(() => _useContext = value ?? false),
                          ),
                          Expanded(child: Text(l.aiUseContext)),
                        ],
                      ),
                    ),
                  ),
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Text(
                      _error!,
                      style: TextStyle(color: theme.colorScheme.error),
                    ),
                  ),
              ],
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _generating ? null : () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const ValueKey('ai-generate'),
          onPressed: canGenerate ? _generate : null,
          child: _generating
              ? Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                    const SizedBox(width: 8),
                    Text(l.aiGenerating),
                  ],
                )
              : Text(l.aiGenerate),
        ),
      ],
    );
  }
}
