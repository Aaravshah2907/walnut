class Walnut < Formula
  desc "A multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  url "https://github.com/Aaravshah2907/walnut/archive/refs/tags/v0.1.1.tar.gz"
  sha256 "0b90faae1d16359553245d0aa1d57d6ec3476ff5fb9a4613c0cb79fc0bc94ac1"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/walnut-tui")
    pkgshare.install "setup.sh"
    generate_completions_from_executable(bin/"walnut", "completions")
  end

  test do
    assert_match "0.1.1", shell_output("#{bin}/walnut --version")
    assert_match "Walnut", shell_output("#{bin}/walnut --help")
    assert_predicate pkgshare/"setup.sh", :exist?
  end
end
