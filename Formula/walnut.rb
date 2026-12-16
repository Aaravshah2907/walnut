class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.10"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.10/walnut-macos-arm64.tar.gz"
      sha256 "6a58ad472018db93151e7b146ff684e7cdebdd0ca255de7c20cd6e5e05bd5326"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.10/walnut-macos-x86_64.tar.gz"
      sha256 "1fb8857be58bd77dad90aaf7d9e2d06dfeba3cc494cf9c4d497f49a15a94b630"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.10/walnut-linux-arm64.tar.gz"
      sha256 "f370752b961cb4922f0bd747e81489040b6616ae36437e0237c3b45951b80466"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.10/walnut-linux-x86_64.tar.gz"
      sha256 "b27e2af8282c4271b22ac9fe33cc6c0fb24bdd86a919ae7dd5854d4379dc7efa"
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
