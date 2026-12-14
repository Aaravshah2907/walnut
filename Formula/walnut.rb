class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.7"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.7/walnut-macos-arm64.tar.gz"
      sha256 "40444655723e3697b9a832b808529659f5cdc7e692db29542a54f831540693b3"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.7/walnut-macos-x86_64.tar.gz"
      sha256 "8f4ee15f98a5417b89219d52990ee6693127f45d08e84bcef5c2d19195c8e490"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.7/walnut-linux-x86_64.tar.gz"
      sha256 "c19c5b2d0fe50506a85a7cdbdb1f944cea8a862341eeadf9e2fcf03becbfc7ae"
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
