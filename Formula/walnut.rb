class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.5"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.5/walnut-macos-arm64.tar.gz"
      sha256 "c48609d4034627e34aeb38024fc1c6053905275911bda54a239bd37f1c7b46c0"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.5/walnut-macos-x86_64.tar.gz"
      sha256 "faa0354670b2303f61ffbdd45c3e4754553be252188ed050a41a1ba1efd86c7c"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.5/walnut-linux-x86_64.tar.gz"
      sha256 "3b65841a401993bc1960ec10675f135418a0d73aa8c91b2b6a2ed01b9566fd74"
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
