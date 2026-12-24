"""在隔离的 PATH 中运行真实初始化入口，禁止联网或安装系统包。"""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


@unittest.skipUnless(sys.platform.startswith("linux"), "Linux setup script")
class SetupEnvironmentTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="panache setup ")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.bin = self.root / "bin"
        self.sdk = self.root / "shared sdk"
        self.state = self.root / ".agents/.local"
        self.bashrc = self.root / ".bashrc"
        self.bashrc.write_text("case $- in\n  *) return ;;\nesac\n")
        for directory in [self.bin, self.root / "app/updater", self.root / "app/web",
                          self.root / ".agents", self.root / "scripts",
                          self.sdk / "bin/cache/flutter_web_sdk/kernel"]:
            directory.mkdir(parents=True)
        for file in [".agents/setup-environment.sh", "scripts/build-text-worker.py"]:
            shutil.copy(ROOT / file, self.root / file)
        for name in "bash dirname mkdir mktemp rm mv sha256sum".split():
            (self.bin / name).symlink_to(shutil.which(name))
        (self.bin / "python3").symlink_to(sys.executable)
        for name in "git tar curl xz unzip cc c++ make".split():
            self.tool(self.bin / name, "exit 99")
        self.tool(self.bin / "uname", 'if [[ $1 == -s ]]; then echo Linux; else echo "Linux x86_64"; fi')
        self.tool(self.bin / "rustc", "echo 'rustc 1.94.1 (local)'")
        self.tool(self.bin / "cargo", """
case "$*" in
  --version) echo 'cargo 1.94.1 (local)' ;;
  'fmt --version'|'clippy --version'|'fetch --locked') ;;
  *) exit 91 ;;
esac""")
        self.tool(self.sdk / "bin/flutter", """
case "$*" in
  '--version --machine') echo '{"frameworkVersion":"3.47.5","dartSdkVersion":"3.13.4"}' ;;
  'precache --web'|'precache --web --linux') ;;
  'pub get --enforce-lockfile') exit "${PUB_STATUS:-0}" ;;
  *) exit 92 ;;
esac""")
        self.tool(self.sdk / "bin/dart", '[[ "$*" == "pub get --enforce-lockfile" ]]')
        self.tool(self.sdk / "bin/cache/dart-sdk/bin/dart",
                  '[[ "$1" == compile && "$2" == js ]]\necho compiled > web/prepare-text-worker.js')
        self.env = dict(HOME=str(self.root), PATH=str(self.bin), FLUTTER_HOME=str(self.sdk),
                        PANACHE_WEBSITE="0", PANACHE_MCP="0")
        self.entry = json.loads((ROOT / ".agents/environment.json").read_text())["install"].split()

    def tool(self, file, body):
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text("#!/bin/bash\nset -eu\n" + body + "\n")
        file.chmod(0o755)

    def run_setup(self, **options):
        return subprocess.run(self.entry, cwd=self.root, env={**self.env, **options},
                              capture_output=True, text=True, timeout=20)

    def test_preinstalled_tools_without_sudo_and_fresh_shell(self):
        for _ in range(2):
            result = self.run_setup()
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.bashrc.read_text(), "case $- in\n  *) return ;;\nesac\n")
        self.assertTrue((self.root / "app/web/prepare-text-worker.js").stat().st_size)
        subprocess.run(["bash", "-ec", 'source .agents/.local/activate; '
                        '[[ $(command -v flutter) == "$FLUTTER_HOME/bin/flutter" ]]; '
                        '[[ $RUSTUP_TOOLCHAIN == 1.94.1 ]]'],
                       cwd=self.root, env={"PATH": str(self.bin)}, check=True)

    def test_new_rust_toolchain_and_cached_install_share_the_same_path(self):
        proxies = self.state / "cargo/bin"
        self.tool(proxies / "rustup", """
[[ "$*" == "toolchain install 1.94.1 --profile minimal --component rustfmt,clippy --no-self-update" ]]
mv "$HOME/rustc" "$CARGO_HOME/bin/"
mv "$HOME/cargo" "$CARGO_HOME/bin/"
""")
        for name in ["rustc", "cargo"]:
            (self.bin / name).rename(self.root / name)
        activate = self.state / "activate"
        result = self.run_setup()
        self.assertEqual(result.returncode, 0, result.stderr)
        first = activate.read_text()
        subprocess.run(["bash", "-ec", 'source .agents/.local/activate; '
                        '[[ $(command -v rustup) == "$CARGO_HOME/bin/rustup" ]]; '
                        'cargo clippy --version'],
                       cwd=self.root, env={"PATH": str(self.bin)}, check=True)
        result = self.run_setup()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(activate.read_text(), first)

    def test_unavailable_package_manager_only_blocks_required_dependencies(self):
        log = self.root / "attempt"
        self.tool(self.bin / "apt-get", 'echo apt >> "$HOME/attempt"; exit 1')
        self.tool(self.bin / "sudo", '[[ $1 == -n ]] && echo sudo >> "$HOME/attempt"; exit 1')
        result = self.run_setup()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(log.is_file())
        log.unlink()
        result = self.run_setup(PANACHE_APT="0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(log.exists())

    def test_private_cache_and_explicit_sdk_override_stale_environment(self):
        state = self.root / "private cache"
        result = self.run_setup(PANACHE_ENV_DIR=str(state), FLUTTER="/missing/flutter",
                                PANACHE_DESKTOP="0")
        self.assertEqual(result.returncode, 0, result.stderr)
        subprocess.run(["bash", "-ec", 'source "$1/activate"; [[ "$FLUTTER" == "$(command -v flutter)" ]]',
                        "bash", str(state)], cwd=self.root, env=self.env, check=True)
        self.assertFalse(self.state.exists())

    def test_desktop_must_be_available_if_requested(self):
        result = self.run_setup(PANACHE_DESKTOP="1")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Linux 桌面", result.stderr)
        self.assertFalse((self.state / "activate").exists())
        for name in "clang cmake ninja pkg-config pdfinfo pdftoppm".split():
            self.tool(self.bin / name, "exit 0")
        result = self.run_setup(PANACHE_DESKTOP="1")
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_failed_pub_preserves_existing_activation(self):
        self.state.mkdir()
        activate = self.state / "activate"
        activate.write_text("previous\n")
        result = self.run_setup(PUB_STATUS="7")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(activate.read_text(), "previous\n")

    def test_wrong_sdk_and_bad_archive_are_rejected(self):
        self.tool(self.sdk / "bin/flutter", """echo '{"frameworkVersion":"3.50.0"}'""")
        archive = self.root / "bad.tar.xz"
        archive.write_bytes(b"corrupt")
        result = self.run_setup(PANACHE_FLUTTER_ARCHIVE=str(archive))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("SHA-256", result.stderr)
        self.assertFalse((self.state / "activate").exists())
