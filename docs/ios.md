# Install Panache on iPhone or iPad

[Download the latest release](https://github.com/SXP-Simon/Panache/releases/latest) · [简体中文](ios.zh-CN.md)

Panache runs on devices with **iOS or iPadOS 15 or later**. The IPA on GitHub is unsigned. Sign it with your Apple Account before installing. If you installed Panache through another channel, use that channel for updates.

To verify the download, compare the IPA's SHA-256 with the `sha256` field in its matching `.ipa.json` before signing. Signing changes the file.

## First installation

1. In the [latest release](https://github.com/SXP-Simon/Panache/releases/latest), use the **iPhone / iPad** row in the download table or expand **Assets**. Save the file ending in `-ios-unsigned.ipa` to Files on your device. The `.ipa.json` file contains verification details.
2. Follow the AltStore Classic guide for [macOS](https://faq.altstore.io/altstore-classic/how-to-install-altstore-macos) or [Windows](https://faq.altstore.io/altstore-classic/how-to-install-altstore-windows) to install AltServer. Connect your device, trust the computer and use AltServer to install AltStore Classic on the device.
3. If prompted, trust your own developer account under **Settings → General → VPN & Device Management**. On iOS or iPadOS 16 or later, enable **Settings → Privacy & Security → Developer Mode**, restart and confirm.
4. Keep AltServer running and connect your device by USB or over the same local network. In AltStore Classic, tap **My Apps → +**, select the IPA and use your Apple Account to sign and install it.

## Renewing and updating

- With a free Apple Account, [the provisioning profile expires after seven days](https://developer.apple.com/help/account/basics/about-your-developer-account). Before it expires, connect to AltServer and tap [Refresh All](https://faq.altstore.io/altstore-classic/your-altstore) in **My Apps**. This renews the installed version.
- To update, back up your text and export important presets. Install the new IPA over the existing app with the same signing tool, Apple Account and signed bundle ID. Removing the app first can erase local drafts.
- The original bundle ID is `io.github.sxpsimon.handwriting`. Your signing tool may assign a different ID for your account. Keep that ID for future updates.

For test builds, look for **Pre-release** in the [release history](https://github.com/SXP-Simon/Panache/releases). You can also [build the IPA from source](../app/README.md#移动端独立客户端).
