# Packages and source versions

Every stable release includes `Flutter-source.json`, linking its version, source commit and successful checks. The accompanying package JSON records SHA-256 for download verification.

The desktop packages, release-signed Android APKs and unsigned iOS IPA in a release come from the same commit. Check **Assets** for the files included in that version. On Android, the optional `gzip` field in `.apk.json` records the filename, size and SHA-256 of the `.apk.gz` used for in-app updates.

For a specific version, open the [release history](https://github.com/SXP-Simon/Panache/releases) and follow the [download guide](site:desktop) to choose a file. See the [release process](https://github.com/SXP-Simon/Panache/blob/main/docs/release.md) for details.
