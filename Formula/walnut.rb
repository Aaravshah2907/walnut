class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.4"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.4/walnut-macos-arm64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.4/walnut-macos-x86_64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.4/walnut-linux-x86_64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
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
