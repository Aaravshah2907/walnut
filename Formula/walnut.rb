class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.8"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.8/walnut-macos-arm64.tar.gz"
      sha256 "20ad5b4c2706ec8be36e7bc884ecf882818fa70b478dbdb2a61bae9b32768759"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.8/walnut-macos-x86_64.tar.gz"
      sha256 "b324f55da8031565d08214541c9be3e8ece41597121a56c2372fa4b939e21f81"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.8/walnut-linux-x86_64.tar.gz"
      sha256 "7096ea4dac5a0b940f74d32876c1e518962147f53db16111f502de250e23fc7b"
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
