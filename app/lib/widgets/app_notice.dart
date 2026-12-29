import 'dart:async';

import 'package:flutter/material.dart';

enum NoticeKind { info, success, error }

typedef NoticeAction = ({IconData icon, String label, VoidCallback onPressed});

// Each route registers one cleanup, even if it sends many messages.
class _NoticeScope {
  _NoticeScope(ModalRoute<dynamic>? route) {
    route?.popped.then((_) => remove?.call());
  }

  final anchor = LayerLink();
  VoidCallback? remove;
}

/// Transient feedback shared by pages, dialogs and modal sheets.
class AppNotice extends StatefulWidget {
  const AppNotice._({
    required this.message,
    required this.detail,
    required this.kind,
    required this.action,
    required this.selectable,
    required this.anchor,
    required this.remove,
  });

  final String message;
  final String? detail;
  final NoticeKind kind;
  final NoticeAction? action;
  final bool selectable;
  final LayerLink anchor;
  final VoidCallback remove;

  // Scope the current message to its own window. The root overlay keeps both
  // buttons accessible even when the caller is inside a dialog or sheet.
  static final _current = Expando<VoidCallback>();
  static final _scopes = Expando<_NoticeScope>();

  static _NoticeScope _scopeOf(BuildContext context) {
    final route = ModalRoute.of(context);
    return _scopes[route ?? Overlay.of(context)] ??= _NoticeScope(route);
  }

  /// Anchor notices above this route's bottom controls, including wrapped
  /// labels. Without a target the notice sits inside the bottom safe area.
  static LayerLink anchorOf(BuildContext context) => _scopeOf(context).anchor;

  static void show(
    BuildContext context,
    String message, {
    String? detail,
    NoticeKind kind = NoticeKind.info,
    NoticeAction? action,
    bool selectable = false,
  }) {
    final overlay = Overlay.of(context, rootOverlay: true);
    final scope = _scopeOf(context);
    _current[overlay]?.call();

    late final OverlayEntry entry;
    void remove() {
      if (scope.remove != remove) return;
      scope.remove = null;
      _current[overlay] = null;
      entry.remove();
      entry.dispose();
    }

    entry = OverlayEntry(
      builder: (_) => AppNotice._(
        message: message,
        detail: detail,
        kind: kind,
        action: action,
        selectable: selectable,
        anchor: scope.anchor,
        remove: remove,
      ),
    );
    _current[overlay] = remove;
    scope.remove = remove;
    overlay.insert(entry);
  }

  @override
  State<AppNotice> createState() => _AppNoticeState();
}

