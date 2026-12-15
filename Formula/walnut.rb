class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  version "0.1.9"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.9/walnut-macos-arm64.tar.gz"
      sha256 "b72dd525b3adf925f0dde82a96197af90c934b6ce273468a9d378bf6f3f62c17"
    end
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.9/walnut-macos-x86_64.tar.gz"
      sha256 "30cc3c42e5823f9ad425481840c23bfe1d85aff77f0da4f33f0eb471f0e29321"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Aaravshah2907/walnut/releases/download/v0.1.9/walnut-linux-x86_64.tar.gz"
      sha256 "4b80be9914ccb4ccc2460f2332b162d8bbc63a9a90c1c525d16300e21ff39000"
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
