import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';

class SupportAuthorIcon extends StatelessWidget {
  const SupportAuthorIcon({super.key});

  @override
  Widget build(BuildContext context) => Icon(
    Icons.favorite,
    color: Theme.of(context).brightness == Brightness.dark
        ? const Color(0xffff8db7)
        : const Color(0xffe3397a),
  );
}

Future<void> showSupportAuthorDialog(BuildContext context) {
  final l = AppLocalizations.of(context)!;
  return showDialog<void>(
    context: context,
    builder: (dialogContext) => AlertDialog(
      scrollable: true,
      title: Text(l.supportAuthor),
      content: SizedBox(
        width: 288,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Image.asset(
              'assets/support/wechat-tip.jpg',
              semanticLabel: l.wechatTipCode,
            ),
            const SizedBox(height: 12),
            Text(l.wechatTipHint),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(dialogContext),
          child: Text(l.close),
        ),
      ],
    ),
  );
}
