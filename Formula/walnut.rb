class Walnut < Formula
  desc "Multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  url "https://github.com/Aaravshah2907/walnut/archive/refs/tags/v0.1.3.tar.gz"
  sha256 "57dfc134a9c36a77d0e4f162ff7cae0ff76d3000ac3886795ec4f917746f0bb9"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/walnut-tui")
    pkgshare.install "setup.sh"
    generate_completions_from_executable(bin/"walnut", "completions")
  end

  test do
    assert_match "0.1.3", shell_output("#{bin}/walnut --version")
    assert_match "Walnut", shell_output("#{bin}/walnut --help")
    assert_path_exists pkgshare/"setup.sh"
  end
end
