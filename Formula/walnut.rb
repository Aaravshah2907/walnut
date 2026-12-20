class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.12"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.12/walnut-macos-arm64.tar.gz"
      sha256 "599aad91960b78e2eee85e848853b783141ca91ae60909040bf807a2bcfc7e68"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.12/walnut-macos-x86_64.tar.gz"
      sha256 "4d56a9e73da9f94ad4be72f4052693d1a52f59342c6b5269be8e7afa7736b0c0"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.12/walnut-linux-arm64.tar.gz"
      sha256 "bba3ee6acd069cc899f8be123f079588b62bac140d9a19dda0eb29518b8e2d0b"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.12/walnut-linux-x86_64.tar.gz"
      sha256 "89c9b8d39c41989c67006718eac91e2c71155ee57c5d5d5e945f599c2fe40e27"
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
