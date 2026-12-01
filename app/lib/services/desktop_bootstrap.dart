import 'dart:async';
import 'dart:ui' show AppExitResponse;

import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';

import '../l10n/app_localizations.dart';
import '../models/settings.dart';
import '../theme/handwriting_theme.dart';
import '../widgets/engine_startup_screen.dart';
import 'desktop_backend.dart';
import 'desktop_exit.dart';

import 'package:panache_updater/client.dart' as updater;

import 'workspace.dart';
import 'mobile_api.dart';

export 'desktop_backend.dart' show usesDesktopBackend, usesMobileBackend;

class DesktopBootstrap extends StatefulWidget {
  const DesktopBootstrap({
    super.key,
    required this.builder,
    this.recoverInterruptedUpdate = updater.recoverInterruptedUpdate,
  });
  final Future<updater.PreparedDesktopUpdate?> Function(String)
  recoverInterruptedUpdate;
  final Widget Function(Workspace) builder;

  @override
  State<DesktopBootstrap> createState() => _DesktopBootstrapState();
}

enum _StartupPhase { idle, startingEngine, openingWorkspace, ready, failed }

class _DesktopBootstrapState extends State<DesktopBootstrap> {
  DesktopBackend? backend;
  Workspace? workspace;
  AppLifecycleListener? lifecycle;
  _StartupPhase phase = _StartupPhase.idle;
  bool closing = false;

  @override
  void initState() {
    super.initState();
    lifecycle = AppLifecycleListener(
      onExitRequested: () async {
        if (desktopUpdateExitRequested) return AppExitResponse.exit;
        closing = true;
        await backend?.stop();
        if (workspace?.api case final MobileHandwritingApi api) {
          await api.cancelAll();
        }
        return AppExitResponse.exit;
      },
      onStateChange: (state) {
        if (state == AppLifecycleState.paused) {
          if (workspace?.api case final MobileHandwritingApi api) {
            unawaited(api.cancelAll());
          }
        }
      },
    );
    unawaited(start());
  }

  Future<void> start() async {
    if (phase != _StartupPhase.idle && phase != _StartupPhase.failed) return;
    final recoverInterruptedUpdate = widget.recoverInterruptedUpdate;
    setState(() => phase = _StartupPhase.startingEngine);
    workspace?.dispose();
    workspace = null;
    final current = DesktopBackend();
    Workspace? candidate;
    updater.DesktopUpdateStartup? updateStartup;
    try {
      await backend?.stop();
      if (!mounted || closing) return;
      backend = current;
      final support = (await getApplicationSupportDirectory()).path;
      if (!usesMobileBackend) {
        updateStartup = updater.DesktopUpdateStartup.read(support);
        if (updateStartup == null) {
          final recovery = await recoverInterruptedUpdate(support);
          if (recovery != null) {
            await _recoverAndExit(recovery);
            return;
          }
        }
        updateStartup?.recordStarted();
      }
      final api = usesMobileBackend
          ? await MobileHandwritingApi.bundled()
          : await current.start(
              dataDirectory: support,
              onSpawn: (pid) => updateStartup?.recordStarted(sidecarPid: pid),
            );
      if (!mounted || closing) {
        api.close();
        await current.stop();
        return;
      }
      final readyWorkspace = Workspace(
        api: api,
        managedBackend: true,
        settingsFactory: usesMobileBackend ? Settings.notebook : Settings.new,
      );
      candidate = readyWorkspace;
      setState(() => phase = _StartupPhase.openingWorkspace);
      await readyWorkspace.initialize();
      if (!readyWorkspace.connected) {
        throw StateError(
          'Workspace connection failed: ${readyWorkspace.error}',
        );
      }
      if (!mounted || closing) {
        candidate = null;
        readyWorkspace.dispose();
        await current.stop();
        return;
      }
      setState(() {
        workspace = readyWorkspace;
        phase = _StartupPhase.ready;
      });
      if (!usesMobileBackend) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && !closing && readyWorkspace.connected) {
            try {
              updateStartup?.acknowledge(readyWorkspace.version);
            } catch (error) {
              debugPrint('Update health confirmation failed: $error');
            }
          }
        });
        unawaited(
          current.exited!.then((_) {
            if (mounted &&
                !closing &&
                phase == _StartupPhase.ready &&
                identical(backend, current)) {
              _showStartupFailure();
            }
          }),
        );
      }
    } catch (error) {
      candidate?.dispose();
      try {
        await current.stop();
      } catch (stopError) {
        debugPrint('Bundled backend cleanup failed: $stopError');
      }
      debugPrint('Bundled backend startup failed: $error');
      _showStartupFailure();
    }
  }

  Future<void> _recoverAndExit(updater.PreparedDesktopUpdate recovery) async {
    var exitAccepted = false;
    try {
      recovery.arm();
      exitAccepted = await requestDesktopUpdateExit();
    } finally {
      // An accepted exit leaves the armed helper waiting for process EOF.
      if (!exitAccepted) await recovery.abort();
    }
    if (!exitAccepted) _showStartupFailure();
  }

  void _showStartupFailure() {
    if (!mounted || closing) return;
    setState(() => phase = _StartupPhase.failed);
  }

  @override
  void dispose() {
    closing = true;
    lifecycle?.dispose();
    workspace?.dispose();
    unawaited(backend?.stop() ?? Future<void>.value());
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (phase == _StartupPhase.ready) return widget.builder(workspace!);
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      onGenerateTitle: (context) => AppLocalizations.of(context)!.appTitle,
      locale: const Locale('zh'),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      theme: handwritingTheme(Brightness.light),
      darkTheme: handwritingTheme(Brightness.dark),
      themeMode: ThemeMode.system,
      builder: handwritingBackdrop,
      home: Builder(
        builder: (context) {
          final l = AppLocalizations.of(context)!;
          return EngineStartupScreen(
            message: switch (phase) {
              _StartupPhase.failed => l.backendFailed,
              _StartupPhase.openingWorkspace => l.openingWorkspace,
              _ => l.backendStarting,
            },
            onRetry: phase == _StartupPhase.failed ? start : null,
          );
        },
      ),
    );
  }
}
