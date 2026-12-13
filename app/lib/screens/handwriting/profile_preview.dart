import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/handwriting_profile.dart';
import '../../services/engine_gateway.dart';
import '../../services/api.dart';
import '../../services/profile_preview.dart';
import '../../services/workspace.dart';

class ProfilePreview extends StatefulWidget {
  const ProfilePreview({
    super.key,
    required this.workspace,
    required this.profile,
  });
  final Workspace workspace;
  final HandwritingProfile profile;

  @override
  State<ProfilePreview> createState() => _ProfilePreviewState();
}

class _ProfilePreviewState extends State<ProfilePreview> {
  late final HandwritingApi api;
  @override
  void initState() {
    super.initState();
    api = widget.workspace.api;
  }

  int revision = 0;
  Timer? debounce;
  bool running = false, failed = false;
  String? text;
  Uint8List? image;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (text == null) {
      text = AppLocalizations.of(context)!.measureDefault;
      schedule();
    }
  }

  @override
  void didUpdateWidget(ProfilePreview old) {
    super.didUpdateWidget(old);
    if (widget.profile != old.profile) schedule();
  }

  void schedule() {
    revision++;
    debounce?.cancel();
    image = null;
    failed = false;
    if (text!.trim().isNotEmpty) {
      debounce = Timer(const Duration(milliseconds: 350), render);
    }
  }

  Future<void> render() async {
    if (running) return;
    running = true;
    final id = revision;
    bool current() => mounted && id == revision;
    final w = widget.workspace;
    try {
      if (w.api != api || !w.connected || !w.generation.available) {
        throw StateError('busy');
      }
      final result = await renderProfilePreview(
        ApiEngineGateway(w.api),
        widget.profile,
        w.settings,
        text!,
        current,
      );
      if (current()) setState(() => image = result);
    } catch (_) {
      if (current()) setState(() => failed = true);
    } finally {
      running = false;
      if (mounted &&
          id != revision &&
          text!.trim().isNotEmpty &&
          debounce?.isActive != true) {
        render();
      }
    }
  }

  @override
  void dispose() {
    debounce?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextFormField(
          initialValue: text,
          maxLength: 40,
          decoration: InputDecoration(
            labelText: l.fontSampleText,
            counterText: '',
            prefixIcon: const Icon(Icons.edit_outlined),
          ),
          onChanged: (s) => setState(() {
            text = s;
            schedule();
          }),
        ),
        const SizedBox(height: 10),
        if (failed)
          TextButton.icon(
            icon: const Icon(Icons.refresh),
            label: Text('${l.measureFailedPreview} ${l.measureRetry}'),
            onPressed: () => setState(schedule),
          )
        else if (text!.trim().isNotEmpty)
          ClipRRect(
            borderRadius: BorderRadius.circular(12),
            child: image == null
                ? const SizedBox(
                    height: 80,
                    child: Center(
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                  )
                : Image.memory(
                    image!,
                    fit: BoxFit.fitWidth,
                    errorBuilder: (_, _, _) => Text(l.measureFailedPreview),
                  ),
          ),
      ],
    );
  }
}

Future<bool> allowProfileUpload(
  BuildContext context,
  Workspace workspace, {
  required bool image,
  bool guided = false,
}) async {
  if (workspace.managedBackend) return true;
  final l = AppLocalizations.of(context)!;
  final api = workspace.api;
  final uri = Uri.tryParse(api.base);
  final server = uri != null && uri.hasAuthority
      ? '${uri.host}:${uri.port}'
      : '';
  final accepted = await showDialog<bool>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(l.measureRemote),
      content: Text(
        '$server\n\n${guided
            ? l.guidedWarning
            : image
            ? l.measureWarning
            : l.profileRemote}',
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(ctx), child: Text(l.cancel)),
        FilledButton.icon(
          onPressed: () => Navigator.pop(ctx, true),
          icon: const Icon(Icons.cloud_upload_outlined),
          label: Text(l.measureSend),
        ),
      ],
    ),
  );
  return accepted == true && api == workspace.api;
}
