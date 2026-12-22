class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.13"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.13/walnut-macos-arm64.tar.gz"
      sha256 "68d59bd35e94c33db9a2f255a81f5d896615bd14fe93d8ea547a864fa677056c"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.13/walnut-macos-x86_64.tar.gz"
      sha256 "cbb44bf36da39a251de22169ee001303b4a8f60688d30cc5b0941893224a8f4b"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.13/walnut-linux-arm64.tar.gz"
      sha256 "d0cf87ccf8262eca4528747ba50be849a374454d847fb39f3f7cf8324a0060a4"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.13/walnut-linux-x86_64.tar.gz"
      sha256 "ed0dc2ee86c026ba270efd407725a10b82f59a6a318a58c2e3a92cdbd3af8811"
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
