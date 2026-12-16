class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.11"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.11/walnut-macos-arm64.tar.gz"
      sha256 "769f6b233b9f760a6dac01303fcdbb5ed26166a3523a8532cf7d5699b83aa1f2"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.11/walnut-macos-x86_64.tar.gz"
      sha256 "53b719644b58b6826ba9eaa5d55d98e79bdd1aa373d565b3a4ddb2642c8dcd12"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.11/walnut-linux-arm64.tar.gz"
      sha256 "9e803b522ca92a353c676d1593ca577a9e1261bad738e09d84011e768c13d119"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.11/walnut-linux-x86_64.tar.gz"
      sha256 "7d0f02dcca9257e93171b827b478f229e8a365d154c72f07d316c2b715e90844"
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
