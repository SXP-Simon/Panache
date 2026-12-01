import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import 'atelier_ornament.dart';

class EngineStartupScreen extends StatelessWidget {
  const EngineStartupScreen({super.key, required this.message, this.onRetry});

  final String message;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 360),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  CustomPaint(
                    size: const Size.square(90),
                    painter: AtelierIris(palette: theme.colorScheme),
                  ),
                  Text(l.appTitle, style: theme.textTheme.headlineLarge),
                  const SizedBox(height: 20),
                  Semantics(
                    liveRegion: true,
                    child: Text(message, textAlign: TextAlign.center),
                  ),
                  const SizedBox(height: 16),
                  if (onRetry != null)
                    FilledButton.icon(
                      onPressed: onRetry,
                      icon: const Icon(Icons.refresh),
                      label: Text(l.backendRetry),
                    )
                  else if (!MediaQuery.disableAnimationsOf(context))
                    const SizedBox(
                      width: 160,
                      child: LinearProgressIndicator(),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