class _AppNoticeState extends State<AppNotice>
    with SingleTickerProviderStateMixin {
  static const _fontSize = 15.0;
  static const _actionPadding = EdgeInsets.symmetric(horizontal: 12);
  static const _actionIconSize = 18.0;
  static const _spacing = 6.0;

  late final _animation = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 180),
    reverseDuration: const Duration(milliseconds: 120),
  );
  Timer? _timer;
  final _interactions = <WidgetState>{};
  bool _closing = false;
  bool _accessibleNavigation = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_closing) return;
    if (MediaQuery.disableAnimationsOf(context)) {
      _animation.value = 1;
    } else if (_animation.isDismissed) {
      _animation.forward();
    }
    _accessibleNavigation = MediaQuery.accessibleNavigationOf(context);
    _updateTimeout();
  }

  // Give people time to read, select a path or reach an action by keyboard.
  void _interact(WidgetState state, bool active) {
    if (active) {
      _interactions.add(state);
    } else {
      _interactions.remove(state);
    }
    _updateTimeout();
  }

  void _updateTimeout() {
    if (_closing || _accessibleNavigation || _interactions.isNotEmpty) {
      _timer?.cancel();
      _timer = null;
    } else {
      final extended = widget.action != null || widget.kind == NoticeKind.error;
      _timer ??= Timer(Duration(seconds: extended ? 6 : 4), _dismiss);
    }
  }

  void _dismiss() {
    if (_closing) return;
    _closing = true;
    _timer?.cancel();
    if (MediaQuery.disableAnimationsOf(context)) {
      widget.remove();
    } else {
      _animation.reverse().then((_) => widget.remove());
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    _animation.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final room = MediaQuery.heightOf(context) - keyboard;
    // Leave space for the keyboard dismiss button when the viewport allows.
    final gap = keyboard > 0 && room >= 200 ? 64.0 : 16.0;
    final notice = TapRegion(
      behavior: HitTestBehavior.opaque,
      onTapOutside: (_) => _dismiss(),
      child: Semantics(
        container: true,
        liveRegion: true,
        onDismiss: _dismiss,
        child: Dismissible(
          key: const ValueKey('app-notice'),
          direction: DismissDirection.down,
          resizeDuration: null,
          onDismissed: (_) => widget.remove(),
          child: _interactiveCard(context),
        ),
      ),
    );
    return SafeArea(
      child: Padding(
        padding: EdgeInsets.fromLTRB(12, 8, 12, keyboard + gap),
        child: Align(
          alignment: Alignment.bottomCenter,
          child: CompositedTransformFollower(
            link: widget.anchor,
            targetAnchor: Alignment.topCenter,
            followerAnchor: Alignment.bottomCenter,
            offset: const Offset(0, -10),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 480, maxHeight: 280),
              child: FadeTransition(opacity: _animation, child: notice),
            ),
          ),
        ),
      ),
    );
  }

  Widget _interactiveCard(BuildContext context) => MouseRegion(
    onEnter: (_) => _interact(WidgetState.hovered, true),
    onExit: (_) => _interact(WidgetState.hovered, false),
    child: Focus(
      canRequestFocus: false,
      onFocusChange: (focused) => _interact(WidgetState.focused, focused),
      child: Listener(
        onPointerDown: (_) => _interact(WidgetState.pressed, true),
        onPointerUp: (_) => _interact(WidgetState.pressed, false),
        onPointerCancel: (_) => _interact(WidgetState.pressed, false),
        child: _card(context),
      ),
    ),
  );

  Widget _card(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    final (icon, accent, ink) = switch (widget.kind) {
      NoticeKind.success => (
        Icons.check_rounded,
        colors.secondary,
        colors.onSecondary,
      ),
      NoticeKind.error => (
        Icons.priority_high_rounded,
        colors.error,
        colors.onError,
      ),
      NoticeKind.info => (
        Icons.info_outline_rounded,
        colors.primary,
        colors.onPrimary,
      ),
    };
    return Material(
      color: theme.brightness == Brightness.dark
          ? colors.surfaceDim
          : colors.surfaceContainer,
      elevation: 6,
      shadowColor: colors.shadow.withValues(alpha: .42),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(22),
        side: BorderSide(color: Color.lerp(colors.outlineVariant, accent, .3)!),
      ),
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(14, 8, 4, 8),
        child: Row(
          children: [
            CircleAvatar(
              radius: 14,
              backgroundColor: accent,
              foregroundColor: ink,
              child: Icon(icon, size: 20),
            ),
            const SizedBox(width: 12),
            Expanded(child: LayoutBuilder(builder: _content)),
            IconButton(
              key: const ValueKey('notice-close'),
              tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
              color: colors.onSurfaceVariant,
              icon: const Icon(Icons.close_rounded, size: 20),
              onPressed: _dismiss,
            ),
          ],
        ),
      ),
    );
  }

  Widget _content(BuildContext context, BoxConstraints bounds) {
    final theme = Theme.of(context);
    final message = _message(theme);
    final action = widget.action;
    if (action == null) return message;

    final scaler = MediaQuery.textScalerOf(context);
    final labelWidth = TextPainter.computeWidth(
      text: TextSpan(text: action.label, style: theme.textTheme.labelLarge),
      textDirection: Directionality.of(context),
      textScaler: scaler,
    );
    // Allow eight characters for the message, and the standard icon/label
    // gap for TextButton. Stay inline above a landscape keyboard.
    final buttonWidth =
        labelWidth + _actionPadding.horizontal + _actionIconSize + 8;
    final inlineWidth = 8 * scaler.scale(_fontSize) + buttonWidth + _spacing;
    final stack = bounds.maxWidth < inlineWidth && bounds.maxHeight >= 96;
    return Flex(
      direction: stack ? Axis.vertical : Axis.horizontal,
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: stack
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      spacing: _spacing,
      children: [
        Flexible(fit: stack ? FlexFit.loose : FlexFit.tight, child: message),
        ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: stack ? bounds.maxWidth : bounds.maxWidth * .55,
            maxHeight: stack ? bounds.maxHeight - 36 : bounds.maxHeight,
          ),
          child: _actionButton(action, theme.colorScheme),
        ),
      ],
    );
  }

  Widget _message(ThemeData theme) {
    final style = theme.textTheme.bodyMedium?.copyWith(
      fontSize: _fontSize,
      color: theme.colorScheme.onSurface,
      fontWeight: widget.detail == null ? FontWeight.w500 : FontWeight.w700,
    );
    return SingleChildScrollView(
      primary: false,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        spacing: 2,
        children: [
          if (widget.selectable)
            SelectableText(widget.message, style: style)
          else
            Text(widget.message, style: style),
          if (widget.detail case final detail?)
            Text(
              detail,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
        ],
      ),
    );
  }

  Widget _actionButton(NoticeAction action, ColorScheme colors) =>
      TextButton.icon(
        key: const ValueKey('notice-action'),
        style: TextButton.styleFrom(
          foregroundColor: colors.onSecondaryContainer,
          backgroundColor: colors.secondaryContainer,
          padding: _actionPadding,
          minimumSize: const Size(48, 36),
        ),
        onPressed: () {
          if (_closing) return;
          _closing = true;
          widget.remove();
          action.onPressed();
        },
        icon: Icon(action.icon, size: _actionIconSize),
        label: Text(action.label),
      );
}
