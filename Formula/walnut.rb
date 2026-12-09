class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.6"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.6/walnut-macos-arm64.tar.gz"
      sha256 "45db8b98b5323abb368e2fef4b27af45ee79f46da11ee1d78fba6f8c45a0aed2"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.6/walnut-macos-x86_64.tar.gz"
      sha256 "538e8fb8a946c98a259253b3b948a3383dc1ba357439d09f30c0fe5152104916"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.6/walnut-linux-x86_64.tar.gz"
      sha256 "0f05c9bd65794289c651ab71d409a8aec0aa47d574439c05f4ab1081ce1c798a"
    end
  end

  def install
    bin.install "walnut"
    pkgshare.install "setup.sh"
    generate_completions_from_executable(bin/"walnut", "completions")
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/walnut --version")
    assert_match "Walnut", shell_output("#{bin}/walnut --help")
    assert_path_exists pkgshare/"setup.sh"
  end
end
